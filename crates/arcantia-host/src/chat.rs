//! Aba **Chat**: registro do chat global gravado no banco, com filtro por conta e paginação.
//! Enquanto a aba está aberta, sem filtro nem páginas antigas carregadas, ela se atualiza sozinha.

use std::time::{Duration, Instant};

use arcantia_server::admin::LIST_LIMIT;
use arcantia_server::db::ChatMessage;
use arcantia_ui::{theme, widgets};
use eframe::egui::{self, RichText, Vec2};

use crate::controller::Command;
use crate::moderation::ago;

const ROW_HEIGHT: f32 = 22.0;
const REFRESH: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub struct ChatTab {
    /// Mais novas primeiro, como vêm do banco.
    messages: Vec<ChatMessage>,
    username: String,
    /// Filtro da consulta em exibição (o campo pode já estar sendo editado).
    applied: String,
    error: Option<String>,
    /// Existem mensagens mais antigas que a última exibida.
    more: bool,
    /// O usuário carregou páginas antigas: atualizar sozinho jogaria fora o que ele está lendo.
    paged: bool,
    waiting: bool,
    requested_at: Option<Instant>,
}

impl ChatTab {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Resposta do controlador.
    pub fn receive(&mut self, result: Result<Vec<ChatMessage>, String>, older: bool) {
        self.waiting = false;
        match result {
            Ok(page) => {
                self.error = None;
                self.more = page.len() >= LIST_LIMIT as usize;
                self.paged = older;
                if older {
                    self.messages.extend(page);
                } else {
                    self.messages = page;
                }
            }
            Err(e) => {
                self.error = Some(e);
                self.messages.clear();
                self.more = false;
            }
        }
    }

    fn load(&mut self, older: bool) -> Command {
        if !older {
            self.applied = self.username.trim().to_owned();
        }
        self.waiting = true;
        self.requested_at = Some(Instant::now());
        Command::LoadChat {
            username: self.applied.clone(),
            before_id: older.then(|| self.messages.last().map(|m| m.id)).flatten(),
        }
    }

    /// Hora de se atualizar sozinha?
    fn stale(&self) -> bool {
        !self.waiting
            && !self.paged
            && self.error.is_none()
            && self.username.trim() == self.applied
            && self.requested_at.is_none_or(|t| t.elapsed() >= REFRESH)
    }

    /// Desenha a aba. Retorna a consulta a fazer, se houver.
    pub fn show(&mut self, ui: &mut egui::Ui, now: u64) -> Option<Command> {
        let mut reload = self.stale();
        let mut older = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.username)
                    .hint_text("conta (vazio = todas)")
                    .char_limit(64),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            reload |= ui.button("Buscar").clicked() || enter;
            if self.paged && ui.button("Voltar às mais novas").clicked() {
                reload = true;
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(theme::CURSE, e);
        } else if self.messages.is_empty() {
            widgets::hint(
                ui,
                if self.waiting || self.requested_at.is_none() {
                    "Carregando..."
                } else {
                    "Nenhuma mensagem."
                },
            );
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(ui.available_height() - 40.0)
            .show_rows(ui, ROW_HEIGHT, self.messages.len(), |ui, range| {
                for m in self.messages.get(range).unwrap_or_default() {
                    ui.horizontal(|ui| {
                        let r = &m.record;
                        cell(
                            ui,
                            90.0,
                            RichText::new(ago(now, r.sent_at)).color(theme::MIST),
                        );
                        cell(ui, 160.0, RichText::new(&r.nickname).color(theme::GOLD));
                        ui.add(egui::Label::new(&r.text).truncate())
                            .on_hover_text(&r.text);
                    });
                }
            });
        if self.more {
            older = ui
                .add_enabled(!self.waiting, egui::Button::new("Carregar mais antigas"))
                .clicked();
        }
        if reload {
            Some(self.load(false))
        } else if older {
            Some(self.load(true))
        } else {
            None
        }
    }
}

fn cell(ui: &mut egui::Ui, width: f32, text: RichText) {
    ui.add_sized(
        Vec2::new(width, ROW_HEIGHT),
        egui::Label::new(text).truncate(),
    );
}

#[cfg(test)]
mod tests {
    use arcantia_server::world::chat::ChatRecord;

    use super::*;

    fn page(ids: std::ops::Range<u64>) -> Vec<ChatMessage> {
        ids.rev()
            .map(|id| ChatMessage {
                id,
                record: ChatRecord {
                    account_id: 1,
                    nickname: "Luna".into(),
                    text: format!("m{id}"),
                    sent_at: id,
                },
            })
            .collect()
    }

    #[test]
    fn pages_continue_from_the_oldest_and_stop_refreshing() {
        let mut t = ChatTab::default();
        assert!(t.stale(), "primeira carga");
        assert!(matches!(
            t.load(false),
            Command::LoadChat { username, before_id: None } if username.is_empty()
        ));
        assert!(!t.stale(), "esperando a resposta");
        t.receive(Ok(page(1_000..1_000 + u64::from(LIST_LIMIT))), false);
        assert!(t.more);
        assert!(matches!(
            t.load(true),
            Command::LoadChat {
                before_id: Some(1_000),
                ..
            }
        ));
        t.receive(Ok(page(990..1_000)), true);
        assert_eq!(t.messages.len(), LIST_LIMIT as usize + 10);
        assert_eq!(t.messages.last().unwrap().id, 990);
        assert!(!t.more && t.paged);
        t.requested_at = None;
        assert!(!t.stale(), "lendo páginas antigas: não troca a lista");
        t.load(false);
        t.receive(Ok(page(1..3)), false);
        assert_eq!(t.messages.len(), 2);
        assert!(!t.paged);
    }

    #[test]
    fn errors_stop_the_refresh_until_a_new_search() {
        let mut t = ChatTab {
            username: " fulano ".into(),
            ..ChatTab::default()
        };
        assert!(matches!(
            t.load(false),
            Command::LoadChat { username, .. } if username == "fulano"
        ));
        t.receive(Err("a conta não existe".into()), false);
        t.requested_at = None;
        assert!(!t.stale());
        t.load(false);
        t.receive(Ok(Vec::new()), false);
        assert!(t.error.is_none());
    }
}
