//! Arquivos de "passagem de bastão" entre o launcher e o mod, em `%LOCALAPPDATA%\arcantia\data\`.
//!
//! - [`LaunchTicket`] (`session.json`): gravado pelo launcher antes de iniciar o jogo e
//!   injetar a DLL. Contém o **token de sessão** obtido no login (nunca a senha). O mod lê
//!   ao iniciar e apaga depois de entrar no servidor.
//! - [`ModStatus`] (`mod-status.json`): gravado pelo mod a cada etapa; o launcher lê e mostra
//!   ao jogador (é a única forma de saber o que acontece dentro do jogo sem console).
//!
//! Usamos arquivo (e não variável de ambiente) porque a Steam pode relançar o executável,
//! perdendo o ambiente do processo filho.

use serde::{Deserialize, Serialize};

/// Nome do arquivo do ticket dentro do diretório de dados local do ARCANTIA.
pub const TICKET_FILE_NAME: &str = "session.json";

/// Nome do arquivo de status escrito pelo mod.
pub const STATUS_FILE_NAME: &str = "mod-status.json";

/// Validade do ticket em segundos (evita reconectar com um ticket antigo esquecido).
pub const TICKET_TTL_SECS: u64 = 10 * 60;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchTicket {
    /// Endereço `host:porta` do servidor de jogo (UDP).
    pub server_address: String,
    /// SHA-256 (hex) do certificado do servidor. `None` só é aceito em builds de desenvolvimento.
    pub cert_fingerprint: Option<String>,
    /// Nome da conta (apenas para exibição/log; a autoridade é o token).
    pub username: String,
    /// Token de sessão entregue pelo portal de contas.
    pub session_token: String,
    /// Momento de criação (segundos desde UNIX_EPOCH).
    pub created_at: u64,
}

impl std::fmt::Debug for LaunchTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchTicket")
            .field("server_address", &self.server_address)
            .field("cert_fingerprint", &self.cert_fingerprint)
            .field("username", &self.username)
            .field("session_token", &"<oculto>")
            .field("created_at", &self.created_at)
            .finish()
    }
}

impl LaunchTicket {
    pub fn is_expired(&self, now_unix_secs: u64) -> bool {
        now_unix_secs.saturating_sub(self.created_at) > TICKET_TTL_SECS
    }
}

/// Etapa em que o mod está dentro do jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModStage {
    /// DLL carregada; thread do mod iniciada.
    Loaded,
    /// Conectando ao servidor de jogo.
    Connecting,
    /// Entrou no servidor (recebeu `Welcome`).
    Connected,
    /// Procurando estruturas da engine (GObjects, FNamePool).
    WaitingEngine,
    /// Carregando o mundo (sem passar pelo menu).
    EnteringWorld,
    /// Conta nova: criador de personagem do jogo aberto.
    CreatingCharacter,
    /// Sincronizando com o servidor.
    Running,
    /// Sessão encerrada normalmente.
    Finished,
    /// Erro; veja `message` e `%LOCALAPPDATA%\arcantia\data\logs\mod.log`.
    Error,
}

/// Conteúdo de `mod-status.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModStatus {
    pub stage: ModStage,
    pub message: String,
    /// PID do processo do jogo (permite ao launcher ignorar status de execuções antigas).
    pub pid: u32,
    /// Segundos desde UNIX_EPOCH.
    pub updated_at: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_debug_hides_token() {
        let t = LaunchTicket {
            server_address: "1.2.3.4:7777".into(),
            cert_fingerprint: None,
            username: "Alice".into(),
            session_token: "segredo".into(),
            created_at: 0,
        };
        assert!(!format!("{t:?}").contains("segredo"));
        assert!(t.is_expired(TICKET_TTL_SECS + 1));
    }

    #[test]
    fn status_json_roundtrip() {
        let s = ModStatus {
            stage: ModStage::Connected,
            message: "ok".into(),
            pid: 42,
            updated_at: 1,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"Connected\""));
        assert_eq!(serde_json::from_str::<ModStatus>(&json).unwrap(), s);
    }
}
