//! Sincronização com o servidor (lógica pura, sem acesso ao jogo).
//!
//! - [`interp::InterpBuffer`]/[`interp::Track`]: guardam estados recebidos (no tempo do
//!   servidor) e amostram uma posição suave no passado, escondendo jitter e perdas de pacote;
//! - [`playout::Playout`]: qual instante do servidor mostrar agora (atraso adaptado à rede);
//! - [`RemotePlayers`]: registro dos jogadores remotos (info + buffer);
//! - [`entities::RemoteEntities`]: criaturas e NPCs na área de interesse;
//! - [`puppets::PuppetRegistry`]: o que existe (ou deveria existir) como ator no jogo;
//! - [`anim`]: locomoção dos bonecos a partir do estado interpolado;
//! - [`spells`]: nome do feitiço no jogo ↔ feitiço do servidor;
//! - [`clock`]: hora do dia e clima do servidor;
//! - [`map`]: mapa do servidor (objetos, regras nativas, viagem rápida, zonas, exportação).

pub mod anim;
pub mod clips;
pub mod clock;
pub mod entities;
pub mod interp;
pub mod loadout;
pub mod map;
#[cfg(test)]
mod netsim;
pub mod playout;
pub mod puppets;
pub mod spells;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use arcantia_protocol::{PlayerId, PlayerInfo, PlayerState, Snapshot, Vec3};

use self::interp::{Interpolate, SendClock, Track};
use self::playout::{Playout, PlayoutStats};

#[derive(Debug)]
pub struct RemotePlayer {
    pub info: PlayerInfo,
    pub track: Track<PlayerState>,
    clock: SendClock,
}

/// Jogadores remotos conhecidos (exceto o local).
#[derive(Debug)]
pub struct RemotePlayers {
    players: BTreeMap<PlayerId, RemotePlayer>,
    playout: Playout,
}

impl RemotePlayers {
    /// `interpolation_delay`: atraso inicial, até o jitter da rede ser medido.
    pub fn new(interpolation_delay: Duration) -> Self {
        Self {
            players: BTreeMap::new(),
            playout: Playout::new(interpolation_delay),
        }
    }

    /// Ticks por segundo do servidor (do `Welcome`).
    pub fn set_tick_rate(&mut self, tick_rate: u16) {
        self.playout.set_tick_rate(tick_rate);
    }

    pub fn upsert(&mut self, info: PlayerInfo) {
        self.players
            .entry(info.player_id)
            .and_modify(|p| p.info = info.clone())
            .or_insert_with(|| RemotePlayer {
                info,
                track: Track::default(),
                clock: SendClock::default(),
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
        if self.playout.on_packet(snapshot.tick, now) {
            // Outro servidor (ou reiniciado): a ordem antiga não vale mais.
            for p in self.players.values_mut() {
                p.track = Track::default();
                p.clock = SendClock::default();
            }
        }
        let measured = self.playout.tick_time(snapshot.tick);
        let render = self.playout.current();
        for p in &snapshot.players {
            if let Some(remote) = self.players.get_mut(&p.player_id) {
                let seq = p.state.seq;
                // O servidor repete o último estado a cada tick: só o primeiro conta.
                if remote
                    .track
                    .buffer()
                    .latest_time()
                    .is_some_and(|(_, order)| order >= u64::from(seq))
                {
                    continue;
                }
                let time = remote.clock.stamp(seq, measured);
                if p.state.moving()
                    && let Some(previous) = seq.checked_sub(1)
                {
                    // Parado até o envio anterior (o servidor manda parados 1×/s).
                    let before = time - remote.clock.period();
                    remote.track.hold_rest(before, u64::from(previous));
                }
                remote.track.push(time, u64::from(seq), p.state, render);
            }
        }
    }

    /// O servidor mudou o jogador de lugar: troca na hora, sem deslizar.
    pub fn teleported(&mut self, player_id: PlayerId, state: PlayerState) {
        let time = self.playout.current().unwrap_or(0.0);
        if let Some(remote) = self.players.get_mut(&player_id) {
            remote.track.reset_to(time, u64::from(state.seq), state);
        }
    }

    /// Estados interpolados para renderizar em `now`. Chame uma vez por quadro (o relógio de
    /// reprodução e as correções suaves avançam aqui).
    pub fn sample(&mut self, now: Instant) -> impl Iterator<Item = (PlayerId, PlayerState)> + '_ {
        let render = self.playout.render_time(now);
        self.players.iter_mut().filter_map(move |(id, p)| {
            let t = match render {
                Some(t) => t,
                // Sem nenhum snapshot ainda: o último estado conhecido (se houver).
                None => return p.track.latest().map(|s| (*id, *s)),
            };
            p.track.sample(t).map(|s| (*id, s.state))
        })
    }

    /// Última posição conhecida de um jogador remoto.
    pub fn position(&self, player_id: PlayerId) -> Option<Vec3> {
        self.players
            .get(&player_id)
            .and_then(|p| p.track.latest())
            .map(|s| s.position)
    }

    /// Atraso e jitter medidos.
    pub fn stats(&self) -> PlayoutStats {
        self.playout.stats()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{Appearance, PlayerSnapshot, Vec3};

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
