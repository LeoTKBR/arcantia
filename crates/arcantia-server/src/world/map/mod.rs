//! Mapa do servidor dentro do mundo: o que o dono publicou (`crate::map`) vira estado do ator.
//!
//! Regras puras, cada uma testada no próprio arquivo: [`objects`] (ids estáveis, diferença entre
//! publicações, área de interesse com histerese), [`doors`], [`chests`], [`travel`] (teleportes,
//! viagem rápida e janela de graça), [`zones`] e [`area`] (índice das áreas). Aqui fica só a
//! ligação com o mundo: quando consultar, o que mandar a quem e o que pedir ao banco.
//!
//! Custo por tick: nada é recalculado para todos a cada tick. Teleportes a ~10 Hz, zonas e
//! descoberta de pontos de viagem a ~5 Hz (uma consulta ao índice por jogador), objetos visíveis a
//! ~4 Hz por jogador, com os jogadores espalhados pelos ticks, recalculando só para quem andou mais
//! que meia faixa de histerese (quem só tem lotes pendentes recebe os próximos sem recalcular),
//! portas e baús uma vez por segundo, e só os que estão abertos/saqueados.
//!
//! Fluxo para o cliente (ver `docs/map.md`): `NativeRules` e `Waypoints` logo depois do `Welcome`
//! e a cada publicação; `MapObjectsSpawned`/`Despawned` conforme ele anda (lotes de
//! [`MAP_OBJECT_BATCH_MAX`]); `MapObjectChanged` para quem vê; `ZoneChanged` ao trocar de zona;
//! `Teleported` quando o servidor o muda de lugar.

pub mod area;
pub mod chests;
pub mod doors;
pub mod objects;
pub mod travel;
pub mod zones;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use arcantia_protocol::world_map::MAP_OBJECT_BATCH_MAX;
use arcantia_protocol::{
    DoorState, EntityId, EntityKind, MapObjectId, MapObjectInfo, MapObjectKind, MapObjectState,
    NativeObject, NativeRule, PlayerId, PvpMode, SavedTransform, ServerMessage, Vec3, validate,
};
use tokio::sync::oneshot;
use tracing::{debug, info, warn};

use self::chests::{Chest, Refilled};
use self::doors::Door;
use self::objects::{Def, ObjectIds, Placed};
use self::travel::{Grace, GraceCheck, Teleports, Waypoints};
use self::zones::Zones;
use super::combat::{COMBAT_TIMEOUT_SECS, Cooldowns};
use super::interest::Grid;
use super::mods::{MapObjectView, ModEvent, WaypointView, ZoneView};
use super::{OUTBOUND_HEADROOM, PersistCmd, World, economy, entities};
use crate::content::{ContentPack, SpawnDef};
use crate::db::AccountId;
use crate::map::{MapFile, ObjectType, ZoneDef, to_vec, validate_map};

/// Tempo máximo de uma importação do mapa do jogo.
pub const EXPORT_TIMEOUT: Duration = Duration::from_secs(60);
/// Distância máxima (cm) entre a posição que o servidor conhece do jogador e o objeto para usar uma
/// porta ou um baú. Um ponto de viagem também pode ser usado de dentro do `discover_radius` dele.
pub const OBJECT_REACH_CM: f32 = 400.0;
/// Objetos do mapa que um jogador vê ao mesmo tempo, no máximo (os mais perto vencem).
pub const MAP_VISIBLE_MAX: usize = 1024;
/// Faixa de histerese: um objeto entra a `view_distance` e só sai a `view_distance × (1 + isto)`.
pub const VISIBILITY_HYSTERESIS: f32 = 0.1;
/// Lotes de `MapObjectsSpawned` por jogador a cada passada (o resto vai nas seguintes).
const OBJECT_BATCHES_PER_PASS: usize = 4;
/// Frequências (por segundo) de cada verificação.
const TELEPORT_HZ: u64 = 10;
const ZONE_HZ: u64 = 5;
const OBJECT_HZ: u64 = 4;
/// Primeiro id das criaturas/NPCs colocados pelo mapa (`[[spawn]]` de `mapa/`). Os de `content/`
/// começam em 1 e os de mods em [`super::mods::MOD_ENTITY_BASE`].
pub const MAP_ENTITY_BASE: EntityId = 2_000_000_000;

/// Quantas entradas de cada tipo um mapa publicado tem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MapApplied {
    pub objects: usize,
    pub teleports: usize,
    pub waypoints: usize,
    pub zones: usize,
    pub spawns: usize,
    pub natives: usize,
    pub player_spawns: usize,
}

impl MapApplied {
    pub fn of(map: &MapFile) -> Self {
        Self {
            objects: map.object.len(),
            teleports: map.teleport.len(),
            waypoints: map.waypoint.len(),
            zones: map.zone.len(),
            spawns: map.spawn.len(),
            natives: map.native.len(),
            player_spawns: map.player_spawn.len(),
        }
    }
}

/// Jogador visto pelo editor.
#[derive(Debug, Clone, PartialEq)]
pub struct LivePlayer {
    pub player_id: PlayerId,
    pub nickname: String,
    pub position: Vec3,
    pub yaw: f32,
}

/// Criatura/NPC visto pelo editor.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEntity {
    pub entity: EntityId,
    pub name: String,
    pub kind: EntityKind,
    pub position: Vec3,
    pub alive: bool,
}

/// Posições ao vivo (editor do mapa).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveView {
    pub players: Vec<LivePlayer>,
    pub entities: Vec<LiveEntity>,
}

/// Importação do mapa do jogo em andamento.
#[derive(Debug)]
pub(super) struct PendingExport {
    pub player_id: PlayerId,
    pub request: u32,
    pub objects: Vec<NativeObject>,
    pub reply: oneshot::Sender<Result<Vec<NativeObject>, String>>,
    pub deadline: Instant,
}

/// Um `[[spawn]]` do mapa no mundo.
#[derive(Debug, Clone)]
struct MapSpawn {
    def: SpawnDef,
    entities: Vec<EntityId>,
}

