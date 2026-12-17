//! Criaturas e NPCs do mundo — regras puras: criação a partir dos spawns de `content/`, IA
//! simples, dano, morte e reaparecimento. O mundo (`world/mod.rs`) decide **quem** a IA enxerga
//! (área de interesse) e aplica os ataques nos jogadores.
//!
//! IA ([`think`]):
//! - **hostil**: persegue o jogador vivo mais perto dentro de `aggro_radius`;
//! - **neutra**: só persegue quem a atacou;
//! - **amigável** e **NPC**: nunca atacam;
//! - várias atrás do mesmo jogador se espalham em volta dele ([`spread_out`]);
//! - passou do `leash_radius` (distância da casa) ⇒ desiste, volta para casa e se cura;
//! - ataca com a habilidade pronta de maior dano ao alcance, senão com o golpe básico
//!   (`damage`), respeitando as recargas;
//! - derrotada ⇒ fica como corpo por [`CORPSE_SECS`] e reaparece em casa depois de
//!   `respawn_secs` (do spawn ou da criatura), dividido por `[rates] spawn` ([`respawn_delay`]).
//!
//! O servidor não conhece o terreno: o movimento é em linha reta e o cliente ajusta ao chão.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use hlmp_protocol::{
    Disposition, EntityAction, EntityId, EntityInfo, EntityKind, EntityState, PlayerId, Vec3,
    Vitals,
};

use super::combat::{Cooldowns, Hit};
use super::rng::Rng;
use crate::content::{
    AbilityDef, Attitude, ContentPack, CreatureDef, DamageRange, GoldRange, LootDef, NpcDef,
    NpcRole, ShopItem,
};

/// Tempo que o corpo fica visível depois de derrotado.
pub const CORPSE_SECS: f64 = 5.0;
/// Menor espera para renascer quando o rate de spawn acelera: o corpo some, os clientes recebem o
/// `EntitiesDespawned` e só então a criatura volta (em casa, como uma nova).
pub const FASTEST_RESPAWN_SECS: f64 = CORPSE_SECS + 1.0;
/// Vida dos NPCs que podem ser atacados (`invulnerable = false`).
pub const NPC_HEALTH: f32 = 500.0;
/// Reaparecimento de NPCs derrotados, se o spawn não disser outro.
pub const NPC_RESPAWN_SECS: u32 = 60;
/// Id interno da recarga do golpe básico.
pub const BASIC_ATTACK: &str = "golpe_basico";
/// Recarga do golpe básico (s).
pub const BASIC_ATTACK_SECS: f32 = 2.0;
/// Alcance do golpe básico (cm) para escala 1.
pub const MELEE_RANGE: f32 = 250.0;
/// Distância (cm) considerada "chegou".
pub const ARRIVE_CM: f32 = 50.0;
/// Espaço entre criaturas que perseguem o mesmo jogador, em fração da soma dos alcances delas.
const PACK_SPACING: f32 = 0.35;
/// Criaturas no mesmo jogador que ainda se afastam umas das outras (limita o custo).
const MAX_PACK: usize = 32;
/// Distância máxima (cm) para falar/comprar com um NPC.
pub const INTERACT_RANGE: f32 = 500.0;

/// Dados fixos de um tipo de entidade (compartilhados entre as entidades do mesmo spawn).
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Id da criatura/NPC em `content/`.
    pub def_id: String,
    pub kind: EntityKind,
    pub name: String,
    pub archetype: String,
    pub level: u32,
    pub scale: f32,
    pub disposition: Disposition,
    pub max_health: f32,
    pub speed: f32,
    pub aggro_radius: f32,
    pub leash_radius: f32,
    pub damage: DamageRange,
    pub abilities: Vec<AbilityDef>,
    pub resistances: BTreeMap<String, f32>,
    pub loot: Vec<LootDef>,
    pub gold: GoldRange,
    pub experience: u32,
    pub respawn_secs: u32,
    pub attackable: bool,
    pub dialogue: Vec<String>,
    pub shop: Vec<ShopItem>,
}

fn disposition(a: Attitude) -> Disposition {
    match a {
        Attitude::Hostile => Disposition::Hostile,
        Attitude::Neutral => Disposition::Neutral,
        Attitude::Friendly => Disposition::Friendly,
    }
}

