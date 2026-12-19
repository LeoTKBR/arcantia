//! A thread dos mods: carrega, entrega eventos, confere cada pedido e suspende quem falha demais.
//!
//! Uma coisa por vez: um evento só começa quando o anterior terminou em todos os mods. Um script
//! pode chamar outro (`exports`), mas nunca um que já esteja no meio de uma chamada.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use arcantia_protocol::{DoorState, EntityId, PlayerId, Vec3, Weather};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{error, info, warn};

use super::engine::{Deadline, Failure, HostFn, MAX_NESTED_CALLS, Script};
use super::manifest::{self, Format, Manifest, Source};
use super::permissions::{self, Permission};
use super::storage::{Cache, StorageCmd};
use super::{ModInfo, ModState};
use crate::config::ModsConfig;
use crate::world::mods::{
    Killer, MAX_MOD_ENTITIES, ModAction, ModEvent, ModReply, ModSinkControl, PlayerView,
};
use crate::world::{WorldCmd, WorldHandle};

/// Tempo para carregar, em vezes o limite de um evento.
const LOAD_FACTOR: u32 = 10;
/// Espera pelo mundo e pelo banco que não conta no limite de tempo de um evento.
const MAX_WAIT: Duration = Duration::from_secs(1);
const STORAGE_FLUSH: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);
const MIN_TIMER: f64 = 50.0;
/// ~24 dias, como nos navegadores.
const MAX_TIMER: f64 = 2_147_483_647.0;
const MAX_TIMERS: usize = 256;
const MAX_NAMES: usize = 256;
const MAX_NAME_CHARS: usize = 128;
const MAX_QUEUE: usize = 1000;
/// Eventos que disparam eventos que disparam eventos...
const MAX_HOPS: u32 = 16;
const MAX_LOG_CHARS: usize = 2000;
/// Linhas da resposta de `/ajuda`.
const HELP_LINES: usize = 10;

#[derive(Debug)]
pub enum Control {
    SetEnabled {
        id: String,
        enabled: bool,
        done: oneshot::Sender<()>,
    },
    Reload {
        id: Option<String>,
        done: oneshot::Sender<()>,
    },
    Stop {
        done: oneshot::Sender<()>,
    },
}

pub struct Setup {
    pub config: ModsConfig,
    pub world: WorldHandle,
    pub sink: ModSinkControl,
    pub storage: mpsc::Sender<StorageCmd>,
    pub list: watch::Sender<Vec<ModInfo>>,
}

/// Corpo da thread. `ready` avisa que a primeira carga terminou.
pub fn run(
    setup: Setup,
    mut control: mpsc::Receiver<Control>,
    mut events: mpsc::Receiver<ModEvent>,
    ready: oneshot::Sender<()>,
) {
    // Só para esperar em vários canais e no relógio; os scripts rodam fora dele.
    let waiter = match tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            error!("a thread dos mods não iniciou: {e}");
            return;
        }
    };
    let hub = Rc::new(Hub::new(setup));
    hub.refresh(&Retry::Nothing);
    hub.drain_queue();
    hub.publish();
    let _ = ready.send(());

    enum Input {
        Control(Option<Control>),
        Event(Option<ModEvent>),
        Clock,
    }
    let mut open = true;
    let mut next_minute = Instant::now() + MINUTE;
    let mut next_flush = Instant::now() + STORAGE_FLUSH;
    loop {
        let mut wake = next_minute.min(hub.next_timer().unwrap_or(next_minute));
        if hub.has_unsaved() {
            wake = wake.min(next_flush);
        }
        if !hub.state.borrow().queue.is_empty() {
            wake = Instant::now();
        }
        let input = waiter.block_on(async {
            tokio::select! {
                biased;
                c = control.recv() => Input::Control(c),
                e = events.recv(), if open => Input::Event(e),
                () = tokio::time::sleep_until(wake.into()) => Input::Clock,
            }
        });
        let mut finished = None;
        match input {
            Input::Control(Some(Control::SetEnabled { id, enabled, done })) => {
                hub.set_enabled(&id, enabled);
                finished = Some(done);
            }
            Input::Control(Some(Control::Reload { id, done })) => {
                hub.reload(id.as_deref());
                finished = Some(done);
            }
            Input::Control(Some(Control::Stop { done })) => {
                hub.shutdown();
                let _ = done.send(());
                return;
            }
            // O servidor foi descartado sem desligar.
            Input::Control(None) => {
                hub.shutdown();
                return;
            }
            Input::Event(Some(event)) => hub.event(event),
            Input::Event(None) => open = false,
            Input::Clock => {}
        }
        hub.run_timers();
        hub.drain_queue();
        let now = Instant::now();
        if now >= next_minute {
            next_minute = now + MINUTE;
            hub.minute();
        }
        if now >= next_flush {
            next_flush = now + STORAGE_FLUSH;
            hub.flush(false);
        }
        hub.publish();
        if let Some(done) = finished {
            let _ = done.send(());
        }
    }
}

/// Contra abuso: `burst` de uma vez, depois `rate` por segundo.
struct Bucket {
    tokens: Cell<f64>,
    at: Cell<Instant>,
    burst: f64,
    rate: f64,
}

impl Bucket {
    fn new(burst: f64, rate: f64) -> Self {
        Self {
            tokens: Cell::new(burst),
            at: Cell::new(Instant::now()),
            burst,
            rate,
        }
    }

    fn take(&self) -> bool {
        let now = Instant::now();
        let earned = now.duration_since(self.at.replace(now)).as_secs_f64() * self.rate;
        let tokens = (self.tokens.get() + earned).min(self.burst);
        let ok = tokens >= 1.0;
        self.tokens.set(if ok { tokens - 1.0 } else { tokens });
        ok
    }
}