/// O que o mapa guarda de cada jogador online.
#[derive(Debug)]
pub(super) struct MapPlayer {
    account_id: AccountId,
    /// Objetos que ele recebeu (`MapObjectsSpawned`), em ordem crescente (busca binária).
    known: Vec<MapObjectId>,
    /// Onde estava na última passada de visibilidade.
    checked_at: Option<Vec3>,
    /// Recalcular na próxima passada mesmo parado (entrou, publicação, teleporte).
    dirty: bool,
    /// Objetos que já deveria ver e ainda não recebeu (o último cálculo achou mais do que cabe numa
    /// passada), do mais perto ao mais longe. Saem nas passadas seguintes sem recalcular.
    queued: Vec<MapObjectId>,
    zone: Option<ZoneDef>,
    /// Está numa zona segura (cópia de `zone`, lida pela IA das criaturas).
    pub(super) safe: bool,
    teleport_cooldowns: Cooldowns,
    /// Pode disparar teleportes. Depois de mudar de lugar, só volta a valer ao sair de todas as
    /// áreas de teleporte (quem chega em cima de outro teleporte não é jogado de volta).
    armed: bool,
    /// Último teleporte recusado (o aviso sai uma vez por entrada na área).
    denied: Option<String>,
    grace: Option<Grace>,
    /// Pontos de viagem descobertos (do banco).
    pub(super) discovered: BTreeSet<String>,
}

impl MapPlayer {
    fn new(account_id: AccountId, discovered: BTreeSet<String>) -> Self {
        Self {
            account_id,
            known: Vec::new(),
            checked_at: None,
            dirty: true,
            queued: Vec::new(),
            zone: None,
            safe: false,
            teleport_cooldowns: Cooldowns::default(),
            armed: false,
            denied: None,
            grace: None,
            discovered,
        }
    }
}

/// Estado do mapa no mundo.
#[derive(Debug, Default)]
pub struct MapWorld {
    /// O mapa publicado (todas as camadas somadas).
    pub file: MapFile,
    pub(super) export: Option<PendingExport>,
    pub(super) next_request: u32,
    ids: ObjectIds,
    objects: BTreeMap<MapObjectId, Placed>,
    grid: Option<Grid<MapObjectId>>,
    doors: HashMap<MapObjectId, Door>,
    chests: HashMap<MapObjectId, Chest>,
    /// Portas abertas que fecham sozinhas.
    closing: BTreeSet<MapObjectId>,
    /// Baús saqueados que vão encher de novo.
    refilling: BTreeSet<MapObjectId>,
    teleports: Teleports,
    waypoints: Waypoints,
    zones: Zones,
    natives: Vec<NativeRule>,
    default_spawn: Option<SavedTransform>,
    spawns: HashMap<String, MapSpawn>,
    spawned_entities: usize,
    next_entity: EntityId,
    pub(super) players: HashMap<PlayerId, MapPlayer>,
}

impl MapWorld {
    /// Onde personagens novos começam: o `[[player_spawn]]` com `default = true` (o primeiro), ou o
    /// primeiro da lista. `None` = sem mapa (vale o lugar padrão do jogo).
    pub fn default_spawn(&self) -> Option<SavedTransform> {
        self.default_spawn
    }

    /// Criaturas/NPCs que os spawns do mapa colocaram no mundo.
    pub fn spawned_entities(&self) -> usize {
        self.spawned_entities
    }

    /// Modo de combate e proteção em `p`.
    pub fn rules_at(&self, p: Vec3, server: PvpMode) -> (PvpMode, bool) {
        self.zones.rules_at(p, server)
    }

    /// O jogador está numa zona segura (última verificação, ~5 Hz).
    pub fn is_safe(&self, player_id: PlayerId) -> bool {
        self.players.get(&player_id).is_some_and(|m| m.safe)
    }

    /// Onde quem caiu em `death` reaparece: o `respawn` da zona de lá ou o nascimento padrão do mapa
    /// (com o `yaw` dele). `None` = sem mapa: vale o `[gameplay] respawn_point`.
    pub fn respawn_point(&self, death: Option<Vec3>) -> Option<(Vec3, Option<f32>)> {
        let zone = death
            .and_then(|p| self.zones.at(p))
            .and_then(|i| self.zones.get(i))
            .and_then(|z| z.respawn);
        if let Some(p) = zone {
            return Some((to_vec(p), None));
        }
        self.default_spawn.map(|s| (s.position, Some(s.yaw)))
    }

    /// Começa a janela de graça (o servidor mudou o jogador de lugar).
    pub(super) fn start_grace(&mut self, player_id: PlayerId, destination: Vec3, now: f64) {
        if let Some(m) = self.players.get_mut(&player_id) {
            m.grace = Some(Grace::new(destination, now));
            m.armed = false;
            m.denied = None;
            m.dirty = true;
        }
    }

    /// Um estado novo do cliente pode ser aplicado? `false` = é de antes de um teleporte e chegou
    /// atrasado (ver [`travel`]).
    pub(super) fn accept_state(&mut self, player_id: PlayerId, position: Vec3, now: f64) -> bool {
        let Some(m) = self.players.get_mut(&player_id) else {
            return true;
        };
        let Some(grace) = m.grace else {
            return true;
        };
        match grace.check(position, now) {
            GraceCheck::Stale => false,
            GraceCheck::Confirmed | GraceCheck::Expired => {
                m.grace = None;
                true
            }
        }
    }

    /// Objeto como vai para este jogador (porta no estado atual, baú aberto se ele já saqueou).
    fn info_for(&self, o: &Placed, account: AccountId) -> MapObjectInfo {
        let mut info = o.info.clone();
        match &mut info.kind {
            MapObjectKind::Door { state, .. } => {
                if let Some(door) = self.doors.get(&o.id) {
                    *state = door.state();
                }
            }
            MapObjectKind::Chest { opened, .. } => {
                if let (Some(chest), Def::Object(def)) = (self.chests.get(&o.id), &o.def) {
                    *opened = chest.opened_for(&def.chest, account);
                }
            }
            _ => {}
        }
        info
    }

