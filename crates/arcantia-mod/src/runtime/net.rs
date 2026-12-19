//! Cliente de rede rodando em uma thread própria com runtime tokio.
//!
//! O loop do jogo é síncrono; ele conversa com esta thread por canais:
//! - [`NetClient::send_state`], [`NetClient::chat`], [`NetClient::cast_spell`]...: jogo → rede
//!   (não bloqueiam);
//! - [`NetClient::poll`]: rede → jogo (drena eventos pendentes, não bloqueia).
//!
//! Reconexão (#28): se a conexão cair por motivo de rede, a thread tenta de novo com o mesmo
//! token, com espera exponencial ([`super::reconnect::Backoff`]). A cada sucesso chega um novo
//! [`NetEvent::Connected`]; o runtime reconcilia bonecos e entidades.

use std::sync::mpsc as std_mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use arcantia_net::{CertVerification, ClientSession, NetError};
use arcantia_protocol::handoff::LaunchTicket;
use arcantia_protocol::world_map::MAP_EXPORT_CHUNK_MAX;
use arcantia_protocol::{
    CharacterLook, ClientMessage, EntityId, EntitySnapshot, Gender, Hello, MapObjectId,
    NativeObject, PROTOCOL_VERSION, PlayerState, ServerDatagram, ServerMessage, Snapshot, Target,
    Welcome, validate,
};
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::reconnect::{Backoff, DisconnectCause};

/// Eventos entregues ao loop do jogo.
#[derive(Debug, Clone)]
pub enum NetEvent {
    /// Entrou no servidor (primeira conexão ou reconexão).
    Connected(Box<Welcome>),
    Message(Box<ServerMessage>),
    Snapshot(Snapshot),
    Entities(EntitySnapshot),
    /// A conexão caiu e a thread vai tentar de novo em `retry_in`.
    ConnectionLost {
        reason: String,
        retry_in: Duration,
        attempt: u32,
    },
    /// Fim definitivo da sessão (sem novas tentativas).
    Disconnected(String),
}

#[derive(Debug)]
enum NetCommand {
    State(PlayerState),
    Control(ClientMessage),
    Leave,
}

/// Opções da conexão.
#[derive(Debug, Clone)]
pub struct NetOptions {
    /// Reconectar sozinho quando a conexão cair.
    pub reconnect: bool,
    pub backoff: Backoff,
}

impl Default for NetOptions {
    fn default() -> Self {
        Self {
            reconnect: true,
            backoff: Backoff::default(),
        }
    }
}

#[derive(Debug)]
pub struct NetClient {
    commands: mpsc::UnboundedSender<NetCommand>,
    events: std_mpsc::Receiver<NetEvent>,
    thread: Option<JoinHandle<()>>,
}

impl NetClient {
    /// Inicia a conexão em background usando os dados do ticket (com reconexão automática).
    pub fn start(ticket: LaunchTicket) -> Self {
        Self::start_with(ticket, NetOptions::default())
    }

