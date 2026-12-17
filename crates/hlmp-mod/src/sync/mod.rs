//! Sincronização com o servidor (lógica pura, sem acesso ao jogo).
//!
//! - [`interp::InterpBuffer`]: guarda estados recebidos e amostra uma posição suave no
//!   passado (atraso de interpolação), escondendo jitter e perdas de pacote;
//! - [`RemotePlayers`]: registro dos jogadores remotos (info + buffer);
//! - [`entities::RemoteEntities`]: criaturas e NPCs na área de interesse;
//! - [`puppets::PuppetRegistry`]: o que existe (ou deveria existir) como ator no jogo;
//! - [`anim`]: locomoção dos bonecos a partir do estado interpolado;
//! - [`spells`]: nome do feitiço no jogo ↔ feitiço do servidor;
//! - [`clock`]: hora do dia e clima do servidor.

pub mod anim;
pub mod clips;
pub mod clock;
pub mod entities;
pub mod interp;
pub mod loadout;
pub mod puppets;
pub mod spells;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hlmp_protocol::{PlayerId, PlayerInfo, PlayerState, Snapshot};

use self::interp::InterpBuffer;

#[derive(Debug)]
pub struct RemotePlayer {
    pub info: PlayerInfo,
    pub buffer: InterpBuffer<PlayerState>,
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

    pub fn infos(&self) -> impl Iterator<Item = &PlayerInfo> + '_ {
        self.players.values().map(|p| &p.info)
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    /// Depois de uma reconexão: mantém só quem veio no novo `Welcome` (atualizando a info)
    /// e devolve os ids que sumiram (cujos bonecos devem ser destruídos).
    pub fn reconcile(&mut self, current: &[PlayerInfo]) -> Vec<PlayerId> {
        let removed: Vec<PlayerId> = self
            .players
            .keys()
            .filter(|id| !current.iter().any(|p| p.player_id == **id))
            .copied()
            .collect();
        for id in &removed {
            self.players.remove(id);
        }
        for info in current {
            self.upsert(info.clone());
        }
        removed
    }

    /// Registra um snapshot recebido em `now`.
    pub fn apply_snapshot(&mut self, snapshot: &Snapshot, now: Instant) {
        for p in &snapshot.players {
            if let Some(remote) = self.players.get_mut(&p.player_id) {
                remote.buffer.push(now, u64::from(p.state.seq), p.state);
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

    /// Última posição conhecida de um jogador remoto.
    pub fn position(&self, player_id: PlayerId) -> Option<hlmp_protocol::Vec3> {
        self.players
            .get(&player_id)
            .and_then(|p| p.buffer.latest())
            .map(|s| s.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlmp_protocol::{Appearance, PlayerSnapshot, Vec3};

    fn info(id: PlayerId, name: &str) -> PlayerInfo {
        PlayerInfo {
            player_id: id,
            nickname: name.into(),
            appearance: Appearance::default(),
            look: None,
        }
    }

    #[test]
    fn reconcile_drops_missing_and_updates_present() {
        let mut r = RemotePlayers::new(Duration::from_millis(100));
        r.upsert(info(1, "Ana"));
        r.upsert(info(2, "Bia"));
        let removed = r.reconcile(&[info(2, "Bia2"), info(3, "Caio")]);
        assert_eq!(removed, vec![1]);
        assert_eq!(r.ids(), vec![2, 3]);
        assert_eq!(r.get(2).unwrap().info.nickname, "Bia2");
    }

    #[test]
    fn snapshot_for_unknown_player_is_ignored() {
        let mut r = RemotePlayers::new(Duration::ZERO);
        r.upsert(info(1, "Ana"));
        let snap = Snapshot {
            tick: 1,
            players: vec![
                PlayerSnapshot {
                    player_id: 1,
                    state: PlayerState {
                        seq: 1,
                        position: Vec3::new(5.0, 0.0, 0.0),
                        ..Default::default()
                    },
                },
                PlayerSnapshot {
                    player_id: 9,
                    state: PlayerState::default(),
                },
            ],
        };
        r.apply_snapshot(&snap, Instant::now());
        assert_eq!(r.position(1), Some(Vec3::new(5.0, 0.0, 0.0)));
        assert_eq!(r.position(9), None);
        assert_eq!(r.sample(Instant::now()).count(), 1);
    }
}
