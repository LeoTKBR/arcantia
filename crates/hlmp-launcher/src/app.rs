//! Interface do launcher (egui).

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
use hlmp_net::CertVerification;
use hlmp_net::tls::normalize_fingerprint;
use hlmp_protocol::handoff::LaunchTicket;
use hlmp_protocol::{Appearance, PROTOCOL_VERSION, ServerStatus, validate};

use crate::config::{GENDERS, HOUSES, LauncherConfig, ServerEntry, gender_label, house_label};
use crate::launch;

/// Resultados de tarefas em background.
enum Event {
    Status(usize, Result<(ServerStatus, Duration), String>),
    Progress(String),
    LaunchFinished(Result<(), String>),
}

#[derive(Default)]
enum Probe {
    #[default]
    Unknown,
    Pending,
    Ok(ServerStatus, Duration),
    Failed(String),
}

pub struct LauncherApp {
    config: LauncherConfig,
    runtime: tokio::runtime::Runtime,
    events_tx: mpsc::Sender<Event>,
    events_rx: mpsc::Receiver<Event>,
    probes: Vec<Probe>,
    password: String,
    log: Vec<String>,
    launching: bool,
}

impl LauncherApp {
    pub fn new(runtime: tokio::runtime::Runtime) -> Self {
        let config = LauncherConfig::load();
        let (events_tx, events_rx) = mpsc::channel();
        let probes = config.servers.iter().map(|_| Probe::Unknown).collect();
        Self {
            config,
            runtime,
            events_tx,
            events_rx,
            probes,
            password: String::new(),
            log: vec![format!(
                "HLMP launcher v{} — protocolo {PROTOCOL_VERSION}",
                env!("CARGO_PKG_VERSION")
            )],
            launching: false,
        }
    }

    fn save(&mut self) {
        if let Err(e) = self.config.save() {
            self.log.push(format!("Falha ao salvar configuração: {e}"));
        }
    }

    fn verification(entry: &ServerEntry) -> Result<CertVerification, String> {
        if entry.fingerprint.trim().is_empty() {
            return Ok(CertVerification::InsecureAcceptAny);
        }
        normalize_fingerprint(&entry.fingerprint)
            .map(CertVerification::Pinned)
            .ok_or_else(|| "fingerprint inválido (esperado SHA-256 em hexadecimal)".into())
    }

