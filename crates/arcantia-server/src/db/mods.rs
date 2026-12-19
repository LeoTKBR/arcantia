//! O que os mods guardam com `arcantia.storage` (tabela `mod_storage`): chave → JSON.

use super::*;

impl Store {
    pub async fn load_mod_storage(&self, mod_id: &str) -> StoreResult<BTreeMap<String, String>> {
        match self {
            Self::MySql(pool) => {
                let rows =
                    sqlx::query("SELECT storage_key, value FROM mod_storage WHERE mod_id = ?")
                        .bind(mod_id.as_bytes())
                        .fetch_all(pool)
                        .await?;
                rows.iter()
                    .map(|r| {
                        let key: Vec<u8> = r.try_get("storage_key")?;
                        let key = String::from_utf8_lossy(&key).into_owned();
                        Ok((key, r.try_get("value")?))
                    })
                    .collect()
            }
            Self::Memory(db) => Ok(lock(db)
                .mod_storage
                .iter()
                .filter(|((id, _), _)| id == mod_id)
                .map(|((_, key), value)| (key.clone(), value.clone()))
                .collect()),
        }
    }

    /// Grava as mudanças (`None` = apagar a chave), todas ou nenhuma.
    pub async fn save_mod_storage(
        &self,
        mod_id: &str,
        changes: &BTreeMap<String, Option<String>>,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                for (key, value) in changes {
                    let query = match value {
                        Some(value) => sqlx::query(
                            "INSERT INTO mod_storage (mod_id, storage_key, value, updated_at) \
                             VALUES (?, ?, ?, ?) AS new \
                             ON DUPLICATE KEY UPDATE value = new.value, \
                             updated_at = new.updated_at",
                        )
                        .bind(mod_id.as_bytes())
                        .bind(key.as_bytes())
                        .bind(value)
                        .bind(ts(now)),
                        None => sqlx::query(
                            "DELETE FROM mod_storage WHERE mod_id = ? AND storage_key = ?",
                        )
                        .bind(mod_id.as_bytes())
                        .bind(key.as_bytes()),
                    };
                    query.execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                for (key, value) in changes {
                    let key = (mod_id.to_owned(), key.clone());
                    match value {
                        Some(value) => db.mod_storage.insert(key, value.clone()),
                        None => db.mod_storage.remove(&key),
                    };
                }
            }
        }
        Ok(())
    }
}
