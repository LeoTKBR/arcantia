//! O mundo visto pelos mods: eventos que saem do ator ([`ModEvent`]) e pedidos que voltam
//! ([`ModAction`], dentro de [`super::WorldCmd::Mod`]).
//!
//! O ator nunca espera um mod. Os eventos vão por `try_send` numa fila limitada ([`ModSink`]) e o
//! que não couber é descartado e contado. Cada pedido é conferido aqui como se viesse de fora e
//! responde por um `oneshot`: quem espera é a thread dos mods (`crate::mods`), não o mundo.
//!
//! **Chat:** se algum mod ouve o chat, a mensagem fica retida ([`World::hold_chat`]) até a decisão
//! dele ou até [`CHAT_DECISION_SECS`], sempre na ordem em que chegou. Sem decisão, passa como veio.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use arcantia_protocol::{
    Actor, DoorState, EntityId, EntityKind, Gender, House, Inventory, ItemStack, MapObjectId,
    PlayerId, PvpMode, ServerMessage, Vec3, Weather, validate,
};
use serde::Serialize;
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::chat::ChatRecord;
use super::entities::{self, Entity, Profile};
use super::{OUTBOUND_HEADROOM, PersistCmd, World, economy};
use crate::db::{AccountId, Role};

/// Eventos à espera dos mods.
pub const EVENT_QUEUE: usize = 4096;
/// Quanto uma mensagem do chat espera pela decisão dos mods.
pub const CHAT_DECISION_SECS: f64 = 0.5;
/// Criaturas/NPCs criados por mods ao mesmo tempo (soma de todos os mods).
pub const MAX_MOD_ENTITIES: usize = 500;
/// Primeiro id das entidades criadas por mods. As de `content/` começam em 1.
pub const MOD_ENTITY_BASE: EntityId = 1_000_000;
/// Linhas numa única mensagem de mod.
pub const MAX_MESSAGE_LINES: usize = 12;
/// Tamanho do motivo mostrado ao jogador (item recebido, expulsão).
const MAX_REASON: usize = 120;

/// Jogador como os mods veem. Sem IP, e-mail ou token: isso nunca chega a um script.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: PlayerId,
    pub account_id: AccountId,
    pub nickname: String,
    pub house: House,
    pub gender: Gender,
    /// `"player"`, `"moderator"` ou `"admin"`.
    pub role: &'static str,
    pub level: u32,
    pub experience: u64,
    pub health: f32,
    pub max_health: f32,
    pub alive: bool,
    pub gold: u64,
    pub position: Option<Vec3>,
}

/// Criatura ou NPC como os mods veem.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityView {
    pub id: EntityId,
    /// Id em `content/`.
    pub def: String,
    /// `"creature"` ou `"npc"`.
    pub kind: &'static str,
    pub name: String,
    pub level: u32,
    pub health: f32,
    pub max_health: f32,
    pub alive: bool,
    pub position: Vec3,
}

/// Objeto do mapa como os mods veem (`arcantia.map.objects()` e eventos de porta e baú).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapObjectView {
    pub id: MapObjectId,
    /// `id` no TOML do mapa.
    pub key: String,
    /// `"prop"`, `"door"`, `"chest"`, `"teleport"`, `"waypoint"` ou `"label"`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub name: String,
    pub position: Vec3,
    /// Só portas: `"open"`, `"closed"` ou `"locked"`.
    pub door: Option<DoorState>,
}

/// Zona do mapa como os mods veem.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneView {
    pub id: String,
    pub name: String,
    /// `null` = o modo do servidor.
    pub pvp: Option<PvpMode>,
    pub safe: bool,
}

impl ZoneView {
    pub fn of(z: &crate::map::ZoneDef) -> Self {
        Self {
            id: z.id.clone(),
            name: z.name.clone(),
            pvp: z.pvp,
            safe: z.safe,
        }
    }
}

/// Ponto de viagem rápida como os mods veem.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WaypointView {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Killer {
    Player(PlayerView),
    Entity(EntityView),
}

