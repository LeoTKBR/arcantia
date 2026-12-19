//! Registro do chat global (tabela `chat_messages`): gravação em lote, consulta e retenção.

use arcantia_protocol::ChatEntry;

use super::*;
use crate::world::chat::ChatRecord;

/// Mensagens apagadas por vez na limpeza: uma exclusão gigante seguraria a tabela e atrasaria a
/// gravação das mensagens novas.
pub const PURGE_BATCH: u64 = 5_000;

/// Mensagem gravada. Os ids crescem na ordem em que as mensagens foram distribuídas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub id: u64,
    pub record: ChatRecord,
}

impl Store {
    /// Grava as mensagens na ordem recebida, todas ou nenhuma.
    pub async fn save_chat(&self, records: &[ChatRecord]) -> StoreResult<()> {
        match self {
            Self::MySql(pool) => {
                let mut tx = pool.begin().await?;
                for r in records {
                    sqlx::query(
                        "INSERT INTO chat_messages (account_id, nickname, message, sent_at) \
                         VALUES (?, ?, ?, ?)",
                    )
                    .bind(r.account_id)
                    .bind(&r.nickname)
                    .bind(&r.text)
                    .bind(ts(r.sent_at))
                    .execute(&mut *tx)
                    .await?;
                }
                tx.commit().await?;
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                for r in records {
                    db.chat_next_id += 1;
                    let id = db.chat_next_id;
                    db.chat.push(ChatMessage {
                        id,
                        record: r.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Mensagens da mais nova para a mais antiga. `account` filtra por quem falou; `before_id`
    /// continua uma consulta anterior (só as mais antigas que ele).
    pub async fn chat_log(
        &self,
        account: Option<AccountId>,
        before_id: Option<u64>,
        limit: u32,
    ) -> StoreResult<Vec<ChatMessage>> {
        let before = before_id.unwrap_or(u64::MAX);
        match self {
            Self::MySql(pool) => {
                let query = match account {
                    Some(account) => sqlx::query(
                        "SELECT id, account_id, nickname, message, sent_at FROM chat_messages \
                         WHERE account_id = ? AND id < ? ORDER BY id DESC LIMIT ?",
                    )
                    .bind(account),
                    None => sqlx::query(
                        "SELECT id, account_id, nickname, message, sent_at FROM chat_messages \
                         WHERE id < ? ORDER BY id DESC LIMIT ?",
                    ),
                };
                let rows = query.bind(before).bind(limit).fetch_all(pool).await?;
                rows.iter()
                    .map(|r| {
                        Ok(ChatMessage {
                            id: r.try_get("id")?,
                            record: ChatRecord {
                                account_id: r.try_get("account_id")?,
                                nickname: r.try_get("nickname")?,
                                text: r.try_get("message")?,
                                sent_at: opt_ts(Some(r.try_get("sent_at")?)).unwrap_or(0),
                            },
                        })
                    })
                    .collect()
            }
            Self::Memory(db) => Ok(lock(db)
                .chat
                .iter()
                .rev()
                .filter(|m| m.id < before && account.is_none_or(|a| a == m.record.account_id))
                .take(limit as usize)
                .cloned()
                .collect()),
        }
    }

    /// As últimas `limit` mensagens, da mais antiga para a mais nova (histórico de quem entra).
    pub async fn recent_chat(&self, limit: u32) -> StoreResult<Vec<ChatEntry>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut messages = self.chat_log(None, None, limit).await?;
        messages.reverse();
        Ok(messages
            .into_iter()
            .map(|m| ChatEntry {
                nickname: m.record.nickname,
                text: m.record.text,
                sent_at: m.record.sent_at,
            })
            .collect())
    }

    /// Apaga até [`PURGE_BATCH`] mensagens anteriores a `cutoff`. Retorna quantas: se vier o lote
    /// cheio, há mais (quem chama repete, podendo parar no meio).
    pub async fn purge_chat(&self, cutoff: u64) -> StoreResult<u64> {
        match self {
            Self::MySql(pool) => {
                let deleted = sqlx::query("DELETE FROM chat_messages WHERE sent_at < ? LIMIT ?")
                    .bind(ts(cutoff))
                    .bind(PURGE_BATCH)
                    .execute(pool)
                    .await?;
                Ok(deleted.rows_affected())
            }
            Self::Memory(db) => {
                let mut db = lock(db);
                let before = db.chat.len();
                db.chat.retain(|m| m.record.sent_at >= cutoff);
                Ok((before - db.chat.len()) as u64)
            }
        }
    }
}
