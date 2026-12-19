//! Portal de contas: cadastro, login e status do servidor, sobre **TCP + TLS**.
//!
//! O jogo (posição a cada tick, eventos) usa QUIC sobre UDP, que é o caminho rápido. O portal de contas
//! trata do que não precisa de baixa latência: uma requisição, uma resposta, fecha a conexão.
//!
//! - Porta: [`accounts_port`] (porta do jogo + 1; padrão TCP 7778).
//! - Enquadramento: o mesmo do stream de controle (`u32 LE` + payload postcard, ver
//!   [`crate::codec::encode_frame`]).
//! - TLS: o mesmo certificado autoassinado do servidor de jogo (mesmo fingerprint).
//!
//! Fluxo do launcher: `Status` → `Register` (uma vez) → `Login` → recebe [`LoginGrant`] →
//! (conta nova) `CreateCharacter` → grava o token no ticket → o mod apresenta o token no
//! [`crate::Hello`].
//!
//! Mesmas regras de compatibilidade do resto do protocolo (postcard: variantes no final).

use serde::{Deserialize, Serialize};

use crate::character::Character;
use crate::messages::{Gender, House, ServerStatus};

/// Porta TCP padrão do portal de contas.
pub const DEFAULT_ACCOUNTS_PORT: u16 = crate::DEFAULT_PORT + 1;

/// Porta do portal de contas para um servidor de jogo em `game_port`.
pub fn accounts_port(game_port: u16) -> u16 {
    game_port.saturating_add(1)
}

/// Validade de um token de sessão (segundos).
pub const SESSION_TTL_SECS: u64 = 24 * 60 * 60;

/// Requisição do launcher ao portal de contas (uma por conexão).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountRequest {
    /// Deve ser igual a [`crate::PROTOCOL_VERSION`] para `Register`/`Login`. `Status` é
    /// respondido sempre (o launcher compara a versão do status).
    pub protocol_version: u16,
    pub action: AccountAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountAction {
    Status,
    Register(Registration),
    Login(Credentials),
    /// Cria o personagem da conta (uma vez). Exige um token de login válido.
    CreateCharacter(CharacterCreation),
}

/// Escolhas feitas no launcher ao criar o personagem. O nome é sempre o da conta.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterCreation {
    pub session_token: String,
    pub house: House,
    pub gender: Gender,
}

impl std::fmt::Debug for CharacterCreation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CharacterCreation")
            .field("session_token", &"<oculto>")
            .field("house", &self.house)
            .field("gender", &self.gender)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    /// Nome da conta. É também o apelido exibido no jogo.
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for Credentials {
    // Nunca imprimir a senha em logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"<oculta>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registration {
    pub credentials: Credentials,
    /// Código de convite, quando o servidor exige ([`ServerStatus::invite_required`]).
    pub invite_code: Option<String>,
}

/// Resposta do portal de contas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AccountResponse {
    Status(ServerStatus),
    Registered { username: String },
    LoggedIn(LoginGrant),
    Error(AccountError),
    CharacterCreated(Character),
}

/// Sessão concedida no login.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginGrant {
    /// Nome da conta como foi cadastrado (maiúsculas preservadas).
    pub username: String,
    /// Token opaco (64 caracteres hexadecimais). O servidor guarda apenas o hash SHA-256.
    pub session_token: String,
    /// Expiração (segundos desde UNIX_EPOCH).
    pub expires_at: u64,
    /// Personagem da conta. `None` = conta nova: o launcher mostra a criação.
    pub character: Option<Character>,
}

impl std::fmt::Debug for LoginGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginGrant")
            .field("username", &self.username)
            .field("session_token", &"<oculto>")
            .field("expires_at", &self.expires_at)
            .field("character", &self.character)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountError {
    VersionMismatch {
        server: u16,
        client: u16,
    },
    InvalidUsername(String),
    InvalidPassword(String),
    UsernameTaken,
    /// Usuário inexistente ou senha errada (de propósito não diz qual dos dois).
    InvalidCredentials,
    RegistrationClosed,
    InvalidInviteCode,
    TooManyAttempts {
        retry_after_secs: u32,
    },
    Banned,
    /// Falha interna (banco fora do ar etc.). Detalhes só no log do servidor.
    Unavailable,
    /// Token ausente/expirado (faça login de novo).
    InvalidSession,
    CharacterExists,
    InvalidCharacter(String),
    /// Conta bloqueada temporariamente por excesso de senhas erradas.
    AccountLocked {
        retry_after_secs: u32,
    },
}

impl std::fmt::Display for AccountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VersionMismatch { server, client } => write!(
                f,
                "versão incompatível (servidor {server}, launcher {client}) — atualize o ARCANTIA"
            ),
            Self::InvalidUsername(why) => write!(f, "nome de usuário inválido: {why}"),
            Self::InvalidPassword(why) => write!(f, "senha inválida: {why}"),
            Self::UsernameTaken => f.write_str("este nome de usuário já está cadastrado"),
            Self::InvalidCredentials => f.write_str("usuário ou senha incorretos"),
            Self::RegistrationClosed => f.write_str("este servidor não aceita novos cadastros"),
            Self::InvalidInviteCode => f.write_str("código de convite incorreto"),
            Self::TooManyAttempts { retry_after_secs } => write!(
                f,
                "muitas tentativas; aguarde {retry_after_secs}s e tente de novo"
            ),
            Self::Banned => f.write_str("esta conta está banida neste servidor"),
            Self::Unavailable => f.write_str("servidor indisponível no momento; tente mais tarde"),
            Self::InvalidSession => f.write_str("sessão expirada; entre novamente"),
            Self::CharacterExists => f.write_str("esta conta já tem um personagem"),
            Self::InvalidCharacter(why) => write!(f, "personagem inválido: {why}"),
            Self::AccountLocked { retry_after_secs } => write!(
                f,
                "conta bloqueada por tentativas erradas; aguarde {} min",
                retry_after_secs.div_ceil(60)
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec;

    #[test]
    fn accounts_roundtrip() {
        let req = AccountRequest {
            protocol_version: crate::PROTOCOL_VERSION,
            action: AccountAction::Register(Registration {
                credentials: Credentials {
                    username: "Sebastian".into(),
                    password: "alohomora123".into(),
                },
                invite_code: None,
            }),
        };
        let frame = codec::encode_frame(&req).unwrap();
        let back: AccountRequest = codec::decode(&frame[4..]).unwrap();
        assert_eq!(back, req);

        let resp = AccountResponse::LoggedIn(LoginGrant {
            username: "Sebastian".into(),
            session_token: "ab".repeat(32),
            expires_at: 1,
            character: None,
        });
        let back: AccountResponse = codec::decode(&codec::encode(&resp).unwrap()).unwrap();
        assert_eq!(back, resp);
    }

    #[test]
    fn secrets_are_not_printed() {
        let c = Credentials {
            username: "a".into(),
            password: "segredo".into(),
        };
        assert!(!format!("{c:?}").contains("segredo"));
    }

    #[test]
    fn ports() {
        assert_eq!(accounts_port(crate::DEFAULT_PORT), DEFAULT_ACCOUNTS_PORT);
        assert_eq!(accounts_port(u16::MAX), u16::MAX);
    }
}