/// O que aconteceu no mundo.
#[derive(Debug, Clone, PartialEq)]
pub enum ModEvent {
    PlayerJoin(PlayerView),
    PlayerLeave(PlayerView),
    /// Mensagem retida à espera de [`super::WorldCmd::ModChat`] com o mesmo `ticket`.
    Chat {
        ticket: u64,
        player: PlayerView,
        text: String,
    },
    /// Linha que começou com o prefixo de comando, já sem ele.
    Command {
        player: PlayerView,
        text: String,
    },
    PlayerDied {
        player: PlayerView,
        killer: Option<Killer>,
    },
    EntityDied {
        entity: EntityView,
        killer: Option<PlayerView>,
    },
    LevelUp {
        player: PlayerView,
        level: u32,
        previous: u32,
    },
    // --- Mapa do servidor ---
    /// Porta abriu, fechou ou foi trancada (`player` = quem usou; `None` = sozinha ou um mod).
    DoorChanged {
        object: MapObjectView,
        state: DoorState,
        player: Option<PlayerView>,
    },
    /// Baú saqueado (o que de fato entrou no inventário).
    ChestOpened {
        player: PlayerView,
        object: MapObjectView,
        items: Vec<ItemStack>,
        gold: u64,
    },
    /// O servidor mudou o jogador de lugar (teleporte, viagem rápida, painel, mod).
    Teleported {
        player: PlayerView,
        position: Vec3,
        yaw: f32,
        reason: String,
    },
    ZoneEntered {
        player: PlayerView,
        zone: ZoneView,
    },
    ZoneLeft {
        player: PlayerView,
        zone: ZoneView,
    },
    WaypointDiscovered {
        player: PlayerView,
        waypoint: WaypointView,
    },
}

/// Saída de eventos do mundo para a thread dos mods.
#[derive(Debug, Clone)]
pub struct ModSink {
    tx: mpsc::Sender<ModEvent>,
    dropped: Arc<AtomicU64>,
    chat_filter: Arc<AtomicBool>,
}

impl ModSink {
    pub fn channel() -> (Self, mpsc::Receiver<ModEvent>) {
        let (tx, rx) = mpsc::channel(EVENT_QUEUE);
        let sink = Self {
            tx,
            dropped: Arc::default(),
            chat_filter: Arc::default(),
        };
        (sink, rx)
    }

    /// Nunca espera: com a fila cheia (ou sem ninguém ouvindo) descarta, conta e devolve `false`.
    fn send(&self, event: ModEvent) -> bool {
        let sent = self.tx.try_send(event).is_ok();
        if !sent {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        sent
    }
}

/// O outro lado do [`ModSink`], com a thread dos mods: não segura a fila aberta.
#[derive(Debug, Clone)]
pub struct ModSinkControl {
    dropped: Arc<AtomicU64>,
    chat_filter: Arc<AtomicBool>,
}

impl ModSinkControl {
    pub fn of(sink: &ModSink) -> Self {
        Self {
            dropped: sink.dropped.clone(),
            chat_filter: sink.chat_filter.clone(),
        }
    }

