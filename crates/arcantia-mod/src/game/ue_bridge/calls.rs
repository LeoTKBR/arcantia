//! Chamadas ao jogo que **só podem rodar na game thread** (ProcessEvent, escritas, spawn).
//!
//! Toda função aqui é chamada de dentro de `hooks::run_on_game_thread` (diretamente ou via
//! `UeBridge::on_game_thread`). Nomes de classes, funções, parâmetros e offsets vêm do SDK
//! gerado (conferidos no dump); parâmetros são resolvidos pela reflexão do jogo em runtime.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use arcantia_protocol::{AvatarPreset, AvatarSlot, CharacterLook, Vec3};
use arcantia_sdk::types::{
    EAutoPossessAI, ESaveBlockReason, ESpawnActorCollisionHandlingMethod, FQuat, FRotator,
    FTransform, FVector,
};
use arcantia_sdk::ue::containers::TMAP_SIZE;
use arcantia_sdk::ue::{FName, UObjectBase};
use arcantia_sdk::{engine, gamescheduler, multifx2, phoenix, weather};
use tracing::{debug, info};

use crate::game::{CreatedCharacter, server_gender};
use crate::sync::anim::{Clip, PuppetMotion, yaw_quat};
use crate::sync::loadout::Loadout;
use crate::ue::call::{RawArray, SoftPtrMap, UeString, read_u8_name_map};
use crate::ue::memory::{read_checked, write};
use crate::ue::{Engine, ObjectPtr, hooks};

/// Tamanho de `FScriptDelegate` (`FWeakObjectPtr` + `FName`).
const DELEGATE_SIZE: usize = 0x10;
/// Máximo de presets de clima lidos de `GetValidWeatherPresets`.
const MAX_WEATHER_PRESETS: i32 = 256;
/// Nome do "cadeado" de `Scheduler.StopTime` usado pelo ARCANTIA.
const TIME_LOCK_NAME: &str = "ARCANTIA";

pub(super) fn fvector(v: Vec3) -> FVector {
    FVector {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

pub(super) fn cdo(engine: &Engine, class_full: &str) -> Result<ObjectPtr> {
    engine
        .default_object(class_full)
        .with_context(|| format!("objeto padrão de {class_full} não encontrado"))
}

/// O que aplicar com `LoadLookFromArrays`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LookSpec {
    pub gender: u8,
    pub look: CharacterLook,
}

/// Aplica o visual do servidor ao personagem local: grava corpo e peças no estado do jogo (a
/// memória da sessão; o save local está bloqueado) e manda recarregar. Assim o visual continua
/// valendo quando o jogo remonta o personagem, como numa troca de roupa.
pub(super) fn apply_look_now(engine: &Engine, actor: ObjectPtr, spec: &LookSpec) -> Result<()> {
    use arcantia_sdk::customizablecharacter::customizable_character_component as ccc;
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let component = component_now(engine, actor, ccc::FULL_NAME)?;
    if component == 0 {
        bail!("personagem local sem CustomizableCharacterComponent");
    }
    let mut rig = engine.frame(&functions::SET_PLAYER_GENDER_RIG)?;
    rig.set::<u8>("NewGenderRig", spec.gender)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(manager, &mut rig) };

    let mut definitions = SoftPtrMap::default();
    for preset in &spec.look.presets {
        // SAFETY: game thread (contrato do módulo).
        let name = unsafe { engine.make_name(&preset.name) }?;
        let mut find = engine.frame(&functions::GET_AVATAR_PRESET_DEFINITION)?;
        find.set("PresetName", name)?;
        // SAFETY: game thread; função estática chamada no CDO.
        unsafe { engine.invoke(manager, &mut find) };
        definitions.push(preset.slot.game_index(), find.raw("ReturnValue")?)?;
    }
    let mut id = engine.frame(&ccc::functions::GET_CHARACTER_ID)?;
    // SAFETY: game thread; o componente pertence ao ator vivo.
    unsafe { engine.invoke(component, &mut id) };
    let mut save = engine.frame(&functions::SAVE_AVATAR_LOOK)?;
    save.set("RegistryId", id.get::<FName>("OutCharacterID")?)?;
    save.set_raw("AvatarPresetDefinitions", &definitions.as_tmap())?;
    let mut reload = engine.frame(&ccc::functions::RELOAD_CHARACTER)?;
    // SAFETY: game thread; `definitions` vive até o fim da chamada e o jogo só o lê
    // (referência constante).
    unsafe {
        engine.invoke(manager, &mut save);
        engine.invoke(component, &mut reload);
    }
    debug!(
        presets = ?spec.look.presets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        corpo = spec.gender,
        ok = save.get_bool("ReturnValue")?,
        "visual aplicado"
    );
    Ok(())
}

