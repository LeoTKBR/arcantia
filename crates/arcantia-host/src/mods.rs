//! Aba **Mods**: o que está instalado, o estado e o erro de cada um, ligar/desligar e recarregar.
//!
//! Ligar e desligar grava `[mods] disabled` no `server.toml` na hora e, com o servidor no ar, vale
//! imediatamente. Com ele parado, a lista vem do disco, sem executar nada.

use std::path::Path;

use anyhow::{Context, Result};
use arcantia_server::mods::{Format, ModInfo, ModState};
use arcantia_ui::art::Art;
use arcantia_ui::widgets::{self, Status};
use arcantia_ui::{Icon, theme};
use eframe::egui::{self, RichText};
use toml_edit::{Array, DocumentMut, value};

use crate::controller::Command;
use crate::settings;

/// Situação dos mods, como o controlador a vê.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModsView {
    pub dir: String,
    /// `[mods] enabled`.
    pub enabled: bool,
    pub running: bool,
    pub list: Result<Vec<ModInfo>, String>,
    /// Eventos que os mods não deram conta de receber.
    pub dropped: u64,
}

#[derive(Debug, Default)]
pub struct ModsTab {
    pub view: Option<ModsView>,
    /// Uma ação foi enviada e ainda não respondeu.
    pub waiting: bool,
    /// Resultado da última ação: (é erro, texto).
    pub message: Option<(bool, String)>,
}

impl ModsTab {
    /// Desenha a aba. Retorna a ação pedida, se houver.
    pub fn show(&mut self, ui: &mut egui::Ui, art: &Art) -> Option<Command> {
        widgets::section(ui, art, Icon::Potion, "Mods do servidor");
        let Some(view) = &self.view else {
            ui.spinner();
            return None;
        };
        let mut command = None;
        ui.horizontal(|ui| {
            widgets::hint(ui, format!("Pasta: {}", view.dir));
            let label = if view.running {
                "Recarregar todos"
            } else {
                "Atualizar lista"
            };
            if ui
                .add_enabled(!self.waiting, egui::Button::new(label))
                .on_hover_text("Lê os arquivos de novo. Mods suspensos voltam a rodar.")
                .clicked()
            {
                command = Some(Command::ReloadMods(None));
            }
            if self.waiting {
                ui.spinner();
            }
        });
        if let Some((error, text)) = &self.message {
            ui.colored_label(if *error { theme::CURSE } else { theme::POTION }, text);
        }
        if !view.enabled {
            widgets::status_line(
                ui,
                Status::Off,
                "Mods desligados neste servidor (aba Configurações)",
            );
        }
        if view.dropped > 0 {
            widgets::status_line(
                ui,
                Status::Warn,
                format!(
                    "{} eventos perdidos: algum mod está lento demais",
                    view.dropped
                ),
            );
        }
        let list = match &view.list {
            Ok(list) => list,
            Err(e) => {
                ui.colored_label(theme::CURSE, e);
                return command;
            }
        };
        if list.is_empty() {
            widgets::hint(
                ui,
                "Nenhum mod instalado. Copie a pasta de um mod para a pasta acima (há exemplos em \
                 modelos\\mods).",
            );
        }
        let enabled = !self.waiting && view.enabled;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for info in list {
                    widgets::card(ui, |ui| {
                        if let Some(c) = row(ui, info, view.running, enabled) {
                            command = Some(c);
                        }
                    });
                }
            });
        self.waiting |= command.is_some();
        command
    }
}

