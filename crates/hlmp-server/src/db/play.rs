//! Sessões de jogo (entrada/saída) e estatísticas acumuladas.

use super::*;

impl Store {
    pub async fn start_play_session(
        &self,
        account_id: AccountId,
        now: u64,
        client_version: &str,
        ip_enc: Option<Vec<u8>>,
    ) -> StoreResult<u64> {
        match self {
            Self::MySql(pool) => {
                let version: String = client_version.chars().take(32).collect();
                let r = sqlx::query(
                    "INSERT INTO play_sessions (account_id, started_at, client_version, ip_enc) \
                     VALUES (?, ?, ?, ?)",
                )
                .bind(account_id)
                .bind(ts(now))
                .bind(version)
                .bind(ip_enc)
                .execute(pool)
                .await?;
                Ok(r.last_insert_id())
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                db.next_id += 1;
                let id = db.next_id;
                db.play_sessions.insert(id, (account_id, now, None));
                Ok(id)
            }
        }
    }

    /// Fecha a sessão de jogo e acumula as estatísticas do jogador.
    pub async fn end_play_session(
        &self,
        play_session_id: u64,
        account_id: AccountId,
        now: u64,
        reason: &str,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                let row = sqlx::query(
                    "SELECT started_at FROM play_sessions \
                     WHERE id = ? AND account_id = ? AND ended_at IS NULL FOR UPDATE",
                )
                .bind(play_session_id)
                .bind(account_id)
                .fetch_optional(&mut *tx)
                .await?;
                let Some(row) = row else {
                    return Ok(());
                };
                let started: i64 = row.try_get("started_at")?;
                let started = u64::try_from(started).unwrap_or(now);
                let reason: String = reason.chars().take(64).collect();
                sqlx::query("UPDATE play_sessions SET ended_at = ?, end_reason = ? WHERE id = ?")
                    .bind(ts(now))
                    .bind(reason)
                    .bind(play_session_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(
                    "INSERT INTO player_stats (account_id, total_play_seconds, session_count, \
                     first_join_at, last_join_at) VALUES (?, ?, 1, ?, ?) AS new \
                     ON DUPLICATE KEY UPDATE \
                       total_play_seconds = player_stats.total_play_seconds + new.total_play_seconds, \
                       session_count = player_stats.session_count + 1, \
                       first_join_at = COALESCE(player_stats.first_join_at, new.first_join_at), \
                       last_join_at = new.last_join_at",
                )
                .bind(account_id)
                .bind(now.saturating_sub(started))
                .bind(ts(started))
                .bind(ts(started))
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let Some(entry) = db.play_sessions.get_mut(&play_session_id) else {
                    return Ok(());
                };
                if entry.2.is_some() {
                    return Ok(());
                }
                entry.2 = Some(now);
                let played = now.saturating_sub(entry.1);
                let stats = db.stats.entry(account_id).or_default();
                stats.0 += played;
                stats.1 += 1;
            }
        }
        Ok(())
    }

    /// Na inicialização: fecha sessões de jogo que ficaram abertas (servidor caiu).
    pub async fn close_dangling_play_sessions(&self, now: u64) -> StoreResult<u64> {
        match self {
            Self::MySql(pool) => Ok(sqlx::query(
                "UPDATE play_sessions SET ended_at = ?, end_reason = 'servidor reiniciado' \
                 WHERE ended_at IS NULL",
            )
            .bind(ts(now))
            .execute(pool)
            .await?
            .rows_affected()),
            Self::Memory(_) => Ok(0),
        }
    }

    /// `(segundos jogados, número de sessões)`.
    pub async fn play_stats(&self, account_id: AccountId) -> StoreResult<(u64, u32)> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(
                    "SELECT total_play_seconds, session_count FROM player_stats WHERE account_id = ?",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                match row {
                    Some(r) => Ok((
                        r.try_get("total_play_seconds")?,
                        r.try_get("session_count")?,
                    )),
                    None => Ok((0, 0)),
                }
            }
            Self::Memory(db) => Ok(lock(db).stats.get(&account_id).copied().unwrap_or_default()),
        }
    }
}