/// Veste um boneco com o visual de outro jogador: corpo pronto do mesmo tipo (com o uniforme
/// padrão) e, por cima, cada peça escolhida.
fn dress_look_now(engine: &Engine, component: ObjectPtr, spec: &LookSpec) -> Result<()> {
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    load_body_now(engine, component, default_body(Some(spec.gender)))?;
    let manager = cdo(engine, FULL_NAME)?;
    for preset in &spec.look.presets {
        // SAFETY: game thread (contrato do módulo).
        let name = unsafe { engine.make_name(&preset.name) }?;
        let mut load = engine.frame(&functions::LOAD_PRESET)?;
        load.set("CCC", component)?;
        load.set::<u8>("PresetType", preset.slot.game_index())?;
        load.set("PresetName", name)?;
        load.set_raw("OnCharacterLoadComplete", &[0u8; DELEGATE_SIZE])?;
        // SAFETY: game thread; função estática chamada no CDO.
        unsafe { engine.invoke(manager, &mut load) };
    }
    Ok(())
}

fn load_body_now(engine: &Engine, component: ObjectPtr, body: &str) -> Result<()> {
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    // SAFETY: game thread (contrato do módulo).
    let name = unsafe { engine.make_name(body) }?;
    let mut frame = engine.frame(&functions::LOAD_FULL_BODY_PRESET)?;
    frame.set("CCC", component)?;
    frame.set("PresetName", name)?;
    frame.set_raw("OnCharacterLoadComplete", &[0u8; DELEGATE_SIZE])?;
    // Sempre com o uniforme padrão: sem isto o corpo aparece sem roupa.
    frame.set_bool("bShowDefaultAvatarGear", true)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(manager, &mut frame) };
    Ok(())
}

/// `position` com a altura do chão logo abaixo (ou acima) dela. Sem chão carregado por perto,
/// devolve a própria `position`.
pub(super) fn on_ground_now(engine: &Engine, actor: ObjectPtr, position: Vec3) -> Vec3 {
    ground_height_now(engine, actor, position).map_or(position, |z| Vec3 { z, ..position })
}

/// Altura do centro do ator de pé no chão de `position`.
fn ground_height_now(engine: &Engine, actor: ObjectPtr, position: Vec3) -> Option<f32> {
    use engine::kismet_system_library::{FULL_NAME, functions};
    /// Procura o chão de 4 m acima a 30 m abaixo da posição do servidor.
    const ABOVE: f32 = 400.0;
    const BELOW: f32 = 3_000.0;
    /// `HitResult.ImpactPoint.Z`.
    const IMPACT_Z: usize = 0x18 + 8;

    let library = cdo(engine, FULL_NAME).ok()?;
    let mut trace = engine.frame(&functions::LINE_TRACE_SINGLE).ok()?;
    let at = |z: f32| FVector {
        x: position.x,
        y: position.y,
        z,
    };
    trace.set("WorldContextObject", actor).ok()?;
    trace.set("Start", at(position.z + ABOVE)).ok()?;
    trace.set("End", at(position.z - BELOW)).ok()?;
    // Canal 0 = visibilidade; o próprio ator é ignorado.
    trace.set_bool("bIgnoreSelf", true).ok()?;
    // SAFETY: game thread; função estática no CDO; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(library, &mut trace) };
    if !trace.get_bool("ReturnValue").ok()? {
        return None;
    }
    let hit = trace.raw("OutHit").ok()?;
    let ground = f32::from_le_bytes(hit.get(IMPACT_Z..IMPACT_Z + 4)?.try_into().ok()?);
    let height = ground + half_height(actor)?;
    height.is_finite().then_some(height)
}

