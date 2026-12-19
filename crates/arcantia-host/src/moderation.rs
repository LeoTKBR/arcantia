//! Aba **Moderação**: aviso global, banir/desbanir contas e convites de uso único.
//!
//! A interface só monta comandos ([`Command`]); quem fala com o banco e com o mundo é o
//! controlador. O código de um convite novo aparece uma única vez (ele não fica no banco).

use std::time::Duration;

use arcantia_protocol::validate::CHAT_MAX;
use arcantia_server::admin::{
    BAN_REASON_MAX, BanRecord, CreatedInvite, INVITE_LABEL_MAX, InviteRecord, InviteState,
    describe_duration,
};
use arcantia_server::db::AccountId;
use arcantia_ui::art::Art;
use arcantia_ui::widgets::{self, Status};
use arcantia_ui::{Icon, theme};
use eframe::egui::{self, RichText, Vec2};

use crate::controller::{BanTarget, Command};

const ROW_HEIGHT: f32 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationUnit {
    Minutes,
    Hours,
    Days,
}

impl DurationUnit {
    const ALL: [Self; 3] = [Self::Minutes, Self::Hours, Self::Days];

    fn label(self) -> &'static str {
        match self {
            Self::Minutes => "minutos",
            Self::Hours => "horas",
            Self::Days => "dias",
        }
    }

    fn secs(self) -> u64 {
        match self {
            Self::Minutes => 60,
            Self::Hours => 60 * 60,
            Self::Days => 24 * 60 * 60,
        }
    }
}

/// Formulário de banimento (aba Moderação e janela aberta pela lista de jogadores).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanForm {
    /// `Some` quando veio da lista de jogadores (conta já identificada).
    pub account: Option<(AccountId, String)>,
    pub username: String,
    pub reason: String,
    pub permanent: bool,
    pub amount: u32,
    pub unit: DurationUnit,
}

impl Default for BanForm {
    fn default() -> Self {
        Self {
            account: None,
            username: String::new(),
            reason: String::new(),
            permanent: true,
            amount: 1,
            unit: DurationUnit::Days,
        }
    }
}

impl BanForm {
    pub fn for_player(account_id: AccountId, nickname: String) -> Self {
        Self {
            username: nickname.clone(),
            account: Some((account_id, nickname)),
            ..Self::default()
        }
    }

    pub fn duration(&self) -> Option<Duration> {
        (!self.permanent).then(|| {
            Duration::from_secs(u64::from(self.amount.max(1)).saturating_mul(self.unit.secs()))
        })
    }

    /// Comando pronto, ou o motivo de ainda não poder enviar.
    pub fn command(&self) -> Result<Command, &'static str> {
        if self.reason.trim().is_empty() {
            return Err("Informe o motivo.");
        }
        let target = match &self.account {
            Some((account_id, username)) => BanTarget::Account {
                account_id: *account_id,
                username: username.clone(),
            },
            None if self.username.trim().is_empty() => return Err("Informe a conta."),
            None => BanTarget::Username(self.username.trim().to_owned()),
        };
        Ok(Command::Ban {
            target,
            reason: self.reason.trim().to_owned(),
            duration: self.duration(),
        })
    }

    /// Campos do formulário (sem o botão).
    pub fn fields(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("ban_form")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label("Conta");
                match &self.account {
                    Some((_, name)) => {
                        ui.label(RichText::new(name).strong().color(theme::GOLD));
                    }
                    None => {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.username)
                                .hint_text("nome de usuário")
                                .char_limit(64),
                        );
                    }
                }
                ui.end_row();
                ui.label("Motivo");
                ui.add(
                    egui::TextEdit::singleline(&mut self.reason)
                        .hint_text("o jogador verá este texto")
                        .char_limit(BAN_REASON_MAX)
                        .desired_width(320.0),
                );
                ui.end_row();
                ui.label("Duração");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.permanent, true, "Permanente");
                    ui.radio_value(&mut self.permanent, false, "Por");
                    ui.add_enabled(
                        !self.permanent,
                        egui::DragValue::new(&mut self.amount).range(1..=10_000),
                    );
                    ui.add_enabled_ui(!self.permanent, |ui| {
                        egui::ComboBox::from_id_salt("ban_unit")
                            .selected_text(self.unit.label())
                            .show_ui(ui, |ui| {
                                for u in DurationUnit::ALL {
                                    ui.selectable_value(&mut self.unit, u, u.label());
                                }
                            });
                    });
                });
                ui.end_row();
            });
    }
}

