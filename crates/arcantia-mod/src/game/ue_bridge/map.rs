//! Objetos do mapa do servidor no jogo (v6) e varredura de atores nativos para a exportação.
//!
//! O que existe (ou deveria existir) fica no `ServerMap` puro (`sync::map`); aqui só:
//!
//! - **criar** atores pela classe curta (`archetype`, ex.: `BP_Door_Template_C`): a classe é
//!   procurada entre os objetos carregados (GObjects, fora da game thread, com cache) e, se não
//!   estiver carregada, pelo caminho do asset no registro de nomes do jogo, carregado na game
//!   thread (`KismetSystemLibrary.LoadClassAsset_Blocking`). O ator nasce com
//!   `BeginDeferredActorSpawnFromClass` + `FinishSpawningActor` (posição, rotação e **escala**),
//!   como os bonecos. Classe que não existe = resposta `None` (o HUD desenha um marcador) e um
//!   aviso no log uma vez por classe;
//! - **destruir** só atores criados por nós (registro [`OWNED`], conferido pelo nome interno do
//!   objeto). **Nunca** um ator nativo: isso já travou o carregamento da viagem rápida;
//! - **estado**: porta da classe `Phoenix.Door` usa `Door.SetState`/`Door.CloseDoor` do próprio
//!   jogo; qualquer porta liga/desliga a colisão (aberta = atravessável). Baú não tem função
//!   segura no dump (o abrir é evento de Blueprint): só a dica do HUD muda;
//! - **varredura** de exportação: atores vivos a até `raio` do jogador, com classe, nome e a
//!   transformação do `RootComponent` (lida com `read_checked`), numa thread à parte.
//!
//! Tudo que chama o jogo roda num lote por tick na game thread (`flush`), como os bonecos.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use arcantia_protocol::world_map::Transform;
use arcantia_protocol::{DoorState, MapObjectInfo, MapObjectKind, NativeObject, Rot3, Vec3};
use arcantia_sdk::types::{
    EAutoPossessAI, EDoorState, ESpawnActorCollisionHandlingMethod, FQuat, FRotator, FTransform,
    FVector,
};
use arcantia_sdk::{engine, phoenix};
use tracing::{debug, info, warn};

use super::calls::{self, cdo, fvector, object_name};
use crate::sync::map::{
    MapActor, MapSpawnRequest, MapSpawnResult, NativeCandidate, rotator_quat, safe_scale,
};
use crate::ue::memory::{read_checked, write};
use crate::ue::{Engine, ObjectPtr, RF_ARCHETYPE_OBJECT, hooks};

/// Quanto esperar antes de procurar de novo uma classe que não estava no jogo.
const CLASS_RETRY: Duration = Duration::from_secs(30);
/// Lotes ainda não executados a partir dos quais a fila espera (tela de carregamento).
const MAX_IN_FLIGHT: usize = 2;
/// Profundidade máxima ao subir a cadeia de anexos (ator filho → componente → dono).
const ATTACH_DEPTH: usize = 4;

/// De onde veio um ator criado pelo mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// Objeto do mapa do servidor.
    Server,
    /// Console de desenvolvimento (`map spawn`).
    Dev,
}

#[derive(Debug, Clone)]
pub(crate) struct Owned {
    /// Nome interno do objeto: se a memória for reaproveitada por outro ator, não é mais nosso.
    name: (u32, u32),
    /// Classe curta, para o `map list` do console de desenvolvimento.
    #[cfg_attr(not(feature = "dev-console"), allow(dead_code))]
    class: String,
    source: Source,
}

/// Atores criados pelo mod para o mapa (servidor e console). Global porque o console de
/// desenvolvimento roda à parte e as varreduras de população precisam proteger os dois.
static OWNED: Mutex<Option<HashMap<ObjectPtr, Owned>>> = Mutex::new(None);

fn with_owned<R>(f: impl FnOnce(&mut HashMap<ObjectPtr, Owned>) -> R) -> Option<R> {
    let mut guard = OWNED.lock().ok()?;
    Some(f(guard.get_or_insert_with(HashMap::new)))
}

/// O ator foi criado pelo mod para o mapa (e a memória ainda é dele).
pub(crate) fn is_ours(actor: ObjectPtr) -> bool {
    with_owned(|owned| {
        owned
            .get(&actor)
            .is_some_and(|o| object_name(actor) == Some(o.name))
    })
    .unwrap_or(false)
}

