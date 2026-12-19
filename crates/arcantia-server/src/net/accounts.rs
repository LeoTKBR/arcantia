//! Portal de contas TCP + TLS: status, cadastro, login e criação de personagem.
//!
//! Uma requisição por conexão. Tudo que vem do cliente é revalidado aqui (o launcher valida
//! antes só para dar retorno rápido na interface).
//!
//! Defesas:
//! - limite de tentativas por IP ([`crate::security::auth::RateLimiter`]) em cadastro/login;
//! - bloqueio temporário da conta após [`MAX_FAILED_LOGINS`] senhas erradas seguidas;
//! - tempo de resposta igual para "usuário não existe" e "senha errada" (hash falso);
//! - no máximo [`HASH_CONCURRENCY`] hashes Argon2 simultâneos (cada um usa ~19 MiB);
//! - limite de conexões simultâneas e tempo máximo por conexão;
//! - convites de uso único do painel guardados só como hash e consumidos de forma atômica;
//! - auditoria de cada tentativa com IP cifrado (`login_audit`).

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use arcantia_net::accounts::{read_frame, write_frame};
use arcantia_protocol::accounts::{
    AccountAction, AccountError, AccountRequest, AccountResponse, CharacterCreation, Credentials,
    LoginGrant, Registration, SESSION_TTL_SECS,
};
use arcantia_protocol::{Appearance, PROTOCOL_VERSION, validate};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, watch};
use tokio_rustls::TlsAcceptor;
use tracing::{Instrument, debug, error, info, info_span, warn};

use crate::Shared;
use crate::admin::{self, InviteHash, InviteRegistration};
use crate::db::{AuditEvent, NewSession, StoreError};
use crate::net::reach::Proto;
use crate::security::auth;
use crate::security::crypto::context;

/// Senhas erradas seguidas até bloquear a conta.
pub const MAX_FAILED_LOGINS: u32 = 5;
/// Duração do bloqueio da conta.
pub const LOCK_SECS: u64 = 15 * 60;
/// Hashes Argon2 em paralelo.
pub const HASH_CONCURRENCY: usize = 4;
/// Conexões de portal de contas simultâneas.
pub const MAX_CONNECTIONS: usize = 256;
/// Tempo máximo de uma conexão (TLS + requisição + resposta).
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(15);

/// Loop de aceitação do portal de contas. `permits` ([`MAX_CONNECTIONS`]) é dividido entre as
/// portas em que ele atende.
pub async fn run(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    permits: Arc<Semaphore>,
    shared: Arc<Shared>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let (tcp, peer) = match accepted {
                    Ok(x) => x,
                    Err(e) => {
                        debug!(error = %e, "accept do portal de contas falhou");
                        continue;
                    }
                };
                let Ok(permit) = permits.clone().try_acquire_owned() else {
                    debug!(%peer, "portal de contas lotado; conexão descartada");
                    continue;
                };
                let acceptor = acceptor.clone();
                let shared = shared.clone();
                let span = info_span!("contas", %peer);
                tokio::spawn(async move {
                    let _permit = permit;
                    let _ = tcp.set_nodelay(true);
                    match tokio::time::timeout(CONNECTION_TIMEOUT, handle(tcp, peer, acceptor, shared)).await {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => debug!(error = %e, "conexão do portal de contas encerrada com erro"),
                        Err(_) => debug!("conexão do portal de contas expirou"),
                    }
                }.instrument(span));
            }
            _ = shutdown.changed() => break,
        }
    }
}

async fn handle(
    tcp: tokio::net::TcpStream,
    peer: SocketAddr,
    acceptor: TlsAcceptor,
    shared: Arc<Shared>,
) -> Result<(), arcantia_net::NetError> {
    let mut tls = acceptor.accept(tcp).await?;
    shared.contact.note(Proto::Tcp, peer.ip());
    let request: AccountRequest = read_frame(&mut tls).await?;
    let response = process(&shared, request, peer.ip()).await;
    write_frame(&mut tls, &response).await?;
    let _ = tls.shutdown().await;
    Ok(())
}

/// Regras do portal de contas (separadas do transporte para os testes).
pub(crate) async fn process(
    shared: &Shared,
    request: AccountRequest,
    ip: IpAddr,
) -> AccountResponse {
    // O status responde a qualquer versão: é assim que o launcher descobre a incompatibilidade.
    let is_status = matches!(request.action, AccountAction::Status);
    if !is_status && request.protocol_version != PROTOCOL_VERSION {
        return AccountResponse::Error(AccountError::VersionMismatch {
            server: PROTOCOL_VERSION,
            client: request.protocol_version,
        });
    }
    let result = match request.action {
        AccountAction::Status => shared
            .world
            .status()
            .await
            .map(AccountResponse::Status)
            .map_err(|_| AccountError::Unavailable),
        AccountAction::Register(reg) => register(shared, reg, ip).await,
        AccountAction::Login(creds) => login(shared, creds, ip).await,
        AccountAction::CreateCharacter(c) => create_character(shared, c).await,
    };
    result.unwrap_or_else(AccountResponse::Error)
}

