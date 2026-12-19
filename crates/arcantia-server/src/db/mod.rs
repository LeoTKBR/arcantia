//! Persistência: contas, sessões, moderação, auditoria, personagens, saves e histórico de jogo.
//!
//! Organização (um arquivo por domínio, todos `impl Store`):
//! `accounts`, `sessions`, `moderation`, `audit`, `characters`, `saves`, `progress`, `inventory`,
//! `play`, `chat`, `mods`, `waypoints`.
//!
//! - [`Store::MySql`]: o padrão. O banco é o MySQL gerenciado pelo próprio servidor
//!   (`crate::db::managed`) ou um MySQL externo (`database.mode = "external"`).
//! - [`Store::Memory`]: sem persistência; para testes e para `database.mode = "memory"`.
//!
//! O esquema fica em `crates/arcantia-server/migrations/` (ver o README de lá) e é aplicado na
//! inicialização. Este módulo não decide regras de negócio (isso é do portal de contas/sessão): só lê
//! e grava. Valores sensíveis chegam aqui já protegidos (hash/cifra; ver `auth` e `crypto`).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use arcantia_protocol::{
    Appearance, AvatarPreset, AvatarSlot, Character, CharacterLook, Gender, House, SavedTransform,
    Vec3,
};
use sqlx::Row;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow};

use crate::security::auth::TokenHash;

pub use chat::{ChatMessage, PURGE_BATCH};

/// Id de conta no banco.
pub type AccountId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Player,
    Moderator,
    Admin,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::Moderator => "moderator",
            Self::Admin => "admin",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "admin" => Self::Admin,
            "moderator" => Self::Moderator,
            _ => Self::Player,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub username: String,
    pub password_hash: String,
    pub role: Role,
    pub failed_logins: u32,
    /// Bloqueio temporário por senhas erradas (segundos UNIX).
    pub locked_until: Option<u64>,
}

/// Banimento em vigor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveBan {
    pub reason: String,
    /// `None` = permanente.
    pub expires_at: Option<u64>,
}

/// Evento de auditoria do portal de contas (coluna `login_audit.event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEvent {
    Register,
    LoginOk,
    LoginFail,
    Locked,
    Banned,
    RateLimited,
}

impl AuditEvent {
    fn as_str(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::LoginOk => "login_ok",
            Self::LoginFail => "login_fail",
            Self::Locked => "locked",
            Self::Banned => "banned",
            Self::RateLimited => "rate_limited",
        }
    }
}

/// Dados de uma sessão de login a criar.
#[derive(Debug, Clone)]
pub struct NewSession {
    pub token_hash: TokenHash,
    pub account_id: AccountId,
    pub created_at: u64,
    pub expires_at: u64,
    pub client_version: Option<String>,
    /// IP cifrado (`crypto::context::SESSION_IP`).
    pub ip_enc: Option<Vec<u8>>,
}

/// Por que o estado do jogador foi gravado (coluna `save_reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveReason {
    /// Primeira posição válida depois de entrar no servidor.
    Login,
    /// Saída do jogador (desconexão, expulsão, reconexão em outro lugar).
    Logout,
    /// Salvamento periódico (`[persistence] autosave_interval_secs`).
    Autosave,
    /// Desligamento do servidor.
    Shutdown,
    /// Pedido do administrador (painel "Salvar agora").
    Manual,
}

impl SaveReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::Logout => "logout",
            Self::Autosave => "autosave",
            Self::Shutdown => "shutdown",
            Self::Manual => "manual",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "login" => Self::Login,
            "logout" => Self::Logout,
            "shutdown" => Self::Shutdown,
            "manual" => Self::Manual,
            _ => Self::Autosave,
        }
    }
}

/// Uma entrada do histórico de saves (`save_log`), para auditoria e restauração.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaveEntry {
    pub account_id: AccountId,
    pub transform: SavedTransform,
    pub reason: SaveReason,
    pub created_at: u64,
}

/// Personagem como está nas tabelas `characters` + `character_presets`.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredCharacter {
    pub appearance: Appearance,
    pub look: Option<CharacterLook>,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("nome de usuário já cadastrado")]
    UsernameTaken,
    #[error("a conta já tem personagem")]
    CharacterExists,
    #[error("a conta não tem personagem")]
    NoCharacter,
    #[error("banco de dados: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migração do banco: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

impl StoreError {
    /// Falha que pode passar sozinha (banco fora do ar, disco cheio, só leitura): vale repetir.
    /// Chave estrangeira, restrição e afins são culpa do próprio dado e não melhoram.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Database(sqlx::Error::Database(e)) => {
                // SQLSTATE 22xxx: valor inválido ou grande demais para a coluna.
                matches!(e.kind(), sqlx::error::ErrorKind::Other)
                    && e.code().is_none_or(|c| !c.starts_with("22"))
            }
            Self::Database(_) => true,
            _ => false,
        }
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

/// Banco de dados do servidor. Clonar é barato (pool / `Arc`).
#[derive(Debug, Clone)]
pub enum Store {
    MySql(MySqlPool),
    Memory(Arc<Mutex<MemoryDb>>),
}

