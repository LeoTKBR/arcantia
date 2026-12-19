//! Bonecos de jogadores remotos e de entidades do servidor no jogo.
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

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use arcantia_protocol::{
    EntityId, EntityInfo, EntityState, PlayerId, PlayerInfo, PlayerState, Vec3,
};
use tracing::{debug, info, warn};

use super::calls::{self, Clips, Dress, LookSpec};
use crate::game::game_gender;
use crate::sync::anim::{
    Clip, NominalSpeeds, PuppetMotion, VelocityEstimator, entity_motion, player_motion,
};
use crate::sync::clips;
use crate::sync::puppets::{PuppetRegistry, SpawnBudget};
use crate::ue::{Engine, ObjectPtr, hooks};

/// Tempo máximo do lote na game thread.
const GAME_THREAD_BUDGET: Duration = Duration::from_micros(1000);
/// Lotes ainda não executados a partir dos quais paramos de mandar movimentos.
const MAX_IN_FLIGHT: usize = 2;
/// Quanto esperar antes de procurar de novo uma classe que não estava carregada.
const CLASS_RETRY: Duration = Duration::from_secs(30);
/// Um boneco parado é reposicionado só de tempos em tempos (o jogo pode escondê-lo).
const REFRESH: Duration = Duration::from_secs(1);
/// Quanto o corpo de quem caiu fica no chão (o jogo só retira o das criaturas).
const BODY_TIME: Duration = Duration::from_secs(8);
/// Duração do golpe na tela.
const ATTACK_TIME: Duration = Duration::from_millis(1200);
/// Esperas entre as buscas das animações de uma espécie: o jogo as carrega aos poucos.
const CLIP_SCANS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];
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
    Player { dress: Dress },
    Entity { archetype: String, scale: f32 },
}

/// Pose atual (interpolada) e locomoção.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pose {
    pub position: Vec3,
    pub yaw: f32,
    pub motion: PuppetMotion,
}

impl Pose {
    /// Mexer o boneco de `self` para `next` não mudaria nada visível.
    fn same_as(&self, next: &Self) -> bool {
        let (a, b) = (&self.motion, &next.motion);
        self.position.distance(next.position) < 0.5
            && (self.yaw - next.yaw).abs() < 0.5
            && a.clip == b.clip
            && a.movement_mode == b.movement_mode
            && (a.rate - b.rate).abs() < 0.05
            && a.velocity.distance(b.velocity) < 5.0
    }
}

/// Efeito visual de feitiço a disparar.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FxOp {
    pub assets: Vec<ObjectPtr>,
    pub caster: ObjectPtr,
    pub location: Vec3,
    pub yaw: f32,
}

/// Classe do boneco: já carregada, ou um caminho (`/Game/...`) que a game thread carrega.
#[derive(Debug, Clone)]
enum ClassRef {
    Loaded(ObjectPtr),
    Path(String),
}

