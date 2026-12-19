//! Criaturas e NPCs do mundo — regras puras: criação a partir dos spawns de `content/`, IA
//! simples, dano, morte e reaparecimento. O mundo (`world/mod.rs`) decide **quem** a IA enxerga
//! (área de interesse) e aplica os ataques nos jogadores.
//!
//! IA ([`think`]):
//! - **hostil**: persegue o jogador vivo mais perto dentro de `aggro_radius`;
//! - **neutra**: só persegue quem a atacou;
//! - **amigável** e **NPC**: nunca atacam;
//! - várias atrás do mesmo jogador se espalham em volta dele ([`spread_out`]);
//! - movimento por *steering*: aceleração e giro limitados ([`ACCEL_SECS`], [`TURN_RATE`]),
//!   frenagem na chegada, margem entre parar perto do alvo e voltar a andar ([`CHASE_STOP`],
//!   [`CHASE_RESUME`]) e entre "andando" e "parada" ([`MOVING_ON`], [`MOVING_OFF`]): nada de
//!   giro instantâneo nem pisca andar↔parar no cliente;
//! - paradas procuram alvo [`DECISION_HZ`] vezes por segundo ([`scan_due`]), não a cada tick;
//! - passou do `leash_radius` (distância da casa) ⇒ desiste, volta para casa e se cura;
//! - ataca com a habilidade pronta de maior dano ao alcance, senão com o golpe básico
//!   (`damage`), respeitando as recargas;
//! - derrotada ⇒ fica como corpo por [`CORPSE_SECS`] e reaparece em casa depois de
//!   `respawn_secs` (do spawn ou da criatura), dividido por `[rates] spawn` ([`respawn_delay`]).
//!
//! O servidor não conhece o terreno: o movimento é em linha reta e o cliente ajusta ao chão.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use arcantia_protocol::{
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
/// Peso da separação do bando na velocidade desejada (fração da velocidade máxima).
const SEPARATION_GAIN: f32 = 0.6;
/// Procuras de alvo por segundo das criaturas paradas (consulta à grade de jogadores).
pub const DECISION_HZ: u64 = 4;
/// Tempo (s) para ir de parada à velocidade máxima, e para frear.
pub const ACCEL_SECS: f32 = 0.3;
/// Giro máximo (graus/s): 18° por tick a 20 Hz.
pub const TURN_RATE: f32 = 360.0;
/// Velocidade (cm/s) a partir da qual a criatura passa a "andar" ...
pub const MOVING_ON: f32 = 40.0;
/// ... e abaixo da qual volta a "parada" (a margem evita o pisca).
pub const MOVING_OFF: f32 = 15.0;
/// Tempo mínimo (s) num estado andando/parada antes de trocar, a não ser que a velocidade deixe
/// claro (parou de vez, ou passou de `2 × MOVING_ON`).
const MIN_DWELL_SECS: f64 = 0.25;
/// Abaixo disto (cm/s), sem querer andar, a criatura para de vez.
const STOPPED_CM_S: f32 = 5.0;
/// A perseguição para a esta fração do alcance do golpe...
pub const CHASE_STOP: f32 = 0.7;
/// ... e só volta a andar quando o alvo passa desta fração.
pub const CHASE_RESUME: f32 = 0.95;
/// Por quanto tempo (s) a ação `Attack` fica visível se a criatura não sair andando.
const ATTACK_SHOW_SECS: f64 = 0.5;
/// Peso de cada medição na velocidade estimada do alvo (as posições chegam a 30 Hz e o tick é
/// de 20 Hz: a medição crua oscila).
const TARGET_SMOOTHING: f32 = 0.3;
/// Acima disto (cm/s) o alvo teleportou: não é velocidade para acompanhar.
const MAX_TARGET_SPEED: f32 = 3_000.0;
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
    /// Velocidade atual (cm/s), com aceleração limitada.
    pub velocity: Vec3,
    /// Chegou perto do alvo e parou (só volta a andar além de [`CHASE_RESUME`]).
    engaged: bool,
    /// Empurrão da separação do bando (módulo até 1), calculado por [`spread_out`].
    separation: Vec3,
    /// Até quando (s) a ação `Attack` fica visível.
    attack_until: f64,
    /// Andando (para a animação; o ataque não muda isto) e desde quando (s), ver
    /// [`MIN_DWELL_SECS`].
    walking: bool,
    moving_since: f64,
    /// Velocidade que ela quer ter agora (cm/s): parar só conta quando ela também quer parar.
    wants: f32,
    /// Alvo seguido: última posição vista e a velocidade estimada dele (cm/s).
    pursuit: Option<(PlayerId, Vec3, Vec3)>,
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
            velocity: Vec3::ZERO,
            engaged: false,
            separation: Vec3::ZERO,
            attack_until: 0.0,
            walking: false,
            moving_since: 0.0,
            wants: 0.0,
            pursuit: None,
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

    /// Parada de verdade (ação `Idle` e sem velocidade residual): a IA pode pular este tick.
    pub fn at_rest(&self) -> bool {
        self.action == EntityAction::Idle && self.velocity == Vec3::ZERO
    }

    /// Gira no máximo `max_deg` graus em direção a `yaw`, pelo menor arco.
    fn turn_towards(&mut self, yaw: f32, max_deg: f32) {
        let delta = angle_delta(self.yaw, yaw);
        if delta.abs() > 0.5 {
            self.yaw = normalize_yaw(self.yaw + delta.clamp(-max_deg, max_deg));
            self.dirty = true;
        }
    }

    /// Leva a velocidade até `desired` com aceleração limitada ([`ACCEL_SECS`]), anda, e vira
    /// (no máximo [`TURN_RATE`]) para onde está indo ou, parada, para `face`.
    fn steer(&mut self, desired: Vec3, dt: f32, face: Option<Vec3>) {
        let speed = self.profile.speed.max(1.0);
        let desired = clamp_length(desired, speed);
        self.wants = length(desired);
        let dv = clamp_length(sub(desired, self.velocity), speed / ACCEL_SECS * dt);
        self.velocity = add(self.velocity, dv);
        if desired == Vec3::ZERO && length(self.velocity) < STOPPED_CM_S {
            self.velocity = Vec3::ZERO;
        }
        let step = scale(self.velocity, dt);
        if length(step) > 0.01 {
            self.position = add(self.position, step);
            self.dirty = true;
        }
        let (vx, vy) = (self.velocity.x, self.velocity.y);
        let heading = if vx.hypot(vy) > MOVING_OFF {
            Some(vy.atan2(vx).to_degrees())
        } else {
            face.and_then(|to| {
                let (dx, dy) = (to.x - self.position.x, to.y - self.position.y);
                (dx.abs() + dy.abs() > 1.0).then(|| dy.atan2(dx).to_degrees())
            })
        };
        if let Some(heading) = heading {
            self.turn_towards(heading, TURN_RATE * dt);
        }
    }

    /// Ação que mostra o movimento atual, com margem entre começar ([`MOVING_ON`]) e parar
    /// ([`MOVING_OFF`]) de andar: sem pisca andar↔parar. O ataque fica visível por
    /// [`ATTACK_SHOW_SECS`] se ela não sair andando.
    fn motion_action(&mut self, now: f64) {
        let speed = length(self.velocity);
        let settled = now - self.moving_since >= MIN_DWELL_SECS;
        let walk = if self.walking {
            // Só para quando quase parou e também quer parar (não numa curva ou reacelerando).
            !(speed <= MOVING_OFF && self.wants < MOVING_ON && (settled || speed <= STOPPED_CM_S))
        } else {
            speed >= 2.0 * MOVING_ON || (settled && speed >= MOVING_ON && self.wants >= MOVING_ON)
        };
        if walk != self.walking {
            self.walking = walk;
            self.moving_since = now;
        }
        let action = if self.ai == Ai::Return {
            EntityAction::Return
        } else if walk {
            EntityAction::Move
        } else if self.action == EntityAction::Attack && now < self.attack_until {
            EntityAction::Attack
        } else {
            EntityAction::Idle
        };
        self.set_action(action);
    }
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn scale(a: Vec3, k: f32) -> Vec3 {
    Vec3::new(a.x * k, a.y * k, a.z * k)
}

