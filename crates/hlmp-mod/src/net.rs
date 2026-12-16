//! Cliente de rede rodando em uma thread própria com runtime tokio.
//!
//! O loop do jogo é síncrono; ele conversa com esta thread por canais:
//! - [`NetClient::send_state`] / [`NetClient::chat`]: jogo → rede (não bloqueiam);
//! - [`NetClient::poll`]: rede → jogo (drena eventos pendentes, não bloqueia).

use std::sync::mpsc as std_mpsc;
use std::thread::JoinHandle;

use hlmp_net::{CertVerification, ClientSession};
use hlmp_protocol::handoff::LaunchTicket;
use hlmp_protocol::{
    ClientMessage, Hello, PROTOCOL_VERSION, PlayerState, ServerDatagram, ServerMessage, Snapshot,
    Welcome,
};
use tokio::sync::mpsc;
use tracing::{info, warn};

/// Eventos entregues ao loop do jogo.
#[derive(Debug, Clone)]
pub enum NetEvent {
    Connected(Welcome),
    Message(ServerMessage),
    Snapshot(Snapshot),
    Disconnected(String),
}

#[derive(Debug)]
enum NetCommand {
    State(PlayerState),
    Chat(String),
    Leave,
}

#[derive(Debug)]
pub struct NetClient {
    commands: mpsc::UnboundedSender<NetCommand>,
    events: std_mpsc::Receiver<NetEvent>,
    thread: Option<JoinHandle<()>>,
}

impl NetClient {
    /// Inicia a conexão em background usando os dados do ticket.
    pub fn start(ticket: LaunchTicket) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = std_mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("hlmp-net".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = evt_tx.send(NetEvent::Disconnected(format!("tokio: {e}")));
                        return;
                    }
                };
                runtime.block_on(session(ticket, cmd_rx, evt_tx));
            })
            .ok();
        Self {
            commands: cmd_tx,
            events: evt_rx,
            thread,
        }
    }

    pub fn send_state(&self, state: PlayerState) {
        let _ = self.commands.send(NetCommand::State(state));
    }

    pub fn chat(&self, text: String) {
        let _ = self.commands.send(NetCommand::Chat(text));
    }

    /// Drena os eventos pendentes sem bloquear.
    pub fn poll(&self) -> impl Iterator<Item = NetEvent> + '_ {
        self.events.try_iter()
    }

    /// Sai do servidor e espera a thread de rede terminar.
    pub fn shutdown(mut self) {
        let _ = self.commands.send(NetCommand::Leave);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

async fn session(
    ticket: LaunchTicket,
    mut commands: mpsc::UnboundedReceiver<NetCommand>,
    events: std_mpsc::Sender<NetEvent>,
) {
    let verification = match &ticket.cert_fingerprint {
        Some(fp) => CertVerification::Pinned(fp.clone()),
        None => {
            warn!("ticket sem fingerprint: certificado do servidor NÃO será verificado");
            CertVerification::InsecureAcceptAny
        }
    };
    let hello = Hello {
        protocol_version: PROTOCOL_VERSION,
        client_version: env!("CARGO_PKG_VERSION").into(),
        nickname: ticket.nickname.clone(),
        appearance: ticket.appearance.clone(),
        password: ticket.password.clone(),
    };

    info!(server = %ticket.server_address, "conectando");
    let session = match ClientSession::connect(&ticket.server_address, verification, hello).await {
        Ok(s) => s,
        Err(e) => {
            let _ = events.send(NetEvent::Disconnected(e.to_string()));
            return;
        }
    };
    info!(player_id = session.welcome.player_id, server = %session.welcome.server_name, "conectado");
    let _ = events.send(NetEvent::Connected(session.welcome.clone()));

    let ClientSession {
        connection,
        control,
        ..
    } = session;
    let (mut send, recv) = control.split();
    // Leitura em task própria: o `select!` abaixo exige ramos cancel-safe.
    let mut recv = recv.spawn_reader::<ServerMessage>();

    let reason = loop {
        tokio::select! {
            cmd = commands.recv() => match cmd {
                Some(NetCommand::State(state)) => {
                    let _ = hlmp_net::client::send_datagram(
                        &connection,
                        &hlmp_protocol::ClientDatagram::State(state),
                    );
                }
                Some(NetCommand::Chat(text)) => {
                    if let Err(e) = send.send(&ClientMessage::Chat { text }).await {
                        break e.to_string();
                    }
                }
                Some(NetCommand::Leave) | None => {
                    let _ = send.send(&ClientMessage::Leave).await;
                    send.finish();
                    connection.close(0u32.into(), b"leave");
                    break "saída solicitada".to_owned();
                }
            },
            msg = recv.recv() => match msg.unwrap_or(Err(hlmp_net::NetError::StreamClosed)) {
                Ok(msg) => {
                    let _ = events.send(NetEvent::Message(msg));
                }
                Err(e) => break e.to_string(),
            },
            dg = hlmp_net::client::recv_datagram::<ServerDatagram>(&connection) => match dg {
                Ok(ServerDatagram::Snapshot(snap)) => {
                    let _ = events.send(NetEvent::Snapshot(snap));
                }
                Err(hlmp_net::NetError::Codec(e)) => warn!(error = %e, "datagrama inválido"),
                Err(e) => break e.to_string(),
            },
        }
    };
    info!(%reason, "desconectado");
    let _ = events.send(NetEvent::Disconnected(reason));
}
