//! Implementação real de [`GameBridge`] sobre a memória do Hogwarts Legacy.
//!
//! O que já foi conferido no jogo real e o que falta está em `docs/mod-runtime.md`.
//! Organização:
//! - `mod.rs` — a ponte: personagem local, fases, instalação dos observadores, despacho;
//! - [`entry`] — entrada no mundo sem menu nem introdução e criador de personagem;
//! - [`calls`] — chamadas ao jogo que só rodam na game thread;
//! - [`puppets`] — bonecos de jogadores e entidades (lote por tick para a game thread);
//! - [`map`] — objetos do mapa do servidor (criar, estado, destruir) e varredura de exportação;
//! - [`population`] — população do modo história e regras nativas do servidor;
//! - [`spells`] — feitiços locais (detecção) e remotos (efeito visual).
//!
//! Leituras de memória acontecem fora da game thread (valores podem estar "no meio" de uma
//! atualização; aceitável para posição). **Escritas e chamadas de função** vão para a game
//! thread via `ue::hooks::run_on_game_thread`.

mod calls;
mod entry;
mod locks;
pub(crate) mod map;
mod population;
mod puppets;
mod spells;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use arcantia_protocol::{
    Actor, Character, EntityId, EntityInfo, EntityState, MapObjectKind, NativeRule, PlayerId,
    PlayerInfo, PlayerState, Rot3, Vec3, Vitals, Weather,
};
use arcantia_sdk::types::{EMovementMode, FRotator, FVector};
use arcantia_sdk::{
    FunctionRef, customizablecharacter, engine, gamescheduler, multifx2, persistentdata, phoenix,
    umg, utilitiesruntime, weather,
};
use tracing::{debug, info, warn};

use self::calls::LookSpec;
use self::map::MapActors;
use self::population::Population;
use self::puppets::{FxOp, PuppetKey, Puppets};
use self::spells::SpellFx;
use super::{
    CreatedCharacter, GameBridge, GameLock, MapActor, MapSpawnRequest, MapSpawnResult,
    MovementSample, MovementThresholds, NativeCandidate, SpellVisual, WorldPhase,
    classify_movement_with, game_gender, game_house_id,
};
use crate::diagnostics::VerificationReport;
use crate::handoff::config::ModConfig;
use crate::hud::InputEvent;
use crate::hud::draw::HudFrame;
use crate::sync::anim::yaw_towards;
use crate::sync::clock::{hours_minutes, pick_weather_preset};
use crate::sync::loadout::Loadout;
use crate::sync::puppets::SpawnBudget;
use crate::sync::spells::LocalCast;
use crate::ue::call::RawArray;
use crate::ue::memory::{read_checked, write};
use crate::ue::{Engine, ObjectPtr, events, hooks, input, overlay};

/// Intervalo entre buscas de telas (título, criador, carregamento) no GObjects (busca é cara).
const PROBE_INTERVAL: Duration = Duration::from_secs(1);
/// Por quanto tempo, depois de entrar, o personagem é solto se o jogo o prender em cutscene.
const RELEASE_WINDOW: Duration = Duration::from_secs(120);
/// Até esta distância (cm) o chão já está carregado.
const NEARBY: f32 = 3_000.0;
/// Quanto esperamos uma tarefa agendada na game thread.
const GAME_THREAD_TIMEOUT: Duration = Duration::from_secs(5);
/// Intervalo entre tentativas de instalar os observadores (HUD, teclado, feitiços).
const INSTALL_RETRY: Duration = Duration::from_secs(5);
/// Efeitos de feitiço remotos: rajada e ritmo máximo por segundo.
const FX_BURST: u32 = 4;
const FX_PER_SECOND: f32 = 6.0;

