//! Lista de servidores (painel esquerdo) e cartão do servidor selecionado: endereço,
//! certificado, ocupação do mundo público e regras (modo PvP).

use eframe::egui::{self, RichText};
use hlmp_protocol::{PROTOCOL_VERSION, PvpMode, ServerStatus};
use hlmp_ui::widgets::{self, Status};
use hlmp_ui::{Icon, theme};

use super::LauncherApp;
use super::format::{ping_label, short_fp};
use super::state::Probe;
use crate::config::{NEW_SERVER_NAME, ServerEntry};

/// Cor do selo de cada modo de combate.
fn pvp_color(mode: PvpMode) -> egui::Color32 {
    match mode {
        PvpMode::NoPvp => theme::POTION,
        PvpMode::Pvp => theme::EMBER,
        PvpMode::PvpEnforced => theme::CURSE,
    }
}

/// Selo "Sem PvP" / "PvP" / "PvP Enforced".
fn pvp_badge(ui: &mut egui::Ui, mode: PvpMode) {
    let color = pvp_color(mode);
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, color))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(mode.label()).small().strong().color(color));
        });
}

fn probe_status(probe: &Probe) -> (Status, String) {
    match probe {
        Probe::Ok(s, _) if s.protocol_version != PROTOCOL_VERSION => (
            Status::Warn,
            format!("versão {} (incompatível)", s.protocol_version),
        ),
        Probe::Ok(s, rtt) => (
            Status::Ok,
            format!(
                "{}/{} · {} ms",
                s.players_online,
                s.max_players,
                rtt.as_millis()
            ),
        ),
        Probe::Pending => (Status::Pending, "consultando...".into()),
        Probe::Failed(_) => (Status::Error, "offline".into()),
        Probe::Mismatch(_) => (Status::Warn, "certificado mudou".into()),
        Probe::Unknown => (Status::Off, "não consultado".into()),
    }
}

