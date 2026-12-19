//! Moderação: banimentos (com expiração e revogação), revogação de sessões e convites de uso
//! único (`invite_codes`, migração 0010).
//!
//! Convites: o banco guarda só o SHA-256 do código normalizado ([`InviteHash`]); o código em
//! claro existe apenas na tela do painel no momento em que é gerado (ver `crate::admin`, onde
//! ficam também os tipos públicos usados aqui).

use super::*;
use crate::admin::{
    BanRecord, InviteHash, InviteRecord, InviteRegistration, InviteState, NewInvite,
};

/// Parte do [`MemoryDb`] que pertence à moderação.
#[derive(Debug, Default)]
pub(super) struct MemModeration {
    /// Metadados de cada banimento, no mesmo índice de `MemoryDb::bans`.
    ban_meta: Vec<MemBanMeta>,
    invites: Vec<MemInvite>,
}

#[derive(Debug)]
struct MemBanMeta {
    created_by: String,
    created_at: u64,
}

#[derive(Debug)]
struct MemInvite {
    code_hash: InviteHash,
    record: InviteRecord,
    used_by_id: Option<AccountId>,
}

impl MemInvite {
    fn usable(&self, now: u64) -> bool {
        self.record.state(now) == InviteState::Available
    }
}

fn ban_from_row(r: &MySqlRow) -> StoreResult<BanRecord> {
    Ok(BanRecord {
        id: r.try_get("id")?,
        account_id: r.try_get("account_id")?,
        username: r.try_get("username")?,
        reason: r.try_get("reason")?,
        created_by: r.try_get("created_by")?,
        created_at: opt_ts(Some(r.try_get("created_at")?)).unwrap_or(0),
        expires_at: opt_ts(r.try_get("expires_at")?),
    })
}

fn invite_from_row(r: &MySqlRow) -> StoreResult<InviteRecord> {
    Ok(InviteRecord {
        id: r.try_get("id")?,
        label: r.try_get("label")?,
        created_by: r.try_get("created_by")?,
        created_at: opt_ts(Some(r.try_get("created_at")?)).unwrap_or(0),
        expires_at: opt_ts(r.try_get("expires_at")?),
        used_at: opt_ts(r.try_get("used_at")?),
        used_by: r.try_get("used_by_name")?,
        revoked_at: opt_ts(r.try_get("revoked_at")?),
    })
}