fn internal(e: impl std::fmt::Display) -> AccountError {
    error!("erro interno no portal de contas: {e}");
    AccountError::Unavailable
}

fn rate_limit(shared: &Shared, ip: IpAddr) -> Result<(), AccountError> {
    let mut limiter = shared
        .limiter
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    limiter
        .check(ip, Instant::now())
        .map_err(|retry_after_secs| AccountError::TooManyAttempts { retry_after_secs })
}

/// Roda o Argon2 fora do runtime assíncrono, limitado a [`HASH_CONCURRENCY`] em paralelo.
async fn blocking_hash<T: Send + 'static>(
    shared: &Shared,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, AccountError> {
    let _permit = shared.hash_permits.acquire().await.map_err(internal)?;
    tokio::task::spawn_blocking(f).await.map_err(internal)
}

async fn register(
    shared: &Shared,
    reg: Registration,
    ip: IpAddr,
) -> Result<AccountResponse, AccountError> {
    let Registration {
        credentials: Credentials { username, password },
        invite_code,
    } = reg;
    let key = validate::username_key(&username);
    if let Err(retry) = rate_limit(shared, ip) {
        audit(shared, None, &key, AuditEvent::RateLimited, ip).await;
        return Err(retry);
    }
    if !shared.config.registration_open {
        return Err(AccountError::RegistrationClosed);
    }
    // Com convite exigido, vale o código fixo da configuração ou um convite de uso único do
    // painel (guardado só como hash). Checagem rápida aqui, antes do Argon2; o consumo do
    // convite é atômico com a criação da conta.
    let mut invite: Option<InviteHash> = None;
    if shared.config.invite_required() {
        let typed = invite_code.as_deref().unwrap_or("");
        let fixed =
            shared.config.invite_code.as_ref().is_some_and(|expected| {
                auth::constant_time_eq(typed.as_bytes(), expected.as_bytes())
            });
        if !fixed {
            let hash = admin::invite_hash(typed).ok_or(AccountError::InvalidInviteCode)?;
            let usable = shared
                .store
                .invite_usable(&hash, crate::now_unix())
                .await
                .map_err(internal)?;
            if !usable {
                return Err(AccountError::InvalidInviteCode);
            }
            invite = Some(hash);
        }
    }
    validate::username(&username).map_err(AccountError::InvalidUsername)?;
    validate::password(&password).map_err(AccountError::InvalidPassword)?;
    if shared.config.is_banned(&username) {
        return Err(AccountError::InvalidUsername("nome não permitido".into()));
    }

    let hash = blocking_hash(shared, move || auth::hash_password(&password))
        .await?
        .map_err(internal)?;
    let now = crate::now_unix();
    let created = match &invite {
        None => {
            shared
                .store
                .create_account(&username, &key, &hash, now)
                .await
        }
        Some(code_hash) => match shared
            .store
            .register_with_invite(&username, &key, &hash, now, code_hash)
            .await
        {
            Ok(InviteRegistration::Created(id)) => Ok(id),
            // Outro cadastro usou o convite enquanto a senha era processada.
            Ok(InviteRegistration::InvalidInvite) => return Err(AccountError::InvalidInviteCode),
            Err(e) => Err(e),
        },
    };
    match created {
        Ok(id) => {
            info!(
                account_id = id,
                %username,
                convite = invite.is_some(),
                "conta criada"
            );
            audit(shared, Some(id), &key, AuditEvent::Register, ip).await;
            Ok(AccountResponse::Registered { username })
        }
        Err(StoreError::UsernameTaken) => Err(AccountError::UsernameTaken),
        Err(e) => Err(internal(e)),
    }
}