    /// Eventos descartados desde que o servidor subiu.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Algum mod ouve o chat: as mensagens passam por ele antes de serem distribuídas.
    pub fn set_chat_filter(&self, on: bool) {
        self.chat_filter.store(on, Ordering::Relaxed);
    }
}

/// Pedido de um mod ao mundo.
#[derive(Debug, Clone, PartialEq)]
pub enum ModAction {
    Players,
    Player(PlayerId),
    Inventory(PlayerId),
    Time,
    Message {
        player: PlayerId,
        text: String,
    },
    Broadcast {
        text: String,
    },
    Kick {
        player: PlayerId,
        reason: String,
    },
    GiveItem {
        player: PlayerId,
        item: String,
        quantity: u32,
        reason: String,
    },
    /// Tira a quantidade inteira ou nada.
    TakeItem {
        player: PlayerId,
        item: String,
        quantity: u32,
    },
    /// Negativo = tira (a quantia inteira ou nada).
    AddGold {
        player: PlayerId,
        amount: i64,
        reason: String,
    },
    SetTime {
        hour: f32,
    },
    SetWeather {
        weather: Weather,
    },
    SpawnEntity {
        def: String,
        position: Vec3,
        yaw: f32,
        /// Renasce depois de derrotada, com o tempo do conteúdo. Senão, some com o corpo.
        respawn: bool,
        /// Id do mod que cria: só ele pode removê-la depois ([`ModAction::RemoveEntity`]).
        owner: String,
    },
    Entity(EntityId),
    /// Só entidades criadas pelo próprio mod (`owner`).
    RemoveEntity {
        entity: EntityId,
        owner: String,
    },
    // --- Mapa do servidor ---
    /// Leva um jogador a um lugar (mesmo caminho do teleporte do mapa).
    Teleport {
        player: PlayerId,
        position: Vec3,
        yaw: f32,
    },
    /// Abre, fecha (tirando a tranca) ou tranca uma porta do mapa.
    SetDoor {
        object: MapObjectId,
        state: DoorState,
    },
    /// Lista básica dos objetos do mapa.
    MapObjects,
    /// Zona em que o jogador está.
    ZoneOf(PlayerId),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ModReply {
    Players(Vec<PlayerView>),
    Player(Option<PlayerView>),
    Inventory(Option<Inventory>),
    Time {
        hour: f32,
        weather: Weather,
        day_length_secs: u32,
        players: usize,
    },
    Entity(Option<EntityView>),
    Done(bool),
    Count(u32),
    MapObjects(Vec<MapObjectView>),
    Zone(Option<ZoneView>),
}

/// Mensagem do chat à espera da decisão dos mods.
#[derive(Debug)]
pub(super) struct PendingChat {
    ticket: u64,
    player_id: PlayerId,
    account_id: AccountId,
    nickname: String,
    text: String,
    deadline: f64,
    /// `Some(None)` = cancelada; `Some(Some(texto))` = distribuir este texto.
    decision: Option<Option<String>>,
}

const OFFLINE: &str = "o jogador não está online";
const SLOW: &str = "a conexão do jogador está lenta demais agora";

/// Uma mensagem por linha, com as mesmas regras do chat.
fn message_lines(text: &str) -> Result<Vec<String>, String> {
    let lines = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(validate::chat)
        .collect::<Result<Vec<_>, _>>()?;
    if lines.is_empty() {
        return Err("mensagem vazia".into());
    }
    if lines.len() > MAX_MESSAGE_LINES {
        return Err(format!("mensagem com mais de {MAX_MESSAGE_LINES} linhas"));
    }
    Ok(lines)
}

fn reason_text(reason: &str) -> String {
    reason
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_REASON)
        .collect()
}

fn entity_view(e: &Entity) -> EntityView {
    EntityView {
        id: e.id,
        def: e.profile.def_id.clone(),
        kind: match e.profile.kind {
            EntityKind::Creature => "creature",
            EntityKind::Npc => "npc",
        },
        name: e.profile.name.clone(),
        level: e.profile.level,
        health: e.health,
        max_health: e.profile.max_health,
        alive: e.alive(),
        position: e.position,
    }
}

impl World {
    /// `None` se o jogador não existe ou se os mods estão desligados (nem monta a cópia).
    pub(super) fn player_view(&self, id: PlayerId) -> Option<PlayerView> {
        self.mods.as_ref()?;
        Some(self.view_of(id, self.players.get(&id)?))
    }

    fn view_of(&self, id: PlayerId, p: &super::Player) -> PlayerView {
        let role = if self.config.mods.is_admin(&p.info.nickname) {
            Role::Admin
        } else {
            p.role
        };
        PlayerView {
            id,
            account_id: p.account_id,
            nickname: p.info.nickname.clone(),
            house: p.info.appearance.house,
            gender: p.info.appearance.gender,
            role: role.as_str(),
            level: p.progress.level,
            experience: p.progress.experience,
            health: p.life.vitals.health,
            max_health: p.life.vitals.max_health,
            alive: !p.life.is_dead(),
            gold: p.inventory.gold,
            position: p.position().or(p.spawn.map(|s| s.position)),
        }
    }