    fn view(&self, o: &Placed) -> MapObjectView {
        MapObjectView {
            id: o.id,
            key: o.key.clone(),
            kind: o.type_name(),
            name: o.info.name.clone(),
            position: o.position(),
            door: self.doors.get(&o.id).map(Door::state),
        }
    }

    /// Lista básica dos objetos (mods).
    pub(super) fn object_views(&self) -> Vec<MapObjectView> {
        self.objects.values().map(|o| self.view(o)).collect()
    }

    /// Jogadores que veem o objeto.
    fn watchers(&self, id: MapObjectId) -> Vec<PlayerId> {
        let mut out: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(_, m)| m.known.binary_search(&id).is_ok())
            .map(|(&pid, _)| pid)
            .collect();
        out.sort_unstable();
        out
    }
}

fn natives_of(map: &MapFile) -> Vec<NativeRule> {
    map.native
        .iter()
        .map(|n| NativeRule {
            class: n.class.clone(),
            center: to_vec(n.center),
            radius: n.radius,
            action: n.action,
        })
        .collect()
}

fn default_spawn_of(map: &MapFile) -> Option<SavedTransform> {
    map.player_spawn
        .iter()
        .find(|p| p.default)
        .or(map.player_spawn.first())
        .map(|p| SavedTransform {
            position: to_vec(p.position),
            yaw: p.yaw,
        })
}

fn in_world(p: Vec3) -> bool {
    p.is_finite()
        && p.x.abs() <= validate::WORLD_BOUND
        && p.y.abs() <= validate::WORLD_BOUND
        && p.z.abs() <= validate::WORLD_BOUND
}

impl World {
    // -------------------------------------------------------------------------------------
    // Publicação
    // -------------------------------------------------------------------------------------

    /// Valida e publica um mapa: troca objetos (com a diferença para quem está online), regras,
    /// zonas, teleportes, pontos de viagem e spawns.
    pub(super) fn apply_map(&mut self, map: MapFile) -> Result<MapApplied, Vec<String>> {
        let errors = validate_map(&map, Some(&self.content));
        if !errors.is_empty() {
            return Err(errors);
        }
        let now = self.now();
        let applied = MapApplied::of(&map);
        let placed = objects::place(&map, &mut self.map.ids);
        let diff = objects::diff(&self.map.objects, &placed);

        let m = &mut self.map;
        for id in diff.gone() {
            m.doors.remove(&id);
            m.chests.remove(&id);
            m.closing.remove(&id);
            m.refilling.remove(&id);
        }
        for &id in diff.changed.iter().chain(&diff.added) {
            let Some(Def::Object(def)) = placed.get(&id).map(|o| &o.def) else {
                continue;
            };
            match def.kind {
                ObjectType::Door => {
                    let door = Door::new(&def.door, now);
                    if door.open && def.door.auto_close_secs > 0 {
                        m.closing.insert(id);
                    }
                    m.doors.insert(id, door);
                }
                ObjectType::Chest => {
                    m.chests.insert(id, Chest::default());
                }
                ObjectType::Prop | ObjectType::Label => {}
            }
        }
        m.objects = placed;
        m.grid = Some(objects::grid(
            &m.objects,
            self.config.gameplay.view_distance,
        ));
        m.teleports = Teleports::build(&map.teleport);
        m.waypoints = Waypoints::build(&map.waypoint);
        m.zones = Zones::build(&map.zone);
        m.natives = natives_of(&map);
        m.default_spawn = default_spawn_of(&map);
        self.apply_map_spawns(&map.spawn);

        // Quem está online: esquece o que saiu ou mudou (o que entrou ou mudou chega na próxima
        // passada de visibilidade), recebe as regras e os pontos de viagem novos.
        let gone: HashSet<MapObjectId> = diff.gone().collect();
        let natives = ServerMessage::NativeRules(self.map.natives.clone());
        let ids: Vec<PlayerId> = self.map.players.keys().copied().collect();
        for pid in ids {
            let Some(mp) = self.map.players.get_mut(&pid) else {
                continue;
            };
            mp.dirty = true;
            let forget: Vec<MapObjectId> = mp
                .known
                .iter()
                .copied()
                .filter(|id| gone.contains(id))
                .collect();
            mp.known.retain(|id| !gone.contains(id));
            for chunk in forget.chunks(MAP_OBJECT_BATCH_MAX) {
                self.outbox
                    .push((pid, ServerMessage::MapObjectsDespawned(chunk.to_vec())));
            }
            self.outbox.push((pid, natives.clone()));
            self.send_waypoints(pid);
        }
        self.map.file = map;
        self.update_zones();
        info!(
            ?applied,
            removidos = diff.removed.len(),
            alterados = diff.changed.len(),
            novos = diff.added.len(),
            entidades = self.map.spawned_entities,
            "mapa do servidor publicado"
        );
        Ok(applied)
    }

