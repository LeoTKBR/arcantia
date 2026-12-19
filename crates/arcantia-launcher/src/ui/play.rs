//! Seção "Jogar": onde está o jogo, o que falta para entrar, a contagem da entrada automática, o
//! botão JOGAR e os passos do mod dentro do jogo.

use std::path::Path;
use std::time::Instant;

use arcantia_protocol::handoff::ModStage;
use arcantia_ui::widgets::{self, Status};
use arcantia_ui::{Icon, theme};
use eframe::egui;

use super::LauncherApp;
use crate::entry::{COUNTDOWN, MOD_SILENCE, STEPS};
use crate::platform::game::{self, GameInstall};
use crate::platform::launch;

impl LauncherApp {
    pub(super) fn game_panel(&mut self, ui: &mut egui::Ui) {
        match &self.game {
            Some(g) => match g.problem() {
                None => widgets::status_line(
                    ui,
                    Status::Ok,
                    format!(
                        "Hogwarts Legacy ({}) — {}",
                        g.store_label(),
                        g.root().display()
                    ),
                ),
                Some(problem) => widgets::status_line(ui, Status::Error, problem),
            },
            None => widgets::status_line(ui, Status::Warn, "Hogwarts Legacy não encontrado"),
        }
        ui.horizontal(|ui| {
            if ui.button("📂 Escolher pasta...").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("Selecione a pasta do Hogwarts Legacy")
                    .pick_folder()
            {
                self.choose_game(&path);
            }
            if ui.button("Escolher .exe...").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("Selecione o HogwartsLegacy.exe")
                    .add_filter("Hogwarts Legacy", &["exe"])
                    .pick_file()
            {
                self.choose_game(&path);
            }
            if ui.button("🔎 Detectar automaticamente").clicked() {
                self.config.game_exe = None;
                self.game = game::detect();
                self.note_game();
                self.save();
            }
        });
    }

    /// Pasta ou executável apontado pelo jogador (qualquer um dos dois `HogwartsLegacy.exe`).
    fn choose_game(&mut self, path: &Path) {
        let install = GameInstall::from_path(path);
        // Uma escolha errada não apaga uma instalação que já servia.
        let keep = install.problem().is_some()
            && self.game.as_ref().is_some_and(|g| g.problem().is_none());
        if keep {
            let problem = install.problem().unwrap_or_default();
            self.note(format!("Escolha ignorada: {problem}"));
            self.launch_error = Some(problem);
            return;
        }
        self.launch_error = None;
        self.config.game_exe = Some(install.exe.clone());
        self.game = Some(install);
        self.note_game();
        self.save();
    }

    pub(super) fn play_panel(&mut self, ui: &mut egui::Ui, index: usize) {
        if ui
            .checkbox(
                &mut self.config.auto_play,
                "Entrar no jogo automaticamente ao entrar na conta",
            )
            .changed()
        {
            if !self.config.auto_play {
                self.auto.cancel();
            }
            self.save();
        }
        ui.add_space(4.0);

        let launching = self.launching.is_some();
        if let Some(left) = self.auto.remaining(Instant::now()) {
            self.countdown(ui, left.as_secs_f32());
        } else if self.mod_active() && !launching {
            widgets::status_line(
                ui,
                Status::Ok,
                "Você já está com o jogo aberto pelo ARCANTIA.",
            );
        } else {
            let missing = self.missing(index);
            ui.horizontal(|ui| {
                let enabled = missing.is_empty() && !launching;
                if widgets::primary_button(ui, &self.art, Icon::Wand, "JOGAR", enabled).clicked() {
                    self.play();
                }
                if launching {
                    ui.spinner();
                    if ui.button("Cancelar").clicked() {
                        self.cancel_entry();
                    }
                }
            });
            if !launching && !missing.is_empty() {
                widgets::hint(ui, "Para jogar, falta:");
                for item in &missing {
                    widgets::status_line(ui, Status::Warn, item);
                }
            } else if !launching && self.game_pid.is_some() && self.injected_at.is_none() {
                widgets::hint(
                    ui,
                    "O jogo já está aberto sem o mod: clique em JOGAR e o mod entra nele.",
                );
            }
        }

        if let Some(e) = &self.launch_error {
            ui.colored_label(theme::CURSE, e);
        }
        if launching || self.injected_at.is_some() {
            ui.add_space(4.0);
            self.progress_steps(ui);
        }
    }

    /// "Entrando em 3..." com a chance de desistir.
    fn countdown(&mut self, ui: &mut egui::Ui, left: f32) {
        ui.label(
            egui::RichText::new(format!("Abrindo o jogo em {:.0}...", left.ceil()))
                .size(19.0)
                .strong()
                .color(theme::GOLD),
        );
        ui.add(egui::ProgressBar::new(1.0 - left / COUNTDOWN.as_secs_f32()).desired_width(300.0));
        ui.horizontal(|ui| {
            if ui.button("Entrar agora").clicked() {
                self.play();
            }
            if ui.button("Cancelar").clicked() {
                self.cancel_entry();
            }
        });
    }

    /// Passos do jogo aberto até o mundo do servidor, com a última mensagem do mod.
    fn progress_steps(&self, ui: &mut egui::Ui) {
        let done = if self.injected_at.is_some() {
            self.steps.max(2)
        } else {
            usize::from(self.game_pid.is_some())
        };
        let failed = self
            .mod_status
            .as_ref()
            .is_some_and(|s| launch::is_final(s.stage));
        for (i, step) in STEPS.iter().enumerate() {
            let status = match i {
                _ if i < done => Status::Ok,
                _ if i > done => Status::Off,
                _ if failed => Status::Error,
                _ => Status::Pending,
            };
            widgets::status_line(ui, status, *step);
        }
        if let Some(status) = &self.mod_status {
            let color = match status.stage {
                ModStage::Error => theme::CURSE,
                ModStage::Running => theme::POTION,
                _ => theme::ARCANE,
            };
            ui.colored_label(color, &status.message);
            if status.stage == ModStage::Error {
                widgets::hint(
                    ui,
                    format!(
                        "Detalhes em {}. Feche o jogo para tentar de novo.",
                        launch::mod_log_path().display()
                    ),
                );
            }
        } else if self.mod_silent() {
            ui.colored_label(
                theme::EMBER,
                format!(
                    "O mod foi carregado, mas não deu sinal em {} s. Veja {} (botão \"Abrir pasta \
                     de logs\" abaixo) e reinicie o jogo.",
                    MOD_SILENCE.as_secs(),
                    launch::mod_log_path().display()
                ),
            );
        } else if let Some(last) = self.log.last() {
            widgets::hint(ui, last);
        }
    }
}