    pub(super) fn emit(&self, event: ModEvent) -> bool {
        self.mods.as_ref().is_some_and(|m| m.send(event))
    }

    pub(super) fn emit_player_died(&self, victim: PlayerId, source: Option<Actor>) {
        let Some(player) = self.player_view(victim) else {
            return;
        };
        let killer = match source {
            Some(Actor::Player(id)) => self.player_view(id).map(Killer::Player),
            Some(Actor::Entity(id)) => self
                .entity_index(id)
                .map(|i| Killer::Entity(entity_view(&self.entities[i]))),
            None => None,
        };
        self.emit(ModEvent::PlayerDied { player, killer });
    }

    pub(super) fn emit_entity_died(&self, idx: usize, killer: PlayerId) {
        if self.mods.is_none() {
            return;
        }
        if let Some(e) = self.entities.get(idx) {
            self.emit(ModEvent::EntityDied {
                entity: entity_view(e),
                killer: self.player_view(killer),
            });
        }
    }

    // -------------------------------------------------------------------------------------
    // Chat e comandos
    // -------------------------------------------------------------------------------------

    /// `/comando`: vai para os mods e não aparece no chat nem no registro dele. Devolve `false`
    /// se a linha não é um comando.
    pub(super) fn mod_command(&mut self, player_id: PlayerId, text: &str) -> bool {
        let Some(command) = text.strip_prefix(self.config.mods.command_prefix.as_str()) else {
            return false;
        };
        let Some(player) = self.player_view(player_id) else {
            return false;
        };
        // Só o nome: os argumentos podem ser uma conversa particular.
        let name = command.split_whitespace().next().unwrap_or_default();
        info!(player_id, apelido = %player.nickname, comando = ?name, "comando");
        let sent = self.emit(ModEvent::Command {
            player,
            text: command.to_owned(),
        });
        if !sent {
            self.send(
                player_id,
                ServerMessage::Notice {
                    text: "Os comandos estão indisponíveis agora. Tente de novo.".into(),
                },
            );
        }
        true
    }

    /// Põe a mensagem na fila do chat. Sem mod ouvindo, ela já entra decidida e sai na hora.
    pub(super) fn hold_chat(&mut self, player_id: PlayerId, text: String, now: f64) {
        let Some(p) = self.players.get(&player_id) else {
            return;
        };
        let (account_id, nickname) = (p.account_id, p.info.nickname.clone());
        self.next_ticket += 1;
        let ticket = self.next_ticket;
        let filtered = self
            .mods
            .as_ref()
            .is_some_and(|m| m.chat_filter.load(Ordering::Relaxed));
        let waiting = filtered
            && self.player_view(player_id).is_some_and(|player| {
                self.emit(ModEvent::Chat {
                    ticket,
                    player,
                    text: text.clone(),
                })
            });
        self.pending_chat.push_back(PendingChat {
            ticket,
            player_id,
            account_id,
            nickname,
            decision: (!waiting).then(|| Some(text.clone())),
            text,
            deadline: now + CHAT_DECISION_SECS,
        });
        self.release_chat(now);
    }

    /// Decisão dos mods sobre uma mensagem retida (`None` = cancelada).
    pub(super) fn decide_chat(&mut self, ticket: u64, text: Option<String>) {
        let now = self.now();
        // Se já venceu e saiu, não há o que fazer.
        if let Some(p) = self.pending_chat.iter_mut().find(|p| p.ticket == ticket) {
            let text = text.and_then(|t| {
                validate::chat(&t)
                    .inspect_err(|why| warn!("um mod trocou o texto por um inválido: {why}"))
                    .ok()
            });
            p.decision = Some(text);
        }
        self.release_chat(now);
    }

