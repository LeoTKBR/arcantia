//! Interface do launcher (egui), com o tema do ARCANTIA (`arcantia-ui`).
//!
//! Fluxo do jogador, tudo validado pelo **servidor** (fonte de verdade):
//! 1. escolher o servidor → status e regras (PvP, vagas) pelo portal de contas; o fingerprint é
//!    gravado no primeiro contato;
//! 2. **Entrar** ou **Cadastrar** (usuário + senha; código de convite se o servidor exigir);
//! 3. conta nova: escolher casa e corpo → o servidor cria o personagem; o visual é feito no
//!    criador do próprio jogo e enviado pelo mod para o banco do servidor;
//! 4. **Jogar**: com personagem, começa sozinho depois de uma contagem curta (opção ligada por
//!    padrão): abre o jogo pela loja, injeta o mod e acompanha o status até o mundo.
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

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Instant;

use arcantia_protocol::PROTOCOL_VERSION;
use arcantia_protocol::accounts::AccountAction;
use arcantia_protocol::handoff::ModStatus;
use arcantia_ui::art::{App, Art};
use arcantia_ui::{Icon, theme, widgets};
use eframe::egui;

use crate::config::LauncherConfig;
use crate::entry::AutoEntry;
use crate::platform::game::{self, GameInstall};
use crate::platform::launch;
use state::{Event, Form, Probe, Request, Session};

pub struct LauncherApp {
    /// Para pedir um novo quadro quando uma tarefa em background termina.
    ctx: egui::Context,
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

    /// Entrada automática depois do login.
    auto: AutoEntry,
    /// O que impedia a entrada automática da última vez (para registrar só as mudanças).
    auto_waiting: Vec<String>,
    last_refresh: Instant,
    /// Abertura do jogo em andamento: o sinal que a cancela.
    launching: Option<Arc<AtomicBool>>,
    launch_error: Option<String>,
    /// Jogo aberto agora (por nós ou por fora).
    game_pid: Option<u32>,
    /// Quando o mod foi carregado no jogo aberto.
    injected_at: Option<Instant>,
    mod_status: Option<ModStatus>,
    /// Passos concluídos de [`crate::entry::STEPS`].
    steps: usize,
    silence_warned: bool,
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
        let game = game::saved_or_detected(config.game_exe.as_deref());
        let username = config
            .selected_server()
            .map(|s| s.username.clone())
            .unwrap_or_default();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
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
            auto: AutoEntry::default(),
            auto_waiting: Vec::new(),
            last_refresh: Instant::now(),
            launching: None,
            launch_error: None,
            game_pid: None,
            injected_at: None,
            mod_status: None,
            steps: 0,
            silence_warned: false,
            last_poll: None,
            log: Vec::new(),
            show_log: false,
        };
        app.note(format!(
            "ARCANTIA launcher v{} — protocolo {PROTOCOL_VERSION}",
            env!("CARGO_PKG_VERSION")
        ));
        app.note_game();
        // Consulta todos os servidores da lista ao abrir (status, vagas e regras).
        for i in 0..app.config.servers.len() {
            app.send(i, Request::Status, AccountAction::Status);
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
            if ui.small_button("Abrir pasta de logs").clicked()
                && let Err(e) = launch::open_log_dir()
            {
                self.note(format!("Não foi possível abrir a pasta de logs: {e:#}"));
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
        self.poll_game();
        self.auto_enter();

        egui::Panel::top("banner").show(ui, |ui| {
            let subtitle = match self.session.as_ref() {
                Some(s) => format!("Conectado como {}", s.grant.username),
                None => format!("Launcher v{}", env!("CARGO_PKG_VERSION")),
            };
            widgets::banner(ui, &self.art, "ARCANTIA", &subtitle);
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

impl Drop for LauncherApp {
    /// Fechar o launcher no meio da abertura deixa o jogo sem o mod: registra e não deixa o
    /// token em disco.
    fn drop(&mut self) {
        if let Some(cancel) = &self.launching {
            cancel.store(true, Ordering::Relaxed);
            if self.injected_at.is_none() {
                tracing::warn!("launcher fechado antes de o mod ser carregado no jogo");
                launch::discard_ticket();
            }
        }
    }
}
