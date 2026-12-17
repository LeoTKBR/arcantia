//! Tela de conta: entrar ou cadastrar no portal de contas do servidor.
//!
//! A validação local (tamanho do usuário, força da senha) só melhora a experiência: o
//! servidor revalida tudo.

use eframe::egui::{self, RichText};
use hlmp_protocol::accounts::{AccountAction, Credentials, Registration};
use hlmp_protocol::validate;
use hlmp_ui::{Icon, theme, widgets};

use super::LauncherApp;
use super::state::{AuthTab, Form, Request};

/// Problema que impede o envio do formulário (ou `None` se está pronto).
fn form_problem(form: &Form, invite_required: bool) -> Option<String> {
    match form.tab {
        AuthTab::Login => (form.username.trim().is_empty() || form.password.is_empty())
            .then(|| "informe usuário e senha".to_owned()),
        AuthTab::Register => validate::username(form.username.trim())
            .err()
            .map(|e| format!("Usuário: {e}"))
            .or_else(|| {
                validate::password(&form.password)
                    .err()
                    .map(|e| format!("Senha: {e}"))
            })
            .or_else(|| {
                (form.password != form.password_confirm).then(|| "as senhas não conferem".into())
            })
            .or_else(|| {
                (invite_required && form.invite_code.trim().is_empty())
                    .then(|| "este servidor exige código de convite".into())
            }),
    }
}

impl LauncherApp {
    pub(super) fn auth_panel(&mut self, ui: &mut egui::Ui, index: usize) {
        let ctx = ui.ctx().clone();
        let (registration_open, invite_required) = self.probes[index]
            .status()
            .map_or((true, false), |s| (s.registration_open, s.invite_required));
        if !registration_open {
            self.form.tab = AuthTab::Login;
        }

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.form.tab, AuthTab::Login, "Entrar");
            ui.add_enabled_ui(registration_open, |ui| {
                ui.selectable_value(&mut self.form.tab, AuthTab::Register, "Criar conta");
            });
        });
        widgets::hint(
            ui,
            match self.form.tab {
                AuthTab::Login => "Use a conta criada neste servidor.",
                AuthTab::Register => {
                    "A conta vale só neste servidor. Depois você cria seu personagem do zero."
                }
            },
        );
        ui.add_space(4.0);

        let form = &mut self.form;
        egui::Grid::new("auth")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Usuário");
                ui.text_edit_singleline(&mut form.username);
                ui.end_row();
                ui.label("Senha");
                ui.add(egui::TextEdit::singleline(&mut form.password).password(true));
                ui.end_row();
                if form.tab == AuthTab::Register {
                    ui.label("Confirmar senha");
                    ui.add(egui::TextEdit::singleline(&mut form.password_confirm).password(true));
                    ui.end_row();
                    if invite_required {
                        ui.label("Código de convite");
                        ui.text_edit_singleline(&mut form.invite_code);
                        ui.end_row();
                    }
                }
            });

        let problem = form_problem(&self.form, invite_required);
        if let Some(p) = &problem
            && !(self.form.username.is_empty() && self.form.password.is_empty())
        {
            ui.colored_label(theme::EMBER, p);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let label = match self.form.tab {
                AuthTab::Login => "Entrar",
                AuthTab::Register => "Criar conta",
            };
            let enabled = problem.is_none() && !self.busy;
            if widgets::primary_button(ui, &self.art, Icon::Hat, label, enabled).clicked() {
                match self.form.tab {
                    AuthTab::Login => self.login(index, Some(&ctx)),
                    AuthTab::Register => {
                        let action = AccountAction::Register(Registration {
                            credentials: Credentials {
                                username: self.form.username.trim().to_owned(),
                                password: self.form.password.clone(),
                            },
                            invite_code: invite_required
                                .then(|| self.form.invite_code.trim().to_owned()),
                        });
                        self.send(index, Request::Register, action, Some(&ctx));
                    }
                }
            }
            if self.busy {
                ui.spinner();
            }
        });
        ui.label(
            RichText::new("A senha vai cifrada direto ao servidor e nunca é gravada neste PC.")
                .small()
                .color(theme::MIST),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_needs_both_fields() {
        let mut f = Form::new("Alice".into());
        assert!(form_problem(&f, false).is_some());
        f.password = "qualquer".into();
        assert!(form_problem(&f, false).is_none());
    }

    #[test]
    fn registration_checks_confirmation_and_invite() {
        let mut f = Form::new("Alice".into());
        f.tab = AuthTab::Register;
        f.password = "SenhaForte123!".into();
        f.password_confirm = "outra".into();
        assert_eq!(
            form_problem(&f, false).as_deref(),
            Some("as senhas não conferem")
        );
        f.password_confirm = f.password.clone();
        assert!(form_problem(&f, false).is_none());
        assert!(form_problem(&f, true).is_some(), "convite obrigatório");
        f.invite_code = "ABC".into();
        assert!(form_problem(&f, true).is_none());
    }
}
