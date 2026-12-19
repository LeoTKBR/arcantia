//! `arcantia.storage` no banco. A thread dos mods trabalha numa cópia em memória e manda as mudanças
//! para cá; só esta task toca o banco. Canal próprio: um mod gravando muito não atrasa os saves.

use std::collections::BTreeMap;

use tokio::sync::{mpsc, oneshot};
use tracing::warn;

use crate::db::Store;

pub const QUEUE: usize = 256;
/// Limites por mod. O valor é medido em bytes do JSON.
pub const MAX_KEYS: usize = 1000;
pub const MAX_KEY_CHARS: usize = 128;
pub const MAX_VALUE_BYTES: usize = 16 * 1024;

pub type Changes = BTreeMap<String, Option<String>>;

#[derive(Debug)]
pub enum StorageCmd {
    Load {
        mod_id: String,
        reply: oneshot::Sender<Result<BTreeMap<String, String>, String>>,
    },
    Save {
        mod_id: String,
        changes: Changes,
    },
}

/// Cópia em memória do que um mod guardou, com o que falta gravar.
#[derive(Debug, Default)]
pub struct Cache {
    pub data: BTreeMap<String, String>,
    pub dirty: Changes,
}

impl Cache {
    pub fn set(&mut self, key: &str, json: String) -> Result<(), String> {
        if key.is_empty() || key.chars().count() > MAX_KEY_CHARS {
            return Err(format!(
                "a chave deve ter de 1 a {MAX_KEY_CHARS} caracteres"
            ));
        }
        if json.len() > MAX_VALUE_BYTES {
            return Err(format!(
                "valor grande demais: {} bytes (máximo {MAX_VALUE_BYTES})",
                json.len()
            ));
        }
        match self.data.get(key) {
            Some(old) if *old == json => return Ok(()),
            None if self.data.len() >= MAX_KEYS => {
                return Err(format!("o mod já guarda {MAX_KEYS} chaves"));
            }
            _ => {}
        }
        self.dirty.insert(key.to_owned(), Some(json.clone()));
        self.data.insert(key.to_owned(), json);
        Ok(())
    }

    pub fn delete(&mut self, key: &str) -> bool {
        let existed = self.data.remove(key).is_some();
        if existed {
            self.dirty.insert(key.to_owned(), None);
        }
        existed
    }
}

/// Atende até a thread dos mods terminar.
pub async fn run(store: Store, mut rx: mpsc::Receiver<StorageCmd>) {
    while let Some(cmd) = rx.recv().await {
        match cmd {
            StorageCmd::Load { mod_id, reply } => {
                let data = store.load_mod_storage(&mod_id).await;
                let _ = reply.send(data.map_err(|e| e.to_string()));
            }
            StorageCmd::Save { mod_id, changes } => {
                let now = crate::now_unix();
                let saved = crate::retry(
                    "os dados de um mod",
                    crate::CHAT_RETRY_SECS,
                    || rx.is_closed(),
                    || store.save_mod_storage(&mod_id, &changes, now),
                );
                if let Err(e) = saved.await {
                    warn!(
                        mod_id,
                        chaves = changes.len(),
                        "dados do mod não gravados: {e}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_enforces_limits_and_tracks_changes() {
        let mut c = Cache::default();
        c.set("a", "1".into()).unwrap();
        c.dirty.clear();
        c.set("a", "1".into()).unwrap();
        assert!(c.dirty.is_empty(), "igual ao que já estava");
        assert!(c.set("", "1".into()).is_err());
        assert!(c.set(&"é".repeat(MAX_KEY_CHARS), "1".into()).is_ok());
        assert!(c.set(&"é".repeat(MAX_KEY_CHARS + 1), "1".into()).is_err());
        assert!(c.set("b", "x".repeat(MAX_VALUE_BYTES + 1)).is_err());
        while c.data.len() < MAX_KEYS {
            c.set(&c.data.len().to_string(), "1".into()).unwrap();
        }
        assert!(c.set("mais uma", "1".into()).is_err());
        assert!(c.set("a", "2".into()).is_ok(), "trocar o valor pode");
        assert!(c.delete("a") && !c.delete("a"));
        assert_eq!(c.dirty["a"], None);
    }
}