struct Timer {
    at: Instant,
    /// `None` = uma vez só.
    every: Option<Duration>,
}

/// Mod carregado.
struct Running {
    source: Source,
    permissions: BTreeSet<Permission>,
    script: OnceCell<Script>,
    /// Está no meio de uma chamada.
    busy: Cell<bool>,
    /// O evento em andamento teve erro.
    erred: Cell<bool>,
    /// Eventos seguidos com erro.
    failures: Cell<u32>,
    listening: RefCell<BTreeSet<String>>,
    timers: RefCell<BTreeMap<u64, Timer>>,
    /// Nome → é uma função.
    exports: RefCell<BTreeMap<String, bool>>,
    entities: RefCell<Vec<EntityId>>,
    requests: Bucket,
    log: Bucket,
    unlogged: Cell<u32>,
}

impl Running {
    fn new(source: Source, permissions: BTreeSet<Permission>) -> Self {
        Self {
            source,
            permissions,
            script: OnceCell::new(),
            busy: Cell::new(false),
            erred: Cell::new(false),
            failures: Cell::new(0),
            listening: RefCell::default(),
            timers: RefCell::default(),
            exports: RefCell::default(),
            entities: RefCell::default(),
            requests: Bucket::new(500.0, 200.0),
            log: Bucket::new(100.0, 20.0),
            unlogged: Cell::new(0),
        }
    }

    fn manifest(&self) -> &Manifest {
        &self.source.manifest
    }

    fn id(&self) -> &str {
        &self.manifest().id
    }

    fn hears(&self, event: &str) -> bool {
        self.listening.borrow().contains(event)
    }

    fn need(&self, permission: Permission) -> Result<(), String> {
        if self.permissions.contains(&permission) {
            Ok(())
        } else {
            Err(permissions::missing(self.manifest(), permission))
        }
    }

    fn call(&self, kind: &str, payload: &str) -> Result<String, Failure> {
        let Some(script) = self.script.get() else {
            return Err(Failure::Error("o mod ainda não carregou".into()));
        };
        self.busy.set(true);
        let out = script.call(kind, payload);
        self.busy.set(false);
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Player,
    Moderator,
    Admin,
}

impl Rank {
    fn of(player: &PlayerView) -> Self {
        match player.role {
            "admin" => Self::Admin,
            "moderator" => Self::Moderator,
            _ => Self::Player,
        }
    }
}

struct Command {
    owner: String,
    help: String,
    rank: Rank,
}

/// Evento de um mod para os outros.
struct Custom {
    name: String,
    /// Argumentos, como lista JSON.
    args: String,
    hops: u32,
}

#[derive(Default)]
struct State {
    disabled: BTreeSet<String>,
    infos: BTreeMap<String, ModInfo>,
    running: BTreeMap<String, Rc<Running>>,
    /// Ids em `running`, na ordem em que carregaram.
    order: Vec<String>,
    commands: BTreeMap<String, Command>,
    queue: VecDeque<Custom>,
    /// Sobrevive a recarregar o mod.
    storage: BTreeMap<String, Cache>,
}

/// Quais mods suspensos tentar de novo ao reler a pasta.
enum Retry<'a> {
    Nothing,
    One(&'a str),
    All,
}

struct Hub {
    setup: Setup,
    // Empréstimos curtos: nunca atravessam a execução de um script.
    state: RefCell<State>,
    deadline: Deadline,
    /// Quanto ainda dá para descontar de espera neste evento.
    grace: Cell<Duration>,
    depth: Cell<usize>,
    hops: Cell<u32>,
}

/// Argumentos de um pedido.
struct Args(Value);

impl Args {
    fn get<'a, T: Deserialize<'a>>(&'a self, name: &str) -> Result<T, String> {
        let value = self.0.get(name).unwrap_or(&Value::Null);
        T::deserialize(value).map_err(|_| format!("\"{name}\" inválido ou ausente: {value}"))
    }
}

/// Jogador como argumento de um evento; `api.js` o transforma em `Player`.
fn player_arg(p: &PlayerView) -> Value {
    json!({ "$player": p })
}

/// Texto de uma linha para o log: quebras viram ` | ` e controles somem.
fn one_line(text: &str) -> String {
    text.replace('\n', " | ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_LOG_CHARS)
        .collect()
}

fn to_json(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "o nome deve ter de 1 a {MAX_NAME_CHARS} caracteres"
        ));
    }
    Ok(())
}

impl Hub {
    fn new(setup: Setup) -> Self {
        let state = State {
            disabled: setup.config.disabled.iter().cloned().collect(),
            ..State::default()
        };
        Self {
            setup,
            state: RefCell::new(state),
            deadline: Deadline::new(),
            grace: Cell::new(Duration::ZERO),
            depth: Cell::new(0),
            hops: Cell::new(0),
        }
    }

    fn limit(&self) -> Duration {
        Duration::from_millis(self.setup.config.time_limit_ms.into())
    }

    fn running(&self, id: &str) -> Option<Rc<Running>> {
        self.state.borrow().running.get(id).cloned()
    }

    /// Na ordem de carga.
    fn all(&self) -> Vec<Rc<Running>> {
        let state = self.state.borrow();
        state
            .order
            .iter()
            .filter_map(|id| state.running.get(id).cloned())
            .collect()
    }

    fn publish(&self) {
        let state = self.state.borrow();
        let mut list: Vec<ModInfo> = state.infos.values().cloned().collect();
        for info in &mut list {
            info.commands = state
                .commands
                .iter()
                .filter(|(_, c)| c.owner == info.id)
                .map(|(name, _)| name.clone())
                .collect();
        }
        self.setup.list.send_if_modified(|now| {
            let changed = *now != list;
            if changed {
                *now = list;
            }
            changed
        });
    }

    // -------------------------------------------------------------------------------------
    // Carregar e parar
    // -------------------------------------------------------------------------------------

