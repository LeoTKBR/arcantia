//! Auditoria do portal de contas (IP cifrado) e limpeza periódica.

use super::*;

impl Store {
    pub async fn audit(
        &self,
        account_id: Option<AccountId>,
        username_key: &str,
        event: AuditEvent,
        ip_enc: Option<Vec<u8>>,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                // username_key é VARCHAR(24): corta entradas abusivas (já validadas antes).
                let key: String = username_key.chars().take(24).collect();
                sqlx::query(
                    "INSERT INTO login_audit (account_id, username_key, event, ip_enc, created_at) \
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(account_id)
                .bind(key)
                .bind(event.as_str())
                .bind(ip_enc)
                .bind(ts(now))
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => lock(db).audit.push((now, event)),
        }
        Ok(())
    }

    /// Limpeza periódica: sessões vencidas/revogadas e auditoria mais antiga que
    /// `audit_retention_secs`. Retorna `(sessões, auditoria)` apagadas.
    pub async fn purge(&self, now: u64, audit_retention_secs: u64) -> StoreResult<(u64, u64)> {
        let audit_cutoff = now.saturating_sub(audit_retention_secs);
        match self {
            Self::MySql(pool) => {
                let s = sqlx::query(
                    "DELETE FROM account_sessions WHERE expires_at <= ? OR revoked_at IS NOT NULL",
                )
                .bind(ts(now))
                .execute(pool)
                .await?
                .rows_affected();
                let a = sqlx::query("DELETE FROM login_audit WHERE created_at < ?")
                    .bind(ts(audit_cutoff))
                    .execute(pool)
                    .await?
                    .rows_affected();
                Ok((s, a))
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let (s0, a0) = (db.sessions.len(), db.audit.len());
                db.sessions.retain(|_, s| s.expires_at > now && !s.revoked);
                db.audit.retain(|(t, _)| *t >= audit_cutoff);
                Ok((
                    (s0 - db.sessions.len()) as u64,
                    (a0 - db.audit.len()) as u64,
                ))
            }
        }
    }
}