/// Estado da aba Moderação.
#[derive(Debug)]
pub struct ModerationTab {
    pub bans: Vec<BanRecord>,
    pub invites: Vec<InviteRecord>,
    pub loaded: bool,
    notice: String,
    ban: BanForm,
    invite_label: String,
    invite_expires: bool,
    invite_days: u32,
    /// Último convite gerado (o único momento em que o código existe).
    pub new_invite: Option<CreatedInvite>,
    /// Resultado da última ação.
    pub message: Option<(bool, String)>,
    show_finished_invites: bool,
}

impl Default for ModerationTab {
    fn default() -> Self {
        Self {
            bans: Vec::new(),
            invites: Vec::new(),
            loaded: false,
            notice: String::new(),
            ban: BanForm::default(),
            invite_label: String::new(),
            invite_expires: true,
            invite_days: 7,
            new_invite: None,
            message: None,
            show_finished_invites: false,
        }
    }
}

impl ModerationTab {
    pub fn clear(&mut self) {
        let message = self.message.take();
        *self = Self {
            message,
            ..Self::default()
        };
    }

    /// Desenha a aba; devolve os comandos a enviar.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        art: &Art,
        running: bool,
        invite_required: bool,
        now: u64,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        widgets::section(ui, art, Icon::Shield, "Moderação");
        if !running {
            widgets::hint(ui, "Inicie o servidor para moderar.");
            return out;
        }
        if let Some((err, m)) = &self.message {
            ui.colored_label(if *err { theme::CURSE } else { theme::POTION }, m);
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.notice_card(ui, &mut out);
                self.ban_card(ui, &mut out);
                self.bans_card(ui, now, &mut out);
                self.invites_card(ui, invite_required, now, &mut out);
            });
        out
    }

    fn notice_card(&mut self, ui: &mut egui::Ui, out: &mut Vec<Command>) {
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Aviso global").color(theme::GOLD));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.notice)
                        .hint_text("Ex.: o servidor reinicia em 10 minutos")
                        .char_limit(CHAT_MAX)
                        .desired_width(ui.available_width() - 170.0),
                );
                let ok = !self.notice.trim().is_empty();
                if ui
                    .add_enabled(ok, egui::Button::new("Enviar a todos"))
                    .clicked()
                {
                    out.push(Command::Notice(self.notice.trim().to_owned()));
                    self.notice.clear();
                }
            });
            widgets::hint(
                ui,
                format!(
                    "Aparece para todos os jogadores online ({}/{CHAT_MAX} caracteres).",
                    self.notice.chars().count()
                ),
            );
        });
    }

    fn ban_card(&mut self, ui: &mut egui::Ui, out: &mut Vec<Command>) {
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Banir conta").color(theme::GOLD));
            self.ban.fields(ui);
            ui.horizontal(|ui| {
                let ready = self.ban.command();
                let clicked = ui
                    .add_enabled(
                        ready.is_ok(),
                        egui::Button::new(RichText::new("Banir").color(theme::CURSE)),
                    )
                    .clicked();
                if let Err(why) = &ready {
                    widgets::hint(ui, *why);
                }
                if clicked && let Ok(cmd) = ready {
                    out.push(cmd);
                    self.ban = BanForm::default();
                }
            });
            widgets::hint(
                ui,
                "Banir encerra as sessões de login e remove o jogador do mundo se estiver online.",
            );
        });
    }

    fn bans_card(&mut self, ui: &mut egui::Ui, now: u64, out: &mut Vec<Command>) {
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Banimentos ativos ({})", self.bans.len()))
                        .color(theme::GOLD),
                );
                if ui.small_button("Atualizar").clicked() {
                    out.push(Command::RefreshModeration);
                }
            });
            if self.bans.is_empty() {
                widgets::hint(
                    ui,
                    if self.loaded {
                        "Nenhuma conta banida."
                    } else {
                        "Carregando..."
                    },
                );
                return;
            }
            header(ui, &["Conta", "Motivo", "Termina", "Desde"], &BAN_COLS);
            let rows = self.bans.len();
            egui::ScrollArea::vertical()
                .id_salt("bans")
                .max_height(ROW_HEIGHT * 8.0)
                .show_rows(ui, ROW_HEIGHT, rows, |ui, range| {
                    for b in self.bans.get(range).unwrap_or_default() {
                        row(ui, |ui| {
                            cell(ui, BAN_COLS[0], &b.username);
                            cell(ui, BAN_COLS[1], &b.reason);
                            cell(
                                ui,
                                BAN_COLS[2],
                                &match b.expires_at {
                                    None => "permanente".into(),
                                    Some(t) => {
                                        format!("em {}", describe_duration(t.saturating_sub(now)))
                                    }
                                },
                            );
                            cell(ui, BAN_COLS[3], &ago(now, b.created_at));
                            if ui.small_button("Desbanir").clicked() {
                                out.push(Command::Unban {
                                    account_id: b.account_id,
                                    username: b.username.clone(),
                                });
                            }
                        });
                    }
                });
        });
    }

    fn invites_card(
        &mut self,
        ui: &mut egui::Ui,
        invite_required: bool,
        now: u64,
        out: &mut Vec<Command>,
    ) {
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Convites de uso único").color(theme::GOLD));
            if invite_required {
                widgets::status_line(
                    ui,
                    Status::Ok,
                    "O cadastro exige código: vale o código fixo das Configurações ou um convite daqui.",
                );
            } else {
                widgets::status_line(
                    ui,
                    Status::Warn,
                    "O cadastro está aberto sem código: os convites só valem com \"Só com convite\" \
                     ou um \"Código de convite\" nas Configurações.",
                );
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.invite_label)
                        .hint_text("para quem é (opcional)")
                        .char_limit(INVITE_LABEL_MAX)
                        .desired_width(220.0),
                );
                ui.checkbox(&mut self.invite_expires, "vale por");
                ui.add_enabled(
                    self.invite_expires,
                    egui::DragValue::new(&mut self.invite_days)
                        .range(1..=365)
                        .suffix(" dias"),
                );
                if ui.button("Gerar convite").clicked() {
                    out.push(Command::CreateInvite {
                        label: self.invite_label.trim().to_owned(),
                        valid_for: self.invite_expires.then(|| {
                            Duration::from_secs(u64::from(self.invite_days) * 24 * 60 * 60)
                        }),
                    });
                    self.invite_label.clear();
                }
            });

            if let Some(inv) = &self.new_invite {
                let mut close = false;
                egui::Frame::new()
                    .fill(theme::DUSK)
                    .stroke(egui::Stroke::new(1.0, theme::GOLD))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&inv.code)
                                    .monospace()
                                    .size(22.0)
                                    .strong()
                                    .color(theme::GOLD),
                            );
                            if ui.button("Copiar").clicked() {
                                ui.ctx().copy_text(inv.code.clone());
                            }
                            if ui.small_button("Fechar").clicked() {
                                close = true;
                            }
                        });
                        widgets::hint(
                            ui,
                            "Anote ou copie agora: o servidor guarda só um hash e não consegue \
                             mostrar este código de novo.",
                        );
                    });
                if close {
                    self.new_invite = None;
                }
            }

            ui.horizontal(|ui| {
                let available = self
                    .invites
                    .iter()
                    .filter(|i| i.state(now) == InviteState::Available)
                    .count();
                widgets::hint(
                    ui,
                    format!("{available} disponíveis · {} no total", self.invites.len()),
                );
                ui.checkbox(&mut self.show_finished_invites, "mostrar usados/vencidos");
            });
            let list: Vec<&InviteRecord> = self
                .invites
                .iter()
                .filter(|i| self.show_finished_invites || i.state(now) == InviteState::Available)
                .collect();
            if list.is_empty() {
                return;
            }
            header(
                ui,
                &["Anotação", "Situação", "Criado", "Validade", "Usado por"],
                &INVITE_COLS,
            );
            egui::ScrollArea::vertical()
                .id_salt("invites")
                .max_height(ROW_HEIGHT * 8.0)
                .show_rows(ui, ROW_HEIGHT, list.len(), |ui, range| {
                    for inv in list.get(range).unwrap_or_default() {
                        let state = inv.state(now);
                        row(ui, |ui| {
                            cell(
                                ui,
                                INVITE_COLS[0],
                                if inv.label.is_empty() {
                                    "—"
                                } else {
                                    &inv.label
                                },
                            );
                            let color = match state {
                                InviteState::Available => theme::POTION,
                                InviteState::Used => theme::ARCANE,
                                InviteState::Expired | InviteState::Revoked => theme::MIST,
                            };
                            ui.add_sized(
                                Vec2::new(INVITE_COLS[1], ROW_HEIGHT),
                                egui::Label::new(RichText::new(state.label()).color(color)),
                            );
                            cell(ui, INVITE_COLS[2], &ago(now, inv.created_at));
                            cell(
                                ui,
                                INVITE_COLS[3],
                                &match (state, inv.expires_at) {
                                    (_, None) => "sem validade".into(),
                                    (InviteState::Available, Some(t)) => {
                                        format!("em {}", describe_duration(t.saturating_sub(now)))
                                    }
                                    (_, Some(t)) if t <= now => "vencida".into(),
                                    (_, Some(t)) => {
                                        format!("em {}", describe_duration(t.saturating_sub(now)))
                                    }
                                },
                            );
                            cell(ui, INVITE_COLS[4], inv.used_by.as_deref().unwrap_or("—"));
                            if state == InviteState::Available
                                && ui.small_button("Revogar").clicked()
                            {
                                out.push(Command::RevokeInvite(inv.id));
                            }
                        });
                    }
                });
        });
    }
}

