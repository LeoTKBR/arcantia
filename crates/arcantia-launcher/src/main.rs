//! Launcher do ARCANTIA: o jogador escolhe o servidor, entra (ou cria a conta e o personagem) e o
//! launcher abre o jogo, injeta o mod e acompanha até o mundo do servidor.
//!
//! - [`config`]: configuração persistente (lista de servidores, sem segredos);
//! - [`entry`]: regras puras da entrada no jogo (contagem automática, o que falta, passos);
//! - [`platform`]: Windows (detectar o jogo, iniciar pela loja, injetar, status do mod, log);
//! - [`ui`]: telas (egui) com o tema do ARCANTIA;
//! - [`cli`]: o mesmo caminho por linha de comando (`--play`), para testes automatizados.

// Sem console no build de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod config;
mod entry;
mod platform;
mod ui;

use std::process::ExitCode;

use arcantia_ui::art::{App, window_icon};
use platform::{launch, logging};

fn main() -> anyhow::Result<ExitCode> {
    let command = cli::parse(std::env::args().skip(1));
    // Antes de mexer no console: `AttachConsole` pode trocar a entrada padrão.
    let password = match &command {
        Ok(cli::Command::Play(_)) => Some(cli::read_password()),
        _ => None,
    };
    let gui = matches!(command, Ok(cli::Command::Gui));
    if !gui {
        launch::sys::attach_console();
    }
    logging::init(gui && cfg!(debug_assertions));
    tracing::info!(
        versao = env!("CARGO_PKG_VERSION"),
        protocolo = arcantia_protocol::PROTOCOL_VERSION,
        pid = std::process::id(),
        "launcher iniciado"
    );

    let runtime = || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
    };
    match command {
        Ok(cli::Command::Gui) => {
            let result = run_gui(runtime()?);
            match &result {
                Ok(()) => tracing::info!("launcher fechado"),
                Err(e) => tracing::error!("{e:#}"),
            }
            result.map(|()| ExitCode::SUCCESS)
        }
        Ok(cli::Command::Help) => {
            cli::print(cli::USAGE);
            Ok(ExitCode::SUCCESS)
        }
        Ok(cli::Command::Play(args)) => {
            if let Ok(path) = logging::path() {
                cli::print(&format!("Log: {}", path.display()));
            }
            let password = password.transpose()?.unwrap_or_default();
            let entered = cli::run(&args, password, &runtime()?);
            Ok(if entered {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Err(e) => {
            tracing::error!("linha de comando: {e}");
            cli::print(&format!("ERRO: {e}\n\n{}", cli::USAGE));
            Ok(ExitCode::from(2))
        }
    }
}

fn run_gui(runtime: tokio::runtime::Runtime) -> anyhow::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("ARCANTIA — Launcher")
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
        "arcantia-launcher",
        options,
        Box::new(move |cc| Ok(Box::new(ui::LauncherApp::new(cc, runtime)))),
    )
    .map_err(|e| anyhow::anyhow!("falha na interface: {e}"))
}
