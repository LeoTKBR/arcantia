//! Uma task por conexão: handshake, leitura de mensagens/datagramas e escrita da fila de saída.

use std::time::Duration;

use hlmp_net::{ControlRecv, ControlSend, ControlStream, NetError};
use hlmp_protocol::{ClientDatagram, ClientMessage, PlayerId, RejectReason, ServerMessage, codec};
use quinn::Connection;
use tokio::sync::mpsc;
use tracing::{Instrument, debug, info, info_span, warn};

use crate::world::{OUTBOUND_CAPACITY, WorldCmd, WorldHandle};

/// Tempo que o cliente tem para abrir o stream e mandar a primeira mensagem.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Tempo de espera para o cliente ler a resposta antes de fecharmos a conexão.
const LINGER: Duration = Duration::from_secs(2);

pub async fn run(incoming: quinn::Incoming, world: WorldHandle) {
    let remote = incoming.remote_address();
    let span = info_span!("conn", %remote);
    async move {
        let connection = match incoming.await {
            Ok(c) => c,
            Err(e) => {
                debug!(error = %e, "handshake QUIC falhou");
                return;
            }
        };
        if let Err(e) = handle(connection, world).await {
            debug!(error = %e, "sessão encerrada com erro");
        }
    }
    .instrument(span)
    .await;
}

async fn handle(connection: Connection, world: WorldHandle) -> Result<(), NetError> {
    let (send, recv) = tokio::time::timeout(HANDSHAKE_TIMEOUT, connection.accept_bi())
        .await
        .map_err(|_| NetError::Timeout)??;
    let mut control = ControlStream::new(send, recv);
    let first: ClientMessage = tokio::time::timeout(HANDSHAKE_TIMEOUT, control.recv())
        .await
        .map_err(|_| NetError::Timeout)??;

    match first {
        ClientMessage::StatusRequest => {
            let status = world.status().await.map_err(|_| NetError::StreamClosed)?;
            control.send(&ServerMessage::Status(status)).await?;
            linger_and_close(&connection, &mut control.send, b"status").await;
            Ok(())
        }
        ClientMessage::Hello(hello) => {
            let (out_tx, out_rx) = mpsc::channel(OUTBOUND_CAPACITY);
            let result = world
                .join(hello, connection.clone(), out_tx)
                .await
                .map_err(|_| NetError::StreamClosed)?;
            match result {
                Ok(welcome) => {
                    let player_id = welcome.player_id;
                    control.send(&ServerMessage::Welcome(welcome)).await?;
                    let span = info_span!("player", player_id);
                    play(connection, control, out_rx, world, player_id)
                        .instrument(span)
                        .await;
                    Ok(())
                }
                Err(reason) => {
                    info!(%reason, "conexão recusada");
                    reject(&connection, &mut control, reason).await
                }
            }
        }
        other => {
            let reason = RejectReason::ProtocolViolation(format!(
                "primeira mensagem deve ser Hello ou StatusRequest, recebido {other:?}"
            ));
            reject(&connection, &mut control, reason).await
        }
    }
}

async fn reject(
    connection: &Connection,
    control: &mut ControlStream,
    reason: RejectReason,
) -> Result<(), NetError> {
    control.send(&ServerMessage::Rejected(reason)).await?;
    linger_and_close(connection, &mut control.send, b"rejected").await;
    Ok(())
}

async fn linger_and_close(connection: &Connection, send: &mut ControlSend, reason: &[u8]) {
    send.finish();
    // Dá tempo para o cliente ler a resposta e fechar do lado dele.
    let _ = tokio::time::timeout(LINGER, connection.closed()).await;
    connection.close(0u32.into(), reason);
}

/// Loop principal de um jogador conectado.
async fn play(
    connection: Connection,
    control: ControlStream,
    out_rx: mpsc::Receiver<ServerMessage>,
    world: WorldHandle,
    player_id: PlayerId,
) {
    let (send, recv) = control.split();
    let writer = tokio::spawn(write_outbound(send, out_rx, connection.clone()));

    let reason = read_inbound(&connection, recv, &world, player_id).await;
    debug!(reason, "sessão finalizada");

    let _ = world.send(WorldCmd::Leave { player_id }).await;
    writer.abort();
    connection.close(0u32.into(), reason.as_bytes());
}

async fn write_outbound(
    mut send: ControlSend,
    mut out_rx: mpsc::Receiver<ServerMessage>,
    connection: Connection,
) {
    while let Some(msg) = out_rx.recv().await {
        let kicked = matches!(msg, ServerMessage::Kicked { .. });
        if send.send(&msg).await.is_err() {
            break;
        }
        if kicked {
            linger_and_close(&connection, &mut send, b"kicked").await;
            break;
        }
    }
}

/// Lê mensagens de controle e datagramas até a sessão terminar. Retorna o motivo.
async fn read_inbound(
    connection: &Connection,
    recv: ControlRecv,
    world: &WorldHandle,
    player_id: PlayerId,
) -> &'static str {
    // Leitura do controle em task própria: `select!` abaixo precisa de ramos cancel-safe.
    let mut control = recv.spawn_reader::<ClientMessage>();
    loop {
        tokio::select! {
            msg = control.recv() => match msg.unwrap_or(Err(NetError::StreamClosed)) {
                Ok(ClientMessage::Chat { text }) => {
                    if world.send(WorldCmd::Chat { player_id, text }).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::UpdateAppearance(appearance)) => {
                    if world.send(WorldCmd::UpdateAppearance { player_id, appearance }).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::Leave) => return "leave",
                Ok(other) => {
                    warn!(?other, "mensagem fora de contexto");
                    return "protocol violation";
                }
                Err(NetError::StreamClosed) => return "stream closed",
                Err(NetError::Codec(e)) => {
                    warn!(error = %e, "mensagem malformada");
                    return "malformed message";
                }
                Err(_) => return "connection lost",
            },
            dg = connection.read_datagram() => match dg {
                Ok(bytes) => match codec::decode::<ClientDatagram>(&bytes) {
                    Ok(ClientDatagram::State(state)) => {
                        if world.send(WorldCmd::State { player_id, state }).await.is_err() {
                            return "world closed";
                        }
                    }
                    Err(e) => debug!(error = %e, "datagrama malformado descartado"),
                },
                Err(_) => return "connection lost",
            },
        }
    }
}
