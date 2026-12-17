//! Implementação real de [`GameBridge`] sobre a memória do Hogwarts Legacy.
//!
//! **Tudo aqui compila, mas não foi validado no jogo** (o roteiro de validação está em
//! `docs/mod-runtime.md`). Organização:
//! - `mod.rs` — a ponte: personagem local, fases, instalação dos observadores, despacho;
//! - [`calls`] — chamadas ao jogo que só rodam na game thread;
//! - [`puppets`] — bonecos de jogadores e entidades (lote por tick para a game thread);
//! - [`spells`] — feitiços locais (detecção) e remotos (efeito visual).
//!
//! Leituras de memória acontecem fora da game thread (valores podem estar "no meio" de uma
//! atualização; aceitável para posição). **Escritas e chamadas de função** vão para a game
//! thread via `ue::hooks::run_on_game_thread`.

mod calls;
mod puppets;
mod spells;

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use hlmp_protocol::{
    Character, CharacterLook, EntityId, EntityInfo, EntityState, PlayerId, PlayerInfo, PlayerState,
    Rot3, Vec3, Weather,
};
use hlmp_sdk::types::{EMovementMode, FRotator, FVector};
use hlmp_sdk::{FunctionRef, engine, gamescheduler, multifx2, phoenix, weather};
use tracing::{debug, info, warn};

use self::calls::LookSpec;
use self::puppets::{FxOp, PuppetKey, Puppets};
use self::spells::SpellFx;
use super::{
    GameBridge, MovementSample, MovementThresholds, SpellVisual, WorldPhase,
    classify_movement_with, game_gender, game_house_id,
};
use crate::diagnostics::VerificationReport;
use crate::handoff::config::ModConfig;
use crate::hud::InputEvent;
use crate::hud::draw::HudFrame;
use crate::sync::anim::yaw_towards;
use crate::sync::clock::{hours_minutes, pick_weather_preset};
use crate::sync::puppets::SpawnBudget;
use crate::sync::spells::LocalCast;
use crate::ue::memory::read_checked;
use crate::ue::{Engine, ObjectPtr, events, hooks, input, overlay};

/// Intervalo mínimo entre buscas do personagem local no GObjects (busca é cara).
const LOOKUP_INTERVAL: Duration = Duration::from_secs(2);
/// Quanto esperamos uma tarefa agendada na game thread.
const GAME_THREAD_TIMEOUT: Duration = Duration::from_secs(5);
/// Intervalo entre tentativas de instalar os observadores (HUD, teclado, feitiços).
const INSTALL_RETRY: Duration = Duration::from_secs(5);
/// Classe do menu inicial (blueprint; nome conferido no GObjects do dump).
const FRONT_END_MENU_CLASS: &str =
    "WidgetBlueprintGeneratedClass UI_BP_FrontEnd_Menu.UI_BP_FrontEnd_Menu_C";
/// Efeitos de feitiço remotos: rajada e ritmo máximo por segundo.
const FX_BURST: u32 = 4;
const FX_PER_SECOND: f32 = 6.0;