/// Funções do jogo usadas pelo mod. O autoteste confere que todas existem.
pub const REQUIRED_FUNCTIONS: &[&FunctionRef] = &[
    &phoenix::phoenix_game_instance::functions::NEW_GAME,
    &phoenix::phoenix_game_instance::functions::SET_PLAYING_FROM_FRONTEND,
    &phoenix::phoenix_game_instance::functions::PHOENIX_OPEN_LEVEL,
    &phoenix::biped_player::functions::PUT_PLAYER_INTO_CINEMATIC_STATE,
    &phoenix::ui_manager::functions::SET_PLAYER_HOUSE_ENUM,
    &phoenix::ui_manager::functions::SET_PLAYER_FIRST_AND_LAST_NAME,
    &engine::primitive_component::functions::SET_COLLISION_PROFILE_NAME,
    &engine::skeletal_mesh_component::functions::SET_ALL_BODIES_SIMULATE_PHYSICS,
    &engine::skeletal_mesh_component::functions::SET_ALL_BODIES_PHYSICS_BLEND_WEIGHT,
    &persistentdata::persistent_data::functions::HAS_EVER_LAUNCHED_GAME,
    &persistentdata::persistent_data::functions::GET_IS_PLAYABLE_CHARACTER_USED,
    &persistentdata::persistent_data::functions::GET_CURRENT_PLAYER_ID,
    &persistentdata::persistent_data::functions::REMOVE_PLAYABLE_CHARACTER,
    &umg::user_widget::functions::IS_IN_VIEWPORT,
    &phoenix::fast_travel_manager::functions::FAST_TRAVEL_TELEPORT_TO_XYZ,
    &utilitiesruntime::managed_state_component::functions::BP_START_SETTING_HIDDEN_PRIORITIZED,
    &utilitiesruntime::managed_state_component::functions::BP_FINISH_SETTING_HIDDEN_PRIORITIZED,
    &customizablecharacter::customizable_character_component::functions::SET_CHARACTER_ID,
    &customizablecharacter::customizable_character_component::functions::RELOAD_CHARACTER,
    &phoenix::avatar_presets_manager::functions::LOAD_FULL_BODY_PRESET,
    &engine::actor::functions::GET_COMPONENT_BY_CLASS,
    &engine::actor::functions::K2_SET_ACTOR_ROTATION,
    &engine::actor_component::functions::SET_COMPONENT_TICK_ENABLED,
    &engine::skeletal_mesh_component::functions::PLAY_ANIMATION,
    &engine::skeletal_mesh_component::functions::SET_PLAY_RATE,
    &engine::kismet_system_library::functions::MAKE_SOFT_CLASS_PATH,
    &engine::kismet_system_library::functions::LINE_TRACE_SINGLE,
    &engine::kismet_system_library::functions::LOAD_CLASS_ASSET_BLOCKING,
    &phoenix::avatar_presets_manager::functions::SET_PLAYER_GENDER_RIG,
    &phoenix::avatar_presets_manager::functions::GET_AVATAR_PRESET_DEFINITION,
    &phoenix::avatar_presets_manager::functions::SAVE_AVATAR_LOOK,
    &phoenix::avatar_presets_manager::functions::LOAD_PRESET,
    &customizablecharacter::customizable_character_component::functions::GET_CHARACTER_ID,
    &phoenix::avatar_presets_manager::functions::LOAD_AVATAR_PRESET_DEFINITIONS_FROM_SAVE_GAME_DB,
    &phoenix::avatar_presets_manager::functions::GET_AVATAR_PRESET_NAMES,
    &phoenix::social_enums_blueprint_library::functions::GET_HOUSE_ID_NAME_FROM_ID,
    &phoenix::save_manager::functions::ADD_BLOCK_REQUEST,
    &phoenix::save_manager::functions::IS_SAVE_GAME_BLOCKED,
    &phoenix::wand_tool::functions::ON_ACTIVE_SPELL_TOOL_CHANGED,
    &phoenix::wand_tool::functions::LOAD_ALL_SLOTTED_SPELLS,
    &phoenix::wand_tool::functions::LOAD_ALL_ACCESSIBLE_SPELLS,
    &phoenix::spell_tool::functions::GET_ACTIVE_TARGET,
    &phoenix::lock_manager_interface::functions::UNLOCK,
    &phoenix::quick_action_manager::functions::GET,
    &phoenix::quick_action_manager::functions::SLOT_SPELL_FROM_CODE,
    &phoenix::ui_manager::functions::UNLOCK_ALL_PAUSE_MENU_TABS,
    &phoenix::base_character::functions::GET_OBJECT_STATE_INFO,
    &phoenix::object_state_info::functions::SET_INVULNERABLE_TO_DAMAGE,
    &phoenix::object_state_info::functions::SET_HEALTH,
    &phoenix::object_state_info::functions::GET_MAX_HEALTH,
    &phoenix::npc_character::functions::KILL,
    &phoenix::phoenix_hud_widget::functions::ON_ADD_SPECIAL_ITEM_NOTIFICATION,
    &phoenix::biped_player::functions::SET_INVULNERABLE,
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
    &phoenix::ambient_creature_spawn_manager::functions::GET,
    &phoenix::ambient_creature_spawn_manager::functions::SET_SPAWNING_ENABLED,
    &phoenix::ambient_creature_spawn_manager::functions::CULL_ALL_CREATURES,
    &phoenix::population_manager::functions::GET,
    &phoenix::population_manager::functions::ENABLE_SEAT_FILLERS,
    &engine::actor::functions::SET_ACTOR_HIDDEN_IN_GAME,
    &engine::scene_component::functions::SET_VISIBILITY,
    &engine::primitive_component::functions::SET_COLLISION_RESPONSE_TO_CHANNEL,
    &engine::pawn::functions::DETACH_FROM_CONTROLLER_PENDING_DESTROY,
    &engine::canvas::functions::K2_DRAW_TEXT,
    &engine::canvas::functions::K2_TEXT_SIZE,
    &engine::controller::functions::SET_CONTROL_ROTATION,
    &phoenix::door::functions::SET_STATE,
    &phoenix::door::functions::CLOSE_DOOR,
];

