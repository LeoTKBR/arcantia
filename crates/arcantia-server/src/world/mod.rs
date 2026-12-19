//! Estado autoritativo do mundo, implementado como **ator**.
//!
//! Uma única task é dona de [`World`] e processa [`WorldCmd`] em sequência. As sessões
//! (uma task por conexão) só se comunicam com o mundo por meio de [`WorldHandle`].
//! Isso elimina locks e torna a lógica de jogo determinística e testável.
//!
//! O mundo **não faz IO de banco**: quem autentica e carrega o personagem é a sessão (antes
//! do `Join`), e as gravações saem por um canal de persistência ([`PersistCmd`]) consumido
//! por uma task separada (`lib.rs`). **Quando** salvar é decidido por [`persistence`].
//!
//! Regras puras, cada uma testada no próprio módulo:
//! [`combat`] (vida, dano, recargas, morte, proteção), [`entities`] (spawns e IA das
//! criaturas/NPCs), [`economy`] (inventário, lojas, saque), [`clock`] (hora e clima),
//! [`progression`] (XP/nível/PvP), [`chat`] (histórico e limite de envio), [`interest`] (quem vê
//! o quê) e [`rng`]. [`mods`] liga o mundo aos scripts do dono, sem nunca esperar por eles.
//! [`map`] aplica o mapa do servidor (objetos, portas, baús, teleportes, viagem rápida, zonas e os
//! spawns do mapa).
//!
//! Escala: tudo que é por tick usa grades espaciais ([`interest::Grid`]) — a IA só procura
//! jogadores perto de cada criatura. Os eventos de combate vão para os envolvidos e para quem vê
//! o ator pela área de interesse (no máximo `max_visible_players` por jogador, os mesmos que recebem
//! os estados dele); só morte e reaparecimento vão para todos a até `view_distance` (ver
//! [`World::player_watchers`]). Mensagens de controle passam por uma caixa de saída ([`World::flush`])
//! que conta o que foi enviado e desconecta quem não dá conta da própria fila.

pub mod chat;
pub mod clock;
pub mod combat;
pub mod economy;
pub mod entities;
pub mod interest;
pub mod map;
pub mod mods;
pub mod persistence;
pub mod progression;
pub mod replication;
pub mod rng;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use arcantia_protocol::{
    Actor, Character, CharacterLook, ChatEntry, DamageEvent, Dialogue, ENTITY_BATCH_MAX, EntityId,
    EntitySnapshot, Gender, Inventory, PROTOCOL_VERSION, PlayerId, PlayerInfo, PlayerState,
    RejectReason, SavedTransform, ServerDatagram, ServerMessage, ServerStatus, ShopOffer, Snapshot,
    SpellInfo, SpellKind, Target, Vec3, Welcome, validate,
};
use quinn::Connection;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{debug, info, warn};

use crate::config::ServerConfig;
use crate::content::ContentPack;
use crate::db::{AccountId, Role, SaveReason};
use crate::map::MapFile;

use self::chat::{ChatHistory, ChatRecord, Flood, FloodGuard};
use self::clock::Clock;
use self::combat::{CastError, Cooldowns, Life};
use self::economy::PurchaseError;
use self::entities::{AiEvent, Attack, Entity, Seen, Sight};
use self::interest::Grid;
use self::mods::{ModAction, ModEvent, ModReply, ModSink, PendingChat};
use self::persistence::SavePolicy;
use self::progression::Progress;
use self::rng::Rng;

pub use self::replication::{ENTITIES_PER_DATAGRAM, PLAYERS_PER_DATAGRAM};

/// Capacidade da fila de saída por jogador. Se encher, o cliente é lento demais e é removido.
/// A folga cobre alguns segundos de rede travada mesmo com o chat global movimentado.
pub const OUTBOUND_CAPACITY: usize = 512;

/// Jogadores enviados dentro do [`Welcome`]. O restante da lista segue logo depois, como
/// `PlayerJoined`, escrito pela própria sessão: assim o `Welcome` cabe num quadro de controle
/// (256 KiB) mesmo com 1000 jogadores, e a fila de saída (limitada) não enche na entrada.
pub const WELCOME_ROSTER_MAX: usize = 100;

/// Recálculos por segundo de quais criaturas/NPCs cada jogador vê.
const VISIBILITY_HZ: u16 = 4;
/// Lotes de `EntitiesSpawned` por jogador a cada recálculo (o resto vai no próximo): uma área
/// lotada não enche a fila de saída de uma vez.
const SPAWN_BATCHES_PER_PASS: usize = 4;
/// Vagas livres mínimas na fila de saída para mandar lotes de entidades a um jogador.
const OUTBOUND_HEADROOM: usize = 32;
/// Por quanto tempo, no mínimo, o mundo lembra de quem saiu ([`Departed`]). Folgado em relação à
/// fila de gravações, que termina em segundos.
const DEPARTED_MIN_SECS: f64 = 120.0;
/// Intervalo do `WorldTime` periódico (o cliente avança o relógio sozinho entre um e outro).
const TIME_BROADCAST_SECS: f64 = 60.0;

/// Entrada aceita pelo mundo.
#[derive(Debug)]
pub struct Joined {
    pub welcome: Welcome,
    /// Restante da lista de jogadores (além de [`WELCOME_ROSTER_MAX`]), na ordem de envio.
    pub roster_rest: Vec<PlayerInfo>,
    /// Últimas mensagens do chat até o instante da entrada (as seguintes vão pela fila de saída:
    /// nenhuma se perde nem se repete).
    pub chat_history: Vec<ChatEntry>,
}

/// Divide a lista de jogadores entre o `Welcome` e os `PlayerJoined` seguintes.
pub fn split_roster(mut roster: Vec<PlayerInfo>, max: usize) -> (Vec<PlayerInfo>, Vec<PlayerInfo>) {
    let rest = roster.split_off(roster.len().min(max));
    (roster, rest)
}

/// Pedido de entrada de um jogador **já autenticado** pela sessão.
#[derive(Debug)]
pub struct JoinRequest {
    pub account_id: AccountId,
    pub username: String,
    pub role: Role,
    pub character: Character,
    /// Experiência/nível carregados do banco.
    pub progress: Progress,
    /// Inventário carregado do banco.
    pub inventory: Inventory,
    /// Pontos de viagem rápida já descobertos (do banco).
    pub waypoints: BTreeSet<String>,
    pub client_version: String,
    pub connection: Connection,
    pub outbound: mpsc::Sender<ServerMessage>,
}

#[derive(Debug)]
pub enum WorldCmd {
    Join {
        request: Box<JoinRequest>,
        reply: oneshot::Sender<Result<Joined, RejectReason>>,
    },
    Leave {
        player_id: PlayerId,
    },
    State {
        player_id: PlayerId,
        state: PlayerState,
    },
    Chat {
        player_id: PlayerId,
        text: String,
    },
    /// O visual do personagem foi gravado no banco (pela sessão): atualizar e avisar todos.
    LookSaved {
        account_id: AccountId,
        gender: Gender,
        look: CharacterLook,
    },
    Status {
        reply: oneshot::Sender<ServerStatus>,
    },
    /// Lista dos jogadores online (painel do servidor).
    Players {
        reply: oneshot::Sender<Vec<OnlinePlayer>>,
    },
    /// Salva todos agora (botão do painel / comando de admin).
    SaveNow {
        reply: oneshot::Sender<usize>,
    },
    /// Remove um jogador do servidor.
    Kick {
        player_id: PlayerId,
        reason: String,
    },
    /// Um jogador derrotou outro. O combate do servidor chama isto quando a vida da vítima
    /// chega a zero; o painel/admin também pode registrar um abate. Aplica as regras de
    /// `[gameplay] pvp_mode`: ignorado em `no_pvp`; experiência em `pvp_enforced`.
    PlayerKilled {
        killer: PlayerId,
        victim: PlayerId,
    },
    /// Aviso do administrador para todos os jogadores (`ServerMessage::Notice`).
    Notice {
        text: String,
    },
    /// Métricas locais do mundo (painel do servidor). Nada sai da máquina.
    Metrics {
        reply: oneshot::Sender<WorldMetrics>,
    },
    /// O jogador lançou um feitiço (já validado no formato pela sessão).
    CastSpell {
        player_id: PlayerId,
        spell: String,
        target: Target,
    },
    /// Pedido para reaparecer.
    Respawn {
        player_id: PlayerId,
    },
    /// Falar com um NPC.
    Interact {
        player_id: PlayerId,
        entity: EntityId,
    },
    /// Comprar na loja de um NPC (já validado no formato pela sessão).
    BuyItem {
        player_id: PlayerId,
        npc: EntityId,
        item: String,
        quantity: u32,
    },
    /// Pedido de um mod (ver [`mods`]).
    Mod {
        action: ModAction,
        reply: oneshot::Sender<Result<ModReply, String>>,
    },
    /// Decisão dos mods sobre uma mensagem do chat retida. `None` = cancelada.
    ModChat {
        ticket: u64,
        text: Option<String>,
    },
    // --- Mapa do servidor (ver [`map`]) ---
    /// O mapa que vale agora no mundo (todas as camadas somadas).
    MapGet {
        reply: oneshot::Sender<MapFile>,
    },
    /// Publica um mapa novo (editor do painel): valida, troca e atualiza quem está online.
    MapApply {
        map: Box<MapFile>,
        reply: oneshot::Sender<Result<map::MapApplied, Vec<String>>>,
    },
    /// Pede ao cliente de `player_id` os objetos nativos do jogo a até `radius` cm dele (base para
    /// o editor). A resposta chega quando o cliente terminar de mandar (ou dá erro/tempo).
    MapExport {
        player_id: PlayerId,
        radius: f32,
        reply: oneshot::Sender<Result<Vec<arcantia_protocol::NativeObject>, String>>,
    },
    /// Posições ao vivo de jogadores e entidades (editor do mapa).
    LiveView {
        reply: oneshot::Sender<map::LiveView>,
    },
    /// Leva um jogador a um lugar (editor do mapa, admin, mods).
    TeleportPlayer {
        player_id: PlayerId,
        position: Vec3,
        yaw: f32,
        reason: String,
        /// `Err` com o motivo em pt-BR quando o teleporte é recusado.
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// Um pedaço de [`arcantia_protocol::ClientMessage::MapExport`] (já validado no formato pela sessão).
    MapExportChunk {
        player_id: PlayerId,
        request: u32,
        objects: Vec<arcantia_protocol::NativeObject>,
        done: bool,
    },
    /// O jogador usou um objeto do mapa (porta, baú, ponto de viagem).
    InteractObject {
        player_id: PlayerId,
        object: arcantia_protocol::MapObjectId,
    },
    /// O jogador pediu viagem rápida.
    TravelTo {
        player_id: PlayerId,
        waypoint: String,
    },
}

/// Métricas do mundo exibidas no painel (apenas locais; sem telemetria).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldMetrics {
    pub players: usize,
    /// Criaturas/NPCs vivos no mundo.
    pub entities_alive: usize,
    pub entities_total: usize,
    pub tick: u64,
    /// Duração média e máxima do tick (ms) desde a última consulta.
    pub tick_avg_ms: f32,
    pub tick_max_ms: f32,
    /// Datagramas e mensagens de controle enviados desde a última consulta.
    pub datagrams_sent: u64,
    pub messages_sent: u64,
    /// Jogadores desconectados por fila de saída cheia (total).
    pub slow_disconnects: u64,
    pub uptime_secs: u64,
}