/// Funções do jogo usadas pelo mod. O autoteste (#1) confere que todas existem.
pub const REQUIRED_FUNCTIONS: &[&FunctionRef] = &[
    &phoenix::phoenix_game_instance::functions::HAS_LOAD_SAVE_DATA,
    &phoenix::phoenix_game_instance::functions::NEW_GAME,
    &phoenix::phoenix_game_instance::functions::CONTINUE_GAME,
    &phoenix::avatar_presets_manager::functions::LOAD_LOOK_FROM_ARRAYS,
    &phoenix::avatar_presets_manager::functions::LOAD_AVATAR_PRESET_DEFINITIONS_FROM_SAVE_GAME_DB,
    &phoenix::avatar_presets_manager::functions::GET_AVATAR_PRESET_NAMES,
    &phoenix::social_enums_blueprint_library::functions::GET_HOUSE_ID_NAME_FROM_ID,
    &phoenix::save_manager::functions::ADD_BLOCK_REQUEST,
    &phoenix::save_manager::functions::IS_SAVE_GAME_BLOCKED,
    &phoenix::spell_tool::functions::ON_CAST_SPELL,
    &engine::kismet_string_library::functions::CONV_STRING_TO_NAME,
    &engine::actor::functions::K2_SET_ACTOR_LOCATION_AND_ROTATION,
    &engine::actor::functions::K2_GET_ACTOR_LOCATION,
    &engine::actor::functions::K2_DESTROY_ACTOR,
    &engine::actor::functions::SET_ACTOR_ENABLE_COLLISION,
    &engine::gameplay_statics::functions::BEGIN_DEFERRED_ACTOR_SPAWN_FROM_CLASS,
    &engine::gameplay_statics::functions::FINISH_SPAWNING_ACTOR,
    &engine::hud::functions::RECEIVE_DRAW_HUD,
    &engine::hud::functions::DRAW_TEXT,
    &engine::hud::functions::DRAW_RECT,
    &engine::hud::functions::PROJECT,
    &multifx2::multi_fx2_manager::functions::SPAWN_FX,
    &gamescheduler::scheduler::functions::GET,
    &gamescheduler::scheduler::functions::GET_SIMULATED_HOUR_BP,
    &gamescheduler::scheduler::functions::GET_SIMULATED_MINUTE_BP,
    &gamescheduler::scheduler::functions::ADVANCE_TIME_TO,
    &gamescheduler::scheduler::functions::STOP_TIME,
    &weather::weather_master_component::functions::GET_VALID_WEATHER_PRESETS,
    &weather::weather_master_component::functions::SET_OVERRIDE_WEATHER,
];

/// Classes cujo objeto padrão (CDO) é usado para funções estáticas.
const STATIC_CLASSES: &[&str] = &[
    engine::gameplay_statics::FULL_NAME,
    engine::kismet_string_library::FULL_NAME,
    phoenix::avatar_presets_manager::FULL_NAME,
    phoenix::social_enums_blueprint_library::FULL_NAME,
    phoenix::save_manager::FULL_NAME,
    multifx2::multi_fx2_manager::FULL_NAME,
    gamescheduler::scheduler::FULL_NAME,
    weather::weather_master_component::FULL_NAME,
];

/// Estado da instalação dos observadores opcionais.
#[derive(Debug, Default)]
struct Installs {
    overlay: bool,
    input: bool,
    casts: bool,
    last_try: Option<Instant>,
    warned: bool,
}

pub struct UeBridge {
    engine: Arc<Engine>,
    config: ModConfig,
    thresholds: MovementThresholds,
    player_class: Option<ObjectPtr>,
    local_player: Option<ObjectPtr>,
    last_lookup: Option<Instant>,
    /// Última fase calculada e quando (a detecção varre o GObjects).
    phase: (WorldPhase, Option<Instant>),
    puppets: Puppets,
    spell_fx: SpellFx,
    fx_budget: SpawnBudget,
    installs: Installs,
    /// Presets de clima válidos no mapa atual (lidos uma vez por mapa).
    weather_presets: Option<Vec<String>>,
    /// Último estado de "relógio parado" aplicado.
    time_frozen: Option<bool>,
}

impl std::fmt::Debug for UeBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UeBridge")
            .field("local_player", &self.local_player)
            .field("phase", &self.phase.0)
            .field("installs", &self.installs)
            .finish_non_exhaustive()
    }
}

impl UeBridge {
    pub fn new(engine: Arc<Engine>, config: ModConfig) -> Self {
        let thresholds = config.thresholds();
        let puppets = Puppets::new(
            Arc::clone(&engine),
            config.puppet_class.clone(),
            config.puppet_collision,
            config.puppet_spawns_per_second,
            config.apply_house,
        );
        let bridge = Self {
            engine,
            thresholds,
            player_class: None,
            local_player: None,
            last_lookup: None,
            phase: (WorldPhase::NotReady, None),
            puppets,
            spell_fx: SpellFx::default(),
            fx_budget: SpawnBudget::new(FX_BURST, FX_PER_SECOND),
            installs: Installs::default(),
            weather_presets: None,
            time_frozen: None,
            config,
        };
        bridge.warm_caches();
        bridge
    }