/// Banco em memória (só testes / modo `memory`). O `Mutex` é o "motor" do banco falso, não
/// estado de jogo: cada operação é curta e não atravessa `await`.
#[derive(Debug, Default)]
pub struct MemoryDb {
    next_id: u64,
    accounts: BTreeMap<AccountId, MemAccount>,
    sessions: HashMap<TokenHash, MemSession>,
    bans: Vec<MemBan>,
    /// Metadados de banimentos e convites (`moderation.rs`).
    moderation: moderation::MemModeration,
    characters: BTreeMap<AccountId, StoredCharacter>,
    transforms: HashMap<AccountId, (SavedTransform, SaveReason, u64)>,
    save_log: Vec<SaveEntry>,
    progress: HashMap<AccountId, crate::world::progression::Progress>,
    inventories: HashMap<AccountId, arcantia_protocol::Inventory>,
    pvp_kills: Vec<(AccountId, AccountId, u64, u64)>,
    chat: Vec<ChatMessage>,
    chat_next_id: u64,
    /// (mod, chave) → JSON.
    mod_storage: BTreeMap<(String, String), String>,
    /// Pontos de viagem rápida descobertos.
    waypoints: HashMap<AccountId, std::collections::BTreeSet<String>>,
    audit: Vec<(u64, AuditEvent)>,
    play_sessions: BTreeMap<u64, (AccountId, u64, Option<u64>)>,
    stats: HashMap<AccountId, (u64, u32)>,
}

#[derive(Debug)]
struct MemAccount {
    account: Account,
    key: String,
}

#[derive(Debug)]
struct MemSession {
    account_id: AccountId,
    expires_at: u64,
    revoked: bool,
}

#[derive(Debug)]
struct MemBan {
    account_id: AccountId,
    ban: ActiveBan,
    revoked: bool,
}

/// Colunas lidas por [`account_from_row`] (literal: o sqlx 0.9 só aceita SQL estático).
macro_rules! account_columns {
    ($p:literal) => {
        concat!(
            $p,
            "id, ",
            $p,
            "username, ",
            $p,
            "password_hash, ",
            $p,
            "role, ",
            $p,
            "failed_logins, ",
            $p,
            "locked_until"
        )
    };
}

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

fn house_code(h: House) -> u8 {
    match h {
        House::Unknown => 0,
        House::Gryffindor => 1,
        House::Hufflepuff => 2,
        House::Ravenclaw => 3,
        House::Slytherin => 4,
    }
}

fn house_from(code: u8) -> House {
    match code {
        1 => House::Gryffindor,
        2 => House::Hufflepuff,
        3 => House::Ravenclaw,
        4 => House::Slytherin,
        _ => House::Unknown,
    }
}

fn gender_code(g: Gender) -> u8 {
    match g {
        Gender::Unknown => 0,
        Gender::Male => 1,
        Gender::Female => 2,
    }
}

fn gender_from(code: u8) -> Gender {
    match code {
        1 => Gender::Male,
        2 => Gender::Female,
        _ => Gender::Unknown,
    }
}

/// `u64` → `i64` para colunas BIGINT com sinal (datas). Datas reais cabem com folga.
fn ts(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn opt_ts(v: Option<i64>) -> Option<u64> {
    v.and_then(|v| u64::try_from(v).ok())
}

impl Store {
    pub fn memory() -> Self {
        Self::Memory(Arc::new(Mutex::new(MemoryDb::default())))
    }

    /// Conecta ao MySQL e aplica as migrações pendentes.
    pub async fn connect_mysql(options: MySqlConnectOptions) -> StoreResult<Self> {
        let pool = MySqlPoolOptions::new()
            .max_connections(16)
            .acquire_timeout(std::time::Duration::from_secs(10))
            .connect_with(options)
            .await?;
        let store = Self::MySql(pool);
        store.migrate().await?;
        Ok(store)
    }

    pub async fn migrate(&self) -> StoreResult<()> {
        if let Self::MySql(pool) = self {
            MIGRATOR.run(pool).await?;
        }
        Ok(())
    }

    pub fn is_persistent(&self) -> bool {
        matches!(self, Self::MySql(_))
    }

    /// Fecha o pool (espera as conexões devolverem).
    pub async fn close(&self) {
        if let Self::MySql(pool) = self {
            pool.close().await;
        }
    }
}

mod accounts;
mod audit;
mod characters;
mod chat;
mod inventory;
pub mod managed;
mod moderation;
mod mods;
mod play;
mod progress;
mod saves;
mod sessions;
#[cfg(test)]
mod tests;
mod waypoints;

fn account_from_row(r: &MySqlRow) -> StoreResult<Account> {
    let role: String = r.try_get("role")?;
    Ok(Account {
        id: r.try_get("id")?,
        username: r.try_get("username")?,
        password_hash: r.try_get("password_hash")?,
        role: Role::parse(&role),
        failed_logins: r.try_get("failed_logins")?,
        locked_until: opt_ts(r.try_get("locked_until")?),
    })
}

fn lock(db: &Mutex<MemoryDb>) -> std::sync::MutexGuard<'_, MemoryDb> {
    // Um pânico com o lock tomado não deixa o banco falso inconsistente: só coleções.
    db.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