impl Profile {
    pub fn creature(c: &CreatureDef) -> Self {
        Self {
            def_id: c.id.clone(),
            kind: EntityKind::Creature,
            name: c.name.clone(),
            archetype: c.archetype.clone(),
            level: c.level,
            scale: c.scale,
            disposition: disposition(c.attitude),
            max_health: c.health,
            speed: c.speed,
            aggro_radius: c.aggro_radius,
            leash_radius: c.leash_radius,
            damage: c.damage,
            abilities: c.abilities.clone(),
            resistances: c.resistances.clone(),
            loot: c.loot.clone(),
            gold: c.gold,
            experience: c.experience,
            respawn_secs: c.respawn_secs,
            attackable: true,
            dialogue: Vec::new(),
            shop: Vec::new(),
        }
    }

    pub fn npc(n: &NpcDef) -> Self {
        Self {
            def_id: n.id.clone(),
            kind: EntityKind::Npc,
            name: n.name.clone(),
            archetype: n.archetype.clone(),
            level: 1,
            scale: 1.0,
            disposition: disposition(n.attitude),
            max_health: NPC_HEALTH,
            speed: 0.0,
            aggro_radius: 0.0,
            leash_radius: 0.0,
            damage: DamageRange { min: 0.0, max: 0.0 },
            abilities: Vec::new(),
            resistances: BTreeMap::new(),
            loot: Vec::new(),
            gold: GoldRange::default(),
            experience: 0,
            respawn_secs: NPC_RESPAWN_SECS,
            attackable: !n.invulnerable,
            dialogue: n.dialogue.clone(),
            shop: if n.role == NpcRole::Merchant {
                n.shop.clone()
            } else {
                Vec::new()
            },
        }
    }

    /// Tem falas ou loja.
    pub fn interactive(&self) -> bool {
        self.kind == EntityKind::Npc && (!self.dialogue.is_empty() || !self.shop.is_empty())
    }

    /// Pode atacar jogadores (criatura hostil ou neutra).
    pub fn fights(&self) -> bool {
        self.kind == EntityKind::Creature && self.disposition != Disposition::Friendly
    }

    pub fn melee_range(&self) -> f32 {
        MELEE_RANGE * self.scale.max(0.5)
    }

    pub fn resistance(&self, school: &str) -> f32 {
        self.resistances.get(school).copied().unwrap_or(0.0)
    }
}

/// O que a IA está fazendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ai {
    Idle,
    Chase(PlayerId),
    /// Voltando para casa (desistiu).
    Return,
}

/// Uma criatura ou NPC vivo no mundo.
#[derive(Debug, Clone)]
pub struct Entity {
    pub id: EntityId,
    pub profile: Arc<Profile>,
    pub spawn_id: String,
    pub home: Vec3,
    pub home_yaw: f32,
    pub position: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub action: EntityAction,
    pub ai: Ai,
    pub died_at: Option<f64>,
    /// Segundos até reaparecer, já com o rate de spawn aplicado.
    pub respawn_secs: f64,
    pub cooldowns: Cooldowns,
    /// Autor do último golpe (recebe XP e saque se for o golpe final).
    pub last_hit_by: Option<PlayerId>,
    /// Estado (posição/ação) mudou: vai no próximo datagrama.
    pub dirty: bool,
    /// Estoque restante dos itens com estoque limitado (loja).
    pub stock: BTreeMap<String, u32>,
}

impl Entity {
    pub fn new(
        id: EntityId,
        profile: Arc<Profile>,
        spawn_id: &str,
        home: Vec3,
        yaw: f32,
        respawn_secs: f64,
    ) -> Self {
        let stock = profile
            .shop
            .iter()
            .filter_map(|s| s.stock.map(|n| (s.item.clone(), n)))
            .collect();
        Self {
            id,
            health: profile.max_health,
            profile,
            spawn_id: spawn_id.to_owned(),
            home,
            home_yaw: yaw,
            position: home,
            yaw,
            action: EntityAction::Idle,
            ai: Ai::Idle,
            died_at: None,
            respawn_secs,
            cooldowns: Cooldowns::default(),
            last_hit_by: None,
            dirty: true,
            stock,
        }
    }

    pub fn alive(&self) -> bool {
        self.died_at.is_none()
    }

    /// Aparece para os jogadores: viva, ou corpo recente.
    pub fn visible(&self, now: f64) -> bool {
        match self.died_at {
            None => true,
            Some(t) => now - t < CORPSE_SECS.min(self.respawn_secs),
        }
    }

