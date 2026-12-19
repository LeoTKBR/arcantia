//! Uma task por conexão QUIC: handshake, autenticação, leitura de mensagens/datagramas e
//! escrita da fila de saída.
//!
//! A sessão faz o IO de banco do jogador (autenticar o token, carregar o personagem, gravar o
//! visual, abrir/fechar a sessão de jogo, carregar progresso, inventário e pontos de viagem). O mundo
//! (`world/`) só recebe dados já validados no formato; as regras de jogo (recarga, alcance,
//! PvP, estoque) são dele.

use std::sync::Arc;
use std::time::Duration;

use arcantia_net::{ControlRecv, ControlSend, ControlStream, NetError};
use arcantia_protocol::{
    CharacterLook, ClientDatagram, ClientMessage, Gender, Hello, PROTOCOL_VERSION, PlayerId,
    RejectReason, ServerMessage, codec, validate,
};
use quinn::Connection;
use tokio::sync::mpsc;
use tracing::{Instrument, debug, error, info, info_span, warn};

use crate::Shared;
use crate::db::{Account, AccountId};
use crate::net::reach::Proto;
use crate::security::auth;
use crate::security::crypto::context;
use crate::world::{JoinRequest, Joined, OUTBOUND_CAPACITY, WorldCmd};

/// Tempo que o cliente tem para abrir o stream e mandar a primeira mensagem.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Maior texto de chat (bytes) que segue inteiro para o mundo, que limpa e valida.
const CHAT_RAW_MAX: usize = validate::CHAT_MAX * 16;
/// Tempo de espera para o cliente ler a resposta antes de fecharmos a conexão.
const LINGER: Duration = Duration::from_secs(2);

pub async fn run(incoming: quinn::Incoming, shared: Arc<Shared>) {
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
        shared.contact.note(Proto::Udp, remote.ip());
        if let Err(e) = handle(connection, shared).await {
            debug!(error = %e, "sessão encerrada com erro");
        }
    }
    .instrument(span)
    .await;
}

async fn handle(connection: Connection, shared: Arc<Shared>) -> Result<(), NetError> {
    let (send, recv) = tokio::time::timeout(HANDSHAKE_TIMEOUT, connection.accept_bi())
        .await
        .map_err(|_| NetError::Timeout)??;
    let mut control = ControlStream::new(send, recv);
    let raw = tokio::time::timeout(HANDSHAKE_TIMEOUT, control.recv.recv_raw())
        .await
        .map_err(|_| NetError::Timeout)??;

    let first = match codec::decode::<ClientMessage>(&raw) {
        Ok(msg) => msg,
        Err(e) => {
            // Cliente de outra versão: o layout do Hello mudou, mas o 1º campo é a versão.
            let reason = match codec::peek_hello_version(&raw) {
                Some(v) if v != PROTOCOL_VERSION => RejectReason::VersionMismatch {
                    server: PROTOCOL_VERSION,
                    client: v,
                },
                _ => RejectReason::ProtocolViolation(format!("mensagem inicial inválida: {e}")),
            };
            return reject(&connection, &mut control, reason).await;
        }
    };

    match first {
        ClientMessage::StatusRequest => {
            let status = shared
                .world
                .status()
                .await
                .map_err(|_| NetError::StreamClosed)?;
            control.send(&ServerMessage::Status(status)).await?;
            linger_and_close(&connection, &mut control.send, b"status").await;
            Ok(())
        }
        ClientMessage::Hello(hello) => match authenticate(&shared, &hello).await {
            Ok(account) => enter(connection, control, shared, hello, account).await,
            Err(reason) => {
                info!(%reason, "conexão recusada");
                reject(&connection, &mut control, reason).await
            }
        },
        other => {
            let reason = RejectReason::ProtocolViolation(format!(
                "primeira mensagem deve ser Hello ou StatusRequest, recebido {other:?}"
            ));
            reject(&connection, &mut control, reason).await
        }
    }
}

/// Valida versão, token e banimento. Nada do que o cliente diz sobre si é aceito: a conta
/// vem do token.
async fn authenticate(shared: &Shared, hello: &Hello) -> Result<Account, RejectReason> {
    if hello.protocol_version != PROTOCOL_VERSION {
        return Err(RejectReason::VersionMismatch {
            server: PROTOCOL_VERSION,
            client: hello.protocol_version,
        });
    }
    if !validate::session_token(&hello.session_token) {
        return Err(RejectReason::InvalidSession);
    }
    let now = crate::now_unix();
    let account = shared
        .store
        .session_account(auth::token_hash(&hello.session_token), now)
        .await
        .map_err(|e| {
            error!("banco indisponível ao autenticar: {e}");
            RejectReason::ProtocolViolation("servidor indisponível".into())
        })?
        .ok_or(RejectReason::InvalidSession)?;
    let banned = shared.config.is_banned(&account.username)
        || shared
            .store
            .active_ban(account.id, now)
            .await
            .map_err(|e| {
                error!("banco indisponível ao checar banimento: {e}");
                RejectReason::ProtocolViolation("servidor indisponível".into())
            })?
            .is_some();
    if banned {
        return Err(RejectReason::Banned);
    }
    Ok(account)
}

