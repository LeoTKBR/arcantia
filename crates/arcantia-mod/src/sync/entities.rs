//! Criaturas e NPCs do servidor que estão na área de interesse do jogador.
//!
//! O servidor decide tudo (posição, ação, vida). O mod só guarda o que recebeu
//! (`EntitiesSpawned`/`EntitiesDespawned` no stream de controle, `ServerDatagram::Entities`
//! nos datagramas) e amostra um estado interpolado para os bonecos.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use arcantia_protocol::{
    EntityAction, EntityId, EntityInfo, EntitySnapshot, EntityState, Vec3, Vitals,
};

use super::interp::{Interpolate, Sample, Track};
use super::playout::{Playout, PlayoutStats};

/// Limite de entidades guardadas (proteção contra um servidor que nunca manda `Despawned`).
pub const MAX_ENTITIES: usize = 1024;

#[derive(Debug)]
pub struct RemoteEntity {
    pub info: EntityInfo,
    pub track: Track<EntityState>,
}

impl RemoteEntity {
    /// Posição mais recente conhecida.
    pub fn position(&self) -> Vec3 {
        self.track
            .latest()
            .map(|s| s.position)
            .unwrap_or(self.info.position)
    }

    pub fn is_dead(&self) -> bool {
        self.info.vitals.is_dead()
            || self
                .track
                .latest()
                .is_some_and(|s| s.action == EntityAction::Dead)
    }
}

#[derive(Debug)]
pub struct RemoteEntities {
    entities: BTreeMap<EntityId, RemoteEntity>,
    playout: Playout,
}

impl RemoteEntities {
    /// `interpolation_delay`: atraso inicial, até o jitter da rede ser medido.
    pub fn new(interpolation_delay: Duration) -> Self {
        Self {
            entities: BTreeMap::new(),
            playout: Playout::new(interpolation_delay),
        }
    }

    /// Ticks por segundo do servidor (do `Welcome`).
    pub fn set_tick_rate(&mut self, tick_rate: u16) {
        self.playout.set_tick_rate(tick_rate);
    }

    /// Entidade entrou na área de interesse. Devolve `false` se o limite foi atingido.
    pub fn spawn(&mut self, info: EntityInfo, _now: Instant) -> bool {
        if self.entities.len() >= MAX_ENTITIES && !self.entities.contains_key(&info.entity) {
            return false;
        }
        let mut track = Track::default();
        // Estado provisório no instante que está na tela: o primeiro datagrama o substitui.
        track.reset_to(
            self.playout.current().unwrap_or(0.0),
            0,
            EntityState {
                entity: info.entity,
                position: info.position,
                yaw: info.yaw,
                action: if info.vitals.is_dead() {
                    EntityAction::Dead
                } else {
                    EntityAction::Idle
                },
            },
        );
        self.entities
            .insert(info.entity, RemoteEntity { info, track });
        true
    }

    pub fn despawn(&mut self, entity: EntityId) -> Option<RemoteEntity> {
        self.entities.remove(&entity)
    }

    pub fn clear(&mut self) {
        self.entities.clear();
    }

    pub fn get(&self, entity: EntityId) -> Option<&RemoteEntity> {
        self.entities.get(&entity)
    }

    pub fn ids(&self) -> Vec<EntityId> {
        self.entities.keys().copied().collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &RemoteEntity> + '_ {
        self.entities.values()
    }

    pub fn infos(&self) -> impl Iterator<Item = &EntityInfo> + '_ {
        self.entities.values().map(|e| &e.info)
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Vida nova vinda do servidor (`Damaged`, `VitalsChanged`, `Died`).
    pub fn set_vitals(&mut self, entity: EntityId, vitals: Vitals) {
        if let Some(e) = self.entities.get_mut(&entity) {
            e.info.vitals = vitals;
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: &EntitySnapshot, now: Instant) {
        if self.playout.on_packet(snapshot.tick, now) {
            // Outro servidor (ou reiniciado): recomeça cada entidade do último estado.
            for e in self.entities.values_mut() {
                if let Some(last) = e.track.latest().copied() {
                    e.track.reset_to(0.0, 0, last);
                }
            }
        }
        let time = self.playout.tick_time(snapshot.tick);
        let tick_secs = self.playout.tick_secs();
        let render = self.playout.current();
        for state in &snapshot.entities {
            if let Some(e) = self.entities.get_mut(&state.entity) {
                if state.moving() {
                    // Parada até o tick anterior (paradas não vão a cada tick).
                    e.track.hold_rest(time - tick_secs, snapshot.tick);
                }
                // Ordem = tick do servidor (+1 para vir depois do estado inicial do spawn).
                e.track
                    .push(time, snapshot.tick.saturating_add(1), *state, render);
            }
        }
    }

    /// Estados a mostrar em `now`. Chame uma vez por quadro (o relógio avança aqui).
    pub fn sample(&mut self, now: Instant) -> impl Iterator<Item = (EntityId, EntityState)> + '_ {
        self.sample_motion(now).map(|(id, s)| (id, s.state))
    }

