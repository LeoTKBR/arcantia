//! Estado autoritativo do mundo, implementado como **ator**.
//!
//! Uma única task é dona de [`World`] e processa [`WorldCmd`] em sequência. As sessões
//! (uma task por conexão) só se comunicam com o mundo por meio de [`WorldHandle`].
//! Isso elimina locks e torna a lógica de jogo determinística e testável.

use std::collections::BTreeMap;
use std::time::Duration;

use hlmp_protocol::{
    Appearance, Hello, PROTOCOL_VERSION, PlayerId, PlayerInfo, PlayerSnapshot, PlayerState,
    RejectReason, ServerDatagram, ServerMessage, ServerStatus, Snapshot, Welcome, validate,
};
use quinn::Connection;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{debug, info, warn};

use crate::config::ServerConfig;

/// Quantos jogadores cabem em um datagrama de snapshot (ver teste em `hlmp-protocol::codec`).
const PLAYERS_PER_DATAGRAM: usize = 16;

/// Capacidade da fila de saída por jogador. Se encher, o cliente é lento demais e é removido.
pub const OUTBOUND_CAPACITY: usize = 128;

#[derive(Debug)]
pub enum WorldCmd {
    Join {
        hello: Hello,
        connection: Connection,
        outbound: mpsc::Sender<ServerMessage>,
        reply: oneshot::Sender<Result<Welcome, RejectReason>>,
    },
    Leave {
        player_id: PlayerId,
    },
    State {
        player_id: PlayerId,
        state: PlayerState,
    },
    Chat {
        player_id: PlayerId,
        text: String,
    },
    UpdateAppearance {
        player_id: PlayerId,
        appearance: Appearance,
    },
    Status {
        reply: oneshot::Sender<ServerStatus>,
    },
}

/// Handle clonável para enviar comandos ao mundo.
#[derive(Debug, Clone)]
pub struct WorldHandle {
    tx: mpsc::Sender<WorldCmd>,
}

#[derive(Debug, thiserror::Error)]
#[error("o mundo foi encerrado")]
pub struct WorldClosed;

impl WorldHandle {
    pub async fn join(
        &self,
        hello: Hello,
        connection: Connection,
        outbound: mpsc::Sender<ServerMessage>,
    ) -> Result<Result<Welcome, RejectReason>, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::Join {
            hello,
            connection,
            outbound,
            reply,
        })
        .await?;
        rx.await.map_err(|_| WorldClosed)
    }

    pub async fn status(&self) -> Result<ServerStatus, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::Status { reply }).await?;
        rx.await.map_err(|_| WorldClosed)
    }

    pub async fn send(&self, cmd: WorldCmd) -> Result<(), WorldClosed> {
        self.tx.send(cmd).await.map_err(|_| WorldClosed)
    }
}

#[derive(Debug)]
struct Player {
    info: PlayerInfo,
    connection: Connection,
    outbound: mpsc::Sender<ServerMessage>,
    state: Option<PlayerState>,
}

#[derive(Debug)]
pub struct World {
    config: ServerConfig,
    players: BTreeMap<PlayerId, Player>,
    next_id: PlayerId,
    tick: u64,
}

/// Inicia o ator do mundo. Ele termina quando `shutdown` virar `true`.
pub fn spawn(config: ServerConfig, mut shutdown: watch::Receiver<bool>) -> WorldHandle {
    let (tx, mut rx) = mpsc::channel(1024);
    let tick_period = Duration::from_secs_f64(1.0 / f64::from(config.tick_rate));
    let mut world = World::new(config);

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(tick_period);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                Some(cmd) = rx.recv() => world.handle(cmd),
                _ = ticker.tick() => world.tick(),
                _ = shutdown.changed() => {
                    world.shutdown();
                    break;
                }
            }
        }
    });

    WorldHandle { tx }
}

impl World {
    pub fn new(config: ServerConfig) -> Self {
        Self {
            config,
            players: BTreeMap::new(),
            next_id: 1,
            tick: 0,
        }
    }

    fn handle(&mut self, cmd: WorldCmd) {
        match cmd {
            WorldCmd::Join {
                hello,
                connection,
                outbound,
                reply,
            } => {
                let result = self.join(hello, connection, outbound);
                let _ = reply.send(result);
            }
            WorldCmd::Leave { player_id } => self.leave(player_id),
            WorldCmd::State { player_id, state } => self.update_state(player_id, state),
            WorldCmd::Chat { player_id, text } => self.chat(player_id, &text),
            WorldCmd::UpdateAppearance {
                player_id,
                appearance,
            } => {
                if let Some(player) = self.players.get_mut(&player_id) {
                    player.info.appearance = appearance;
                    let info = player.info.clone();
                    self.broadcast(ServerMessage::PlayerUpdated(info), Some(player_id));
                }
            }
            WorldCmd::Status { reply } => {
                let _ = reply.send(self.status());
            }
        }
    }

    fn status(&self) -> ServerStatus {
        ServerStatus {
            protocol_version: PROTOCOL_VERSION,
            server_name: self.config.name.clone(),
            motd: self.config.motd.clone(),
            players_online: u16::try_from(self.players.len()).unwrap_or(u16::MAX),
            max_players: self.config.max_players,
            password_required: self.config.password.is_some(),
        }
    }

