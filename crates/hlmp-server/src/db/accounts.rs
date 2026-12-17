//! Contas: cadastro, busca, papéis e bloqueio por senha errada.

use super::*;

impl Store {
    pub async fn create_account(
        &self,
        username: &str,
        username_key: &str,
        password_hash: &str,
        now: u64,
    ) -> StoreResult<AccountId> {
        match self {
            Self::MySql(pool) => {
                let result = sqlx::query(
                    "INSERT INTO accounts (username, username_key, password_hash, created_at, \
                     updated_at, password_changed_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(username_key)
                .bind(password_hash)
                .bind(ts(now))
                .bind(ts(now))
                .bind(ts(now))
                .execute(pool)
                .await;
                match result {
                    Ok(r) => Ok(r.last_insert_id()),
                    Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                        Err(StoreError::UsernameTaken)
                    }
                    Err(e) => Err(e.into()),
                }
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                if db.accounts.values().any(|a| a.key == username_key) {
                    return Err(StoreError::UsernameTaken);
                }
                db.next_id += 1;
                let id = db.next_id;
                let account = Account {
                    id,
                    username: username.to_owned(),
                    password_hash: password_hash.to_owned(),
                    role: Role::Player,
                    failed_logins: 0,
                    locked_until: None,
                };
                db.accounts.insert(
                    id,
                    MemAccount {
                        account,
                        key: username_key.to_owned(),
                    },
                );
                Ok(id)
            }
        }
    }

    pub async fn find_account(&self, username_key: &str) -> StoreResult<Option<Account>> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(concat!(
                    "SELECT ",
                    account_columns!(""),
                    " FROM accounts WHERE username_key = ?"
                ))
                .bind(username_key)
                .fetch_optional(pool)
                .await?;
                row.map(|r| account_from_row(&r)).transpose()
            }
            Self::Memory(db) => Ok(lock(db)
                .accounts
                .values()
                .find(|a| a.key == username_key)
                .map(|a| a.account.clone())),
        }
    }

    pub async fn set_role(&self, account_id: AccountId, role: Role) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query("UPDATE accounts SET role = ? WHERE id = ?")
                    .bind(role.as_str())
                    .bind(account_id)
                    .execute(pool)
                    .await?;
            }
            Self::Memory(db) => {
                if let Some(a) = lock(db).accounts.get_mut(&account_id) {
                    a.account.role = role;
                }
            }
        }
        Ok(())
    }

    /// Login certo: zera falhas e bloqueio, grava o horário.
    pub async fn record_login_success(&self, account_id: AccountId, now: u64) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query(
                    "UPDATE accounts SET failed_logins = 0, locked_until = NULL, \
                     last_login_at = ?, updated_at = ? WHERE id = ?",
                )
                .bind(ts(now))
                .bind(ts(now))
                .bind(account_id)
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => {
                if let Some(a) = lock(db).accounts.get_mut(&account_id) {
                    a.account.failed_logins = 0;
                    a.account.locked_until = None;
                }
            }
        }
        Ok(())
    }

    /// Senha errada: soma uma falha; ao chegar em `max_failures`, bloqueia por `lock_secs`.
    /// Retorna o fim do bloqueio, se ele foi aplicado agora.
    pub async fn record_login_failure(
        &self,
        account_id: AccountId,
        now: u64,
        max_failures: u32,
        lock_secs: u64,
    ) -> StoreResult<Option<u64>> {
        let until = now + lock_secs;
        match self {
            Self::MySql(pool) => {
                // Um único UPDATE atômico: soma a falha e, se atingir o limite, bloqueia e zera.
                sqlx::query(
                    "UPDATE accounts SET \
                       locked_until = IF(failed_logins + 1 >= ?, ?, locked_until), \
                       failed_logins = IF(failed_logins + 1 >= ?, 0, failed_logins + 1), \
                       updated_at = ? \
                     WHERE id = ?",
                )
                .bind(max_failures)
                .bind(ts(until))
                .bind(max_failures)
                .bind(ts(now))
                .bind(account_id)
                .execute(pool)
                .await?;
                let row = sqlx::query("SELECT locked_until FROM accounts WHERE id = ?")
                    .bind(account_id)
                    .fetch_optional(pool)
                    .await?;
                let locked: Option<i64> = match row {
                    Some(r) => r.try_get("locked_until")?,
                    None => None,
                };
                Ok(opt_ts(locked).filter(|t| *t == until))
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let Some(a) = db.accounts.get_mut(&account_id) else {
                    return Ok(None);
                };
                a.account.failed_logins += 1;
                if a.account.failed_logins >= max_failures {
                    a.account.failed_logins = 0;
                    a.account.locked_until = Some(until);
                    return Ok(Some(until));
                }
                Ok(None)
            }
        }
    }
}