    /// Relê a pasta e carrega o que falta. Quem já roda continua como está.
    fn refresh(self: &Rc<Self>, retry: &Retry<'_>) {
        let config = &self.setup.config;
        let found = match manifest::scan(&config.dir, config.compat) {
            Ok(found) => found,
            Err(e) => {
                error!("{e}");
                return;
            }
        };
        let running = self.all();
        let mut ready = BTreeMap::new();
        let mut off = BTreeMap::new();
        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            let mut infos = BTreeMap::new();
            for m in &running {
                if let Some(info) = state.infos.remove(m.id()) {
                    infos.insert(m.id().to_owned(), info);
                }
            }
            for (id, found) in found {
                if infos.contains_key(&id) {
                    continue;
                }
                let disabled = state.disabled.contains(&id);
                let suspended = state.infos.remove(&id).filter(|info| {
                    let again = match retry {
                        Retry::Nothing => false,
                        Retry::One(one) => *one == id,
                        Retry::All => true,
                    };
                    matches!(info.state, ModState::Suspended(_)) && !again
                });
                let info = match (found, suspended) {
                    (Ok(source), _) if disabled => {
                        off.insert(id.clone(), "está desligado");
                        ModInfo::new(&source.manifest, config, ModState::Disabled)
                    }
                    (Err(why), _) => {
                        off.insert(id.clone(), "tem um erro");
                        let mut info = ModInfo::broken(&id, why);
                        if disabled {
                            info.state = ModState::Disabled;
                        }
                        info
                    }
                    (Ok(_), Some(info)) => {
                        off.insert(id.clone(), "está suspenso");
                        info
                    }
                    (Ok(source), None) => {
                        let info = ModInfo::new(&source.manifest, config, ModState::Ready);
                        ready.insert(id.clone(), source);
                        info
                    }
                };
                if let ModState::Failed(why) = &info.state {
                    warn!(id, "mod com erro: {}", one_line(why));
                }
                infos.insert(id, info);
            }
            state.infos = infos;
        }

