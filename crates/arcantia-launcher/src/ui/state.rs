//! Tipos de estado da interface: o que chega das tarefas em background e o que cada servidor
//! respondeu. Nada aqui desenha na tela.

use std::time::Duration;

use arcantia_net::accounts::AccountReply;
use arcantia_net::{FingerprintMismatch, NetError};
use arcantia_protocol::ServerStatus;
use arcantia_protocol::accounts::LoginGrant;

use crate::platform::launch::LaunchEvent;

/// Falha de uma requisição ao portal de contas.
#[derive(Debug, Clone)]
pub(super) enum AccountFailure {
    /// O certificado mudou desde o primeiro contato.
    Mismatch(FingerprintMismatch),
    Other(String),
}

impl From<NetError> for AccountFailure {
    fn from(e: NetError) -> Self {
        match e {
            NetError::FingerprintMismatch(m) => Self::Mismatch(m),
            other => Self::Other(other.to_string()),
        }
    }
}

/// Resultados de tarefas em background (rede e inicialização do jogo).
pub(super) enum Event {
    Account {
        server: usize,
        kind: Request,
        result: Result<AccountReply, AccountFailure>,
    },
    Launch(LaunchEvent),
    LaunchFinished(Result<u32, String>),
}

/// Tipo de requisição ao portal de contas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    Status,
    Register,
    Login,
    CreateCharacter,
}

/// O que sabemos de um servidor da lista.
#[derive(Default)]
pub(super) enum Probe {
    #[default]
    Unknown,
    Pending,
    Ok(ServerStatus, Duration),
    Failed(String),
    Mismatch(FingerprintMismatch),
}

impl Probe {
    pub fn status(&self) -> Option<&ServerStatus> {
        match self {
            Probe::Ok(s, _) => Some(s),
            _ => None,
        }
    }
}

/// Aba da tela de conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AuthTab {
    Login,
    Register,
}

/// Sessão de conta no servidor selecionado (só em memória: nunca vai para o disco).
pub(super) struct Session {
    pub server: usize,
    pub grant: LoginGrant,
}

/// Campos digitados na tela de conta/personagem.
pub(super) struct Form {
    pub tab: AuthTab,
    pub username: String,
    pub password: String,
    pub password_confirm: String,
    pub invite_code: String,
    pub house: arcantia_protocol::House,
    pub gender: arcantia_protocol::Gender,
}

impl Form {
    pub fn new(username: String) -> Self {
        Self {
            tab: AuthTab::Login,
            username,
            password: String::new(),
            password_confirm: String::new(),
            invite_code: String::new(),
            house: arcantia_protocol::House::Unknown,
            gender: arcantia_protocol::Gender::Unknown,
        }
    }

    /// Apaga as senhas da memória da tela.
    pub fn clear_secrets(&mut self) {
        self.password.clear();
        self.password_confirm.clear();
    }
}
