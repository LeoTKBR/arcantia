//! Personagem: criação, visual (uma única vez) e carregamento completo.

use super::*;

impl Store {
    pub async fn create_character(
        &self,
        account_id: AccountId,
        appearance: &Appearance,
        now: u64,
    ) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let r = sqlx::query(
                    "INSERT INTO characters (account_id, house, gender, created_at, updated_at) \
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(account_id)
                .bind(house_code(appearance.house))
                .bind(gender_code(appearance.gender))
                .bind(ts(now))
                .bind(ts(now))
                .execute(pool)
                .await;
                match r {
                    Ok(_) => Ok(()),
                    Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                        Err(StoreError::CharacterExists)
                    }
                    Err(e) => Err(e.into()),
                }
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                if db.characters.contains_key(&account_id) {
                    return Err(StoreError::CharacterExists);
                }
                db.characters.insert(
                    account_id,
                    StoredCharacter {
                        appearance: appearance.clone(),
                        look: None,
                    },
                );
                Ok(())
            }
        }
    }

    pub async fn character(&self, account_id: AccountId) -> StoreResult<Option<StoredCharacter>> {
        match self {
            Self::MySql(pool) => {
                let Some(row) = sqlx::query(
                    "SELECT house, gender, look_completed_at FROM characters WHERE account_id = ?",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?
                else {
                    return Ok(None);
                };
                let appearance = Appearance {
                    house: house_from(row.try_get("house")?),
                    gender: gender_from(row.try_get("gender")?),
                };
                let completed: Option<i64> = row.try_get("look_completed_at")?;
                let look = if completed.is_some() {
                    let rows = sqlx::query(
                        "SELECT slot, preset_name FROM character_presets \
                         WHERE account_id = ? ORDER BY slot",
                    )
                    .bind(account_id)
                    .fetch_all(pool)
                    .await?;
                    let mut presets = Vec::with_capacity(rows.len());
                    for r in rows {
                        let slot: u8 = r.try_get("slot")?;
                        if let Some(slot) = AvatarSlot::from_game_index(slot) {
                            presets.push(AvatarPreset {
                                slot,
                                name: r.try_get("preset_name")?,
                            });
                        }
                    }
                    Some(CharacterLook { presets })
                } else {
                    None
                };
                Ok(Some(StoredCharacter { appearance, look }))
            }
            Self::Memory(db) => Ok(lock(db).characters.get(&account_id).cloned()),
        }
    }

    /// Grava o visual criado no jogo. Só funciona uma vez: retorna `false` se o personagem
    /// já tinha visual (o cliente não pode trocar o visual depois de criado).
    pub async fn save_look(
        &self,
        account_id: AccountId,
        gender: Gender,
        look: &CharacterLook,
        now: u64,
    ) -> StoreResult<bool> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                let row = sqlx::query(
                    "SELECT look_completed_at FROM characters WHERE account_id = ? FOR UPDATE",
                )
                .bind(account_id)
                .fetch_optional(&mut *tx)
                .await?;
                let Some(row) = row else {
                    return Err(StoreError::NoCharacter);
                };
                let completed: Option<i64> = row.try_get("look_completed_at")?;
                if completed.is_some() {
                    return Ok(false);
                }
                for p in &look.presets {
                    sqlx::query(
                        "INSERT INTO character_presets (account_id, slot, preset_name) VALUES (?, ?, ?)",
                    )
                    .bind(account_id)
                    .bind(p.slot.game_index())
                    .bind(&p.name)
                    .execute(&mut *tx)
                    .await?;
                }
                sqlx::query(
                    "UPDATE characters SET gender = ?, look_completed_at = ?, updated_at = ? \
                     WHERE account_id = ?",
                )
                .bind(gender_code(gender))
                .bind(ts(now))
                .bind(ts(now))
                .bind(account_id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(true)
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let c = db
                    .characters
                    .get_mut(&account_id)
                    .ok_or(StoreError::NoCharacter)?;
                if c.look.is_some() {
                    return Ok(false);
                }
                c.appearance.gender = gender;
                c.look = Some(look.clone());
                Ok(true)
            }
        }
    }

    /// Personagem completo (com posição) para o `Welcome`/login.
    pub async fn load_full_character(&self, account: &Account) -> StoreResult<Option<Character>> {
        let Some(stored) = self.character(account.id).await? else {
            return Ok(None);
        };
        Ok(Some(Character {
            name: account.username.clone(),
            appearance: stored.appearance,
            look: stored.look,
            spawn: self.load_transform(account.id).await?,
        }))
    }
}