/// Do centro do personagem até o topo (ou os pés), em cm. Só leitura.
pub(super) fn half_height(actor: ObjectPtr) -> Option<f32> {
    let capsule = read_checked::<usize>(actor + engine::character::offsets::CAPSULE_COMPONENT)
        .filter(|c| *c != 0)?;
    let half: f32 =
        read_checked(capsule + engine::capsule_component::offsets::CAPSULE_HALF_HEIGHT)?;
    let scale: FVector =
        read_checked(capsule + engine::scene_component::offsets::RELATIVE_SCALE3_D)?;
    let height = half * scale.z;
    (height.is_finite() && height > 0.0).then_some(height)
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

/// Vira o controle (e com ele a câmera) para `yaw` (`Controller.SetControlRotation`). Game
/// thread; controle vivo (conferido pelo chamador).
pub(super) fn set_control_yaw_now(engine: &Engine, controller: ObjectPtr, yaw: f32) -> Result<()> {
    let mut frame = engine.frame(&engine::controller::functions::SET_CONTROL_ROTATION)?;
    frame.set(
        "NewRotation",
        FRotator {
            pitch: 0.0,
            yaw,
            roll: 0.0,
        },
    )?;
    // SAFETY: game thread; o chamador conferiu que o controle está vivo.
    unsafe { engine.invoke(controller, &mut frame) };
    Ok(())
}

/// Lê o corpo e o visual do personagem local.
pub(super) fn capture_look_now(
    engine: &Engine,
    actor: ObjectPtr,
) -> Result<Option<CreatedCharacter>> {
    use phoenix::avatar_presets_manager::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let mut load = engine.frame(&functions::LOAD_AVATAR_PRESET_DEFINITIONS_FROM_SAVE_GAME_DB)?;
    load.set("Actor", actor)?;
    // SAFETY: game thread; o jogo preenche os parâmetros de saída no próprio quadro.
    unsafe { engine.invoke(manager, &mut load) };
    if !load.get_bool("ReturnValue")? {
        return Ok(None);
    }
    let gender = server_gender(load.get::<u8>("OutGender")?);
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
    debug!(
        presets = ?presets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ?gender,
        "visual lido do jogo"
    );
    Ok((!presets.is_empty()).then_some(CreatedCharacter {
        gender,
        look: CharacterLook { presets },
    }))
}

// ----- bonecos -----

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
    stop_physics_now(engine, finished)?;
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

/// Nome interno (índice, número) de um objeto, para saber se a memória ainda é dele. Só leitura.
pub(super) fn object_name(object: ObjectPtr) -> Option<(u32, u32)> {
    let name = read_checked::<UObjectBase>(object)?.name_private;
    Some((name.comparison_index, name.number))
}

/// Animações já localizadas, por esqueleto.
pub(super) type Clips = HashMap<(ObjectPtr, Clip), ObjectPtr>;

/// Esqueleto do modelo que o ator usa agora. Só leitura.
pub(super) fn skeleton_of(actor: ObjectPtr) -> Option<ObjectPtr> {
    let mesh = pointer(actor, engine::character::offsets::MESH)?;
    mesh_skeleton(mesh)
}

/// Esqueleto para o qual a animação foi feita. Só leitura.
pub(super) fn clip_skeleton(clip: ObjectPtr) -> Option<ObjectPtr> {
    pointer(clip, engine::animation_asset::offsets::SKELETON)
}

fn mesh_skeleton(mesh: ObjectPtr) -> Option<ObjectPtr> {
    pointer(mesh, engine::skinned_mesh_component::offsets::SKELETAL_MESH)
        .and_then(|model| pointer(model, engine::skeletal_mesh::offsets::SKELETON))
}

fn pointer(object: usize, offset: usize) -> Option<usize> {
    read_checked::<usize>(object + offset).filter(|p| *p != 0)
}

/// Animação para o esqueleto, com a mais parecida quando falta a pedida.
fn clip_for(clips: &Clips, skeleton: ObjectPtr, wanted: Clip) -> Option<(Clip, ObjectPtr)> {
    let order: &[Clip] = match wanted {
        Clip::Walk => &[Clip::Walk, Clip::Jog],
        Clip::Jog | Clip::Sprint => &[Clip::Sprint, Clip::Jog, Clip::Walk],
        _ => &[],
    };
    std::iter::once(&wanted)
        .chain(order)
        .chain(&[Clip::Idle])
        .find_map(|clip| Some((*clip, *clips.get(&(skeleton, *clip))?)))
}

/// `EManagedVisibilityPriority::Highest`.
pub(super) const HIGHEST_VISIBILITY_PRIORITY: u8 = 15;

/// Como vestir um boneco.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Dress {
    /// Como a classe nasce.
    AsIs,
    /// Visual criado por um jogador.
    Look(LookSpec),
    /// Personagem do jogo (`LeonaPeck`) ou corpo pronto (`BodyMale001`).
    Character(String),
}