    /// Distribui, na ordem, o que já foi decidido ou venceu.
    pub(super) fn release_chat(&mut self, now: f64) {
        while let Some(front) = self.pending_chat.front_mut() {
            let decision = match front.decision.take() {
                Some(decision) => decision,
                None if now >= front.deadline => {
                    warn!("os mods demoraram a decidir; a mensagem passou sem filtro");
                    Some(front.text.clone())
                }
                None => break,
            };
            let Some(entry) = self.pending_chat.pop_front() else {
                break;
            };
            match decision {
                Some(text) => self.deliver_chat(
                    entry.player_id,
                    ChatRecord {
                        account_id: entry.account_id,
                        nickname: entry.nickname,
                        text,
                        sent_at: crate::now_unix(),
                    },
                ),
                None => info!(
                    player_id = entry.player_id,
                    apelido = %entry.nickname,
                    texto = ?entry.text,
                    "mensagem cancelada por um mod"
                ),
            }
        }
    }

    // -------------------------------------------------------------------------------------
    // Pedidos
    // -------------------------------------------------------------------------------------

    pub(super) fn mod_action(&mut self, action: ModAction) -> Result<ModReply, String> {
        let now = self.now();
        Ok(match action {
            ModAction::Players => ModReply::Players(
                self.players
                    .iter()
                    .map(|(&id, p)| self.view_of(id, p))
                    .collect(),
            ),
            ModAction::Player(id) => ModReply::Player(self.player_view(id)),
            ModAction::Inventory(id) => {
                ModReply::Inventory(self.players.get(&id).map(|p| p.inventory.clone()))
            }
            ModAction::Time => {
                let t = self.clock.at(now);
                ModReply::Time {
                    hour: t.hour,
                    weather: t.weather,
                    day_length_secs: t.day_length_secs,
                    players: self.players.len(),
                }
            }
            ModAction::Message { player, text } => {
                let lines = message_lines(&text)?;
                // Com a fila apertada, um mod falante não pode derrubar o jogador.
                let room = self.has_room(player);
                if room {
                    for text in lines {
                        self.send(player, ServerMessage::Notice { text });
                    }
                }
                ModReply::Done(room)
            }
            ModAction::Broadcast { text } => {
                let lines = message_lines(&text)?;
                let to: Vec<PlayerId> = self
                    .players
                    .keys()
                    .copied()
                    .filter(|&id| self.has_room(id))
                    .collect();
                for text in lines {
                    self.send_to_all(&to, &ServerMessage::Notice { text });
                }
                ModReply::Count(u32::try_from(to.len()).unwrap_or(u32::MAX))
            }
            ModAction::Kick { player, reason } => {
                let reason = reason_text(&reason);
                let online = self.players.contains_key(&player);
                if let Some(p) = self.players.get(&player) {
                    p.kick(&reason);
                    info!(player_id = player, %reason, "jogador expulso por um mod");
                }
                self.leave(player);
                ModReply::Done(online)
            }
            ModAction::GiveItem {
                player,
                item,
                quantity,
                reason,
            } => {
                let max_stack = self.item_max_stack(&item)?;
                let added = economy::add(self.purse(player)?, &item, quantity, max_stack);
                if added > 0 {
                    let items = vec![ItemStack {
                        item,
                        quantity: added,
                    }];
                    self.inventory_changed(player, items, 0, &reason);
                }
                ModReply::Count(added)
            }
            ModAction::TakeItem {
                player,
                item,
                quantity,
            } => {
                self.item_max_stack(&item)?;
                let taken = economy::take(self.purse(player)?, &item, quantity);
                if taken {
                    self.inventory_changed(player, Vec::new(), 0, "");
                }
                ModReply::Done(taken)
            }
            ModAction::AddGold {
                player,
                amount,
                reason,
            } => {
                let purse = self.purse(player)?;
                let before = purse.gold;
                if amount >= 0 {
                    economy::add_gold(purse, amount.unsigned_abs());
                } else if let Some(left) = before.checked_sub(amount.unsigned_abs()) {
                    purse.gold = left;
                } else {
                    return Ok(ModReply::Done(false));
                }
                let received = purse.gold.saturating_sub(before);
                self.inventory_changed(player, Vec::new(), received, &reason);
                ModReply::Done(true)
            }
            ModAction::SetTime { hour } => {
                if !(0.0..24.0).contains(&hour) {
                    return Err("a hora precisa estar entre 0:00 e 23:59".into());
                }
                self.clock.set_hour(hour, now);
                self.broadcast_time(now);
                ModReply::Done(true)
            }
            ModAction::SetWeather { weather } => {
                self.clock.set_weather(weather, now);
                self.broadcast_time(now);
                ModReply::Done(true)
            }
            ModAction::SpawnEntity {
                def,
                position,
                yaw,
                respawn,
                owner,
            } => ModReply::Entity(Some(
                self.spawn_mod_entity(&def, position, yaw, respawn, &owner)?,
            )),
            ModAction::Entity(id) => {
                let found = self.entity_index(id);
                ModReply::Entity(found.map(|i| entity_view(&self.entities[i])))
            }
            ModAction::RemoveEntity { entity: id, owner } => {
                if !(MOD_ENTITY_BASE..super::map::MAP_ENTITY_BASE).contains(&id) {
                    return Err("só dá para remover criaturas e NPCs criados por mods".into());
                }
                let Some(idx) = self.entity_index(id) else {
                    return Ok(ModReply::Done(false));
                };
                if self.entities[idx].spawn_id != owner {
                    return Err(format!(
                        "a entidade {id} foi criada por outro mod: só quem a criou pode removê-la"
                    ));
                }
                self.remove_mod_entity(idx);
                ModReply::Done(true)
            }
            ModAction::Teleport {
                player,
                position,
                yaw,
            } => {
                if !(position.is_finite() && yaw.is_finite()) {
                    return Err("posição ou yaw inválido".into());
                }
                let in_world = [position.x, position.y, position.z]
                    .iter()
                    .all(|v| v.abs() <= validate::WORLD_BOUND);
                if !in_world {
                    return Err("posição fora dos limites do mundo".into());
                }
                ModReply::Done(self.teleport(player, position, yaw, "Teleporte do servidor", now))
            }
            ModAction::SetDoor { object, state } => {
                self.set_door(object, state)?;
                ModReply::Done(true)
            }
            ModAction::MapObjects => ModReply::MapObjects(self.map.object_views()),
            ModAction::ZoneOf(player) => ModReply::Zone(self.zone_of(player)),
        })
    }

