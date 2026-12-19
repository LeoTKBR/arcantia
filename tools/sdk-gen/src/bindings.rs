//! Leitura de `sdk/bindings.toml`: a lista do que é exposto em `arcantia-sdk`.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    /// Classes (`Pacote.Nome`): geram constantes de offset e nomes de funções.
    #[serde(default)]
    pub classes: Vec<String>,
    /// Structs (`Pacote.Nome`): geram offsets e, se forem POD, um `#[repr(C)] struct`.
    #[serde(default)]
    pub structs: Vec<String>,
    /// Enums (`Pacote.Nome`): geram newtypes transparentes com constantes.
    #[serde(default)]
    pub enums: Vec<String>,
}

impl Bindings {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("não foi possível ler {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("TOML inválido em {}", path.display()))
    }
}