/// O ator é nosso ou está preso (como filho) a um ator nosso: os atores filhos de um baú ou de
/// uma armadura criada pelo mapa também não podem ser tratados pela população.
pub(crate) fn is_ours_or_attached(engine: &Engine, actor: ObjectPtr) -> bool {
    let mut current = actor;
    for _ in 0..ATTACH_DEPTH {
        if is_ours(current) {
            return true;
        }
        match attach_owner(engine, current) {
            Some(owner) if owner != current => current = owner,
            _ => return false,
        }
    }
    false
}

/// Ator dono do componente ao qual a raiz de `actor` está presa. Só leituras conferidas.
fn attach_owner(engine: &Engine, actor: ObjectPtr) -> Option<ObjectPtr> {
    let root = read_checked::<usize>(actor + engine::actor::offsets::ROOT_COMPONENT)
        .filter(|r| *r != 0)?;
    let parent = read_checked::<usize>(root + engine::scene_component::offsets::ATTACH_PARENT)
        .filter(|p| *p != 0)?;
    // SAFETY: `header` confere a leitura; o outer de um componente é o ator dono.
    let header = unsafe { engine.header(parent) }?;
    Some(header.outer_private as ObjectPtr).filter(|o| *o != 0)
}

/// Classe a criar: já carregada, ou o caminho (`/Game/...`) que a game thread carrega.
#[derive(Debug, Clone)]
enum ClassRef {
    Loaded(ObjectPtr),
    Path(String),
}

#[derive(Debug, Clone)]
struct CachedClass {
    class: Option<ClassRef>,
    at: Instant,
}

#[derive(Debug, Clone)]
enum Op {
    Spawn {
        ticket: u64,
        class: ClassRef,
        class_name: String,
        info: Box<MapObjectInfo>,
    },
    Destroy {
        actor: ObjectPtr,
        name: (u32, u32),
    },
    State {
        actor: ObjectPtr,
        kind: MapObjectKind,
    },
}

/// Classes da engine usadas na game thread, resolvidas antes (busca cara no GObjects).
#[derive(Debug, Clone, Copy, Default)]
struct KnownClasses {
    actor: ObjectPtr,
    pawn: ObjectPtr,
    door: ObjectPtr,
}

/// Resposta da game thread a uma criação.
#[derive(Debug, Clone)]
struct Spawned {
    ticket: u64,
    actor: Option<(ObjectPtr, (u32, u32), String)>,
}

type ScanResult = Vec<(ObjectPtr, NativeCandidate)>;

/// Atores do mapa no jogo e a varredura de exportação.
#[derive(Debug)]
pub(super) struct MapActors {
    engine: Arc<Engine>,
    classes: HashMap<String, CachedClass>,
    /// Classes que não existem no jogo (avisadas uma vez).
    warned: HashSet<String>,
    known: Option<KnownClasses>,
    ops: Vec<Op>,
    tx: mpsc::Sender<Spawned>,
    rx: mpsc::Receiver<Spawned>,
    /// Respostas prontas sem passar pela game thread (classe inexistente).
    immediate: Vec<MapSpawnResult>,
    in_flight: Arc<AtomicUsize>,
    scan: Option<mpsc::Receiver<ScanResult>>,
}