async fn login(
    shared: &Shared,
    creds: Credentials,
    ip: IpAddr,
) -> Result<AccountResponse, AccountError> {
    let Credentials { username, password } = creds;
    let key = validate::username_key(&username);
    if let Err(retry) = rate_limit(shared, ip) {
        audit(shared, None, &key, AuditEvent::RateLimited, ip).await;
        return Err(retry);
    }
    // Tamanhos absurdos nem chegam ao Argon2.
    if username.len() > 64 || password.len() > 4 * validate::PASSWORD_MAX {
        return Err(AccountError::InvalidCredentials);
    }
    let now = crate::now_unix();
    let account = shared.store.find_account(&key).await.map_err(internal)?;

    let Some(account) = account else {
        // Gasta o mesmo tempo de um login real: não revela se o usuário existe.
        let _ = blocking_hash(shared, move || {
            auth::verify_password(&password, auth::dummy_hash())
        })
        .await;
        audit(shared, None, &key, AuditEvent::LoginFail, ip).await;
        return Err(AccountError::InvalidCredentials);
    };

    if let Some(until) = account.locked_until.filter(|t| *t > now) {
        audit(shared, Some(account.id), &key, AuditEvent::Locked, ip).await;
        return Err(AccountError::AccountLocked {
            retry_after_secs: secs_u32(until - now),
        });
    }

    let phc = account.password_hash.clone();
    let ok = blocking_hash(shared, move || auth::verify_password(&password, &phc)).await?;
    if !ok {
        let locked = shared
            .store
            .record_login_failure(account.id, now, MAX_FAILED_LOGINS, LOCK_SECS)
            .await
            .map_err(internal)?;
        if let Some(until) = locked {
            warn!(
                account_id = account.id,
                "conta bloqueada por senhas erradas"
            );
            audit(shared, Some(account.id), &key, AuditEvent::Locked, ip).await;
            return Err(AccountError::AccountLocked {
                retry_after_secs: secs_u32(until - now),
            });
        }
        audit(shared, Some(account.id), &key, AuditEvent::LoginFail, ip).await;
        return Err(AccountError::InvalidCredentials);
    }

    let banned = shared.config.is_banned(&account.username)
        || shared
            .store
            .active_ban(account.id, now)
            .await
            .map_err(internal)?
            .is_some();
    if banned {
        audit(shared, Some(account.id), &key, AuditEvent::Banned, ip).await;
        return Err(AccountError::Banned);
    }

    shared
        .store
        .record_login_success(account.id, now)
        .await
        .map_err(internal)?;
    let (token, token_hash) = auth::new_session_token().map_err(internal)?;
    let expires_at = now + SESSION_TTL_SECS;
    shared
        .store
        .create_session(NewSession {
            token_hash,
            account_id: account.id,
            created_at: now,
            expires_at,
            client_version: None,
            ip_enc: shared.keys.seal_ip(context::SESSION_IP, ip),
        })
        .await
        .map_err(internal)?;
    audit(shared, Some(account.id), &key, AuditEvent::LoginOk, ip).await;
    let character = shared
        .store
        .load_full_character(&account)
        .await
        .map_err(internal)?;
    info!(account_id = account.id, username = %account.username, "login");
    Ok(AccountResponse::LoggedIn(LoginGrant {
        username: account.username,
        session_token: token,
        expires_at,
        character,
    }))
}

async fn create_character(
    shared: &Shared,
    c: CharacterCreation,
) -> Result<AccountResponse, AccountError> {
    if !validate::session_token(&c.session_token) {
        return Err(AccountError::InvalidSession);
    }
    let now = crate::now_unix();
    let account = shared
        .store
        .session_account(auth::token_hash(&c.session_token), now)
        .await
        .map_err(internal)?
        .ok_or(AccountError::InvalidSession)?;
    validate::character_choice(c.house, c.gender).map_err(AccountError::InvalidCharacter)?;
    let appearance = Appearance {
        house: c.house,
        gender: c.gender,
    };
    match shared
        .store
        .create_character(account.id, &appearance, now)
        .await
    {
        Ok(()) => {}
        Err(StoreError::CharacterExists) => return Err(AccountError::CharacterExists),
        Err(e) => return Err(internal(e)),
    }
    info!(account_id = account.id, house = ?c.house, "personagem criado");
    let character = shared
        .store
        .load_full_character(&account)
        .await
        .map_err(internal)?
        .ok_or_else(|| internal("personagem sumiu logo após a criação"))?;
    Ok(AccountResponse::CharacterCreated(character))
}

async fn audit(shared: &Shared, account_id: Option<u64>, key: &str, event: AuditEvent, ip: IpAddr) {
    let ip_enc = shared.keys.seal_ip(context::LOGIN_AUDIT_IP, ip);
    if let Err(e) = shared
        .store
        .audit(account_id, key, event, ip_enc, crate::now_unix())
        .await
    {
        // Auditoria nunca derruba o login.
        warn!("falha ao gravar auditoria: {e}");
    }
}

fn secs_u32(s: u64) -> u32 {
    u32::try_from(s).unwrap_or(u32::MAX)
}