/// Corpo pronto do jogo para quem não tem visual (valores de `EGenderEnum`: 1 = feminino).
pub(super) fn default_body(gender: Option<u8>) -> &'static str {
    match gender {
        Some(1) => "BodyFemale001",
        _ => "BodyMale001",
    }
}

/// Componente do ator pela classe (0 se não houver).
fn component_now(engine: &Engine, actor: ObjectPtr, class_full: &str) -> Result<ObjectPtr> {
    let class = engine
        .find_class(class_full)
        .with_context(|| format!("{class_full} não encontrada"))?;
    let mut frame = engine.frame(&engine::actor::functions::GET_COMPONENT_BY_CLASS)?;
    frame.set("ComponentClass", class)?;
    // SAFETY: game thread; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(actor, &mut frame) };
    frame.get("ReturnValue")
}

/// Veste o boneco. O carregamento das peças é assíncrono, por conta do jogo.
pub(super) fn dress_now(engine: &Engine, actor: ObjectPtr, dress: &Dress) -> Result<()> {
    use arcantia_sdk::customizablecharacter::customizable_character_component as ccc;

    if *dress == Dress::AsIs {
        return Ok(());
    }
    let component = component_now(engine, actor, ccc::FULL_NAME)?;
    if component == 0 {
        bail!("o ator não aceita personagem (sem CustomizableCharacterComponent)");
    }
    let name = match dress {
        Dress::AsIs => return Ok(()),
        Dress::Look(look) => return dress_look_now(engine, component, look),
        Dress::Character(name) if name.starts_with("Body") => {
            return load_body_now(engine, component, name);
        }
        Dress::Character(name) => name,
    };
    // SAFETY: game thread (contrato do módulo).
    let id = unsafe { engine.make_name(name) }?;
    let mut set = engine.frame(&ccc::functions::SET_CHARACTER_ID)?;
    set.set("InRegistryID", id)?;
    let mut reload = engine.frame(&ccc::functions::RELOAD_CHARACTER)?;
    // SAFETY: game thread; o componente pertence ao ator vivo.
    unsafe {
        engine.invoke(component, &mut set);
        engine.invoke(component, &mut reload);
    }
    Ok(())
}

/// Mostra o boneco. O jogo esconde os NPCs que o sistema de população dele não criou e ignora
/// `SetActorHiddenInGame`: quem decide é o pedido de maior prioridade neste gerenciador.
fn show_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    use arcantia_sdk::utilitiesruntime::managed_state_component::{FULL_NAME, functions};

    let manager = cdo(engine, FULL_NAME)?;
    let mut frame = engine.frame(&functions::BP_START_SETTING_HIDDEN_PRIORITIZED)?;
    frame.set("Actor", actor)?;
    frame.set_bool("IsHidden", false)?;
    frame.set::<u8>("Priority", HIGHEST_VISIBILITY_PRIORITY)?;
    frame.set("Provider", actor)?;
    // SAFETY: game thread; função estática chamada no CDO; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(manager, &mut frame) };
    Ok(())
}