    /// Criaturas/NPCs do mapa: some quem saiu ou mudou, entra quem é novo (pelo mesmo código dos
    /// spawns de `content/`). Os que não mudaram continuam vivos onde estão.
    fn apply_map_spawns(&mut self, defs: &[SpawnDef]) {
        let wanted: HashMap<&str, &SpawnDef> = defs.iter().map(|s| (s.id.as_str(), s)).collect();
        let stale: Vec<String> = self
            .map
            .spawns
            .iter()
            .filter(|(id, s)| wanted.get(id.as_str()).is_none_or(|d| **d != s.def))
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            let Some(spawn) = self.map.spawns.remove(&id) else {
                continue;
            };
            self.map.spawned_entities -= spawn.entities.len();
            for entity in spawn.entities {
                if let Some(idx) = self.entity_index(entity) {
                    self.remove_mod_entity(idx);
                }
            }
        }
        let fresh: BTreeMap<String, SpawnDef> = defs
            .iter()
            .filter(|s| !self.map.spawns.contains_key(&s.id))
            .map(|s| (s.id.clone(), s.clone()))
            .collect();
        if fresh.is_empty() {
            return;
        }
        for (id, def) in &fresh {
            self.map.spawns.insert(
                id.clone(),
                MapSpawn {
                    def: def.clone(),
                    entities: Vec::new(),
                },
            );
        }
        let pack = ContentPack {
            creatures: self.content.creatures.clone(),
            npcs: self.content.npcs.clone(),
            spawns: fresh,
            ..ContentPack::default()
        };
        let created = entities::spawn_all(&pack, self.config.rates.spawn, &mut self.rng);
        for mut e in created {
            let id = self.map.next_entity.max(MAP_ENTITY_BASE);
            let Some(next) = id.checked_add(1) else {
                warn!("acabaram os ids de entidade do mapa");
                break;
            };
            self.map.next_entity = next;
            e.id = id;
            if let Some(spawn) = self.map.spawns.get_mut(&e.spawn_id) {
                spawn.entities.push(id);
            }
            self.map.spawned_entities += 1;
            self.mod_entities.insert(id, self.entities.len());
            self.entities.push(e);
        }
    }

    // -------------------------------------------------------------------------------------
    // Entrada e saída
    // -------------------------------------------------------------------------------------

    /// O jogador acabou de entrar: regras nativas e pontos de viagem (logo depois do `Welcome`); os
    /// objetos vêm na próxima passada de visibilidade.
    pub(super) fn map_join(
        &mut self,
        player_id: PlayerId,
        account_id: AccountId,
        discovered: BTreeSet<String>,
    ) {
        self.map
            .players
            .insert(player_id, MapPlayer::new(account_id, discovered));
        self.send(
            player_id,
            ServerMessage::NativeRules(self.map.natives.clone()),
        );
        self.send_waypoints(player_id);
    }

    /// O jogador saiu: devolve os pontos de viagem descobertos (o mundo lembra por um tempo) e
    /// desiste da importação que ele estava fazendo.
    pub(super) fn map_leave(&mut self, player_id: PlayerId) -> BTreeSet<String> {
        if self
            .map
            .export
            .as_ref()
            .is_some_and(|p| p.player_id == player_id)
            && let Some(p) = self.map.export.take()
        {
            let _ = p
                .reply
                .send(Err("o jogador saiu antes de terminar a importação".into()));
        }
        self.map
            .players
            .remove(&player_id)
            .map(|m| m.discovered)
            .unwrap_or_default()
    }

    fn send_waypoints(&mut self, player_id: PlayerId) {
        let Some(mp) = self.map.players.get(&player_id) else {
            return;
        };
        let list = self.map.waypoints.infos(|id| mp.discovered.contains(id));
        self.send(player_id, ServerMessage::Waypoints(list));
    }

    // -------------------------------------------------------------------------------------
    // Tick
    // -------------------------------------------------------------------------------------

    /// Parte do tick que cuida do mapa (cada verificação na sua frequência).
    pub(super) fn map_tick(&mut self, now: f64) {
        if self.map.players.is_empty() {
            return;
        }
        let rate = u64::from(self.config.tick_rate.max(1));
        let every = |hz: u64| (rate / hz).max(1);
        if self.tick.is_multiple_of(every(TELEPORT_HZ)) {
            self.update_teleports(now);
        }
        if self.tick.is_multiple_of(every(ZONE_HZ)) {
            self.update_zones();
            self.discover_waypoints();
        }
        // Visibilidade dos objetos: cada jogador uma vez a cada `every(OBJECT_HZ)` ticks, mas
        // espalhados pelos ticks (um pedaço dos jogadores por tick), para nenhum tick pagar todos.
        let period = every(OBJECT_HZ);
        self.update_map_visibility(period, self.tick % period);
        if self.tick.is_multiple_of(rate) {
            self.update_doors(now);
            self.refill_chests(now);
        }
    }

    /// Quem entrou na área de um teleporte é levado ao destino.
    fn update_teleports(&mut self, now: f64) {
        if self.map.teleports.is_empty() {
            return;
        }
        let mut fire: Vec<(PlayerId, usize)> = Vec::new();
        let mut denied: Vec<(PlayerId, u32)> = Vec::new();
        {
            let MapWorld {
                teleports, players, ..
            } = &mut self.map;
            for (&pid, p) in &self.players {
                let (Some(mp), Some(pos)) = (players.get_mut(&pid), p.position()) else {
                    continue;
                };
                if p.life.is_dead() || mp.grace.is_some() {
                    continue;
                }
                let Some(idx) = teleports.at(pos) else {
                    mp.armed = true;
                    mp.denied = None;
                    continue;
                };
                let Some(t) = teleports.get(idx) else {
                    continue;
                };
                if !mp.armed {
                    continue;
                }
                if p.progress.level < t.level_required {
                    if mp.denied.as_deref() != Some(t.id.as_str()) {
                        mp.denied = Some(t.id.clone());
                        denied.push((pid, t.level_required));
                    }
                    continue;
                }
                if !mp.teleport_cooldowns.ready(&t.id, now) {
                    continue;
                }
                mp.teleport_cooldowns
                    .start(&t.id, now, t.cooldown_secs as f32);
                fire.push((pid, idx));
            }
        }
        for (pid, level) in denied {
            self.send(
                pid,
                ServerMessage::Notice {
                    text: format!("Este teleporte exige o nível {level}."),
                },
            );
        }
        for (pid, idx) in fire {
            let Some(t) = self.map.teleports.get(idx).cloned() else {
                continue;
            };
            let reason = if t.name.trim().is_empty() {
                "Teleporte".to_owned()
            } else {
                t.name.clone()
            };
            self.teleport(pid, to_vec(t.destination), t.destination_yaw, &reason, now);
        }
    }

    /// Zona de cada jogador: `ZoneChanged` ao trocar, aviso se a zona anuncia, eventos dos mods.
    fn update_zones(&mut self) {
        if self.map.zones.is_empty() && self.map.players.values().all(|m| m.zone.is_none()) {
            return;
        }
        let mut changes: Vec<(PlayerId, Option<ZoneDef>, Option<ZoneDef>)> = Vec::new();
        {
            let MapWorld { zones, players, .. } = &mut self.map;
            for (&pid, p) in &self.players {
                let Some(mp) = players.get_mut(&pid) else {
                    continue;
                };
                let Some(pos) = p.position().or(p.spawn.map(|s| s.position)) else {
                    continue;
                };
                let now_in = zones.at(pos).and_then(|i| zones.get(i));
                if now_in != mp.zone.as_ref() {
                    let old = std::mem::replace(&mut mp.zone, now_in.cloned());
                    mp.safe = now_in.is_some_and(|z| z.safe);
                    changes.push((pid, old, now_in.cloned()));
                }
            }
        }
        for (pid, old, new) in changes {
            self.send(
                pid,
                ServerMessage::ZoneChanged(new.as_ref().map(zones::info)),
            );
            let same = old.as_ref().map(|z| &z.id) == new.as_ref().map(|z| &z.id);
            if same {
                continue;
            }
            let player = self.player_view(pid);
            if let Some(z) = &old {
                if new.is_none() && z.announce {
                    self.send(
                        pid,
                        ServerMessage::Notice {
                            text: format!("Você saiu de {}.", z.name),
                        },
                    );
                }
                if let Some(player) = player.clone() {
                    self.emit(ModEvent::ZoneLeft {
                        player,
                        zone: ZoneView::of(z),
                    });
                }
            }
            if let Some(z) = &new {
                if z.announce {
                    let rules = match (z.safe, z.pvp) {
                        (true, _) => " Área segura.",
                        (false, Some(PvpMode::NoPvp)) => " Sem PvP.",
                        (false, Some(PvpMode::Pvp | PvpMode::PvpEnforced)) => " PvP liberado.",
                        (false, None) => "",
                    };
                    self.send(
                        pid,
                        ServerMessage::Notice {
                            text: format!("Você entrou em {}.{rules}", z.name),
                        },
                    );
                }
                if let Some(player) = player {
                    self.emit(ModEvent::ZoneEntered {
                        player,
                        zone: ZoneView::of(z),
                    });
                }
            }
        }
    }

    /// Descobre os pontos de viagem em cuja área o jogador está.
    fn discover_waypoints(&mut self) {
        let mut found: Vec<(PlayerId, String, String)> = Vec::new();
        {
            let MapWorld {
                waypoints, players, ..
            } = &mut self.map;
            for (&pid, p) in &self.players {
                let (Some(mp), Some(pos)) = (players.get_mut(&pid), p.position()) else {
                    continue;
                };
                if p.life.is_dead() {
                    continue;
                }
                for w in waypoints.discovered_at(pos, |id| mp.discovered.contains(id)) {
                    found.push((pid, w.id.clone(), w.name.clone()));
                }
            }
        }
        for (pid, id, name) in found {
            self.discover(pid, &id, &name);
        }
    }

    /// Marca o ponto como descoberto, grava e avisa. `false` se ele já era conhecido.
    fn discover(&mut self, player_id: PlayerId, id: &str, name: &str) -> bool {
        let Some(mp) = self.map.players.get_mut(&player_id) else {
            return false;
        };
        if !mp.discovered.insert(id.to_owned()) {
            return false;
        }
        let account_id = mp.account_id;
        info!(player_id, ponto = id, "ponto de viagem descoberto");
        self.persist(PersistCmd::DiscoverWaypoint {
            account_id,
            waypoint: id.to_owned(),
        });
        self.send(
            player_id,
            ServerMessage::Notice {
                text: format!("Ponto de viagem descoberto: {name}"),
            },
        );
        self.send_waypoints(player_id);
        if let Some(player) = self.player_view(player_id) {
            self.emit(ModEvent::WaypointDiscovered {
                player,
                waypoint: WaypointView {
                    id: id.to_owned(),
                    name: name.to_owned(),
                },
            });
        }
        true
    }

    /// Objetos que entram e saem da área de interesse dos jogadores da vez (`player_id % period ==
    /// phase`).
    fn update_map_visibility(&mut self, period: u64, phase: u64) {
        let r_in = self.config.gameplay.view_distance;
        let r_out = r_in * (1.0 + VISIBILITY_HYSTERESIS);
        let recheck = r_in * VISIBILITY_HYSTERESIS / 2.0;
        let max_new = OBJECT_BATCHES_PER_PASS * MAP_OBJECT_BATCH_MAX;
        let mut out: Vec<(PlayerId, ServerMessage)> = Vec::new();
        {
            let map = &mut self.map;
            let Some(grid) = map.grid.as_ref() else {
                return;
            };
            let mut pending: Vec<(PlayerId, Vec<MapObjectId>, Vec<MapObjectId>)> = Vec::new();
            for (&pid, p) in &self.players {
                if u64::from(pid) % period != phase {
                    continue;
                }
                let Some(mp) = map.players.get_mut(&pid) else {
                    continue;
                };
                let Some(pos) = p.position().or(p.spawn.map(|s| s.position)) else {
                    continue;
                };
                let moved = mp.checked_at.is_none_or(|c| c.distance(pos) > recheck);
                if !(mp.dirty || moved || !mp.queued.is_empty()) {
                    continue;
                }
                // Fila apertada: tenta de novo na próxima passada (nada muda até lá).
                if p.outbound.capacity() < OUTBOUND_HEADROOM {
                    continue;
                }
                let (remove, add) = if mp.dirty || moved {
                    let v =
                        objects::visible_set(grid, pos, r_in, r_out, MAP_VISIBLE_MAX, &mp.known);
                    mp.checked_at = Some(pos);
                    mp.dirty = false;
                    let mut add = v.add;
                    mp.queued = if add.len() > max_new {
                        add.split_off(max_new)
                    } else {
                        Vec::new()
                    };
                    (v.remove, add)
                } else {
                    // Parado e com lotes pendentes: só manda os próximos, sem recalcular.
                    let n = mp.queued.len().min(max_new);
                    (Vec::new(), mp.queued.drain(..n).collect())
                };
                if !remove.is_empty() {
                    mp.known.retain(|id| remove.binary_search(id).is_err());
                }
                if !add.is_empty() {
                    mp.known.extend(add.iter().copied());
                    mp.known.sort_unstable();
                }
                if !remove.is_empty() || !add.is_empty() {
                    pending.push((pid, remove, add));
                }
            }
            for (pid, remove, add) in pending {
                let Some(account) = map.players.get(&pid).map(|m| m.account_id) else {
                    continue;
                };
                for chunk in remove.chunks(MAP_OBJECT_BATCH_MAX) {
                    out.push((pid, ServerMessage::MapObjectsDespawned(chunk.to_vec())));
                }
                for chunk in add.chunks(MAP_OBJECT_BATCH_MAX) {
                    let infos = chunk
                        .iter()
                        .filter_map(|id| map.objects.get(id))
                        .map(|o| map.info_for(o, account))
                        .collect();
                    out.push((pid, ServerMessage::MapObjectsSpawned(infos)));
                }
            }
        }
        self.outbox.extend(out);
    }

    /// Portas que fecham sozinhas.
    fn update_doors(&mut self, now: f64) {
        let mut closed = Vec::new();
        {
            let MapWorld {
                closing,
                doors,
                objects,
                ..
            } = &mut self.map;
            closing.retain(|id| {
                let (Some(door), Some(Def::Object(def))) =
                    (doors.get_mut(id), objects.get(id).map(|o| &o.def))
                else {
                    return false;
                };
                if door.auto_close(&def.door, now) {
                    closed.push((*id, door.state()));
                    return false;
                }
                door.open
            });
        }
        for (id, state) in closed {
            self.door_changed(id, state, None);
        }
    }

    /// Baús que enchem de novo.
    fn refill_chests(&mut self, now: f64) {
        let mut refilled: Vec<(MapObjectId, Refilled)> = Vec::new();
        {
            let MapWorld {
                refilling,
                chests,
                objects,
                ..
            } = &mut self.map;
            refilling.retain(|id| {
                let (Some(chest), Some(Def::Object(def))) =
                    (chests.get_mut(id), objects.get(id).map(|o| &o.def))
                else {
                    return false;
                };
                match chest.refill(&def.chest, now) {
                    Refilled::Nobody => {}
                    r => refilled.push((*id, r)),
                }
                chest.pending()
            });
        }
        let closed = MapObjectState::Chest { opened: false };
        for (id, r) in refilled {
            let to: Vec<PlayerId> = match r {
                Refilled::Nobody => continue,
                Refilled::Everyone => self.map.watchers(id),
                Refilled::Accounts(accounts) => self
                    .map
                    .watchers(id)
                    .into_iter()
                    .filter(|pid| {
                        self.map
                            .players
                            .get(pid)
                            .is_some_and(|m| accounts.contains(&m.account_id))
                    })
                    .collect(),
            };
            debug!(objeto = id, jogadores = to.len(), "baú encheu de novo");
            self.send_to_all(
                &to,
                &ServerMessage::MapObjectChanged {
                    object: id,
                    state: closed,
                },
            );
        }
    }

    // -------------------------------------------------------------------------------------
    // Interação
    // -------------------------------------------------------------------------------------

    /// O jogador usou um objeto do mapa (porta, baú, ponto de viagem).
    pub(super) fn interact_object(&mut self, player_id: PlayerId, object: MapObjectId) {
        let now = self.now();
        let Some(p) = self.players.get(&player_id) else {
            return;
        };
        if p.life.is_dead() {
            return;
        }
        let Some(o) = self.map.objects.get(&object) else {
            debug!(player_id, object, "objeto do mapa desconhecido");
            return;
        };
        let reach = match &o.def {
            Def::Waypoint(w) => OBJECT_REACH_CM.max(w.discover_radius),
            _ => OBJECT_REACH_CM,
        };
        let near = p
            .position()
            .is_some_and(|pos| pos.distance(o.position()) <= reach);
        if !near {
            self.notice(player_id, "Chegue mais perto.");
            return;
        }
        match o.def.clone() {
            Def::Object(def) if def.kind == ObjectType::Door => {
                self.use_door(player_id, object, &def, now);
            }
            Def::Object(def) if def.kind == ObjectType::Chest => {
                self.use_chest(player_id, object, &def, now);
            }
            Def::Waypoint(w) => {
                if !self.discover(player_id, &w.id, &w.name) {
                    self.notice(player_id, "Você já conhece este ponto de viagem.");
                }
            }
            _ => debug!(player_id, object, "objeto sem interação"),
        }
    }

    fn notice(&mut self, player_id: PlayerId, text: &str) {
        self.send(
            player_id,
            ServerMessage::Notice {
                text: text.to_owned(),
            },
        );
    }

    fn use_door(
        &mut self,
        player_id: PlayerId,
        id: MapObjectId,
        def: &crate::map::ObjectDef,
        now: f64,
    ) {
        let Some(p) = self.players.get(&player_id) else {
            return;
        };
        let level = p.progress.level;
        let has_key = def
            .door
            .key_item
            .as_ref()
            .is_some_and(|k| economy::quantity(&p.inventory, k) > 0);
        let Some(door) = self.map.doors.get_mut(&id) else {
            return;
        };
        match door.toggle(&def.door, level, has_key, now) {
            Ok(state) => {
                if door.open && def.door.auto_close_secs > 0 {
                    self.map.closing.insert(id);
                } else {
                    self.map.closing.remove(&id);
                }
                debug!(player_id, porta = %def.id, ?state, "porta usada");
                self.door_changed(id, state, Some(player_id));
            }
            Err(denied) => {
                let items = &self.content.items;
                let text = denied.notice(|item| {
                    items
                        .get(item)
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| item.to_owned())
                });
                self.notice(player_id, &text);
            }
        }
    }

    /// Avisa quem vê a porta e os mods.
    fn door_changed(&mut self, id: MapObjectId, state: DoorState, by: Option<PlayerId>) {
        let to = self.map.watchers(id);
        self.send_to_all(
            &to,
            &ServerMessage::MapObjectChanged {
                object: id,
                state: MapObjectState::Door(state),
            },
        );
        if self.mods.is_some()
            && let Some(o) = self.map.objects.get(&id)
        {
            let object = self.map.view(o);
            let player = by.and_then(|pid| self.player_view(pid));
            self.emit(ModEvent::DoorChanged {
                object,
                state,
                player,
            });
        }
    }

    fn use_chest(
        &mut self,
        player_id: PlayerId,
        id: MapObjectId,
        def: &crate::map::ObjectDef,
        now: f64,
    ) {
        let Some(p) = self.players.get(&player_id) else {
            return;
        };
        let (account, level) = (p.account_id, p.progress.level);
        let Some(chest) = self.map.chests.get_mut(&id) else {
            return;
        };
        if let Err(denied) = chest.open(&def.chest, account, level, now) {
            self.notice(player_id, &denied.notice());
            return;
        }
        if def.chest.respawn_secs > 0 {
            self.map.refilling.insert(id);
        }
        let (items, gold) = chests::roll(&def.chest, self.config.rates.loot, &mut self.rng);
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        let received = economy::grant(&mut p.inventory, &items, &self.content.items);
        let gold_before = p.inventory.gold;
        economy::add_gold(&mut p.inventory, gold);
        let gold_received = p.inventory.gold - gold_before;
        let name = if def.name.trim().is_empty() {
            "baú".to_owned()
        } else {
            def.name.clone()
        };
        info!(player_id, bau = %def.id, itens = received.len(), ouro = gold_received, "baú saqueado");
        self.inventory_changed(
            player_id,
            received.clone(),
            gold_received,
            &format!("saque de {name}"),
        );
        let opened = ServerMessage::MapObjectChanged {
            object: id,
            state: MapObjectState::Chest { opened: true },
        };
        let to = if def.chest.shared {
            self.map.watchers(id)
        } else {
            vec![player_id]
        };
        self.send_to_all(&to, &opened);
        if self.mods.is_some()
            && let (Some(o), Some(player)) =
                (self.map.objects.get(&id), self.player_view(player_id))
        {
            let object = self.map.view(o);
            self.emit(ModEvent::ChestOpened {
                player,
                object,
                items: received,
                gold: gold_received,
            });
        }
    }

    /// Viagem rápida: só para ponto ativo e descoberto (ou liberado), vivo e fora de combate. Sai
    /// de qualquer lugar e leva ao destino do ponto (`arrival`, ou o marcador).
    pub(super) fn travel_to(&mut self, player_id: PlayerId, waypoint: &str) {
        let now = self.now();
        let Some(p) = self.players.get(&player_id) else {
            return;
        };
        let refusal = if p.life.is_dead() {
            Some("Você está derrotado.")
        } else if now - p.life.last_combat_at < COMBAT_TIMEOUT_SECS {
            Some("Não dá para viajar durante um combate.")
        } else if self.map.waypoints.get(waypoint).is_none() {
            Some("Este ponto de viagem não existe neste servidor.")
        } else {
            let known = self.map.players.get(&player_id);
            let reachable = self.map.waypoints.reachable(waypoint, |id| {
                known.is_some_and(|m| m.discovered.contains(id))
            });
            (!reachable).then_some("Você ainda não descobriu este ponto de viagem.")
        };
        if let Some(text) = refusal {
            debug!(player_id, waypoint, text, "viagem rápida recusada");
            self.notice(player_id, text);
            return;
        }
        let Some(w) = self.map.waypoints.get(waypoint).cloned() else {
            return;
        };
        let reason = format!("Viagem rápida: {}", w.name);
        // Destino do ponto (`arrival`), ou o próprio marcador.
        let (arrival, yaw) = w.arrival_point();
        self.teleport(player_id, to_vec(arrival), yaw, &reason, now);
    }

    /// Muda o jogador de lugar (teleporte do mapa, viagem rápida, painel, mods): a posição no
    /// servidor já passa a ser o destino, começa a janela de graça e o cliente recebe `Teleported`.
    pub(super) fn teleport(
        &mut self,
        player_id: PlayerId,
        position: Vec3,
        yaw: f32,
        reason: &str,
        now: f64,
    ) -> bool {
        if !in_world(position) || !yaw.is_finite() {
            warn!(
                player_id,
                ?position,
                "teleporte para fora do mundo recusado"
            );
            return false;
        }
        let Some(p) = self.players.get_mut(&player_id) else {
            return false;
        };
        if p.life.is_dead() {
            // Derrotado só sai do lugar pelo renascimento.
            return false;
        }
        let state = p.state.get_or_insert_with(Default::default);
        state.position = position;
        state.rotation.yaw = yaw;
        state.velocity = Vec3::ZERO;
        self.map.start_grace(player_id, position, now);
        info!(player_id, ?position, reason, "jogador teleportado");
        self.send(
            player_id,
            ServerMessage::Teleported {
                position,
                yaw,
                reason: reason.to_owned(),
            },
        );
        if let Some(player) = self.player_view(player_id) {
            self.emit(ModEvent::Teleported {
                player,
                position,
                yaw,
                reason: reason.to_owned(),
            });
        }
        true
    }

    /// `WorldCmd::TeleportPlayer` (painel, editor): diz por que recusou.
    pub(super) fn teleport_player(
        &mut self,
        player_id: PlayerId,
        position: Vec3,
        yaw: f32,
        reason: &str,
    ) -> Result<(), String> {
        if !in_world(position) || !yaw.is_finite() {
            return Err("destino fora do mundo".into());
        }
        match self.players.get(&player_id) {
            None => return Err("o jogador não está mais no mundo".into()),
            Some(p) if p.life.is_dead() => {
                return Err("o jogador está derrotado; espere ele reaparecer".into());
            }
            Some(_) => {}
        }
        let now = self.now();
        if self.teleport(player_id, position, yaw, reason, now) {
            Ok(())
        } else {
            Err("teleporte recusado".into())
        }
    }

    /// Ordem de um mod: abre, fecha (tirando a tranca) ou tranca uma porta.
    pub(super) fn set_door(&mut self, id: MapObjectId, state: DoorState) -> Result<(), String> {
        let now = self.now();
        let auto_close = match self.map.objects.get(&id).map(|o| &o.def) {
            Some(Def::Object(def)) if def.kind == ObjectType::Door => def.door.auto_close_secs > 0,
            _ => return Err(format!("o objeto {id} não é uma porta do mapa")),
        };
        let Some(door) = self.map.doors.get_mut(&id) else {
            return Err(format!("o objeto {id} não é uma porta do mapa"));
        };
        let before = door.state();
        door.set(state, now);
        if door.open && auto_close {
            self.map.closing.insert(id);
        } else {
            self.map.closing.remove(&id);
        }
        if before != state {
            self.door_changed(id, state, None);
        }
        Ok(())
    }

    /// Zona em que o jogador está (mods).
    pub(super) fn zone_of(&self, player_id: PlayerId) -> Option<ZoneView> {
        let pos = self.players.get(&player_id)?.position()?;
        let zone = self.map.zones.at(pos)?;
        self.map.zones.get(zone).map(ZoneView::of)
    }

    /// Modo de combate entre dois jogadores: o mais restritivo entre os lugares dos dois (a zona
    /// de cada um, ou o modo do servidor).
    pub(super) fn pvp_mode_between(&self, a: PlayerId, b: PlayerId) -> PvpMode {
        let server = self.config.gameplay.pvp_mode;
        let at = |id: PlayerId| {
            self.players
                .get(&id)
                .and_then(|p| p.position())
                .map_or(server, |pos| self.map.rules_at(pos, server).0)
        };
        zones::stricter(at(a), at(b))
    }

    /// `p` está numa zona segura?
    pub(super) fn safe_at(&self, p: Option<Vec3>) -> bool {
        p.is_some_and(|p| self.map.rules_at(p, self.config.gameplay.pvp_mode).1)
    }

    // -------------------------------------------------------------------------------------
    // Editor
    // -------------------------------------------------------------------------------------

    pub(super) fn live_view(&self) -> LiveView {
        LiveView {
            players: self
                .players
                .iter()
                .filter_map(|(&player_id, p)| {
                    let state = p.state?;
                    Some(LivePlayer {
                        player_id,
                        nickname: p.info.nickname.clone(),
                        position: state.position,
                        yaw: state.rotation.yaw,
                    })
                })
                .collect(),
            entities: self
                .entities
                .iter()
                .map(|e| LiveEntity {
                    entity: e.id,
                    name: e.profile.name.clone(),
                    kind: e.profile.kind,
                    position: e.position,
                    alive: e.alive(),
                })
                .collect(),
        }
    }

    pub(super) fn request_map_export(
        &mut self,
        player_id: PlayerId,
        radius: f32,
        reply: oneshot::Sender<Result<Vec<NativeObject>, String>>,
    ) {
        if !self.players.contains_key(&player_id) {
            let _ = reply.send(Err("o jogador não está online".into()));
            return;
        }
        if let Some(old) = self.map.export.take() {
            let _ = old.reply.send(Err("outra importação começou".into()));
        }
        self.map.next_request = self.map.next_request.wrapping_add(1);
        let request = self.map.next_request;
        let radius = if radius.is_finite() {
            radius.clamp(100.0, arcantia_protocol::world_map::MAP_EXPORT_RADIUS_MAX)
        } else {
            arcantia_protocol::world_map::MAP_EXPORT_RADIUS_MAX
        };
        self.map.export = Some(PendingExport {
            player_id,
            request,
            objects: Vec::new(),
            reply,
            deadline: Instant::now() + EXPORT_TIMEOUT,
        });
        info!(
            player_id,
            request, radius, "importação do mapa do jogo pedida"
        );
        self.send(
            player_id,
            ServerMessage::MapExportRequest { request, radius },
        );
    }

    pub(super) fn map_export_chunk(
        &mut self,
        player_id: PlayerId,
        request: u32,
        objects: Vec<NativeObject>,
        done: bool,
    ) {
        let Some(pending) = self.map.export.as_mut() else {
            return;
        };
        if pending.player_id != player_id || pending.request != request {
            warn!(player_id, request, "pedaço de importação fora de contexto");
            return;
        }
        let room =
            arcantia_protocol::world_map::MAP_EXPORT_MAX.saturating_sub(pending.objects.len());
        pending.objects.extend(objects.into_iter().take(room));
        if done && let Some(finished) = self.map.export.take() {
            info!(
                player_id,
                objetos = finished.objects.len(),
                "importação do mapa do jogo concluída"
            );
            let _ = finished.reply.send(Ok(finished.objects));
        }
    }

    /// Desiste da importação que passou do prazo ou cujo jogador saiu. Chamado no tick.
    pub(super) fn expire_map_export(&mut self, now: Instant) {
        let Some(pending) = self.map.export.as_ref() else {
            return;
        };
        let why = if !self.players.contains_key(&pending.player_id) {
            "o jogador saiu antes de terminar a importação"
        } else if now >= pending.deadline {
            "o cliente não respondeu a tempo (está com o mod atualizado?)"
        } else {
            return;
        };
        if let Some(p) = self.map.export.take() {
            warn!(
                player_id = p.player_id,
                why, "importação do mapa do jogo cancelada"
            );
            let _ = p.reply.send(Err(why.into()));
        }
    }
}
