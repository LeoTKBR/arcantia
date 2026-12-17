//! Interface do launcher (egui), com o tema do HLMP (`hlmp-ui`).
//!
//! Fluxo do jogador, tudo validado pelo **servidor** (fonte de verdade):
//! 1. escolher o servidor → status e regras (PvP, vagas) pelo portal de contas; o fingerprint é
//!    gravado no primeiro contato;
//! 2. **Entrar** ou **Cadastrar** (usuário + senha; código de convite se o servidor exigir);
//! 3. conta nova: escolher casa e corpo → o servidor cria o personagem; o visual é feito no
//!    criador do próprio jogo e enviado pelo mod para o banco do servidor;
//! 4. **Jogar**: abre o jogo pela loja, injeta o mod e acompanha o status até "No servidor".
//!
//! Organização:
//! - [`state`]: tipos de estado (eventos, sondagens, sessão, formulário);
//! - [`actions`]: rede e inicialização em background, tratamento das respostas;
//! - [`servers`], [`account`], [`character`], [`play`]: uma tela/seção por arquivo;
//! - [`format`]: funções puras de apresentação.
//!
//! Senha e token nunca são gravados na configuração; o token só vai para o ticket do mod.

mod account;
mod actions;
mod character;
mod format;
mod play;
mod servers;
mod state;

use std::sync::mpsc;
use std::time::Instant;

use eframe::egui;
use hlmp_protocol::PROTOCOL_VERSION;
use hlmp_protocol::accounts::AccountAction;
use hlmp_protocol::handoff::ModStatus;
use hlmp_ui::art::{App, Art};
use hlmp_ui::{Icon, theme, widgets};

use crate::config::LauncherConfig;
use crate::platform::game::{self, GameInstall};
use crate::platform::launch;
use state::{Event, Form, Probe, Request, Session};

pub struct LauncherApp {
    config: LauncherConfig,
    runtime: tokio::runtime::Runtime,
    events_tx: mpsc::Sender<Event>,
    events_rx: mpsc::Receiver<Event>,
    art: Art,

    /// Uma sondagem por servidor da lista (mesma ordem de `config.servers`).
    probes: Vec<Probe>,
    game: Option<GameInstall>,

    form: Form,
    busy: bool,
    /// Mensagem da seção de conta: `(é erro, texto)`.
    message: Option<(bool, String)>,
    session: Option<Session>,

    launching: bool,
    game_pid: Option<u32>,
    mod_status: Option<ModStatus>,
    last_poll: Option<Instant>,
    log: Vec<String>,
    show_log: bool,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, runtime: tokio::runtime::Runtime) -> Self {
        theme::apply(&cc.egui_ctx);
        let config = LauncherConfig::load();
        let (events_tx, events_rx) = mpsc::channel();
        let probes = config.servers.iter().map(|_| Probe::Unknown).collect();
        let game = config
            .game_exe
            .clone()
            .map(GameInstall::from_manual)
            .or_else(game::detect);
        let username = config
            .selected_server()
            .map(|s| s.username.clone())
            .unwrap_or_default();
        let mut log = vec![format!(
            "HLMP launcher v{} — protocolo {PROTOCOL_VERSION}",
            env!("CARGO_PKG_VERSION")
        )];
        match &game {
            Some(g) => log.push(format!(
                "Jogo encontrado ({}): {}",
                g.store_label(),
                g.exe.display()
            )),
            None => log.push("Hogwarts Legacy não encontrado: use \"Procurar...\".".into()),
        }
        let mut app = Self {
            config,
            runtime,
            events_tx,
            events_rx,
            art: Art::load(&cc.egui_ctx, App::Launcher),
            probes,
            game,
            form: Form::new(username),
            busy: false,
            message: None,
            session: None,
            launching: false,
            game_pid: launch::running_game(),
            mod_status: None,
            last_poll: None,
            log,
            show_log: false,
        };
        // Consulta todos os servidores da lista ao abrir (status, vagas e regras).
        for i in 0..app.config.servers.len() {
            app.send(
                i,
                Request::Status,
                AccountAction::Status,
                Some(&cc.egui_ctx),
            );
        }
        app
    }

    /// Servidor selecionado, se ainda existir na lista.
    fn selected(&self) -> Option<usize> {
        self.config
            .selected
            .filter(|&i| i < self.config.servers.len())
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.selected() else {
            widgets::card(ui, |ui| {
                widgets::section(ui, &self.art, Icon::Crystal, "Bem-vindo, bruxo!");
                ui.label(
                    "Escolha um servidor à esquerda ou adicione o endereço que o dono do \
                     servidor compartilhou com você (ex.: 203.0.113.7 ou meuservidor.com).",
                );
                widgets::hint(
                    ui,
                    "Cada servidor é um mundo público único, com contas e personagens próprios.",
                );
            });
            return;
        };
        self.server_card(ui, index);
        ui.add_space(10.0);

        let logged_here = self.session.as_ref().is_some_and(|s| s.server == index);
        widgets::card(ui, |ui| {
            if logged_here {
                widgets::section(ui, &self.art, Icon::Potion, "Personagem");
                self.character_panel(ui, index);
            } else {
                widgets::section(ui, &self.art, Icon::Hat, "Conta");
                self.auth_panel(ui, index);
            }
            if let Some((is_error, text)) = &self.message {
                let color = if *is_error {
                    theme::CURSE
                } else {
                    theme::POTION
                };
                ui.colored_label(color, text);
            }
        });
        ui.add_space(10.0);

        widgets::card(ui, |ui| {
            widgets::section(ui, &self.art, Icon::Wand, "Jogar");
            self.game_panel(ui);
            ui.add_space(6.0);
            self.play_panel(ui, index);
        });
    }

    fn log_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(tex) = self.art.icon(Icon::Scroll) {
                ui.add(egui::Image::from_texture((
                    tex.id(),
                    egui::Vec2::splat(18.0),
                )));
            }
            let label = if self.show_log {
                "Ocultar registro"
            } else {
                "Mostrar registro"
            };
            if ui.small_button(label).clicked() {
                self.show_log = !self.show_log;
            }
            if let Some(last) = self.log.last() {
                widgets::hint(ui, last.clone());
            }
        });
        if self.show_log {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(130.0)
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        }
    }
}

impl eframe::App for LauncherApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        let ctx = ui.ctx().clone();
        self.poll_game(&ctx);

        egui::Panel::top("banner").show(ui, |ui| {
            let subtitle = match self.session.as_ref() {
                Some(s) => format!("Conectado como {}", s.grant.username),
                None => format!("Launcher v{}", env!("CARGO_PKG_VERSION")),
            };
            widgets::banner(ui, &self.art, "HLMP", &subtitle);
            ui.add_space(2.0);
        });
        egui::Panel::bottom("log").show(ui, |ui| {
            ui.add_space(2.0);
            self.log_panel(ui);
            ui.add_space(2.0);
        });
        egui::Panel::left("servers")
            .resizable(true)
            .default_size(270.0)
            .show(ui, |ui| self.servers_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.details(ui));
        });
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        LauncherApp::save(self);
    }
}