    pub fn vitals(&self) -> Vitals {
        Vitals {
            health: self.health,
            max_health: self.profile.max_health,
        }
    }

    pub fn info(&self) -> EntityInfo {
        let p = &self.profile;
        EntityInfo {
            entity: self.id,
            kind: p.kind,
            name: p.name.clone(),
            archetype: p.archetype.clone(),
            level: p.level,
            scale: p.scale,
            disposition: p.disposition,
            vitals: self.vitals(),
            position: self.position,
            yaw: self.yaw,
            interactive: p.interactive(),
            attackable: p.attackable,
        }
    }

    pub fn state(&self) -> EntityState {
        EntityState {
            entity: self.id,
            position: self.position,
            yaw: self.yaw,
            action: if self.alive() {
                self.action
            } else {
                EntityAction::Dead
            },
        }
    }

    /// Recebe dano de um jogador (ou do sistema). Provoca criaturas que lutam.
    pub fn take_damage(&mut self, amount: f32, attacker: Option<PlayerId>, now: f64) -> Hit {
        let none = Hit {
            applied: 0.0,
            died: false,
        };
        if !self.alive() || !self.profile.attackable || !amount.is_finite() || amount < 0.0 {
            return none;
        }
        let applied = amount.min(self.health);
        self.health = (self.health - applied).max(0.0);
        if attacker.is_some() {
            self.last_hit_by = attacker;
        }
        if self.health <= 0.0 {
            self.died_at = Some(now);
            self.ai = Ai::Idle;
            self.action = EntityAction::Dead;
            self.dirty = true;
            return Hit {
                applied,
                died: true,
            };
        }
        if let Some(player) = attacker
            && self.profile.fights()
            && self.ai != Ai::Return
        {
            self.ai = Ai::Chase(player);
        }
        Hit {
            applied,
            died: false,
        }
    }

    /// Item à venda (`None` = não vende).
    pub fn offer(&self, item: &str) -> Option<&ShopItem> {
        self.profile.shop.iter().find(|s| s.item == item)
    }

    /// Estoque de um item à venda (`None` = infinito).
    pub fn stock_of(&self, item: &str) -> Option<u32> {
        self.stock.get(item).copied()
    }

    fn set_action(&mut self, action: EntityAction) {
        if self.action != action {
            self.action = action;
            self.dirty = true;
        }
    }

    fn face(&mut self, to: Vec3) {
        let (dx, dy) = (to.x - self.position.x, to.y - self.position.y);
        if dx.abs() + dy.abs() > 1.0 {
            let yaw = dy.atan2(dx).to_degrees();
            if (yaw - self.yaw).abs() > 0.5 {
                self.yaw = yaw;
                self.dirty = true;
            }
        }
    }

    /// Anda até `goal` no máximo `step` cm, parando a `stop_at` cm dele. Retorna se chegou.
    fn step_towards(&mut self, goal: Vec3, step: f32, stop_at: f32) -> bool {
        self.face(goal);
        let dist = self.position.distance(goal);
        let to_go = dist - stop_at;
        if to_go <= 0.0 {
            return true;
        }
        let t = (step.max(0.0) / dist).min(to_go / dist);
        if t > 0.0 {
            self.position = self.position.lerp(goal, t);
            self.dirty = true;
        }
        step >= to_go
    }
}

/// Jogador como a IA o enxerga.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub player: PlayerId,
    pub position: Vec3,
}

/// O que a entidade percebe neste tick (montado pelo mundo).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sight {
    /// O alvo atual (se `Ai::Chase`), se ainda puder ser atacado.
    pub target: Option<Seen>,
    /// O jogador atacável mais perto dentro de `aggro_radius` (só consultado se hostil e parada).
    pub nearest: Option<Seen>,
}

/// Ataque decidido pela IA (o mundo aplica no jogador).
#[derive(Debug, Clone, PartialEq)]
pub struct Attack {
    pub player: PlayerId,
    /// Habilidade usada (`None` = golpe básico).
    pub ability: Option<String>,
    /// Dano base (antes de nível).
    pub damage: f32,
}

/// Evento da IA neste tick.
#[derive(Debug, Clone, PartialEq)]
pub enum AiEvent {
    Attack(Attack),
    /// Voltou para casa e recuperou a vida.
    Healed,
    /// Reapareceu depois de derrotada.
    Respawned,
}