/// Carrega a classe de um blueprint pelo caminho (`/Game/.../BP_X.BP_X_C`). Trava o jogo
/// enquanto lê do disco na primeira vez; depois só devolve a já carregada.
pub(super) fn load_class_now(engine: &Engine, path: &str) -> Result<ObjectPtr> {
    use engine::kismet_system_library::{FULL_NAME, functions};
    /// `TSoftClassPtr`: `FWeakObjectPtr` (8), etiqueta (4 + 4) e `FSoftObjectPath` (0x18).
    const PATH_OFFSET: usize = 0x10;

    let library = cdo(engine, FULL_NAME)?;
    let text = UeString::new(path);
    let mut make = engine.frame(&functions::MAKE_SOFT_CLASS_PATH)?;
    make.set("PathString", text.as_fstring())?;
    // SAFETY: game thread; função estática no CDO; `text` vive até o fim da chamada.
    unsafe { engine.invoke(library, &mut make) };
    let soft_path = make.raw("ReturnValue")?.to_vec();

    let mut load = engine.frame(&functions::LOAD_CLASS_ASSET_BLOCKING)?;
    let mut soft = vec![0u8; load.size_of("AssetClass")?];
    if soft.len() != PATH_OFFSET + soft_path.len() {
        bail!("TSoftClassPtr com tamanho inesperado ({})", soft.len());
    }
    // Referência fraca vazia: índice -1.
    soft[..4].copy_from_slice(&(-1i32).to_le_bytes());
    soft[PATH_OFFSET..].copy_from_slice(&soft_path);
    load.set_raw("AssetClass", &soft)?;
    // SAFETY: game thread; função estática no CDO; o parâmetro é uma cópia sem dono (o
    // caminho não tem subobjeto, então não há texto alocado).
    unsafe { engine.invoke(library, &mut load) };
    let class: ObjectPtr = load.get("ReturnValue")?;
    if class == 0 {
        bail!("{path} não existe nesta versão do jogo");
    }
    Ok(class)
}

/// Leva o jogador para longe com o teleporte do jogo, que espera o chão carregar antes de
/// soltar o personagem.
pub(super) fn travel_now(
    engine: &Engine,
    manager: ObjectPtr,
    actor: ObjectPtr,
    position: Vec3,
    yaw: f32,
) -> Result<()> {
    let mut frame =
        engine.frame(&phoenix::fast_travel_manager::functions::FAST_TRAVEL_TELEPORT_TO_XYZ)?;
    frame.set("X", position.x)?;
    frame.set("Y", position.y)?;
    frame.set("Z", position.z)?;
    let mut turn = engine.frame(&engine::actor::functions::K2_SET_ACTOR_ROTATION)?;
    turn.set(
        "NewRotation",
        FRotator {
            pitch: 0.0,
            yaw,
            roll: 0.0,
        },
    )?;
    turn.set_bool("bTeleportPhysics", true)?;
    // SAFETY: game thread; gerenciador e ator vivos (conferidos pelo chamador).
    unsafe {
        engine.invoke(manager, &mut frame);
        engine.invoke(actor, &mut turn);
    }
    Ok(())
}

