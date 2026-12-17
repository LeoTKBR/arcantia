//! Chamadas ao jogo que **só podem rodar na game thread** (ProcessEvent, escritas, spawn).
//!
//! Toda função aqui é chamada de dentro de `hooks::run_on_game_thread` (diretamente ou via
//! `UeBridge::on_game_thread`). Nomes de classes, funções, parâmetros e offsets vêm do SDK
//! gerado (conferidos no dump); parâmetros são resolvidos pela reflexão do jogo em runtime.

use anyhow::{Context, Result, bail};
use hlmp_protocol::{AvatarPreset, AvatarSlot, CharacterLook, Vec3};
use hlmp_sdk::types::{
    EAutoPossessAI, ESaveBlockReason, ESpawnActorCollisionHandlingMethod, FQuat, FRotator,
    FTransform, FVector,
};
use hlmp_sdk::ue::FName;
use hlmp_sdk::ue::containers::TMAP_SIZE;
use hlmp_sdk::{engine, gamescheduler, multifx2, phoenix, weather};
use tracing::{debug, info};

use crate::sync::anim::{PuppetMotion, yaw_quat};
use crate::ue::call::{NameArray, RawArray, UeString, read_u8_name_map};
use crate::ue::memory::{read_checked, write};
use crate::ue::{Engine, ObjectPtr};

/// Tamanho de `FScriptDelegate` (`FWeakObjectPtr` + `FName`).
const DELEGATE_SIZE: usize = 0x10;
/// Máximo de presets de clima lidos de `GetValidWeatherPresets`.
const MAX_WEATHER_PRESETS: i32 = 256;
/// Nome do "cadeado" de `Scheduler.StopTime` usado pelo HLMP.
const TIME_LOCK_NAME: &str = "HLMP";

pub(super) fn fvector(v: Vec3) -> FVector {
    FVector {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

fn cdo(engine: &Engine, class_full: &str) -> Result<ObjectPtr> {
    engine
        .default_object(class_full)
        .with_context(|| format!("objeto padrão de {class_full} não encontrado"))
}

/// Executa `NewGame`/`ContinueGame` no `PhoenixGameInstance`.
pub(super) fn start_world_now(engine: &Engine, new_character: bool) -> Result<()> {
    use phoenix::phoenix_game_instance::{FULL_NAME, functions};

    let instance = engine
        .first_instance(FULL_NAME)
        .context("PhoenixGameInstance não encontrada")?;
    let has_save = {
        let mut frame = engine.frame(&functions::HAS_LOAD_SAVE_DATA)?;
        // SAFETY: game thread (contrato do módulo); instância viva do GObjects.
        unsafe { engine.invoke(instance, &mut frame) };
        frame.get_bool("ReturnValue")?
    };
    // O save local só serve de "palco" para a engine carregar o mundo: o personagem que vale
    // (visual, posição) é o do servidor, aplicado logo depois em `apply_character`.
    let (function, intro) = if new_character || !has_save {
        (&functions::NEW_GAME, Some(new_character))
    } else {
        (&functions::CONTINUE_GAME, None)
    };
    let mut frame = engine.frame(function)?;
    if let Some(intro) = intro {
        frame.set_bool("bInIsIntro", intro)?;
    }
    // SAFETY: game thread; instância viva.
    unsafe { engine.invoke(instance, &mut frame) };
    let ok = frame.get_bool("ReturnValue")?;
    info!(
        function = function.name,
        has_save, ok, "pedido para carregar o mundo"
    );
    if !ok {
        bail!("{} recusado pelo jogo", function.name);
    }
    Ok(())
}

/// `FName` da casa (`SocialEnumsBlueprintLibrary.GetHouseIDNameFromID`), para o
/// `HouseIDOverride` de `LoadLookFromArrays` (#7).
pub(super) fn house_name_now(engine: &Engine, house: u8) -> Result<FName> {
    use phoenix::social_enums_blueprint_library::{FULL_NAME, functions};

    let library = cdo(engine, FULL_NAME)?;
    let mut frame = engine.frame(&functions::GET_HOUSE_ID_NAME_FROM_ID)?;
    frame.set::<u8>("inID", house)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(library, &mut frame) };
    let name: FName = frame.get("ReturnValue")?;
    if name == FName::default() {
        bail!("GetHouseIDNameFromID({house}) devolveu None");
    }
    Ok(name)
}

/// O que aplicar com `LoadLookFromArrays`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LookSpec {
    pub gender: u8,
    pub look: CharacterLook,
    /// `HouseIds` do jogo (aplicado como `HouseIDOverride`), se configurado.
    pub house: Option<u8>,
}