fn length(a: Vec3) -> f32 {
    a.distance(Vec3::ZERO)
}

/// `v` com módulo no máximo `max`.
fn clamp_length(v: Vec3, max: f32) -> Vec3 {
    let len = length(v);
    if len > max && len > 0.0 {
        scale(v, max / len)
    } else {
        v
    }
}

/// Diferença `b - a` pelo menor arco, em [-180, 180).
fn angle_delta(a: f32, b: f32) -> f32 {
    (b - a + 180.0).rem_euclid(360.0) - 180.0
}

/// Ângulo em [-180, 180).
fn normalize_yaw(yaw: f32) -> f32 {
    (yaw + 180.0).rem_euclid(360.0) - 180.0
}

/// Velocidade desejada para ir até `goal` e parar a `stop_at` cm dele: velocidade máxima até a
/// distância de frenagem, depois a que ainda deixa parar no ponto.
fn arrive(e: &Entity, goal: Vec3, stop_at: f32) -> Vec3 {
    let to = sub(goal, e.position);
    let dist = length(to);
    let to_go = dist - stop_at;
    if to_go <= 0.0 || dist < 1e-3 {
        return Vec3::ZERO;
    }
    let speed = e.profile.speed.max(0.0);
    let brake = speed / ACCEL_SECS;
    scale(to, speed.min((2.0 * brake * to_go).sqrt()) / dist)
}

