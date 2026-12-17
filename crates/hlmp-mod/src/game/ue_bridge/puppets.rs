//! Bonecos de jogadores remotos (#9–#13) e de entidades do servidor (#25) no jogo.
//!
//! O estado "o que deveria existir" fica no [`PuppetRegistry`] puro (`sync::puppets`). Aqui
//! acumulamos as operações de um tick (criar, mover, trocar visual, destruir, efeitos) e as
//! enviamos **num único lote** para a game thread no fim do tick (`flush`). A game thread
//! devolve o resultado das criações por um canal.
//!
//! Regras de segurança:
//! - todo ponteiro de ator é conferido com `Engine::is_live` na game thread antes do uso;
//! - o lote respeita um orçamento de tempo (movimentos além dele ficam para o próximo tick);
//! - se a game thread não consumiu os lotes anteriores (tela de carregamento), movimentos
//!   são descartados em vez de acumular.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use hlmp_protocol::{EntityId, EntityInfo, EntityState, PlayerId, PlayerInfo, PlayerState, Vec3};
use tracing::{debug, info, warn};

use super::calls::{self, LookSpec};
use crate::game::{game_gender, game_house_id};
use crate::sync::anim::{
    NominalSpeeds, PuppetMotion, VelocityEstimator, entity_motion, movement_mode, player_motion,
};
use crate::sync::puppets::{PuppetRegistry, SpawnBudget};
use crate::ue::{Engine, ObjectPtr, hooks};

/// Tempo máximo do lote na game thread.
const GAME_THREAD_BUDGET: Duration = Duration::from_micros(1000);
/// Lotes ainda não executados a partir dos quais paramos de mandar movimentos.
const MAX_IN_FLIGHT: usize = 2;
/// Quanto esperar antes de procurar de novo uma classe que não estava carregada.
const CLASS_RETRY: Duration = Duration::from_secs(30);
/// Criações seguidas permitidas antes de o ritmo por segundo valer.
const SPAWN_BURST: u32 = 2;

/// Quem o boneco representa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum PuppetKey {
    Player(PlayerId),
    Entity(EntityId),
}

/// O que o boneco deveria ser (mudou ⇒ reaplicar).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Desired {
    Player { look: Option<LookSpec> },
    Entity { archetype: String, scale: f32 },
}

/// Pose atual (interpolada) e locomoção.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pose {
    pub position: Vec3,
    pub yaw: f32,
    pub motion: PuppetMotion,
}

/// Efeito visual de feitiço a disparar.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FxOp {
    pub assets: Vec<ObjectPtr>,
    pub caster: ObjectPtr,
    pub location: Vec3,
    pub yaw: f32,
}

#[derive(Debug, Clone)]
enum Op {
    Destroy {
        actor: ObjectPtr,
    },
    Look {
        key: PuppetKey,
        actor: ObjectPtr,
        look: LookSpec,
    },
    Spawn {
        key: PuppetKey,
        class: ObjectPtr,
        pose: Pose,
        scale: f32,
        look: Option<LookSpec>,
        collision: bool,
    },
    Move {
        key: PuppetKey,
        actor: ObjectPtr,
        pose: Pose,
    },
    Fx(FxOp),
}

impl Op {
    /// Ordem de execução no lote: destruir e criar antes de mover.
    fn priority(&self) -> u8 {
        match self {
            Op::Destroy { .. } => 0,
            Op::Look { .. } => 1,
            Op::Spawn { .. } => 2,
            Op::Fx(_) => 3,
            Op::Move { .. } => 4,
        }
    }
}

/// Resposta da game thread.
#[derive(Debug, Clone, Copy)]
enum Feedback {
    Spawned {
        key: PuppetKey,
        actor: Option<ObjectPtr>,
    },
    Lost {
        key: PuppetKey,
    },
}

#[derive(Debug, Clone, Copy)]
struct CachedClass {
    class: Option<ObjectPtr>,
    at: Instant,
}