/// Acumuladores das métricas entre duas consultas.
#[derive(Debug, Default)]
struct MetricsAcc {
    tick_sum_ms: f64,
    tick_count: u64,
    tick_max_ms: f32,
    datagrams: u64,
    messages: u64,
    slow_disconnects: u64,
}

/// Jogador online, como o painel do servidor mostra.
#[derive(Debug, Clone, PartialEq)]
pub struct OnlinePlayer {
    pub player_id: PlayerId,
    pub account_id: AccountId,
    pub nickname: String,
    pub house: arcantia_protocol::House,
    pub position: Option<arcantia_protocol::Vec3>,
    pub online_secs: u64,
}

/// Gravações que o mundo pede à task de persistência.
#[derive(Debug, Clone, PartialEq)]
pub enum PersistCmd {
    SaveTransform {
        account_id: AccountId,
        transform: SavedTransform,
        reason: SaveReason,
    },
    PvpKill {
        killer: AccountId,
        killer_progress: Progress,
        victim: AccountId,
        mode: arcantia_protocol::PvpMode,
        xp: u64,
    },
    /// Progresso mudou fora de PvP (abate de criatura).
    SaveProgress {
        account_id: AccountId,
        progress: Progress,
    },
    /// Inventário mudou (saque, compra).
    SaveInventory {
        account_id: AccountId,
        inventory: Inventory,
    },
    /// O jogador descobriu um ponto de viagem rápida do mapa.
    DiscoverWaypoint {
        account_id: AccountId,
        waypoint: String,
    },
}

/// Ligação do mundo com o banco e com os mods.
#[derive(Debug)]
pub struct WorldIo {
    pub persist: mpsc::Sender<PersistCmd>,
    /// Mensagens do chat a gravar. Fila separada: um pico de conversa não atrasa nem derruba os
    /// saves.
    pub chat: mpsc::Sender<ChatRecord>,
    /// Últimas mensagens gravadas, da mais antiga para a mais nova.
    pub recent_chat: Vec<ChatEntry>,
    /// `None` = mods desligados.
    pub mods: Option<ModSink>,
}

/// Handle clonável para enviar comandos ao mundo.
#[derive(Debug, Clone)]
pub struct WorldHandle {
    tx: mpsc::Sender<WorldCmd>,
}

#[derive(Debug, thiserror::Error)]
#[error("o mundo foi encerrado")]
pub struct WorldClosed;

impl WorldHandle {
    pub async fn join(
        &self,
        request: JoinRequest,
    ) -> Result<Result<Joined, RejectReason>, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::Join {
            request: Box::new(request),
            reply,
        })
        .await?;
        rx.await.map_err(|_| WorldClosed)
    }

    pub async fn status(&self) -> Result<ServerStatus, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::Status { reply }).await?;
        rx.await.map_err(|_| WorldClosed)
    }

    pub async fn players(&self) -> Result<Vec<OnlinePlayer>, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::Players { reply }).await?;
        rx.await.map_err(|_| WorldClosed)
    }

    /// Salva todos os jogadores online; retorna quantos.
    pub async fn save_now(&self) -> Result<usize, WorldClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(WorldCmd::SaveNow { reply }).await?;
        rx.await.map_err(|_| WorldClosed)
    }

    /// Pede algo ao mundo e espera a resposta, fora do tokio (thread dos mods).
    pub(crate) fn ask_blocking(&self, action: ModAction) -> Result<ModReply, String> {
        let (reply, rx) = oneshot::channel();
        self.send_blocking(WorldCmd::Mod { action, reply })
            .map_err(|e| e.to_string())?;
        rx.blocking_recv().map_err(|_| WorldClosed.to_string())?
    }

    pub(crate) fn send_blocking(&self, cmd: WorldCmd) -> Result<(), WorldClosed> {
        self.tx.blocking_send(cmd).map_err(|_| WorldClosed)
    }

    pub async fn send(&self, cmd: WorldCmd) -> Result<(), WorldClosed> {
        self.tx.send(cmd).await.map_err(|_| WorldClosed)
    }
}

#[derive(Debug)]
struct Player {
    account_id: AccountId,
    role: Role,
    info: PlayerInfo,
    connection: Connection,
    outbound: mpsc::Sender<ServerMessage>,
    state: Option<PlayerState>,
    /// O save de login (primeira posição válida) já foi feito.
    login_saved: bool,
    joined_at: Instant,
    progress: Progress,
    life: Life,
    /// Onde caiu (reaparece aqui se `respawn_point` não estiver definido).
    death_position: Option<Vec3>,
    cooldowns: Cooldowns,
    inventory: Inventory,
    /// Entidades que este jogador conhece (recebeu `EntitiesSpawned`).
    known: BTreeSet<EntityId>,
    /// Ganhou ou gastou algo nesta sessão: XP e inventário vão junto nos saves (cobre uma gravação
    /// na hora que tenha falhado).
    touched: bool,
    /// Posição salva com que entrou (vale até chegar o primeiro estado).
    spawn: Option<SavedTransform>,
}

/// Estado de quem saiu há pouco. Quem volta continua daqui, e não do banco: a gravação pode ainda
/// estar na fila, e sair e entrar não pode devolver a vida nem desfazer uma derrota.
#[derive(Debug)]
struct Departed {
    left_at: f64,
    /// Ver [`Player::touched`]: gravado de novo antes de ser esquecido.
    touched: bool,
    gender: Gender,
    look: Option<CharacterLook>,
    transform: Option<SavedTransform>,
    progress: Progress,
    inventory: Inventory,
    life: Life,
    cooldowns: Cooldowns,
    death_position: Option<Vec3>,
    /// Pontos de viagem descobertos (a gravação pode ainda estar na fila).
    waypoints: BTreeSet<String>,
}

impl Player {
    /// Avisa da expulsão. Direto (não pela caixa de saída): quem chama tira o jogador do mapa em
    /// seguida. Com a fila cheia o aviso se perde, mas a conexão não pode ficar aberta.
    fn kick(&self, reason: &str) {
        let msg = ServerMessage::Kicked {
            reason: reason.to_owned(),
        };
        if self.outbound.try_send(msg).is_err() {
            self.connection.close(1u32.into(), b"kicked");
        }
    }

    fn transform(&self) -> Option<SavedTransform> {
        self.state.map(|s| SavedTransform {
            position: s.position,
            yaw: s.rotation.yaw,
        })
    }

    fn position(&self) -> Option<Vec3> {
        self.state.map(|s| s.position)
    }
}

/// Alvo de um feitiço já conferido.
#[derive(Debug, Clone, Copy)]
enum Resolved {
    Caster,
    Player(PlayerId),
    /// Índice em `World::entities` (ver [`World::entity_index`]).
    Entity(usize),
    Point,
}

#[derive(Debug)]
pub struct World {
    config: ServerConfig,
    content: ContentPack,
    spells: Vec<SpellInfo>,
    items: Vec<arcantia_protocol::ItemInfo>,
    game_port: u16,
    players: BTreeMap<PlayerId, Player>,
    next_id: PlayerId,
    tick: u64,
    persist: mpsc::Sender<PersistCmd>,
    chat_log: mpsc::Sender<ChatRecord>,
    chat_history: ChatHistory,
    /// Limite de envio por conta (sobrevive à reconexão).
    chat_guards: HashMap<AccountId, FloodGuard>,
    departed: HashMap<AccountId, Departed>,
    /// Cobre a espera para reaparecer e a maior recarga: ficar fora não pode encurtá-las.
    departed_secs: f64,
    policy: SavePolicy,
    /// Criaturas e NPCs: primeiro as de `content/` (`entities[i].id == i + 1`), depois as criadas
    /// por mods.
    entities: Vec<Entity>,
    /// Id → posição em `entities`, só das criadas por mods.
    mod_entities: HashMap<EntityId, usize>,
    next_mod_entity: EntityId,
    mods: Option<ModSink>,
    /// Mensagens do chat na ordem de chegada, à espera dos mods (ver [`mods`]).
    pending_chat: VecDeque<PendingChat>,
    next_ticket: u64,
    started: Instant,
    clock: Clock,
    last_time_broadcast: f64,
    rng: Rng,
    /// Posições dos jogadores no último tick (IA e eventos por perto).
    player_grid: Grid<PlayerId>,
    /// Mensagens de controle a enviar (ver [`World::flush`]).
    outbox: Vec<(PlayerId, ServerMessage)>,
    /// Montagem dos datagramas de estado (área de interesse, parados 1×/s, orçamento).
    replication: replication::Replicator,
    metrics: MetricsAcc,
    /// Mapa do servidor e o estado dele no mundo (ver [`map`]).
    map: map::MapWorld,
}

