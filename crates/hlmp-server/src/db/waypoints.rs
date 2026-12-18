//! Pontos de viagem rápida do mapa que cada personagem descobriu (tabela `character_waypoints`).

use std::collections::BTreeSet;

use super::*;

impl Store {
    /// Ids dos pontos já descobertos pela conta.
    pub async fn discovered_waypoints(
        &self,
        account_id: AccountId,
    ) -> StoreResult<BTreeSet<String>> {
        match self {
            Self::MySql(pool) => {
                let rows =
                    sqlx::query("SELECT waypoint_id FROM character_waypoints WHERE account_id = ?")
                        .bind(account_id)
                        .fetch_all(pool)
                        .await?;
                rows.iter()
                    .map(|r| Ok(r.try_get::<String, _>("waypoint_id")?))
                    .collect()
            }
            Self::Memory(db) => Ok(lock(db)
                .waypoints
                .get(&account_id)
                .cloned()
                .unwrap_or_default()),
        }
    }

    /// Grava a descoberta (repetir não muda nada).
    pub async fn discover_waypoint(
        &self,
        account_id: AccountId,
        waypoint: &str,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query(
                    "INSERT IGNORE INTO character_waypoints (account_id, waypoint_id, discovered_at) \
                     VALUES (?, ?, ?)",
                )
                .bind(account_id)
                .bind(waypoint)
                .bind(ts(now))
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => {
                lock(db)
                    .waypoints
                    .entry(account_id)
                    .or_default()
                    .insert(waypoint.to_owned());
            }
        }
        Ok(())
    }
}
