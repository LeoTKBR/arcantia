//! Saves do estado do jogador: posição atual (`player_state`) + histórico (`save_log`).
//!
//! Quem decide **quando** salvar é o mundo (`world::persistence`): login, logout, autosave
//! periódico e desligamento. Aqui só se grava e lê.

use super::*;

impl Store {
    /// Grava a posição atual e registra a entrada no histórico (mesma transação).
    pub async fn save_transform(
        &self,
        account_id: AccountId,
        t: SavedTransform,
        reason: SaveReason,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query(
                    "INSERT INTO player_state \
                     (account_id, pos_x, pos_y, pos_z, yaw, save_reason, save_count, updated_at) \
                     VALUES (?, ?, ?, ?, ?, ?, 1, ?) AS new \
                     ON DUPLICATE KEY UPDATE pos_x = new.pos_x, pos_y = new.pos_y, \
                     pos_z = new.pos_z, yaw = new.yaw, save_reason = new.save_reason, \
                     save_count = player_state.save_count + 1, updated_at = new.updated_at",
                )
                .bind(account_id)
                .bind(f64::from(t.position.x))
                .bind(f64::from(t.position.y))
                .bind(f64::from(t.position.z))
                .bind(f64::from(t.yaw))
                .bind(reason.as_str())
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO save_log (account_id, reason, pos_x, pos_y, pos_z, yaw, created_at) \
                     VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(account_id)
                .bind(reason.as_str())
                .bind(f64::from(t.position.x))
                .bind(f64::from(t.position.y))
                .bind(f64::from(t.position.z))
                .bind(f64::from(t.yaw))
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                db.transforms.insert(account_id, (t, reason, now));
                db.save_log.push(SaveEntry {
                    account_id,
                    transform: t,
                    reason,
                    created_at: now,
                });
            }
        }
        Ok(())
    }

    pub async fn load_transform(
        &self,
        account_id: AccountId,
    ) -> StoreResult<Option<SavedTransform>> {
        Ok(self.last_save(account_id).await?.map(|(t, _, _)| t))
    }

    /// Último save: posição, motivo e quando.
    pub async fn last_save(
        &self,
        account_id: AccountId,
    ) -> StoreResult<Option<(SavedTransform, SaveReason, u64)>> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(
                    "SELECT pos_x, pos_y, pos_z, yaw, save_reason, updated_at \
                     FROM player_state WHERE account_id = ?",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                row.map(|r| -> StoreResult<_> {
                    let (x, y, z, yaw): (f64, f64, f64, f64) = (
                        r.try_get("pos_x")?,
                        r.try_get("pos_y")?,
                        r.try_get("pos_z")?,
                        r.try_get("yaw")?,
                    );
                    let reason: String = r.try_get("save_reason")?;
                    let at: i64 = r.try_get("updated_at")?;
                    Ok((
                        SavedTransform {
                            position: Vec3::new(x as f32, y as f32, z as f32),
                            yaw: yaw as f32,
                        },
                        SaveReason::parse(&reason),
                        u64::try_from(at).unwrap_or(0),
                    ))
                })
                .transpose()
            }
            Self::Memory(db) => Ok(lock(db).transforms.get(&account_id).copied()),
        }
    }

    /// Histórico de saves da conta, do mais recente para o mais antigo.
    pub async fn save_history(
        &self,
        account_id: AccountId,
        limit: u32,
    ) -> StoreResult<Vec<SaveEntry>> {
        match self {
            Self::MySql(pool) => {
                let rows = sqlx::query(
                    "SELECT reason, pos_x, pos_y, pos_z, yaw, created_at FROM save_log \
                     WHERE account_id = ? ORDER BY id DESC LIMIT ?",
                )
                .bind(account_id)
                .bind(limit)
                .fetch_all(pool)
                .await?;
                rows.iter()
                    .map(|r| {
                        let reason: String = r.try_get("reason")?;
                        let (x, y, z, yaw): (f64, f64, f64, f64) = (
                            r.try_get("pos_x")?,
                            r.try_get("pos_y")?,
                            r.try_get("pos_z")?,
                            r.try_get("yaw")?,
                        );
                        let at: i64 = r.try_get("created_at")?;
                        Ok(SaveEntry {
                            account_id,
                            transform: SavedTransform {
                                position: Vec3::new(x as f32, y as f32, z as f32),
                                yaw: yaw as f32,
                            },
                            reason: SaveReason::parse(&reason),
                            created_at: u64::try_from(at).unwrap_or(0),
                        })
                    })
                    .collect()
            }
            Self::Memory(db) => Ok(lock(db)
                .save_log
                .iter()
                .rev()
                .filter(|e| e.account_id == account_id)
                .take(limit as usize)
                .copied()
                .collect()),
        }
    }

    /// Apaga histórico de saves mais antigo que `retention_secs` (a posição atual fica).
    pub async fn purge_save_log(&self, now: u64, retention_secs: u64) -> StoreResult<u64> {
        let cutoff = now.saturating_sub(retention_secs);
        match self {
            Self::MySql(pool) => Ok(sqlx::query("DELETE FROM save_log WHERE created_at < ?")
                .bind(ts(cutoff))
                .execute(pool)
                .await?
                .rows_affected()),
            Self::Memory(db) => {
                let mut db = lock(db);
                let before = db.save_log.len();
                db.save_log.retain(|e| e.created_at >= cutoff);
                Ok((before - db.save_log.len()) as u64)
            }
        }
    }
}
