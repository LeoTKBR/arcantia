//! Entrada no mundo do servidor sem passar por logos, menu e introdução.
//!
//! Sequência conferida no jogo real (conteúdo 1613387), na game thread e com o mapa de
//! abertura (`RootLevel`) vivo:
//!
//! 1. `SaveManager`: bloquear o save local;
//! 2. `PhoenixGameInstance.NewGame(bInIsIntro = false)`: zera o estado de jogo. O `true` que ele
//!    devolve **não** significa que viajou (idem `PlayOverland`);
//! 3. `PhoenixGameInstance.SetPlayingFromFrontend()`;
//! 4. `PhoenixGameInstance.PhoenixOpenLevel(RootLevel_C, "Overland", absoluta, "")`: a viagem.
//!
//! Funciona assim que o personagem do `RootLevel` existe, antes de qualquer tela, e sem nenhum
//! save no computador. Conta nova passa antes pelo criador do jogo
//! (`RootLevel_C.TransitionToAvatarCreator`), que só pode ser aberto com a tela de título
//! pronta: antes disso o jogo trava. `RootLevel_C.AvatarFinalized` avisa que o jogador
//! confirmou; viajar nesse momento substitui a introdução.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use arcantia_sdk::{persistentdata, phoenix, rootlevel};
use tracing::{debug, info, warn};

use super::calls::{block_saves_now, cdo};
use crate::ue::call::UeString;
use crate::ue::{Engine, ObjectPtr, hooks};

/// Mapa de abertura do jogo: logos, título, menu e criador de personagem.
pub(super) const FRONT_END_WORLD: &str = "RootLevel";
/// Mapa do mundo aberto.
const OPEN_WORLD: &str = "Overland";
/// Classes (nome curto) que denunciam cada tela.
pub(super) const ROOT_LEVEL_CLASS: &str = "RootLevel_C";
pub(super) const TITLE_WIDGET: &str = "UI_BP_StartPage_C";
pub(super) const CREATOR_WIDGET: &str = "UI_BP_AvatarCreator_C";
pub(super) const LOADING_WIDGET: &str = "UI_BP_NewLoadingScreen_C";
/// Índices de personagem local conferidos em `PersistentData`.
const MAX_LOCAL_CHARACTERS: i32 = 64;

static CREATOR_FINISHED: AtomicBool = AtomicBool::new(false);

/// Observador (game thread) de `RootLevel_C.AvatarFinalized`.
fn on_avatar_finalized(_this: usize, _params: usize) {
    CREATOR_FINISHED.store(true, Ordering::Release);
}

/// `true` uma vez por personagem confirmado.
pub(super) fn take_creator_finished() -> bool {
    CREATOR_FINISHED.swap(false, Ordering::AcqRel)
}

/// O jogador já passou pelas telas de primeira execução (idioma, contrato, brilho)?
fn has_ever_launched(engine: &Engine) -> Result<bool> {
    use persistentdata::persistent_data::{FULL_NAME, functions};

    let data = cdo(engine, FULL_NAME)?;
    let mut frame = engine.frame(&functions::HAS_EVER_LAUNCHED_GAME)?;
    // SAFETY: game thread (contrato do módulo); função estática chamada no CDO.
    unsafe { engine.invoke(data, &mut frame) };
    frame.get_bool("ReturnValue")
}

/// Índices de personagem em uso na lista local do jogador.
pub(super) fn local_characters_now(engine: &Engine) -> Result<Vec<i32>> {
    use persistentdata::persistent_data::{FULL_NAME, functions};

    let data = cdo(engine, FULL_NAME)?;
    let mut used = Vec::new();
    for id in 0..MAX_LOCAL_CHARACTERS {
        let mut frame = engine.frame(&functions::GET_IS_PLAYABLE_CHARACTER_USED)?;
        frame.set("CharacterID", id)?;
        // SAFETY: game thread; função estática chamada no CDO.
        unsafe { engine.invoke(data, &mut frame) };
        if frame.get_bool("ReturnValue")? {
            used.push(id);
        }
    }
    Ok(used)
}

/// Tira da lista local o personagem que o jogo criou só para esta sessão (o de verdade vive no
/// servidor). Nunca toca nos que já existiam (`known`).
pub(super) fn forget_session_character_now(engine: &Engine, known: &[i32]) -> Result<()> {
    use persistentdata::persistent_data::{FULL_NAME, functions};

    let data = cdo(engine, FULL_NAME)?;
    let mut current = engine.frame(&functions::GET_CURRENT_PLAYER_ID)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(data, &mut current) };
    let id: i32 = current.get("ReturnValue")?;
    if id < 0 || known.contains(&id) || !local_characters_now(engine)?.contains(&id) {
        return Ok(());
    }
    let mut remove = engine.frame(&functions::REMOVE_PLAYABLE_CHARACTER)?;
    remove.set("CharacterID", id)?;
    remove.set_bool("bSaveFileListAsync", true)?;
    // SAFETY: game thread; função estática chamada no CDO.
    unsafe { engine.invoke(data, &mut remove) };
    info!(
        id,
        ok = remove.get_bool("ReturnValue")?,
        "personagem temporário removido da lista local do jogo"
    );
    Ok(())
}

