//! Configuração do servidor (`config/server.toml`).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    /// Nome exibido na lista de servidores do launcher.
    pub name: String,
    /// Mensagem do dia, exibida ao entrar.
    pub motd: String,
    /// Endereço UDP de escuta.
    pub bind: SocketAddr,
    pub max_players: u16,
    /// Snapshots por segundo enviados aos clientes.
    pub tick_rate: u16,
    /// Senha opcional para entrar.
    pub password: Option<String>,
    /// Apelidos banidos (comparação sem diferenciar maiúsculas).
    pub banned_nicknames: Vec<String>,
    /// Diretório de dados persistentes (certificado TLS etc.).
    pub data_dir: PathBuf,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: "Servidor HLMP".into(),
            motd: "Bem-vindo a Hogwarts!".into(),
            bind: ([0, 0, 0, 0], hlmp_protocol::DEFAULT_PORT).into(),
            max_players: 16,
            tick_rate: 20,
            password: None,
            banned_nicknames: Vec::new(),
            data_dir: PathBuf::from("data"),
        }
    }
}

impl ServerConfig {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("não foi possível ler {}: {e}", path.display()))?;
        let config: Self = toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("configuração inválida em {}: {e}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.max_players >= 1, "max_players deve ser >= 1");
        anyhow::ensure!(
            (1..=60).contains(&self.tick_rate),
            "tick_rate deve estar entre 1 e 60"
        );
        anyhow::ensure!(!self.name.trim().is_empty(), "name não pode ser vazio");
        Ok(())
    }

    pub fn tls_dir(&self) -> PathBuf {
        self.data_dir.join("tls")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/server.example.toml");
        let config = ServerConfig::load(&path).unwrap();
        assert_eq!(config.bind.port(), hlmp_protocol::DEFAULT_PORT);
    }
}