impl LauncherApp {
    pub(super) fn servers_panel(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Crystal, "Servidores");
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 44.0)
            .show(ui, |ui| {
                for (i, server) in self.config.servers.iter().enumerate() {
                    let selected = self.config.selected == Some(i);
                    let (status, text) = probe_status(&self.probes[i]);
                    let fill = if selected {
                        theme::AMETHYST
                    } else {
                        theme::VELVET
                    };
                    let stroke = if selected { theme::GOLD } else { theme::BRASS };
                    let response = egui::Frame::new()
                        .fill(fill)
                        .stroke(egui::Stroke::new(1.0, stroke))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&server.name).strong());
                                if let Some(s) = self.probes[i].status() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| pvp_badge(ui, s.rules.pvp),
                                    );
                                }
                            });
                            widgets::hint(ui, &server.address);
                            widgets::status_line(ui, status, text);
                        })
                        .response
                        .interact(egui::Sense::click());
                    if response.clicked() {
                        clicked = Some(i);
                    }
                    ui.add_space(4.0);
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("➕ Adicionar").clicked() {
                self.config.servers.push(ServerEntry::new(
                    NEW_SERVER_NAME,
                    &format!("127.0.0.1:{}", hlmp_protocol::DEFAULT_PORT),
                ));
                self.probes.push(Probe::Unknown);
                self.config.selected = Some(self.config.servers.len() - 1);
                self.session = None;
                self.save();
            }
            if let Some(i) = self.selected()
                && ui.button("🗑 Remover").clicked()
            {
                self.config.servers.remove(i);
                self.probes.remove(i);
                self.config.selected = None;
                self.session = None;
                self.save();
            }
        });
        if let Some(i) = clicked {
            let ctx = ui.ctx().clone();
            self.select_server(i, &ctx);
        }
    }

    /// Cartão do servidor selecionado.
    pub(super) fn server_card(&mut self, ui: &mut egui::Ui, index: usize) {
        let ctx = ui.ctx().clone();
        widgets::card(ui, |ui| {
            widgets::section(
                ui,
                &self.art,
                Icon::Crystal,
                &self.config.servers[index].name,
            );

            match &self.probes[index] {
                Probe::Ok(s, rtt) => world_summary(ui, s, rtt.as_millis()),
                Probe::Failed(e) => {
                    widgets::status_line(ui, Status::Error, "Servidor offline");
                    widgets::hint(ui, e.clone());
                    widgets::hint(
                        ui,
                        "Confira o endereço e peça ao dono para ver \"Como entrar\" no painel do \
                         servidor: lá aparece se as portas (UDP e TCP) estão abertas.",
                    );
                }
                Probe::Mismatch(m) => {
                    let m = m.clone();
                    ui.colored_label(
                        theme::CURSE,
                        "⚠ O certificado deste servidor mudou desde o primeiro acesso. Pode ser \
                         uma reinstalação do servidor ou alguém se passando por ele. Só confie se \
                         o dono do servidor confirmar o novo código.",
                    );
                    ui.monospace(format!("antes:  {}\nagora:  {}", m.expected, m.actual));
                    if ui.button("Confiar no novo certificado").clicked() {
                        self.config.servers[index].fingerprint = m.actual;
                        self.save();
                        self.refresh(index, &ctx);
                    }
                }
                Probe::Pending => widgets::status_line(ui, Status::Pending, "consultando..."),
                Probe::Unknown => widgets::status_line(ui, Status::Off, "ainda não consultado"),
            }

            ui.horizontal(|ui| {
                let pending = matches!(self.probes[index], Probe::Pending);
                if ui
                    .add_enabled(!pending, egui::Button::new("🔄 Atualizar"))
                    .clicked()
                {
                    self.refresh(index, &ctx);
                }
            });
            self.address_editor(ui, index);
        });
    }

    fn address_editor(&mut self, ui: &mut egui::Ui, index: usize) {
        let mut changed = false;
        egui::CollapsingHeader::new("Endereço e certificado")
            .default_open(self.config.servers[index].pinned().is_none())
            .show(ui, |ui| {
                egui::Grid::new("server")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        let server = &mut self.config.servers[index];
                        ui.label("Nome");
                        changed |= ui.text_edit_singleline(&mut server.name).changed();
                        ui.end_row();
                        ui.label("Endereço");
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut server.address)
                                    .hint_text("o endereço que o dono do servidor divulgou"),
                            )
                            .changed();
                        ui.end_row();
                        ui.label("Certificado");
                        ui.monospace(if server.fingerprint.is_empty() {
                            "será registrado no primeiro contato".to_owned()
                        } else {
                            short_fp(&server.fingerprint)
                        });
                        ui.end_row();
                    });
            });
        if changed {
            // Mudou nome/endereço: o certificado salvo não vale mais para outro endereço.
            self.config.servers[index].fingerprint.clear();
            self.probes[index] = Probe::Unknown;
            self.session = None;
            self.save();
        }
    }
}

/// Ocupação, latência, mensagem do dia e regras do mundo.
fn world_summary(ui: &mut egui::Ui, s: &ServerStatus, rtt_ms: u128) {
    if s.protocol_version != PROTOCOL_VERSION {
        ui.colored_label(
            theme::CURSE,
            format!(
                "Versão incompatível: servidor {}, launcher {PROTOCOL_VERSION}. Atualize o \
                 launcher ou peça ao dono para atualizar o servidor.",
                s.protocol_version
            ),
        );
    }
    let full = s.players_online >= s.max_players;
    widgets::status_line(
        ui,
        if full { Status::Warn } else { Status::Ok },
        format!(
            "Mundo público — {}/{} bruxos online{}",
            s.players_online,
            s.max_players,
            if full { " (lotado)" } else { "" }
        ),
    );
    widgets::status_line(ui, Status::Ok, format!("Latência {}", ping_label(rtt_ms)));
    if !s.motd.is_empty() {
        ui.label(RichText::new(&s.motd).italics().color(theme::PARCHMENT));
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Combate:").strong());
        pvp_badge(ui, s.rules.pvp);
        ui.label(s.rules.pvp.description());
    });
    if s.rules.pvp.rewards_kills() {
        widgets::hint(ui, s.rules.kill_xp_label());
    }
    widgets::hint(ui, format!("Rates: {}", s.rules.rates_label()));
    let signup = match (s.registration_open, s.invite_required) {
        (false, _) => "Cadastro fechado: só contas existentes podem entrar.",
        (true, true) => "Cadastro com código de convite.",
        (true, false) => "Cadastro aberto.",
    };
    widgets::hint(ui, signup);
}
