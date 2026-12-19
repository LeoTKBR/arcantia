//! Eventos do jogo capturados no ProcessEvent.
//!
//! **Feitiço lançado (#19):** `Function Phoenix.WandTool.OnActiveSpellToolChanged(ATool*
//! ActivatedSpell, ATool* DeactivatedSpell)`. Conferido no jogo: dispara a cada lançamento,
//! inclusive do mesmo feitiço repetido (`SpellTool.OnCastSpell`, apesar do nome, nunca passa pelo
//! ProcessEvent). O observador roda na game thread e só **copia** valores crus (ponteiros e
//! `FName`) para uma fila; a tradução (nome do feitiço, alvo) acontece em `game::ue_bridge`.

use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result};
use arcantia_sdk::engine::actor;
use arcantia_sdk::phoenix::{spell_tool, wand_tool};
use arcantia_sdk::ue::{FName, UObjectBase};

use super::memory::read_checked;
use super::{Engine, ObjectPtr, hooks};

/// Máximo de lançamentos guardados entre dois ticks do runtime.
const QUEUE_MAX: usize = 64;

/// Dados crus de um lançamento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawCast {
    /// O `ASpellTool` ativado.
    pub tool: ObjectPtr,
    /// `UClass*` do `SpellTool` (ex.: `BP_IncendioSpell_C`).
    pub tool_class: ObjectPtr,
    /// `ASpellTool.DatabaseName`.
    pub database_name: FName,
    /// Dono da varinha: quem lançou.
    pub caster: ObjectPtr,
}

/// Posição do parâmetro `ActivatedSpell`.
static ACTIVATED: OnceLock<usize> = OnceLock::new();
static CASTS: Mutex<Vec<RawCast>> = Mutex::new(Vec::new());

/// Passa a observar `WandTool.OnActiveSpellToolChanged`.
pub fn install_cast_capture(engine: &Engine) -> Result<()> {
    let frame = engine.frame(&wand_tool::functions::ON_ACTIVE_SPELL_TOOL_CHANGED)?;
    if frame.size_of("ActivatedSpell")? != 8 {
        anyhow::bail!("OnActiveSpellToolChanged com parâmetros de tamanho inesperado");
    }
    let _ = ACTIVATED.set(frame.offset_of("ActivatedSpell")?);
    engine.ensure_actor_hook();
    hooks::watch(frame.function, on_spell_activated, hooks::Phase::Pre)
        .context("observar WandTool.OnActiveSpellToolChanged")
}

/// Observador (game thread): só copia valores.
fn on_spell_activated(wand: usize, params: usize) {
    let Some(tool) = ACTIVATED
        .get()
        .and_then(|offset| read_checked::<usize>(params + offset))
        .filter(|tool| *tool != 0)
    else {
        return; // só desativou o anterior
    };
    let Some(header) = read_checked::<UObjectBase>(tool) else {
        return;
    };
    let cast = RawCast {
        tool,
        tool_class: header.class_private as usize,
        database_name: read_checked(tool + spell_tool::offsets::DATABASE_NAME).unwrap_or_default(),
        caster: read_checked(wand + actor::offsets::OWNER).unwrap_or(0),
    };
    if let Ok(mut q) = CASTS.try_lock()
        && q.len() < QUEUE_MAX
    {
        q.push(cast);
    }
}

/// Lançamentos desde a última chamada.
pub fn drain_casts() -> Vec<RawCast> {
    CASTS
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}
