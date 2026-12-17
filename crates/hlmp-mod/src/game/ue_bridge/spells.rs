//! Feitiços: detecção do lançamento local (#19) e efeito visual dos remotos (#22).
//!
//! - Local: `ue::events` observa `Phoenix.SpellTool.OnCastSpell`; aqui filtramos os do
//!   personagem local (`Owner`/`Instigator` do `SpellTool`) e traduzimos o alvo (boneco de
//!   jogador, boneco de entidade ou ponto).
//! - Remoto: só **visual**. Pegamos os efeitos `MuzzleFX2`/`ProjectileFiredFX2` do objeto
//!   padrão da classe do feitiço (`BP_<Nome>Spell_C`, herda de `Phoenix.SpellTool`) e os
//!   disparamos com `MultiFX2Manager.SpawnFX` no boneco de quem lançou. Não chamamos nada que
//!   aplique dano no jogo: dano é do servidor.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use hlmp_sdk::phoenix::spell_tool;
use tracing::{debug, info};

use super::puppets::PuppetKey;
use crate::sync::spells::{
    CastTarget, LocalCast, blueprint_cdo_name, cast_spell_name, effect_class_candidates,
};
use crate::ue::call::RawArray;
use crate::ue::events::RawCast;
use crate::ue::memory::read_checked;
use crate::ue::{Engine, ObjectPtr};

/// Quanto esperar antes de procurar de novo um feitiço cuja classe não estava carregada.
const FX_RETRY: Duration = Duration::from_secs(60);
/// Máximo de efeitos por lista (`MuzzleFX2`, `ProjectileFiredFX2`).
const MAX_FX_PER_LIST: usize = 2;

#[derive(Debug, Clone)]
struct CachedFx {
    assets: Vec<ObjectPtr>,
    at: Instant,
}

/// Efeitos visuais por `SpellInfo.effect`.
#[derive(Debug, Default)]
pub(super) struct SpellFx {
    cache: HashMap<String, CachedFx>,
}

impl SpellFx {
    /// Efeitos (`UMultiFX2_Base*`) do feitiço `effect`. Varre o GObjects na primeira vez
    /// (fora da game thread); falhas são lembradas por [`FX_RETRY`].
    pub fn assets(&mut self, engine: &Engine, effect: &str, now: Instant) -> Vec<ObjectPtr> {
        if let Some(cached) = self.cache.get(effect) {
            let fresh =
                !cached.assets.is_empty() || now.saturating_duration_since(cached.at) < FX_RETRY;
            if fresh && cached.assets.iter().all(|a| engine.is_live(*a)) {
                return cached.assets.clone();
            }
        }
        let assets = resolve(engine, effect);
        if assets.is_empty() {
            debug!(
                effect,
                "efeitos do feitiço não encontrados (classe não carregada?)"
            );
        } else {
            info!(
                effect,
                count = assets.len(),
                "efeitos do feitiço localizados"
            );
        }
        self.cache.insert(
            effect.to_owned(),
            CachedFx {
                assets: assets.clone(),
                at: now,
            },
        );
        assets
    }

    /// Troca de mapa: assets podem ter sido descarregados.
    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

fn resolve(engine: &Engine, effect: &str) -> Vec<ObjectPtr> {
    let Some(spell_tool_class) = engine.find_class(spell_tool::FULL_NAME) else {
        return Vec::new();
    };
    for candidate in effect_class_candidates(effect) {
        let Some(cdo_name) = blueprint_cdo_name(&candidate) else {
            continue;
        };
        let Some(cdo) = engine.find_object(&cdo_name) else {
            continue;
        };
        // SAFETY: `cdo` e a classe vieram do GObjects; `is_a` só lê a cadeia de classes.
        if !unsafe { engine.is_a(cdo, spell_tool_class) } {
            debug!(candidate = %candidate, "não é um SpellTool");
            continue;
        }
        let mut assets = Vec::new();
        for offset in [
            spell_tool::offsets::MUZZLE_FX2,
            spell_tool::offsets::PROJECTILE_FIRED_FX2,
        ] {
            let Some(array) = read_checked::<RawArray>(cdo + offset) else {
                continue;
            };
            if array.data == 0 || array.num <= 0 || array.num > 64 {
                continue;
            }
            let count = (array.num as usize).min(MAX_FX_PER_LIST);
            for i in 0..count {
                if let Some(fx) = read_checked::<usize>(array.data + i * 8)
                    && fx != 0
                    && engine.is_live(fx)
                    && !assets.contains(&fx)
                {
                    assets.push(fx);
                }
            }
        }
        if !assets.is_empty() {
            return assets;
        }
    }
    Vec::new()
}

/// Traduz um `OnCastSpell` do jogo. `None` se não foi o personagem local que lançou.
pub(super) fn local_cast(
    engine: &Engine,
    raw: &RawCast,
    local_player: ObjectPtr,
    key_of: impl Fn(ObjectPtr) -> Option<PuppetKey>,
) -> Option<LocalCast> {
    if raw.owner != local_player && raw.instigator != local_player {
        return None;
    }
    // SAFETY: FName copiado do SpellTool na game thread; o pool foi validado em Engine::init.
    let database = unsafe { engine.names.resolve(raw.database_name) };
    // SAFETY: a classe do SpellTool é um UClass do GObjects (lido no observador).
    let class = unsafe { engine.name_of(raw.tool_class) };
    let game_spell = cast_spell_name(database.as_deref(), class.as_deref())?;
    let target = match (raw.target, key_of(raw.target)) {
        (0, _) => point_or_none(raw),
        (_, Some(PuppetKey::Player(id))) => CastTarget::Player(id),
        (_, Some(PuppetKey::Entity(id))) => CastTarget::Entity(id),
        // Alvo que não é nosso (objeto do cenário): vale o ponto mirado.
        (_, None) => point_or_none(raw),
    };
    Some(LocalCast { game_spell, target })
}

fn point_or_none(raw: &RawCast) -> CastTarget {
    let l = raw.location;
    if l.x == 0.0 && l.y == 0.0 && l.z == 0.0
        || !(l.x.is_finite() && l.y.is_finite() && l.z.is_finite())
    {
        CastTarget::None
    } else {
        CastTarget::Point(hlmp_protocol::Vec3::new(l.x, l.y, l.z))
    }
}
