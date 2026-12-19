//! Administração do servidor pelo painel (`arcantia-host`): banir/desbanir contas, convites de uso
//! único, avisos globais e consulta do registro do chat. Os métodos ficam em `impl Host` para ter acesso ao banco e ao servidor.
//!
//! **Convites:** o código é gerado aqui ([`generate_invite_code`]), mostrado uma única vez ao
//! administrador e gravado só como SHA-256 do código normalizado ([`invite_hash`]). O portal de
//! contas aceita, quando o servidor exige convite (`invite_code` ou `invite_only = true` no
//! `server.toml`), o código fixo
//! da configuração **ou** um convite válido do banco, consumido de forma atômica junto com a
//! criação da conta (`Store::register_with_invite`).
//!
//! **Banimentos:** gravados em `account_bans` (migração 0004). Banir revoga as sessões de login
//! e expulsa o jogador se ele estiver online; desbanir revoga os banimentos em vigor.
//!
//! Os tipos públicos de moderação usados pelo banco (`db/moderation.rs`) também ficam aqui.

use std::time::Duration;

use anyhow::{Context, ensure};
use arcantia_protocol::validate;
use sha2::{Digest, Sha256};
use tracing::info;

use crate::db::{AccountId, ChatMessage};
use crate::host::Host;
use crate::security::auth;

/// Autor das ações feitas pelo painel (coluna `created_by`).
pub const PANEL_ACTOR: &str = "painel";
/// Tamanho máximo do motivo de banimento (coluna `VARCHAR(255)`).
pub const BAN_REASON_MAX: usize = 255;
/// Tamanho máximo da anotação de um convite (coluna `VARCHAR(64)`).
pub const INVITE_LABEL_MAX: usize = 64;
/// Quantas linhas o painel recebe nas listas de banimentos e convites.
pub const LIST_LIMIT: u32 = 500;
/// Letras sem ambiguidade visual (sem 0/O, 1/I): 32 símbolos = 5 bits cada.
const INVITE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// 12 símbolos = 60 bits; o portal ainda limita tentativas por IP.
const INVITE_LEN: usize = 12;
/// Entrada maior que isso nem é considerada (com hífens e espaços).
const INVITE_INPUT_MAX: usize = 64;

/// SHA-256 de um código de convite normalizado (nunca o código em claro).
pub type InviteHash = [u8; 32];

/// Banimento em vigor, como o painel lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanRecord {
    pub id: u64,
    pub account_id: AccountId,
    pub username: String,
    pub reason: String,
    pub created_by: String,
    pub created_at: u64,
    /// `None` = permanente.
    pub expires_at: Option<u64>,
}

/// Convite a gravar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewInvite {
    pub code_hash: InviteHash,
    pub label: String,
    pub created_by: String,
    pub created_at: u64,
    /// `None` = sem validade.
    pub expires_at: Option<u64>,
}

/// Situação de um convite em um instante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteState {
    Available,
    Used,
    Expired,
    Revoked,
}

impl InviteState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "disponível",
            Self::Used => "usado",
            Self::Expired => "vencido",
            Self::Revoked => "revogado",
        }
    }
}

/// Convite como o painel lista (sem o código: ele não fica no banco).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteRecord {
    pub id: u64,
    pub label: String,
    pub created_by: String,
    pub created_at: u64,
    pub expires_at: Option<u64>,
    pub used_at: Option<u64>,
    /// Nome da conta criada com o convite.
    pub used_by: Option<String>,
    pub revoked_at: Option<u64>,
}

impl InviteRecord {
    pub fn state(&self, now: u64) -> InviteState {
        if self.used_at.is_some() {
            InviteState::Used
        } else if self.revoked_at.is_some() {
            InviteState::Revoked
        } else if self.expires_at.is_some_and(|e| e <= now) {
            InviteState::Expired
        } else {
            InviteState::Available
        }
    }
}

/// Resultado de um cadastro com convite do banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteRegistration {
    /// Conta criada e convite consumido.
    Created(AccountId),
    /// Convite inexistente, usado, revogado ou vencido (nada foi gravado).
    InvalidInvite,
}

/// Resultado de um banimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanOutcome {
    pub account_id: AccountId,
    pub username: String,
    pub expires_at: Option<u64>,
    /// Quantas conexões foram derrubadas (0 se estava offline).
    pub kicked: usize,
}

/// Convite recém-gerado. `code` só existe aqui: mostre ao administrador e descarte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedInvite {
    pub id: u64,
    pub code: String,
    pub label: String,
    pub expires_at: Option<u64>,
}

/// Gera um código novo no formato `XXXX-XXXX-XXXX`.
pub fn generate_invite_code() -> anyhow::Result<String> {
    let bytes = auth::random_bytes::<INVITE_LEN>().context("código de convite")?;
    let mut code = String::with_capacity(INVITE_LEN + 2);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            code.push('-');
        }
        // 256 é múltiplo de 32: o módulo não enviesa.
        code.push(char::from(
            INVITE_ALPHABET[usize::from(*b) % INVITE_ALPHABET.len()],
        ));
    }
    Ok(code)
}

