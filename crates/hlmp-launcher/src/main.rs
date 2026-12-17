//! Launcher do HLMP: o jogador escolhe o servidor, entra (ou cria a conta e o personagem) e
//! clica em Jogar; o launcher abre o jogo pela loja e injeta o mod.
//!
//! - [`config`]: configuração persistente (lista de servidores, sem segredos);
//! - [`platform`]: Windows (detectar o jogo, iniciar pela loja, injetar, ler o status do mod);
//! - [`ui`]: telas (egui) com o tema do HLMP.

// Sem console no build de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod platform;
mod ui;

use hlmp_ui::art::{App, window_icon};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info,quinn=warn")
        .init();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("HLMP — Launcher")
        .with_inner_size([960.0, 700.0])
        .with_min_inner_size([760.0, 540.0]);
    if let Some(icon) = window_icon(App::Launcher) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "hlmp-launcher",
        options,
        Box::new(move |cc| Ok(Box::new(ui::LauncherApp::new(cc, runtime)))),
    )
    .map_err(|e| anyhow::anyhow!("falha na interface: {e}"))
}