impl MapActors {
    pub fn new(engine: Arc<Engine>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            engine,
            classes: HashMap::new(),
            warned: HashSet::new(),
            known: None,
            ops: Vec::new(),
            tx,
            rx,
            immediate: Vec::new(),
            in_flight: Arc::new(AtomicUsize::new(0)),
            scan: None,
        }
    }

    /// Classes da engine (uma vez; buscas fora da game thread).
    fn known(&mut self) -> Option<KnownClasses> {
        if let Some(k) = self.known.filter(|k| self.engine.is_live(k.actor)) {
            return Some(k);
        }
        let known = KnownClasses {
            actor: self.engine.find_class(engine::actor::FULL_NAME)?,
            pawn: self.engine.find_class(engine::pawn::FULL_NAME).unwrap_or(0),
            door: self
                .engine
                .find_class(phoenix::door::FULL_NAME)
                .unwrap_or(0),
        };
        self.known = Some(known);
        Some(known)
    }

    /// Pedidos de criação (a classe é resolvida aqui, fora da game thread).
    pub fn spawn(&mut self, requests: &[MapSpawnRequest]) {
        let now = Instant::now();
        for request in requests {
            let Some(name) = request.info.kind.archetype() else {
                self.immediate.push(MapSpawnResult {
                    ticket: request.ticket,
                    actor: None,
                });
                continue;
            };
            match resolve_class(&self.engine, &mut self.classes, name, now) {
                Some(class) => self.ops.push(Op::Spawn {
                    ticket: request.ticket,
                    class,
                    class_name: name.to_owned(),
                    info: Box::new(request.info.clone()),
                }),
                None => {
                    if self.warned.insert(name.to_owned()) {
                        warn!(
                            class = name,
                            "classe do mapa não existe neste jogo: marcador no lugar"
                        );
                    }
                    self.immediate.push(MapSpawnResult {
                        ticket: request.ticket,
                        actor: None,
                    });
                }
            }
        }
    }

    /// Criações concluídas desde a última chamada.
    pub fn poll(&mut self) -> Vec<MapSpawnResult> {
        let mut out = std::mem::take(&mut self.immediate);
        while let Ok(spawned) = self.rx.try_recv() {
            let actor = spawned.actor.map(|(actor, name, class)| {
                with_owned(|owned| {
                    owned.insert(
                        actor,
                        Owned {
                            name,
                            class,
                            source: Source::Server,
                        },
                    )
                });
                MapActor(actor as u64)
            });
            out.push(MapSpawnResult {
                ticket: spawned.ticket,
                actor,
            });
        }
        out
    }

    /// Destrói um ator do mapa. Recusa qualquer ator que não tenha sido criado por nós.
    pub fn destroy(&mut self, actor: MapActor) {
        let ptr = actor.0 as ObjectPtr;
        let removed = with_owned(|owned| {
            let name = owned
                .get(&ptr)
                .filter(|o| o.source == Source::Server)
                .map(|o| o.name)?;
            owned.remove(&ptr);
            Some(name)
        })
        .flatten();
        match removed {
            Some(name) => self.ops.push(Op::Destroy { actor: ptr, name }),
            None => warn!(
                actor = format_args!("0x{ptr:x}"),
                "destruição recusada: o ator não foi criado pelo mapa"
            ),
        }
    }

    pub fn apply_state(&mut self, actor: MapActor, kind: &MapObjectKind) {
        let ptr = actor.0 as ObjectPtr;
        if is_ours(ptr) {
            self.ops.push(Op::State {
                actor: ptr,
                kind: kind.clone(),
            });
        }
    }

    /// Troca de mapa: os atores sumiram com o mundo (nada a destruir).
    pub fn world_unloaded(&mut self) {
        self.ops.clear();
        self.scan = None;
        self.known = None;
        with_owned(|owned| owned.retain(|_, o| o.source == Source::Dev));
        for name in self.classes.keys() {
            self.engine.evict_cached(name);
        }
        self.classes.clear();
    }

    /// Fim da sessão: destrói todos os atores do mapa agora.
    pub fn clear(&mut self, world_context: Option<ObjectPtr>) {
        self.ops.retain(|op| matches!(op, Op::Destroy { .. }));
        let all: Vec<(ObjectPtr, (u32, u32))> = with_owned(|owned| {
            let list = owned
                .iter()
                .filter(|(_, o)| o.source == Source::Server)
                .map(|(a, o)| (*a, o.name))
                .collect();
            owned.retain(|_, o| o.source == Source::Dev);
            list
        })
        .unwrap_or_default();
        self.ops.extend(
            all.into_iter()
                .map(|(actor, name)| Op::Destroy { actor, name }),
        );
        self.flush(world_context);
    }

    /// Envia o lote do tick para a game thread.
    pub fn flush(&mut self, world_context: Option<ObjectPtr>) {
        if self.ops.is_empty() {
            return;
        }
        if !hooks::is_installed() {
            // Sem a game thread nada é criado: o HUD mostra os marcadores.
            for op in std::mem::take(&mut self.ops) {
                if let Op::Spawn { ticket, .. } = op {
                    self.immediate.push(MapSpawnResult {
                        ticket,
                        actor: None,
                    });
                }
            }
            return;
        }
        if self.in_flight.load(Ordering::Acquire) >= MAX_IN_FLIGHT {
            return; // a game thread está parada (carregamento): tenta no próximo tick
        }
        let Some(known) = self.known() else {
            return;
        };
        let ops = std::mem::take(&mut self.ops);
        let engine = Arc::clone(&self.engine);
        let tx = self.tx.clone();
        let in_flight = Arc::clone(&self.in_flight);
        in_flight.fetch_add(1, Ordering::AcqRel);
        hooks::run_on_game_thread(move || {
            execute(&engine, world_context, known, ops, &tx);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        });
    }

    // ----- exportação -----

    /// Começa a varredura dos atores em volta de `origin`.
    pub fn begin_scan(&mut self, origin: Vec3, radius: f32) -> bool {
        let engine = Arc::clone(&self.engine);
        let (tx, rx) = mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new()
            .name("arcantia-mapa".into())
            .spawn(move || {
                let started = Instant::now();
                let found = scan_native(&engine, origin, radius);
                info!(
                    atores = found.len(),
                    raio = radius,
                    ms = started.elapsed().as_millis() as u64,
                    "varredura de objetos nativos"
                );
                let _ = tx.send(found);
            });
        if spawned.is_ok() {
            self.scan = Some(rx);
        }
        spawned.is_ok()
    }

    /// Resultado da varredura, com `ours` marcado por `is_ours` (bonecos, personagem local).
    pub fn poll_scan(
        &mut self,
        mut ours: impl FnMut(ObjectPtr) -> bool,
    ) -> Option<Vec<NativeCandidate>> {
        let rx = self.scan.as_ref()?;
        let found = match rx.try_recv() {
            Ok(found) => found,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.scan = None;
        Some(
            found
                .into_iter()
                .map(|(actor, mut candidate)| {
                    candidate.ours = ours(actor) || is_ours_or_attached(&self.engine, actor);
                    candidate
                })
                .collect(),
        )
    }
}