/// Aplica um visual com `AvatarPresetsManager.LoadLookFromArrays` (local ou boneco).
pub(super) fn apply_look_now(engine: &Engine, actor: ObjectPtr, spec: &LookSpec) -> Result<()> {
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    // A ordem segue `EAvatarPresetType`; o jogo identifica o slot pelo próprio preset.
    let mut presets = spec.look.presets.clone();
    presets.sort_by_key(|p| p.slot.game_index());
    let names = presets
        .iter()
        .map(|p| {
            // SAFETY: game thread (contrato do módulo).
            unsafe { engine.make_name(&p.name) }
        })
        .collect::<Result<Vec<FName>>>()?;
    let house = match spec.house {
        Some(h) => match house_name_now(engine, h) {
            Ok(name) => name,
            Err(e) => {
                debug!("casa não aplicada: {e:#}");
                FName::default()
            }
        },
        // NAME_None (zeros): mantém a casa do estado do jogo.
        None => FName::default(),
    };
    let ids = NameArray(names);
    let gear = NameArray(Vec::new());
    let tags = UeString::new("");

    let mut frame = engine.frame(&functions::LOAD_LOOK_FROM_ARRAYS)?;
    frame.set("Actor", actor)?;
    frame.set::<u8>("Gender", spec.gender)?;
    frame.set("AvatarPresetIDs", ids.as_tarray())?;
    frame.set("GearAppearanceIDs", gear.as_tarray())?;
    frame.set("GearTags", tags.as_fstring())?;
    frame.set_raw("CharacterLoadComplete", &[0u8; DELEGATE_SIZE])?;
    frame.set("HouseIDOverride", house)?;
    // SAFETY: game thread; `ids`, `gear` e `tags` vivem até o fim da chamada.
    unsafe { engine.invoke(manager, &mut frame) };
    debug!(
        presets = presets.len(),
        house = ?spec.house,
        "visual aplicado"
    );
    Ok(())
}

/// Move o ator (`K2_SetActorLocationAndRotation`, sem varredura).
pub(super) fn set_pose_now(
    engine: &Engine,
    actor: ObjectPtr,
    position: Vec3,
    yaw: f32,
    teleport: bool,
) -> Result<bool> {
    let mut frame = engine.frame(&engine::actor::functions::K2_SET_ACTOR_LOCATION_AND_ROTATION)?;
    frame.set("NewLocation", fvector(position))?;
    frame.set(
        "NewRotation",
        FRotator {
            pitch: 0.0,
            yaw,
            roll: 0.0,
        },
    )?;
    frame.set_bool("bSweep", false)?;
    frame.set_bool("bTeleport", teleport)?;
    // SAFETY: game thread; o chamador conferiu que o ator está vivo.
    unsafe { engine.invoke(actor, &mut frame) };
    frame.get_bool("ReturnValue")
}