    fn has_room(&self, id: PlayerId) -> bool {
        self.players
            .get(&id)
            .is_some_and(|p| p.outbound.capacity() >= OUTBOUND_HEADROOM)
    }

    /// Inventário a alterar, se o jogador puder receber a notícia da mudança.
    fn purse(&mut self, id: PlayerId) -> Result<&mut Inventory, String> {
        let room = self.has_room(id);
        let p = self.players.get_mut(&id).ok_or(OFFLINE)?;
        if room {
            Ok(&mut p.inventory)
        } else {
            Err(SLOW.into())
        }
    }

    fn item_max_stack(&self, item: &str) -> Result<u32, String> {
        self.content
            .items
            .get(item)
            .map(|i| i.max_stack)
            .ok_or_else(|| format!("o item \"{item}\" não existe em content/"))
    }

    /// Grava e mostra o inventário novo; `items`/`gold` = o que acabou de receber.
    pub(super) fn inventory_changed(
        &mut self,
        player_id: PlayerId,
        items: Vec<ItemStack>,
        gold: u64,
        reason: &str,
    ) {
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        p.touched = true;
        let (account_id, inventory) = (p.account_id, p.inventory.clone());
        self.persist(PersistCmd::SaveInventory {
            account_id,
            inventory: inventory.clone(),
        });
        if !items.is_empty() || gold > 0 {
            self.send(
                player_id,
                ServerMessage::ItemsReceived {
                    items,
                    gold,
                    reason: reason_text(reason),
                },
            );
        }
        self.send(player_id, ServerMessage::Inventory(inventory));
    }