/// Classe pelo nome curto: entre as carregadas ou, se não estiver, pelo caminho do asset.
/// Varre o GObjects e os nomes do jogo: só fora da game thread e com cache.
fn resolve_class(
    engine: &Engine,
    cache: &mut HashMap<String, CachedClass>,
    name: &str,
    now: Instant,
) -> Option<ClassRef> {
    if let Some(cached) = cache.get(name) {
        match &cached.class {
            Some(ClassRef::Loaded(c)) if !engine.is_live(*c) => engine.evict_cached(name),
            Some(class) => return Some(class.clone()),
            None if now.saturating_duration_since(cached.at) < CLASS_RETRY => return None,
            None => {}
        }
    }
    let class = engine
        .find_class_named(name)
        .map(ClassRef::Loaded)
        .or_else(|| engine.names.blueprint_path(name).map(ClassRef::Path));
    debug!(class = name, resultado = ?class, "classe do mapa procurada");
    cache.insert(
        name.to_owned(),
        CachedClass {
            class: class.clone(),
            at: now,
        },
    );
    class
}

/// Executa o lote (game thread).
fn execute(
    engine: &Engine,
    world_context: Option<ObjectPtr>,
    known: KnownClasses,
    ops: Vec<Op>,
    tx: &mpsc::Sender<Spawned>,
) {
    let context = world_context.filter(|c| engine.is_live(*c));
    for op in ops {
        match op {
            Op::Destroy { actor, name } => {
                // Só se a memória ainda for do mesmo ator que criamos.
                if engine.is_live(actor)
                    && object_name(actor) == Some(name)
                    && let Err(e) = calls::destroy_now(engine, actor)
                {
                    debug!("destruir ator do mapa: {e:#}");
                }
            }
            Op::State { actor, kind } => {
                if engine.is_live(actor)
                    && let Err(e) = apply_state_now(engine, known, actor, &kind, true)
                {
                    debug!("estado do objeto do mapa: {e:#}");
                }
            }
            Op::Spawn {
                ticket,
                class,
                class_name,
                info,
            } => {
                let result = spawn_object_now(engine, context, known, class, &info);
                let actor = match result {
                    Ok(actor) => object_name(actor).map(|name| (actor, name, class_name)),
                    Err(e) => {
                        warn!(object = info.id, class = %class_name, "objeto do mapa não criado: {e:#}");
                        None
                    }
                };
                let _ = tx.send(Spawned { ticket, actor });
            }
        }
    }
}

/// Colisão com que o objeto nasce.
fn spawn_collision(kind: &MapObjectKind) -> bool {
    match kind {
        MapObjectKind::Prop { collision, .. } => *collision,
        MapObjectKind::Door { state, .. } => *state != DoorState::Open,
        MapObjectKind::Chest { .. } | MapObjectKind::Waypoint { .. } => true,
        MapObjectKind::Teleport { .. } | MapObjectKind::Label { .. } => false,
    }
}

