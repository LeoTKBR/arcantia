//! Log do launcher em `%LOCALAPPDATA%\arcantia\data\logs\launcher.log`, ao lado do `mod.log`.
//!
//! O launcher é um app de janela (sem console): este arquivo é a única forma de saber onde ele
//! parou. **Nunca** registre senha nem token.

use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;

use tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriterExt};

use super::launch;

const LOG_FILE: &str = "launcher.log";
/// Acima disto o log vira `launcher.old.log` ao abrir o launcher.
const MAX_LOG_SIZE: u64 = 2 * 1024 * 1024;

pub fn path() -> anyhow::Result<PathBuf> {
    Ok(launch::log_dir()?.join(LOG_FILE))
}

fn open() -> anyhow::Result<File> {
    let path = path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_SIZE) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    Ok(OpenOptions::new().create(true).append(true).open(path)?)
}

/// Inicia o log em arquivo (e no terminal, com `console`). Pânicos também são registrados.
pub fn init(console: bool) {
    let file = open();
    let problem = file.as_ref().err().map(|e| format!("{e:#}"));
    let writer = match (file, console) {
        (Ok(f), true) => BoxMakeWriter::new(Mutex::new(f).and(std::io::stdout)),
        (Ok(f), false) => BoxMakeWriter::new(Mutex::new(f)),
        (Err(_), true) => BoxMakeWriter::new(std::io::stdout),
        (Err(_), false) => BoxMakeWriter::new(std::io::sink),
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter("info,quinn=warn,wgpu_core=warn,wgpu_hal=warn,egui_wgpu=warn")
        .with_ansi(false)
        .with_writer(writer)
        .try_init();
    if let Some(e) = problem {
        tracing::warn!("sem log em arquivo: {e}");
    }
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        tracing::error!("erro interno do launcher: {panic}");
        default_hook(panic);
    }));
}