/// Bonecos no jogo.
#[derive(Debug)]
pub(super) struct Puppets {
    engine: Arc<Engine>,
    registry: PuppetRegistry<PuppetKey, Desired>,
    budget: SpawnBudget,
    poses: HashMap<PuppetKey, Pose>,
    estimators: HashMap<EntityId, VelocityEstimator>,
    ops: Vec<Op>,
    feedback_tx: mpsc::Sender<Feedback>,
    feedback_rx: mpsc::Receiver<Feedback>,
    in_flight: Arc<AtomicUsize>,
    classes: HashMap<String, CachedClass>,
    speeds: NominalSpeeds,
    puppet_class: String,
    collision: bool,
    apply_house: bool,
}

impl Puppets {
    pub fn new(
        engine: Arc<Engine>,
        puppet_class: String,
        collision: bool,
        spawns_per_second: f32,
        apply_house: bool,
    ) -> Self {
        let (feedback_tx, feedback_rx) = mpsc::channel();
        Self {
            engine,
            registry: PuppetRegistry::default(),
            budget: SpawnBudget::new(SPAWN_BURST, spawns_per_second),
            poses: HashMap::new(),
            estimators: HashMap::new(),
            ops: Vec::new(),
            feedback_tx,
            feedback_rx,
            in_flight: Arc::new(AtomicUsize::new(0)),
            classes: HashMap::new(),
            speeds: NominalSpeeds::default(),
            puppet_class,
            collision,
            apply_house,
        }
    }

    /// `true` se `actor` é um dos nossos bonecos.
    pub fn is_puppet(&self, actor: ObjectPtr) -> bool {
        self.registry.key_of(actor as u64).is_some()
    }

    /// De quem é este ator (alvo de feitiço local).
    pub fn key_of(&self, actor: ObjectPtr) -> Option<PuppetKey> {
        self.registry.key_of(actor as u64)
    }

    pub fn actor(&self, key: PuppetKey) -> Option<ObjectPtr> {
        self.registry.actor(key).map(|a| a as ObjectPtr)
    }

    pub fn pose(&self, key: PuppetKey) -> Option<Pose> {
        self.poses.get(&key).copied()
    }

    // ----- jogadores -----

    pub fn player_joined(&mut self, info: &PlayerInfo) {
        let look = match (&info.look, game_gender(info.appearance.gender)) {
            (Some(look), Some(gender)) => Some(LookSpec {
                gender,
                look: look.clone(),
                house: if self.apply_house {
                    game_house_id(info.appearance.house)
                } else {
                    None
                },
            }),
            _ => None,
        };
        self.registry
            .want(PuppetKey::Player(info.player_id), Desired::Player { look });
    }

    pub fn player_left(&mut self, player_id: PlayerId) {
        self.forget(PuppetKey::Player(player_id));
    }

    pub fn apply_player(&mut self, player_id: PlayerId, state: &PlayerState, now: Instant) {
        let key = PuppetKey::Player(player_id);
        let pose = Pose {
            position: state.position,
            yaw: state.rotation.yaw,
            motion: player_motion(state, &self.speeds),
        };
        self.drive(key, pose, now);
    }

    // ----- entidades -----

    pub fn entity_spawned(&mut self, info: &EntityInfo) {
        let key = PuppetKey::Entity(info.entity);
        self.registry.want(
            key,
            Desired::Entity {
                archetype: info.archetype.clone(),
                scale: info.scale,
            },
        );
        self.poses.entry(key).or_insert(Pose {
            position: info.position,
            yaw: info.yaw,
            motion: PuppetMotion {
                velocity: Vec3::ZERO,
                movement_mode: movement_mode::WALKING,
            },
        });
    }

    pub fn entity_despawned(&mut self, entity: EntityId) {
        self.estimators.remove(&entity);
        self.forget(PuppetKey::Entity(entity));
    }

    pub fn apply_entity(&mut self, entity: EntityId, state: &EntityState, now: Instant) {
        let velocity = self
            .estimators
            .entry(entity)
            .or_default()
            .update(now, state.position);
        let pose = Pose {
            position: state.position,
            yaw: state.yaw,
            motion: entity_motion(state.action, velocity),
        };
        self.drive(PuppetKey::Entity(entity), pose, now);
    }

    // ----- ciclo de vida -----

