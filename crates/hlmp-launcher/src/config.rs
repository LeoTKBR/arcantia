//! Configuração persistente do launcher (`%APPDATA%\hlmp\config\launcher.toml`).

use std::path::PathBuf;

use hlmp_protocol::{Gender, House};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEntry {
    pub name: String,
    /// `host[:porta]`.
    pub address: String,
    /// SHA-256 do certificado (exibido no log do servidor ao iniciar).
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub nickname: String,
    pub house: House,
    pub gender: Gender,
    /// Caminho do `HogwartsLegacy.exe` (raiz da instalação).
    pub game_exe: PathBuf,
    pub servers: Vec<ServerEntry>,
    pub selected: Option<usize>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            nickname: String::new(),
            house: House::Unknown,
            gender: Gender::Unknown,
            game_exe: PathBuf::from(
                r"C:\Program Files (x86)\Steam\steamapps\common\Hogwarts Legacy\HogwartsLegacy.exe",
            ),
            servers: vec![ServerEntry {
                name: "Servidor local".into(),
                address: format!("127.0.0.1:{}", hlmp_protocol::DEFAULT_PORT),
                fingerprint: String::new(),
            }],
            selected: Some(0),
        }
    }
}

impl LauncherConfig {
    fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "hlmp").map(|d| d.config_dir().join("launcher.toml"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path()
            .ok_or_else(|| anyhow::anyhow!("diretório de configuração indisponível"))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, toml::to_string_pretty(self)?)?;
        Ok(())
    }
}

pub fn house_label(h: House) -> &'static str {
    match h {
        House::Unknown => "—",
        House::Gryffindor => "Grifinória",
        House::Hufflepuff => "Lufa-Lufa",
        House::Ravenclaw => "Corvinal",
        House::Slytherin => "Sonserina",
    }
}

pub const HOUSES: [House; 5] = [
    House::Unknown,
    House::Gryffindor,
    House::Hufflepuff,
    House::Ravenclaw,
    House::Slytherin,
];

pub fn gender_label(g: Gender) -> &'static str {
    match g {
        Gender::Unknown => "—",
        Gender::Male => "Masculino",
        Gender::Female => "Feminino",
    }
}

pub const GENDERS: [Gender; 3] = [Gender::Unknown, Gender::Male, Gender::Female];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip() {
        let c = LauncherConfig {
            nickname: "Alice".into(),
            ..Default::default()
        };
        let back: LauncherConfig = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.nickname, "Alice");
        assert_eq!(back.servers, c.servers);
    }
}