fn row(ui: &mut egui::Ui, m: &ModInfo, running: bool, enabled: bool) -> Option<Command> {
    let mut command = None;
    ui.horizontal(|ui| {
        let mut on = m.state != ModState::Disabled;
        if ui
            .add_enabled(enabled, egui::Checkbox::without_text(&mut on))
            .on_hover_text("Ligar ou desligar (fica gravado no server.toml)")
            .changed()
        {
            command = Some(Command::SetModEnabled {
                id: m.id.clone(),
                enabled: on,
            });
        }
        ui.label(RichText::new(&m.name).color(theme::GOLD));
        let mut about = m.version.clone();
        if !m.author.is_empty() {
            about = format!("{about} · {}", m.author);
        }
        widgets::hint(ui, about);
        widgets::status_line(ui, status(&m.state), m.state.label());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if running
                && m.state != ModState::Disabled
                && ui
                    .add_enabled(enabled, egui::Button::new("Recarregar"))
                    .clicked()
            {
                command = Some(Command::ReloadMods(Some(m.id.clone())));
            }
        });
    });
    if !m.description.is_empty() {
        ui.label(&m.description);
    }
    let names: Vec<_> = m.permissions.iter().map(|p| p.as_str()).collect();
    let mut details = vec![format!(
        "Permissões: {}",
        if names.is_empty() {
            "nenhuma".to_owned()
        } else {
            names.join(", ")
        }
    )];
    if !m.commands.is_empty() {
        details.push(format!("Comandos: {}", m.commands.join(", ")));
    }
    if m.format == Format::Compat {
        details.push("formato package.json (compatível)".into());
    }
    let explained: Vec<_> = m.permissions.iter().map(|p| p.description()).collect();
    let line = ui.add(egui::Label::new(
        RichText::new(details.join("  ·  "))
            .small()
            .color(theme::MIST),
    ));
    if !explained.is_empty() {
        line.on_hover_text(format!("Este mod pode: {}.", explained.join("; ")));
    }
    for warning in &m.warnings {
        widgets::hint(ui, format!("Aviso: {warning}"));
    }
    match &m.state {
        ModState::Failed(why) | ModState::Suspended(why) => {
            ui.colored_label(theme::CURSE, why);
        }
        _ => {
            if let Some(last) = &m.last_error {
                ui.colored_label(
                    theme::CURSE,
                    format!("{} erros. O último: {last}", m.errors),
                );
            }
        }
    }
    command
}

fn status(state: &ModState) -> Status {
    match state {
        ModState::Running => Status::Ok,
        ModState::Ready => Status::Pending,
        ModState::Disabled => Status::Off,
        ModState::Suspended(_) => Status::Warn,
        ModState::Failed(_) => Status::Error,
    }
}

/// Liga ou desliga um mod no `server.toml`, preservando o resto do arquivo.
pub fn save_enabled(path: &Path, id: &str, enabled: bool) -> Result<()> {
    settings::edit_file(path, |original| set_enabled(original, id, enabled))
}

fn set_enabled(original: &str, id: &str, enabled: bool) -> Result<String> {
    let mut doc: DocumentMut = original
        .parse()
        .context("server.toml com sintaxe inválida")?;
    settings::ensure_section(&mut doc, "mods");
    let mods = doc["mods"]
        .as_table_like_mut()
        .context("[mods] não é uma seção no server.toml")?;
    let item = mods
        .entry("disabled")
        .or_insert_with(|| value(Array::new()));
    let list = item
        .as_value_mut()
        .and_then(toml_edit::Value::as_array_mut)
        .context("mods.disabled não é uma lista no server.toml")?;
    list.retain(|v| v.as_str() != Some(id));
    if !enabled {
        list.push(id);
    }
    settings::checked(&doc)
}

#[cfg(test)]
mod tests {
    use arcantia_server::ServerConfig;

    use super::*;

    #[test]
    fn toggling_edits_only_the_list() {
        let template = arcantia_server::config::TEMPLATE;
        let disabled = |text: &str| {
            let config: ServerConfig = toml::from_str(text).unwrap();
            config.mods.disabled
        };
        let off = set_enabled(template, "a", false).unwrap();
        let off = set_enabled(&off, "b", false).unwrap();
        let off = set_enabled(&off, "a", false).unwrap();
        assert_eq!(disabled(&off), ["b", "a"], "sem repetir");
        assert!(off.contains("# Mods desligados, pelo nome da pasta"));
        let on = set_enabled(&set_enabled(&off, "a", true).unwrap(), "b", true).unwrap();
        assert!(disabled(&on).is_empty());
        assert_eq!(on.lines().count(), template.lines().count());

        // Arquivo de antes dos mods.
        let old = set_enabled("name = \"Castelo\"\n", "a", false).unwrap();
        assert!(old.contains("[mods]\ndisabled = [\"a\"]"), "{old}");
        assert!(set_enabled("[mods]\ndisabled = 3\n", "a", false).is_err());
    }
}
