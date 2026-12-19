//! Configuração persistente do launcher (`%APPDATA%\arcantia\config\launcher.toml`).
//!
//! Nada sensível fica aqui: **nem senha nem token de sessão**. Só a lista de servidores, o
//! fingerprint aprendido no primeiro contato (TOFU) e o último usuário usado em cada um.

use std::path::PathBuf;

use arcantia_net::tls::normalize_fingerprint;
use arcantia_protocol::{Gender, House};
use serde::{Deserialize, Serialize};

/// Nome de um servidor recém-adicionado; trocado pelo nome anunciado no primeiro contato.
pub const NEW_SERVER_NAME: &str = "Novo servidor";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerEntry {
    pub name: String,
    /// Como o dono divulga: `host[:porta]` (formatos em `arcantia_protocol::address`).
    pub address: String,
    /// SHA-256 do certificado. Vazio = ainda não confiamos (será gravado no primeiro contato).
    pub fingerprint: String,
    /// Último usuário que entrou por este launcher (só para preencher o campo).
    pub username: String,
}

impl ServerEntry {
    pub fn new(name: &str, address: &str) -> Self {
        Self {
            name: name.into(),
            address: address.into(),
            ..Default::default()
        }
    }

    /// Fingerprint salvo e válido.
    pub fn pinned(&self) -> Option<String> {
        normalize_fingerprint(&self.fingerprint)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    /// Executável da raiz da instalação escolhida pelo jogador (senão, detecção automática).
    pub game_exe: Option<PathBuf>,
    /// Ao entrar na conta (ou criar o personagem), abre o jogo sozinho.
    pub auto_play: bool,
    pub servers: Vec<ServerEntry>,
    pub selected: Option<usize>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            game_exe: None,
            auto_play: true,
            servers: vec![ServerEntry::new(
                "Servidor local",
                &format!("127.0.0.1:{}", arcantia_protocol::DEFAULT_PORT),
            )],
            selected: Some(0),
        }
    }
}

impl LauncherConfig {
    fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "arcantia")
            .map(|d| d.config_dir().join("launcher.toml"))
    }

    pub fn load() -> Self {
        let Some(text) = Self::path().and_then(|p| std::fs::read_to_string(p).ok()) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("launcher.toml inválido, usando o padrão: {e}");
            Self::default()
        })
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

    pub fn selected_server(&self) -> Option<&ServerEntry> {
        self.selected.and_then(|i| self.servers.get(i))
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

/// Casas que o jogador pode escolher.
pub const HOUSES: [House; 4] = [
    House::Gryffindor,
    House::Hufflepuff,
    House::Ravenclaw,
    House::Slytherin,
];

pub fn gender_label(g: Gender) -> &'static str {
    match g {
        Gender::Unknown => "—",
        Gender::Male => "Bruxo",
        Gender::Female => "Bruxa",
    }
}

/// Tipos de corpo que o jogador pode escolher.
pub const GENDERS: [Gender; 2] = [Gender::Male, Gender::Female];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip() {
        let mut c = LauncherConfig::default();
        c.servers[0].username = "Alice".into();
        c.servers[0].fingerprint = "AB".repeat(32);
        let back: LauncherConfig = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.servers, c.servers);
        assert_eq!(
            back.selected_server().unwrap().pinned(),
            Some("ab".repeat(32))
        );
    }

    #[test]
    fn old_config_still_loads() {
        // Formato da versão anterior (apelido/casa no launcher): campos extras são ignorados.
        let old = r#"
            nickname = "Alice"
            house = "Gryffindor"
            gender = "Female"
            game_exe = 'C:\Jogos\HogwartsLegacy.exe'
            selected = 0
            [[servers]]
            name = "Local"
            address = "127.0.0.1:7777"
            fingerprint = ""
        "#;
        let c: LauncherConfig = toml::from_str(old).unwrap();
        assert_eq!(c.servers[0].pinned(), None);
        assert!(c.game_exe.is_some());
        assert!(c.auto_play, "sem o campo, a entrada automática fica ligada");
        let off: LauncherConfig = toml::from_str("auto_play = false").unwrap();
        assert!(!off.auto_play);
    }
}