fn spawn_object_now(
    engine: &Engine,
    context: Option<ObjectPtr>,
    known: KnownClasses,
    class: ClassRef,
    info: &MapObjectInfo,
) -> Result<ObjectPtr> {
    let Some(context) = context else {
        bail!("sem personagem local (contexto do mundo)");
    };
    let class = match class {
        ClassRef::Loaded(class) if engine.is_live(class) => class,
        ClassRef::Loaded(_) => bail!("a classe foi descarregada"),
        ClassRef::Path(path) => calls::load_class_now(engine, &path)?,
    };
    let actor = spawn_actor_now(
        engine,
        context,
        known,
        class,
        &info.transform,
        spawn_collision(&info.kind),
    )?;
    apply_state_now(engine, known, actor, &info.kind, false)?;
    Ok(actor)
}

fn ftransform(t: &Transform) -> FTransform {
    let [x, y, z, w] = rotator_quat(t.rotation.pitch, t.rotation.yaw, t.rotation.roll);
    let scale = safe_scale(t.scale);
    FTransform {
        rotation: FQuat { x, y, z, w },
        translation: fvector(t.position),
        _pad_0x1c: [0; 4],
        scale3_d: fvector(scale),
        _pad_0x2c: [0; 4],
    }
}

/// Cria um ator: `BeginDeferredActorSpawnFromClass` → (Pawn: sem IA) → `FinishSpawningActor`.
/// Recusa classes que não são `Actor`. Game thread.
fn spawn_actor_now(
    engine: &Engine,
    world_context: ObjectPtr,
    known: KnownClasses,
    class: ObjectPtr,
    t: &Transform,
    collision: bool,
) -> Result<ObjectPtr> {
    use engine::gameplay_statics::{FULL_NAME, functions};

    if !engine.class_is_child_of(class, known.actor) {
        bail!("a classe não é um ator (não pode ir para o mundo)");
    }
    let statics = cdo(engine, FULL_NAME)?;
    let spawn_transform = ftransform(t);
    let mut begin = engine.frame(&functions::BEGIN_DEFERRED_ACTOR_SPAWN_FROM_CLASS)?;
    begin.set("WorldContextObject", world_context)?;
    begin.set("ActorClass", class)?;
    begin.set("SpawnTransform", spawn_transform)?;
    begin.set::<u8>(
        "CollisionHandlingOverride",
        ESpawnActorCollisionHandlingMethod::AlwaysSpawn.0,
    )?;
    begin.set::<usize>("Owner", 0)?;
    // SAFETY: game thread; contexto e classe conferidos vivos pelo chamador.
    unsafe { engine.invoke(statics, &mut begin) };
    let actor: ObjectPtr = begin.get("ReturnValue")?;
    if actor == 0 {
        bail!("BeginDeferredActorSpawnFromClass devolveu nulo");
    }
    if known.pawn != 0 && engine.class_is_child_of(class, known.pawn) {
        // SAFETY: game thread; `actor` é um APawn recém-criado (o spawn ainda não terminou) e
        // os offsets vêm do SDK gerado (`Pawn.AutoPossessAI` u8, `Pawn.AIControllerClass`
        // ponteiro): o objeto do mapa não ganha cérebro próprio.
        unsafe {
            write::<u8>(
                actor + engine::pawn::offsets::AUTO_POSSESS_AI,
                EAutoPossessAI::Disabled.0,
            );
            write::<usize>(actor + engine::pawn::offsets::AI_CONTROLLER_CLASS, 0);
        }
    }
    let mut finish = engine.frame(&functions::FINISH_SPAWNING_ACTOR)?;
    finish.set("Actor", actor)?;
    finish.set("SpawnTransform", spawn_transform)?;
    // SAFETY: game thread; `actor` veio do Begin acima.
    unsafe { engine.invoke(statics, &mut finish) };
    let finished: ObjectPtr = finish.get("ReturnValue")?;
    if finished == 0 {
        bail!("FinishSpawningActor devolveu nulo");
    }
    calls::set_collision_now(engine, finished, collision)?;
    Ok(finished)
}

