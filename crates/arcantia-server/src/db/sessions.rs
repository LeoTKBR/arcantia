//! Sessões de login (tokens guardados só como hash SHA-256).

use super::*;

impl Store {
    pub async fn create_session(&self, s: NewSession) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query(
                    "INSERT INTO account_sessions (token_hash, account_id, created_at, expires_at, \
                     client_version, ip_enc) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(&s.token_hash[..])
                .bind(s.account_id)
                .bind(ts(s.created_at))
                .bind(ts(s.expires_at))
                .bind(s.client_version)
                .bind(s.ip_enc)
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => {
                lock(db).sessions.insert(
                    s.token_hash,
                    MemSession {
                        account_id: s.account_id,
                        expires_at: s.expires_at,
                        revoked: false,
                    },
                );
            }
        }
        Ok(())
    }

    /// Conta dona de uma sessão válida (não expirada, não revogada). Marca o último uso.
    pub async fn session_account(
        &self,
        token_hash: TokenHash,
        now: u64,
    ) -> StoreResult<Option<Account>> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(concat!(
                    "SELECT ",
                    account_columns!("a."),
                    " FROM account_sessions s JOIN accounts a ON a.id = s.account_id \
                     WHERE s.token_hash = ? AND s.expires_at > ? AND s.revoked_at IS NULL"
                ))
                .bind(&token_hash[..])
                .bind(ts(now))
                .fetch_optional(pool)
                .await?;
                if row.is_some() {
                    sqlx::query(
                        "UPDATE account_sessions SET last_used_at = ? WHERE token_hash = ?",
                    )
                    .bind(ts(now))
                    .bind(&token_hash[..])
                    .execute(pool)
                    .await?;
                }
                row.map(|r| account_from_row(&r)).transpose()
            }
            Self::Memory(db) => {
                let db = lock(db);
                Ok(db
                    .sessions
                    .get(&token_hash)
                    .filter(|s| s.expires_at > now && !s.revoked)
                    .and_then(|s| db.accounts.get(&s.account_id))
                    .map(|a| a.account.clone()))
            }
        }
    }

    pub async fn revoke_session(&self, token_hash: TokenHash, now: u64) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query("UPDATE account_sessions SET revoked_at = ? WHERE token_hash = ?")
                    .bind(ts(now))
                    .bind(&token_hash[..])
                    .execute(pool)
                    .await?;
            }
            Self::Memory(db) => {
                if let Some(s) = lock(db).sessions.get_mut(&token_hash) {
                    s.revoked = true;
                }
            }
        }
        Ok(())
    }
}