impl Store {
    pub async fn active_ban(
        &self,
        account_id: AccountId,
        now: u64,
    ) -> StoreResult<Option<ActiveBan>> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(
                    "SELECT reason, expires_at FROM account_bans \
                     WHERE account_id = ? AND revoked_at IS NULL \
                       AND (expires_at IS NULL OR expires_at > ?) \
                     ORDER BY expires_at IS NULL DESC, expires_at DESC LIMIT 1",
                )
                .bind(account_id)
                .bind(ts(now))
                .fetch_optional(pool)
                .await?;
                row.map(|r| -> StoreResult<ActiveBan> {
                    Ok(ActiveBan {
                        reason: r.try_get("reason")?,
                        expires_at: opt_ts(r.try_get("expires_at")?),
                    })
                })
                .transpose()
            }
            Self::Memory(db) => Ok(lock(db)
                .bans
                .iter()
                .find(|b| {
                    b.account_id == account_id
                        && !b.revoked
                        && b.ban.expires_at.is_none_or(|e| e > now)
                })
                .map(|b| b.ban.clone())),
        }
    }

    pub async fn ban(
        &self,
        account_id: AccountId,
        reason: &str,
        created_by: &str,
        now: u64,
        expires_at: Option<u64>,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query(
                    "INSERT INTO account_bans (account_id, reason, created_by, created_at, expires_at) \
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(account_id)
                .bind(reason)
                .bind(created_by)
                .bind(ts(now))
                .bind(expires_at.map(ts))
                .execute(pool)
                .await?;
                // Banir derruba as sessões de login.
                sqlx::query(
                    "UPDATE account_sessions SET revoked_at = ? \
                     WHERE account_id = ? AND revoked_at IS NULL",
                )
                .bind(ts(now))
                .bind(account_id)
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                db.bans.push(MemBan {
                    account_id,
                    ban: ActiveBan {
                        reason: reason.to_owned(),
                        expires_at,
                    },
                    revoked: false,
                });
                db.moderation.ban_meta.push(MemBanMeta {
                    created_by: created_by.to_owned(),
                    created_at: now,
                });
                for s in db.sessions.values_mut() {
                    if s.account_id == account_id {
                        s.revoked = true;
                    }
                }
            }
        }
        Ok(())
    }

    /// Banimentos em vigor, do mais recente para o mais antigo (no máximo `limit`).
    pub async fn active_bans(&self, now: u64, limit: u32) -> StoreResult<Vec<BanRecord>> {
        match self {
            Self::MySql(pool) => {
                let rows = sqlx::query(
                    "SELECT b.id, b.account_id, a.username, b.reason, b.created_by, \
                            b.created_at, b.expires_at \
                     FROM account_bans b JOIN accounts a ON a.id = b.account_id \
                     WHERE b.revoked_at IS NULL AND (b.expires_at IS NULL OR b.expires_at > ?) \
                     ORDER BY b.created_at DESC, b.id DESC LIMIT ?",
                )
                .bind(ts(now))
                .bind(limit)
                .fetch_all(pool)
                .await?;
                rows.iter().map(ban_from_row).collect()
            }
            Self::Memory(db) => {
                let db = lock(db);
                let mut out: Vec<BanRecord> = db
                    .bans
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| !b.revoked && b.ban.expires_at.is_none_or(|e| e > now))
                    .map(|(i, b)| {
                        let meta = db.moderation.ban_meta.get(i);
                        BanRecord {
                            id: i as u64 + 1,
                            account_id: b.account_id,
                            username: db
                                .accounts
                                .get(&b.account_id)
                                .map(|a| a.account.username.clone())
                                .unwrap_or_default(),
                            reason: b.ban.reason.clone(),
                            created_by: meta.map(|m| m.created_by.clone()).unwrap_or_default(),
                            created_at: meta.map_or(0, |m| m.created_at),
                            expires_at: b.ban.expires_at,
                        }
                    })
                    .collect();
                out.sort_by_key(|r| std::cmp::Reverse((r.created_at, r.id)));
                out.truncate(limit as usize);
                Ok(out)
            }
        }
    }

    /// Revoga todos os banimentos em vigor da conta. Retorna quantos foram revogados.
    pub async fn unban(&self, account_id: AccountId, now: u64) -> StoreResult<u64> {
        match self {
            Self::MySql(pool) => Ok(sqlx::query(
                "UPDATE account_bans SET revoked_at = ? \
                 WHERE account_id = ? AND revoked_at IS NULL \
                   AND (expires_at IS NULL OR expires_at > ?)",
            )
            .bind(ts(now))
            .bind(account_id)
            .bind(ts(now))
            .execute(pool)
            .await?
            .rows_affected()),
            Self::Memory(db) => {
                let mut n = 0;
                for b in lock(db).bans.iter_mut() {
                    if b.account_id == account_id
                        && !b.revoked
                        && b.ban.expires_at.is_none_or(|e| e > now)
                    {
                        b.revoked = true;
                        n += 1;
                    }
                }
                Ok(n)
            }
        }
    }

    /// Grava um convite novo. Retorna o id.
    pub async fn create_invite(&self, invite: NewInvite) -> StoreResult<u64> {
        match self {
            Self::MySql(pool) => Ok(sqlx::query(
                "INSERT INTO invite_codes (code_hash, label, created_by, created_at, expires_at) \
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(&invite.code_hash[..])
            .bind(&invite.label)
            .bind(&invite.created_by)
            .bind(ts(invite.created_at))
            .bind(invite.expires_at.map(ts))
            .execute(pool)
            .await?
            .last_insert_id()),
            Self::Memory(db) => {
                let mut db = lock(db);
                let id = db.moderation.invites.len() as u64 + 1;
                db.moderation.invites.push(MemInvite {
                    code_hash: invite.code_hash,
                    record: InviteRecord {
                        id,
                        label: invite.label,
                        created_by: invite.created_by,
                        created_at: invite.created_at,
                        expires_at: invite.expires_at,
                        used_at: None,
                        used_by: None,
                        revoked_at: None,
                    },
                    used_by_id: None,
                });
                Ok(id)
            }
        }
    }

    /// Convites, do mais recente para o mais antigo (no máximo `limit`).
    pub async fn invites(&self, limit: u32) -> StoreResult<Vec<InviteRecord>> {
        match self {
            Self::MySql(pool) => {
                let rows = sqlx::query(
                    "SELECT i.id, i.label, i.created_by, i.created_at, i.expires_at, i.used_at, \
                            a.username AS used_by_name, i.revoked_at \
                     FROM invite_codes i LEFT JOIN accounts a ON a.id = i.used_by \
                     ORDER BY i.created_at DESC, i.id DESC LIMIT ?",
                )
                .bind(limit)
                .fetch_all(pool)
                .await?;
                rows.iter().map(invite_from_row).collect()
            }
            Self::Memory(db) => {
                let db = lock(db);
                let mut out: Vec<InviteRecord> = db
                    .moderation
                    .invites
                    .iter()
                    .map(|i| {
                        let mut r = i.record.clone();
                        r.used_by = i
                            .used_by_id
                            .and_then(|id| db.accounts.get(&id))
                            .map(|a| a.account.username.clone());
                        r
                    })
                    .collect();
                out.sort_by_key(|r| std::cmp::Reverse((r.created_at, r.id)));
                out.truncate(limit as usize);
                Ok(out)
            }
        }
    }

    /// Revoga um convite ainda não usado. Retorna `false` se ele não existe, já foi usado ou
    /// já estava revogado.
    pub async fn revoke_invite(&self, id: u64, now: u64) -> StoreResult<bool> {
        match self {
            Self::MySql(pool) => Ok(sqlx::query(
                "UPDATE invite_codes SET revoked_at = ? \
                 WHERE id = ? AND used_at IS NULL AND revoked_at IS NULL",
            )
            .bind(ts(now))
            .bind(id)
            .execute(pool)
            .await?
            .rows_affected()
                == 1),
            Self::Memory(db) => {
                let mut db = lock(db);
                match db.moderation.invites.iter_mut().find(|i| i.record.id == id) {
                    Some(i) if i.record.used_at.is_none() && i.record.revoked_at.is_none() => {
                        i.record.revoked_at = Some(now);
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
        }
    }

    /// O convite existe e ainda pode ser usado? Só uma checagem rápida antes do hash da senha:
    /// o consumo de verdade é atômico em [`Store::register_with_invite`].
    pub async fn invite_usable(&self, code_hash: &InviteHash, now: u64) -> StoreResult<bool> {
        match self {
            Self::MySql(pool) => Ok(sqlx::query(
                "SELECT id FROM invite_codes \
                 WHERE code_hash = ? AND used_at IS NULL AND revoked_at IS NULL \
                   AND (expires_at IS NULL OR expires_at > ?)",
            )
            .bind(&code_hash[..])
            .bind(ts(now))
            .fetch_optional(pool)
            .await?
            .is_some()),
            Self::Memory(db) => Ok(lock(db)
                .moderation
                .invites
                .iter()
                .any(|i| i.code_hash == *code_hash && i.usable(now))),
        }
    }

    /// Cria a conta consumindo o convite, tudo ou nada: se o convite não for mais válido
    /// (outro cadastro o usou antes, por exemplo), nada é gravado; se o nome já existir, o
    /// convite continua disponível.
    pub async fn register_with_invite(
        &self,
        username: &str,
        username_key: &str,
        password_hash: &str,
        now: u64,
        code_hash: &InviteHash,
    ) -> StoreResult<InviteRegistration> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                // O UPDATE trava a linha: um cadastro concorrente com o mesmo código espera e
                // depois não encontra mais o convite livre.
                let consumed = sqlx::query(
                    "UPDATE invite_codes SET used_at = ? \
                     WHERE code_hash = ? AND used_at IS NULL AND revoked_at IS NULL \
                       AND (expires_at IS NULL OR expires_at > ?)",
                )
                .bind(ts(now))
                .bind(&code_hash[..])
                .bind(ts(now))
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if consumed != 1 {
                    tx.rollback().await?;
                    return Ok(InviteRegistration::InvalidInvite);
                }
                let inserted = sqlx::query(
                    "INSERT INTO accounts (username, username_key, password_hash, created_at, \
                     updated_at, password_changed_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(username_key)
                .bind(password_hash)
                .bind(ts(now))
                .bind(ts(now))
                .bind(ts(now))
                .execute(&mut *tx)
                .await;
                let account_id = match inserted {
                    Ok(r) => r.last_insert_id(),
                    Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                        tx.rollback().await?;
                        return Err(StoreError::UsernameTaken);
                    }
                    Err(e) => return Err(e.into()),
                };
                sqlx::query("UPDATE invite_codes SET used_by = ? WHERE code_hash = ?")
                    .bind(account_id)
                    .bind(&code_hash[..])
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                Ok(InviteRegistration::Created(account_id))
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let Some(index) = db
                    .moderation
                    .invites
                    .iter()
                    .position(|i| i.code_hash == *code_hash && i.usable(now))
                else {
                    return Ok(InviteRegistration::InvalidInvite);
                };
                if db.accounts.values().any(|a| a.key == username_key) {
                    return Err(StoreError::UsernameTaken);
                }
                db.next_id += 1;
                let id = db.next_id;
                db.accounts.insert(
                    id,
                    MemAccount {
                        account: Account {
                            id,
                            username: username.to_owned(),
                            password_hash: password_hash.to_owned(),
                            role: Role::Player,
                            failed_logins: 0,
                            locked_until: None,
                        },
                        key: username_key.to_owned(),
                    },
                );
                if let Some(invite) = db.moderation.invites.get_mut(index) {
                    invite.record.used_at = Some(now);
                    invite.used_by_id = Some(id);
                }
                Ok(InviteRegistration::Created(id))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Rodam com o banco em memória e, se `ARCANTIA_TEST_MYSQL_URL` estiver definido, também contra
    //! um MySQL real (nomes e hashes únicos; as listas são filtradas pelos ids deste teste).
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::security::auth::random_bytes;

    fn unique(prefix: &str) -> String {
        format!("{prefix}{}", hex::encode(random_bytes::<5>().unwrap()))
    }

    fn invite(hash: InviteHash, now: u64, expires_at: Option<u64>) -> NewInvite {
        NewInvite {
            code_hash: hash,
            label: "teste".into(),
            created_by: "painel".into(),
            created_at: now,
            expires_at,
        }
    }

    async fn account(store: &Store, prefix: &str) -> (AccountId, String) {
        let name = unique(prefix);
        let id = store
            .create_account(&name, &name.to_lowercase(), "h", 10)
            .await
            .unwrap();
        (id, name)
    }

    async fn bans_of(store: &Store, now: u64, ids: &[AccountId]) -> Vec<BanRecord> {
        let mut bans = store.active_bans(now, 10_000).await.unwrap();
        bans.retain(|b| ids.contains(&b.account_id));
        bans
    }

    async fn invite_by_id(store: &Store, id: u64) -> InviteRecord {
        store
            .invites(10_000)
            .await
            .unwrap()
            .into_iter()
            .find(|i| i.id == id)
            .unwrap()
    }

    async fn exercise(store: Store) {
        // Banimentos: listagem, expiração e revogação.
        let (alice, alice_name) = account(&store, "A").await;
        let (bob, _) = account(&store, "B").await;
        store
            .ban(alice, "trapaça", "painel", 100, None)
            .await
            .unwrap();
        store
            .ban(bob, "spam", "painel", 200, Some(300))
            .await
            .unwrap();
        let bans = bans_of(&store, 250, &[alice, bob]).await;
        assert_eq!(bans.len(), 2);
        assert_eq!(bans[0].account_id, bob, "mais recente primeiro");
        assert_eq!(bans[1].username, alice_name);
        assert_eq!(bans[1].reason, "trapaça");
        assert_eq!(bans[1].created_by, "painel");
        assert_eq!((bans[1].created_at, bans[1].expires_at), (100, None));
        // O de Bob venceu.
        assert_eq!(bans_of(&store, 300, &[alice, bob]).await.len(), 1);
        assert_eq!(store.unban(alice, 400).await.unwrap(), 1);
        assert_eq!(store.unban(alice, 400).await.unwrap(), 0);
        assert!(store.active_ban(alice, 400).await.unwrap().is_none());
        assert!(bans_of(&store, 400, &[alice, bob]).await.is_empty());

        // Convite de uso único.
        let hash: InviteHash = random_bytes().unwrap();
        let other: InviteHash = random_bytes().unwrap();
        let id = store.create_invite(invite(hash, 10, None)).await.unwrap();
        assert!(store.invite_usable(&hash, 20).await.unwrap());
        assert!(!store.invite_usable(&other, 20).await.unwrap());
        let carol = unique("C");
        let r = store
            .register_with_invite(&carol, &carol.to_lowercase(), "h", 20, &hash)
            .await
            .unwrap();
        let InviteRegistration::Created(carol_id) = r else {
            panic!("{r:?}");
        };
        assert!(!store.invite_usable(&hash, 21).await.unwrap());
        let dave = unique("D");
        assert_eq!(
            store
                .register_with_invite(&dave, &dave.to_lowercase(), "h", 21, &hash)
                .await
                .unwrap(),
            InviteRegistration::InvalidInvite
        );
        assert!(
            store
                .find_account(&dave.to_lowercase())
                .await
                .unwrap()
                .is_none()
        );
        let record = invite_by_id(&store, id).await;
        assert_eq!(record.used_by.as_deref(), Some(carol.as_str()));
        assert_eq!(record.used_at, Some(20));
        assert_eq!(record.state(30), InviteState::Used);
        assert_eq!(
            store
                .find_account(&carol.to_lowercase())
                .await
                .unwrap()
                .map(|a| a.id),
            Some(carol_id)
        );
        // Usado não pode ser revogado.
        assert!(!store.revoke_invite(id, 30).await.unwrap());

        // Nome já usado não gasta o convite; validade respeitada.
        let hash: InviteHash = random_bytes().unwrap();
        let id = store
            .create_invite(invite(hash, 10, Some(100)))
            .await
            .unwrap();
        assert!(matches!(
            store
                .register_with_invite(&carol.to_uppercase(), &carol.to_lowercase(), "h", 20, &hash)
                .await,
            Err(StoreError::UsernameTaken)
        ));
        assert!(store.invite_usable(&hash, 20).await.unwrap());
        assert!(!store.invite_usable(&hash, 100).await.unwrap());
        let frank = unique("F");
        assert_eq!(
            store
                .register_with_invite(&frank, &frank.to_lowercase(), "h", 100, &hash)
                .await
                .unwrap(),
            InviteRegistration::InvalidInvite
        );
        assert_eq!(
            invite_by_id(&store, id).await.state(100),
            InviteState::Expired
        );

        // Revogado não serve.
        let hash: InviteHash = random_bytes().unwrap();
        let id = store.create_invite(invite(hash, 10, None)).await.unwrap();
        assert!(store.revoke_invite(id, 11).await.unwrap());
        assert!(!store.revoke_invite(id, 12).await.unwrap());
        assert!(!store.invite_usable(&hash, 12).await.unwrap());
        assert_eq!(
            invite_by_id(&store, id).await.state(12),
            InviteState::Revoked
        );
    }

    #[tokio::test]
    async fn memory_moderation() {
        exercise(Store::memory()).await;
    }

    #[tokio::test]
    async fn mysql_moderation_when_configured() {
        let Ok(url) = std::env::var("ARCANTIA_TEST_MYSQL_URL") else {
            eprintln!(
                "ARCANTIA_TEST_MYSQL_URL não definido; teste de moderação com MySQL ignorado"
            );
            return;
        };
        let options: MySqlConnectOptions = url.parse().unwrap();
        exercise(Store::connect_mysql(options).await.unwrap()).await;
    }
}