    /// Resolve agora (fora da game thread) tudo que a game thread vai usar: as buscas no
    /// GObjects são caras e não podem acontecer dentro do tick do jogo.
    fn warm_caches(&self) {
        let started = Instant::now();
        for class in [
            engine::pawn::FULL_NAME,
            engine::character::FULL_NAME,
            phoenix::spell_tool::FULL_NAME,
        ] {
            if self.engine.find_class(class).is_none() {
                warn!(class, "classe não encontrada no GObjects");
            }
        }
        for class in STATIC_CLASSES {
            if self.engine.default_object(class).is_none() {
                warn!(class, "objeto padrão não encontrado no GObjects");
            }
        }
        let mut missing = 0;
        for function in REQUIRED_FUNCTIONS {
            if let Err(e) = self.engine.frame(function) {
                missing += 1;
                warn!("{e:#}");
            }
        }
        info!(
            missing,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "caches da engine preparados"
        );
    }

    /// Executa `f` na game thread e espera o resultado (com timeout).
    fn on_game_thread<R: Send + 'static>(
        &self,
        what: &'static str,
        f: impl FnOnce(&Engine) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        if !hooks::is_installed() {
            bail!("{what}: hook de ProcessEvent não instalado (sem acesso à game thread)");
        }
        let engine = Arc::clone(&self.engine);
        let (tx, rx) = mpsc::sync_channel(1);
        hooks::run_on_game_thread(move || {
            let _ = tx.send(f(&engine));
        });
        rx.recv_timeout(GAME_THREAD_TIMEOUT)
            .map_err(|_| anyhow!("{what}: a game thread não respondeu a tempo"))?
    }

    /// Instala (com novas tentativas) o desenho do HUD, o teclado e a captura de feitiços.
    fn ensure_installs(&mut self) {
        if !hooks::is_installed() {
            return;
        }
        let want_hud = self.config.hud;
        let want_casts = self.config.report_spells;
        let done = (!want_hud || (self.installs.overlay && self.installs.input))
            && (!want_casts || self.installs.casts);
        if done
            || self
                .installs
                .last_try
                .is_some_and(|t| t.elapsed() < INSTALL_RETRY)
        {
            return;
        }
        self.installs.last_try = Some(Instant::now());
        let mut errors = Vec::new();
        if want_hud && !self.installs.overlay {
            match overlay::install(Arc::clone(&self.engine)) {
                Ok(()) => {
                    self.installs.overlay = true;
                    info!("HUD: desenho no canvas do jogo ativo (HUD.ReceiveDrawHUD)");
                }
                Err(e) => errors.push(format!("HUD: {e:#}")),
            }
        }
        if want_hud && !self.installs.input {
            match input::install() {
                Ok(()) => {
                    self.installs.input = true;
                    info!("teclado do HUD ativo");
                }
                Err(e) => errors.push(format!("teclado: {e:#}")),
            }
        }
        if want_casts && !self.installs.casts {
            match events::install_cast_capture(&self.engine) {
                Ok(()) => {
                    self.installs.casts = true;
                    info!("detecção de feitiços ativa (SpellTool.OnCastSpell)");
                }
                Err(e) => errors.push(format!("feitiços: {e:#}")),
            }
        }
        if !errors.is_empty() {
            // Avisa uma vez; depois só em debug (as tentativas continuam).
            if self.installs.warned {
                debug!(?errors, "observadores ainda não instalados");
            } else {
                warn!(
                    ?errors,
                    "observadores ainda não instalados (nova tentativa em 5 s)"
                );
                self.installs.warned = true;
            }
        }
    }

    /// Instância do menu inicial (só existe enquanto o menu está carregado).
    fn front_end_menu(&self) -> Option<ObjectPtr> {
        let class = self.engine.find_object(FRONT_END_MENU_CLASS)?;
        self.engine.instances_of(class).into_iter().next()
    }

    fn find_local_player(&mut self) -> Option<ObjectPtr> {
        let class = match self.player_class {
            Some(c) => c,
            None => {
                let c = self.engine.find_class(phoenix::biped_player::FULL_NAME)?;
                self.player_class = Some(c);
                c
            }
        };
        if let Some(player) = self.local_player {
            // SAFETY: `player` e `class` vieram do GObjects; `is_a` só lê a cadeia de classes.
            if self.engine.is_live(player) && unsafe { self.engine.is_a(player, class) } {
                return Some(player);
            }
            info!("personagem local mudou (carregamento de mapa?)");
            self.local_player = None;
        }
        if self
            .last_lookup
            .is_some_and(|t| t.elapsed() < LOOKUP_INTERVAL)
        {
            return None;
        }
        self.last_lookup = Some(Instant::now());
        // Bonecos nunca são o personagem local (mesmo que a classe configurada seja um
        // Biped_Player).
        let found = self
            .engine
            .instances_of(class)
            .into_iter()
            .find(|p| !self.puppets.is_puppet(*p));
        if let Some(p) = found {
            info!(ptr = format_args!("0x{p:x}"), "personagem local encontrado");
        }
        self.local_player = found;
        found
    }

    /// `CharacterMovementComponent` do personagem local: (modo cru, velocidade).
    fn local_movement(&mut self, actor: ObjectPtr) -> (u8, Vec3) {
        let Some(cmc) =
            read_checked::<usize>(actor + engine::character::offsets::CHARACTER_MOVEMENT)
        else {
            return (0, Vec3::ZERO);
        };
        let velocity: FVector =
            read_checked(cmc + engine::movement_component::offsets::VELOCITY).unwrap_or_default();
        let mode =
            read_checked::<u8>(cmc + engine::character_movement_component::offsets::MOVEMENT_MODE)
                .unwrap_or(0);
        (mode, vec3(velocity))
    }

    fn puppet_key(actor: hlmp_protocol::Actor) -> PuppetKey {
        match actor {
            hlmp_protocol::Actor::Player(id) => PuppetKey::Player(id),
            hlmp_protocol::Actor::Entity(id) => PuppetKey::Entity(id),
        }
    }
}

