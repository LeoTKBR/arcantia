//! Painel do servidor ARCANTIA (anfitrião): a mesma coisa que o `arcantia-server`, com janela.
//!
//! `arcantia-host [--config caminho\server.toml]` — sem argumento usa `server.toml` ao lado do
//! executável (criado na primeira execução).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chat;
mod controller;
mod logbuf;
mod map_editor;
mod metrics;
mod moderation;
mod mods;
mod players;
mod settings;

use std::path::{Path, PathBuf};

use arcantia_ui::art::{App, window_icon};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

fn config_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if (a == "--config" || a == "-c")
            && let Some(p) = args.next()
        {
            return PathBuf::from(p);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("server.toml")))
        .unwrap_or_else(|| PathBuf::from("server.toml"))
}

fn init_logging(
    buffer: logbuf::LogBuffer,
    log_dir: &Path,
) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let filter = || {
        EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,quinn=warn,sqlx=warn,igd_next=warn".into())
    };
    let screen = tracing_subscriber::fmt::layer()
        .with_writer(buffer)
        .with_ansi(false)
        .with_target(false)
        .with_filter(filter());
    let (file, guard) = match std::fs::create_dir_all(log_dir) {
        Ok(()) => {
            let appender = tracing_appender::rolling::daily(log_dir, "server.log");
            let (writer, guard) = tracing_appender::non_blocking(appender);
            let layer = tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false)
                .with_filter(filter());
            (Some(layer), Some(guard))
        }
        Err(_) => (None, None),
    };
    tracing_subscriber::registry()
        .with(screen)
        .with(file)
        .init();
    guard
}

fn main() -> anyhow::Result<()> {
    let path = config_path();
    let data_dir = arcantia_server::ServerConfig::load_or_create(&path)
        .map(|(c, _)| c.data_dir)
        .unwrap_or_else(|_| path.parent().unwrap_or(Path::new(".")).join("data"));
    let buffer = logbuf::LogBuffer::default();
    let _guard = init_logging(buffer.clone(), &data_dir.join("logs"));

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("ARCANTIA — Painel do Servidor")
        .with_inner_size([980.0, 700.0])
        .with_min_inner_size([760.0, 520.0]);
    if let Some(icon) = window_icon(App::Server) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "arcantia-host",
        options,
        Box::new(move |cc| Ok(Box::new(app::HostApp::new(cc, runtime, path, buffer)))),
    )
    .map_err(|e| anyhow::anyhow!("falha na interface: {e}"))
}