/// Estado do objeto no ator. Porta `Phoenix.Door`: aberta = `SetState(Open)`; fechada =
/// `CloseDoor` + `SetState(Locked)` sem o cadeado à mostra (só o servidor abre: a porta do
/// jogo se abriria sozinha ao encostar); trancada = idem, com o cadeado. Toda porta: aberta =
/// sem colisão. Game thread; ator vivo (conferido pelo chamador).
fn apply_state_now(
    engine: &Engine,
    known: KnownClasses,
    actor: ObjectPtr,
    kind: &MapObjectKind,
    effects: bool,
) -> Result<()> {
    use phoenix::door::functions;

    let MapObjectKind::Door { state, .. } = kind else {
        return Ok(());
    };
    let open = *state == DoorState::Open;
    // SAFETY: ator vivo; `known.door` é a UClass de `Phoenix.Door` (ou 0).
    if known.door != 0 && unsafe { engine.is_a(actor, known.door) } {
        if !open {
            let mut close = engine.frame(&functions::CLOSE_DOOR)?;
            close.set_bool("ForceClose", true)?;
            // SAFETY: game thread; `actor` é um ADoor vivo.
            unsafe { engine.invoke(actor, &mut close) };
        }
        let (door_state, lock_visible) = match state {
            DoorState::Open => (EDoorState::Open, false),
            DoorState::Closed => (EDoorState::Locked, false),
            DoorState::Locked => (EDoorState::Locked, true),
        };
        let mut set = engine.frame(&functions::SET_STATE)?;
        set.set::<u8>("DoorState", door_state.0)?;
        set.set_bool("LockVisible", lock_visible)?;
        set.set_bool("PlaySoundsAndEffects", effects)?;
        // SAFETY: game thread; `actor` é um ADoor vivo.
        unsafe { engine.invoke(actor, &mut set) };
    }
    calls::set_collision_now(engine, actor, !open)
}

// ----- varredura de exportação -----

/// Atores vivos a até `radius` cm de `origin` (posição da raiz; atores presos a outro ator
/// ficam de fora, porque a posição da raiz deles é relativa). Varre o GObjects: fora da game
/// thread.
fn scan_native(engine: &Engine, origin: Vec3, radius: f32) -> ScanResult {
    use engine::{actor, scene_component};

    let Some(actor_class) = engine.find_class(actor::FULL_NAME) else {
        return Vec::new();
    };
    let mut chains: HashMap<ObjectPtr, Vec<String>> = HashMap::new();
    engine
        .instances_of(actor_class)
        .into_iter()
        .filter_map(|a| {
            // SAFETY: cabeçalho lido com conferência.
            let header = unsafe { engine.header(a) }?;
            if header.object_flags & RF_ARCHETYPE_OBJECT != 0 || !engine.is_live(a) {
                return None;
            }
            let root =
                read_checked::<usize>(a + actor::offsets::ROOT_COMPONENT).filter(|r| *r != 0)?;
            if read_checked::<usize>(root + scene_component::offsets::ATTACH_PARENT)? != 0 {
                return None;
            }
            let p: FVector = read_checked(root + scene_component::offsets::RELATIVE_LOCATION)?;
            let position = Vec3::new(p.x, p.y, p.z);
            if position.distance(origin) > radius {
                return None;
            }
            let r: FRotator = read_checked(root + scene_component::offsets::RELATIVE_ROTATION)?;
            let s: FVector = read_checked(root + scene_component::offsets::RELATIVE_SCALE3_D)?;
            let class = header.class_private as ObjectPtr;
            let chain = chains
                .entry(class)
                .or_insert_with(|| engine.class_chain_names(class))
                .clone();
            // SAFETY: cabeçalho conferido acima.
            let name = unsafe { engine.name_of(a) }?;
            Some((
                a,
                NativeCandidate {
                    object: NativeObject {
                        class: chain.first()?.clone(),
                        name,
                        transform: Transform {
                            position,
                            rotation: Rot3::new(r.pitch, r.yaw, r.roll),
                            scale: Vec3::new(s.x, s.y, s.z),
                        },
                    },
                    chain,
                    ours: false,
                },
            ))
        })
        .collect()
}

// ----- console de desenvolvimento -----

/// Comandos `map ...`, `export <raio>` e `classes <regex>` do console (`ue::console`).
#[cfg(feature = "dev-console")]
pub(crate) mod dev {
    use std::fmt::Write as _;
    use std::time::Duration;