/// Forma canônica de um código digitado: maiúsculas, sem hífens nem espaços. `None` se vazio,
/// grande demais ou com caracteres fora de letras/dígitos ASCII.
pub fn normalize_invite_code(code: &str) -> Option<String> {
    if code.len() > INVITE_INPUT_MAX {
        return None;
    }
    let clean: String = code
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (!clean.is_empty() && clean.chars().all(|c| c.is_ascii_alphanumeric())).then_some(clean)
}

/// Hash guardado no banco para um código digitado (`None` se o formato for inválido).
pub fn invite_hash(code: &str) -> Option<InviteHash> {
    let clean = normalize_invite_code(code)?;
    let mut out = [0u8; 32];
    out.copy_from_slice(&Sha256::digest(clean.as_bytes()));
    Some(out)
}

/// Motivo limpo (sem caracteres de controle), obrigatório e dentro do limite.
fn clean_reason(reason: &str) -> anyhow::Result<String> {
    let clean: String = reason.trim().chars().filter(|c| !c.is_control()).collect();
    ensure!(!clean.is_empty(), "informe o motivo do banimento");
    ensure!(
        clean.chars().count() <= BAN_REASON_MAX,
        "o motivo pode ter no máximo {BAN_REASON_MAX} caracteres"
    );
    Ok(clean)
}

/// Texto curto de uma duração ("3 dias", "2 h", "45 min").
pub fn describe_duration(secs: u64) -> String {
    const DAY: u64 = 24 * 60 * 60;
    match secs {
        s if s >= DAY && s % DAY == 0 => match s / DAY {
            1 => "1 dia".into(),
            d => format!("{d} dias"),
        },
        s if s >= 3600 => format!("{} h", s.div_ceil(3600)),
        s => format!("{} min", s.div_ceil(60).max(1)),
    }
}

fn expiry(now: u64, duration: Option<Duration>) -> anyhow::Result<Option<u64>> {
    match duration {
        None => Ok(None),
        Some(d) => {
            ensure!(d.as_secs() > 0, "a duração precisa ser maior que zero");
            Ok(Some(now.saturating_add(d.as_secs())))
        }
    }
}

impl Host {
    /// Bane a conta com este nome de usuário (online ou não).
    pub async fn ban_username(
        &self,
        username: &str,
        reason: &str,
        duration: Option<Duration>,
    ) -> anyhow::Result<BanOutcome> {
        let key = validate::username_key(username.trim());
        let account = self
            .store
            .find_account(&key)
            .await?
            .with_context(|| format!("conta \"{}\" não encontrada", username.trim()))?;
        self.ban_account(account.id, &account.username, reason, duration)
            .await
    }

    /// Bane uma conta e derruba as conexões dela. `username` só entra no registro e no
    /// resultado (a conta é identificada pelo id).
    pub async fn ban_account(
        &self,
        account_id: AccountId,
        username: &str,
        reason: &str,
        duration: Option<Duration>,
    ) -> anyhow::Result<BanOutcome> {
        let reason = clean_reason(reason)?;
        let now = crate::now_unix();
        let expires_at = expiry(now, duration)?;
        self.store
            .ban(account_id, &reason, PANEL_ACTOR, now, expires_at)
            .await?;
        let message = match duration {
            Some(d) => format!(
                "Você foi banido por {}: {reason}",
                describe_duration(d.as_secs())
            ),
            None => format!("Você foi banido: {reason}"),
        };
        let mut kicked = 0;
        for p in self.server.players().await {
            if p.account_id == account_id {
                self.server.kick(p.player_id, &message).await;
                kicked += 1;
            }
        }
        info!(
            account_id,
            %username,
            %reason,
            expires_at,
            kicked,
            "conta banida pelo painel"
        );
        Ok(BanOutcome {
            account_id,
            username: username.to_owned(),
            expires_at,
            kicked,
        })
    }

    /// Revoga os banimentos em vigor da conta. Retorna quantos foram revogados.
    pub async fn unban_account(&self, account_id: AccountId) -> anyhow::Result<u64> {
        let n = self.store.unban(account_id, crate::now_unix()).await?;
        info!(account_id, revogados = n, "banimento revogado pelo painel");
        Ok(n)
    }

    /// Banimentos em vigor (mais recentes primeiro, até [`LIST_LIMIT`]).
    pub async fn active_bans(&self) -> anyhow::Result<Vec<BanRecord>> {
        Ok(self
            .store
            .active_bans(crate::now_unix(), LIST_LIMIT)
            .await?)
    }

    /// Aviso global a todos os jogadores online (mesmas regras de texto do chat). Retorna o
    /// texto enviado.
    pub async fn broadcast_notice(&self, text: &str) -> anyhow::Result<String> {
        let clean = validate::chat(text).map_err(|e| anyhow::anyhow!("aviso inválido: {e}"))?;
        self.server.notice(&clean).await;
        Ok(clean)
    }