    fn join(
        &mut self,
        hello: Hello,
        connection: Connection,
        outbound: mpsc::Sender<ServerMessage>,
    ) -> Result<Welcome, RejectReason> {
        if hello.protocol_version != PROTOCOL_VERSION {
            return Err(RejectReason::VersionMismatch {
                server: PROTOCOL_VERSION,
                client: hello.protocol_version,
            });
        }
        if let Some(expected) = &self.config.password
            && hello.password.as_deref() != Some(expected.as_str())
        {
            return Err(RejectReason::WrongPassword);
        }
        validate::nickname(&hello.nickname).map_err(RejectReason::InvalidNickname)?;
        let lower = hello.nickname.to_lowercase();
        if self
            .config
            .banned_nicknames
            .iter()
            .any(|b| b.to_lowercase() == lower)
        {
            return Err(RejectReason::Banned);
        }
        if self
            .players
            .values()
            .any(|p| p.info.nickname.to_lowercase() == lower)
        {
            return Err(RejectReason::NicknameTaken);
        }
        if self.players.len() >= usize::from(self.config.max_players) {
            return Err(RejectReason::ServerFull {
                max_players: self.config.max_players,
            });
        }

        let player_id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let info = PlayerInfo {
            player_id,
            nickname: hello.nickname,
            appearance: hello.appearance,
        };

        let welcome = Welcome {
            player_id,
            server_name: self.config.name.clone(),
            motd: self.config.motd.clone(),
            tick_rate: self.config.tick_rate,
            players: self.players.values().map(|p| p.info.clone()).collect(),
        };

        info!(player_id, nickname = %info.nickname, client = %hello.client_version, "jogador entrou");
        self.broadcast(ServerMessage::PlayerJoined(info.clone()), None);
        self.players.insert(
            player_id,
            Player {
                info,
                connection,
                outbound,
                state: None,
            },
        );
        Ok(welcome)
    }

    fn leave(&mut self, player_id: PlayerId) {
        if let Some(player) = self.players.remove(&player_id) {
            info!(player_id, nickname = %player.info.nickname, "jogador saiu");
            self.broadcast(ServerMessage::PlayerLeft { player_id }, None);
        }
    }

    fn update_state(&mut self, player_id: PlayerId, state: PlayerState) {
        let Some(player) = self.players.get_mut(&player_id) else {
            return;
        };
        // Datagramas podem chegar fora de ordem: só aceitamos sequências mais novas.
        if player.state.is_some_and(|prev| prev.seq >= state.seq) {
            return;
        }
        if let Err(why) = validate::player_state(&state) {
            debug!(player_id, why, "estado descartado");
            return;
        }
        player.state = Some(state);
    }

    fn chat(&mut self, player_id: PlayerId, text: &str) {
        if !self.players.contains_key(&player_id) {
            return;
        }
        match validate::chat(text) {
            Ok(text) => self.broadcast(
                ServerMessage::Chat {
                    from: player_id,
                    text,
                },
                None,
            ),
            Err(why) => debug!(player_id, why, "chat descartado"),
        }
    }

    /// Envia uma mensagem confiável para todos (exceto `except`). Clientes cuja fila de saída
    /// está cheia são desconectados.
    fn broadcast(&mut self, msg: ServerMessage, except: Option<PlayerId>) {
        let mut slow = Vec::new();
        for (id, player) in &self.players {
            if Some(*id) == except {
                continue;
            }
            if let Err(mpsc::error::TrySendError::Full(_)) = player.outbound.try_send(msg.clone()) {
                slow.push(*id);
            }
        }
        for id in slow {
            warn!(
                player_id = id,
                "fila de saída cheia; desconectando cliente lento"
            );
            if let Some(player) = self.players.get(&id) {
                player.connection.close(1u32.into(), b"slow client");
            }
            self.leave(id);
        }
    }

    /// Um tick da simulação: envia snapshots a todos os jogadores.
    fn tick(&mut self) {
        self.tick += 1;
        if self.players.len() < 2 {
            return;
        }
        let states: Vec<PlayerSnapshot> = self
            .players
            .iter()
            .filter_map(|(id, p)| {
                p.state.map(|state| PlayerSnapshot {
                    player_id: *id,
                    state,
                })
            })
            .collect();

        for (id, player) in &self.players {
            let others: Vec<PlayerSnapshot> = states
                .iter()
                .filter(|s| s.player_id != *id)
                .copied()
                .collect();
            for chunk in others.chunks(PLAYERS_PER_DATAGRAM) {
                let dg = ServerDatagram::Snapshot(Snapshot {
                    tick: self.tick,
                    players: chunk.to_vec(),
                });
                if let Err(e) = hlmp_net::client::send_datagram(&player.connection, &dg) {
                    debug!(player_id = id, error = %e, "falha ao enviar snapshot");
                }
            }
        }
    }

    fn shutdown(&mut self) {
        for player in self.players.values() {
            let _ = player.outbound.try_send(ServerMessage::Kicked {
                reason: "servidor encerrando".into(),
            });
        }
        self.players.clear();
    }
}