    use anyhow::{Context, Result, bail};
    use arcantia_protocol::world_map::Transform;
    use arcantia_protocol::{Rot3, Vec3};
    use arcantia_sdk::types::{FRotator, FVector};
    use arcantia_sdk::{engine, phoenix};

    use super::calls::{self, object_name};
    use super::{
        ClassRef, KnownClasses, Owned, Source, is_ours, scan_native, spawn_actor_now, with_owned,
    };
    use crate::sync::map::is_exportable;
    use crate::ue::memory::read_checked;
    use crate::ue::{Engine, ObjectPtr, RF_ARCHETYPE_OBJECT, hooks};

    /// Distância à frente do jogador onde `map spawn` põe o ator (cm).
    const AHEAD: f32 = 300.0;

    /// Personagem local: posição e yaw da raiz.
    fn player(engine: &Engine) -> Result<(ObjectPtr, Vec3, f32)> {
        use engine::{actor, scene_component};
        let class = engine
            .find_class(phoenix::biped_player::FULL_NAME)
            .context("classe Biped_Player")?;
        engine
            .instances_of(class)
            .into_iter()
            .filter(|p| engine.is_live(*p))
            .filter(|p| {
                // SAFETY: cabeçalho conferido.
                unsafe { engine.header(*p) }
                    .is_some_and(|h| h.object_flags & RF_ARCHETYPE_OBJECT == 0)
            })
            .find_map(|p| {
                let root = read_checked::<usize>(p + actor::offsets::ROOT_COMPONENT)
                    .filter(|r| *r != 0)?;
                let l: FVector = read_checked(root + scene_component::offsets::RELATIVE_LOCATION)?;
                let r: FRotator = read_checked(root + scene_component::offsets::RELATIVE_ROTATION)?;
                Some((p, Vec3::new(l.x, l.y, l.z), r.yaw))
            })
            .context("jogador não encontrado")
    }

    pub(crate) fn run(engine: &std::sync::Arc<Engine>, args: &[String]) -> Result<String> {
        let arg = |i: usize| args.get(i).map(String::as_str);
        match (arg(0), arg(1)) {
            (Some("map"), Some("spawn")) => spawn(
                engine,
                arg(2).context("classe")?,
                arg(3).map(str::parse::<f32>).transpose()?.unwrap_or(1.0),
            ),
            (Some("map"), Some("list")) => Ok(list()),
            (Some("map"), Some("clear")) => clear(engine),
            (Some("export"), _) => export(engine, arg(1).unwrap_or("3000").parse()?),
            (Some("classes"), Some(pattern)) => classes(engine, pattern),
            _ => bail!(
                "use: map spawn <classe> [escala] | map list | map clear | export <raio> | classes <regex>"
            ),
        }
    }

