//! Arquivo de "passagem de bastão" entre o launcher e o mod.
//!
//! O launcher grava um [`LaunchTicket`] em JSON (`%LOCALAPPDATA%\hlmp\session.json`) antes
//! de iniciar o jogo e injetar a DLL. O mod lê o arquivo ao iniciar e o apaga após o uso.
//! Usamos arquivo (e não variável de ambiente) porque a Steam pode relançar o executável,
//! perdendo o ambiente do processo filho.

use serde::{Deserialize, Serialize};

use crate::messages::Appearance;

/// Nome do arquivo dentro do diretório de dados local do HLMP.
pub const TICKET_FILE_NAME: &str = "session.json";

/// Validade do ticket em segundos (evita reconectar com um ticket antigo esquecido).
pub const TICKET_TTL_SECS: u64 = 10 * 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchTicket {
    /// Endereço `host:porta` do servidor.
    pub server_address: String,
    /// SHA-256 (hex) do certificado do servidor. `None` só é aceito em builds de desenvolvimento.
    pub cert_fingerprint: Option<String>,
    pub nickname: String,
    pub appearance: Appearance,
    pub password: Option<String>,
    /// Momento de criação (segundos desde UNIX_EPOCH).
    pub created_at: u64,
}

impl LaunchTicket {
    pub fn is_expired(&self, now_unix_secs: u64) -> bool {
        now_unix_secs.saturating_sub(self.created_at) > TICKET_TTL_SECS
    }
}