/// Viaja para o mundo aberto. `created` = acabou de sair do criador (o estado novo já existe).
pub(super) fn start_world_now(
    engine: &Engine,
    instance: ObjectPtr,
    root_level: ObjectPtr,
    title_seen: bool,
    created: bool,
) -> Result<()> {
    use phoenix::phoenix_game_instance::functions;

    // A tarefa pode ter esperado na fila enquanto o mapa trocava.
    if !engine.is_live(root_level) || !engine.is_live(instance) {
        bail!("o mapa de abertura não está mais carregado");
    }
    if !title_seen && !has_ever_launched(engine)? {
        bail!("primeira execução do jogo neste computador: conclua as telas iniciais");
    }
    if !block_saves_now(engine)? {
        warn!("o jogo não confirmou o bloqueio do save local");
    }
    if !created {
        let mut new_game = engine.frame(&functions::NEW_GAME)?;
        new_game.set_bool("bInIsIntro", false)?;
        // SAFETY: game thread; instância viva (conferida acima).
        unsafe { engine.invoke(instance, &mut new_game) };
    }
    let mut playing = engine.frame(&functions::SET_PLAYING_FROM_FRONTEND)?;
    // SAFETY: idem.
    unsafe { engine.invoke(instance, &mut playing) };

    // SAFETY: game thread (contrato do módulo).
    let level = unsafe { engine.make_name(OPEN_WORLD) }?;
    let options = UeString::new("");
    let mut open = engine.frame(&functions::PHOENIX_OPEN_LEVEL)?;
    open.set("WorldContextObject", root_level)?;
    open.set("LevelName", level)?;
    open.set_bool("bAbsolute", true)?;
    open.set("OPTIONS", options.as_fstring())?;
    // SAFETY: game thread; `root_level` vivo e `options` válida até o fim da chamada.
    unsafe { engine.invoke(instance, &mut open) };
    info!(created, "viagem para o mundo do servidor pedida");
    Ok(())
}

/// Passa a observar o fim do criador. Chame fora da game thread, com o `RootLevel` vivo.
pub(super) fn watch_creator(engine: &Engine) -> Result<()> {
    let finalized = engine.frame(&rootlevel::root_level_c::functions::AVATAR_FINALIZED)?;
    engine.ensure_actor_hook();
    hooks::watch(finalized.function, on_avatar_finalized, hooks::Phase::Pre)
        .context("observar RootLevel_C.AvatarFinalized")
}

/// Abre o criador de personagem do jogo. Só com a tela de título pronta.
pub(super) fn open_creator_now(engine: &Engine, root_level: ObjectPtr) -> Result<()> {
    if !engine.is_live(root_level) {
        bail!("o mapa de abertura não está mais carregado");
    }
    block_saves_now(engine)?;
    let mut frame =
        engine.frame(&rootlevel::root_level_c::functions::TRANSITION_TO_AVATAR_CREATOR)?;
    frame.set_bool("bCanBackOut", false)?;
    // SAFETY: game thread; `root_level` vivo (conferido acima).
    unsafe { engine.invoke(root_level, &mut frame) };
    info!("criador de personagem do jogo aberto");
    Ok(())
}

/// Devolve o controle ao jogador: sem a história, o jogo às vezes deixa o personagem preso em
/// modo de cutscene logo depois de um jogo novo.
pub(super) fn leave_cinematic_now(engine: &Engine, player: ObjectPtr) -> Result<()> {
    let mut frame =
        engine.frame(&phoenix::biped_player::functions::PUT_PLAYER_INTO_CINEMATIC_STATE)?;
    frame.set_bool("bFlag", false)?;
    frame.set_bool("bAlterAbilities", true)?;
    // SAFETY: game thread; o chamador conferiu que o personagem está vivo.
    unsafe { engine.invoke(player, &mut frame) };
    debug!("personagem tirado do modo de cutscene");
    Ok(())
}

/// Nome do personagem no jogo (legendas, menu). Sem isto aparece "FirstName LastName".
pub(super) fn set_name_now(engine: &Engine, ui_manager: ObjectPtr, name: &str) -> Result<()> {
    let (first, last) = name.split_once(' ').unwrap_or((name, ""));
    let (first, last) = (UeString::new(first), UeString::new(last));
    let mut frame =
        engine.frame(&phoenix::ui_manager::functions::SET_PLAYER_FIRST_AND_LAST_NAME)?;
    frame.set("PlayerFirstName", first.as_fstring())?;
    frame.set("PlayerLastName", last.as_fstring())?;
    // SAFETY: game thread; instância viva (conferida pelo chamador). Os textos vivem até o fim
    // da chamada e o jogo os copia.
    unsafe { engine.invoke(ui_manager, &mut frame) };
    Ok(())
}

/// Casa do jogador no estado do jogo (uniforme, salão comunal, falas).
pub(super) fn set_house_now(engine: &Engine, ui_manager: ObjectPtr, house: u8) -> Result<bool> {
    let mut frame = engine.frame(&phoenix::ui_manager::functions::SET_PLAYER_HOUSE_ENUM)?;
    frame.set::<u8>("House", house)?;
    // SAFETY: game thread; instância viva (conferida pelo chamador).
    unsafe { engine.invoke(ui_manager, &mut frame) };
    frame.get_bool("ReturnValue")
}