/// Toca a animação do boneco. `false` = nenhuma serve no modelo (visual ainda carregando, ou
/// criatura sem animações localizadas).
fn play_clip_now(
    engine: &Engine,
    mesh: ObjectPtr,
    clips: &Clips,
    wanted: Clip,
    rate: f32,
) -> Result<bool> {
    use engine::skeletal_mesh_component::{functions, offsets};
    /// `EAnimationMode::AnimationSingleNode`.
    const SINGLE_NODE: u8 = 1;

    let Some((kind, clip)) = mesh_skeleton(mesh)
        .and_then(|skeleton| clip_for(clips, skeleton, wanted))
        .filter(|(_, clip)| engine.is_live(*clip))
    else {
        return Ok(false);
    };
    // `AnimationData` começa por `AnimToPlay`.
    let current = read_checked::<usize>(mesh + offsets::ANIMATION_DATA);
    let mode = read_checked::<u8>(mesh + offsets::ANIMATION_MODE);
    if current != Some(clip) || mode != Some(SINGLE_NODE) {
        let mut play = engine.frame(&functions::PLAY_ANIMATION)?;
        play.set("NewAnimToPlay", clip)?;
        // O golpe toca uma vez; o resto se repete.
        play.set_bool("bLooping", kind != Clip::Cast)?;
        // SAFETY: game thread; malha viva do boneco.
        unsafe { engine.invoke(mesh, &mut play) };
    }
    let mut pace = engine.frame(&functions::SET_PLAY_RATE)?;
    pace.set("Rate", rate)?;
    // SAFETY: game thread; malha viva do boneco.
    unsafe { engine.invoke(mesh, &mut pace) };
    Ok(true)
}

/// Mantém o boneco visível e animado. Atores que não são `Character` só ficam visíveis.
pub(super) fn apply_motion_now(
    engine: &Engine,
    actor: ObjectPtr,
    motion: PuppetMotion,
    clips: &Clips,
) {
    let hidden = engine::actor::offsets::B_HIDDEN;
    if read_checked::<u8>(actor + hidden.offset).is_some_and(|b| b & hidden.mask() != 0)
        && let Err(e) = show_now(engine, actor)
    {
        debug!("mostrar boneco: {e:#}");
    }
    let Some(character) = engine.find_class(engine::character::FULL_NAME) else {
        return;
    };
    // SAFETY: `actor` está vivo (conferido pelo chamador); `character` é UClass do GObjects.
    if !unsafe { engine.is_a(actor, character) } {
        return;
    }
    let component = |offset: usize| {
        read_checked::<usize>(actor + offset).filter(|p| *p != 0 && engine.is_live(*p))
    };
    if let Some(mesh) = component(engine::character::offsets::MESH) {
        match play_clip_now(engine, mesh, clips, motion.clip, motion.rate) {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => debug!("animação do boneco: {e:#}"),
        }
    }
    let Some(cmc) = component(engine::character::offsets::CHARACTER_MOVEMENT) else {
        return;
    };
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

/// Desliga a física própria do boneco: quem o move somos nós.
fn stop_physics_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    let class = engine::character_movement_component::FULL_NAME;
    let component = component_now(engine, actor, class)?;
    if component == 0 {
        return Ok(());
    }
    let mut frame =
        engine.frame(&engine::actor_component::functions::SET_COMPONENT_TICK_ENABLED)?;
    frame.set_bool("bEnabled", false)?;
    // SAFETY: game thread; componente do ator recém-criado.
    unsafe { engine.invoke(component, &mut frame) };
    Ok(())
}

// ----- vida -----

/// Estado de vida do personagem no jogo (`ObjectStateInfo`). 0 = o ator não tem.
fn state_info_now(engine: &Engine, actor: ObjectPtr) -> Result<ObjectPtr> {
    use phoenix::base_character::{FULL_NAME, functions};

    let class = engine
        .find_class(FULL_NAME)
        .with_context(|| format!("{FULL_NAME} não encontrada"))?;
    // SAFETY: ator vivo (conferido pelo chamador); `class` é um UClass do GObjects.
    if !unsafe { engine.is_a(actor, class) } {
        return Ok(0);
    }
    let mut frame = engine.frame(&functions::GET_OBJECT_STATE_INFO)?;
    // SAFETY: game thread; ator vivo da classe dona da função.
    unsafe { engine.invoke(actor, &mut frame) };
    frame.get("ReturnValue")
}

/// Liga/desliga o dano do próprio jogo. Com ele desligado as reações continuam, mas a vida só
/// muda pelo servidor.
pub(super) fn set_native_damage_now(
    engine: &Engine,
    actor: ObjectPtr,
    enabled: bool,
) -> Result<()> {
    let info = state_info_now(engine, actor)?;
    if info == 0 {
        return Ok(());
    }
    let mut frame =
        engine.frame(&phoenix::object_state_info::functions::SET_INVULNERABLE_TO_DAMAGE)?;
    frame.set_bool("Invulnerable", !enabled)?;
    // SAFETY: game thread; `info` é o estado do ator vivo.
    unsafe { engine.invoke(info, &mut frame) };
    Ok(())
}

