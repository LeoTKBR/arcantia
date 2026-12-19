//! Inventário (ouro e itens) e gravação do progresso fora de abates de PvP.

use arcantia_protocol::{Inventory, ItemStack};

use super::*;
use crate::world::progression::Progress;

impl Store {
    /// Inventário do personagem. Sem linha na carteira = personagem novo: `starting_gold` e
    /// nenhum item.
    pub async fn inventory(
        &self,
        account_id: AccountId,
        starting_gold: u64,
    ) -> StoreResult<Inventory> {
        match self {
            Self::MySql(pool) => {
                let wallet = sqlx::query("SELECT gold FROM character_wallet WHERE account_id = ?")
                    .bind(account_id)
                    .fetch_optional(pool)
                    .await?;
                let Some(wallet) = wallet else {
                    return Ok(Inventory {
                        gold: starting_gold,
                        items: Vec::new(),
                    });
                };
                let rows = sqlx::query(
                    "SELECT item_id, quantity FROM character_items \
                     WHERE account_id = ? ORDER BY sort_order, item_id",
                )
                .bind(account_id)
                .fetch_all(pool)
                .await?;
                let items = rows
                    .iter()
                    .map(|r| {
                        Ok(ItemStack {
                            item: r.try_get("item_id")?,
                            quantity: r.try_get("quantity")?,
                        })
                    })
                    .collect::<Result<Vec<_>, sqlx::Error>>()?;
                Ok(Inventory {
                    gold: wallet.try_get("gold")?,
                    items,
                })
            }
            Self::Memory(db) => {
                Ok(lock(db)
                    .inventories
                    .get(&account_id)
                    .cloned()
                    .unwrap_or(Inventory {
                        gold: starting_gold,
                        items: Vec::new(),
                    }))
            }
        }
    }

    /// Grava o inventário inteiro (ouro + itens) numa transação.
    pub async fn save_inventory(
        &self,
        account_id: AccountId,
        inventory: &Inventory,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query(
                    "INSERT INTO character_wallet (account_id, gold, updated_at) \
                     VALUES (?, ?, ?) AS new \
                     ON DUPLICATE KEY UPDATE gold = new.gold, updated_at = new.updated_at",
                )
                .bind(account_id)
                .bind(inventory.gold)
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                sqlx::query("DELETE FROM character_items WHERE account_id = ?")
                    .bind(account_id)
                    .execute(&mut *tx)
                    .await?;
                for (order, stack) in inventory.items.iter().enumerate() {
                    if stack.quantity == 0 {
                        continue;
                    }
                    sqlx::query(
                        "INSERT INTO character_items \
                         (account_id, item_id, quantity, sort_order, updated_at) \
                         VALUES (?, ?, ?, ?, ?)",
                    )
                    .bind(account_id)
                    .bind(&stack.item)
                    .bind(stack.quantity)
                    .bind(u32::try_from(order).unwrap_or(u32::MAX))
                    .bind(ts(now))
                    .execute(&mut *tx)
                    .await?;
                }
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut inventory = inventory.clone();
                inventory.items.retain(|s| s.quantity > 0);
                lock(db).inventories.insert(account_id, inventory);
            }
        }
        Ok(())
    }

    /// Grava o progresso completo (XP, nível, placar de PvP). Usado depois de abater criaturas.
    pub async fn save_progress(
        &self,
        account_id: AccountId,
        progress: Progress,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                sqlx::query(
                    "INSERT INTO character_progress \
                     (account_id, experience, level, pvp_kills, pvp_deaths, updated_at) \
                     VALUES (?, ?, ?, ?, ?, ?) AS new \
                     ON DUPLICATE KEY UPDATE experience = new.experience, level = new.level, \
                     pvp_kills = new.pvp_kills, pvp_deaths = new.pvp_deaths, \
                     updated_at = new.updated_at",
                )
                .bind(account_id)
                .bind(progress.experience)
                .bind(progress.level.max(1))
                .bind(progress.pvp_kills)
                .bind(progress.pvp_deaths)
                .bind(ts(now))
                .execute(pool)
                .await?;
            }
            Self::Memory(db) => {
                lock(db).progress.insert(account_id, progress);
            }
        }
        Ok(())
    }
}