/// Inicia o ator do mundo. Ele termina quando `shutdown` virar `true` (salvando as posições).
pub fn spawn(
    config: ServerConfig,
    content: ContentPack,
    game_port: u16,
    io: WorldIo,
    mut shutdown: watch::Receiver<bool>,
) -> WorldHandle {
    let (tx, mut rx) = mpsc::channel(1024);
    let tick_period = Duration::from_secs_f64(1.0 / f64::from(config.tick_rate));
    let mut world = World::new(config, content, game_port, io, Rng::from_time());

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(tick_period);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut autosave = tokio::time::interval(world.policy.autosave_period());
        autosave.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        autosave.tick().await;
        loop {
            tokio::select! {
                Some(cmd) = rx.recv() => world.handle(cmd),
                _ = ticker.tick() => world.tick(),
                _ = autosave.tick() => world.save_all(SaveReason::Autosave),
                _ = shutdown.changed() => {
                    world.shutdown();
                    break;
                }
            }
        }
    });

    WorldHandle { tx }
}

impl World {
    pub fn new(
        config: ServerConfig,
        content: ContentPack,
        game_port: u16,
        io: WorldIo,
        mut rng: Rng,
    ) -> Self {
        let policy = SavePolicy::new(config.persistence.clone());
        let entities = entities::spawn_all(&content, config.rates.spawn, &mut rng);
        if !entities.is_empty() {
            info!(
                entidades = entities.len(),
                ia = config.gameplay.simulate_creatures,
                "criaturas e NPCs do conteúdo no mundo"
            );
        }
        let spells = content.spell_infos();
        for s in content.spells.values() {
            if s.level_required > config.gameplay.max_level {
                warn!(
                    feitico = %s.id,
                    nivel = s.level_required,
                    max_level = config.gameplay.max_level,
                    "feitiço exige nível acima do máximo do servidor: ninguém poderá usá-lo"
                );
            }
        }
        let clock = Clock::new(config.world.clone());
        let grid_cell = config.gameplay.view_distance;
        let items = content.item_infos();
        let departed_secs = content
            .spells
            .values()
            .map(|s| f64::from(s.cooldown_secs))
            .fold(f64::from(config.gameplay.respawn_secs), f64::max)
            .max(DEPARTED_MIN_SECS);
        Self {
            policy,
            spells,
            items,
            clock,
            content,
            game_port,
            players: BTreeMap::new(),
            next_id: 1,
            tick: 0,
            persist: io.persist,
            chat_log: io.chat,
            chat_history: ChatHistory::new(
                usize::from(config.chat.history_on_join),
                io.recent_chat,
            ),
            chat_guards: HashMap::new(),
            departed: HashMap::new(),
            departed_secs,
            entities,
            mod_entities: HashMap::new(),
            next_mod_entity: mods::MOD_ENTITY_BASE,
            mods: io.mods,
            pending_chat: VecDeque::new(),
            next_ticket: 0,
            started: Instant::now(),
            last_time_broadcast: 0.0,
            rng,
            player_grid: Grid::new(grid_cell),
            outbox: Vec::new(),
            replication: replication::Replicator::default(),
            metrics: MetricsAcc::default(),
            map: map::MapWorld::default(),
            config,
        }
    }

