//! Eventos do jogo capturados no ProcessEvent.
//!
//! **Feitiço lançado (#19):** `Function Phoenix.SpellTool.OnCastSpell(AActor* Target,
//! FVector& Location, FVector& MuzzleLocation)` (evento `BlueprintEvent` do `ASpellTool`,
//! conferido no dump em `sdk/headers/Phoenix_classes.h`). O C++ do jogo dispara esse evento
//! por ProcessEvent quando um feitiço sai da varinha. O observador roda na game thread e só
//! **copia** valores crus (ponteiros, `FName`, vetor) para uma fila; a tradução (nome do
//! feitiço, quem lançou, alvo) acontece fora da game thread, em `game::ue_bridge`.

use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result};
use hlmp_sdk::engine::actor;
use hlmp_sdk::phoenix::spell_tool;
use hlmp_sdk::types::FVector;
use hlmp_sdk::ue::{FName, UObjectBase};

use super::memory::read_checked;
use super::{Engine, ObjectPtr, hooks};

/// Máximo de lançamentos guardados entre dois ticks do runtime.
const QUEUE_MAX: usize = 64;

/// Dados crus de um `OnCastSpell`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawCast {
    /// O `ASpellTool` que disparou o evento.
    pub tool: ObjectPtr,
    /// `UClass*` do `SpellTool` (ex.: `BP_IncendioSpell_C`).
    pub tool_class: ObjectPtr,
    /// `ASpellTool.DatabaseName`.
    pub database_name: FName,
    /// `AActor.Owner` e `AActor.Instigator` do `SpellTool` (quem lançou).
    pub owner: ObjectPtr,
    pub instigator: ObjectPtr,
    /// Parâmetro `Target` (pode ser nulo).
    pub target: ObjectPtr,
    /// Parâmetro `Location` (ponto mirado).
    pub location: FVector,
}

#[derive(Debug, Clone, Copy)]
struct CastOffsets {
    target: usize,
    location: usize,
}

static OFFSETS: OnceLock<CastOffsets> = OnceLock::new();
static CASTS: Mutex<Vec<RawCast>> = Mutex::new(Vec::new());

/// Passa a observar `SpellTool.OnCastSpell`.
pub fn install_cast_capture(engine: &Engine) -> Result<()> {
    let frame = engine.frame(&spell_tool::functions::ON_CAST_SPELL)?;
    let offsets = CastOffsets {
        target: frame.offset_of("Target")?,
        location: frame.offset_of("Location")?,
    };
    if frame.size_of("Target")? != 8 || frame.size_of("Location")? != 12 {
        anyhow::bail!("OnCastSpell com parâmetros de tamanho inesperado");
    }
    let _ = OFFSETS.set(offsets);
    engine.ensure_actor_hook();
    hooks::watch(frame.function, on_cast_spell, hooks::Phase::Pre)
        .context("observar SpellTool.OnCastSpell")
}

/// Observador (game thread): só copia valores.
fn on_cast_spell(this: usize, params: usize) {
    let Some(off) = OFFSETS.get() else {
        return;
    };
    let Some(header) = read_checked::<UObjectBase>(this) else {
        return;
    };
    let cast = RawCast {
        tool: this,
        tool_class: header.class_private as usize,
        database_name: read_checked(this + spell_tool::offsets::DATABASE_NAME).unwrap_or_default(),
        owner: read_checked(this + actor::offsets::OWNER).unwrap_or(0),
        instigator: read_checked(this + actor::offsets::INSTIGATOR).unwrap_or(0),
        target: read_checked(params + off.target).unwrap_or(0),
        location: read_checked(params + off.location).unwrap_or_default(),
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