    fn spawn(engine: &std::sync::Arc<Engine>, class_name: &str, scale: f32) -> Result<String> {
        if !arcantia_protocol::validate::class_name(class_name) {
            bail!("nome de classe inválido (só letras, números e _)");
        }
        let (player, position, yaw) = player(engine)?;
        let rad = yaw.to_radians();
        let at = Vec3::new(
            position.x + AHEAD * rad.cos(),
            position.y + AHEAD * rad.sin(),
            position.z,
        );
        let class = engine
            .find_class_named(class_name)
            .map(ClassRef::Loaded)
            .or_else(|| engine.names.blueprint_path(class_name).map(ClassRef::Path))
            .with_context(|| format!("{class_name} não existe neste jogo"))?;
        let known = KnownClasses {
            actor: engine
                .find_class(engine::actor::FULL_NAME)
                .context("classe Actor")?,
            pawn: engine.find_class(engine::pawn::FULL_NAME).unwrap_or(0),
            door: engine.find_class(phoenix::door::FULL_NAME).unwrap_or(0),
        };
        let transform = Transform {
            position: at,
            rotation: Rot3::new(0.0, yaw + 180.0, 0.0),
            scale: Vec3::new(scale, scale, scale),
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let e = std::sync::Arc::clone(engine);
        hooks::run_on_game_thread(move || {
            let result = (|| {
                let class = match class {
                    ClassRef::Loaded(c) => c,
                    ClassRef::Path(path) => calls::load_class_now(&e, &path)?,
                };
                spawn_actor_now(&e, player, known, class, &transform, true)
            })();
            let _ = tx.send(result);
        });
        let actor = rx
            .recv_timeout(Duration::from_secs(60))
            .context("a game thread não respondeu")??;
        let name = object_name(actor).context("ator sem nome")?;
        with_owned(|owned| {
            owned.insert(
                actor,
                Owned {
                    name,
                    class: class_name.to_owned(),
                    source: Source::Dev,
                },
            )
        });
        Ok(format!(
            "{actor:x} {class_name} em ({:.0} {:.0} {:.0}), escala {scale}",
            at.x, at.y, at.z
        ))
    }

    fn list() -> String {
        // Copia e solta a trava antes de `is_ours`, que pega a mesma trava (o `Mutex` não é
        // reentrante: chamar com ela presa travava o console e, com ele, o runtime inteiro).
        let entries: Vec<(ObjectPtr, String, Source)> = with_owned(|owned| {
            owned
                .iter()
                .map(|(actor, o)| (*actor, o.class.clone(), o.source))
                .collect()
        })
        .unwrap_or_default();
        let mut out = String::new();
        for (actor, class, source) in entries {
            let _ = writeln!(out, "{actor:x} {class} {source:?} vivo={}", is_ours(actor));
        }
        if out.is_empty() {
            out.push_str("nenhum ator do mapa");
        }
        out
    }

    /// Destrói os atores criados pelo console (os do servidor são do servidor).
    fn clear(engine: &std::sync::Arc<Engine>) -> Result<String> {
        let mine: Vec<(ObjectPtr, (u32, u32))> = with_owned(|owned| {
            let list = owned
                .iter()
                .filter(|(_, o)| o.source == Source::Dev)
                .map(|(a, o)| (*a, o.name))
                .collect();
            owned.retain(|_, o| o.source != Source::Dev);
            list
        })
        .unwrap_or_default();
        let count = mine.len();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let e = std::sync::Arc::clone(engine);
        hooks::run_on_game_thread(move || {
            for (actor, name) in mine {
                if e.is_live(actor) && object_name(actor) == Some(name) {
                    let _ = calls::destroy_now(&e, actor);
                }
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(30))
            .context("a game thread não respondeu")?;
        Ok(format!("{count} atores do console destruídos"))
    }

    fn export(engine: &Engine, radius: f32) -> Result<String> {
        let (player, origin, _) = player(engine)?;
        let mut found: Vec<_> = scan_native(engine, origin, radius)
            .into_iter()
            .map(|(actor, mut c)| {
                c.ours = actor == player || super::is_ours_or_attached(engine, actor);
                c
            })
            .filter(is_exportable)
            .map(|c| c.object)
            .collect();
        found.sort_by(|a, b| {
            a.transform
                .position
                .distance(origin)
                .total_cmp(&b.transform.position.distance(origin))
        });
        let mut out = format!(
            "{} objetos seriam enviados (raio {radius}; bonecos do mod não são vistos daqui)\n",
            found.len()
        );
        for o in found.iter().take(300) {
            let t = &o.transform;
            let _ = writeln!(
                out,
                "{} {} ({:.0} {:.0} {:.0}) rot ({:.0} {:.0} {:.0}) escala ({:.2} {:.2} {:.2})",
                o.class,
                o.name,
                t.position.x,
                t.position.y,
                t.position.z,
                t.rotation.pitch,
                t.rotation.yaw,
                t.rotation.roll,
                t.scale.x,
                t.scale.y,
                t.scale.z
            );
        }
        Ok(out)
    }

    /// Classes carregadas (UClass e classes de Blueprint) cujo nome casa com a expressão.
    fn classes(engine: &Engine, pattern: &str) -> Result<String> {
        let re = regex::Regex::new(pattern).context("expressão regular inválida")?;
        let mut out = String::new();
        let mut n = 0;
        for i in 0..engine.objects.len() {
            // SAFETY: objetos do próprio GObjects; leituras de cabeçalho conferidas.
            let Some((name, kind)) = (unsafe {
                engine.objects.get(i).and_then(|o| {
                    let kind = engine.name_of(engine.header(o)?.class_private as ObjectPtr)?;
                    Some((engine.name_of(o)?, kind))
                })
            }) else {
                continue;
            };
            if kind.ends_with("Class") && re.is_match(&name) {
                let _ = writeln!(out, "{name} ({kind})");
                n += 1;
                if n >= 300 {
                    out.push_str("... (limite de 300)\n");
                    break;
                }
            }
        }
        if n == 0 {
            out.push_str("nenhuma classe carregada casa (classes não carregadas: `names`)");
        }
        Ok(out)
    }
}
