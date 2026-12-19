//! Montagem dos datagramas de estado de cada tick (jogadores e entidades), com orçamento.
//!
//! - **Jogadores:** cada observador recebe os vizinhos da área de interesse; quem não mudou
//!   (parado: mesma posição, rotação, velocidade e modo) não ocupa espaço, exceto uma vez por
//!   segundo (escalonado pelo id, para não juntar todos no mesmo tick) — um datagrama perdido não
//!   deixa ninguém no lugar errado por mais de 1 s.
//! - **Entidades:** vão as que mudaram neste tick e, uma vez por segundo, cada uma (escalonado).
//!   Se passar de [`ENTITY_DATAGRAMS_PER_TICK`] datagramas, metade do orçamento vai para as mais
//!   perto e a outra metade gira entre as demais (todas acabam sendo atualizadas).
//! - Os vetores de montagem são reaproveitados entre ticks (sem alocação por jogador por tick);
//!   a área de interesse dos jogadores ([`Visibility`]) também mora aqui, com os buffers dela.
//!
//! Puro: quem envia é o mundo (`World::send_player_snapshots`/`send_entity_states`).

use std::collections::HashMap;

use arcantia_protocol::{EntityId, EntityState, PlayerId, PlayerSnapshot, PlayerState, Vec3};

use super::interest::Visibility;

/// Jogadores por datagrama de snapshot (ver teste em `arcantia-protocol::codec`).
pub const PLAYERS_PER_DATAGRAM: usize = 16;
/// Entidades por datagrama (ver teste em `arcantia-protocol::codec`).
pub const ENTITIES_PER_DATAGRAM: usize = 32;
/// Datagramas de entidades por jogador por tick (128 estados). Com o padrão
/// (`max_visible_entities = 64`) nunca é atingido.
pub const ENTITY_DATAGRAMS_PER_TICK: usize = 4;

/// Mudança mínima que conta como "andou" (cm, graus, cm/s).
const MOVED_CM: f32 = 0.5;
const TURNED_DEG: f32 = 0.5;
const SPEED_CHANGED: f32 = 1.0;

/// O estado mudou de um jeito visível desde `before`?
pub fn changed(before: &PlayerState, now: &PlayerState) -> bool {
    let turn = (now.rotation.yaw - before.rotation.yaw + 180.0).rem_euclid(360.0) - 180.0;
    before.position.distance(now.position) >= MOVED_CM
        || turn.abs() >= TURNED_DEG
        || (now.rotation.pitch - before.rotation.pitch).abs() >= TURNED_DEG
        || before.velocity.distance(now.velocity) >= SPEED_CHANGED
        || before.movement != now.movement
        || before.flags != now.flags
}

/// Tick em que `id` recebe a atualização completa do segundo (`ticks_per_second` ≥ 1).
pub fn refresh_due(tick: u64, id: u32, ticks_per_second: u64) -> bool {
    (tick + u64::from(id)).is_multiple_of(ticks_per_second.max(1))
}

/// Estado e buffers da replicação, guardados entre ticks.
#[derive(Debug, Default)]
pub struct Replicator {
    /// Último estado de cada jogador que foi para os datagramas (para saber se mudou) e o último
    /// tick em que ele estava no mundo.
    sent: HashMap<PlayerId, (PlayerState, u64)>,
    /// Jogadores do tick, na ordem do mundo: (id, estado, vai nos snapshots).
    roster: Vec<(PlayerId, Option<PlayerState>, bool)>,
    positions: Vec<Option<Vec3>>,
    visibility: Visibility,
    players: Vec<PlayerSnapshot>,
    entities: Vec<(f32, EntityState)>,
}