    fn forget(&mut self, key: PuppetKey) {
        self.poses.remove(&key);
        if let Some(actor) = self.registry.forget(key) {
            self.ops.push(Op::Destroy {
                actor: actor as ObjectPtr,
            });
        }
    }

    /// Troca de mapa: os atores sumiram junto com o mundo.
    pub fn world_unloaded(&mut self) {
        self.registry.world_unloaded();
        self.ops.clear();
        // Classes de blueprint podem ter sido descarregadas.
        for name in self.classes.keys() {
            self.engine.evict_cached(name);
        }
        self.classes.clear();
    }

    /// Fim da sessão: destrói tudo agora.
    pub fn clear(&mut self, world_context: Option<ObjectPtr>) {
        self.ops.clear();
        for actor in self.registry.forget_all() {
            self.ops.push(Op::Destroy {
                actor: actor as ObjectPtr,
            });
        }
        self.poses.clear();
        self.estimators.clear();
        self.flush(world_context);
    }

    pub fn push_fx(&mut self, fx: FxOp) {
        self.ops.push(Op::Fx(fx));
    }

    /// Movimento/criação do boneco `key` com a pose nova.
    fn drive(&mut self, key: PuppetKey, pose: Pose, now: Instant) {
        self.poses.insert(key, pose);
        let Some(slot) = self.registry.get(key) else {
            return;
        };
        let desired = slot.desired.clone();
        if let Some(actor) = slot.actor {
            let actor = actor as ObjectPtr;
            if self.registry.take_dirty(key)
                && let Desired::Player { look: Some(look) } = desired
            {
                self.ops.push(Op::Look { key, actor, look });
            }
            self.ops.push(Op::Move { key, actor, pose });
            return;
        }
        if !self.registry.begin_spawn(key, now, &mut self.budget) {
            return;
        }
        let (class_name, scale, look) = match desired {
            Desired::Player { look } => (self.puppet_class.clone(), 1.0, look),
            Desired::Entity { archetype, scale } => (archetype, scale, None),
        };
        match self.resolve_class(&class_name, now) {
            Some(class) => self.ops.push(Op::Spawn {
                key,
                class,
                pose,
                scale,
                look,
                collision: self.collision,
            }),
            None => {
                debug!(?key, class = %class_name, "classe do boneco não carregada");
                self.registry.spawn_finished(key, None, now);
            }
        }
    }

    /// Classe pelo nome completo do dump (`BlueprintGeneratedClass P.C`) ou curto
    /// (`BP_Enemy_Character_C`). Varre o GObjects: só fora da game thread e com cache.
    fn resolve_class(&mut self, name: &str, now: Instant) -> Option<ObjectPtr> {
        if let Some(cached) = self.classes.get(name) {
            match cached.class {
                Some(c) if self.engine.is_live(c) => return Some(c),
                Some(_) => {
                    self.engine.evict_cached(name);
                }
                None if now.saturating_duration_since(cached.at) < CLASS_RETRY => return None,
                None => {}
            }
        }
        let class = if name.contains(' ') {
            self.engine.find_object(name)
        } else {
            self.engine.find_class_named(name)
        };
        self.classes
            .insert(name.to_owned(), CachedClass { class, at: now });
        if let Some(c) = class {
            info!(
                class = name,
                ptr = format_args!("0x{c:x}"),
                "classe de boneco localizada"
            );
        }
        class
    }

    /// Resultados da game thread.
    pub fn drain_feedback(&mut self, now: Instant) {
        while let Ok(feedback) = self.feedback_rx.try_recv() {
            match feedback {
                Feedback::Spawned { key, actor } => {
                    if let Some(orphan) =
                        self.registry
                            .spawn_finished(key, actor.map(|a| a as u64), now)
                    {
                        self.ops.push(Op::Destroy {
                            actor: orphan as ObjectPtr,
                        });
                    }
                    if actor.is_some() {
                        debug!(?key, "boneco criado");
                    }
                }
                Feedback::Lost { key } => {
                    debug!(?key, "boneco destruído pelo jogo; será recriado");
                    self.registry.actor_lost(key);
                }
            }
        }
    }