/// Lê o visual do personagem local.
pub(super) fn capture_look_now(engine: &Engine, actor: ObjectPtr) -> Result<Option<CharacterLook>> {
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let mut load = engine.frame(&functions::LOAD_AVATAR_PRESET_DEFINITIONS_FROM_SAVE_GAME_DB)?;
    load.set("Actor", actor)?;
    // SAFETY: game thread; o jogo preenche os parâmetros de saída no próprio quadro.
    unsafe { engine.invoke(manager, &mut load) };
    if !load.get_bool("ReturnValue")? {
        return Ok(None);
    }
    let definitions = load.raw("OutPresetNames")?.to_vec();
    if definitions.len() != TMAP_SIZE {
        bail!(
            "OutPresetNames com {} bytes (esperado TMap)",
            definitions.len()
        );
    }

    let mut names = engine.frame(&functions::GET_AVATAR_PRESET_NAMES)?;
    names.set_raw("AvatarPresetDefinitions", &definitions)?;
    // SAFETY: game thread; o mapa repassado é o que o próprio jogo acabou de preencher.
    unsafe { engine.invoke(manager, &mut names) };
    let pairs = read_u8_name_map(names.raw("ReturnValue")?)?;

    let mut presets = Vec::new();
    for (key, name) in pairs {
        let Some(slot) = AvatarSlot::from_game_index(key) else {
            debug!(key, "slot de visual desconhecido ignorado");
            continue;
        };
        // SAFETY: FName lido do mapa do jogo; o pool foi validado em Engine::init.
        let Some(text) = (unsafe { engine.names.resolve(name) }) else {
            continue;
        };
        if text != "None" {
            presets.push(AvatarPreset { slot, name: text });
        }
    }
    Ok((!presets.is_empty()).then_some(CharacterLook { presets }))
}

// ----- bonecos (#9–#13, #25) -----

fn transform(position: Vec3, yaw: f32, scale: f32) -> FTransform {
    let [x, y, z, w] = yaw_quat(yaw);
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    FTransform {
        rotation: FQuat { x, y, z, w },
        translation: fvector(position),
        _pad_0x1c: [0; 4],
        scale3_d: FVector { x: s, y: s, z: s },
        _pad_0x2c: [0; 4],
    }
}

/// Cria um boneco: `BeginDeferredActorSpawnFromClass` → desliga a IA → `FinishSpawningActor`.
///
/// Antes de terminar o spawn, se o ator for um `Pawn`, escrevemos `AutoPossessAI = Disabled`
/// e `AIControllerClass = nullptr`: o boneco não ganha cérebro próprio (quem o move somos nós).
pub(super) fn spawn_now(
    engine: &Engine,
    world_context: ObjectPtr,
    class: ObjectPtr,
    position: Vec3,
    yaw: f32,
    scale: f32,
    collision: bool,
) -> Result<ObjectPtr> {
    use engine::gameplay_statics::{FULL_NAME, functions};

    let statics = cdo(engine, FULL_NAME)?;
    let spawn_transform = transform(position, yaw, scale);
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

    if let Some(pawn) = engine.find_class(engine::pawn::FULL_NAME)
        // SAFETY: `actor` acabou de ser criado pela engine; `pawn` é um UClass do GObjects.
        && unsafe { engine.is_a(actor, pawn) }
    {
        // SAFETY: game thread; `actor` é um APawn recém-criado (ainda não terminou o spawn),
        // e os offsets vêm do SDK gerado (`Pawn.AutoPossessAI` u8, `Pawn.AIControllerClass`
        // ponteiro).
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
    set_collision_now(engine, finished, collision)?;
    Ok(finished)
}

pub(super) fn set_collision_now(engine: &Engine, actor: ObjectPtr, enabled: bool) -> Result<()> {
    let mut frame = engine.frame(&engine::actor::functions::SET_ACTOR_ENABLE_COLLISION)?;
    frame.set_bool("bNewActorEnableCollision", enabled)?;
    // SAFETY: game thread; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(actor, &mut frame) };
    Ok(())
}

pub(super) fn destroy_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    let mut frame = engine.frame(&engine::actor::functions::K2_DESTROY_ACTOR)?;
    // SAFETY: game thread; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(actor, &mut frame) };
    Ok(())
}

