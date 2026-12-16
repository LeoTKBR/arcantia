//! Sincronização de jogadores remotos (lógica pura, sem acesso ao jogo).
//!
//! - [`interp::InterpBuffer`]: guarda estados recebidos e amostra uma posição suave no
//!   passado (atraso de interpolação), escondendo jitter e perdas de pacote;
//! - [`RemotePlayers`]: registro dos jogadores remotos (info + buffer).

pub mod interp;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hlmp_protocol::{PlayerId, PlayerInfo, PlayerState, Snapshot};

use self::interp::InterpBuffer;

#[derive(Debug)]
pub struct RemotePlayer {
    pub info: PlayerInfo,
    pub buffer: InterpBuffer,
}

/// Jogadores remotos conhecidos (exceto o local).
#[derive(Debug)]
pub struct RemotePlayers {
    players: BTreeMap<PlayerId, RemotePlayer>,
    delay: Duration,
}

impl RemotePlayers {
    pub fn new(interpolation_delay: Duration) -> Self {
        Self {
            players: BTreeMap::new(),
            delay: interpolation_delay,
        }
    }

    pub fn upsert(&mut self, info: PlayerInfo) {
        self.players
            .entry(info.player_id)
            .and_modify(|p| p.info = info.clone())
            .or_insert_with(|| RemotePlayer {
                info,
                buffer: InterpBuffer::default(),
            });
    }

    pub fn remove(&mut self, player_id: PlayerId) -> Option<RemotePlayer> {
        self.players.remove(&player_id)
    }

    pub fn clear(&mut self) {
        self.players.clear();
    }

    pub fn get(&self, player_id: PlayerId) -> Option<&RemotePlayer> {
        self.players.get(&player_id)
    }

    pub fn ids(&self) -> Vec<PlayerId> {
        self.players.keys().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    /// Registra um snapshot recebido em `now`.
    pub fn apply_snapshot(&mut self, snapshot: &Snapshot, now: Instant) {
        for p in &snapshot.players {
            if let Some(remote) = self.players.get_mut(&p.player_id) {
                remote.buffer.push(now, p.state);
            }
        }
    }

    /// Estados interpolados para renderizar em `now`.
    pub fn sample(&self, now: Instant) -> impl Iterator<Item = (PlayerId, PlayerState)> + '_ {
        let render_time = now.checked_sub(self.delay).unwrap_or(now);
        self.players
            .iter()
            .filter_map(move |(id, p)| p.buffer.sample(render_time).map(|s| (*id, s)))
    }
}
