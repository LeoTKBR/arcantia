//! O que um mod pode fazer. Ler é livre; mudar algo ou falar com os jogadores exige permissão.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::manifest::{Format, Manifest};
use crate::config::ModsConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Permission {
    Chat,
    ChatFilter,
    Commands,
    World,
    Items,
    Npcs,
    PlayersKick,
    Storage,
    Map,
}

impl Permission {
    pub const ALL: [Self; 9] = [
        Self::Chat,
        Self::ChatFilter,
        Self::Commands,
        Self::World,
        Self::Items,
        Self::Npcs,
        Self::PlayersKick,
        Self::Storage,
        Self::Map,
    ];

    /// Como aparece no `mod.toml` e no `server.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::ChatFilter => "chat.filter",
            Self::Commands => "commands",
            Self::World => "world",
            Self::Items => "items",
            Self::Npcs => "npcs",
            Self::PlayersKick => "players.kick",
            Self::Storage => "storage",
            Self::Map => "map",
        }
    }

    /// Para o painel.
    pub fn description(self) -> &'static str {
        match self {
            Self::Chat => "enviar mensagens aos jogadores",
            Self::ChatFilter => "cancelar ou alterar mensagens e comandos dos jogadores",
            Self::Commands => "criar comandos",
            Self::World => "mudar a hora e o clima",
            Self::Items => "dar e tirar itens e ouro",
            Self::Npcs => "criar e remover criaturas e NPCs",
            Self::PlayersKick => "expulsar jogadores",
            Self::Storage => "guardar dados no banco",
            Self::Map => "teleportar jogadores e abrir, fechar ou trancar portas do mapa",
        }
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Permission> for String {
    fn from(p: Permission) -> Self {
        p.as_str().to_owned()
    }
}

impl TryFrom<String> for Permission {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == name)
            .ok_or_else(|| {
                let all: Vec<_> = Self::ALL.iter().map(|p| p.as_str()).collect();
                format!(
                    "permissão desconhecida: \"{name}\" (existem: {})",
                    all.join(", ")
                )
            })
    }
}

/// Permissões em vigor: o que o mod declara, limitado pelo que o dono libera. Um recurso
/// compatível não declara nada; vale só o que o dono escreveu.
pub fn effective(manifest: &Manifest, config: &ModsConfig) -> BTreeSet<Permission> {
    let allowed = config.permissions.get(&manifest.id);
    match (manifest.format, allowed) {
        (Format::Native, None) => manifest.permissions.clone(),
        (Format::Native, Some(allowed)) => manifest
            .permissions
            .iter()
            .filter(|p| allowed.contains(p))
            .copied()
            .collect(),
        (Format::Compat, allowed) => allowed.into_iter().flatten().copied().collect(),
    }
}

/// Por que falta a permissão e onde consertar.
pub fn missing(manifest: &Manifest, permission: Permission) -> String {
    let id = &manifest.id;
    match manifest.format {
        Format::Native if !manifest.permissions.contains(&permission) => format!(
            "falta a permissão \"{permission}\": acrescente-a em permissions, no mod.toml de \"{id}\""
        ),
        Format::Native => format!(
            "o dono do servidor não liberou \"{permission}\" para \"{id}\" ([mods.permissions] no \
             server.toml)"
        ),
        Format::Compat => format!(
            "falta a permissão \"{permission}\": o dono do servidor libera em [mods.permissions] no \
             server.toml (\"{id}\" = [\"{permission}\"])"
        ),
    }
}
