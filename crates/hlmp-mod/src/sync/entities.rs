//! Criaturas e NPCs do servidor que estão na área de interesse do jogador.
//!
//! O servidor decide tudo (posição, ação, vida). O mod só guarda o que recebeu
//! (`EntitiesSpawned`/`EntitiesDespawned` no stream de controle, `ServerDatagram::Entities`
//! nos datagramas) e amostra um estado interpolado para os bonecos.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hlmp_protocol::{
    EntityAction, EntityId, EntityInfo, EntitySnapshot, EntityState, Vec3, Vitals,
};

use super::interp::InterpBuffer;

/// Limite de entidades guardadas (proteção contra um servidor que nunca manda `Despawned`).
pub const MAX_ENTITIES: usize = 1024;

#[derive(Debug)]
pub struct RemoteEntity {
    pub info: EntityInfo,
    pub buffer: InterpBuffer<EntityState>,
}

impl RemoteEntity {
    /// Posição mais recente conhecida.
    pub fn position(&self) -> Vec3 {
        self.buffer
            .latest()
            .map(|s| s.position)
            .unwrap_or(self.info.position)
    }

    pub fn is_dead(&self) -> bool {
        self.info.vitals.is_dead()
            || self
                .buffer
                .latest()
                .is_some_and(|s| s.action == EntityAction::Dead)
    }
}

#[derive(Debug)]
pub struct RemoteEntities {
    entities: BTreeMap<EntityId, RemoteEntity>,
    delay: Duration,
}

impl RemoteEntities {
    pub fn new(interpolation_delay: Duration) -> Self {
        Self {
            entities: BTreeMap::new(),
            delay: interpolation_delay,
        }
    }

    /// Entidade entrou na área de interesse. Devolve `false` se o limite foi atingido.
    pub fn spawn(&mut self, info: EntityInfo, now: Instant) -> bool {
        if self.entities.len() >= MAX_ENTITIES && !self.entities.contains_key(&info.entity) {
            return false;
        }
        let mut buffer = InterpBuffer::default();
        buffer.push(
            now,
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
            .insert(info.entity, RemoteEntity { info, buffer });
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
        for state in &snapshot.entities {
            if let Some(e) = self.entities.get_mut(&state.entity) {
                // Ordem = tick do servidor (+1 para vir depois do estado inicial do spawn).
                e.buffer.push(now, snapshot.tick.saturating_add(1), *state);
            }
        }
    }

    pub fn sample(&self, now: Instant) -> impl Iterator<Item = (EntityId, EntityState)> + '_ {
        let render_time = now.checked_sub(self.delay).unwrap_or(now);
        self.entities
            .iter()
            .filter_map(move |(id, e)| e.buffer.sample(render_time).map(|s| (*id, s)))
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
    use hlmp_protocol::{Disposition, EntityKind};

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
        let sampled: Vec<_> = es.sample(t0 + Duration::from_millis(50)).collect();
        assert_eq!(sampled.len(), 1);
        assert!((sampled[0].1.position.x - 25.0).abs() < 0.5);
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