const BAN_COLS: [f32; 4] = [150.0, 260.0, 110.0, 100.0];
const INVITE_COLS: [f32; 5] = [170.0, 90.0, 100.0, 110.0, 130.0];

fn header(ui: &mut egui::Ui, titles: &[&str], widths: &[f32]) {
    ui.horizontal(|ui| {
        for (t, w) in titles.iter().zip(widths) {
            ui.add_sized(
                Vec2::new(*w, ROW_HEIGHT),
                egui::Label::new(RichText::new(*t).color(theme::GOLD)),
            );
        }
    });
}

/// Uma linha de altura fixa (exigência do `show_rows`).
fn row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ROW_HEIGHT),
        egui::Sense::hover(),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    add(&mut child);
}

fn cell(ui: &mut egui::Ui, width: f32, text: &str) {
    ui.add_sized(
        Vec2::new(width, ROW_HEIGHT),
        egui::Label::new(text).truncate(),
    )
    .on_hover_text(text);
}

pub(crate) fn ago(now: u64, t: u64) -> String {
    match now.saturating_sub(t) {
        s if s < 60 => "agora".into(),
        s => format!("há {}", describe_duration(s)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ban_form_builds_commands() {
        let mut f = BanForm::default();
        assert!(f.command().is_err());
        f.username = " Alice ".into();
        assert_eq!(f.command().err(), Some("Informe o motivo."));
        f.reason = "trapaça".into();
        match f.command() {
            Ok(Command::Ban {
                target: BanTarget::Username(name),
                duration: None,
                ..
            }) => assert_eq!(name, "Alice"),
            other => panic!("{other:?}"),
        }
        let mut f = BanForm::for_player(7, "Bob".into());
        f.reason = "spam".into();
        f.permanent = false;
        f.amount = 3;
        f.unit = DurationUnit::Hours;
        match f.command() {
            Ok(Command::Ban {
                target: BanTarget::Account { account_id: 7, .. },
                duration: Some(d),
                ..
            }) => assert_eq!(d, Duration::from_secs(3 * 3600)),
            other => panic!("{other:?}"),
        }
    }

    /// Desenha a aba sem janela (contexto egui "headless") com listas cheias.
    #[test]
    fn renders_headless() {
        let bans = (0..50)
            .map(|i| BanRecord {
                id: i,
                account_id: i,
                username: format!("conta{i}"),
                reason: "motivo".into(),
                created_by: "painel".into(),
                created_at: 1000,
                expires_at: (i % 2 == 0).then_some(5000),
            })
            .collect();
        let invites = (0..50)
            .map(|i| InviteRecord {
                id: i,
                label: String::new(),
                created_by: "painel".into(),
                created_at: 1000,
                expires_at: Some(1500),
                used_at: (i % 3 == 0).then_some(1100),
                used_by: (i % 3 == 0).then(|| "alguém".into()),
                revoked_at: None,
            })
            .collect();
        let mut tab = ModerationTab {
            bans,
            invites,
            loaded: true,
            show_finished_invites: true,
            new_invite: Some(CreatedInvite {
                id: 99,
                code: "ABCD-EFGH-JKLM".into(),
                label: String::new(),
                expires_at: None,
            }),
            ..ModerationTab::default()
        };
        let ctx = egui::Context::default();
        let art = Art::load(&ctx, arcantia_ui::art::App::Server);
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert!(tab.show(ui, &art, true, false, 2000).is_empty());
                let mut form = BanForm::for_player(1, "Bob".into());
                form.fields(ui);
            });
            // Sem renderizador: descarta as texturas pendentes.
            out.textures_delta.clear();
        }
    }

    #[test]
    fn relative_times() {
        assert_eq!(ago(100, 90), "agora");
        assert_eq!(ago(100_000, 100_000 - 7200), "há 2 h");
    }
}