    fn broadcast_time(&mut self, now: f64) {
        self.last_time_broadcast = now;
        let time = self.clock.at(now);
        self.broadcast(ServerMessage::WorldTime(time), None);
    }

    fn spawn_mod_entity(
        &mut self,
        def: &str,
        position: Vec3,
        yaw: f32,
        respawn: bool,
        owner: &str,
    ) -> Result<EntityView, String> {
        let in_world = |v: f32| v.is_finite() && v.abs() <= validate::WORLD_BOUND;
        if !(in_world(position.x) && in_world(position.y) && in_world(position.z)) {
            return Err("posição fora dos limites do mundo".into());
        }
        if !yaw.is_finite() {
            return Err("yaw inválido".into());
        }
        // `mod_entities` também indexa as criaturas do mapa, que não contam aqui.
        if self.mod_entities.len() - self.map.spawned_entities() >= MAX_MOD_ENTITIES {
            return Err(format!(
                "já há {MAX_MOD_ENTITIES} criaturas/NPCs criados por mods no mundo"
            ));
        }
        let (profile, rate) = if let Some(c) = self.content.creatures.get(def) {
            (Profile::creature(c), self.config.rates.spawn)
        } else if let Some(n) = self.content.npcs.get(def) {
            (Profile::npc(n), 1.0)
        } else {
            return Err(format!(
                "\"{def}\" não é uma criatura nem um NPC de content/"
            ));
        };
        let respawn_secs = if respawn {
            entities::respawn_delay(profile.respawn_secs, rate)
        } else {
            f64::INFINITY
        };
        // Nunca reaproveitado: um mod com um id antigo não alcança a entidade de outro.
        let id = self.next_mod_entity;
        self.next_mod_entity = id.checked_add(1).ok_or("acabaram os ids de entidade")?;
        // Nas entidades de mods, `spawn_id` guarda o dono (id do mod), conferido no `RemoveEntity`.
        let entity = Entity::new(id, Arc::new(profile), owner, position, yaw, respawn_secs);
        let view = entity_view(&entity);
        self.mod_entities.insert(id, self.entities.len());
        self.entities.push(entity);
        Ok(view)
    }

    /// As entidades de mods (e as do mapa) ficam no fim da lista: a troca com a última nunca mexe nas
    /// de `content/`. Quem a via recebe `EntitiesDespawned` no próximo recálculo de visibilidade.
    pub(super) fn remove_mod_entity(&mut self, idx: usize) {
        let removed = self.entities.swap_remove(idx);
        self.mod_entities.remove(&removed.id);
        if let Some(moved) = self.entities.get(idx) {
            self.mod_entities.insert(moved.id, idx);
        }
    }