/// Um passo da IA (`dt` em segundos).
pub fn think(e: &mut Entity, now: f64, dt: f32, sight: Sight, rng: &mut Rng) -> Option<AiEvent> {
    if let Some(died_at) = e.died_at {
        if now >= died_at + e.respawn_secs {
            e.died_at = None;
            e.health = e.profile.max_health;
            e.position = e.home;
            e.yaw = e.home_yaw;
            e.ai = Ai::Idle;
            e.action = EntityAction::Idle;
            e.last_hit_by = None;
            e.cooldowns.clear();
            e.dirty = true;
            return Some(AiEvent::Respawned);
        }
        return None;
    }
    if !e.profile.fights() {
        return None;
    }
    let step = e.profile.speed * dt;
    if e.ai != Ai::Return && e.position.distance(e.home) > e.profile.leash_radius {
        e.ai = Ai::Return;
    }
    match e.ai {
        Ai::Idle => {
            if e.profile.disposition == Disposition::Hostile
                && let Some(seen) = sight.nearest
                && seen.position.distance(e.position) <= e.profile.aggro_radius
            {
                e.ai = Ai::Chase(seen.player);
                e.face(seen.position);
                e.set_action(EntityAction::Move);
            } else {
                e.set_action(EntityAction::Idle);
            }
            None
        }
        Ai::Return => {
            e.set_action(EntityAction::Return);
            if e.step_towards(e.home, step, 0.0) || e.position.distance(e.home) <= ARRIVE_CM {
                e.position = e.home;
                e.yaw = e.home_yaw;
                e.ai = Ai::Idle;
                e.set_action(EntityAction::Idle);
                e.dirty = true;
                e.last_hit_by = None;
                let healed = e.health < e.profile.max_health;
                e.health = e.profile.max_health;
                return healed.then_some(AiEvent::Healed);
            }
            None
        }
        Ai::Chase(player) => {
            let Some(target) = sight.target.filter(|t| t.player == player) else {
                e.ai = if e.position.distance(e.home) > ARRIVE_CM {
                    Ai::Return
                } else {
                    Ai::Idle
                };
                e.set_action(EntityAction::Idle);
                return None;
            };
            e.face(target.position);
            let dist = e.position.distance(target.position);
            if let Some(attack) = choose_attack(e, dist, now, rng) {
                e.set_action(EntityAction::Attack);
                return Some(AiEvent::Attack(Attack {
                    player: target.player,
                    ..attack
                }));
            }
            let melee = e.profile.melee_range();
            if dist > melee * 0.8 {
                e.step_towards(target.position, step, melee * 0.8);
                e.set_action(EntityAction::Move);
            } else {
                e.set_action(EntityAction::Idle);
            }
            None
        }
    }
}

/// Afasta as criaturas em perseguição que estão uma em cima da outra, para elas cercarem o
/// jogador em vez de ocuparem o mesmo ponto. Sem efeito nas demais.
pub fn spread_out(entities: &mut [Entity], dt: f32) {
    let mut by_target: HashMap<PlayerId, Vec<usize>> = HashMap::new();
    for (i, e) in entities.iter().enumerate() {
        if let Ai::Chase(player) = e.ai
            && e.alive()
        {
            by_target.entry(player).or_default().push(i);
        }
    }
    for group in by_target.values_mut() {
        // Quem tem id menor fica no lugar; cada um olha só os vizinhos de um grupo limitado.
        group.truncate(MAX_PACK);
        for n in 1..group.len() {
            let (e, mut away) = (&entities[group[n]], (0.0f32, 0.0f32));
            for &other in &group[..n] {
                let other = &entities[other];
                let room = (e.profile.melee_range() + other.profile.melee_range()) * PACK_SPACING;
                let (dx, dy) = (
                    e.position.x - other.position.x,
                    e.position.y - other.position.y,
                );
                let dist = dx.hypot(dy);
                if dist >= room {
                    continue;
                }
                // No mesmo ponto não há direção: cada id sai para um lado.
                let (ux, uy) = if dist > 1.0 {
                    (dx / dist, dy / dist)
                } else {
                    let angle = e.id as f32 * 2.4;
                    (angle.cos(), angle.sin())
                };
                away.0 += ux * (room - dist);
                away.1 += uy * (room - dist);
            }
            let length = away.0.hypot(away.1);
            let step = (e.profile.speed * dt * 0.5).min(length);
            if step > 0.5 {
                let e = &mut entities[group[n]];
                e.position.x += away.0 / length * step;
                e.position.y += away.1 / length * step;
                e.dirty = true;
            }
        }
    }
}