/// Classes cujo objeto padrão (CDO) é usado para funções estáticas.
const STATIC_CLASSES: &[&str] = &[
    engine::gameplay_statics::FULL_NAME,
    engine::kismet_string_library::FULL_NAME,
    engine::kismet_system_library::FULL_NAME,
    utilitiesruntime::managed_state_component::FULL_NAME,
    phoenix::avatar_presets_manager::FULL_NAME,
    phoenix::social_enums_blueprint_library::FULL_NAME,
    phoenix::save_manager::FULL_NAME,
    phoenix::wand_tool::FULL_NAME,
    phoenix::lock_manager_interface::FULL_NAME,
    phoenix::quick_action_manager::FULL_NAME,
    persistentdata::persistent_data::FULL_NAME,
    multifx2::multi_fx2_manager::FULL_NAME,
    gamescheduler::scheduler::FULL_NAME,
    weather::weather_master_component::FULL_NAME,
    phoenix::ambient_creature_spawn_manager::FULL_NAME,
    phoenix::population_manager::FULL_NAME,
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
    /// `PhoenixGameInstance`: uma só, do início ao fim do processo.
    game_instance: Option<ObjectPtr>,
    phase: WorldPhase,
    /// Última busca de telas no GObjects.
    last_probe: Option<Instant>,
    /// Ator `RootLevel_C` do mapa de abertura.
    root_level: Option<ObjectPtr>,
    /// Personagens locais do jogador antes de o mod criar o desta sessão.
    known_characters: Option<Vec<i32>>,
    /// O jogador acabou de sair do criador: o estado de jogo novo já existe.
    created: bool,
    entered_world: Option<Instant>,
    puppets: Puppets,
    /// Limpeza da população do modo história no mapa atual.
    population: Population,
    /// Objetos do mapa do servidor e varredura de exportação.
    map: MapActors,
    /// A lista de travas do jogo já foi lida (ou falhou) uma vez: só para o log.
    locks_logged: bool,
    spell_fx: SpellFx,
    fx_budget: SpawnBudget,
    installs: Installs,
    /// Presets de clima válidos no mapa atual (lidos uma vez por mapa).
    weather_presets: Option<Vec<String>>,
    /// Último estado de "relógio parado" aplicado.
    time_frozen: Option<bool>,
    /// As funções do jogo já foram localizadas.
    caches_ready: bool,
}

