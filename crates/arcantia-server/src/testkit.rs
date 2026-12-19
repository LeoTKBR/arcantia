//! Utilitários para testes de integração (servidor, mod, bot): sobe um servidor real em
//! `127.0.0.1` com banco em memória e cria jogadores prontos (conta + personagem + token).
//!
//! Não use em produção: o banco é volátil e a chave de dados é efêmera.

use arcantia_net::accounts::{AccountReply, request_addr};
use arcantia_net::{CertVerification, ClientSession, NetError, ServerIdentity};
use arcantia_protocol::accounts::{
    AccountAction, AccountError, AccountResponse, CharacterCreation, Credentials, LoginGrant,
    Registration,
};
use arcantia_protocol::{Character, Gender, Hello, House, PROTOCOL_VERSION};

use crate::content::ContentPack;
use crate::db::AccountId;
use crate::world::progression::Progress;
use crate::{DataKey, ServerConfig, ServerHandle, Store};

/// Senha usada pelos jogadores de teste.
pub const PASSWORD: &str = "senha-de-teste-123";

/// Servidor de teste.
#[derive(Debug)]
pub struct TestServer {
    pub handle: ServerHandle,
    pub store: Store,
}

impl TestServer {
    /// Sobe o servidor em portas efêmeras (`bind` e `accounts_port` são sobrescritos), sem
    /// conteúdo (nenhuma criatura, NPC, item ou feitiço).
    pub async fn start(config: ServerConfig) -> anyhow::Result<Self> {
        Self::start_with_content(config, ContentPack::default()).await
    }

    /// Como [`TestServer::start`], com conteúdo (ex.: `ContentPack::from_sources`).
    pub async fn start_with_content(
        config: ServerConfig,
        content: ContentPack,
    ) -> anyhow::Result<Self> {
        Self::start_with_store(config, content, Store::memory()).await
    }

    /// Sobre um banco já existente (ex.: o de um [`TestServer`] desligado, para simular um
    /// reinício).
    pub async fn start_with_store(
        config: ServerConfig,
        content: ContentPack,
        store: Store,
    ) -> anyhow::Result<Self> {
        let config = ServerConfig {
            bind: ([127, 0, 0, 1], 0).into(),
            accounts_port: Some(0),
            upnp: false,
            ..config
        };
        let handle = crate::start(
            config,
            content,
            ServerIdentity::generate()?,
            store.clone(),
            DataKey::ephemeral()?,
        )
        .await?;
        Ok(Self { handle, store })
    }

    /// Id da conta de um jogador já cadastrado.
    pub async fn account_id(&self, username: &str) -> anyhow::Result<AccountId> {
        let key = arcantia_protocol::validate::username_key(username);
        match self.store.find_account(&key).await? {
            Some(account) => Ok(account.id),
            None => anyhow::bail!("conta {username} não existe"),
        }
    }

    /// Grava a experiência total de um jogador (antes de ele entrar). O nível é recalculado pelo
    /// servidor na entrada.
    pub async fn set_experience(&self, username: &str, experience: u64) -> anyhow::Result<()> {
        let progress = Progress {
            experience,
            level: 1,
            ..Progress::default()
        };
        let id = self.account_id(username).await?;
        self.store.save_progress(id, progress, 1).await?;
        Ok(())
    }

    pub fn game_address(&self) -> String {
        self.handle.local_addr.to_string()
    }

    pub fn pinned(&self) -> CertVerification {
        CertVerification::Pinned(self.handle.fingerprint.clone())
    }

    /// Uma requisição ao portal de contas.
    pub async fn accounts(&self, action: AccountAction) -> Result<AccountReply, NetError> {
        request_addr(self.handle.accounts_addr, self.pinned(), action).await
    }

    pub async fn accounts_response(&self, action: AccountAction) -> AccountResponse {
        match self.accounts(action).await {
            Ok(r) => r.response,
            Err(e) => AccountResponse::Error(AccountError::InvalidCharacter(format!("rede: {e}"))),
        }
    }

    pub async fn register(&self, username: &str) -> AccountResponse {
        self.accounts_response(AccountAction::Register(Registration {
            credentials: credentials(username, PASSWORD),
            invite_code: None,
        }))
        .await
    }

    pub async fn login(&self, username: &str, password: &str) -> AccountResponse {
        self.accounts_response(AccountAction::Login(credentials(username, password)))
            .await
    }

    pub async fn create_character(
        &self,
        token: &str,
        house: House,
        gender: Gender,
    ) -> AccountResponse {
        self.accounts_response(AccountAction::CreateCharacter(CharacterCreation {
            session_token: token.into(),
            house,
            gender,
        }))
        .await
    }

    /// Cadastra, faz login e cria o personagem. Retorna o login (com o personagem).
    pub async fn create_player(&self, username: &str) -> anyhow::Result<LoginGrant> {
        match self.register(username).await {
            AccountResponse::Registered { .. } => {}
            other => anyhow::bail!("cadastro falhou: {other:?}"),
        }
        let mut grant = match self.login(username, PASSWORD).await {
            AccountResponse::LoggedIn(g) => g,
            other => anyhow::bail!("login falhou: {other:?}"),
        };
        let character: Character = match self
            .create_character(&grant.session_token, House::Hufflepuff, Gender::Female)
            .await
        {
            AccountResponse::CharacterCreated(c) => c,
            other => anyhow::bail!("criação de personagem falhou: {other:?}"),
        };
        grant.character = Some(character);
        Ok(grant)
    }

    /// Conecta ao jogo com o token.
    pub async fn connect(&self, token: &str) -> Result<ClientSession, NetError> {
        ClientSession::connect(&self.game_address(), self.pinned(), hello(token)).await
    }

    pub async fn shutdown(self) {
        self.handle.shutdown().await;
    }
}

pub fn credentials(username: &str, password: &str) -> Credentials {
    Credentials {
        username: username.into(),
        password: password.into(),
    }
}

pub fn hello(token: &str) -> Hello {
    Hello {
        protocol_version: PROTOCOL_VERSION,
        client_version: "teste".into(),
        session_token: token.into(),
    }
}