#[derive(Debug, Clone)]
enum Op {
    Destroy {
        actor: ObjectPtr,
    },
    /// Derrotado: o jogo toca a morte e retira o corpo.
    Kill {
        actor: ObjectPtr,
        ragdoll: bool,
    },
    /// Vida (0 a 1 do máximo) na barra do jogo.
    Health {
        actor: ObjectPtr,
        fraction: f32,
    },
    Look {
        key: PuppetKey,
        actor: ObjectPtr,
        dress: Dress,
    },
    Spawn {
        key: PuppetKey,
        class: ClassRef,
        pose: Pose,
        scale: f32,
        dress: Dress,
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
            Op::Destroy { .. } | Op::Kill { .. } => 0,
            Op::Look { .. } | Op::Health { .. } => 1,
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
    /// O movimento não coube no orçamento do tick.
    Skipped {
        key: PuppetKey,
    },
}

/// Corpo no chão, esperando a retirada.
#[derive(Debug, Clone, Copy)]
struct Body {
    actor: ObjectPtr,
    /// Nome do ator: o jogo pode já ter retirado o corpo e reusado a memória.
    name: (u32, u32),
    until: Instant,
}

/// Busca das animações de um esqueleto.
#[derive(Debug, Clone, Copy)]
struct ClipScan {
    tries: usize,
    next: Instant,
}

#[derive(Debug, Clone)]
struct CachedClass {
    class: Option<ClassRef>,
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
    /// Vida (0 a 1) dos bonecos que não estão inteiros.
    health: HashMap<PuppetKey, f32>,
    /// Derrotados: ficam sem boneco até reaparecerem.
    defeated: HashSet<PuppetKey>,
    /// Última pose enviada ao jogo.
    sent: HashMap<PuppetKey, (Pose, Instant)>,
    /// Rodízio de quem se move primeiro, para o orçamento não deixar sempre os mesmos de fora.
    turn: usize,
    ops: Vec<Op>,
    feedback_tx: mpsc::Sender<Feedback>,
    feedback_rx: mpsc::Receiver<Feedback>,
    in_flight: Arc<AtomicUsize>,
    classes: HashMap<String, CachedClass>,
    speeds: NominalSpeeds,
    clips: Arc<Clips>,
    human_clips: bool,
    clip_scans: HashMap<ObjectPtr, ClipScan>,
    /// Golpes em andamento: até quando.
    attacks: HashMap<PuppetKey, Instant>,
    bodies: Vec<Body>,
    puppet_class: String,
    collision: bool,
}

impl Puppets {
    pub fn new(
        engine: Arc<Engine>,
        puppet_class: String,
        collision: bool,
        spawns_per_second: f32,
    ) -> Self {
        let (feedback_tx, feedback_rx) = mpsc::channel();
        Self {
            engine,
            registry: PuppetRegistry::default(),
            budget: SpawnBudget::new(SPAWN_BURST, spawns_per_second),
            poses: HashMap::new(),
            estimators: HashMap::new(),
            health: HashMap::new(),
            defeated: HashSet::new(),
            sent: HashMap::new(),
            turn: 0,
            ops: Vec::new(),
            feedback_tx,
            feedback_rx,
            in_flight: Arc::new(AtomicUsize::new(0)),
            classes: HashMap::new(),
            speeds: NominalSpeeds::default(),
            clips: Arc::default(),
            human_clips: false,
            clip_scans: HashMap::new(),
            attacks: HashMap::new(),
            bodies: Vec::new(),
            puppet_class,
            collision,
        }
    }

    /// De quem é este ator (alvo de feitiço local).
    pub fn key_of(&self, actor: ObjectPtr) -> Option<PuppetKey> {
        self.registry.key_of(actor as u64)
    }

    /// O ator é um boneco do mod (vivo ou corpo esperando a retirada).
    pub fn owns(&self, actor: ObjectPtr) -> bool {
        self.key_of(actor).is_some() || self.bodies.iter().any(|b| b.actor == actor)
    }

    pub fn actor(&self, key: PuppetKey) -> Option<ObjectPtr> {
        self.registry.actor(key).map(|a| a as ObjectPtr)
    }

    pub fn pose(&self, key: PuppetKey) -> Option<Pose> {
        self.poses.get(&key).copied()
    }

    // ----- jogadores -----

    pub fn player_joined(&mut self, info: &PlayerInfo) {
        let gender = game_gender(info.appearance.gender);
        let dress = match (&info.look, gender) {
            (Some(look), Some(gender)) => Dress::Look(LookSpec {
                gender,
                look: look.clone(),
            }),
            // Sem visual salvo (jogador simulado): um corpo pronto do jogo, para não ficar invisível.
            _ => Dress::Character(calls::default_body(gender).to_owned()),
        };
        self.registry
            .want(PuppetKey::Player(info.player_id), Desired::Player { dress });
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
            motion: PuppetMotion::STILL,
        });
        // Entrou na área já ferida ou derrotada.
        let vitals = info.vitals;
        if vitals.max_health > 0.0 {
            self.set_health(key, (vitals.health / vitals.max_health).clamp(0.0, 1.0));
        }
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

    // ----- vida -----

    /// Vida do servidor: zero derruba o boneco; acima de zero depois disso, ele volta.
    pub fn set_health(&mut self, key: PuppetKey, fraction: f32) {
        if self.registry.get(key).is_none() {
            return;
        }
        if fraction <= 0.0 {
            self.health.remove(&key);
            if self.defeated.insert(key)
                && let Some(actor) = self.registry.actor(key)
            {
                self.drop_body(key, actor as ObjectPtr);
            }
            return;
        }
        self.defeated.remove(&key);
        if fraction < 1.0 {
            self.health.insert(key, fraction);
        } else {
            self.health.remove(&key);
        }
        if let Some(actor) = self.registry.actor(key) {
            self.ops.push(Op::Health {
                actor: actor as ObjectPtr,
                fraction,
            });
        }
    }