    fn probe(&mut self, index: usize, ctx: &egui::Context) {
        let Some(entry) = self.config.servers.get(index).cloned() else {
            return;
        };
        let verification = match Self::verification(&entry) {
            Ok(v) => v,
            Err(e) => {
                self.probes[index] = Probe::Failed(e);
                return;
            }
        };
        self.probes[index] = Probe::Pending;
        let tx = self.events_tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = hlmp_net::query_status(&entry.address, verification)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Event::Status(index, result));
            ctx.request_repaint();
        });
    }

    fn play(&mut self, ctx: &egui::Context, open_game: bool) {
        let Some(entry) = self
            .config
            .selected
            .and_then(|i| self.config.servers.get(i))
            .cloned()
        else {
            return;
        };
        if let Err(e) = Self::verification(&entry) {
            self.log.push(e);
            return;
        }
        let ticket = LaunchTicket {
            server_address: entry.address.clone(),
            cert_fingerprint: normalize_fingerprint(&entry.fingerprint),
            nickname: self.config.nickname.clone(),
            appearance: Appearance {
                house: self.config.house,
                gender: self.config.gender,
            },
            password: (!self.password.is_empty()).then(|| self.password.clone()),
            created_at: 0,
        };
        if let Err(e) = launch::write_ticket(ticket) {
            self.log.push(format!("Falha ao gravar o ticket: {e}"));
            return;
        }
        self.save();
        self.launching = true;
        let game = open_game.then(|| self.config.game_exe.clone());
        let tx = self.events_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress = |msg: String| {
                let _ = tx.send(Event::Progress(msg));
                ctx.request_repaint();
            };
            let result =
                launch::launch_and_inject(game.as_deref(), &progress).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Event::LaunchFinished(result));
            ctx.request_repaint();
        });
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            match event {
                Event::Status(i, Ok((status, rtt))) => {
                    if let Some(p) = self.probes.get_mut(i) {
                        *p = Probe::Ok(status, rtt);
                    }
                }
                Event::Status(i, Err(e)) => {
                    if let Some(p) = self.probes.get_mut(i) {
                        *p = Probe::Failed(e);
                    }
                }
                Event::Progress(msg) => self.log.push(msg),
                Event::LaunchFinished(result) => {
                    self.launching = false;
                    if let Err(e) = result {
                        self.log.push(format!("Erro: {e}"));
                    }
                }
            }
        }
    }

    fn servers_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Servidores");
        ui.separator();
        let mut to_probe = None;
        for (i, server) in self.config.servers.iter().enumerate() {
            let selected = self.config.selected == Some(i);
            let status = match &self.probes[i] {
                Probe::Ok(s, rtt) => format!(
                    "{}/{} · {} ms",
                    s.players_online,
                    s.max_players,
                    rtt.as_millis()
                ),
                Probe::Pending => "consultando...".into(),
                Probe::Failed(_) => "offline".into(),
                Probe::Unknown => String::new(),
            };
            let label = format!("{}\n{}  {}", server.name, server.address, status);
            if ui.selectable_label(selected, label).clicked() {
                self.config.selected = Some(i);
                to_probe = Some(i);
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("➕ Adicionar").clicked() {
                self.config.servers.push(ServerEntry {
                    name: "Novo servidor".into(),
                    address: format!("127.0.0.1:{}", hlmp_protocol::DEFAULT_PORT),
                    fingerprint: String::new(),
                });
                self.probes.push(Probe::Unknown);
                self.config.selected = Some(self.config.servers.len() - 1);
                self.save();
            }
            if let Some(i) = self.config.selected
                && ui.button("🗑 Remover").clicked()
            {
                self.config.servers.remove(i);
                self.probes.remove(i);
                self.config.selected = None;
                self.save();
            }
        });
        if let Some(i) = to_probe {
            let ctx = ui.ctx().clone();
            self.probe(i, &ctx);
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.heading("Perfil");
        egui::Grid::new("profile")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Apelido");
                ui.text_edit_singleline(&mut self.config.nickname);
                ui.end_row();
                ui.label("Casa");
                egui::ComboBox::from_id_salt("house")
                    .selected_text(house_label(self.config.house))
                    .show_ui(ui, |ui| {
                        for h in HOUSES {
                            ui.selectable_value(&mut self.config.house, h, house_label(h));
                        }
                    });
                ui.end_row();
                ui.label("Personagem");
                egui::ComboBox::from_id_salt("gender")
                    .selected_text(gender_label(self.config.gender))
                    .show_ui(ui, |ui| {
                        for g in GENDERS {
                            ui.selectable_value(&mut self.config.gender, g, gender_label(g));
                        }
                    });
                ui.end_row();
                ui.label("Jogo (.exe)");
                let mut path = self.config.game_exe.display().to_string();
                if ui.text_edit_singleline(&mut path).changed() {
                    self.config.game_exe = path.into();
                }
                ui.end_row();
            });
        let nickname_error = validate::nickname(&self.config.nickname).err();
        if let Some(e) = &nickname_error {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Apelido: {e}"));
        }

        ui.add_space(12.0);
        ui.heading("Servidor selecionado");
        let Some(index) = self
            .config
            .selected
            .filter(|&i| i < self.config.servers.len())
        else {
            ui.label("Selecione ou adicione um servidor.");
            return;
        };
        let mut changed = false;
        egui::Grid::new("server")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                let server = &mut self.config.servers[index];
                ui.label("Nome");
                changed |= ui.text_edit_singleline(&mut server.name).changed();
                ui.end_row();
                ui.label("Endereço");
                changed |= ui.text_edit_singleline(&mut server.address).changed();
                ui.end_row();
                ui.label("Fingerprint");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut server.fingerprint)
                            .hint_text("SHA-256 exibido no log do servidor"),
                    )
                    .changed();
                ui.end_row();
                ui.label("Senha");
                ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .hint_text("se o servidor exigir"),
                );
                ui.end_row();
            });
        if changed {
            self.probes[index] = Probe::Unknown;
        }
        if self.config.servers[index].fingerprint.trim().is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Sem fingerprint: a identidade do servidor não será verificada (use só em testes).",
            );
        }

        match &self.probes[index] {
            Probe::Ok(s, rtt) => {
                ui.label(format!(
                    "✅ {} — {}/{} jogadores — {} ms{}",
                    s.server_name,
                    s.players_online,
                    s.max_players,
                    rtt.as_millis(),
                    if s.password_required {
                        " — 🔒 senha"
                    } else {
                        ""
                    }
                ));
                ui.label(&s.motd);
                if s.protocol_version != PROTOCOL_VERSION {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!(
                            "Versão incompatível: servidor {}, launcher {PROTOCOL_VERSION}",
                            s.protocol_version
                        ),
                    );
                }
            }
            Probe::Failed(e) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("❌ {e}"));
            }
            Probe::Pending => {
                ui.spinner();
            }
            Probe::Unknown => {}
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("🔄 Testar conexão").clicked() {
                self.probe(index, &ctx);
            }
            let can_play = nickname_error.is_none() && !self.launching;
            if ui
                .add_enabled(can_play, egui::Button::new("▶ Jogar"))
                .clicked()
            {
                self.play(&ctx, true);
            }
            if ui
                .add_enabled(can_play, egui::Button::new("💉 Conectar jogo já aberto"))
                .on_hover_text("Injeta o mod em um Hogwarts Legacy que já está rodando")
                .clicked()
            {
                self.play(&ctx, false);
            }
            if self.launching {
                ui.spinner();
            }
        });
    }
}

impl eframe::App for LauncherApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();

        egui::Panel::bottom("log").resizable(true).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(120.0)
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        });
        egui::Panel::left("servers")
            .resizable(true)
            .default_size(260.0)
            .show(ui, |ui| {
                self.servers_panel(ui);
            });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.details(ui));
        });
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        LauncherApp::save(self);
    }
}