/// Escreve velocidade e modo no `CharacterMovementComponent` do boneco, para o Animation
/// Blueprint escolher a animação (#11). Atores sem `CharacterMovement` são ignorados.
pub(super) fn apply_motion_now(engine: &Engine, actor: ObjectPtr, motion: PuppetMotion) {
    let Some(character) = engine.find_class(engine::character::FULL_NAME) else {
        return;
    };
    // SAFETY: `actor` está vivo (conferido pelo chamador); `character` é UClass do GObjects.
    if !unsafe { engine.is_a(actor, character) } {
        return;
    }
    let Some(cmc) = read_checked::<usize>(actor + engine::character::offsets::CHARACTER_MOVEMENT)
        .filter(|p| *p != 0)
    else {
        return;
    };
    if !engine.is_live(cmc) {
        return;
    }
    // SAFETY: game thread; `cmc` é o UCharacterMovementComponent vivo do ator; offsets do SDK
    // (`MovementComponent.Velocity` FVector, `CharacterMovementComponent.MovementMode` u8).
    unsafe {
        write::<FVector>(
            cmc + engine::movement_component::offsets::VELOCITY,
            fvector(motion.velocity),
        );
        write::<u8>(
            cmc + engine::character_movement_component::offsets::MOVEMENT_MODE,
            motion.movement_mode,
        );
    }
}

// ----- efeitos de feitiço (#22) -----

/// `MultiFX2Manager.SpawnFX` com o efeito `fx` (um `UMultiFX2_Base*` do CDO do feitiço).
pub(super) fn spawn_fx_now(
    engine: &Engine,
    fx: ObjectPtr,
    target: ObjectPtr,
    instigator: ObjectPtr,
    location: Vec3,
    yaw: f32,
) -> Result<()> {
    use multifx2::multi_fx2_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let mut frame = engine.frame(&functions::SPAWN_FX)?;
    // `FMultiFX2Var` tem só o ponteiro `FX` (0x08 bytes no dump).
    frame.set("Var", fx)?;
    frame.set("Target", target)?;
    frame.set("Instigator", instigator)?;
    frame.set("Location", fvector(location))?;
    frame.set(
        "Rotation",
        FRotator {
            pitch: 0.0,
            yaw,
            roll: 0.0,
        },
    )?;
    // AttachPointName fica NAME_None.
    // SAFETY: game thread; `fx`, `target` e `instigator` conferidos vivos pelo chamador.
    unsafe { engine.invoke(manager, &mut frame) };
    Ok(())
}

// ----- hora, clima e save (#8, #27) -----

/// Hora do jogo (0–24) por `Scheduler.GetSimulatedHourBP/MinuteBP`.
pub(super) fn game_hour_now(engine: &Engine) -> Result<f32> {
    use gamescheduler::scheduler::{FULL_NAME, functions};

    let scheduler = cdo(engine, FULL_NAME)?;
    let mut hour = engine.frame(&functions::GET_SIMULATED_HOUR_BP)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(scheduler, &mut hour) };
    let mut minute = engine.frame(&functions::GET_SIMULATED_MINUTE_BP)?;
    // SAFETY: idem.
    unsafe { engine.invoke(scheduler, &mut minute) };
    let (h, m): (i32, i32) = (hour.get("ReturnValue")?, minute.get("ReturnValue")?);
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        bail!("hora do jogo implausível: {h}:{m}");
    }
    Ok(h as f32 + m as f32 / 60.0)
}

/// Instância do `Scheduler` (`Scheduler.Get()`).
fn scheduler_instance(engine: &Engine) -> Result<ObjectPtr> {
    use gamescheduler::scheduler::{FULL_NAME, functions};

    let scheduler = cdo(engine, FULL_NAME)?;
    let mut get = engine.frame(&functions::GET)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(scheduler, &mut get) };
    let instance: ObjectPtr = get.get("ReturnValue")?;
    if instance == 0 || !engine.is_live(instance) {
        bail!("Scheduler.Get() sem instância");
    }
    Ok(instance)
}