    /// O boneco atacou ou lançou um feitiço.
    pub fn attack(&mut self, key: PuppetKey, now: Instant) {
        if self.registry.get(key).is_some() {
            self.attacks.insert(key, now + ATTACK_TIME);
        }
    }

    /// O corpo cai e fica um tempo no chão; reaparecer cria outro boneco.
    fn drop_body(&mut self, key: PuppetKey, actor: ObjectPtr) {
        // Só o esqueleto humano tem corrida rápida própria.
        let ragdoll = calls::skeleton_of(actor)
            .is_some_and(|skeleton| self.clips.contains_key(&(skeleton, Clip::Sprint)));
        self.ops.push(Op::Kill { actor, ragdoll });
        if let Some(name) = calls::object_name(actor) {
            self.bodies.push(Body {
                actor,
                name,
                until: Instant::now() + BODY_TIME,
            });
        }
        self.sent.remove(&key);
        self.registry.actor_lost(key);
    }

    // ----- ciclo de vida -----

    fn forget(&mut self, key: PuppetKey) {
        self.poses.remove(&key);
        self.health.remove(&key);
        self.defeated.remove(&key);
        self.sent.remove(&key);
        self.attacks.remove(&key);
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
        self.sent.clear();
        self.clips = Arc::default();
        self.human_clips = false;
        self.clip_scans.clear();
        self.bodies.clear();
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
        self.health.clear();
        self.defeated.clear();
        self.sent.clear();
        self.attacks.clear();
        self.remove_bodies(|_| true);
        self.flush(world_context);
    }

    pub fn push_fx(&mut self, fx: FxOp) {
        self.ops.push(Op::Fx(fx));
    }

    /// Movimento/criação do boneco `key` com a pose nova.
    fn drive(&mut self, key: PuppetKey, mut pose: Pose, now: Instant) {
        if self.attacks.get(&key).is_some_and(|until| now < *until) {
            pose.motion.clip = Clip::Cast;
            pose.motion.rate = 1.0;
        }
        self.poses.insert(key, pose);
        if self.defeated.contains(&key) {
            return;
        }
        let Some(slot) = self.registry.get(key) else {
            return;
        };
        let desired = slot.desired.clone();
        if let Some(actor) = slot.actor {
            let actor = actor as ObjectPtr;
            if self.registry.take_dirty(key)
                && let Desired::Player { dress } = desired
            {
                self.ops.push(Op::Look { key, actor, dress });
            }
            if matches!(key, PuppetKey::Entity(_)) {
                self.scan_creature_clips(actor, now);
            }
            let settled = self.sent.get(&key).is_some_and(|(last, at)| {
                last.same_as(&pose) && now.saturating_duration_since(*at) < REFRESH
            });
            if !settled {
                self.sent.insert(key, (pose, now));
                self.ops.push(Op::Move { key, actor, pose });
            }
            return;
        }
        if !self.registry.begin_spawn(key, now, &mut self.budget) {
            return;
        }
        self.resolve_clips();
        let (class_name, scale, dress) = match desired {
            Desired::Player { dress } => (self.puppet_class.clone(), 1.0, dress),
            Desired::Entity { archetype, scale } => {
                let (class, character) = split_archetype(&archetype);
                let dress = character.map_or(Dress::AsIs, |c| Dress::Character(c.to_owned()));
                (class.to_owned(), scale, dress)
            }
        };
        let class = if class_name.starts_with('/') {
            Some(ClassRef::Path(class_name.clone()))
        } else {
            self.resolve_class(&class_name, now)
        };
        match class {
            Some(class) => self.ops.push(Op::Spawn {
                key,
                class,
                pose,
                scale,
                dress,
                collision: self.collision,
            }),
            None => {
                debug!(?key, class = %class_name, "classe do boneco não carregada");
                self.registry.spawn_finished(key, None, now);
            }
        }
    }

    /// Localiza as animações uma vez por mapa (varre o GObjects, fora da game thread).
    fn resolve_clips(&mut self) {
        if self.human_clips {
            return;
        }
        let found: Clips = Clip::ALL
            .into_iter()
            .filter_map(|clip| {
                let asset = clip.asset();
                let name = format!("AnimSequence {asset}.{asset}");
                let found = self.engine.find_object(&name);
                if found.is_none() {
                    warn!(asset, "animação não encontrada no jogo");
                }
                found.and_then(|a| Some(((calls::clip_skeleton(a)?, clip), a)))
            })
            .collect();
        info!(encontradas = found.len(), "animações dos bonecos");
        self.human_clips = !found.is_empty();
        Arc::make_mut(&mut self.clips).extend(found);
    }