/// Velocidade estimada do alvo (suavizada; salto impossível = teleporte, zera), separada em
/// (parte que o afasta da criatura, parte de lado). É o ritmo que a criatura precisa manter para
/// não ficar para trás; a parte que vem na direção dela não a faz recuar.
fn pursue(e: &mut Entity, target: Seen, dt: f32) -> (Vec3, Vec3) {
    let velocity = match e.pursuit {
        Some((player, last, v)) if player == target.player && dt > 0.0 => {
            let raw = scale(sub(target.position, last), 1.0 / dt);
            if length(raw) > MAX_TARGET_SPEED {
                Vec3::ZERO
            } else {
                add(v, scale(sub(raw, v), TARGET_SMOOTHING))
            }
        }
        _ => Vec3::ZERO,
    };
    e.pursuit = Some((target.player, target.position, velocity));
    let to = sub(target.position, e.position);
    let dist = length(to);
    if dist < 1.0 {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let dir = scale(to, 1.0 / dist);
    let along = velocity.x * dir.x + velocity.y * dir.y + velocity.z * dir.z;
    let side = sub(velocity, scale(dir, along));
    // Passinhos do alvo não fazem a criatura parada sair andando (sem degrau: só a parte acima
    // do limiar).
    let soften = |v: Vec3| {
        let len = length(v);
        if len > MOVING_ON {
            scale(v, (len - MOVING_ON) / len)
        } else {
            Vec3::ZERO
        }
    };
    (soften(scale(dir, along.max(0.0))), soften(side))
}

/// Esta entidade procura alvo neste tick? A procura (consulta à grade de jogadores) das paradas
/// acontece [`DECISION_HZ`] vezes por segundo, escalonada pelo id.
pub fn scan_due(id: EntityId, tick: u64, tick_rate: u16) -> bool {
    let every = (u64::from(tick_rate) / DECISION_HZ).max(1);
    (tick + u64::from(id)).is_multiple_of(every)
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
            e.velocity = Vec3::ZERO;
            e.engaged = false;
            e.walking = false;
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
                e.engaged = false;
            }
            e.steer(Vec3::ZERO, dt, None);
            e.motion_action(now);
            None
        }
        Ai::Return => {
            let desired = arrive(e, e.home, 0.0);
            e.steer(desired, dt, None);
            if e.position.distance(e.home) <= ARRIVE_CM {
                e.position = e.home;
                e.yaw = e.home_yaw;
                e.velocity = Vec3::ZERO;
                e.walking = false;
                e.ai = Ai::Idle;
                e.set_action(EntityAction::Idle);
                e.dirty = true;
                e.last_hit_by = None;
                let healed = e.health < e.profile.max_health;
                e.health = e.profile.max_health;
                return healed.then_some(AiEvent::Healed);
            }
            e.set_action(EntityAction::Return);
            None
        }
        Ai::Chase(player) => {
            let Some(target) = sight.target.filter(|t| t.player == player) else {
                e.ai = if e.position.distance(e.home) > ARRIVE_CM {
                    Ai::Return
                } else {
                    Ai::Idle
                };
                e.engaged = false;
                e.pursuit = None;
                e.steer(Vec3::ZERO, dt, None);
                e.motion_action(now);
                return None;
            };
            let dist = e.position.distance(target.position);
            // Margem: para a `CHASE_STOP` do alcance e só volta a andar além de `CHASE_RESUME`
            // (o alvo dando um passo não faz a criatura andar e parar a cada tick).
            let melee = e.profile.melee_range();
            if dist <= melee * CHASE_STOP {
                e.engaged = true;
            } else if dist > melee * CHASE_RESUME {
                e.engaged = false;
            }
            // Acompanha o ritmo do alvo (sem isso ela para, o alvo abre distância e ela arranca
            // de novo); quem vem na direção dela não a faz recuar.
            let (away, side) = pursue(e, target, dt);
            let approach = if e.engaged {
                // Ao lado do alvo: anda junto (de lado e atrás de quem se afasta).
                add(away, side)
            } else {
                add(away, arrive(e, target.position, melee * CHASE_STOP))
            };
            let desired = add(
                approach,
                scale(e.separation, e.profile.speed * SEPARATION_GAIN),
            );
            e.steer(desired, dt, Some(target.position));
            if let Some(attack) = choose_attack(e, dist, now, rng) {
                e.attack_until = now + ATTACK_SHOW_SECS;
                e.set_action(EntityAction::Attack);
                return Some(AiEvent::Attack(Attack {
                    player: target.player,
                    ..attack
                }));
            }
            e.motion_action(now);
            None
        }
    }
}