    /// Como [`Self::sample`], com a velocidade da curva (para a animação).
    pub fn sample_motion(
        &mut self,
        now: Instant,
    ) -> impl Iterator<Item = (EntityId, Sample<EntityState>)> + '_ {
        let render = self.playout.render_time(now);
        self.entities.iter_mut().filter_map(move |(id, e)| {
            let t = render.or_else(|| e.track.buffer().latest_time().map(|(t, _)| t))?;
            e.track.sample(t).map(|s| (*id, s))
        })
    }

    /// Atraso e jitter medidos.
    pub fn stats(&self) -> PlayoutStats {
        self.playout.stats()
    }

    /// NPC interativo vivo mais próximo de `from`, a até `max_distance` cm.
    pub fn nearest_interactive(&self, from: Vec3, max_distance: f32) -> Option<&EntityInfo> {
        self.entities
            .values()
            .filter(|e| e.info.interactive && !e.is_dead())
            .map(|e| (e.position().distance(from), e))
            .filter(|(d, _)| *d <= max_distance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| &e.info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{Disposition, EntityKind};

    pub(crate) fn info(id: EntityId, x: f32, interactive: bool) -> EntityInfo {
        EntityInfo {
            entity: id,
            kind: if interactive {
                EntityKind::Npc
            } else {
                EntityKind::Creature
            },
            name: format!("e{id}"),
            archetype: "NPC_Character".into(),
            level: 1,
            scale: 1.0,
            disposition: Disposition::Neutral,
            vitals: Vitals::full(100.0),
            position: Vec3::new(x, 0.0, 0.0),
            yaw: 0.0,
            interactive,
            attackable: !interactive,
        }
    }

    #[test]
    fn spawn_snapshot_and_despawn() {
        let t0 = Instant::now();
        let mut es = RemoteEntities::new(Duration::ZERO);
        assert!(es.spawn(info(1, 0.0, false), t0));
        let snap = EntitySnapshot {
            tick: 10,
            entities: vec![
                EntityState {
                    entity: 1,
                    position: Vec3::new(50.0, 0.0, 0.0),
                    yaw: 90.0,
                    action: EntityAction::Move,
                },
                EntityState {
                    entity: 99,
                    ..Default::default()
                },
            ],
        };
        es.apply_snapshot(&snap, t0 + Duration::from_millis(100));
        assert_eq!(es.get(1).unwrap().position(), Vec3::new(50.0, 0.0, 0.0));
        let sampled: Vec<_> = es.sample(t0 + Duration::from_millis(100)).collect();
        assert_eq!(sampled.len(), 1);
        assert!(es.despawn(1).is_some());
        assert!(es.is_empty());
    }

    #[test]
    fn nearest_interactive_ignores_far_dead_and_hostile() {
        let t0 = Instant::now();
        let mut es = RemoteEntities::new(Duration::ZERO);
        es.spawn(info(1, 100.0, true), t0);
        es.spawn(info(2, 50.0, false), t0);
        es.spawn(info(3, 5000.0, true), t0);
        es.spawn(info(4, 20.0, true), t0);
        es.set_vitals(
            4,
            Vitals {
                health: 0.0,
                max_health: 100.0,
            },
        );
        let near = es.nearest_interactive(Vec3::ZERO, 300.0).unwrap();
        assert_eq!(near.entity, 1);
        assert!(
            es.nearest_interactive(Vec3::new(-1000.0, 0.0, 0.0), 300.0)
                .is_none()
        );
    }

    #[test]
    fn capacity_is_enforced() {
        let t0 = Instant::now();
        let mut es = RemoteEntities::new(Duration::ZERO);
        for i in 0..MAX_ENTITIES as u32 {
            assert!(es.spawn(info(i, 0.0, false), t0));
        }
        assert!(!es.spawn(info(u32::MAX, 0.0, false), t0));
        assert!(
            es.spawn(info(0, 1.0, false), t0),
            "atualizar existente é permitido"
        );
    }
}
