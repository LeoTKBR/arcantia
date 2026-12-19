//! Status do mod para o launcher (`%LOCALAPPDATA%\arcantia\data\mod-status.json`).
//!
//! Dentro do jogo não há console: é por este arquivo que o launcher mostra ao jogador em que
//! etapa o mod está (conectando, criando personagem, erro...).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use arcantia_protocol::handoff::{ModStage, ModStatus, STATUS_FILE_NAME};
use tracing::{info, warn};

/// Para onde o runtime reporta etapas.
pub trait Reporter {
    fn stage(&self, stage: ModStage, message: &str);
    /// O servidor aceitou a entrada (o runtime apaga o ticket aqui).
    fn connected(&self) {}
}

/// Não reporta nada (testes).
#[derive(Debug, Default)]
pub struct NullReporter;

impl Reporter for NullReporter {
    fn stage(&self, _stage: ModStage, _message: &str) {}
}

/// Grava `mod-status.json` no diretório de dados e apaga o ticket ao conectar.
#[derive(Debug)]
pub struct FileReporter {
    dir: PathBuf,
}

impl FileReporter {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }
}

impl Reporter for FileReporter {
    fn stage(&self, stage: ModStage, message: &str) {
        info!(?stage, "{message}");
        let status = ModStatus {
            stage,
            message: message.to_owned(),
            pid: std::process::id(),
            updated_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        if let Err(e) = write_atomic(&self.dir.join(STATUS_FILE_NAME), &status) {
            warn!("não foi possível gravar o status: {e}");
        }
    }

    fn connected(&self) {
        super::ticket::consume(&self.dir);
    }
}

/// Grava num temporário e renomeia: o launcher nunca lê um JSON pela metade.
fn write_atomic(path: &Path, status: &ModStatus) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(status)?)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_status_file() {
        let dir = std::env::temp_dir().join(format!("arcantia-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = FileReporter::new(&dir);
        r.stage(ModStage::Connecting, "conectando");
        r.stage(ModStage::Connected, "ok");
        let text = std::fs::read_to_string(dir.join(STATUS_FILE_NAME)).unwrap();
        let s: ModStatus = serde_json::from_str(&text).unwrap();
        assert_eq!(s.stage, ModStage::Connected);
        assert_eq!(s.pid, std::process::id());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