/// Separação do bando: criaturas atrás do mesmo jogador que estão perto demais ganham um
/// empurrão ([`Entity::separation`], módulo até 1) que a IA soma à velocidade desejada no tick
/// seguinte. Elas cercam o jogador em vez de ocupar o mesmo ponto, e o empurrão passa pelo mesmo
/// limite de aceleração do resto do movimento (sem trancos). Sem efeito nas demais.
pub fn spread_out(entities: &mut [Entity]) {
    let mut by_target: HashMap<PlayerId, Vec<usize>> = HashMap::new();
    for (i, e) in entities.iter_mut().enumerate() {
        e.separation = Vec3::ZERO;
        if let Ai::Chase(player) = e.ai
            && e.alive()
        {
            by_target.entry(player).or_default().push(i);
        }
    }
    for group in by_target.values_mut() {
        // Cada um olha só os vizinhos de um grupo limitado (custo ≤ MAX_PACK²).
        group.truncate(MAX_PACK);
        for a in 0..group.len() {
            for b in a + 1..group.len() {
                let (i, j) = (group[a], group[b]);
                let (ei, ej) = (&entities[i], &entities[j]);
                let room = (ei.profile.melee_range() + ej.profile.melee_range()) * PACK_SPACING;
                let (dx, dy) = (ei.position.x - ej.position.x, ei.position.y - ej.position.y);
                let dist = dx.hypot(dy);
                if dist >= room {
                    continue;
                }
                // No mesmo ponto não há direção: o par se separa num ângulo tirado do id.
                let (ux, uy) = if dist > 1.0 {
                    (dx / dist, dy / dist)
                } else {
                    let angle = ei.id.min(ej.id) as f32 * 2.4;
                    (angle.cos(), angle.sin())
                };
                let push = Vec3::new(ux, uy, 0.0);
                let w = (room - dist) / room;
                entities[i].separation = add(entities[i].separation, scale(push, w));
                entities[j].separation = sub(entities[j].separation, scale(push, w));
            }
        }
        for &i in group.iter() {
            entities[i].separation = clamp_length(entities[i].separation, 1.0);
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
        // Habilidade em recarga e longe do golpe básico: anda até o alvo, acelerando até a
        // velocidade máxima (1000 cm/s = 50 cm por tick).
        let x0 = e.position.x;
        assert_eq!(think(&mut e, 0.2, 0.05, chase, &mut rng), None);
        assert_eq!(e.action, EntityAction::Move);
        let first = e.position.x - x0;
        think(&mut e, 0.25, 0.05, chase, &mut rng);
        let second = e.position.x - x0 - first;
        assert!(
            first > 0.0 && second > first && second <= 50.0 + 1e-3,
            "{first} {second}"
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

    /// A IA de antes do steering (os caminhos que a simulação usa: parada, perseguição e bando),
    /// só para o relatório antes × depois.
    mod legacy {
        use super::super::*;

        fn face(e: &mut Entity, to: Vec3) {
            let (dx, dy) = (to.x - e.position.x, to.y - e.position.y);
            if dx.abs() + dy.abs() > 1.0 {
                let yaw = dy.atan2(dx).to_degrees();
                if (yaw - e.yaw).abs() > 0.5 {
                    e.yaw = yaw;
                    e.dirty = true;
                }
            }
        }

        fn step_towards(e: &mut Entity, goal: Vec3, step: f32, stop_at: f32) -> bool {
            face(e, goal);
            let dist = e.position.distance(goal);
            let to_go = dist - stop_at;
            if to_go <= 0.0 {
                return true;
            }
            let t = (step.max(0.0) / dist).min(to_go / dist);
            if t > 0.0 {
                e.position = e.position.lerp(goal, t);
                e.dirty = true;
            }
            step >= to_go
        }

        pub fn think(e: &mut Entity, now: f64, dt: f32, sight: Sight, rng: &mut Rng) {
            let step = e.profile.speed * dt;
            if e.ai != Ai::Return && e.position.distance(e.home) > e.profile.leash_radius {
                e.ai = Ai::Return;
            }
            match e.ai {
                Ai::Idle => {
                    if let Some(seen) = sight.nearest
                        && seen.position.distance(e.position) <= e.profile.aggro_radius
                    {
                        e.ai = Ai::Chase(seen.player);
                        face(e, seen.position);
                        e.set_action(EntityAction::Move);
                    } else {
                        e.set_action(EntityAction::Idle);
                    }
                }
                Ai::Return => {
                    e.set_action(EntityAction::Return);
                    if step_towards(e, e.home, step, 0.0) {
                        e.ai = Ai::Idle;
                        e.set_action(EntityAction::Idle);
                    }
                }
                Ai::Chase(_) => {
                    let Some(target) = sight.target else {
                        return;
                    };
                    face(e, target.position);
                    let dist = e.position.distance(target.position);
                    if choose_attack(e, dist, now, rng).is_some() {
                        e.set_action(EntityAction::Attack);
                        return;
                    }
                    let melee = e.profile.melee_range();
                    if dist > melee * 0.8 {
                        step_towards(e, target.position, step, melee * 0.8);
                        e.set_action(EntityAction::Move);
                    } else {
                        e.set_action(EntityAction::Idle);
                    }
                }
            }
        }

        pub fn spread_out(entities: &mut [Entity], dt: f32) {
            let mut group: Vec<usize> = (0..entities.len())
                .filter(|&i| matches!(entities[i].ai, Ai::Chase(_)))
                .collect();
            group.truncate(MAX_PACK);
            for n in 1..group.len() {
                let (e, mut away) = (&entities[group[n]], (0.0f32, 0.0f32));
                for &other in &group[..n] {
                    let other = &entities[other];
                    let room =
                        (e.profile.melee_range() + other.profile.melee_range()) * PACK_SPACING;
                    let (dx, dy) = (
                        e.position.x - other.position.x,
                        e.position.y - other.position.y,
                    );
                    let dist = dx.hypot(dy);
                    if dist >= room {
                        continue;
                    }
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

    /// Movimento das criaturas medido numa perseguição simulada (20 Hz): giros bruscos, troca
    /// andar/parar, idas e vindas e aceleração. `cargo test -p arcantia-server ai_motion -- --nocapture`
    /// imprime a tabela registrada em `docs/desempenho.md`.
    #[derive(Debug, Default, Clone, Copy)]
    struct Motion {
        /// Ticks com giro maior que 30° (por minuto, por criatura).
        sharp_turns: f64,
        /// Maior giro num tick (graus).
        max_turn: f64,
        /// Trocas entre andar e parar (por minuto, por criatura), inclusive as legítimas (o alvo
        /// parou ou saiu andando).
        switches: f64,
        /// Pisca: trocas em que o estado anterior durou menos de 0,25 s (5 ticks).
        flicker: f64,
        /// Passos no sentido contrário ao anterior (por minuto, por criatura).
        reversals: f64,
        /// Aceleração RMS (cm/s²).
        accel_rms: f64,
    }

    fn simulate(old: bool, pack: usize, speed: f32, player_at: impl Fn(f64) -> Vec3) -> Motion {
        const DT: f32 = 0.05;
        const SECS: f64 = 60.0;
        let mut def = creature(Attitude::Hostile);
        def.speed = speed;
        def.aggro_radius = 3000.0;
        def.leash_radius = 100_000.0;
        let profile = Arc::new(Profile::creature(&def));
        let mut es: Vec<Entity> = (0..pack)
            .map(|i| {
                let a = i as f32 * 1.1;
                let home = Vec3::new(1500.0 * a.cos(), 1500.0 * a.sin(), 0.0);
                Entity::new(i as EntityId + 1, profile.clone(), "s", home, 0.0, 30.0)
            })
            .collect();
        let mut rng = Rng::new(9);
        let mut history: Vec<Vec<(Vec3, f32, EntityAction)>> = vec![Vec::new(); pack];
        let ticks = (SECS / f64::from(DT)) as usize;
        for tick in 0..ticks {
            let now = tick as f64 * f64::from(DT);
            let player = Seen {
                player: 7,
                position: player_at(now),
            };
            for e in es.iter_mut() {
                let sight = match e.ai {
                    Ai::Chase(_) => Sight {
                        target: Some(player),
                        nearest: None,
                    },
                    _ => Sight {
                        target: None,
                        nearest: Some(player),
                    },
                };
                if old {
                    legacy::think(e, now, DT, sight, &mut rng);
                } else {
                    think(e, now, DT, sight, &mut rng);
                }
            }
            if old {
                legacy::spread_out(&mut es, DT);
            } else {
                spread_out(&mut es);
            }
            for (i, e) in es.iter().enumerate() {
                history[i].push((e.position, e.yaw, e.action));
            }
        }
        let minutes = SECS / 60.0 * pack as f64;
        let mut m = Motion::default();
        let mut accel = Vec::new();
        for h in &history {
            // Andar/parar (o ataque não muda o estado): troca depois de menos de 0,25 s = pisca.
            let (mut walking, mut run, mut first) = (None, 0usize, true);
            for &(_, _, action) in h {
                let now = if action == EntityAction::Attack {
                    walking.unwrap_or(false)
                } else {
                    action == EntityAction::Move
                };
                match walking {
                    Some(before) if before != now => {
                        m.switches += 1.0;
                        if run < 5 && !first {
                            m.flicker += 1.0;
                        }
                        (run, first) = (1, false);
                    }
                    _ => run += 1,
                }
                walking = Some(now);
            }
            for w in h.windows(3) {
                let ((p0, y0, _), (p1, y1, _), (p2, _, _)) = (w[0], w[1], w[2]);
                let turn = f64::from(((y1 - y0 + 180.0).rem_euclid(360.0) - 180.0).abs());
                m.max_turn = m.max_turn.max(turn);
                if turn > 30.0 {
                    m.sharp_turns += 1.0;
                }
                let (d0, d1) = ((p1.x - p0.x, p1.y - p0.y), (p2.x - p1.x, p2.y - p1.y));
                let (l0, l1) = (d0.0.hypot(d0.1), d1.0.hypot(d1.1));
                if l0 > 1.0 && l1 > 1.0 && d0.0 * d1.0 + d0.1 * d1.1 < 0.0 {
                    m.reversals += 1.0;
                }
                let ax = (d1.0 - d0.0) / (DT * DT);
                let ay = (d1.1 - d0.1) / (DT * DT);
                accel.push(f64::from(ax.hypot(ay)));
            }
        }
        m.sharp_turns /= minutes;
        m.switches /= minutes;
        m.flicker /= minutes;
        m.reversals /= minutes;
        m.accel_rms = (accel.iter().map(|a| a * a).sum::<f64>() / accel.len().max(1) as f64).sqrt();
        m
    }

    #[test]
    fn ai_motion_report() {
        let circle = |t: f64| {
            let a = (t * 0.5) as f32; // 400 cm/s num círculo de 8 m
            Vec3::new(800.0 * a.cos(), 800.0 * a.sin(), 0.0)
        };
        // Para 3 s, anda 3 s a 250 cm/s, e volta.
        let stop_go = |t: f64| {
            let phase = t % 12.0;
            let x = if phase < 3.0 {
                0.0
            } else if phase < 6.0 {
                (phase - 3.0) * 250.0
            } else if phase < 9.0 {
                750.0
            } else {
                750.0 - (phase - 9.0) * 250.0
            };
            Vec3::new(x as f32, 0.0, 0.0)
        };
        println!(
            "\ncaso | versão | giros > 30°/min | maior giro (°/tick) | anda↔para/min | piscas (< 0,25 s)/min | idas e vindas/min | aceleração RMS (cm/s²)"
        );
        /// Nome, tamanho do bando, velocidade (cm/s) e caminho do alvo.
        type Case<'a> = (&'a str, usize, f32, &'a dyn Fn(f64) -> Vec3);
        let cases: [Case<'_>; 3] = [
            ("1 criatura rápida, alvo em círculo", 1, 520.0, &circle),
            ("6 criaturas, alvo para e anda", 6, 280.0, &stop_go),
            ("6 criaturas, alvo em círculo", 6, 280.0, &circle),
        ];
        for (name, pack, speed, path) in cases {
            let before = simulate(true, pack, speed, path);
            let after = simulate(false, pack, speed, path);
            for (label, m) in [("antes", before), ("depois", after)] {
                println!(
                    "{name} | {label} | {:.1} | {:.0} | {:.1} | {:.1} | {:.1} | {:.0}",
                    m.sharp_turns, m.max_turn, m.switches, m.flicker, m.reversals, m.accel_rms
                );
            }
            // O que a mudança garante: giro limitado, sem pisca e aceleração bem menor.
            assert!(
                after.max_turn <= f64::from(TURN_RATE) * 0.05 + 0.5,
                "{name}: {after:?}"
            );
            assert!(
                after.flicker <= before.flicker,
                "{name}: {after:?} × {before:?}"
            );
            assert!(
                after.accel_rms < before.accel_rms,
                "{name}: {after:?} × {before:?}"
            );
        }
    }

    #[test]
    fn a_pack_spreads_around_the_target_and_settles() {
        // Quatro criaturas saem do mesmo ponto atrás de um jogador parado a 10 m.
        let mut pack: Vec<Entity> = (1..=4)
            .map(|id| {
                let mut e = entity(Attitude::Hostile);
                (e.id, e.ai) = (id, Ai::Chase(7));
                e
            })
            .collect();
        let mut idle = entity(Attitude::Neutral);
        idle.id = 9;
        pack.push(idle);
        let mut rng = Rng::new(10);
        let target = Sight {
            target: seen(1000.0),
            nearest: None,
        };
        let mut moves = Vec::new();
        for tick in 0..200 {
            let now = f64::from(tick) * 0.05;
            for e in pack.iter_mut() {
                let sight = if e.id == 9 { Sight::default() } else { target };
                think(e, now, 0.05, sight, &mut rng);
            }
            spread_out(&mut pack);
            if tick >= 140 {
                moves.extend(pack[..4].iter().map(|e| e.velocity));
            }
        }
        let player = Vec3::new(1000.0, 0.0, 0.0);
        for a in 0..4 {
            let reach = pack[a].position.distance(player);
            assert!(reach <= MELEE_RANGE, "{a} fora do alcance: {reach} cm");
            for b in 0..a {
                let gap = pack[a].position.distance(pack[b].position);
                assert!(gap > MELEE_RANGE * 0.6, "{a} e {b} a {gap} cm");
            }
        }
        // Nos últimos 3 s o bando já se acomodou: ninguém fica andando de um lado para o outro.
        let still = moves.iter().all(|v| v.distance(Vec3::ZERO) < MOVING_ON);
        assert!(still, "{moves:?}");
        assert_eq!(
            pack[4].position,
            Vec3::ZERO,
            "quem não persegue não é empurrado"
        );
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