    /// Registro do chat global, das mensagens mais novas para as mais antigas, até [`LIST_LIMIT`]
    /// por vez. `username` vazio = todos; `before_id` continua a partir da última recebida.
    pub async fn chat_log(
        &self,
        username: &str,
        before_id: Option<u64>,
    ) -> anyhow::Result<Vec<ChatMessage>> {
        let username = username.trim();
        let account = if username.is_empty() {
            None
        } else {
            let account = self
                .store
                .find_account(&validate::username_key(username))
                .await?
                .with_context(|| format!("a conta \"{username}\" não existe"))?;
            Some(account.id)
        };
        Ok(self.store.chat_log(account, before_id, LIST_LIMIT).await?)
    }

    /// Gera um convite de uso único. `valid_for = None` = sem validade.
    pub async fn create_invite(
        &self,
        label: &str,
        valid_for: Option<Duration>,
    ) -> anyhow::Result<CreatedInvite> {
        let label: String = label.trim().chars().filter(|c| !c.is_control()).collect();
        ensure!(
            label.chars().count() <= INVITE_LABEL_MAX,
            "a anotação pode ter no máximo {INVITE_LABEL_MAX} caracteres"
        );
        let now = crate::now_unix();
        let expires_at = expiry(now, valid_for)?;
        let code = generate_invite_code()?;
        let code_hash = invite_hash(&code).context("código de convite gerado inválido")?;
        let id = self
            .store
            .create_invite(NewInvite {
                code_hash,
                label: label.clone(),
                created_by: PANEL_ACTOR.into(),
                created_at: now,
                expires_at,
            })
            .await?;
        // Nunca registre o código no log: só o id.
        info!(invite_id = id, %label, expires_at, "convite gerado pelo painel");
        Ok(CreatedInvite {
            id,
            code,
            label,
            expires_at,
        })
    }

    /// Convites (mais recentes primeiro, até [`LIST_LIMIT`]).
    pub async fn invites(&self) -> anyhow::Result<Vec<InviteRecord>> {
        Ok(self.store.invites(LIST_LIMIT).await?)
    }

    /// Revoga um convite ainda não usado. `false` se já foi usado/revogado ou não existe.
    pub async fn revoke_invite(&self, id: u64) -> anyhow::Result<bool> {
        let ok = self.store.revoke_invite(id, crate::now_unix()).await?;
        if ok {
            info!(invite_id = id, "convite revogado pelo painel");
        }
        Ok(ok)
    }

    /// O cadastro exige código? (Os convites do painel só valem nesse caso.)
    pub fn invite_required(&self) -> bool {
        self.config.invite_required()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn generated_codes_have_expected_shape() {
        let a = generate_invite_code().unwrap();
        let b = generate_invite_code().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 14);
        assert_eq!(a.matches('-').count(), 2);
        assert!(
            a.chars()
                .filter(|c| *c != '-')
                .all(|c| INVITE_ALPHABET.contains(&(c as u8)))
        );
    }

    #[test]
    fn typed_codes_are_normalized_before_hashing() {
        let code = "ABCD-EFGH-JKLM";
        assert_eq!(invite_hash(code), invite_hash("abcd efgh jklm"));
        assert_eq!(invite_hash(code), invite_hash(" abcdEFGHjklm "));
        assert_ne!(invite_hash(code), invite_hash("ABCD-EFGH-JKLN"));
        assert_eq!(invite_hash(""), None);
        assert_eq!(invite_hash("---"), None);
        assert_eq!(invite_hash("ção"), None);
        assert_eq!(invite_hash(&"A".repeat(65)), None);
    }

    #[test]
    fn reason_and_duration_rules() {
        assert!(clean_reason("   ").is_err());
        assert!(clean_reason(&"x".repeat(256)).is_err());
        assert_eq!(clean_reason(" spam\n ").unwrap(), "spam");
        assert_eq!(expiry(100, None).unwrap(), None);
        assert_eq!(
            expiry(100, Some(Duration::from_secs(60))).unwrap(),
            Some(160)
        );
        assert!(expiry(100, Some(Duration::ZERO)).is_err());
        assert_eq!(describe_duration(86_400 * 3), "3 dias");
        assert_eq!(describe_duration(86_400), "1 dia");
        assert_eq!(describe_duration(7200), "2 h");
        assert_eq!(describe_duration(30), "1 min");
    }

    #[test]
    fn invite_state_order() {
        let mut r = InviteRecord {
            id: 1,
            label: String::new(),
            created_by: PANEL_ACTOR.into(),
            created_at: 0,
            expires_at: Some(10),
            used_at: None,
            used_by: None,
            revoked_at: None,
        };
        assert_eq!(r.state(5), InviteState::Available);
        assert_eq!(r.state(10), InviteState::Expired);
        r.revoked_at = Some(6);
        assert_eq!(r.state(7), InviteState::Revoked);
        r.used_at = Some(4);
        assert_eq!(r.state(7), InviteState::Used);
    }
}