    /// Segundos desde que o mundo subiu.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn entity_index(&self, id: EntityId) -> Option<usize> {
        entities::index_of(&self.entities, &self.mod_entities, id)
    }

    fn handle(&mut self, cmd: WorldCmd) {
        match cmd {
            WorldCmd::Join { request, reply } => {
                let result = self.join(*request);
                let _ = reply.send(result);
            }
            WorldCmd::Leave { player_id } => self.leave(player_id),
            WorldCmd::State { player_id, state } => self.update_state(player_id, state),
            WorldCmd::Chat { player_id, text } => self.chat(player_id, &text),
            WorldCmd::LookSaved {
                account_id,
                gender,
                look,
            } => self.look_saved(account_id, gender, look),
            WorldCmd::Status { reply } => {
                let _ = reply.send(self.status());
            }
            WorldCmd::Players { reply } => {
                let _ = reply.send(self.online_players());
            }
            WorldCmd::SaveNow { reply } => {
                self.save_all(SaveReason::Manual);
                let _ = reply.send(self.players.len());
            }
            WorldCmd::Kick { player_id, reason } => {
                if let Some(player) = self.players.get(&player_id) {
                    player.kick(&reason);
                    info!(player_id, %reason, "jogador expulso");
                }
                self.leave(player_id);
            }
            WorldCmd::PlayerKilled { killer, victim } => self.player_killed(killer, victim),
            WorldCmd::Notice { text } => {
                info!(%text, "aviso do administrador");
                self.broadcast(ServerMessage::Notice { text }, None);
            }
            WorldCmd::Metrics { reply } => {
                let _ = reply.send(self.take_metrics());
            }
            WorldCmd::CastSpell {
                player_id,
                spell,
                target,
            } => self.cast_spell(player_id, spell, target),
            WorldCmd::Respawn { player_id } => self.request_respawn(player_id),
            WorldCmd::Interact { player_id, entity } => self.interact(player_id, entity),
            WorldCmd::BuyItem {
                player_id,
                npc,
                item,
                quantity,
            } => self.buy(player_id, npc, &item, quantity),
            WorldCmd::Mod { action, reply } => {
                let _ = reply.send(self.mod_action(action));
            }
            WorldCmd::ModChat { ticket, text } => self.decide_chat(ticket, text),
            WorldCmd::MapGet { reply } => {
                let _ = reply.send(self.map.file.clone());
            }
            WorldCmd::MapApply { map, reply } => {
                let _ = reply.send(self.apply_map(*map));
            }
            WorldCmd::MapExport {
                player_id,
                radius,
                reply,
            } => self.request_map_export(player_id, radius, reply),
            WorldCmd::LiveView { reply } => {
                let _ = reply.send(self.live_view());
            }
            WorldCmd::TeleportPlayer {
                player_id,
                position,
                yaw,
                reason,
                reply,
            } => {
                let _ = reply.send(self.teleport_player(player_id, position, yaw, &reason));
            }
            WorldCmd::MapExportChunk {
                player_id,
                request,
                objects,
                done,
            } => self.map_export_chunk(player_id, request, objects, done),
            WorldCmd::InteractObject { player_id, object } => {
                self.interact_object(player_id, object)
            }
            WorldCmd::TravelTo {
                player_id,
                waypoint,
            } => self.travel_to(player_id, &waypoint),
        }
        self.flush();
    }

    fn take_metrics(&mut self) -> WorldMetrics {
        let m = std::mem::take(&mut self.metrics);
        // O total de desconexões não zera entre consultas.
        self.metrics.slow_disconnects = m.slow_disconnects;
        WorldMetrics {
            players: self.players.len(),
            entities_alive: self.entities.iter().filter(|e| e.alive()).count(),
            entities_total: self.entities.len(),
            tick: self.tick,
            tick_avg_ms: if m.tick_count == 0 {
                0.0
            } else {
                (m.tick_sum_ms / m.tick_count as f64) as f32
            },
            tick_max_ms: m.tick_max_ms,
            datagrams_sent: m.datagrams,
            messages_sent: m.messages,
            slow_disconnects: m.slow_disconnects,
            uptime_secs: self.started.elapsed().as_secs(),
        }
    }

    fn online_players(&self) -> Vec<OnlinePlayer> {
        self.players
            .iter()
            .map(|(&player_id, p)| OnlinePlayer {
                player_id,
                account_id: p.account_id,
                nickname: p.info.nickname.clone(),
                house: p.info.appearance.house,
                position: p.position(),
                online_secs: p.joined_at.elapsed().as_secs(),
            })
            .collect()
    }

    fn status(&self) -> ServerStatus {
        ServerStatus {
            protocol_version: PROTOCOL_VERSION,
            server_name: self.config.name.clone(),
            motd: self.config.motd.clone(),
            players_online: u16::try_from(self.players.len()).unwrap_or(u16::MAX),
            max_players: self.config.max_players,
            game_port: self.game_port,
            registration_open: self.config.registration_open,
            invite_required: self.config.invite_required(),
            rules: self.config.rules(),
        }
    }

    fn join(&mut self, mut req: JoinRequest) -> Result<Joined, RejectReason> {
        // Mesma conta conectada (ex.: o jogo travou e a conexão antiga ainda não caiu):
        // a sessão nova vence.
        if let Some((&old_id, _)) = self
            .players
            .iter()
            .find(|(_, p)| p.account_id == req.account_id)
        {
            info!(
                player_id = old_id,
                account_id = req.account_id,
                "conta reconectou; derrubando a sessão antiga"
            );
            if let Some(old) = self.players.get(&old_id) {
                old.kick("sua conta entrou em outro lugar");
            }
            self.leave(old_id);
        }
        if self.players.len() >= usize::from(self.config.max_players) {
            return Err(RejectReason::ServerFull {
                max_players: self.config.max_players,
            });
        }

        let departed = self.departed.remove(&req.account_id);
        if let Some(d) = &departed {
            req.progress = d.progress;
            req.inventory = d.inventory.clone();
            if let Some(look) = &d.look {
                req.character.appearance.gender = d.gender;
                req.character.look = Some(look.clone());
            }
            req.character.spawn = d.transform.or(req.character.spawn);
            req.waypoints.extend(d.waypoints.iter().cloned());
        }
        // Personagem novo (sem posição gravada): começa no nascimento padrão do mapa, se houver.
        if req.character.spawn.is_none() {
            req.character.spawn = self.map.default_spawn();
        }
        let touched = departed.as_ref().is_some_and(|d| d.touched);
        let spawn = req.character.spawn;

        // A curva de níveis (ou o nível máximo) pode ter mudado desde a última gravação.
        let stored_level = req.progress.level;
        if req.progress.sync_level(&self.config.gameplay.curve()) {
            info!(
                account_id = req.account_id,
                antes = stored_level,
                agora = req.progress.level,
                "nível recalculado pela curva atual"
            );
            self.persist(PersistCmd::SaveProgress {
                account_id: req.account_id,
                progress: req.progress,
            });
        }

        let player_id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let info = PlayerInfo {
            player_id,
            nickname: req.username.clone(),
            appearance: req.character.appearance.clone(),
            look: req.character.look.clone(),
        };
        let max_health = combat::max_health(&self.config.gameplay, req.progress.level);
        let (life, cooldowns, death_position) = match departed {
            Some(d) => (d.life, d.cooldowns, d.death_position),
            None => (Life::new(max_health), Cooldowns::default(), None),
        };
        let defeated = life.is_dead();

        let (players, roster_rest) = split_roster(
            self.players.values().map(|p| p.info.clone()).collect(),
            WELCOME_ROSTER_MAX,
        );
        let welcome = Welcome {
            player_id,
            nickname: req.username,
            server_name: self.config.name.clone(),
            motd: self.config.motd.clone(),
            tick_rate: self.config.tick_rate,
            players,
            character: req.character,
            rules: self.config.rules(),
            vitals: life.vitals,
            level: req.progress.level,
            experience: req.progress.experience,
            inventory: req.inventory.clone(),
            spells: self.spells.clone(),
            world_time: self.clock.at(self.now()),
            items: self.items.clone(),
            game_unlocks: self.config.gameplay.game_unlocks.clone(),
        };

        info!(player_id, account_id = req.account_id, nickname = %info.nickname, client = %req.client_version, "jogador entrou");
        self.broadcast(ServerMessage::PlayerJoined(info.clone()), None);
        self.players.insert(
            player_id,
            Player {
                account_id: req.account_id,
                role: req.role,
                info,
                connection: req.connection,
                outbound: req.outbound,
                state: None,
                login_saved: false,
                joined_at: Instant::now(),
                progress: req.progress,
                life,
                death_position,
                cooldowns,
                inventory: req.inventory,
                known: BTreeSet::new(),
                touched,
                spawn,
            },
        );
        self.map_join(player_id, req.account_id, req.waypoints);
        if defeated {
            // Voltou ainda derrotado: o cliente mostra a derrota e pede para reaparecer.
            self.send(
                player_id,
                ServerMessage::Died {
                    actor: Actor::Player(player_id),
                    killer: None,
                },
            );
        }
        if let Some(view) = self.player_view(player_id) {
            self.emit(ModEvent::PlayerJoin(view));
        }
        let cutoff = self.config.chat.cutoff(crate::now_unix());
        Ok(Joined {
            welcome,
            roster_rest,
            chat_history: self.chat_history.since(cutoff),
        })
    }

    fn leave(&mut self, player_id: PlayerId) {
        if let Some(view) = self.player_view(player_id) {
            self.emit(ModEvent::PlayerLeave(view));
        }
        let waypoints = self.map_leave(player_id);
        if let Some(player) = self.players.remove(&player_id) {
            info!(player_id, nickname = %player.info.nickname, "jogador saiu");
            self.persist_player(&player, SaveReason::Logout);
            self.departed.insert(
                player.account_id,
                Departed {
                    left_at: self.now(),
                    touched: player.touched,
                    transform: player
                        .transform()
                        .filter(validate::saved_transform)
                        .or(player.spawn),
                    gender: player.info.appearance.gender,
                    look: player.info.look,
                    progress: player.progress,
                    inventory: player.inventory,
                    life: player.life,
                    cooldowns: player.cooldowns,
                    death_position: player.death_position,
                    waypoints,
                },
            );
            self.broadcast(ServerMessage::PlayerLeft { player_id }, None);
        }
    }

    fn persist(&self, cmd: PersistCmd) {
        if let Err(e) = self.persist.try_send(cmd) {
            warn!(cmd = ?e.into_inner(), "fila de persistência cheia; gravação perdida");
        }
    }

    /// Visual gravado no banco. Pela conta: a gravação pode terminar depois de uma reconexão.
    fn look_saved(&mut self, account_id: AccountId, gender: Gender, look: CharacterLook) {
        let online = self
            .players
            .iter_mut()
            .find(|(_, p)| p.account_id == account_id);
        if let Some((&id, player)) = online {
            player.info.appearance.gender = gender;
            player.info.look = Some(look);
            let info = player.info.clone();
            self.broadcast(ServerMessage::PlayerUpdated(info), Some(id));
        } else if let Some(d) = self.departed.get_mut(&account_id) {
            d.gender = gender;
            d.look = Some(look);
        }
    }

    fn persist_gains(&self, account_id: AccountId, progress: Progress, inventory: &Inventory) {
        self.persist(PersistCmd::SaveProgress {
            account_id,
            progress,
        });
        self.persist(PersistCmd::SaveInventory {
            account_id,
            inventory: inventory.clone(),
        });
    }

    /// Esquece quem saiu há muito tempo, garantindo antes que o que ganhou está gravado.
    fn forget_departed(&mut self, now: f64) {
        let mut departed = std::mem::take(&mut self.departed);
        departed.retain(|&account_id, d| {
            let keep = now - d.left_at < self.departed_secs;
            if !keep && d.touched {
                self.persist_gains(account_id, d.progress, &d.inventory);
            }
            keep
        });
        self.departed = departed;
    }

    fn persist_player(&self, player: &Player, reason: SaveReason) {
        self.persist_transform(player, reason);
        if player.touched {
            self.persist_gains(player.account_id, player.progress, &player.inventory);
        }
    }

    fn persist_transform(&self, player: &Player, reason: SaveReason) {
        if !self.policy.enabled(reason) {
            return;
        }
        let Some(transform) = player.transform() else {
            return;
        };
        if !validate::saved_transform(&transform) {
            return;
        }
        self.persist(PersistCmd::SaveTransform {
            account_id: player.account_id,
            transform,
            reason,
        });
    }

    fn save_all(&self, reason: SaveReason) {
        // Posições primeiro: XP e itens já foram gravados na hora em que mudaram, e o desligamento
        // tem prazo.
        for player in self.players.values() {
            self.persist_transform(player, reason);
        }
        for p in self.players.values().filter(|p| p.touched) {
            self.persist_gains(p.account_id, p.progress, &p.inventory);
        }
        if reason == SaveReason::Shutdown {
            for (&account_id, d) in self.departed.iter().filter(|(_, d)| d.touched) {
                self.persist_gains(account_id, d.progress, &d.inventory);
            }
        }
        if !self.players.is_empty() {
            info!(
                players = self.players.len(),
                reason = reason.as_str(),
                "save dos jogadores"
            );
        }
    }

    fn update_state(&mut self, player_id: PlayerId, state: PlayerState) {
        let now = self.now();
        let Some(player) = self.players.get_mut(&player_id) else {
            return;
        };
        // Datagramas podem chegar fora de ordem: só aceitamos sequências mais novas.
        if player.state.is_some_and(|prev| prev.seq >= state.seq) {
            return;
        }
        if let Err(why) = validate::player_state(&state) {
            debug!(player_id, why, "estado descartado");
            return;
        }
        // Logo depois de um teleporte, estados com a posição de antes ainda chegam: são ignorados
        // até o cliente confirmar o destino (ver `map::travel`).
        if !self.map.accept_state(player_id, state.position, now) {
            debug!(player_id, "estado de antes do teleporte descartado");
            return;
        }
        player.state = Some(state);
        if !player.login_saved {
            player.login_saved = true;
            if let Some(player) = self.players.get(&player_id) {
                self.persist_player(player, SaveReason::Login);
            }
        }
    }

    /// Chat global: confere o limite de envio e o texto, separa os `/comandos` e passa pelos mods
    /// que ouvem o chat (ver [`mods`]).
    fn chat(&mut self, player_id: PlayerId, text: &str) {
        let now = self.now();
        let Some(player) = self.players.get(&player_id) else {
            return;
        };
        let guard = self.chat_guards.entry(player.account_id).or_default();
        // O limite vem antes: texto inválido também gasta a cota (e rende no máximo um aviso).
        let refused = match guard.check(now, &self.config.chat) {
            Flood::Allowed => validate::chat(text).map_err(|why| Some(format!("Chat: {why}."))),
            Flood::Refused { wait_secs, warn } => Err(warn.then(|| {
                format!("Você está enviando mensagens rápido demais. Espere {wait_secs} s.")
            })),
        };
        let text = match refused {
            Ok(text) => text,
            Err(notice) => {
                debug!(player_id, motivo = notice.as_deref(), "chat recusado");
                if let Some(text) = notice {
                    self.send(player_id, ServerMessage::Notice { text });
                }
                return;
            }
        };
        if !self.mod_command(player_id, &text) {
            self.hold_chat(player_id, text, now);
        }
    }

    /// Registra a mensagem (log e banco), guarda no histórico e distribui a todos.
    fn deliver_chat(&mut self, player_id: PlayerId, record: ChatRecord) {
        let text = record.text.clone();
        // `?texto` escapa aspas e afins: uma mensagem não consegue forjar campos do log.
        info!(
            player_id,
            account_id = record.account_id,
            apelido = %record.nickname,
            texto = ?record.text,
            "chat"
        );
        self.chat_history.push(ChatEntry {
            nickname: record.nickname.clone(),
            text: record.text.clone(),
            sent_at: record.sent_at,
        });
        if self.chat_log.try_send(record).is_err() {
            warn!(
                player_id,
                "fila do chat cheia; mensagem só no log, não no banco"
            );
        }
        // Saiu enquanto um mod decidia: fica no histórico, mas os clientes já não o conhecem.
        if self.players.contains_key(&player_id) {
            self.broadcast(
                ServerMessage::Chat {
                    from: player_id,
                    text,
                },
                None,
            );
        }
    }

    // -----------------------------------------------------------------------------------
    // Envio
    // -----------------------------------------------------------------------------------

    fn send(&mut self, to: PlayerId, msg: ServerMessage) {
        self.outbox.push((to, msg));
    }

    /// Mensagem confiável para todos (exceto `except`).
    fn broadcast(&mut self, msg: ServerMessage, except: Option<PlayerId>) {
        let ids: Vec<PlayerId> = self
            .players
            .keys()
            .copied()
            .filter(|&id| Some(id) != except)
            .collect();
        self.send_to_all(&ids, &msg);
    }

    fn send_to_all(&mut self, ids: &[PlayerId], msg: &ServerMessage) {
        self.outbox.reserve(ids.len());
        for &id in ids {
            self.outbox.push((id, msg.clone()));
        }
    }

    /// Jogadores a até `view_distance` de algum ponto de `at` (posições do último tick), mais
    /// `also`, sem repetir. Só para eventos raros que mudam o estado de um jogador e não podem
    /// faltar a quem o encontrar depois (`Died`, `Respawned`): sem o teto da área de interesse.
    fn near(&self, at: &[Vec3], also: &[PlayerId]) -> Vec<PlayerId> {
        let mut seen: HashSet<PlayerId> = HashSet::new();
        let mut out = Vec::new();
        let mut add = |id: PlayerId| {
            if seen.insert(id) {
                out.push(id);
            }
        };
        for &id in also {
            add(id);
        }
        for &pos in at {
            self.player_grid.for_each_within(
                pos,
                self.config.gameplay.view_distance,
                |id, _, _| add(id),
            );
        }
        out
    }

    /// Destinatários de um evento do jogador `actor` (dano, feitiço, cura): os envolvidos
    /// (`also`) e quem vê `actor` pela área de interesse, isto é, quem recebeu os estados dele no
    /// último tick (no máximo `max_visible_players` por observador). Sem repetir e sem `except`.
    /// Quem está perto mas tem outros `max_visible_players` mais perto não vê `actor` e não
    /// recebe o evento: o boneco dele nem está na tela.
    fn player_watchers(
        &self,
        actor: PlayerId,
        also: &[PlayerId],
        except: Option<PlayerId>,
    ) -> Vec<PlayerId> {
        let mut out: Vec<PlayerId> = Vec::new();
        for &id in also {
            if Some(id) != except && !out.contains(&id) {
                out.push(id);
            }
        }
        // Cada observador aparece uma vez no inverso: só `also` (minúsculo) pode repetir.
        out.extend(
            self.replication
                .watchers_of(actor)
                .filter(|&id| Some(id) != except && !also.contains(&id)),
        );
        out
    }

    /// Quem está perto de uma entidade **e a conhece**, mais `also`.
    fn entity_watchers(&self, idx: usize, also: &[PlayerId]) -> Vec<PlayerId> {
        let Some(e) = self.entities.get(idx) else {
            return also.to_vec();
        };
        let id = e.id;
        let mut out: Vec<PlayerId> = also.to_vec();
        // Cada jogador aparece uma vez na grade: só `also` pode repetir (e é minúsculo).
        self.player_grid.for_each_within(
            e.position,
            self.config.gameplay.view_distance,
            |pid, _, _| {
                if !also.contains(&pid)
                    && self
                        .players
                        .get(&pid)
                        .is_some_and(|p| p.known.contains(&id))
                {
                    out.push(pid);
                }
            },
        );
        out
    }

    /// Entrega a caixa de saída. Clientes cuja fila está cheia são desconectados (e os avisos
    /// da saída deles entram na própria caixa, entregues na volta seguinte do laço).
    fn flush(&mut self) {
        while !self.outbox.is_empty() {
            let batch = std::mem::take(&mut self.outbox);
            let mut slow: Vec<PlayerId> = Vec::new();
            for (id, msg) in batch {
                let Some(player) = self.players.get(&id) else {
                    continue;
                };
                match player.outbound.try_send(msg) {
                    Ok(()) => self.metrics.messages += 1,
                    Err(mpsc::error::TrySendError::Full(_)) => {
                        if !slow.contains(&id) {
                            slow.push(id);
                        }
                    }
                    // A sessão está encerrando; o `Leave` vem em seguida.
                    Err(mpsc::error::TrySendError::Closed(_)) => {}
                }
            }
            for id in slow {
                warn!(
                    player_id = id,
                    "fila de saída cheia; desconectando cliente lento"
                );
                if let Some(player) = self.players.get(&id) {
                    player.connection.close(1u32.into(), b"slow client");
                }
                self.metrics.slow_disconnects += 1;
                self.leave(id);
            }
        }
    }

    // -----------------------------------------------------------------------------------
    // Tick
    // -----------------------------------------------------------------------------------

    /// Um tick da simulação: vida dos jogadores, IA, visibilidade, snapshots e relógio.
    fn tick(&mut self) {
        let started = Instant::now();
        self.tick += 1;
        self.expire_map_export(started);
        let now = self.now();
        let tick_rate = u64::from(self.config.tick_rate.max(1));
        let dt = 1.0 / tick_rate as f32;

        self.player_grid = Grid::build(
            self.players
                .iter()
                .filter_map(|(&id, p)| p.position().map(|pos| (id, pos))),
            self.config.gameplay.view_distance,
        );
        self.update_players(now, self.tick.is_multiple_of(tick_rate));
        self.update_entities(now, dt);
        self.reap_mod_entities(now);
        self.release_chat(now);
        let visibility_every = (tick_rate / u64::from(VISIBILITY_HZ)).max(1);
        if self.tick.is_multiple_of(visibility_every) {
            self.update_visibility(now);
        }
        self.map_tick(now);
        if self.tick.is_multiple_of(tick_rate * 10) {
            self.forget_departed(now);
            let chat = &self.config.chat;
            self.chat_guards.retain(|_, g| !g.idle(now, chat));
        }
        self.send_player_snapshots();
        self.send_entity_states();
        self.update_clock(now);
        self.flush();

        let ms = started.elapsed().as_secs_f32() * 1000.0;
        self.metrics.tick_sum_ms += f64::from(ms);
        self.metrics.tick_count += 1;
        self.metrics.tick_max_ms = self.metrics.tick_max_ms.max(ms);
    }

    /// Regeneração (uma vez por segundo) e reaparecimentos pedidos antes da hora.
    fn update_players(&mut self, now: f64, second: bool) {
        let g = &self.config.gameplay;
        let mut respawns = Vec::new();
        let mut regen = Vec::new();
        for (&id, p) in &mut self.players {
            if p.life.is_dead() {
                if p.life.respawn_requested && p.life.can_respawn(now, g.respawn_secs) {
                    respawns.push(id);
                }
            } else if second && p.life.regen(now, g.player_regen_per_sec, 1.0) {
                regen.push((id, p.life.vitals));
            }
        }
        for (id, vitals) in regen {
            self.send(
                id,
                ServerMessage::VitalsChanged {
                    actor: Actor::Player(id),
                    vitals,
                },
            );
        }
        for id in respawns {
            self.respawn(id, now);
        }
    }

    /// IA das criaturas. Só quem tem jogador por perto (ou está perseguindo/voltando) gasta
    /// mais que uma consulta à grade.
    fn update_entities(&mut self, now: f64, dt: f32) {
        let simulate = self.config.gameplay.simulate_creatures;
        let mut attacks: Vec<(usize, Attack)> = Vec::new();
        let mut vitals_changed: Vec<usize> = Vec::new();
        {
            let players = &self.players;
            let grid = &self.player_grid;
            let rng = &mut self.rng;
            let map = &self.map;
            let (tick, tick_rate) = (self.tick, self.config.tick_rate);
            let targetable = |pid: PlayerId| -> Option<Seen> {
                let p = players.get(&pid)?;
                // Numa zona segura do mapa ninguém é atacado.
                if !p.life.damageable(now) || map.is_safe(pid) {
                    return None;
                }
                Some(Seen {
                    player: pid,
                    position: p.position()?,
                })
            };
            for (idx, e) in self.entities.iter_mut().enumerate() {
                let sight = if !e.alive() {
                    Sight::default()
                } else if !simulate || !e.profile.fights() {
                    continue;
                } else {
                    match e.ai {
                        entities::Ai::Chase(pid) => Sight {
                            target: targetable(pid),
                            nearest: None,
                        },
                        entities::Ai::Idle
                            if e.profile.disposition == arcantia_protocol::Disposition::Hostile =>
                        {
                            // Procura alvo `DECISION_HZ` vezes por segundo (escalonado pelo id).
                            let nearest = entities::scan_due(e.id, tick, tick_rate)
                                .then(|| {
                                    grid.nearest(e.position, e.profile.aggro_radius, |pid| {
                                        targetable(pid).is_some()
                                    })
                                })
                                .flatten()
                                .map(|(player, position)| Seen { player, position });
                            if nearest.is_none() && e.at_rest() {
                                continue;
                            }
                            Sight {
                                target: None,
                                nearest,
                            }
                        }
                        _ => Sight::default(),
                    }
                };
                match entities::think(e, now, dt, sight, rng) {
                    Some(AiEvent::Attack(a)) => attacks.push((idx, a)),
                    Some(AiEvent::Healed | AiEvent::Respawned) => vitals_changed.push(idx),
                    None => {}
                }
            }
        }
        if simulate {
            entities::spread_out(&mut self.entities);
        }
        for idx in vitals_changed {
            let e = &self.entities[idx];
            let msg = ServerMessage::VitalsChanged {
                actor: Actor::Entity(e.id),
                vitals: e.vitals(),
            };
            let to = self.entity_watchers(idx, &[]);
            self.send_to_all(&to, &msg);
        }
        for (idx, attack) in attacks {
            self.entity_attack(idx, attack, now);
        }
    }

    /// Recalcula o que cada jogador vê: `EntitiesSpawned` para quem entrou no raio,
    /// `EntitiesDespawned` para quem saiu (ou sumiu do mundo).
    fn update_visibility(&mut self, now: f64) {
        let g = &self.config.gameplay;
        let radius = g.view_distance;
        let cap = usize::from(g.max_visible_entities);
        let entity_grid = Grid::build(
            self.entities
                .iter()
                .filter(|e| e.visible(now))
                .map(|e| (e.id, e.position)),
            radius,
        );
        let (ents, mod_ents) = (&self.entities, &self.mod_entities);
        let lookup = |id: EntityId| Some(&ents[entities::index_of(ents, mod_ents, id)?]);
        for (&pid, p) in &mut self.players {
            let Some(pos) = p.position() else {
                continue;
            };
            // Fila apertada: tenta de novo no próximo recálculo.
            if p.outbound.capacity() < OUTBOUND_HEADROOM {
                continue;
            }
            // Com margem: numa área lotada o conjunto não troca a cada recálculo.
            let wanted: Vec<EntityId> = if entity_grid.is_empty() {
                Vec::new()
            } else {
                let margin = interest::sticky_margin(cap);
                let ranked: Vec<EntityId> = entity_grid
                    .nearest_within(pos, radius, cap + margin)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                interest::sticky_nearest(&ranked, |id| p.known.contains(&id), cap, margin)
            };
            let wanted_set: HashSet<EntityId> = wanted.iter().copied().collect();
            let gone: Vec<EntityId> = p
                .known
                .iter()
                .copied()
                .filter(|id| !wanted_set.contains(id))
                .collect();
            let new: Vec<EntityId> = wanted
                .iter()
                .copied()
                .filter(|id| !p.known.contains(id))
                .take(SPAWN_BATCHES_PER_PASS * ENTITY_BATCH_MAX)
                .collect();
            for id in &gone {
                p.known.remove(id);
            }
            for chunk in gone.chunks(ENTITY_BATCH_MAX) {
                self.outbox
                    .push((pid, ServerMessage::EntitiesDespawned(chunk.to_vec())));
            }
            for chunk in new.chunks(ENTITY_BATCH_MAX) {
                let infos = chunk
                    .iter()
                    .filter_map(|&id| lookup(id).map(Entity::info))
                    .collect();
                p.known.extend(chunk.iter().copied());
                self.outbox
                    .push((pid, ServerMessage::EntitiesSpawned(infos)));
            }
        }
    }

    /// Estados dos jogadores (ver [`replication`]): cada um recebe os vizinhos da área de
    /// interesse; parados só uma vez por segundo.
    fn send_player_snapshots(&mut self) {
        let g = &self.config.gameplay;
        self.replication.begin_players(
            self.tick,
            u64::from(self.config.tick_rate.max(1)),
            g.view_distance,
            usize::from(g.max_visible_players),
            self.players
                .iter()
                .map(|(&id, p)| (id, p.position(), p.state)),
        );
        if self.players.len() < 2 {
            return;
        }
        let tick = self.tick;
        for (observer, (&pid, player)) in self.players.iter().enumerate() {
            self.replication.players_for(observer, |chunk| {
                let dg = ServerDatagram::Snapshot(Snapshot {
                    tick,
                    players: chunk.to_vec(),
                });
                match arcantia_net::client::send_datagram(&player.connection, &dg) {
                    Ok(()) => self.metrics.datagrams += 1,
                    Err(e) => debug!(player_id = pid, error = %e, "falha ao enviar snapshot"),
                }
            });
        }
    }

    /// Estados das entidades conhecidas: as que mudaram e cada uma uma vez por segundo
    /// (escalonado), com no máximo `ENTITY_DATAGRAMS_PER_TICK` datagramas por jogador por tick
    /// (ver [`replication`]).
    fn send_entity_states(&mut self) {
        let tick = self.tick;
        let tick_rate = u64::from(self.config.tick_rate.max(1));
        let (ents, mod_ents) = (&self.entities, &self.mod_entities);
        for (&pid, p) in &self.players {
            if p.known.is_empty() {
                continue;
            }
            let known = p
                .known
                .iter()
                .filter_map(|&id| Some(&ents[entities::index_of(ents, mod_ents, id)?]))
                .map(|e| (e.state(), e.dirty));
            let at = p.position().unwrap_or(Vec3::ZERO);
            self.replication
                .entities_for(tick, tick_rate, at, known, |chunk| {
                    let dg = ServerDatagram::Entities(EntitySnapshot {
                        tick,
                        entities: chunk.to_vec(),
                    });
                    match arcantia_net::client::send_datagram(&p.connection, &dg) {
                        Ok(()) => self.metrics.datagrams += 1,
                        Err(e) => debug!(player_id = pid, error = %e, "falha ao enviar entidades"),
                    }
                });
        }
        for e in &mut self.entities {
            e.dirty = false;
        }
    }

    fn update_clock(&mut self, now: f64) {
        let changed = self.clock.update(now, &mut self.rng);
        if changed {
            info!(clima = self.clock.weather().label(), "clima mudou");
        }
        if changed || now - self.last_time_broadcast >= TIME_BROADCAST_SECS {
            self.last_time_broadcast = now;
            let time = self.clock.at(now);
            self.broadcast(ServerMessage::WorldTime(time), None);
        }
    }

    // -----------------------------------------------------------------------------------
    // Combate
    // -----------------------------------------------------------------------------------

    fn cast_spell(&mut self, player_id: PlayerId, spell: String, target: Target) {
        if !self.players.contains_key(&player_id) {
            return;
        }
        let now = self.now();
        if let Err(why) = self.try_cast(player_id, &spell, target, now) {
            debug!(player_id, %spell, %why, "feitiço recusado");
            self.send(
                player_id,
                ServerMessage::SpellRejected {
                    spell,
                    reason: why.to_string(),
                },
            );
        }
    }

    fn try_cast(
        &mut self,
        player_id: PlayerId,
        spell_id: &str,
        target: Target,
        now: f64,
    ) -> Result<(), CastError> {
        if validate::cast(spell_id, &target).is_err() {
            return Err(CastError::InvalidTarget);
        }
        let spell = self
            .content
            .spells
            .get(spell_id)
            .cloned()
            .ok_or(CastError::UnknownSpell)?;
        let caster = self.players.get(&player_id).ok_or(CastError::CasterDead)?;
        if caster.life.is_dead() {
            return Err(CastError::CasterDead);
        }
        // Origem: a última posição que o SERVIDOR conhece, nunca a que o cliente diz.
        let origin = caster.position().ok_or(CastError::NoPosition)?;
        if caster.progress.level < spell.level_required {
            return Err(CastError::Level {
                required: spell.level_required,
            });
        }
        let remaining = caster.cooldowns.remaining(&spell.id, now);
        if remaining > 0.0 {
            return Err(CastError::Cooldown {
                remaining_secs: remaining as f32,
            });
        }
        let caster_level = caster.progress.level;
        let heal = spell.kind == SpellKind::Heal;

        let resolved = match target {
            Target::Caster if heal => Resolved::Caster,
            Target::Player(t) if t == player_id && heal => Resolved::Caster,
            Target::Caster => return Err(CastError::InvalidTarget),
            Target::Player(t) => {
                let victim = self.players.get(&t).ok_or(CastError::TargetGone)?;
                let pos = victim.position().ok_or(CastError::TargetGone)?;
                if heal {
                    if victim.life.is_dead() {
                        return Err(CastError::TargetDead);
                    }
                } else {
                    // Zonas do mapa: vale o modo mais restritivo entre os lugares dos dois.
                    let mode = self.pvp_mode_between(player_id, t);
                    combat::check_player_damage(mode, player_id, t, &victim.life, now)?;
                    if self.safe_at(Some(pos)) {
                        return Err(CastError::SafeZone);
                    }
                }
                if !combat::in_range(origin, pos, spell.range) {
                    return Err(CastError::OutOfRange);
                }
                Resolved::Player(t)
            }
            Target::Entity(_) if heal => return Err(CastError::InvalidTarget),
            Target::Entity(id) => {
                let idx = self.entity_index(id).ok_or(CastError::TargetGone)?;
                let e = &self.entities[idx];
                if !e.alive() {
                    return Err(CastError::TargetDead);
                }
                if !e.profile.attackable {
                    return Err(CastError::NotAttackable);
                }
                if !combat::in_range(origin, e.position, spell.range) {
                    return Err(CastError::OutOfRange);
                }
                Resolved::Entity(idx)
            }
            Target::Point(p) => {
                if !combat::in_range(origin, p, spell.range) {
                    return Err(CastError::OutOfRange);
                }
                Resolved::Point
            }
        };

        // Aceito.
        if let Some(caster) = self.players.get_mut(&player_id) {
            caster.cooldowns.start(&spell.id, now, spell.cooldown_secs);
            if !heal {
                // Atacar encerra a proteção de quem acabou de reaparecer.
                caster.life.protected_until = caster.life.protected_until.min(now);
                caster.life.last_combat_at = now;
            }
        }
        // O alvo de outro jogador sempre vê o feitiço que vem nele.
        let involved: &[PlayerId] = match resolved {
            Resolved::Player(t) => &[t],
            _ => &[],
        };
        let to = self.player_watchers(player_id, involved, Some(player_id));
        self.send_to_all(
            &to,
            &ServerMessage::SpellCast {
                caster: Actor::Player(player_id),
                spell: spell.id.clone(),
                target,
            },
        );
        match resolved {
            Resolved::Caster => self.heal_player(player_id, player_id, spell.amount),
            Resolved::Player(t) if heal => self.heal_player(player_id, t, spell.amount),
            Resolved::Player(t) => self.damage_player(
                Some(Actor::Player(player_id)),
                t,
                spell.amount,
                caster_level,
                Some(spell.id.clone()),
                now,
            ),
            Resolved::Entity(idx) => {
                self.damage_entity(idx, player_id, spell.amount, &spell.school, &spell.id, now);
            }
            // Só efeito visual: o mod relata quem foi atingido como `Player`/`Entity`.
            Resolved::Point => {}
        }
        Ok(())
    }

    fn heal_player(&mut self, healer: PlayerId, target: PlayerId, amount: f32) {
        let Some(p) = self.players.get_mut(&target) else {
            return;
        };
        if p.life.heal(amount) <= 0.0 {
            return;
        }
        let vitals = p.life.vitals;
        let to = self.player_watchers(target, &[target, healer], None);
        self.send_to_all(
            &to,
            &ServerMessage::VitalsChanged {
                actor: Actor::Player(target),
                vitals,
            },
        );
    }

    /// Aplica dano a um jogador (feitiço de outro jogador ou ataque de criatura).
    fn damage_player(
        &mut self,
        source: Option<Actor>,
        victim: PlayerId,
        base: f32,
        attacker_level: u32,
        spell: Option<String>,
        now: f64,
    ) {
        let safe = self.safe_at(self.players.get(&victim).and_then(Player::position));
        let Some(v) = self.players.get_mut(&victim) else {
            return;
        };
        if safe {
            return;
        }
        let amount = combat::damage(base, 0.0, attacker_level, v.progress.level);
        let hit = v.life.take_damage(amount, now);
        if hit.applied <= 0.0 && !hit.died {
            return;
        }
        let vitals = v.life.vitals;
        let pos = v.position().unwrap_or(Vec3::ZERO);
        if hit.died {
            v.death_position = v.position();
        }
        let source_player = match source {
            Some(Actor::Player(k)) => Some(k),
            _ => None,
        };
        let mut also = vec![victim];
        also.extend(source_player);
        // Dano: só quem vê a vítima (cosmético e vida da placa de nome; ~90% das mensagens de
        // controle num combate de multidão). Morte: todos por perto (ver `near`).
        let to = self.player_watchers(victim, &also, None);
        self.send_to_all(
            &to,
            &ServerMessage::Damaged(DamageEvent {
                source,
                target: Actor::Player(victim),
                spell,
                amount: hit.applied,
                vitals,
            }),
        );
        if hit.died {
            info!(victim, killer = ?source, "jogador derrotado");
            let to = self.near(&[pos], &also);
            self.send_to_all(
                &to,
                &ServerMessage::Died {
                    actor: Actor::Player(victim),
                    killer: source,
                },
            );
            self.emit_player_died(victim, source);
            if let Some(killer) = source_player {
                self.player_killed(killer, victim);
            }
        }
    }

    /// Aplica dano de um jogador a uma criatura/NPC. Golpe final ⇒ XP e saque.
    fn damage_entity(
        &mut self,
        idx: usize,
        attacker: PlayerId,
        base: f32,
        school: &str,
        spell: &str,
        now: f64,
    ) {
        let attacker_level = self
            .players
            .get(&attacker)
            .map(|p| p.progress.level)
            .unwrap_or(1);
        let Some(e) = self.entities.get_mut(idx) else {
            return;
        };
        let amount = combat::damage(
            base,
            e.profile.resistance(school),
            attacker_level,
            e.profile.level,
        );
        let hit = e.take_damage(amount, Some(attacker), now);
        let (id, vitals, profile, killer) = (e.id, e.vitals(), e.profile.clone(), e.last_hit_by);
        let to = self.entity_watchers(idx, &[attacker]);
        self.send_to_all(
            &to,
            &ServerMessage::Damaged(DamageEvent {
                source: Some(Actor::Player(attacker)),
                target: Actor::Entity(id),
                spell: Some(spell.to_owned()),
                amount: hit.applied,
                vitals,
            }),
        );
        if hit.died {
            let killer = killer.unwrap_or(attacker);
            debug!(entity = id, nome = %profile.name, killer, "entidade derrotada");
            self.send_to_all(
                &to,
                &ServerMessage::Died {
                    actor: Actor::Entity(id),
                    killer: Some(Actor::Player(killer)),
                },
            );
            self.emit_entity_died(idx, killer);
            self.reward(killer, &profile);
        }
    }

    /// Ataque decidido pela IA de uma criatura.
    fn entity_attack(&mut self, idx: usize, attack: Attack, now: f64) {
        let Some(e) = self.entities.get(idx) else {
            return;
        };
        let (id, level) = (e.id, e.profile.level);
        if let Some(ability) = &attack.ability {
            let to = self.entity_watchers(idx, &[attack.player]);
            self.send_to_all(
                &to,
                &ServerMessage::SpellCast {
                    caster: Actor::Entity(id),
                    spell: ability.clone(),
                    target: Target::Player(attack.player),
                },
            );
        }
        self.damage_player(
            Some(Actor::Entity(id)),
            attack.player,
            attack.damage,
            level,
            attack.ability,
            now,
        );
    }

    /// XP, ouro e itens para quem deu o golpe final numa criatura.
    fn reward(&mut self, player_id: PlayerId, profile: &entities::Profile) {
        let curve = self.config.gameplay.curve();
        let rates = self.config.rates;
        let (items, gold) =
            economy::roll_loot(&profile.loot, profile.gold, rates.loot, &mut self.rng);
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        p.touched = true;
        let account_id = p.account_id;
        let mut messages = Vec::new();
        let mut level_before = None;
        let xp = progression::scale(u64::from(profile.experience), rates.exp);
        let before = p.progress.level;
        let gained = p.progress.gain(xp, &curve);
        if gained > 0 {
            level_before = Some(before);
            messages.push(ServerMessage::ExperienceGained {
                amount: gained,
                total: p.progress.experience,
                level: p.progress.level,
                reason: format!("derrotou {}", profile.name),
            });
            self.persist
                .try_send(PersistCmd::SaveProgress {
                    account_id,
                    progress: p.progress,
                })
                .unwrap_or_else(|_| warn!(account_id, "fila de persistência cheia; XP não salvo"));
        }
        let received = economy::grant(&mut p.inventory, &items, &self.content.items);
        let gold_before = p.inventory.gold;
        economy::add_gold(&mut p.inventory, gold);
        let gold_received = p.inventory.gold - gold_before;
        if !received.is_empty() || gold_received > 0 {
            messages.push(ServerMessage::ItemsReceived {
                items: received,
                gold: gold_received,
                reason: format!("saque de {}", profile.name),
            });
            messages.push(ServerMessage::Inventory(p.inventory.clone()));
            self.persist
                .try_send(PersistCmd::SaveInventory {
                    account_id,
                    inventory: p.inventory.clone(),
                })
                .unwrap_or_else(|_| {
                    warn!(account_id, "fila de persistência cheia; saque não salvo");
                });
        }
        for msg in messages {
            self.send(player_id, msg);
        }
        if let Some(before) = level_before {
            self.level_changed(player_id, before);
        }
    }

    /// Subiu de nível: vida máxima nova.
    fn level_changed(&mut self, player_id: PlayerId, level_before: u32) {
        let g = &self.config.gameplay;
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        if p.progress.level == level_before {
            return;
        }
        p.life
            .set_max_health(combat::max_health(g, p.progress.level));
        let (vitals, level) = (p.life.vitals, p.progress.level);
        info!(player_id, level, "subiu de nível");
        if let Some(player) = self.player_view(player_id) {
            self.emit(ModEvent::LevelUp {
                player,
                level,
                previous: level_before,
            });
        }
        self.send(
            player_id,
            ServerMessage::VitalsChanged {
                actor: Actor::Player(player_id),
                vitals,
            },
        );
    }

    fn request_respawn(&mut self, player_id: PlayerId) {
        let now = self.now();
        let respawn_secs = self.config.gameplay.respawn_secs;
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        if !p.life.is_dead() {
            return;
        }
        if p.life.can_respawn(now, respawn_secs) {
            self.respawn(player_id, now);
        } else {
            // Reaparece sozinho assim que o tempo passar (ver `update_players`).
            p.life.respawn_requested = true;
        }
    }

    fn respawn(&mut self, player_id: PlayerId, now: f64) {
        let g = &self.config.gameplay;
        let (point, protection) = (g.respawn_point, g.respawn_protection_secs);
        let fell_at = self
            .players
            .get(&player_id)
            .and_then(|p| p.death_position.or(p.position()));
        // Mapa primeiro: o `respawn` da zona onde caiu, senão o nascimento padrão do mapa.
        let map_point = self.map.respawn_point(fell_at);
        let Some(p) = self.players.get_mut(&player_id) else {
            return;
        };
        p.life.respawn(now, protection);
        let position = map_point
            .map(|(pos, _)| pos)
            .or(point.map(|[x, y, z]| Vec3::new(x, y, z)))
            .or(p.death_position)
            .or(p.position())
            .unwrap_or(Vec3::ZERO);
        let yaw = map_point
            .and_then(|(_, yaw)| yaw)
            .or(p.state.map(|s| s.rotation.yaw))
            .unwrap_or(0.0);
        if let Some(state) = &mut p.state {
            state.position = position;
            state.rotation.yaw = yaw;
            state.velocity = Vec3::ZERO;
        }
        self.map.start_grace(player_id, position, now);
        p.death_position = None;
        let vitals = p.life.vitals;
        info!(player_id, "jogador reapareceu");
        // Também quem estava perto de onde ele caiu (recebeu o `Died`): senão o veria derrotado
        // para sempre quando o reencontrasse.
        let at: &[Vec3] = match fell_at {
            Some(fell) if fell.distance(position) > 1.0 => &[position, fell],
            _ => &[position],
        };
        let to = self.near(at, &[player_id]);
        self.send_to_all(
            &to,
            &ServerMessage::Respawned {
                player_id,
                position,
                yaw,
                vitals,
            },
        );
    }

    fn player_killed(&mut self, killer: PlayerId, victim: PlayerId) {
        let mode = self.pvp_mode_between(killer, victim);
        if killer == victim || !mode.allows_player_damage() {
            warn!(
                killer,
                victim,
                ?mode,
                "abate entre jogadores ignorado pelas regras"
            );
            return;
        }
        let Some((victim_account, victim_progress)) = self
            .players
            .get(&victim)
            .map(|v| (v.account_id, v.progress))
        else {
            return;
        };
        let curve = self.config.gameplay.curve();
        let Some(k) = self.players.get_mut(&killer) else {
            return;
        };
        let level_before = k.progress.level;
        let reward = progression::pvp_kill_xp(
            &self.config.gameplay,
            &self.config.rates,
            &k.progress,
            &victim_progress,
        );
        k.progress.pvp_kills = k.progress.pvp_kills.saturating_add(1);
        let xp = k.progress.gain(reward.xp(), &curve);
        k.touched = true;
        let progress = k.progress;
        let killer_account = k.account_id;
        if let Some(v) = self.players.get_mut(&victim) {
            v.progress.pvp_deaths = v.progress.pvp_deaths.saturating_add(1);
            v.touched = true;
        }
        if xp > 0 {
            self.send(
                killer,
                ServerMessage::ExperienceGained {
                    amount: xp,
                    total: progress.experience,
                    level: progress.level,
                    reason: "abate em PvP".into(),
                },
            );
        }
        info!(
            killer,
            victim,
            xp,
            motivo = reward.label(),
            nivel_matador = level_before,
            nivel_vitima = victim_progress.level,
            nivel_novo = progress.level,
            "abate entre jogadores"
        );
        self.persist(PersistCmd::PvpKill {
            killer: killer_account,
            killer_progress: progress,
            victim: victim_account,
            mode,
            xp,
        });
        self.level_changed(killer, level_before);
    }

    // -----------------------------------------------------------------------------------
    // NPCs e lojas
    // -----------------------------------------------------------------------------------

    fn npc_in_reach(&self, player_id: PlayerId, entity: EntityId) -> Result<usize, PurchaseError> {
        let p = self.players.get(&player_id).ok_or(PurchaseError::Dead)?;
        if p.life.is_dead() {
            return Err(PurchaseError::Dead);
        }
        let idx = self.entity_index(entity).ok_or(PurchaseError::NpcGone)?;
        let e = &self.entities[idx];
        if !e.alive() || e.profile.kind != arcantia_protocol::EntityKind::Npc {
            return Err(PurchaseError::NpcGone);
        }
        let pos = p.position().ok_or(PurchaseError::TooFar)?;
        if !combat::in_range(pos, e.position, entities::INTERACT_RANGE) {
            return Err(PurchaseError::TooFar);
        }
        Ok(idx)
    }

    fn interact(&mut self, player_id: PlayerId, entity: EntityId) {
        let idx = match self.npc_in_reach(player_id, entity) {
            Ok(idx) => idx,
            Err(why) => {
                debug!(player_id, entity, %why, "interação recusada");
                if why == PurchaseError::TooFar {
                    self.send(
                        player_id,
                        ServerMessage::Notice {
                            text: "Chegue mais perto para conversar.".into(),
                        },
                    );
                }
                return;
            }
        };
        let e = &self.entities[idx];
        let shop = e
            .profile
            .shop
            .iter()
            .map(|s| ShopOffer {
                item: s.item.clone(),
                name: self
                    .content
                    .items
                    .get(&s.item)
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| s.item.clone()),
                price: s.price,
                stock: e.stock_of(&s.item),
            })
            .collect();
        let dialogue = Dialogue {
            entity,
            name: e.profile.name.clone(),
            lines: e.profile.dialogue.clone(),
            shop,
        };
        self.send(player_id, ServerMessage::Dialogue(dialogue));
    }

    fn buy(&mut self, player_id: PlayerId, npc: EntityId, item: &str, quantity: u32) {
        if !self.players.contains_key(&player_id) {
            return;
        }
        match self.try_buy(player_id, npc, item, quantity) {
            Ok(total_price) => {
                let Some(p) = self.players.get(&player_id) else {
                    return;
                };
                let inventory = p.inventory.clone();
                info!(player_id, npc, item, quantity, total_price, "compra");
                self.persist(PersistCmd::SaveInventory {
                    account_id: p.account_id,
                    inventory: inventory.clone(),
                });
                self.send(
                    player_id,
                    ServerMessage::PurchaseCompleted {
                        item: item.to_owned(),
                        quantity,
                        total_price,
                    },
                );
                self.send(player_id, ServerMessage::Inventory(inventory));
            }
            Err(why) => {
                debug!(player_id, npc, item, %why, "compra recusada");
                self.send(
                    player_id,
                    ServerMessage::PurchaseRejected {
                        reason: why.to_string(),
                    },
                );
            }
        }
    }

    fn try_buy(
        &mut self,
        player_id: PlayerId,
        npc: EntityId,
        item: &str,
        quantity: u32,
    ) -> Result<u64, PurchaseError> {
        if validate::purchase(item, quantity).is_err() {
            return Err(PurchaseError::NotSold);
        }
        let idx = self.npc_in_reach(player_id, npc)?;
        let e = &mut self.entities[idx];
        if e.profile.shop.is_empty() {
            return Err(PurchaseError::NotMerchant);
        }
        let price = e.offer(item).ok_or(PurchaseError::NotSold)?.price;
        let def = self.content.items.get(item).ok_or(PurchaseError::NotSold)?;
        let p = self
            .players
            .get_mut(&player_id)
            .ok_or(PurchaseError::Dead)?;
        let mut stock = e.stock_of(item);
        let total = economy::buy(&mut p.inventory, def, price, &mut stock, quantity)?;
        p.touched = true;
        if let Some(left) = stock {
            e.stock.insert(item.to_owned(), left);
        }
        Ok(total)
    }

    fn shutdown(&mut self) {
        self.release_chat(f64::INFINITY);
        self.save_all(SaveReason::Shutdown);
        for player in self.players.values() {
            let _ = player.outbound.try_send(ServerMessage::Kicked {
                reason: "servidor encerrando".into(),
            });
        }
        self.players.clear();
    }
}