    /// Some com as entidades de mods derrotadas que não renascem.
    pub(super) fn reap_mod_entities(&mut self, now: f64) {
        let gone: Vec<EntityId> = self
            .mod_entities
            .iter()
            .filter(|&(_, &idx)| {
                self.entities
                    .get(idx)
                    .is_some_and(|e| e.respawn_secs.is_infinite() && !e.visible(now))
            })
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            if let Some(idx) = self.entity_index(id) {
                self.remove_mod_entity(idx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServerConfig;
    use crate::content::ContentPack;
    use crate::world::WorldIo;
    use crate::world::rng::Rng;

    fn world() -> World {
        let content = r#"
            [[creature]]
            id = "rato"
            name = "Rato"
            archetype = "BP_Rat_C"
            level = 1
            health = 10.0
            damage = { min = 1.0, max = 1.0 }
            [[spawn]]
            id = "toca"
            entity = "rato"
            position = [0.0, 0.0, 0.0]
            count = 2
            radius = 100.0
        "#;
        let content = ContentPack::from_sources([("teste.toml".into(), content)]).unwrap();
        let (persist, _) = mpsc::channel(8);
        let (chat, _) = mpsc::channel(8);
        let io = WorldIo {
            persist,
            chat,
            recent_chat: Vec::new(),
            mods: Some(ModSink::channel().0),
        };
        World::new(ServerConfig::default(), content, 1, io, Rng::new(1))
    }

    #[tokio::test]
    async fn mod_entities_come_and_go_without_moving_the_others() {
        let mut w = world();
        let spawn = |w: &mut World, respawn| {
            let at = Vec3::new(1.0, 2.0, 3.0);
            w.spawn_mod_entity("rato", at, 0.0, respawn, "a")
                .unwrap()
                .id
        };
        let ids: Vec<_> = (0..3).map(|_| spawn(&mut w, false)).collect();
        let stays = spawn(&mut w, true);
        assert_eq!(w.entities.len(), 6);
        let remove_as = |w: &mut World, id, owner: &str| {
            let owner = owner.to_owned();
            w.mod_action(ModAction::RemoveEntity { entity: id, owner })
        };
        let remove = |w: &mut World, id| remove_as(w, id, "a");
        let foreign = remove_as(&mut w, ids[0], "b").unwrap_err();
        assert!(foreign.contains("outro mod"), "{foreign}");
        assert_eq!(remove(&mut w, ids[0]), Ok(ModReply::Done(true)));
        assert_eq!(remove(&mut w, ids[0]), Ok(ModReply::Done(false)));
        assert!(remove(&mut w, 1).is_err(), "a do conteúdo fica");
        for id in [1, 2, ids[1], ids[2], stays] {
            let idx = w.entity_index(id).unwrap();
            assert_eq!(w.entities[idx].id, id);
        }
        assert_eq!(w.entity_index(3), None);

        // Derrotadas: a que não renasce some com o corpo.
        for id in [ids[1], stays] {
            let idx = w.entity_index(id).unwrap();
            assert!(w.entities[idx].take_damage(1e9, None, 10.0).died);
        }
        w.reap_mod_entities(10.0 + entities::CORPSE_SECS - 0.1);
        assert!(w.entity_index(ids[1]).is_some(), "corpo ainda visível");
        w.reap_mod_entities(10.0 + entities::CORPSE_SECS + 0.1);
        assert_eq!(w.entity_index(ids[1]), None);
        assert!(w.entity_index(stays).is_some() && w.entity_index(ids[2]).is_some());

        let mut refused = |def: &str, at| w.spawn_mod_entity(def, at, 0.0, false, "a").is_err();
        assert!(refused("rato", Vec3::new(f32::NAN, 0.0, 0.0)));
        assert!(refused("dragao", Vec3::ZERO));
        while w.mod_entities.len() - w.map.spawned_entities() < MAX_MOD_ENTITIES {
            spawn(&mut w, false);
        }
        let full = w.spawn_mod_entity("rato", Vec3::ZERO, 0.0, false, "a");
        assert!(full.unwrap_err().contains("500"));
    }

    #[tokio::test]
    async fn time_and_messages_are_checked() {
        let mut w = world();
        let snow = Weather::Snow;
        w.mod_action(ModAction::SetTime { hour: 20.5 }).unwrap();
        w.mod_action(ModAction::SetWeather { weather: snow })
            .unwrap();
        let Ok(ModReply::Time { hour, weather, .. }) = w.mod_action(ModAction::Time) else {
            panic!("sem hora");
        };
        assert!((hour - 20.5).abs() < 0.01, "{hour}");
        assert_eq!(weather, snow);
        assert!(w.mod_action(ModAction::SetTime { hour: 24.0 }).is_err());
        assert!(w.mod_action(ModAction::SetTime { hour: f32::NAN }).is_err());

        assert_eq!(message_lines("a\n\n b ").unwrap(), ["a", "b"]);
        assert!(message_lines(" \n").is_err());
        assert!(message_lines(&"x\n".repeat(MAX_MESSAGE_LINES + 1)).is_err());
        assert!(message_lines(&"x".repeat(validate::CHAT_MAX + 1)).is_err());
    }
}