fn vec3(v: FVector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn rot3(r: FRotator) -> Rot3 {
    Rot3::new(r.pitch, r.yaw, r.roll)
}

impl GameBridge for UeBridge {
    fn world_phase(&mut self) -> WorldPhase {
        self.ensure_installs();
        if self.find_local_player().is_some() {
            self.phase = (WorldPhase::InWorld, Some(Instant::now()));
            return WorldPhase::InWorld;
        }
        // Sem personagem: menu ou carregamento. A detecção do menu varre o GObjects.
        if self.phase.1.is_some_and(|t| t.elapsed() < LOOKUP_INTERVAL) {
            return match self.phase.0 {
                WorldPhase::InWorld => WorldPhase::NotReady,
                other => other,
            };
        }
        let phase = if self.front_end_menu().is_some() {
            WorldPhase::FrontEnd
        } else {
            WorldPhase::NotReady
        };
        if phase != self.phase.0 {
            info!(?phase, "fase do jogo mudou");
        }
        self.phase = (phase, Some(Instant::now()));
        phase
    }

    fn start_world(&mut self, new_character: bool) -> Result<()> {
        self.on_game_thread("start_world", move |engine| {
            calls::start_world_now(engine, new_character)
        })
    }

    fn apply_character(&mut self, character: &Character) -> Result<()> {
        let actor = self
            .find_local_player()
            .context("personagem local não está no mundo")?;
        let gender =
            game_gender(character.appearance.gender).context("personagem sem tipo de corpo")?;
        let house = if self.config.apply_house {
            game_house_id(character.appearance.house)
        } else {
            None
        };
        let look = character.look.clone().map(|look| LookSpec {
            gender,
            look,
            house,
        });
        let spawn = character.spawn;
        self.on_game_thread("apply_character", move |engine| {
            if let Some(look) = &look {
                calls::apply_look_now(engine, actor, look)?;
                info!(house = ?look.house, "visual do servidor aplicado");
            }
            if let Some(spawn) = spawn {
                let ok = calls::set_pose_now(engine, actor, spawn.position, spawn.yaw, true)?;
                info!(ok, position = ?spawn.position, "posição do servidor aplicada");
            }
            Ok(())
        })
    }

    fn capture_look(&mut self) -> Option<CharacterLook> {
        let actor = self.find_local_player()?;
        match self.on_game_thread("capture_look", move |engine| {
            calls::capture_look_now(engine, actor)
        }) {
            Ok(look) => look,
            Err(e) => {
                warn!("não foi possível ler o visual: {e:#}");
                None
            }
        }
    }

    fn local_state(&mut self) -> Option<PlayerState> {
        let actor = self.find_local_player()?;
        let root: usize = read_checked(actor + engine::actor::offsets::ROOT_COMPONENT)?;
        let position: FVector =
            read_checked(root + engine::scene_component::offsets::RELATIVE_LOCATION)?;
        let rotation: FRotator =
            read_checked(root + engine::scene_component::offsets::RELATIVE_ROTATION)?;
        let (mode, velocity) = self.local_movement(actor);
        Some(PlayerState {
            seq: 0,
            position: vec3(position),
            rotation: rot3(rotation),
            velocity,
            movement: classify_movement_with(EMovementMode(mode), velocity, &self.thresholds),
            flags: 0,
        })
    }

    fn on_player_joined(&mut self, info: &PlayerInfo) {
        debug!(player_id = info.player_id, nickname = %info.nickname, "boneco de jogador desejado");
        self.puppets.player_joined(info);
    }

    fn on_player_left(&mut self, player_id: PlayerId) {
        self.puppets.player_left(player_id);
    }

    fn apply_remote(&mut self, player_id: PlayerId, state: &PlayerState) {
        self.puppets.apply_player(player_id, state, Instant::now());
    }

    fn show_message(&mut self, text: &str) {
        // O texto na tela vem do modelo do HUD (`render_hud`); aqui só o log.
        info!("[mensagem] {text}");
    }

    fn end_tick(&mut self) {
        self.puppets.drain_feedback(Instant::now());
        let context = self.local_player.filter(|p| self.engine.is_live(*p));
        self.puppets.flush(context);
    }

    fn on_world_unloaded(&mut self) {
        self.puppets.world_unloaded();
        self.spell_fx.clear();
        self.local_player = None;
        self.weather_presets = None;
        self.time_frozen = None;
        // Descarta feitiços capturados no mapa anterior.
        let _ = events::drain_casts();
    }

    fn clear_remotes(&mut self) {
        let context = self.local_player.filter(|p| self.engine.is_live(*p));
        self.puppets.clear(context);
    }

    fn on_entity_spawned(&mut self, info: &EntityInfo) {
        self.puppets.entity_spawned(info);
    }

    fn on_entity_despawned(&mut self, entity: EntityId) {
        self.puppets.entity_despawned(entity);
    }

    fn apply_entity(&mut self, entity: EntityId, state: &EntityState) {
        self.puppets.apply_entity(entity, state, Instant::now());
    }

    fn teleport_local(&mut self, position: Vec3, yaw: f32) -> Result<()> {
        let actor = self
            .find_local_player()
            .context("personagem local não está no mundo")?;
        self.on_game_thread("teleport_local", move |engine| {
            let ok = calls::set_pose_now(engine, actor, position, yaw, true)?;
            info!(ok, ?position, "reaparecimento aplicado");
            Ok(())
        })
    }

    fn poll_local_casts(&mut self) -> Vec<LocalCast> {
        let raw = events::drain_casts();
        if raw.is_empty() {
            return Vec::new();
        }
        let Some(local) = self.local_player else {
            return Vec::new();
        };
        let puppets = &self.puppets;
        raw.iter()
            .filter_map(|r| spells::local_cast(&self.engine, r, local, |a| puppets.key_of(a)))
            .collect()
    }

    fn play_spell_effect(&mut self, visual: &SpellVisual) {
        let now = Instant::now();
        let key = Self::puppet_key(visual.caster);
        let (Some(caster), Some(pose)) = (self.puppets.actor(key), self.puppets.pose(key)) else {
            return; // quem lançou não tem boneco agora (fora da tela/ainda criando)
        };
        if !self.fx_budget.take(now) {
            return;
        }
        let assets = self.spell_fx.assets(&self.engine, &visual.effect, now);
        if assets.is_empty() {
            return;
        }
        let yaw = visual
            .target_position
            .map(|t| yaw_towards(pose.position, t, pose.yaw))
            .unwrap_or(pose.yaw);
        self.puppets.push_fx(FxOp {
            assets,
            caster,
            location: pose.position,
            yaw,
        });
    }

    fn game_hour(&mut self) -> Option<f32> {
        match self.on_game_thread("game_hour", calls::game_hour_now) {
            Ok(h) => Some(h),
            Err(e) => {
                debug!("hora do jogo indisponível: {e:#}");
                None
            }
        }
    }

    fn set_game_time(&mut self, hour: f32, frozen: bool) -> Result<()> {
        let (hours, minutes) = hours_minutes(hour);
        let lock = (self.time_frozen != Some(frozen)).then_some(frozen);
        self.on_game_thread("set_game_time", move |engine| {
            calls::set_time_now(engine, hours, minutes, lock)
        })?;
        self.time_frozen = Some(frozen);
        Ok(())
    }

    fn set_weather(&mut self, weather: Weather) -> Result<()> {
        let context = self
            .find_local_player()
            .context("personagem local não está no mundo")?;
        if self.weather_presets.is_none() {
            let presets = self.on_game_thread("weather_presets", move |engine| {
                calls::weather_presets_now(engine, context)
            })?;
            info!(?presets, "presets de clima do mapa");
            self.weather_presets = Some(presets);
        }
        let valid = self.weather_presets.as_deref().unwrap_or_default();
        let preset = pick_weather_preset(weather, valid, &self.config.weather_presets)
            .with_context(|| {
                format!("nenhum preset de clima do jogo corresponde a {weather:?} (configure weather_presets no mod.toml)")
            })?;
        self.on_game_thread("set_weather", move |engine| {
            calls::set_weather_now(engine, context, &preset)
        })
    }

    fn protect_local_save(&mut self) -> Result<bool> {
        self.on_game_thread("protect_local_save", calls::block_saves_now)
    }

    fn render_hud(&mut self, frame: &HudFrame) {
        if self.installs.overlay {
            overlay::publish(frame.clone());
        }
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        if self.installs.input {
            input::drain()
        } else {
            Vec::new()
        }
    }

    fn set_text_capture(&mut self, capture: bool) {
        if self.installs.input {
            input::set_capture(capture);
        }
    }

    fn run_diagnostics(&mut self) -> Option<VerificationReport> {
        let local = self.find_local_player();
        Some(crate::ue::diagnostics::verify(
            &self.engine,
            local,
            REQUIRED_FUNCTIONS,
        ))
    }

    fn movement_sample(&mut self) -> Option<MovementSample> {
        let actor = self.find_local_player()?;
        let (engine_mode, velocity) = self.local_movement(actor);
        Some(MovementSample {
            engine_mode,
            velocity,
        })
    }
}