/// Põe a vida do ator em `fraction` (0 a 1) do máximo dele no jogo, no mínimo 1 ponto: quem
/// derrota alguém é [`kill_now`].
pub(super) fn set_health_now(engine: &Engine, actor: ObjectPtr, fraction: f32) -> Result<()> {
    use phoenix::object_state_info::functions;

    let info = state_info_now(engine, actor)?;
    if info == 0 {
        return Ok(());
    }
    let mut max = engine.frame(&functions::GET_MAX_HEALTH)?;
    // SAFETY: game thread; `info` é o estado do ator vivo.
    unsafe { engine.invoke(info, &mut max) };
    let max: f32 = max.get("ReturnValue")?;
    if !max.is_finite() || max <= 0.0 {
        bail!("vida máxima implausível: {max}");
    }
    let mut set = engine.frame(&functions::SET_HEALTH)?;
    set.set("Amount", (max * fraction.clamp(0.0, 1.0)).max(1.0))?;
    set.set_bool("bIndicateHUD", false)?;
    // SAFETY: idem.
    unsafe { engine.invoke(info, &mut set) };
    Ok(())
}

/// Derrota o boneco com a morte do próprio jogo. Criaturas têm a morte delas; pessoas
/// (`ragdoll`) ficariam de pé, então caem pela física. Ator que não é NPC some direto.
pub(super) fn kill_now(engine: &Engine, actor: ObjectPtr, ragdoll: bool) -> Result<()> {
    use phoenix::npc_character::{FULL_NAME, functions};

    let is_npc = engine
        .find_class(FULL_NAME)
        // SAFETY: ator vivo (conferido pelo chamador); a classe veio do GObjects.
        .is_some_and(|class| unsafe { engine.is_a(actor, class) });
    if !is_npc {
        return destroy_now(engine, actor);
    }
    set_native_damage_now(engine, actor, true)?;
    let mut frame = engine.frame(&functions::KILL)?;
    // SAFETY: game thread; `actor` é um ANPC_Character vivo.
    unsafe { engine.invoke(actor, &mut frame) };
    match pointer(actor, engine::character::offsets::MESH) {
        Some(mesh) if ragdoll && engine.is_live(mesh) => ragdoll_now(engine, mesh),
        _ => Ok(()),
    }
}

/// Solta o corpo na física, sem animação.
fn ragdoll_now(engine: &Engine, mesh: ObjectPtr) -> Result<()> {
    use engine::{primitive_component, skeletal_mesh_component as skeletal};

    let mut profile = engine.frame(&primitive_component::functions::SET_COLLISION_PROFILE_NAME)?;
    // SAFETY: game thread.
    let name = unsafe { engine.make_name("Ragdoll") }?;
    profile.set("InCollisionProfileName", name)?;
    let mut simulate = engine.frame(&skeletal::functions::SET_ALL_BODIES_SIMULATE_PHYSICS)?;
    simulate.set_bool("bNewSimulate", true)?;
    let mut blend = engine.frame(&skeletal::functions::SET_ALL_BODIES_PHYSICS_BLEND_WEIGHT)?;
    blend.set("PhysicsBlendWeight", 1.0f32)?;
    // SAFETY: game thread; malha viva (conferida pelo chamador).
    unsafe {
        engine.invoke(mesh, &mut profile);
        engine.invoke(mesh, &mut simulate);
        engine.invoke(mesh, &mut blend);
    }
    Ok(())
}

// ----- feitiços do jogador -----

