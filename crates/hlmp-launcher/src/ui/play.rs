//! Seção "Jogar": onde está o jogo, checklist do que falta e o botão JOGAR, além do status
//! que o mod publica de dentro do jogo.

use eframe::egui;
use hlmp_protocol::PROTOCOL_VERSION;
use hlmp_protocol::handoff::ModStage;
use hlmp_ui::widgets::{self, Status};
use hlmp_ui::{Icon, theme};

use super::LauncherApp;
use super::actions::in_game_with_mod;
use super::format::now_unix;
use super::state::Probe;
use crate::platform::game::{self, GameInstall};
use crate::platform::launch;

impl LauncherApp {
    pub(super) fn game_panel(&mut self, ui: &mut egui::Ui) {
        match &self.game {
            Some(g) => widgets::status_line(
                ui,
                if g.exe.exists() {
                    Status::Ok
                } else {
                    Status::Error
                },
                format!(
                    "Hogwarts Legacy ({}) — {}",
                    g.store_label(),
                    g.exe.display()
                ),
            ),
            None => widgets::status_line(ui, Status::Warn, "Hogwarts Legacy não encontrado"),
        }
        ui.horizontal(|ui| {
            if ui.button("📂 Procurar...").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("Selecione o HogwartsLegacy.exe")
                    .add_filter("Hogwarts Legacy", &["exe"])
                    .pick_file()
            {
                let install = GameInstall::from_manual(path.clone());
                self.log.push(format!("Jogo escolhido: {}", path.display()));
                self.config.game_exe = Some(path);
                self.game = Some(install);
                self.save();
            }
            if ui.button("🔎 Detectar automaticamente").clicked() {
                self.config.game_exe = None;
                self.game = game::detect();
                if self.game.is_none() {
                    self.log
                        .push("Instalação Steam/Epic não encontrada.".into());
                }
                self.save();
            }
        });
    }

    pub(super) fn play_panel(&mut self, ui: &mut egui::Ui, index: usize) {
        let ctx = ui.ctx().clone();
        let status = self.probes[index].status();
        let server_ok = status.is_some_and(|s| s.protocol_version == PROTOCOL_VERSION);
        let has_room = status.is_some_and(|s| s.players_online < s.max_players);
        let logged_in = self
            .session
            .as_ref()
            .is_some_and(|s| s.server == index && s.grant.expires_at > now_unix());
        let has_character = self
            .session
            .as_ref()
            .is_some_and(|s| s.grant.character.is_some());
        let game_ok = self.game.as_ref().is_some_and(|g| g.exe.exists());
        let mod_ok = launch::mod_dll_path().is_ok();
        let pending = matches!(self.probes[index], Probe::Pending);

        let check = |ui: &mut egui::Ui, ok: bool, text: &str| {
            widgets::status_line(ui, if ok { Status::Ok } else { Status::Off }, text);
        };
        ui.columns(2, |cols| {
            check(&mut cols[0], server_ok, "Servidor online e compatível");
            check(&mut cols[0], has_room || !server_ok, "Vaga no mundo");
            check(&mut cols[0], logged_in, "Conta conectada");
            check(&mut cols[1], has_character, "Personagem criado");
            check(&mut cols[1], game_ok, "Jogo encontrado");
            check(
                &mut cols[1],
                mod_ok,
                "Mod (hlmp_mod.dll) ao lado do launcher",
            );
        });

        ui.add_space(8.0);
        let ready = server_ok && has_room && logged_in && has_character && game_ok && mod_ok;
        let in_game = self.game_pid.is_some();
        let enabled =
            ready && !pending && !self.launching && !in_game_with_mod(self.mod_status.as_ref());
        ui.horizontal(|ui| {
            if widgets::primary_button(ui, &self.art, Icon::Wand, "JOGAR", enabled).clicked() {
                self.play(&ctx);
            }
            if self.launching {
                ui.spinner();
                widgets::hint(ui, "abrindo o jogo pela loja...");
            }
        });
        if !ready && !self.launching {
            widgets::hint(ui, "Complete os itens acima para liberar o JOGAR.");
        }

        if let Some(status) = &self.mod_status {
            let (st, color) = match status.stage {
                ModStage::Error => (Status::Error, theme::CURSE),
                ModStage::Running => (Status::Ok, theme::POTION),
                _ => (Status::Pending, theme::ARCANE),
            };
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                widgets::status_line(ui, st, "No jogo:");
                ui.colored_label(color, &status.message);
            });
        } else if in_game && !self.launching {
            widgets::status_line(ui, Status::Pending, "Jogo aberto.");
        }
    }
}