    pub fn start_with(ticket: LaunchTicket, options: NetOptions) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = std_mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("arcantia-net".into())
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
                runtime.block_on(run(ticket, options, cmd_rx, evt_tx));
            })
            .ok();
        Self {
            commands: cmd_tx,
            events: evt_rx,
            thread,
        }
    }

    fn control(&self, msg: ClientMessage) {
        let _ = self.commands.send(NetCommand::Control(msg));
    }

    pub fn send_state(&self, state: PlayerState) {
        let _ = self.commands.send(NetCommand::State(state));
    }

    /// Envia uma mensagem de chat (já validada pelo HUD; validada de novo aqui).
    pub fn chat(&self, text: String) {
        match validate::chat(&text) {
            Ok(text) => self.control(ClientMessage::Chat { text }),
            Err(why) => warn!(%why, "chat não enviado"),
        }
    }

    /// Envia o corpo e o visual criados no jogo para o servidor gravar.
    pub fn submit_look(&self, gender: Gender, look: CharacterLook) {
        self.control(ClientMessage::SubmitLook { gender, look });
    }

    /// Relata um feitiço lançado (o servidor valida tudo).
    pub fn cast_spell(&self, spell: String, target: Target) {
        match validate::cast(&spell, &target) {
            Ok(()) => self.control(ClientMessage::CastSpell { spell, target }),
            Err(why) => warn!(%why, spell, "feitiço não relatado"),
        }
    }

    /// Pede para reaparecer depois de derrotado.
    pub fn respawn(&self) {
        self.control(ClientMessage::Respawn);
    }

    /// Fala com um NPC.
    pub fn interact(&self, entity: EntityId) {
        self.control(ClientMessage::Interact { entity });
    }

    /// Compra na loja de um NPC.
    pub fn buy(&self, npc: EntityId, item: String, quantity: u32) {
        match validate::purchase(&item, quantity) {
            Ok(()) => self.control(ClientMessage::BuyItem {
                npc,
                item,
                quantity,
            }),
            Err(why) => warn!(%why, item, "compra não enviada"),
        }
    }

    /// Usa um objeto do mapa (o servidor confere distância, chave e estado).
    pub fn interact_object(&self, object: MapObjectId) {
        self.control(ClientMessage::InteractObject { object });
    }

    /// Pede viagem rápida para um ponto já descoberto.
    pub fn travel_to(&self, waypoint: String) {
        if validate::content_id(&waypoint) {
            self.control(ClientMessage::TravelTo { waypoint });
        } else {
            warn!(waypoint, "ponto de viagem inválido: pedido não enviado");
        }
    }

    /// Um pedaço da exportação do mapa do jogo. Objetos que o servidor recusaria (ele derruba a
    /// sessão por isso) são descartados aqui, por garantia, e o pedaço é cortado no limite.
    pub fn map_export(&self, request: u32, mut objects: Vec<NativeObject>, done: bool) {
        let before = objects.len();
        objects.retain(|o| validate::native_object(o).is_ok());
        objects.truncate(MAP_EXPORT_CHUNK_MAX);
        if objects.len() != before {
            warn!(
                descartados = before - objects.len(),
                "objetos inválidos fora da exportação"
            );
        }
        self.control(ClientMessage::MapExport {
            request,
            objects,
            done,
        });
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

/// Conecta, serve e reconecta enquanto fizer sentido.
async fn run(
    ticket: LaunchTicket,
    options: NetOptions,
    mut commands: mpsc::UnboundedReceiver<NetCommand>,
    events: std_mpsc::Sender<NetEvent>,
) {
    let mut backoff = options.backoff.clone();
    loop {
        let cause = match connect(&ticket).await {
            Ok(session) => {
                backoff.reset();
                info!(player_id = session.welcome.player_id, server = %session.welcome.server_name, "conectado");
                let _ = events.send(NetEvent::Connected(Box::new(session.welcome.clone())));
                serve(session, &mut commands, &events).await
            }
            Err(NetError::Rejected(reason)) => DisconnectCause::Rejected(reason),
            Err(e) => DisconnectCause::Network(e.to_string()),
        };
        info!(cause = %cause.describe(), "sessão de rede terminou");
        if !options.reconnect || !cause.is_retryable() {
            let _ = events.send(NetEvent::Disconnected(cause.describe()));
            return;
        }
        let Some(delay) = backoff.next_delay() else {
            let _ = events.send(NetEvent::Disconnected(format!(
                "{} (tentativas de reconexão esgotadas)",
                cause.describe()
            )));
            return;
        };
        let _ = events.send(NetEvent::ConnectionLost {
            reason: cause.describe(),
            retry_in: delay,
            attempt: backoff.attempt(),
        });
        // Espera atendendo a pedidos de saída; o resto (posição, chat) é descartado.
        let sleep = tokio::time::sleep(delay);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                () = &mut sleep => break,
                cmd = commands.recv() => match cmd {
                    Some(NetCommand::Leave) | None => {
                        let _ = events.send(NetEvent::Disconnected(DisconnectCause::Left.describe()));
                        return;
                    }
                    Some(_) => {}
                },
            }
        }
        info!(attempt = backoff.attempt(), "reconectando");
    }
}

async fn connect(ticket: &LaunchTicket) -> Result<ClientSession, NetError> {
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
        session_token: ticket.session_token.clone(),
    };
    info!(server = %ticket.server_address, username = %ticket.username, "conectando");
    ClientSession::connect(&ticket.server_address, verification, hello).await
}

/// Atende uma sessão até ela terminar. Devolve o motivo.
async fn serve(
    session: ClientSession,
    commands: &mut mpsc::UnboundedReceiver<NetCommand>,
    events: &std_mpsc::Sender<NetEvent>,
) -> DisconnectCause {
    let ClientSession {
        connection,
        control,
        ..
    } = session;
    let (mut send, recv) = control.split();
    // Leitura em task própria: o `select!` abaixo exige ramos cancel-safe.
    let mut recv = recv.spawn_reader::<ServerMessage>();
    let mut kicked: Option<String> = None;

    loop {
        tokio::select! {
            cmd = commands.recv() => match cmd {
                Some(NetCommand::State(state)) => {
                    let _ = arcantia_net::client::send_datagram(
                        &connection,
                        &arcantia_protocol::ClientDatagram::State(state),
                    );
                }
                Some(NetCommand::Control(msg)) => {
                    if let Err(e) = send.send(&msg).await {
                        break kicked.map_or_else(|| DisconnectCause::Network(e.to_string()), DisconnectCause::Kicked);
                    }
                }
                Some(NetCommand::Leave) | None => {
                    let _ = send.send(&ClientMessage::Leave).await;
                    send.finish();
                    connection.close(0u32.into(), b"leave");
                    break DisconnectCause::Left;
                }
            },
            msg = recv.recv() => match msg.unwrap_or(Err(NetError::StreamClosed)) {
                Ok(msg) => {
                    if let ServerMessage::Kicked { reason } = &msg {
                        kicked = Some(reason.clone());
                    }
                    let _ = events.send(NetEvent::Message(Box::new(msg)));
                }
                Err(e) => {
                    break kicked.map_or_else(|| DisconnectCause::Network(e.to_string()), DisconnectCause::Kicked);
                }
            },
            dg = arcantia_net::client::recv_datagram::<ServerDatagram>(&connection) => match dg {
                Ok(ServerDatagram::Snapshot(snap)) => {
                    let _ = events.send(NetEvent::Snapshot(snap));
                }
                Ok(ServerDatagram::Entities(snap)) => {
                    let _ = events.send(NetEvent::Entities(snap));
                }
                Err(NetError::Codec(e)) => warn!(error = %e, "datagrama inválido"),
                Err(e) => {
                    break kicked.map_or_else(|| DisconnectCause::Network(e.to_string()), DisconnectCause::Kicked);
                }
            },
        }
    }
}