impl Replicator {
    /// Início do tick: guarda os jogadores (`id`, posição conhecida, estado) na ordem em que o
    /// mundo vai percorrê-los, decide quem vai nos snapshots (parados, 1×/s) e calcula a área de
    /// interesse (`radius`, no máximo `cap` vizinhos).
    pub fn begin_players(
        &mut self,
        tick: u64,
        ticks_per_second: u64,
        radius: f32,
        cap: usize,
        players: impl Iterator<Item = (PlayerId, Option<Vec3>, Option<PlayerState>)>,
    ) {
        self.roster.clear();
        self.positions.clear();
        let mut with_state = 0;
        for (id, position, state) in players {
            let due = state.is_some_and(|state| {
                with_state += 1;
                let entry = self.sent.entry(id).or_insert((state, tick));
                let moved = entry.1 == tick || changed(&entry.0, &state);
                let due = moved || refresh_due(tick, id, ticks_per_second);
                if due {
                    entry.0 = state;
                }
                entry.1 = tick;
                due
            });
            self.roster.push((id, state, due));
            self.positions.push(position);
        }
        // Quem saiu: esquece.
        if self.sent.len() > with_state {
            self.sent.retain(|_, (_, seen)| *seen == tick);
        }
        self.visibility.compute(&self.positions, radius, cap);
    }

    /// Quem recebeu os estados de `player` no último [`Self::begin_players`] (o inverso da área
    /// de interesse): os destinatários dos eventos dele que não estão envolvidos. Quem entrou
    /// depois desse tick ainda não vê ninguém; quem saiu é ignorado por quem envia.
    pub fn watchers_of(&self, player: PlayerId) -> impl Iterator<Item = PlayerId> + '_ {
        // O mundo percorre os jogadores em ordem de id (`BTreeMap`); a busca linear cobre
        // qualquer outra ordem.
        let index = match self.roster.binary_search_by_key(&player, |r| r.0) {
            Ok(i) => Some(i),
            Err(_) => self.roster.iter().position(|r| r.0 == player),
        };
        index
            .into_iter()
            .flat_map(|i| self.visibility.watchers(i))
            .filter_map(|o| self.roster.get(o).map(|r| r.0))
    }

    /// Snapshots do observador `index` (posição na ordem de [`Self::begin_players`]), já
    /// fatiados em datagramas de até [`PLAYERS_PER_DATAGRAM`]: `send` recebe cada fatia.
    pub fn players_for(&mut self, index: usize, mut send: impl FnMut(&[PlayerSnapshot])) {
        self.players.clear();
        let roster = &self.roster;
        self.players.extend(
            self.visibility
                .of(index)
                .filter_map(|j| match roster.get(j) {
                    Some(&(player_id, Some(state), true)) => {
                        Some(PlayerSnapshot { player_id, state })
                    }
                    _ => None,
                }),
        );
        for chunk in self.players.chunks(PLAYERS_PER_DATAGRAM) {
            send(chunk);
        }
    }

    /// Estados de entidades a mandar a um observador em `at`. `known` = (estado, mudou neste
    /// tick). Respeita o orçamento de datagramas; `send` recebe cada fatia.
    pub fn entities_for(
        &mut self,
        tick: u64,
        ticks_per_second: u64,
        at: Vec3,
        known: impl Iterator<Item = (EntityState, bool)>,
        mut send: impl FnMut(&[EntityState]),
    ) {
        self.entities.clear();
        self.entities.extend(
            known
                .filter(|(state, dirty)| {
                    *dirty || refresh_due(tick, state.entity, ticks_per_second)
                })
                .map(|(state, _)| {
                    let d2 = (state.position.x - at.x).powi(2)
                        + (state.position.y - at.y).powi(2)
                        + (state.position.z - at.z).powi(2);
                    (d2, state)
                }),
        );
        let budget = ENTITY_DATAGRAMS_PER_TICK * ENTITIES_PER_DATAGRAM;
        if self.entities.len() > budget {
            prioritize(&mut self.entities, budget, tick);
        }
        let mut chunk: [EntityState; ENTITIES_PER_DATAGRAM] =
            [EntityState::default(); ENTITIES_PER_DATAGRAM];
        for group in self.entities.chunks(ENTITIES_PER_DATAGRAM) {
            for (slot, (_, state)) in chunk.iter_mut().zip(group) {
                *slot = *state;
            }
            send(&chunk[..group.len()]);
        }
    }
}