async fn enter(
    connection: Connection,
    mut control: ControlStream,
    shared: Arc<Shared>,
    hello: Hello,
    account: Account,
) -> Result<(), NetError> {
    let character = match shared.store.load_full_character(&account).await {
        Ok(Some(c)) => c,
        Ok(None) => return reject(&connection, &mut control, RejectReason::NoCharacter).await,
        Err(e) => {
            error!("banco indisponível ao carregar personagem: {e}");
            let reason = RejectReason::ProtocolViolation("servidor indisponível".into());
            return reject(&connection, &mut control, reason).await;
        }
    };

    let (out_tx, out_rx) = mpsc::channel(OUTBOUND_CAPACITY);
    let progress = match shared.store.progress(account.id).await {
        Ok(p) => p,
        Err(e) => {
            error!(
                account_id = account.id,
                "banco indisponível ao carregar progresso: {e}"
            );
            let reason = RejectReason::ProtocolViolation("servidor indisponível".into());
            return reject(&connection, &mut control, reason).await;
        }
    };
    let inventory = match shared
        .store
        .inventory(account.id, shared.config.gameplay.starting_gold)
        .await
    {
        Ok(i) => i,
        Err(e) => {
            error!(
                account_id = account.id,
                "banco indisponível ao carregar inventário: {e}"
            );
            let reason = RejectReason::ProtocolViolation("servidor indisponível".into());
            return reject(&connection, &mut control, reason).await;
        }
    };
    let waypoints = match shared.store.discovered_waypoints(account.id).await {
        Ok(w) => w,
        Err(e) => {
            error!(
                account_id = account.id,
                "banco indisponível ao carregar pontos de viagem: {e}"
            );
            let reason = RejectReason::ProtocolViolation("servidor indisponível".into());
            return reject(&connection, &mut control, reason).await;
        }
    };
    let request = JoinRequest {
        account_id: account.id,
        username: account.username.clone(),
        role: account.role,
        character,
        progress,
        inventory,
        waypoints,
        client_version: hello.client_version.chars().take(32).collect(),
        connection: connection.clone(),
        outbound: out_tx.clone(),
    };
    let joined = match shared.world.join(request).await {
        Ok(Ok(j)) => j,
        Ok(Err(reason)) => {
            info!(%reason, "entrada recusada pelo mundo");
            return reject(&connection, &mut control, reason).await;
        }
        Err(_) => return Err(NetError::StreamClosed),
    };
    let player_id = joined.welcome.player_id;
    if let Err(e) = send_welcome(&mut control, joined).await {
        // Já está no mundo: sem o `Leave`, ficaria online sem ninguém do outro lado.
        let _ = shared.world.send(WorldCmd::Leave { player_id }).await;
        return Err(e);
    }

    let now = crate::now_unix();
    let ip_enc = shared
        .keys
        .seal_ip(context::PLAY_SESSION_IP, connection.remote_address().ip());
    let play_session = shared
        .store
        .start_play_session(account.id, now, &hello.client_version, ip_enc)
        .await
        .map_err(|e| warn!("falha ao registrar sessão de jogo: {e}"))
        .ok();

    let span = info_span!("player", player_id, account_id = account.id);
    let ctx = PlayerCtx {
        player_id,
        account_id: account.id,
        shared: shared.clone(),
        out_tx,
    };
    let reason = play(connection, control, out_rx, &ctx)
        .instrument(span)
        .await;

    if let Some(id) = play_session
        && let Err(e) = shared
            .store
            .end_play_session(id, account.id, crate::now_unix(), reason)
            .await
    {
        warn!("falha ao fechar sessão de jogo: {e}");
    }
    Ok(())
}