    /// Envia o lote do tick para a game thread.
    pub fn flush(&mut self, world_context: Option<ObjectPtr>) {
        if self.ops.is_empty() {
            return;
        }
        if !hooks::is_installed() {
            for op in std::mem::take(&mut self.ops) {
                if let Op::Spawn { key, .. } = op {
                    self.registry.cancel_spawn(key);
                }
            }
            return;
        }
        let mut ops = std::mem::take(&mut self.ops);
        if self.in_flight.load(Ordering::Acquire) >= MAX_IN_FLIGHT {
            // A game thread está parada (carregamento): descarta só o que se renova a cada
            // tick (movimentos e efeitos); criar/destruir/visual seguem na fila.
            ops.retain(|op| !matches!(op, Op::Move { .. } | Op::Fx(_)));
            if ops.is_empty() {
                return;
            }
        }
        ops.sort_by_key(Op::priority);
        let engine = Arc::clone(&self.engine);
        let tx = self.feedback_tx.clone();
        let in_flight = Arc::clone(&self.in_flight);
        in_flight.fetch_add(1, Ordering::AcqRel);
        hooks::run_on_game_thread(move || {
            execute(&engine, world_context, ops, &tx);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        });
    }
}

/// Executa o lote (game thread).
fn execute(
    engine: &Engine,
    world_context: Option<ObjectPtr>,
    ops: Vec<Op>,
    tx: &mpsc::Sender<Feedback>,
) {
    let start = Instant::now();
    let context = world_context.filter(|c| engine.is_live(*c));
    let mut skipped = 0usize;
    for op in ops {
        match op {
            Op::Destroy { actor } => {
                if engine.is_live(actor)
                    && let Err(e) = calls::destroy_now(engine, actor)
                {
                    debug!("destruir boneco: {e:#}");
                }
            }
            Op::Look { key, actor, look } => {
                if !engine.is_live(actor) {
                    let _ = tx.send(Feedback::Lost { key });
                } else if let Err(e) = calls::apply_look_now(engine, actor, &look) {
                    debug!(?key, "visual do boneco: {e:#}");
                }
            }
            Op::Spawn {
                key,
                class,
                pose,
                scale,
                look,
                collision,
            } => {
                let result = match context {
                    Some(ctx) if engine.is_live(class) => calls::spawn_now(
                        engine,
                        ctx,
                        class,
                        pose.position,
                        pose.yaw,
                        scale,
                        collision,
                    ),
                    Some(_) => Err(anyhow::anyhow!("classe do boneco não está mais viva")),
                    None => Err(anyhow::anyhow!("sem personagem local (contexto do mundo)")),
                };
                let actor = match result {
                    Ok(actor) => {
                        if let Some(look) = &look
                            && let Err(e) = calls::apply_look_now(engine, actor, look)
                        {
                            debug!(?key, "visual do boneco novo: {e:#}");
                        }
                        calls::apply_motion_now(engine, actor, pose.motion);
                        Some(actor)
                    }
                    Err(e) => {
                        warn!(?key, "boneco não criado: {e:#}");
                        None
                    }
                };
                let _ = tx.send(Feedback::Spawned { key, actor });
            }
            Op::Fx(fx) => {
                if !engine.is_live(fx.caster) {
                    continue;
                }
                for asset in fx.assets.iter().copied().filter(|a| engine.is_live(*a)) {
                    if let Err(e) = calls::spawn_fx_now(
                        engine,
                        asset,
                        fx.caster,
                        fx.caster,
                        fx.location,
                        fx.yaw,
                    ) {
                        debug!("efeito de feitiço: {e:#}");
                    }
                }
            }
            Op::Move { key, actor, pose } => {
                if start.elapsed() > GAME_THREAD_BUDGET {
                    skipped += 1;
                    continue;
                }
                if !engine.is_live(actor) {
                    let _ = tx.send(Feedback::Lost { key });
                    continue;
                }
                if let Err(e) = calls::set_pose_now(engine, actor, pose.position, pose.yaw, false) {
                    debug!(?key, "mover boneco: {e:#}");
                }
                calls::apply_motion_now(engine, actor, pose.motion);
            }
        }
    }
    if skipped > 0 {
        debug!(skipped, "movimentos adiados (orçamento da game thread)");
    }
}
