//! Configuração opcional do mod (`%LOCALAPPDATA%\hlmp\mod.toml`).
//!
//! Serve principalmente para **sobrescrever endereços** quando as assinaturas (padrões de
//! bytes) não forem encontradas após um patch do jogo. Os valores são RVAs (offset a partir
//! da base do `HogwartsLegacy.exe`). Veja `docs/mod-runtime.md` para como obtê-los.

use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModConfig {
    /// RVA do início de `FUObjectArray` (GUObjectArray, como o UE4SS exibe). O mod soma o
    /// offset de `ObjObjects` sozinho. Se `None`, usa varredura de assinatura.
    pub gobjects_rva: Option<u64>,
    /// RVA do `FNamePool`. Se `None`, usa varredura de assinatura.
    pub gnames_rva: Option<u64>,
    /// Índice de `UObject::ProcessEvent` na vtable (UE 4.27 costuma ser 0x44; **validar**).
    pub process_event_vtable_index: usize,
    /// Frequência do loop de sincronização (Hz).
    pub sync_rate: u32,
    /// Atraso de interpolação dos jogadores remotos (ms).
    pub interpolation_delay_ms: u64,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            gobjects_rva: None,
            gnames_rva: None,
            process_event_vtable_index: 0x44,
            sync_rate: 30,
            interpolation_delay_ms: 100,
        }
    }
}

impl ModConfig {
    /// Carrega `mod.toml` de `dir`, ou o padrão se não existir.
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        let path = dir.join("mod.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path)?;
        Ok(toml::from_str(&text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_overrides() {
        let c: ModConfig = toml::from_str("gobjects_rva = 0x8a1b2c0\nsync_rate = 20").unwrap();
        assert_eq!(c.gobjects_rva, Some(0x8a1b2c0));
        assert_eq!(c.sync_rate, 20);
        assert_eq!(c.process_event_vtable_index, 0x44);
    }
}