/// Tudo o que o cliente precisa antes das mensagens da fila (que são posteriores à entrada):
/// `Welcome`, resto da lista de jogadores e histórico do chat.
async fn send_welcome(control: &mut ControlStream, joined: Joined) -> Result<(), NetError> {
    control
        .send(&ServerMessage::Welcome(Box::new(joined.welcome)))
        .await?;
    for info in joined.roster_rest {
        control.send(&ServerMessage::PlayerJoined(info)).await?;
    }
    if !joined.chat_history.is_empty() {
        control
            .send(&ServerMessage::ChatHistory(joined.chat_history))
            .await?;
    }
    Ok(())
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

struct PlayerCtx {
    player_id: PlayerId,
    account_id: AccountId,
    shared: Arc<Shared>,
    /// Respostas diretas a este jogador (mesma fila usada pelo mundo).
    out_tx: mpsc::Sender<ServerMessage>,
}

/// Loop principal de um jogador conectado. Retorna o motivo do fim.
async fn play(
    connection: Connection,
    control: ControlStream,
    out_rx: mpsc::Receiver<ServerMessage>,
    ctx: &PlayerCtx,
) -> &'static str {
    let (send, recv) = control.split();
    let writer = tokio::spawn(write_outbound(send, out_rx, connection.clone()));

    let reason = read_inbound(&connection, recv, ctx).await;
    debug!(reason, "sessão finalizada");

    let _ = ctx
        .shared
        .world
        .send(WorldCmd::Leave {
            player_id: ctx.player_id,
        })
        .await;
    writer.abort();
    connection.close(0u32.into(), reason.as_bytes());
    reason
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

/// Visual enviado pelo mod após o criador de personagem: valida, grava uma única vez e avisa.
async fn submit_look(
    ctx: &PlayerCtx,
    gender: Gender,
    look: CharacterLook,
) -> Result<(), &'static str> {
    let reply = match validate::created_character(gender, &look) {
        Err(why) => ServerMessage::LookRejected { reason: why },
        Ok(()) => match ctx
            .shared
            .store
            .save_look(ctx.account_id, gender, &look, crate::now_unix())
            .await
        {
            Ok(true) => {
                info!(account_id = ctx.account_id, "visual do personagem gravado");
                ctx.shared
                    .world
                    .send(WorldCmd::LookSaved {
                        account_id: ctx.account_id,
                        gender,
                        look: look.clone(),
                    })
                    .await
                    .map_err(|_| "world closed")?;
                ServerMessage::LookSaved { gender, look }
            }
            Ok(false) => ServerMessage::LookRejected {
                reason: "o visual deste personagem já foi definido".into(),
            },
            Err(e) => {
                error!("falha ao gravar visual: {e}");
                ServerMessage::LookRejected {
                    reason: "servidor indisponível; tente de novo".into(),
                }
            }
        },
    };
    ctx.out_tx.send(reply).await.map_err(|_| "outbound closed")
}

/// Lê mensagens de controle e datagramas até a sessão terminar. Retorna o motivo.
async fn read_inbound(connection: &Connection, recv: ControlRecv, ctx: &PlayerCtx) -> &'static str {
    let world = &ctx.shared.world;
    let player_id = ctx.player_id;
    // Leitura do controle em task própria: `select!` abaixo precisa de ramos cancel-safe.
    let mut control = recv.spawn_reader::<ClientMessage>();
    loop {
        tokio::select! {
            // O controle primeiro: se a conexão cair logo depois de um chat, ele ainda é entregue.
            biased;
            msg = control.recv() => match msg.unwrap_or(Err(NetError::StreamClosed)) {
                Ok(ClientMessage::Chat { mut text }) => {
                    // Um quadro leva até 256 KiB: só segue o bastante para o mundo recusar.
                    if text.len() > CHAT_RAW_MAX {
                        text = text.chars().take(CHAT_RAW_MAX / 4).collect();
                    }
                    if world.send(WorldCmd::Chat { player_id, text }).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::SubmitLook { gender, look }) => {
                    if let Err(reason) = submit_look(ctx, gender, look).await {
                        return reason;
                    }
                }
                Ok(ClientMessage::Leave) => return "leave",
                Ok(ClientMessage::CastSpell { spell, target }) => {
                    // Formato aqui; regras de jogo (recarga, alcance, PvP) no mundo.
                    let cmd = match validate::cast(&spell, &target) {
                        Ok(()) => WorldCmd::CastSpell { player_id, spell, target },
                        Err(why) => {
                            debug!(why, "feitiço malformado");
                            let reply = ServerMessage::SpellRejected { spell, reason: why.into() };
                            if ctx.out_tx.try_send(reply).is_err() {
                                return "outbound full";
                            }
                            continue;
                        }
                    };
                    if world.send(cmd).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::Respawn) => {
                    if world.send(WorldCmd::Respawn { player_id }).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::InteractObject { object }) => {
                    let cmd = WorldCmd::InteractObject { player_id, object };
                    if world.send(cmd).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::TravelTo { waypoint }) => {
                    if !validate::content_id(&waypoint) {
                        warn!(player_id, "ponto de viagem inválido");
                        return "protocol violation";
                    }
                    let cmd = WorldCmd::TravelTo { player_id, waypoint };
                    if world.send(cmd).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::MapExport { request, objects, done }) => {
                    let valid = objects.len() <= arcantia_protocol::world_map::MAP_EXPORT_CHUNK_MAX
                        && objects.iter().all(|o| validate::native_object(o).is_ok());
                    if !valid {
                        warn!(player_id, "exportação do mapa inválida");
                        return "protocol violation";
                    }
                    let cmd = WorldCmd::MapExportChunk { player_id, request, objects, done };
                    if world.send(cmd).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::Interact { entity }) => {
                    if world.send(WorldCmd::Interact { player_id, entity }).await.is_err() {
                        return "world closed";
                    }
                }
                Ok(ClientMessage::BuyItem { npc, item, quantity }) => {
                    let cmd = match validate::purchase(&item, quantity) {
                        Ok(()) => WorldCmd::BuyItem { player_id, npc, item, quantity },
                        Err(why) => {
                            let reply = ServerMessage::PurchaseRejected { reason: why.into() };
                            if ctx.out_tx.try_send(reply).is_err() {
                                return "outbound full";
                            }
                            continue;
                        }
                    };
                    if world.send(cmd).await.is_err() {
                        return "world closed";
                    }
                }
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
