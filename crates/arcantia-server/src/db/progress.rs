//! Progressão (experiência, nível, placar de PvP) e histórico de abates entre jogadores.

use super::*;
use crate::world::progression::Progress;

impl Store {
    /// Progresso atual (nível 1 e zeros se ainda não houver linha).
    pub async fn progress(&self, account_id: AccountId) -> StoreResult<Progress> {
        match self {
            Self::MySql(pool) => {
                let row = sqlx::query(
                    "SELECT experience, level, pvp_kills, pvp_deaths \
                     FROM character_progress WHERE account_id = ?",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                Ok(match row {
                    Some(r) => Progress {
                        experience: r.try_get("experience")?,
                        level: r.try_get("level")?,
                        pvp_kills: r.try_get("pvp_kills")?,
                        pvp_deaths: r.try_get("pvp_deaths")?,
                    },
                    None => Progress {
                        level: 1,
                        ..Progress::default()
                    },
                })
            }
            Self::Memory(db) => {
                Ok(lock(db)
                    .progress
                    .get(&account_id)
                    .copied()
                    .unwrap_or(Progress {
                        level: 1,
                        ..Progress::default()
                    }))
            }
        }
    }

    /// Registra um abate: grava o progresso já calculado do matador e soma uma morte à vítima
    /// (mesma transação), além do histórico.
    pub async fn record_pvp_kill(
        &self,
        killer: AccountId,
        killer_progress: Progress,
        victim: AccountId,
        mode: arcantia_protocol::PvpMode,
        xp: u64,
        now: u64,
    ) -> StoreResult<()> {
        let mode = match mode {
            arcantia_protocol::PvpMode::NoPvp => "no_pvp",
            arcantia_protocol::PvpMode::Pvp => "pvp",
            arcantia_protocol::PvpMode::PvpEnforced => "pvp_enforced",
        };
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query(
                    "INSERT INTO character_progress \
                     (account_id, experience, level, pvp_kills, pvp_deaths, updated_at) \
                     VALUES (?, ?, ?, ?, ?, ?) AS new \
                     ON DUPLICATE KEY UPDATE experience = new.experience, level = new.level, \
                     pvp_kills = new.pvp_kills, updated_at = new.updated_at",
                )
                .bind(killer)
                .bind(killer_progress.experience)
                .bind(killer_progress.level)
                .bind(killer_progress.pvp_kills)
                .bind(killer_progress.pvp_deaths)
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO character_progress (account_id, pvp_deaths, updated_at) \
                     VALUES (?, 1, ?) AS new \
                     ON DUPLICATE KEY UPDATE pvp_deaths = character_progress.pvp_deaths + 1, \
                     updated_at = new.updated_at",
                )
                .bind(victim)
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO pvp_kills (killer_id, victim_id, pvp_mode, xp_awarded, created_at) \
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(killer)
                .bind(victim)
                .bind(mode)
                .bind(xp)
                .bind(ts(now))
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                db.progress.insert(killer, killer_progress);
                let v = db.progress.entry(victim).or_insert(Progress {
                    level: 1,
                    ..Progress::default()
                });
                v.pvp_deaths += 1;
                db.pvp_kills.push((killer, victim, xp, now));
            }
        }
        Ok(())
    }
}