/// Abre as travas e equipa os feitiços (`sync::loadout`). Ordem conferida no jogo: abrir a trava,
/// carregar os feitiços na varinha e só então pôr na barra.
pub(super) fn apply_loadout_now(
    engine: &Engine,
    player: ObjectPtr,
    ui_manager: ObjectPtr,
    loadout: &Loadout,
) -> Result<()> {
    use phoenix::{
        biped_player, lock_manager_interface as locks, quick_action_manager as bar,
        ui_manager as ui, wand_tool as wand,
    };

    if !engine.is_live(player) {
        bail!("o personagem local saiu do mundo");
    }
    if !loadout.announce {
        // O jogo enfileira um aviso de tela cheia por feitiço.
        const QUIET: Duration = Duration::from_secs(3);
        let notice = &phoenix::phoenix_hud_widget::functions::ON_ADD_SPECIAL_ITEM_NOTIFICATION;
        hooks::mute(engine.frame(notice)?.function, QUIET);
    }
    let manager = cdo(engine, locks::FULL_NAME)?;
    for unlock in &loadout.unlocks {
        // SAFETY: game thread (contrato do módulo).
        let id = unsafe { engine.make_name(unlock) }?;
        let mut frame = engine.frame(&locks::functions::UNLOCK)?;
        frame.set("LockId", id)?;
        // SAFETY: game thread; função estática chamada no CDO.
        unsafe { engine.invoke(manager, &mut frame) };
    }
    if engine.is_live(ui_manager) {
        let mut tabs = engine.frame(&ui::functions::UNLOCK_ALL_PAUSE_MENU_TABS)?;
        // SAFETY: game thread; gerenciador vivo.
        unsafe { engine.invoke(ui_manager, &mut tabs) };
    }
    let wand_library = cdo(engine, wand::FULL_NAME)?;
    for function in [
        &wand::functions::LOAD_ALL_SLOTTED_SPELLS,
        &wand::functions::LOAD_ALL_ACCESSIBLE_SPELLS,
    ] {
        let mut load = engine.frame(function)?;
        load.set("InActor", player)?;
        // SAFETY: game thread; função estática no CDO; personagem vivo.
        unsafe { engine.invoke(wand_library, &mut load) };
    }
    let bar_library = cdo(engine, bar::FULL_NAME)?;
    let mut get = engine.frame(&bar::functions::GET)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(bar_library, &mut get) };
    let bar_manager: ObjectPtr = get.get("ReturnValue")?;
    if bar_manager == 0 || !engine.is_live(bar_manager) {
        bail!("QuickActionManager.Get() sem instância");
    }
    for slot in &loadout.slots {
        let name = UeString::new(&slot.spell);
        let mut put = engine.frame(&bar::functions::SLOT_SPELL_FROM_CODE)?;
        put.set("SpellID", name.as_fstring())?;
        put.set::<i32>("Slot", slot.slot.into())?;
        put.set::<i32>("Group", 0)?;
        // SAFETY: game thread; gerenciador vivo; `name` vive até o fim da chamada.
        unsafe { engine.invoke(bar_manager, &mut put) };
    }
    let mut shield = engine.frame(&biped_player::functions::SET_INVULNERABLE)?;
    shield.set_bool("bInInvulnerable", true)?;
    // SAFETY: game thread; `player` é o ABiped_Player vivo.
    unsafe { engine.invoke(player, &mut shield) };
    info!(
        travas = loadout.unlocks.len(),
        feiticos = ?loadout.slots,
        "travas e feitiços do servidor aplicados"
    );
    Ok(())
}

/// Ator em que o `SpellTool` está mirando (0 = nenhum).
pub(super) fn active_target_now(engine: &Engine, tool: ObjectPtr) -> Result<ObjectPtr> {
    if !engine.is_live(tool) {
        return Ok(0);
    }
    let mut frame = engine.frame(&phoenix::spell_tool::functions::GET_ACTIVE_TARGET)?;
    // SAFETY: game thread; `tool` é o ASpellTool vivo que acabou de ser ativado.
    unsafe { engine.invoke(tool, &mut frame) };
    frame.get("ReturnValue")
}

// ----- efeitos de feitiço -----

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

// ----- hora, clima e save (#27) -----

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
/// `frozen` vier, para/solta o relógio (`Scheduler.StopTime` com o cadeado "ARCANTIA").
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
/// `IsSaveGameBlocked()`.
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
