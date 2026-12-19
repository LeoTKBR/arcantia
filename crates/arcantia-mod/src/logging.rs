//! Logs em arquivo (`%LOCALAPPDATA%\arcantia\data\logs\mod.log`): dentro do jogo não há console.

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

/// Inicializa o logger global. Mantenha o guard vivo até o fim do processo.
pub fn init() -> Option<WorkerGuard> {
    let dir = crate::data_dir()?.join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    let appender = tracing_appender::rolling::never(&dir, "mod.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("ARCANTIA_LOG")
        .unwrap_or_else(|_| EnvFilter::new("info,quinn=warn,arcantia_mod=debug"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .ok()?;
    Some(guard)
}