        let manifests = running
            .iter()
            .map(|m| m.manifest())
            .chain(ready.values().map(|s| &s.manifest))
            .map(|m| (m.id.clone(), m))
            .collect();
        let plan = manifest::plan(&manifests, &off);
        for (id, why) in plan.blocked {
            self.set_failed(&id, why);
        }
        for id in plan.order {
            let Some(source) = ready.remove(&id) else {
                continue;
            };
            let absent = source
                .manifest
                .dependencies
                .iter()
                .find(|d| !d.optional && self.running(&d.id).is_none());
            let result = match absent {
                Some(dep) => Err(format!("depende de \"{}\", que não carregou", dep.id)),
                None => self.load(source),
            };
            if let Err(why) = result {
                self.set_failed(&id, why);
            }
        }
    }

    fn set_failed(&self, id: &str, why: String) {
        warn!(id, "o mod não carregou: {}", one_line(&why));
        if let Some(info) = self.state.borrow_mut().infos.get_mut(id) {
            info.state = ModState::Failed(why);
        }
    }

    fn load(self: &Rc<Self>, source: Source) -> Result<(), String> {
        let config = &self.setup.config;
        let permissions = permissions::effective(&source.manifest, config);
        let id = source.manifest.id.clone();
        if permissions.contains(&Permission::Storage) {
            self.load_storage(&id)?;
        }
        let m = Rc::new(Running::new(source, permissions));
        let host: HostFn = {
            // `Weak`: o script guarda esta função e o mod guarda o script.
            let (hub, m) = (Rc::downgrade(self), Rc::downgrade(&m));
            Box::new(move |op, args| match (hub.upgrade(), m.upgrade()) {
                (Some(hub), Some(m)) => hub.host(&m, op, args),
                _ => Err("o mod foi encerrado".into()),
            })
        };
        let limit = self.limit() * LOAD_FACTOR;
        self.deadline.start(limit);
        let memory = config.memory_mb as usize * 1024 * 1024;
        let script = Script::new(&m.source, memory, &self.deadline, host)?;
        let _ = m.script.set(script);
        {
            let mut state = self.state.borrow_mut();
            state.running.insert(id.clone(), m.clone());
            state.order.push(id.clone());
        }
        let payload = json!({ "main": m.manifest().main }).to_string();
        if let Err(why) = self.execute(&m, "run", &payload, limit) {
            self.remove(&m);
            return Err(why);
        }

        let missing: Vec<_> = {
            let exports = m.exports.borrow();
            let promised = m.manifest().exports.iter();
            promised
                .filter(|name| !exports.contains_key(*name))
                .cloned()
                .collect()
        };
        let has_compat = m.manifest().format == Format::Compat;
        {
            let mut state = self.state.borrow_mut();
            if let Some(info) = state.infos.get_mut(&id) {
                info.state = ModState::Running;
                if !missing.is_empty() {
                    info.warnings
                        .push(format!("exports não publicados: {}", missing.join(", ")));
                }
                for warning in &info.warnings {
                    warn!(id, "{warning}");
                }
            }
            if has_compat || state.running.values().any(|m| m.hears("@resourceStart")) {
                state.queue.push_back(Custom {
                    name: "@resourceStart".into(),
                    args: json!([id]).to_string(),
                    hops: 0,
                });
            }
        }
        info!(id, versao = %m.manifest().version, "mod carregado");
        Ok(())
    }

    /// Avisa o mod e o descarta com tudo o que criou.
    fn stop(&self, m: &Rc<Running>) {
        let payload = json!({ "name": "modStop", "args": [] }).to_string();
        if m.hears("modStop")
            && let Err(why) = self.execute(m, "event", &payload, self.limit())
        {
            self.fault(m, &why);
        }
        let payload = json!({ "name": "@resourceStop", "args": [m.id()] }).to_string();
        for other in self.all() {
            if other.hears("@resourceStop")
                && let Err(why) = self.execute(&other, "event", &payload, self.limit())
            {
                self.fault(&other, &why);
            }
        }
        self.remove(m);
        info!(id = m.id(), "mod parado");
    }

    fn remove(&self, m: &Rc<Running>) {
        for id in m.entities.take() {
            let owner = m.id().to_owned();
            let action = ModAction::RemoveEntity { entity: id, owner };
            let _ = self.setup.world.ask_blocking(action);
        }
        let mut state = self.state.borrow_mut();
        state.running.remove(m.id());
        state.order.retain(|id| id != m.id());
        state.commands.retain(|_, c| c.owner != m.id());
        drop(state);
        self.update_chat_filter();
    }

    /// Para o mod e, antes dele, quem depende dele.
    fn stop_tree(&self, id: &str) {
        let mut doomed = BTreeSet::from([id.to_owned()]);
        let all = self.all();
        // Em ordem de carga, quem depende vem sempre depois.
        for m in &all {
            let deps = &m.manifest().dependencies;
            if deps.iter().any(|d| !d.optional && doomed.contains(&d.id)) {
                doomed.insert(m.id().to_owned());
            }
        }
        for m in all.iter().rev().filter(|m| doomed.contains(m.id())) {
            self.stop(m);
        }
    }

    fn set_enabled(self: &Rc<Self>, id: &str, enabled: bool) {
        if enabled {
            self.state.borrow_mut().disabled.remove(id);
        } else {
            self.state.borrow_mut().disabled.insert(id.to_owned());
            self.stop_tree(id);
        }
        self.refresh(&Retry::One(id));
    }

    fn reload(self: &Rc<Self>, id: Option<&str>) {
        match id {
            Some(id) => {
                self.stop_tree(id);
                self.refresh(&Retry::One(id));
            }
            None => {
                self.stop_all();
                self.refresh(&Retry::All);
            }
        }
    }

    fn stop_all(&self) {
        for m in self.all().iter().rev() {
            self.stop(m);
        }
    }

    fn shutdown(&self) {
        self.stop_all();
        self.flush(true);
        self.publish();
    }

    // -------------------------------------------------------------------------------------
    // Executar
    // -------------------------------------------------------------------------------------

    fn execute(
        &self,
        m: &Running,
        kind: &str,
        payload: &str,
        limit: Duration,
    ) -> Result<String, String> {
        self.deadline.start(limit);
        self.grace.set(MAX_WAIT);
        self.depth.set(0);
        m.call(kind, payload).map_err(|f| explain(f, limit))
    }

    /// Um evento para um mod, contando os erros. Só no nível de cima: pode suspendê-lo.
    fn dispatch(&self, m: &Rc<Running>, kind: &str, payload: &str) -> Option<String> {
        m.erred.set(false);
        let out = self.execute(m, kind, payload, self.limit());
        if let Err(why) = &out {
            self.fault(m, why);
        }
        if !m.erred.get() {
            m.failures.set(0);
            return out.ok();
        }
        m.failures.set(m.failures.get() + 1);
        if m.failures.get() >= self.setup.config.max_errors {
            self.suspend(m);
        }
        out.ok()
    }

    fn suspend(&self, m: &Rc<Running>) {
        self.remove(m);
        let mut state = self.state.borrow_mut();
        if let Some(info) = state.infos.get_mut(m.id()) {
            let why = info.last_error.clone().unwrap_or_default();
            error!(
                id = m.id(),
                "mod suspenso depois de {} eventos seguidos com erro; o último: {}",
                m.failures.get(),
                one_line(&why)
            );
            info.state = ModState::Suspended(why);
        }
    }

    fn fault(&self, m: &Running, why: &str) {
        m.erred.set(true);
        self.log(m, "error", why);
        if let Some(info) = self.state.borrow_mut().infos.get_mut(m.id()) {
            info.errors += 1;
            info.last_error = Some(why.chars().take(MAX_LOG_CHARS).collect());
        }
    }

    fn log(&self, m: &Running, level: &str, text: &str) {
        if !m.log.take() {
            m.unlogged.set(m.unlogged.get().saturating_add(1));
            return;
        }
        let (id, skipped) = (m.id(), m.unlogged.take());
        if skipped > 0 {
            warn!(id, "o mod escreve demais: {skipped} linhas não registradas");
        }
        let text = one_line(text);
        match level {
            "error" => error!(id, "[mod] {text}"),
            "warn" => warn!(id, "[mod] {text}"),
            _ => info!(id, "[mod] {text}"),
        }
    }

    /// Entrega a todos os que ouvem, na ordem de carga.
    fn broadcast(&self, name: &str, args: &str) {
        let payload = format!("{{\"name\":{},\"args\":{args}}}", Value::from(name));
        for m in self.all() {
            if m.hears(name) && self.is_running(&m) {
                self.dispatch(&m, "event", &payload);
            }
        }
    }

    /// O mod não foi suspenso enquanto a lista era percorrida?
    fn is_running(&self, m: &Running) -> bool {
        self.state.borrow().running.contains_key(m.id())
    }

    pub fn event(&self, event: ModEvent) {
        self.hops.set(0);
        match event {
            ModEvent::PlayerJoin(p) => self.broadcast_values("playerJoin", &[player_arg(&p)]),
            ModEvent::PlayerLeave(p) => self.broadcast_values("playerLeave", &[player_arg(&p)]),
            ModEvent::Chat {
                ticket,
                player,
                text,
            } => {
                let text = self.filter_chat(&player, text);
                let decided = WorldCmd::ModChat { ticket, text };
                let _ = self.setup.world.send_blocking(decided);
            }
            ModEvent::Command { player, text } => self.command(&player, &text),
            ModEvent::PlayerDied { player, killer } => {
                let killer = match killer {
                    Some(Killer::Player(p)) => {
                        json!({ "kind": "player", "player": player_arg(&p) })
                    }
                    Some(Killer::Entity(e)) => {
                        json!({ "kind": "entity", "entity": { "$entity": e } })
                    }
                    None => Value::Null,
                };
                self.broadcast_values("playerDied", &[player_arg(&player), killer]);
            }
            ModEvent::EntityDied { entity, killer } => self.broadcast_values(
                "entityDied",
                &[
                    json!({ "$entity": entity }),
                    killer.as_ref().map_or(Value::Null, player_arg),
                ],
            ),
            ModEvent::LevelUp {
                player,
                level,
                previous,
            } => self.broadcast_values(
                "levelUp",
                &[player_arg(&player), level.into(), previous.into()],
            ),
            ModEvent::DoorChanged {
                object,
                state,
                player,
            } => self.broadcast_values(
                "doorChanged",
                &[
                    json!(object),
                    json!(state),
                    player.as_ref().map_or(Value::Null, player_arg),
                ],
            ),
            ModEvent::ChestOpened {
                player,
                object,
                items,
                gold,
            } => self.broadcast_values(
                "chestOpened",
                &[
                    player_arg(&player),
                    json!(object),
                    json!({ "items": items, "gold": gold }),
                ],
            ),
            ModEvent::Teleported {
                player,
                position,
                yaw,
                reason,
            } => self.broadcast_values(
                "teleported",
                &[
                    player_arg(&player),
                    json!(position),
                    json!(yaw),
                    reason.into(),
                ],
            ),
            ModEvent::ZoneEntered { player, zone } => {
                self.broadcast_values("zoneEntered", &[player_arg(&player), json!(zone)]);
            }
            ModEvent::ZoneLeft { player, zone } => {
                self.broadcast_values("zoneLeft", &[player_arg(&player), json!(zone)]);
            }
            ModEvent::WaypointDiscovered { player, waypoint } => self.broadcast_values(
                "waypointDiscovered",
                &[player_arg(&player), json!(waypoint)],
            ),
        }
    }

    fn broadcast_values(&self, name: &str, args: &[Value]) {
        self.broadcast(name, &Value::from(args).to_string());
    }

    /// Texto a distribuir, ou `None` se algum mod cancelou.
    fn filter_chat(&self, player: &PlayerView, mut text: String) -> Option<String> {
        let mut cancelled_by = None;
        for m in self.all() {
            let format = m.manifest().format;
            // Cancelada, ninguém mais ouve. A exceção são os recursos compatíveis: lá, ouvir o chat
            // já cancela a mensagem original, e todos esperam recebê-la.
            let silent = cancelled_by.is_some()
                && !(cancelled_by == Some(Format::Compat) && format == Format::Compat);
            if silent || !m.hears("chat") || !self.is_running(&m) {
                continue;
            }
            let payload = json!({ "player": player_arg(player), "text": text }).to_string();
            let Some(out) = self.dispatch(&m, "chat", &payload) else {
                continue;
            };
            match serde_json::from_str::<Option<String>>(&out) {
                Ok(Some(changed)) => text = changed,
                Ok(None) => cancelled_by = Some(format),
                Err(_) => {}
            }
        }
        cancelled_by.is_none().then_some(text)
    }

    fn command(&self, player: &PlayerView, text: &str) {
        let text = text.trim();
        let typed = text.split_whitespace().next().unwrap_or_default();
        let raw = text.strip_prefix(typed).unwrap_or_default().trim();
        let args: Vec<&str> = raw.split_whitespace().collect();
        let payload = |name: &str| {
            json!({ "player": player_arg(player), "name": name, "args": args, "raw": raw })
                .to_string()
        };
        // Um recurso compatível trata os próprios comandos ouvindo o evento: não dá para saber se
        // ele reconheceu este.
        let mut compat = false;
        for m in self.all() {
            if !m.hears("command") || !self.is_running(&m) {
                continue;
            }
            compat |= m.manifest().format == Format::Compat;
            let cancelled = self.dispatch(&m, "commandEvent", &payload(typed));
            if cancelled.as_deref() == Some("true") {
                return;
            }
        }

        let key = typed.to_lowercase();
        let prefix = &self.setup.config.command_prefix;
        let found = {
            let state = self.state.borrow();
            let command = state.commands.get(&key);
            command.map(|c| (c.rank, state.running.get(&c.owner).cloned()))
        };
        match found {
            Some((rank, Some(m))) => {
                if Rank::of(player) < rank {
                    self.say(player.id, "Você não tem permissão para usar este comando.");
                    return;
                }
                self.dispatch(&m, "command", &payload(&key));
                if m.erred.get() {
                    self.say(
                        player.id,
                        &format!(
                            "{prefix}{key} falhou. O dono do servidor pode ver o erro no registro."
                        ),
                    );
                }
            }
            _ if key == "ajuda" && !(compat && self.state.borrow().commands.is_empty()) => {
                self.help(player);
            }
            _ if compat => {}
            _ => {
                let typed: String = typed.chars().take(32).collect();
                self.say(
                    player.id,
                    &format!("Comando desconhecido: {prefix}{typed}. Use {prefix}ajuda."),
                );
            }
        }
    }

    fn help(&self, player: &PlayerView) {
        let prefix = &self.setup.config.command_prefix;
        let rank = Rank::of(player);
        let lines: Vec<String> = {
            let state = self.state.borrow();
            let mine: Vec<_> = state
                .commands
                .iter()
                .filter(|(_, c)| c.rank <= rank)
                .collect();
            if mine.len() <= HELP_LINES {
                mine.iter()
                    .map(|(name, c)| match c.help.as_str() {
                        "" => format!("{prefix}{name}"),
                        help => format!("{prefix}{name}: {help}"),
                    })
                    .collect()
            } else {
                let names: Vec<_> = mine.iter().map(|(n, _)| format!("{prefix}{n}")).collect();
                names
                    .chunks(6)
                    .take(HELP_LINES)
                    .map(|c| c.join("  "))
                    .collect()
            }
        };
        if lines.is_empty() {
            self.say(player.id, "Nenhum comando disponível.");
        } else {
            self.say(player.id, &lines.join("\n"));
        }
    }

    /// Resposta do próprio servidor.
    fn say(&self, player: PlayerId, text: &str) {
        let text = text.to_owned();
        let sent = ModAction::Message { player, text };
        if let Err(e) = self.setup.world.ask_blocking(sent) {
            warn!(player_id = player, "resposta de comando não enviada: {e}");
        }
    }

    fn minute(&self) {
        self.hops.set(0);
        if !self.all().iter().any(|m| m.hears("tickMinute")) {
            return;
        }
        if let Ok(reply) = self.setup.world.ask_blocking(ModAction::Time) {
            self.broadcast("tickMinute", &format!("[{}]", time_json(&reply)));
        }
    }

    /// Eventos dos mods para os mods. Um número limitado por vez, para não atrasar o resto.
    fn drain_queue(&self) {
        for _ in 0..MAX_QUEUE {
            let Some(event) = self.state.borrow_mut().queue.pop_front() else {
                break;
            };
            self.hops.set(event.hops);
            self.broadcast(&event.name, &event.args);
        }
        self.hops.set(0);
    }

    // -------------------------------------------------------------------------------------
    // Timers
    // -------------------------------------------------------------------------------------

    fn next_timer(&self) -> Option<Instant> {
        let state = self.state.borrow();
        state
            .running
            .values()
            .filter_map(|m| m.timers.borrow().values().map(|t| t.at).min())
            .min()
    }

    fn run_timers(&self) {
        let now = Instant::now();
        let mut due: Vec<(Instant, Rc<Running>, u64)> = Vec::new();
        for m in self.all() {
            for (&id, timer) in m.timers.borrow().iter() {
                if timer.at <= now {
                    due.push((timer.at, m.clone(), id));
                }
            }
        }
        due.sort_by_key(|(at, _, _)| *at);
        for (_, m, id) in due {
            if !self.is_running(&m) {
                continue;
            }
            {
                let mut timers = m.timers.borrow_mut();
                match timers.get_mut(&id) {
                    Some(Timer {
                        at,
                        every: Some(every),
                    }) => *at = Instant::now() + *every,
                    Some(_) => {
                        timers.remove(&id);
                    }
                    // Cancelado por outro timer desta rodada.
                    None => continue,
                }
            }
            self.hops.set(0);
            self.dispatch(&m, "timer", &format!("{{\"id\":{id}}}"));
        }
    }

    // -------------------------------------------------------------------------------------
    // Armazenamento
    // -------------------------------------------------------------------------------------

    fn load_storage(&self, id: &str) -> Result<(), String> {
        if self.state.borrow().storage.contains_key(id) {
            return Ok(());
        }
        let (reply, rx) = oneshot::channel();
        let mod_id = id.to_owned();
        let failed = |e: String| format!("não foi possível ler os dados guardados: {e}");
        self.setup
            .storage
            .blocking_send(StorageCmd::Load { mod_id, reply })
            .map_err(|e| failed(e.to_string()))?;
        let data = rx
            .blocking_recv()
            .map_err(|e| failed(e.to_string()))?
            .map_err(failed)?;
        let cache = Cache {
            data,
            ..Cache::default()
        };
        self.state.borrow_mut().storage.insert(id.to_owned(), cache);
        Ok(())
    }

    fn has_unsaved(&self) -> bool {
        let state = self.state.borrow();
        state.storage.values().any(|c| !c.dirty.is_empty())
    }

    /// Manda gravar o que mudou. Com a fila cheia, tenta de novo depois; `wait` = agora ou nunca.
    fn flush(&self, wait: bool) {
        let mut state = self.state.borrow_mut();
        for (id, cache) in &mut state.storage {
            if cache.dirty.is_empty() {
                continue;
            }
            let queue = &self.setup.storage;
            let slot = if wait {
                None
            } else {
                match queue.try_reserve() {
                    Ok(slot) => Some(slot),
                    Err(_) => return,
                }
            };
            let cmd = StorageCmd::Save {
                mod_id: id.clone(),
                changes: std::mem::take(&mut cache.dirty),
            };
            match slot {
                Some(slot) => slot.send(cmd),
                None => {
                    if queue.blocking_send(cmd).is_err() {
                        warn!(id, "dados do mod não gravados: o banco já foi encerrado");
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------------------
    // Pedidos dos scripts
    // -------------------------------------------------------------------------------------

    /// Responde a `host(op, args)` de `api.js`. O erro vira uma exceção no script.
    fn host(&self, m: &Rc<Running>, op: &str, args: &str) -> Result<String, String> {
        let a = Args(serde_json::from_str(args).map_err(|e| e.to_string())?);
        let done = Ok(String::new());
        match op {
            "error" => self.fault(m, a.get("text")?),
            "log" => self.log(m, a.get("level")?, a.get("text")?),
            "decide" => m.need(Permission::ChatFilter)?,
            "listen" => {
                let event: String = a.get("event")?;
                check_name(&event)?;
                {
                    let mut listening = m.listening.borrow_mut();
                    if !a.get::<bool>("on")? {
                        listening.remove(&event);
                    } else if listening.len() >= MAX_NAMES {
                        return Err(format!("o mod já ouve {MAX_NAMES} eventos"));
                    } else {
                        listening.insert(event);
                    }
                }
                self.update_chat_filter();
            }
            "command" => return self.register_command(m, &a),
            "timer" => {
                let mut timers = m.timers.borrow_mut();
                if timers.len() >= MAX_TIMERS {
                    return Err(format!("o mod já tem {MAX_TIMERS} timers"));
                }
                let ms = a.get::<f64>("ms")?.clamp(MIN_TIMER, MAX_TIMER);
                let wait = Duration::from_secs_f64(ms / 1000.0);
                let timer = Timer {
                    at: Instant::now() + wait,
                    every: a.get::<bool>("repeat")?.then_some(wait),
                };
                timers.insert(a.get("id")?, timer);
            }
            "clearTimer" => {
                m.timers.borrow_mut().remove(&a.get("id")?);
            }
            "emit" => self.emit(m, &a)?,
            "resolve" => {
                let path = manifest::resolve(&m.source.files, a.get("from")?, a.get("spec")?)?;
                return to_json(&path);
            }
            "file" => {
                let text = m.source.files.get(a.get::<&str>("path")?);
                return to_json(text.ok_or("o arquivo não existe")?);
            }
            "export" => {
                let name: String = a.get("name")?;
                check_name(&name)?;
                let mut exports = m.exports.borrow_mut();
                if exports.len() >= MAX_NAMES && !exports.contains_key(&name) {
                    return Err(format!("o mod já publica {MAX_NAMES} nomes"));
                }
                exports.insert(name, a.get("callable")?);
            }
            "import" => {
                return match self.running(a.get("mod")?) {
                    Some(other) => to_json(&*other.exports.borrow()),
                    None => done,
                };
            }
            "call" => return self.call_export(&a),
            "storage.get" | "storage.set" | "storage.delete" | "storage.keys" => {
                m.need(Permission::Storage)?;
                return self.storage_request(m.id(), op, &a);
            }
            _ => return self.world_request(m, op, &a),
        }
        done
    }

    fn update_chat_filter(&self) {
        let on = self.all().iter().any(|m| m.hears("chat"));
        self.setup.sink.set_chat_filter(on);
    }

    fn register_command(&self, m: &Running, a: &Args) -> Result<String, String> {
        m.need(Permission::Commands)?;
        let name = a.get::<&str>("name")?.to_lowercase();
        let valid = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
        if name.is_empty() || name.chars().count() > 32 || !name.chars().all(valid) {
            return Err(format!(
                "nome de comando inválido: \"{name}\" (letras, números, - e _, até 32)"
            ));
        }
        let rank = match a.get("permission")? {
            None => Rank::Player,
            Some("moderator") => Rank::Moderator,
            Some("admin") => Rank::Admin,
            Some(other) => {
                return Err(format!(
                    "permission \"{other}\" desconhecida: use \"moderator\" ou \"admin\""
                ));
            }
        };
        let mut state = self.state.borrow_mut();
        if let Some(other) = state.commands.get(&name).filter(|c| c.owner != m.id()) {
            return Err(format!(
                "o comando \"{name}\" já é do mod \"{}\"",
                other.owner
            ));
        }
        let mine = state.commands.values().filter(|c| c.owner == m.id());
        if mine.count() >= MAX_NAMES {
            return Err(format!("o mod já tem {MAX_NAMES} comandos"));
        }
        let help = one_line(a.get("help")?).chars().take(160).collect();
        let key = to_json(&name)?;
        state.commands.insert(
            name,
            Command {
                owner: m.id().to_owned(),
                help,
                rank,
            },
        );
        Ok(key)
    }

    fn emit(&self, m: &Running, a: &Args) -> Result<(), String> {
        let name: &str = a.get("name")?;
        check_name(name)?;
        let name = match m.manifest().format {
            Format::Native => format!("{}:{name}", m.id()),
            Format::Compat => format!("@{name}"),
        };
        let hops = self.hops.get() + 1;
        if hops > MAX_HOPS {
            return Err("eventos em cadeia demais: um mod responde ao outro sem parar?".into());
        }
        let mut state = self.state.borrow_mut();
        if state.queue.len() >= MAX_QUEUE {
            return Err("eventos demais na fila".into());
        }
        state.queue.push_back(Custom {
            name,
            args: a.get("json")?,
            hops,
        });
        Ok(())
    }

    /// Chama uma função publicada por outro mod, dentro do prazo de quem chamou.
    fn call_export(&self, a: &Args) -> Result<String, String> {
        let (id, name): (&str, &str) = (a.get("mod")?, a.get("name")?);
        let target = self
            .running(id)
            .ok_or_else(|| format!("o mod \"{id}\" não está ativo"))?;
        if target.busy.get() {
            return Err(format!(
                "chamada circular entre mods: \"{id}\" está esperando"
            ));
        }
        let depth = self.depth.get();
        if depth >= MAX_NESTED_CALLS {
            return Err("chamadas demais de um mod para outro".into());
        }
        self.depth.set(depth + 1);
        let payload = format!(
            "{{\"name\":{},\"args\":{}}}",
            Value::from(name),
            a.get::<&str>("json")?
        );
        let out = target.call("export", &payload);
        self.depth.set(depth);
        out.map_err(|f| format!("{id}: {}", explain(f, self.limit())))
    }

    fn storage_request(&self, id: &str, op: &str, a: &Args) -> Result<String, String> {
        let mut state = self.state.borrow_mut();
        let cache = state
            .storage
            .get_mut(id)
            .ok_or("o armazenamento não foi carregado")?;
        match op {
            "storage.get" => {
                let value = cache.data.get(a.get::<&str>("key")?);
                Ok(value.cloned().unwrap_or_default())
            }
            "storage.set" => {
                cache.set(a.get("key")?, a.get("json")?)?;
                Ok(String::new())
            }
            "storage.delete" => to_json(&cache.delete(a.get("key")?)),
            _ => {
                let prefix: &str = a.get("prefix")?;
                let keys: Vec<_> = cache
                    .data
                    .keys()
                    .filter(|k| k.starts_with(prefix))
                    .collect();
                to_json(&keys)
            }
        }
    }

    fn world_request(&self, m: &Running, op: &str, a: &Args) -> Result<String, String> {
        let (permission, action) = match op {
            "players" => (None, ModAction::Players),
            "player" => (None, ModAction::Player(a.get("player")?)),
            "inventory" => (None, ModAction::Inventory(a.get("player")?)),
            "time" => (None, ModAction::Time),
            "entity" => (None, ModAction::Entity(a.get("entity")?)),
            "message" => (
                Some(Permission::Chat),
                ModAction::Message {
                    player: a.get("player")?,
                    text: a.get("text")?,
                },
            ),
            "broadcast" => (
                Some(Permission::Chat),
                ModAction::Broadcast {
                    text: a.get("text")?,
                },
            ),
            "kick" => (
                Some(Permission::PlayersKick),
                ModAction::Kick {
                    player: a.get("player")?,
                    reason: a.get("reason")?,
                },
            ),
            "giveItem" => (
                Some(Permission::Items),
                ModAction::GiveItem {
                    player: a.get("player")?,
                    item: a.get("item")?,
                    quantity: a.get("quantity")?,
                    reason: a.get("reason")?,
                },
            ),
            "takeItem" => (
                Some(Permission::Items),
                ModAction::TakeItem {
                    player: a.get("player")?,
                    item: a.get("item")?,
                    quantity: a.get("quantity")?,
                },
            ),
            "addGold" => (
                Some(Permission::Items),
                ModAction::AddGold {
                    player: a.get("player")?,
                    amount: a.get("amount")?,
                    reason: a.get("reason")?,
                },
            ),
            "setTime" => (
                Some(Permission::World),
                ModAction::SetTime {
                    hour: a.get("hour")?,
                },
            ),
            "setWeather" => {
                let weather = a.get::<Weather>("weather").map_err(|e| {
                    format!("{e} (existem: clear, cloudy, rain, storm, fog e snow)")
                })?;
                (Some(Permission::World), ModAction::SetWeather { weather })
            }
            "spawnEntity" => (
                Some(Permission::Npcs),
                ModAction::SpawnEntity {
                    def: a.get("def")?,
                    position: a.get::<Vec3>("position")?,
                    yaw: a.get("yaw")?,
                    respawn: a.get("respawn")?,
                    owner: m.id().to_owned(),
                },
            ),
            "removeEntity" => (
                Some(Permission::Npcs),
                ModAction::RemoveEntity {
                    entity: a.get("entity")?,
                    owner: m.id().to_owned(),
                },
            ),
            "map.teleport" => (
                Some(Permission::Map),
                ModAction::Teleport {
                    player: a.get("player")?,
                    position: a.get::<Vec3>("position")?,
                    yaw: a.get("yaw")?,
                },
            ),
            "map.setDoor" => {
                let state = a
                    .get::<DoorState>("state")
                    .map_err(|e| format!("{e} (existem: open, closed e locked)"))?;
                (
                    Some(Permission::Map),
                    ModAction::SetDoor {
                        object: a.get("object")?,
                        state,
                    },
                )
            }
            "map.objects" => (None, ModAction::MapObjects),
            "map.zoneOf" => (None, ModAction::ZoneOf(a.get("player")?)),
            _ => return Err(format!("operação desconhecida: {op}")),
        };
        if let Some(permission) = permission {
            m.need(permission)?;
        }
        if !m.requests.take() {
            return Err("pedidos demais ao servidor em pouco tempo".into());
        }
        let reply = self.ask(action)?;
        match &reply {
            ModReply::Time { .. } => return Ok(time_json(&reply).to_string()),
            ModReply::Entity(Some(e)) if op == "spawnEntity" => self.remember(m, e.id),
            _ => {}
        }
        to_json(&reply)
    }

    /// Anota a entidade para removê-la junto com o mod.
    fn remember(&self, m: &Running, id: EntityId) {
        let mut mine = m.entities.borrow_mut();
        mine.push(id);
        // As derrotadas já saíram do mundo: de vez em quando, esquece delas.
        if mine.len() >= MAX_MOD_ENTITIES * 2 {
            mine.retain(|&id| {
                !matches!(self.ask(ModAction::Entity(id)), Ok(ModReply::Entity(None)))
            });
        }
    }

    /// Pede ao mundo. A espera (o mundo pode estar no meio de um tick) não gasta o prazo do mod.
    fn ask(&self, action: ModAction) -> Result<ModReply, String> {
        let start = Instant::now();
        let reply = self.setup.world.ask_blocking(action);
        let waited = start.elapsed().min(self.grace.get());
        self.grace.set(self.grace.get() - waited);
        self.deadline.extend(waited);
        reply
    }
}

fn explain(failure: Failure, limit: Duration) -> String {
    match failure {
        Failure::Timeout => format!(
            "interrompido: passou do limite de {} ms ([mods] time_limit_ms)",
            limit.as_millis()
        ),
        Failure::Error(e) => e,
    }
}

/// Hora do mundo como os scripts a recebem.
fn time_json(reply: &ModReply) -> Value {
    let ModReply::Time {
        hour,
        weather,
        day_length_secs,
        players,
    } = reply
    else {
        return Value::Null;
    };
    // Meio segundo a mais: 8:00 em ponto não pode virar 7:59 por arredondamento.
    let secs = (f64::from(*hour) * 3600.0 + 0.5) as u32 % 86_400;
    json!({
        "hour": secs / 3600,
        "minute": secs / 60 % 60,
        "second": secs % 60,
        "weather": weather,
        "dayLengthSecs": day_length_secs,
        "players": players,
    })
}
