//! Launcher do HLMP: o jogador escolhe o servidor, informa o apelido e clica em Jogar.

// Sem console no build de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod launch;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info,quinn=warn")
        .init();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("HLMP — Hogwarts Legacy Multiplayer")
            .with_inner_size([820.0, 560.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "hlmp-launcher",
        options,
        Box::new(move |_cc| Ok(Box::new(app::LauncherApp::new(runtime)))),
    )
    .map_err(|e| anyhow::anyhow!("falha na interface: {e}"))
}
