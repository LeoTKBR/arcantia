//! Personagem da conta: criação (casa e corpo) e resumo do que o servidor guarda.
//!
//! O launcher só escolhe o básico. O visual (rosto, cabelo, pele...) é feito no criador do
//! próprio jogo na primeira entrada; o mod envia o resultado e o **servidor** grava no banco.
//! Daí em diante o personagem sempre vem do servidor.

use eframe::egui::{self, RichText};
use hlmp_protocol::accounts::{AccountAction, CharacterCreation};
use hlmp_protocol::validate;
use hlmp_ui::{Icon, theme, widgets};

use super::LauncherApp;
use super::state::Request;
use crate::config::{GENDERS, HOUSES, gender_label, house_label};

impl LauncherApp {
    pub(super) fn character_panel(&mut self, ui: &mut egui::Ui, index: usize) {
        let ctx = ui.ctx().clone();
        let Some(session) = &self.session else {
            return;
        };
        let username = session.grant.username.clone();
        let token = session.grant.session_token.clone();
        match &session.grant.character {
            Some(c) => {
                ui.label(
                    RichText::new(&c.name)
                        .size(18.0)
                        .strong()
                        .color(theme::GOLD),
                );
                ui.label(format!(
                    "{} · {}",
                    house_label(c.appearance.house),
                    gender_label(c.appearance.gender)
                ));
                if c.look.is_some() {
                    widgets::status_line(
                        ui,
                        widgets::Status::Ok,
                        "Visual salvo no servidor: será aplicado ao entrar.",
                    );
                } else {
                    widgets::status_line(
                        ui,
                        widgets::Status::Pending,
                        "Visual ainda não criado: o criador de personagem do jogo abre na \
                         primeira entrada e o resultado é salvo no servidor.",
                    );
                }
            }
            None => {
                ui.label(RichText::new("Crie seu personagem").strong());
                widgets::hint(
                    ui,
                    format!(
                        "Nome: {username}. Escolha a casa e o corpo; o rosto e o estilo você \
                         define no criador do jogo ao entrar pela primeira vez."
                    ),
                );
                egui::Grid::new("character")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Casa");
                        egui::ComboBox::from_id_salt("house")
                            .selected_text(house_label(self.form.house))
                            .show_ui(ui, |ui| {
                                for h in HOUSES {
                                    ui.selectable_value(&mut self.form.house, h, house_label(h));
                                }
                            });
                        ui.end_row();
                        ui.label("Corpo");
                        egui::ComboBox::from_id_salt("gender")
                            .selected_text(gender_label(self.form.gender))
                            .show_ui(ui, |ui| {
                                for g in GENDERS {
                                    ui.selectable_value(&mut self.form.gender, g, gender_label(g));
                                }
                            });
                        ui.end_row();
                    });
                let valid = validate::character_choice(self.form.house, self.form.gender).is_ok();
                ui.horizontal(|ui| {
                    if widgets::primary_button(
                        ui,
                        &self.art,
                        Icon::Potion,
                        "Criar personagem",
                        valid && !self.busy,
                    )
                    .clicked()
                    {
                        let action = AccountAction::CreateCharacter(CharacterCreation {
                            session_token: token,
                            house: self.form.house,
                            gender: self.form.gender,
                        });
                        self.send(index, Request::CreateCharacter, action, Some(&ctx));
                    }
                    if self.busy {
                        ui.spinner();
                    }
                });
            }
        }
        ui.add_space(4.0);
        if ui.small_button("Sair da conta").clicked() {
            self.session = None;
        }
    }
}