#[cfg(test)]
mod tests {
    use arcantia_protocol::codec::{MAX_FRAME_SIZE, encode_frame};
    use arcantia_protocol::validate::{NICKNAME_MAX, PRESET_NAME_MAX};
    use arcantia_protocol::{
        Appearance, AvatarPreset, AvatarSlot, House, ItemStack, ServerMessage, ServerRules,
    };

    use super::*;

    /// Jogador com o maior visual que a validação aceita.
    fn heavy_player(player_id: PlayerId) -> PlayerInfo {
        PlayerInfo {
            player_id,
            nickname: "N".repeat(NICKNAME_MAX),
            appearance: Appearance {
                house: House::Ravenclaw,
                gender: Gender::Female,
            },
            look: Some(CharacterLook {
                presets: AvatarSlot::ALL
                    .iter()
                    .map(|&slot| AvatarPreset {
                        slot,
                        name: "x".repeat(PRESET_NAME_MAX),
                    })
                    .collect(),
            }),
        }
    }

    #[test]
    fn roster_split_keeps_order_and_limit() {
        let roster: Vec<_> = (1..=250).map(heavy_player).collect();
        let (welcome, rest) = split_roster(roster.clone(), WELCOME_ROSTER_MAX);
        assert_eq!(welcome.len(), WELCOME_ROSTER_MAX);
        assert_eq!(rest.len(), 250 - WELCOME_ROSTER_MAX);
        assert_eq!([welcome, rest].concat(), roster);

        let (welcome, rest) = split_roster(roster[..3].to_vec(), WELCOME_ROSTER_MAX);
        assert_eq!((welcome.len(), rest.len()), (3, 0));
    }