/// Avança o relógio do jogo até `hours:minutes` (`Scheduler.AdvanceTimeTo`) e, se
/// `frozen` vier, para/solta o relógio (`Scheduler.StopTime` com o cadeado "HLMP").
pub(super) fn set_time_now(
    engine: &Engine,
    hours: i32,
    minutes: i32,
    frozen: Option<bool>,
) -> Result<()> {
    use gamescheduler::scheduler::functions;

    let instance = scheduler_instance(engine)?;
    let mut advance = engine.frame(&functions::ADVANCE_TIME_TO)?;
    advance.set::<i32>("InDays", 0)?;
    advance.set::<i32>("InHours", hours)?;
    advance.set::<i32>("InMinutes", minutes)?;
    advance.set::<i32>("InSeconds", 0)?;
    // SAFETY: game thread; instância viva (conferida em `scheduler_instance`).
    unsafe { engine.invoke(instance, &mut advance) };
    if let Some(stop) = frozen {
        // SAFETY: game thread (contrato do módulo).
        let lock = unsafe { engine.make_name(TIME_LOCK_NAME) }?;
        let mut frame = engine.frame(&functions::STOP_TIME)?;
        frame.set_bool("InStop", stop)?;
        frame.set("InLockName", lock)?;
        // SAFETY: game thread; instância viva.
        unsafe { engine.invoke(instance, &mut frame) };
    }
    info!(hours, minutes, ?frozen, "hora do servidor aplicada");
    Ok(())
}

/// Presets de clima válidos no mapa atual (`WeatherMasterComponent.GetValidWeatherPresets`).
///
/// O `TArray` de saída é alocado pelo jogo e não é devolvido ao alocador dele (vazamento
/// pequeno); por isso a ponte guarda o resultado por mapa.
pub(super) fn weather_presets_now(
    engine: &Engine,
    world_context: ObjectPtr,
) -> Result<Vec<String>> {
    use weather::weather_master_component::{FULL_NAME, functions};

    let component = cdo(engine, FULL_NAME)?;
    let mut frame = engine.frame(&functions::GET_VALID_WEATHER_PRESETS)?;
    frame.set("WorldContextObject", world_context)?;
    // SAFETY: game thread; função estática; contexto vivo (conferido pelo chamador).
    unsafe { engine.invoke(component, &mut frame) };
    let array: RawArray = frame.get("WeatherPresets")?;
    if array.data == 0 || array.num <= 0 {
        return Ok(Vec::new());
    }
    let count = array.num.min(MAX_WEATHER_PRESETS) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let Some(name) = read_checked::<FName>(array.data + i * core::mem::size_of::<FName>())
        else {
            break;
        };
        // SAFETY: FName lido do array que o jogo acabou de preencher.
        if let Some(text) = unsafe { engine.names.resolve(name) } {
            out.push(text);
        }
    }
    Ok(out)
}

/// Força o clima (`WeatherMasterComponent.SetOverrideWeather`, transição gradual).
pub(super) fn set_weather_now(
    engine: &Engine,
    world_context: ObjectPtr,
    preset: &str,
) -> Result<()> {
    use weather::weather_master_component::{FULL_NAME, functions};

    let component = cdo(engine, FULL_NAME)?;
    // SAFETY: game thread (contrato do módulo).
    let name = unsafe { engine.make_name(preset) }?;
    let mut frame = engine.frame(&functions::SET_OVERRIDE_WEATHER)?;
    frame.set("WorldContextObject", world_context)?;
    frame.set("NewOverrideWeather", name)?;
    frame.set_bool("bInstantChange", false)?;
    // SAFETY: game thread; função estática; contexto vivo.
    unsafe { engine.invoke(component, &mut frame) };
    info!(preset, "clima do servidor aplicado");
    Ok(())
}

/// Garante o bloqueio do save local (`SaveManager.AddBlockRequest`) e devolve
/// `IsSaveGameBlocked()` (#8).
pub(super) fn block_saves_now(engine: &Engine) -> Result<bool> {
    use phoenix::save_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let is_blocked = |engine: &Engine| -> Result<bool> {
        let mut frame = engine.frame(&functions::IS_SAVE_GAME_BLOCKED)?;
        // SAFETY: game thread; função estática chamada no CDO.
        unsafe { engine.invoke(manager, &mut frame) };
        frame.get_bool("ReturnValue")
    };
    if is_blocked(engine)? {
        return Ok(true);
    }
    let mut add = engine.frame(&functions::ADD_BLOCK_REQUEST)?;
    add.set::<u8>("Reason", ESaveBlockReason::BLOCK_SAVE_UNKNOWN.0)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(manager, &mut add) };
    is_blocked(engine)
}