/// Habilidade pronta de maior dano ao alcance; senão o golpe básico. Inicia a recarga.
fn choose_attack(e: &mut Entity, dist: f32, now: f64, rng: &mut Rng) -> Option<Attack> {
    let best = e
        .profile
        .abilities
        .iter()
        .filter(|a| a.damage > 0.0 && dist <= a.range && e.cooldowns.ready(&a.id, now))
        .max_by(|a, b| a.damage.total_cmp(&b.damage))
        .map(|a| (a.id.clone(), a.damage, a.cooldown_secs));
    if let Some((id, damage, cooldown)) = best {
        e.cooldowns.start(&id, now, cooldown);
        return Some(Attack {
            player: 0,
            ability: Some(id),
            damage,
        });
    }
    let d = e.profile.damage;
    if d.max > 0.0 && dist <= e.profile.melee_range() && e.cooldowns.ready(BASIC_ATTACK, now) {
        e.cooldowns.start(BASIC_ATTACK, now, BASIC_ATTACK_SECS);
        return Some(Attack {
            player: 0,
            ability: None,
            damage: rng.range_f32(d.min, d.max),
        });
    }
    None
}

/// Segundos até reaparecer com o rate de spawn: `respawn_secs / rate`. Acelerar nunca deixa a
/// espera menor que [`FASTEST_RESPAWN_SECS`], a não ser que o conteúdo já peça menos.
pub fn respawn_delay(respawn_secs: u32, rate: f64) -> f64 {
    let base = f64::from(respawn_secs);
    (base / rate).max(base.min(FASTEST_RESPAWN_SECS))
}

/// Posição na lista da entidade `id`. As de `content/` ficam em `id - 1`; as criadas por mods, onde
/// `mod_entities` diz.
pub fn index_of(
    entities: &[Entity],
    mod_entities: &HashMap<EntityId, usize>,
    id: EntityId,
) -> Option<usize> {
    let idx = match mod_entities.get(&id) {
        Some(&idx) => idx,
        None => (id as usize).checked_sub(1)?,
    };
    (entities.get(idx)?.id == id).then_some(idx)
}