    #[test]
    fn welcome_fits_a_control_frame_in_the_worst_case() {
        use crate::content::validate::{MAX_EFFECT, MAX_SPELLS};
        let spell = SpellInfo {
            id: "s".repeat(64),
            name: "N".repeat(64),
            kind: SpellKind::Damage,
            school: "e".repeat(64),
            effect: "E".repeat(MAX_EFFECT),
            amount: 1.0,
            range: 1.0,
            cooldown_ms: 1,
            level_required: 1,
        };
        let welcome = Welcome {
            player_id: 1,
            nickname: "N".repeat(NICKNAME_MAX),
            server_name: "S".repeat(64),
            motd: "M".repeat(512),
            tick_rate: 30,
            players: (2..2 + WELCOME_ROSTER_MAX as PlayerId)
                .map(heavy_player)
                .collect(),
            character: Character {
                name: "N".repeat(NICKNAME_MAX),
                appearance: Appearance::default(),
                look: heavy_player(1).look,
                spawn: None,
            },
            rules: ServerRules::default(),
            vitals: arcantia_protocol::Vitals::full(500.0),
            level: 1,
            experience: 0,
            inventory: Inventory {
                gold: u64::MAX,
                items: (0..economy::MAX_INVENTORY_STACKS)
                    .map(|i| ItemStack {
                        item: format!("{i:0>64}"),
                        quantity: u32::MAX,
                    })
                    .collect(),
            },
            spells: vec![spell; MAX_SPELLS],
            world_time: arcantia_protocol::WorldTime::default(),
            items: (0..crate::content::validate::MAX_ITEMS)
                .map(|i| arcantia_protocol::ItemInfo {
                    id: format!("{i:0>64}"),
                    name: "N".repeat(64),
                })
                .collect(),
            game_unlocks: vec![
                "U".repeat(arcantia_protocol::validate::GAME_UNLOCK_MAX);
                arcantia_protocol::validate::GAME_UNLOCKS_MAX
            ],
        };
        let size = encode_frame(&ServerMessage::Welcome(Box::new(welcome)))
            .unwrap()
            .len();
        // Pior caso irreal (todos os textos no limite): ainda com 1/4 do quadro de folga.
        assert!(size < MAX_FRAME_SIZE * 3 / 4, "Welcome com {size} bytes");
    }

    #[test]
    fn inventory_message_fits_a_frame() {
        let inv = Inventory {
            gold: u64::MAX,
            items: (0..economy::MAX_INVENTORY_STACKS)
                .map(|i| ItemStack {
                    item: format!("{i:0>64}"),
                    quantity: u32::MAX,
                })
                .collect(),
        };
        let size = encode_frame(&ServerMessage::Inventory(inv)).unwrap().len();
        assert!(size < 16 * 1024, "{size} bytes");
    }
}