    /// Procura, entre as animações carregadas, as que servem no modelo da criatura. Uma vez por
    /// espécie, repetindo enquanto faltar alguma (varre o GObjects, fora da game thread).
    fn scan_creature_clips(&mut self, actor: ObjectPtr, now: Instant) {
        let Some(skeleton) = calls::skeleton_of(actor) else {
            return; // modelo ainda carregando
        };
        let scan = self.clip_scans.entry(skeleton).or_insert(ClipScan {
            tries: 0,
            next: now + CLIP_SCANS[0],
        });
        if scan.tries >= CLIP_SCANS.len() || now < scan.next {
            return;
        }
        scan.tries += 1;
        if let Some(wait) = CLIP_SCANS.get(scan.tries) {
            scan.next = now + *wait;
        }
        let complete = [Clip::Idle, Clip::Walk, Clip::Cast]
            .iter()
            .all(|c| self.clips.contains_key(&(skeleton, *c)));
        let class = self
            .engine
            .find_class(arcantia_sdk::engine::anim_sequence::FULL_NAME);
        let (false, Some(class)) = (complete, class) else {
            return;
        };
        let (assets, names): (Vec<ObjectPtr>, Vec<String>) = self
            .engine
            .instances_of(class)
            .into_iter()
            .filter(|a| calls::clip_skeleton(*a) == Some(skeleton))
            // SAFETY: o objeto acabou de sair do GObjects; `name_of` só lê o cabeçalho.
            .filter_map(|a| Some((a, unsafe { self.engine.name_of(a) }?)))
            .unzip();
        let chosen = clips::choose(&names);
        info!(
            carregadas = names.len(),
            escolhidas = ?chosen.iter().map(|(_, i)| names[*i].as_str()).collect::<Vec<_>>(),
            demora_ms = now.elapsed().as_millis() as u64,
            "animações da criatura"
        );
        Arc::make_mut(&mut self.clips)
            .extend(chosen.into_iter().map(|(c, i)| ((skeleton, c), assets[i])));
        self.sent.clear();
    }

    /// Classe pelo nome completo do dump (`BlueprintGeneratedClass P.C`) ou curto
    /// (`BP_Troll_Forest_C`). Classe ainda não carregada vira caminho, e a game thread a carrega.
    /// Varre o GObjects e os nomes do jogo: só fora da game thread e com cache.
    fn resolve_class(&mut self, name: &str, now: Instant) -> Option<ClassRef> {
        if let Some(cached) = self.classes.get(name) {
            match &cached.class {
                Some(ClassRef::Loaded(c)) if !self.engine.is_live(*c) => {
                    self.engine.evict_cached(name);
                }
                Some(class) => return Some(class.clone()),
                None if now.saturating_duration_since(cached.at) < CLASS_RETRY => return None,
                None => {}
            }
        }
        let class = if name.contains(' ') {
            self.engine.find_object(name).map(ClassRef::Loaded)
        } else {
            self.engine
                .find_class_named(name)
                .map(ClassRef::Loaded)
                .or_else(|| self.engine.names.blueprint_path(name).map(ClassRef::Path))
        };
        info!(class = name, resultado = ?class, "classe de boneco procurada");
        self.classes.insert(
            name.to_owned(),
            CachedClass {
                class: class.clone(),
                at: now,
            },
        );
        class
    }

    fn remove_bodies(&mut self, done: impl Fn(&Body) -> bool) {
        for body in self.bodies.extract_if(.., |b| done(b)) {
            if calls::object_name(body.actor) == Some(body.name) {
                self.ops.push(Op::Destroy { actor: body.actor });
            }
        }
    }