/// Cria as entidades de todos os spawns habilitados. Ids começam em 1. Com `count > 1` e
/// `radius > 0`, as entidades se espalham uniformemente no círculo (padrão "girassol"), com
/// rotação sorteada. `spawn_rate` (`[rates] spawn`) acelera o renascimento das criaturas; NPCs
/// (lojas) mantêm o tempo do conteúdo.
pub fn spawn_all(pack: &ContentPack, spawn_rate: f64, rng: &mut Rng) -> Vec<Entity> {
    let mut profiles: BTreeMap<&str, Arc<Profile>> = BTreeMap::new();
    for c in pack.creatures.values() {
        profiles.insert(&c.id, Arc::new(Profile::creature(c)));
    }
    for n in pack.npcs.values() {
        profiles.insert(&n.id, Arc::new(Profile::npc(n)));
    }
    const GOLDEN_ANGLE: f32 = 2.399_963;
    let mut out = Vec::new();
    let mut next_id: EntityId = 1;
    for spawn in pack.spawns.values().filter(|s| s.enabled) {
        let Some(profile) = profiles.get(spawn.entity.as_str()) else {
            continue;
        };
        let [x, y, z] = spawn.position;
        let center = Vec3::new(x, y, z);
        let rate = match profile.kind {
            EntityKind::Creature => spawn_rate,
            EntityKind::Npc => 1.0,
        };
        let respawn = respawn_delay(spawn.respawn_secs.unwrap_or(profile.respawn_secs), rate);
        let rotation = rng.next_f32() * std::f32::consts::TAU;
        for i in 0..spawn.count {
            let home = if spawn.count > 1 && spawn.radius > 0.0 {
                let r = spawn.radius * ((i as f32 + 0.5) / spawn.count as f32).sqrt();
                let a = rotation + i as f32 * GOLDEN_ANGLE;
                Vec3::new(center.x + r * a.cos(), center.y + r * a.sin(), center.z)
            } else {
                center
            };
            out.push(Entity::new(
                next_id,
                profile.clone(),
                &spawn.id,
                home,
                spawn.yaw,
                respawn,
            ));
            next_id += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::SpawnDef;

    fn creature(attitude: Attitude) -> CreatureDef {
        CreatureDef {
            id: "lobo".into(),
            name: "Lobo".into(),
            archetype: "BP_Enemy_Character_C".into(),
            level: 3,
            health: 100.0,
            attitude,
            scale: 1.0,
            speed: 1000.0,
            aggro_radius: 1000.0,
            leash_radius: 3000.0,
            respawn_secs: 30,
            damage: DamageRange {
                min: 10.0,
                max: 10.0,
            },
            resistances: [("fogo".to_owned(), 0.5)].into(),
            abilities: vec![AbilityDef {
                id: "uivo".into(),
                name: "Uivo".into(),
                damage: 40.0,
                range: 800.0,
                cooldown_secs: 10.0,
                school: "fisico".into(),
            }],
            loot: Vec::new(),
            gold: GoldRange::default(),
            experience: 50,
            tags: Vec::new(),
        }
    }

    fn entity(attitude: Attitude) -> Entity {
        Entity::new(
            1,
            Arc::new(Profile::creature(&creature(attitude))),
            "s",
            Vec3::ZERO,
            0.0,
            30.0,
        )
    }

    fn seen(x: f32) -> Option<Seen> {
        Some(Seen {
            player: 7,
            position: Vec3::new(x, 0.0, 0.0),
        })
    }

    #[test]
    fn hostile_aggroes_chases_and_attacks() {
        let mut e = entity(Attitude::Hostile);
        let mut rng = Rng::new(1);
        // Longe demais: nada.
        let far = Sight {
            target: None,
            nearest: seen(1500.0),
        };
        assert_eq!(think(&mut e, 0.0, 0.05, far, &mut rng), None);
        assert_eq!(e.ai, Ai::Idle);
        // Dentro do aggro: persegue.
        let near = Sight {
            target: None,
            nearest: seen(900.0),
        };
        think(&mut e, 0.0, 0.05, near, &mut rng);
        assert_eq!(e.ai, Ai::Chase(7));
        // Ao alcance da habilidade (800): usa a habilidade (maior dano).
        let chase = Sight {
            target: seen(700.0),
            nearest: None,
        };
        match think(&mut e, 0.1, 0.05, chase, &mut rng) {
            Some(AiEvent::Attack(a)) => {
                assert_eq!(
                    (a.player, a.ability.as_deref(), a.damage),
                    (7, Some("uivo"), 40.0)
                );
            }
            other => panic!("{other:?}"),
        }
        // Habilidade em recarga e longe do golpe básico: anda até o alvo.
        let before = e.position;
        assert_eq!(think(&mut e, 0.2, 0.05, chase, &mut rng), None);
        assert_eq!(e.action, EntityAction::Move);
        assert!(
            (e.position.x - before.x - 50.0).abs() < 1e-3,
            "{:?}",
            e.position
        );
        // Colado no alvo: golpe básico.
        let close = Sight {
            target: Some(Seen {
                player: 7,
                position: Vec3::new(e.position.x + 100.0, 0.0, 0.0),
            }),
            nearest: None,
        };
        match think(&mut e, 0.3, 0.05, close, &mut rng) {
            Some(AiEvent::Attack(a)) => assert_eq!((a.ability, a.damage), (None, 10.0)),
            other => panic!("{other:?}"),
        }
        assert_eq!(think(&mut e, 0.4, 0.05, close, &mut rng), None, "recarga");
        assert!(think(&mut e, 2.4, 0.05, close, &mut rng).is_some());
    }

    #[test]
    fn a_pack_spreads_around_the_target() {
        let mut pack: Vec<Entity> = (1..=4)
            .map(|id| {
                let mut e = entity(Attitude::Hostile);
                (e.id, e.ai) = (id, Ai::Chase(7));
                e
            })
            .collect();
        let mut idle = entity(Attitude::Hostile);
        idle.id = 9;
        pack.push(idle);
        for _ in 0..100 {
            spread_out(&mut pack, 0.05);
        }
        for a in 0..4 {
            for b in 0..a {
                let gap = pack[a].position.distance(pack[b].position);
                assert!(gap > MELEE_RANGE * 0.6, "{a} e {b} a {gap} cm");
            }
        }
        assert_eq!(pack[0].position, Vec3::ZERO, "a primeira fica no lugar");
        assert_eq!(pack[4].position, Vec3::ZERO, "parada não é empurrada");
    }

    #[test]
    fn neutral_only_retaliates_and_friendly_never_fights() {
        let mut rng = Rng::new(2);
        let mut n = entity(Attitude::Neutral);
        let near = Sight {
            target: None,
            nearest: seen(100.0),
        };
        think(&mut n, 0.0, 0.05, near, &mut rng);
        assert_eq!(n.ai, Ai::Idle, "neutra ignora quem passa");
        n.take_damage(5.0, Some(7), 0.0);
        assert_eq!(n.ai, Ai::Chase(7), "neutra revida");

        let mut f = entity(Attitude::Friendly);
        f.take_damage(5.0, Some(7), 0.0);
        assert_eq!(f.ai, Ai::Idle);
        let target = Sight {
            target: seen(10.0),
            nearest: seen(10.0),
        };
        assert_eq!(think(&mut f, 0.0, 0.05, target, &mut rng), None);
    }

    #[test]
    fn leash_returns_home_and_heals() {
        let mut rng = Rng::new(3);
        let mut e = entity(Attitude::Hostile);
        e.take_damage(60.0, Some(7), 0.0);
        e.position = Vec3::new(3100.0, 0.0, 0.0);
        let chase = Sight {
            target: seen(3200.0),
            nearest: None,
        };
        assert_eq!(think(&mut e, 1.0, 0.05, chase, &mut rng), None);
        assert_eq!((e.ai, e.action), (Ai::Return, EntityAction::Return));
        // Ataques durante a volta não fazem a criatura virar de novo.
        e.take_damage(1.0, Some(7), 1.0);
        assert_eq!(e.ai, Ai::Return);
        let mut healed = false;
        for i in 0..100 {
            if let Some(ev) = think(&mut e, 1.0 + f64::from(i) * 0.05, 0.05, chase, &mut rng) {
                assert_eq!(ev, AiEvent::Healed);
                healed = true;
                break;
            }
        }
        assert!(healed);
        assert_eq!((e.position, e.health, e.ai), (Vec3::ZERO, 100.0, Ai::Idle));
    }

    #[test]
    fn lost_target_gives_up() {
        let mut rng = Rng::new(4);
        let mut e = entity(Attitude::Hostile);
        e.ai = Ai::Chase(7);
        think(&mut e, 0.0, 0.05, Sight::default(), &mut rng);
        assert_eq!(e.ai, Ai::Idle, "em casa: fica parada");
        e.ai = Ai::Chase(7);
        e.position = Vec3::new(500.0, 0.0, 0.0);
        think(&mut e, 0.0, 0.05, Sight::default(), &mut rng);
        assert_eq!(e.ai, Ai::Return);
    }

    #[test]
    fn death_corpse_and_respawn() {
        let mut rng = Rng::new(5);
        let mut e = entity(Attitude::Hostile);
        e.position = Vec3::new(100.0, 0.0, 0.0);
        let hit = e.take_damage(500.0, Some(9), 10.0);
        assert_eq!(
            hit,
            Hit {
                applied: 100.0,
                died: true
            }
        );
        assert_eq!(e.last_hit_by, Some(9));
        assert_eq!(e.state().action, EntityAction::Dead);
        assert_eq!(e.take_damage(5.0, Some(1), 10.5).applied, 0.0);
        assert!(
            e.visible(12.0) && !e.visible(16.0),
            "corpo some depois de 5 s"
        );
        assert_eq!(think(&mut e, 20.0, 0.05, Sight::default(), &mut rng), None);
        assert_eq!(
            think(&mut e, 40.0, 0.05, Sight::default(), &mut rng),
            Some(AiEvent::Respawned)
        );
        assert!(e.alive() && e.visible(40.0));
        assert_eq!(
            (e.position, e.health, e.last_hit_by),
            (Vec3::ZERO, 100.0, None)
        );
    }

    #[test]
    fn npcs_never_fight_and_can_be_invulnerable() {
        let npc = NpcDef {
            id: "vendedora".into(),
            name: "Vendedora".into(),
            archetype: "NPC_Character".into(),
            role: NpcRole::Merchant,
            attitude: Attitude::Hostile,
            dialogue: vec!["Olá".into()],
            shop: vec![ShopItem {
                item: "pocao".into(),
                price: 10,
                stock: Some(3),
            }],
            invulnerable: true,
            tags: Vec::new(),
        };
        let p = Arc::new(Profile::npc(&npc));
        assert!(p.interactive() && !p.fights() && !p.attackable);
        let mut e = Entity::new(1, p, "s", Vec3::ZERO, 0.0, 60.0);
        assert_eq!(e.take_damage(100.0, Some(1), 0.0).applied, 0.0);
        assert_eq!(e.stock_of("pocao"), Some(3));
        assert!(e.offer("pocao").is_some() && e.offer("outro").is_none());
        let mut rng = Rng::new(6);
        let s = Sight {
            target: seen(10.0),
            nearest: seen(10.0),
        };
        assert_eq!(think(&mut e, 0.0, 0.05, s, &mut rng), None);
        assert!(e.info().interactive && !e.info().attackable);
    }

    #[test]
    fn spawn_rate_changes_the_respawn_delay() {
        assert_eq!(respawn_delay(300, 1.0), 300.0);
        assert_eq!(respawn_delay(300, 2.0), 150.0);
        assert_eq!(respawn_delay(300, 0.5), 600.0);
        assert_eq!(
            respawn_delay(300, 100.0),
            FASTEST_RESPAWN_SECS,
            "o corpo some antes"
        );
        assert_eq!(respawn_delay(3, 1.0), 3.0, "conteúdo já pedia menos");
        assert_eq!(respawn_delay(3, 10.0), 3.0);
        assert_eq!(respawn_delay(0, 2.0), 0.0);
    }

    #[test]
    fn npc_respawn_ignores_the_spawn_rate() {
        let mut pack = ContentPack::default();
        pack.npcs.insert(
            "guarda".into(),
            NpcDef {
                id: "guarda".into(),
                name: "Guarda".into(),
                archetype: "NPC_Character".into(),
                role: NpcRole::Merchant,
                attitude: Attitude::Friendly,
                dialogue: Vec::new(),
                shop: Vec::new(),
                invulnerable: false,
                tags: Vec::new(),
            },
        );
        pack.spawns.insert(
            "g".into(),
            SpawnDef {
                id: "g".into(),
                entity: "guarda".into(),
                position: [0.0; 3],
                yaw: 0.0,
                count: 1,
                radius: 0.0,
                respawn_secs: None,
                enabled: true,
            },
        );
        let all = spawn_all(&pack, 10.0, &mut Rng::new(1));
        assert_eq!(all[0].respawn_secs, f64::from(NPC_RESPAWN_SECS));
    }

    #[test]
    fn spawns_spread_inside_radius() {
        let mut pack = ContentPack::default();
        pack.creatures
            .insert("lobo".into(), creature(Attitude::Hostile));
        let spawn = |id: &str, count, radius, enabled| SpawnDef {
            id: id.into(),
            entity: "lobo".into(),
            position: [1000.0, 2000.0, 30.0],
            yaw: 90.0,
            count,
            radius,
            respawn_secs: Some(5),
            enabled,
        };
        pack.spawns.insert("a".into(), spawn("a", 10, 500.0, true));
        pack.spawns.insert("b".into(), spawn("b", 1, 0.0, true));
        pack.spawns.insert("c".into(), spawn("c", 4, 0.0, false));
        let all = spawn_all(&pack, 1.0, &mut Rng::new(8));
        assert_eq!(all.len(), 11);
        let ids: Vec<_> = all.iter().map(|e| e.id).collect();
        assert_eq!(ids, (1..=11).collect::<Vec<_>>());
        let center = Vec3::new(1000.0, 2000.0, 30.0);
        let spread: Vec<_> = all.iter().filter(|e| e.spawn_id == "a").collect();
        assert!(
            spread
                .iter()
                .all(|e| e.home.distance(center) <= 500.0 + 1e-2)
        );
        assert!(
            spread
                .windows(2)
                .all(|w| w[0].home.distance(w[1].home) > 1.0)
        );
        assert!(
            all.iter()
                .all(|e| e.respawn_secs == 5.0 && e.home_yaw == 90.0)
        );
        // O rate muda só a espera: mesma quantidade, no dobro do tempo com 0.5.
        let slow = spawn_all(&pack, 0.5, &mut Rng::new(8));
        assert_eq!(slow.len(), all.len());
        assert!(slow.iter().all(|e| e.respawn_secs == 10.0));
        assert_eq!(all.iter().find(|e| e.spawn_id == "b").unwrap().home, center);
    }
}