impl std::fmt::Debug for UeBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UeBridge")
            .field("local_player", &self.local_player)
            .field("phase", &self.phase)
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
        );
        let map = MapActors::new(Arc::clone(&engine));
        Self {
            engine,
            thresholds,
            player_class: None,
            local_player: None,
            game_instance: None,
            phase: WorldPhase::NotReady,
            last_probe: None,
            root_level: None,
            known_characters: None,
            created: false,
            entered_world: None,
            puppets,
            population: Population::default(),
            map,
            locks_logged: false,
            spell_fx: SpellFx::default(),
            fx_budget: SpawnBudget::new(FX_BURST, FX_PER_SECOND),
            installs: Installs::default(),
            weather_presets: None,
            time_frozen: None,
            config,
            caches_ready: false,
        }
    }

    /// Resolve agora (fora da game thread) tudo que a game thread vai usar: as buscas no
    /// GObjects são caras e não podem acontecer dentro do tick do jogo. `false` = os módulos
    /// do jogo ainda estão carregando (tentar de novo).
    fn warm_caches(&self) -> bool {
        // O objeto padrão nasce depois das funções do módulo: sem ele, nem vale procurar.
        if self
            .engine
            .default_object(phoenix::biped_player::FULL_NAME)
            .is_none()
        {
            return false;
        }
        let started = Instant::now();
        for class in [
            engine::pawn::FULL_NAME,
            engine::character::FULL_NAME,
            engine::character_movement_component::FULL_NAME,
            customizablecharacter::customizable_character_component::FULL_NAME,
            phoenix::spell_tool::FULL_NAME,
            phoenix::base_character::FULL_NAME,
            phoenix::npc_character::FULL_NAME,
            engine::anim_sequence::FULL_NAME,
            engine::actor::FULL_NAME,
            phoenix::door::FULL_NAME,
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
        true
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
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancelled);
        hooks::run_on_game_thread(move || {
            // Quem pediu já desistiu: rodar agora agiria sobre um estado que mudou.
            if !flag.load(Ordering::Acquire) {
                let _ = tx.send(f(&engine));
            }
        });
        rx.recv_timeout(GAME_THREAD_TIMEOUT).map_err(|_| {
            cancelled.store(true, Ordering::Release);
            anyhow!("{what}: a game thread não respondeu a tempo")
        })?
    }

    /// Instala (com novas tentativas) o desenho do HUD, o teclado e a captura de feitiços.
    fn ensure_installs(&mut self) {
        if !hooks::is_installed() {
            return;
        }
        let want_hud = self.config.hud;
        let want_casts = self.config.report_spells;
        let done = self.caches_ready
            && (!want_hud || (self.installs.overlay && self.installs.input))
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
        if !self.caches_ready {
            self.caches_ready = self.warm_caches();
            if !self.caches_ready {
                return;
            }
        }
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
                    info!("detecção de feitiços ativa (WandTool.OnActiveSpellToolChanged)");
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

    /// Controle do jogador pela cadeia da engine, sem varrer o GObjects:
    /// `GameInstance.LocalPlayers[0]` → `PlayerController`.
    fn player_controller(&mut self) -> Option<ObjectPtr> {
        let instance = match self.game_instance.filter(|i| self.engine.is_live(*i)) {
            Some(i) => i,
            None => {
                let i = self
                    .engine
                    .first_instance(phoenix::phoenix_game_instance::FULL_NAME)?;
                self.game_instance = Some(i);
                i
            }
        };
        let players: RawArray =
            read_checked(instance + engine::game_instance::offsets::LOCAL_PLAYERS)?;
        if players.data == 0 || players.num < 1 {
            return None;
        }
        let player: usize = read_checked(players.data)?;
        read_checked(player + engine::player::offsets::PLAYER_CONTROLLER).filter(|p| *p != 0)
    }

    /// Personagem (ou montaria) que o jogador controla agora.
    fn controlled_pawn(&mut self) -> Option<ObjectPtr> {
        let controller = self.player_controller()?;
        read_checked(controller + engine::controller::offsets::PAWN).filter(|p| *p != 0)
    }

    /// Liga o desenho do HUD da engine. O jogo desenha a interface dele com widgets e deixa
    /// `bShowHUD` desligado; sem ele a engine nunca chama `ReceiveDrawHUD`.
    fn keep_hud_drawing(&mut self) {
        let Some(hud) = self
            .player_controller()
            .and_then(|c| read_checked::<usize>(c + engine::player_controller::offsets::MY_HUD))
            .filter(|h| *h != 0)
        else {
            return;
        };
        let flag = engine::hud::offsets::B_SHOW_HUD;
        let shown = read_checked::<u8>(hud + flag.offset).is_none_or(|b| b & flag.mask() != 0);
        if shown {
            return;
        }
        if let Err(e) = self.on_game_thread("show_hud", move |engine| {
            if engine.is_live(hud)
                && let Some(flags) = read_checked::<u8>(hud + flag.offset)
            {
                // SAFETY: game thread, AHUD vivo; o campo é um byte de bits sem invariantes.
                unsafe { write(hud + flag.offset, flags | flag.mask()) };
            }
            Ok(())
        }) {
            debug!("desenho do HUD não ligado: {e:#}");
        }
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
        let is_player = |engine: &Engine, p: ObjectPtr| {
            // SAFETY: as leituras de `is_a` são conferidas; `class` veio do GObjects.
            engine.is_live(p) && unsafe { engine.is_a(p, class) }
        };
        let pawn = self
            .controlled_pawn()
            .filter(|p| is_player(&self.engine, *p))
            // Montado (vassoura, criatura) o controle pode estar em outro ator: vale o
            // personagem que já conhecemos.
            .or_else(|| self.local_player.filter(|p| is_player(&self.engine, *p)));
        if pawn != self.local_player {
            match pawn {
                Some(p) => info!(ptr = format_args!("0x{p:x}"), "personagem local encontrado"),
                None => info!("personagem local saiu do mundo (carregamento de mapa?)"),
            }
            self.local_player = pawn;
            // Personagem novo = mapa novo: a fase precisa ser conferida de novo.
            self.phase = WorldPhase::NotReady;
            self.last_probe = None;
        }
        pawn
    }

    /// Telas (widgets) vivas da classe, fora os modelos embutidos em outros widgets.
    fn widgets(&self, class_short: &str) -> Vec<ObjectPtr> {
        self.engine
            .find_objects_by_class_short(class_short)
            .into_iter()
            .filter(|w| {
                // SAFETY: as leituras são conferidas.
                unsafe { self.engine.full_name(*w) }.is_some_and(|n| !n.contains("WidgetTree"))
            })
            .collect()
    }

    /// `true` se alguma tela da classe está à mostra.
    fn is_showing(&self, class_short: &str) -> Result<bool> {
        let widgets = self.widgets(class_short);
        if widgets.is_empty() {
            return Ok(false);
        }
        self.on_game_thread("is_showing", move |engine| {
            for widget in widgets.into_iter().filter(|w| engine.is_live(*w)) {
                let mut frame = engine.frame(&umg::user_widget::functions::IS_IN_VIEWPORT)?;
                // SAFETY: game thread; widget vivo.
                unsafe { engine.invoke(widget, &mut frame) };
                if frame.get_bool("ReturnValue")? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }

    fn detect_phase(&mut self) -> WorldPhase {
        let Some(player) = self.find_local_player() else {
            return WorldPhase::NotReady;
        };
        if self.phase == WorldPhase::InWorld
            || self
                .last_probe
                .is_some_and(|t| t.elapsed() < PROBE_INTERVAL)
        {
            return self.phase;
        }
        self.last_probe = Some(Instant::now());
        let Some(world) = self.engine.world_name(player) else {
            return WorldPhase::NotReady;
        };
        if !world.eq_ignore_ascii_case(entry::FRONT_END_WORLD) {
            return match self.is_showing(entry::LOADING_WIDGET) {
                Ok(false) => WorldPhase::InWorld,
                // Tela de carregamento, ou game thread ocupada carregando.
                _ => WorldPhase::NotReady,
            };
        }
        if self.root_level.is_none_or(|r| !self.engine.is_live(r)) {
            self.root_level = self
                .engine
                .find_objects_by_class_short(entry::ROOT_LEVEL_CLASS)
                .into_iter()
                .next();
        }
        if self.root_level.is_none() {
            WorldPhase::NotReady
        } else if !self.widgets(entry::CREATOR_WIDGET).is_empty() {
            WorldPhase::Creator
        } else if !self.widgets(entry::TITLE_WIDGET).is_empty() {
            WorldPhase::Title
        } else {
            WorldPhase::FrontEnd
        }
    }

    /// Guarda os personagens locais do jogador antes de o jogo criar o desta sessão.
    fn remember_characters(&mut self) -> Result<()> {
        if self.known_characters.is_none() {
            let known = self.on_game_thread("local_characters", entry::local_characters_now)?;
            debug!(?known, "personagens locais do jogador");
            self.known_characters = Some(known);
        }
        Ok(())
    }

    /// Logo depois de entrar o jogo pode prender o personagem numa cutscene da história.
    fn release_from_cinematic(&mut self) {
        if self
            .entered_world
            .is_none_or(|t| t.elapsed() > RELEASE_WINDOW)
        {
            return;
        }
        let Some(player) = self.local_player else {
            return;
        };
        let held = read_checked::<u8>(player + phoenix::biped_player::offsets::IN_CINEMATIC);
        if held.is_some_and(|b| b != 0)
            && let Err(e) = self.on_game_thread("leave_cinematic", move |engine| {
                entry::leave_cinematic_now(engine, player)
            })
        {
            debug!("cutscene não encerrada: {e:#}");
        }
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

    fn travel_manager(&self) -> Option<ObjectPtr> {
        self.engine
            .first_instance(phoenix::fast_travel_manager::FULL_NAME)
    }

    /// Mundo multiplayer sem a população do modo história (ver `population`): desliga os bichos
    /// do ambiente, esconde guardas, aldeões e companhia, e deixa os vendedores atravessáveis.
    fn clean_world(&mut self) {
        if !self.population.systems_off {
            match self.on_game_thread("population_off", population::systems_off_now) {
                Ok(()) => {
                    self.population.systems_off = true;
                    info!("bichos do ambiente e figurantes sentados do modo história desligados");
                }
                Err(e) => debug!("bichos do ambiente ainda ligados: {e:#}"),
            }
        }
        let player = self.local_player;
        let pawn = self.controlled_pawn();
        let puppets = &self.puppets;
        let engine = &self.engine;
        let pending = self.population.take_pending(|actor| {
            Some(actor) == player
                || Some(actor) == pawn
                || puppets.owns(actor)
                || map::is_ours_or_attached(engine, actor)
        });
        if !pending.is_empty() {
            match self.on_game_thread("native_population", move |engine| {
                population::apply_now(engine, &pending)
            }) {
                Ok(applied) => {
                    let count = |action| applied.iter().filter(|a| a.2 == action).count();
                    debug!(
                        escondidos = count(super::NativeAction::Hide),
                        atravessaveis = count(super::NativeAction::Passable),
                        fora_de_cena = count(super::NativeAction::Clear),
                        devolvidos = count(super::NativeAction::Keep),
                        "população e barreiras do modo história tratadas"
                    );
                    self.population.mark_done(&applied);
                }
                Err(e) => debug!("personagens do modo história não tratados: {e:#}"),
            }
        }
        self.population.start_scan(&self.engine);
    }

    fn puppet_key(actor: Actor) -> PuppetKey {
        match actor {
            Actor::Player(id) => PuppetKey::Player(id),
            Actor::Entity(id) => PuppetKey::Entity(id),
        }
    }
}

/// Põe o jogador em `position`: perto, direto; longe, pelo teleporte do jogo (que espera o
/// chão carregar).
fn place_now(
    engine: &Engine,
    travel: Option<ObjectPtr>,
    actor: ObjectPtr,
    position: Vec3,
    yaw: f32,
) -> Result<()> {
    if !engine.is_live(actor) {
        bail!("o personagem local saiu do mundo");
    }
    let far = actor_position(actor).is_none_or(|p| p.distance(position) > NEARBY);
    match travel.filter(|t| far && engine.is_live(*t)) {
        Some(manager) => calls::travel_now(engine, manager, actor, position, yaw)?,
        None => {
            calls::set_pose_now(engine, actor, position, yaw, true)?;
        }
    }
    info!(?position, far, "posição do servidor aplicada");
    Ok(())
}

fn health_fraction(v: Vitals) -> f32 {
    if v.is_dead() || v.max_health <= 0.0 {
        0.0
    } else {
        (v.health / v.max_health).clamp(0.0, 1.0)
    }
}

/// Posição do ator (a do `RootComponent`).
fn actor_position(actor: ObjectPtr) -> Option<Vec3> {
    let root: usize = read_checked(actor + engine::actor::offsets::ROOT_COMPONENT)?;
    read_checked(root + engine::scene_component::offsets::RELATIVE_LOCATION).map(vec3)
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
        let phase = self.detect_phase();
        if phase != self.phase {
            info!(?phase, "fase do jogo mudou");
            self.phase = phase;
        }
        if phase == WorldPhase::InWorld {
            self.release_from_cinematic();
            self.clean_world();
        }
        phase
    }

    fn start_world(&mut self) -> Result<()> {
        self.remember_characters()?;
        let instance = self.game_instance.context("PhoenixGameInstance ausente")?;
        let root_level = self.root_level.context("mapa de abertura ausente")?;
        let title_seen = self.phase != WorldPhase::FrontEnd || self.created;
        let created = self.created;
        self.on_game_thread("start_world", move |engine| {
            entry::start_world_now(engine, instance, root_level, title_seen, created)
        })
    }

    fn open_creator(&mut self) -> Result<()> {
        self.remember_characters()?;
        entry::watch_creator(&self.engine)?;
        let root_level = self.root_level.context("mapa de abertura ausente")?;
        let _ = entry::take_creator_finished();
        self.on_game_thread("open_creator", move |engine| {
            entry::open_creator_now(engine, root_level)
        })
    }

    fn creator_finished(&mut self) -> bool {
        let finished = entry::take_creator_finished();
        self.created |= finished;
        finished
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
        let look = character.look.clone().map(|look| LookSpec { gender, look });
        let spawn = character.spawn;
        let ui_manager = self.engine.first_instance(phoenix::ui_manager::FULL_NAME);
        let name = character.name.clone();
        let travel = self.travel_manager();
        let known = self.known_characters.clone();
        self.created = false;
        self.entered_world = Some(Instant::now());
        self.on_game_thread("apply_character", move |engine| {
            if let Some(ui) = ui_manager
                && let Err(e) = entry::set_name_now(engine, ui, &name)
            {
                warn!("nome do personagem não aplicado: {e:#}");
            }
            if let (Some(ui), Some(house)) = (ui_manager, house) {
                let ok = entry::set_house_now(engine, ui, house)?;
                debug!(ok, house, "casa do servidor aplicada");
            }
            if let Some(look) = &look {
                calls::apply_look_now(engine, actor, look)?;
                info!("visual do servidor aplicado");
            }
            if let Some(spawn) = spawn {
                place_now(engine, travel, actor, spawn.position, spawn.yaw)?;
            }
            if let Some(known) = &known
                && let Err(e) = entry::forget_session_character_now(engine, known)
            {
                warn!("personagem temporário continua na lista local do jogo: {e:#}");
            }
            Ok(())
        })
    }

    fn capture_look(&mut self) -> Option<CreatedCharacter> {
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
        // No mapa de abertura também existe um personagem; a posição dele não é do mundo.
        if self.phase != WorldPhase::InWorld {
            return None;
        }
        let actor = self.find_local_player()?;
        let position = actor_position(actor)?;
        let root: usize = read_checked(actor + engine::actor::offsets::ROOT_COMPONENT)?;
        let rotation: FRotator =
            read_checked(root + engine::scene_component::offsets::RELATIVE_ROTATION)?;
        let (mode, velocity) = self.local_movement(actor);
        Some(PlayerState {
            seq: 0,
            position,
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
        self.map.flush(context);
    }

    fn on_world_unloaded(&mut self) {
        self.puppets.world_unloaded();
        self.population.world_unloaded();
        self.map.world_unloaded();
        self.spell_fx.clear();
        self.weather_presets = None;
        self.time_frozen = None;
        // Descarta feitiços capturados no mapa anterior.
        let _ = events::drain_casts();
    }

    fn clear_remotes(&mut self) {
        let context = self.local_player.filter(|p| self.engine.is_live(*p));
        self.puppets.clear(context);
        self.map.clear(context);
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
        let travel = self.travel_manager();
        let controller = self.player_controller();
        self.on_game_thread("teleport_local", move |engine| {
            place_now(engine, travel, actor, position, yaw)?;
            // A câmera olha para onde o servidor mandou (o yaw do ator sozinho não vira a
            // câmera: ela segue a rotação do controle).
            if let Some(controller) = controller.filter(|c| engine.is_live(*c))
                && let Err(e) = calls::set_control_yaw_now(engine, controller, yaw)
            {
                debug!("rotação do controle após o teleporte: {e:#}");
            }
            Ok(())
        })
    }

    fn poll_local_casts(&mut self) -> Vec<LocalCast> {
        let raw = events::drain_casts();
        if raw.is_empty() {
            return Vec::new();
        }
        let local = self.local_player;
        let mine: Vec<_> = raw
            .into_iter()
            .filter(|r| Some(r.caster) == local)
            .collect();
        if mine.is_empty() {
            return Vec::new();
        }
        let aim = self
            .player_controller()
            .and_then(|c| {
                read_checked::<FRotator>(c + engine::controller::offsets::CONTROL_ROTATION)
            })
            .map(rot3);
        let tools: Vec<_> = mine.iter().map(|r| r.tool).collect();
        let targets = self
            .on_game_thread("cast_targets", move |engine| {
                tools
                    .into_iter()
                    .map(|tool| calls::active_target_now(engine, tool))
                    .collect::<Result<Vec<_>>>()
            })
            .unwrap_or_else(|e| {
                debug!("alvo do feitiço indisponível: {e:#}");
                vec![0; mine.len()]
            });
        let puppets = &self.puppets;
        mine.iter()
            .zip(targets)
            .filter_map(|(r, target)| {
                spells::local_cast(&self.engine, r, target, aim, |a| puppets.key_of(a))
            })
            .collect()
    }

    fn game_locks(&mut self) -> Vec<GameLock> {
        let locks = locks::read_locks(&self.engine);
        if !self.locks_logged {
            self.locks_logged = true;
            match &locks {
                Some(l) => info!(
                    travas = l.len(),
                    fechadas = l.iter().filter(|l| l.locked).count(),
                    "lista de travas do jogo lida"
                ),
                None => warn!(
                    "lista de travas do jogo não lida (layout mudou?): só os nomes exatos do \
                     servidor serão liberados"
                ),
            }
        }
        locks.unwrap_or_default()
    }

    fn apply_loadout(&mut self, loadout: &Loadout) -> Result<()> {
        let player = self
            .find_local_player()
            .context("personagem local não está no mundo")?;
        let ui_manager = self
            .engine
            .first_instance(phoenix::ui_manager::FULL_NAME)
            .filter(|ptr| self.engine.is_live(*ptr))
            .context("UIManager ainda não está disponível")?;
        let loadout = loadout.clone();
        self.on_game_thread("apply_loadout", move |engine| {
            calls::apply_loadout_now(engine, player, ui_manager, &loadout)
        })
    }

    fn set_vitals(&mut self, actor: Actor, vitals: Vitals) {
        self.puppets
            .set_health(Self::puppet_key(actor), health_fraction(vitals));
    }

    fn on_attack(&mut self, actor: Actor) {
        self.puppets.attack(Self::puppet_key(actor), Instant::now());
    }

    fn set_local_vitals(&mut self, vitals: Vitals) {
        let Some(player) = self.local_player.filter(|_| hooks::is_installed()) else {
            return;
        };
        let engine = Arc::clone(&self.engine);
        hooks::run_on_game_thread(move || {
            if engine.is_live(player)
                && let Err(e) = calls::set_health_now(&engine, player, health_fraction(vitals))
            {
                debug!("barra de vida do jogo: {e:#}");
            }
        });
    }

    fn head_position(&self, actor: Actor) -> Option<Vec3> {
        /// Folga entre a cabeça e o nome.
        const GAP: f32 = 25.0;
        let actor = self.puppets.actor(Self::puppet_key(actor))?;
        let center = actor_position(actor)?;
        let half = calls::half_height(actor)?;
        Some(Vec3::new(center.x, center.y, center.z + half + GAP))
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
            self.keep_hud_drawing();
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

    fn spawn_map_objects(&mut self, requests: &[MapSpawnRequest]) {
        self.map.spawn(requests);
    }

    fn poll_map_spawns(&mut self) -> Vec<MapSpawnResult> {
        self.map.poll()
    }

    fn destroy_map_actor(&mut self, actor: MapActor) {
        self.map.destroy(actor);
    }

    fn apply_map_state(&mut self, actor: MapActor, kind: &MapObjectKind) {
        self.map.apply_state(actor, kind);
    }

    fn set_native_rules(&mut self, rules: &[NativeRule]) {
        info!(regras = rules.len(), "regras nativas do servidor recebidas");
        self.population.set_rules(rules);
    }

    fn begin_native_scan(&mut self, radius: f32) -> bool {
        let Some(origin) = self.find_local_player().and_then(actor_position) else {
            return false;
        };
        self.map.begin_scan(origin, radius)
    }

    fn poll_native_scan(&mut self) -> Option<Vec<NativeCandidate>> {
        let player = self.local_player;
        let pawn = self.controlled_pawn();
        let puppets = &self.puppets;
        self.map
            .poll_scan(|actor| Some(actor) == player || Some(actor) == pawn || puppets.owns(actor))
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