    /// Resultados da game thread.
    pub fn drain_feedback(&mut self, now: Instant) {
        self.remove_bodies(|body| now >= body.until);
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
                    let Some(actor) = self.registry.actor(key).map(|a| a as ObjectPtr) else {
                        continue;
                    };
                    debug!(?key, "boneco criado");
                    if self.defeated.contains(&key) {
                        self.drop_body(key, actor); // caiu enquanto era criado
                    } else if let Some(&fraction) = self.health.get(&key) {
                        self.ops.push(Op::Health { actor, fraction });
                    }
                }
                Feedback::Lost { key } => {
                    debug!(?key, "boneco destruído pelo jogo; será recriado");
                    self.sent.remove(&key);
                    self.registry.actor_lost(key);
                }
                Feedback::Skipped { key } => {
                    self.sent.remove(&key);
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
            self.sent.clear();
            if ops.is_empty() {
                return;
            }
        }
        ops.sort_by_key(Op::priority);
        let moves = ops.partition_point(|op| !matches!(op, Op::Move { .. }));
        if let Some(moves) = ops.get_mut(moves..).filter(|m| !m.is_empty()) {
            self.turn = self.turn.wrapping_add(1);
            moves.rotate_left(self.turn % moves.len());
        }
        let engine = Arc::clone(&self.engine);
        let tx = self.feedback_tx.clone();
        let in_flight = Arc::clone(&self.in_flight);
        let clips = Arc::clone(&self.clips);
        in_flight.fetch_add(1, Ordering::AcqRel);
        hooks::run_on_game_thread(move || {
            execute(&engine, world_context, ops, &clips, &tx);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        });
    }
}

/// `Classe` ou `Classe:Personagem` (o personagem veste a classe).
fn split_archetype(text: &str) -> (&str, Option<&str>) {
    match text.split_once(':') {
        Some((class, character)) => (class, Some(character)),
        None => (text, None),
    }
}

/// Executa o lote (game thread).
fn execute(
    engine: &Engine,
    world_context: Option<ObjectPtr>,
    ops: Vec<Op>,
    clips: &Clips,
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
            Op::Kill { actor, ragdoll } => {
                if engine.is_live(actor)
                    && let Err(e) = calls::kill_now(engine, actor, ragdoll)
                {
                    debug!("derrubar boneco: {e:#}");
                }
            }
            Op::Health { actor, fraction } => {
                if engine.is_live(actor)
                    && let Err(e) = calls::set_health_now(engine, actor, fraction)
                {
                    debug!("vida do boneco: {e:#}");
                }
            }
            Op::Look { key, actor, dress } => {
                if !engine.is_live(actor) {
                    let _ = tx.send(Feedback::Lost { key });
                } else if let Err(e) = calls::dress_now(engine, actor, &dress) {
                    debug!(?key, "visual do boneco: {e:#}");
                }
            }
            Op::Spawn {
                key,
                class,
                pose,
                scale,
                dress,
                collision,
            } => {
                let class = match class {
                    ClassRef::Loaded(class) => Some(class).filter(|c| engine.is_live(*c)),
                    ClassRef::Path(path) => calls::load_class_now(engine, &path)
                        .inspect_err(|e| warn!(?key, path, "classe do boneco: {e:#}"))
                        .ok(),
                };
                let result = match (context, class) {
                    (Some(ctx), Some(class)) => calls::spawn_now(
                        engine,
                        ctx,
                        class,
                        pose.position,
                        pose.yaw,
                        scale,
                        collision,
                    ),
                    (Some(_), None) => Err(anyhow::anyhow!("classe do boneco não carregada")),
                    (None, _) => Err(anyhow::anyhow!("sem personagem local (contexto do mundo)")),
                };
                let actor = match result {
                    Ok(actor) => {
                        if let Err(e) = calls::dress_now(engine, actor, &dress) {
                            debug!(?key, "visual do boneco novo: {e:#}");
                        }
                        if let Err(e) = calls::set_native_damage_now(engine, actor, false) {
                            debug!(?key, "dano do jogo no boneco novo: {e:#}");
                        }
                        calls::apply_motion_now(engine, actor, pose.motion, clips);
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
                    let _ = tx.send(Feedback::Skipped { key });
                    continue;
                }
                if !engine.is_live(actor) {
                    let _ = tx.send(Feedback::Lost { key });
                    continue;
                }
                // O servidor não conhece o relevo: a altura das criaturas sai do chão do mapa.
                let position = match key {
                    PuppetKey::Player(_) => pose.position,
                    PuppetKey::Entity(_) => calls::on_ground_now(engine, actor, pose.position),
                };
                if let Err(e) = calls::set_pose_now(engine, actor, position, pose.yaw, false) {
                    debug!(?key, "mover boneco: {e:#}");
                }
                calls::apply_motion_now(engine, actor, pose.motion, clips);
            }
        }
    }
    if skipped > 0 {
        debug!(skipped, "movimentos adiados (orçamento da game thread)");
    }
}