/// Deixa em `items[..budget]` o que vai neste tick: a metade mais perto e, da outra metade, uma
/// janela que gira a cada tick entre as demais (rodízio justo, sem guardar estado por entidade).
fn prioritize(items: &mut Vec<(f32, EntityState)>, budget: usize, tick: u64) {
    let near = budget / 2;
    items.select_nth_unstable_by(near, |a, b| {
        a.0.total_cmp(&b.0).then(a.1.entity.cmp(&b.1.entity))
    });
    // O resto em ordem estável (por id) para o rodízio não depender da ordem anterior.
    items[near..].sort_unstable_by_key(|(_, s)| s.entity);
    let rest = items.len() - near;
    let window = budget - near;
    let start = (tick as usize).wrapping_mul(window) % rest;
    items[near..].rotate_left(start);
    items.truncate(budget);
}

/// Id da entidade que um estado descreve (atalho para testes e para o mundo).
pub fn entity_of(state: &EntityState) -> EntityId {
    state.entity
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{EntityAction, MovementMode};
    use std::collections::BTreeSet;

    fn ps(x: f32) -> PlayerState {
        PlayerState {
            position: Vec3::new(x, 0.0, 0.0),
            movement: MovementMode::Jog,
            ..Default::default()
        }
    }

    #[test]
    fn idle_players_are_sent_once_per_second() {
        let mut r = Replicator::default();
        let mut sent = Vec::new();
        for tick in 1..=40u64 {
            // Jogador 1 parado; jogador 2 andando; o 3 observa os dois.
            let states = [(1, ps(0.0)), (2, ps(tick as f32 * 10.0)), (3, ps(-100.0))];
            r.begin_players(
                tick,
                20,
                20_000.0,
                64,
                states
                    .iter()
                    .map(|&(id, s)| (id, Some(s.position), Some(s))),
            );
            r.players_for(2, |chunk| {
                sent.extend(chunk.iter().map(|p| (tick, p.player_id)))
            });
        }
        let idle: Vec<u64> = sent
            .iter()
            .filter(|(_, id)| *id == 1)
            .map(|(t, _)| *t)
            .collect();
        assert_eq!(idle, [1, 19, 39], "primeira vez e depois uma por segundo");
        assert_eq!(sent.iter().filter(|(_, id)| *id == 2).count(), 40);
    }

    #[test]
    fn crowded_entities_respect_the_budget_and_all_get_their_turn() {
        let mut r = Replicator::default();
        let budget = ENTITY_DATAGRAMS_PER_TICK * ENTITIES_PER_DATAGRAM;
        let all: Vec<EntityState> = (1..=500u32)
            .map(|id| EntityState {
                entity: id,
                position: Vec3::new(id as f32 * 100.0, 0.0, 0.0),
                yaw: 0.0,
                action: EntityAction::Move,
            })
            .collect();
        let mut seen = BTreeSet::new();
        for tick in 0..20u64 {
            let mut datagrams = 0;
            let mut this_tick = Vec::new();
            r.entities_for(
                tick,
                20,
                Vec3::ZERO,
                all.iter().map(|s| (*s, true)),
                |chunk| {
                    datagrams += 1;
                    assert!(chunk.len() <= ENTITIES_PER_DATAGRAM);
                    this_tick.extend(chunk.iter().map(entity_of));
                },
            );
            assert_eq!(datagrams, ENTITY_DATAGRAMS_PER_TICK);
            assert_eq!(this_tick.len(), budget);
            // As mais perto vão sempre.
            for id in 1..=(budget / 2) as u32 {
                assert!(this_tick.contains(&id), "tick {tick}: faltou {id}");
            }
            seen.extend(this_tick);
        }
        assert_eq!(seen.len(), 500, "rodízio cobre todas em 1 s");
    }

    #[test]
    fn unchanged_entities_wait_for_their_refresh_tick() {
        let mut r = Replicator::default();
        let still = EntityState {
            entity: 3,
            ..Default::default()
        };
        let mut ticks = Vec::new();
        for tick in 0..40u64 {
            r.entities_for(tick, 20, Vec3::ZERO, [(still, false)].into_iter(), |_| {
                ticks.push(tick)
            });
        }
        assert_eq!(ticks, [17, 37]);
    }
}
