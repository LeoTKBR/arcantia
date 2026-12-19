//! Aba **Jogadores**: lista preparada para milhares de jogadores.
//!
//! - A lista chega do controlador a cada atualização; filtro e ordenação são refeitos **só
//!   quando a lista, a busca ou a ordenação mudam** (não a cada quadro).
//! - O desenho é virtualizado (`ScrollArea::show_rows`): só as linhas visíveis são desenhadas.
//! - Ações por linha (expulsar, banir) viram comandos para o controlador; a interface nunca
//!   espera o servidor.

use arcantia_protocol::{House, PlayerId};
use arcantia_server::db::AccountId;
use arcantia_server::world::OnlinePlayer;
use arcantia_ui::theme;
use eframe::egui::{self, Align, Layout, RichText, Vec2};

/// Altura fixa de cada linha (exigência do `show_rows`).
const ROW_HEIGHT: f32 = 28.0;
/// Larguras das colunas: apelido, casa, posição, online há.
const COLUMNS: [f32; 4] = [210.0, 110.0, 150.0, 90.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    House,
    Online,
}

/// Ação pedida em uma linha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowAction {
    Kick(PlayerId),
    Ban {
        account_id: AccountId,
        nickname: String,
    },
}

/// Lista de jogadores com busca e ordenação em cache.
#[derive(Debug)]
pub struct PlayerList {
    players: Vec<OnlinePlayer>,
    /// Índices em `players`, já filtrados e ordenados.
    view: Vec<usize>,
    pub query: String,
    sort: SortKey,
    ascending: bool,
    dirty: bool,
}

impl Default for PlayerList {
    fn default() -> Self {
        Self {
            players: Vec::new(),
            view: Vec::new(),
            query: String::new(),
            sort: SortKey::Name,
            ascending: true,
            dirty: false,
        }
    }
}

impl PlayerList {
    pub fn set_players(&mut self, players: Vec<OnlinePlayer>) {
        if players != self.players {
            self.players = players;
            self.dirty = true;
        }
    }

    pub fn clear(&mut self) {
        self.set_players(Vec::new());
    }

    pub fn total(&self) -> usize {
        self.players.len()
    }

    pub fn visible(&self) -> usize {
        self.view.len()
    }

    /// Clicar na mesma coluna inverte a ordem.
    pub fn sort_by(&mut self, key: SortKey) {
        if self.sort == key {
            self.ascending = !self.ascending;
        } else {
            self.sort = key;
            // Online há: os mais antigos primeiro faz menos sentido que os mais recentes.
            self.ascending = key != SortKey::Online;
        }
        self.dirty = true;
    }

    pub fn query_changed(&mut self) {
        self.dirty = true;
    }

    /// Refaz filtro e ordenação se algo mudou. Barato quando nada mudou.
    pub fn refresh(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let needle = self.query.trim().to_lowercase();
        let mut keyed: Vec<(String, usize)> = self
            .players
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let name = p.nickname.to_lowercase();
                (needle.is_empty() || name.contains(&needle)).then_some((name, i))
            })
            .collect();
        let players = &self.players;
        keyed.sort_by(|(na, a), (nb, b)| {
            let (pa, pb) = (&players[*a], &players[*b]);
            let primary = match self.sort {
                SortKey::Name => na.cmp(nb),
                SortKey::House => house_name(pa.house).cmp(house_name(pb.house)),
                SortKey::Online => pa.online_secs.cmp(&pb.online_secs),
            };
            let primary = if self.ascending {
                primary
            } else {
                primary.reverse()
            };
            // Desempate estável: nome e depois id.
            primary
                .then_with(|| na.cmp(nb))
                .then_with(|| pa.player_id.cmp(&pb.player_id))
        });
        self.view = keyed.into_iter().map(|(_, i)| i).collect();
    }

    fn row(&self, view_index: usize) -> Option<&OnlinePlayer> {
        self.view.get(view_index).and_then(|i| self.players.get(*i))
    }

    /// Desenha busca, cabeçalho e linhas visíveis. Retorna a ação clicada, se houver.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<RowAction> {
        ui.horizontal(|ui| {
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Buscar por apelido")
                    .desired_width(240.0),
            );
            if search.changed() {
                self.query_changed();
            }
            if !self.query.is_empty() && ui.small_button("Limpar").clicked() {
                self.query.clear();
                self.query_changed();
            }
        });
        self.refresh();
        ui.label(
            RichText::new(if self.query.trim().is_empty() {
                format!("{} jogadores online", self.total())
            } else {
                format!("{} de {} jogadores", self.visible(), self.total())
            })
            .small()
            .color(theme::MIST),
        );
        ui.add_space(4.0);

        // Cabeçalho com ordenação.
        ui.horizontal(|ui| {
            for (i, (label, key)) in [
                ("Bruxo", Some(SortKey::Name)),
                ("Casa", Some(SortKey::House)),
                ("Posição (m)", None),
                ("Online há", Some(SortKey::Online)),
            ]
            .into_iter()
            .enumerate()
            {
                let arrow = match key {
                    Some(k) if k == self.sort => {
                        if self.ascending {
                            " ▲"
                        } else {
                            " ▼"
                        }
                    }
                    _ => "",
                };
                let text = RichText::new(format!("{label}{arrow}")).color(theme::GOLD);
                let size = Vec2::new(COLUMNS[i], ROW_HEIGHT);
                match key {
                    Some(k) => {
                        let button = egui::Button::new(text).frame(false);
                        if ui.add_sized(size, button).clicked() {
                            self.sort_by(k);
                        }
                    }
                    None => {
                        ui.add_sized(size, egui::Label::new(text));
                    }
                }
            }
        });
        ui.separator();

        if self.view.is_empty() {
            arcantia_ui::widgets::hint(
                ui,
                if self.total() == 0 {
                    "Ninguém online no momento."
                } else {
                    "Nenhum jogador com esse apelido."
                },
            );
            return None;
        }

        let mut action = None;
        let rows = self.view.len();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, ROW_HEIGHT, rows, |ui, range| {
                for i in range {
                    let Some(p) = self.row(i) else { continue };
                    let width = ui.available_width();
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), egui::Sense::hover());
                    if i % 2 == 1 {
                        ui.painter()
                            .rect_filled(rect, 4.0, theme::VELVET.gamma_multiply(0.5));
                    }
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    if let Some(a) = player_row(&mut child, p) {
                        action = Some(a);
                    }
                }
            });
        action
    }
}

fn player_row(ui: &mut egui::Ui, p: &OnlinePlayer) -> Option<RowAction> {
    let cell = |ui: &mut egui::Ui, w: f32, text: String| {
        ui.add_sized(Vec2::new(w, ROW_HEIGHT), egui::Label::new(text).truncate());
    };
    cell(ui, COLUMNS[0], p.nickname.clone());
    cell(ui, COLUMNS[1], house_name(p.house).into());
    cell(
        ui,
        COLUMNS[2],
        match p.position {
            Some(v) => format!("{:.0}, {:.0}, {:.0}", v.x / 100.0, v.y / 100.0, v.z / 100.0),
            None => "carregando".into(),
        },
    );
    cell(ui, COLUMNS[3], crate::app::interval(p.online_secs.max(1)));
    let mut action = None;
    if ui.small_button("Expulsar").clicked() {
        action = Some(RowAction::Kick(p.player_id));
    }
    if ui
        .small_button(RichText::new("Banir").color(theme::CURSE))
        .clicked()
    {
        action = Some(RowAction::Ban {
            account_id: p.account_id,
            nickname: p.nickname.clone(),
        });
    }
    action
}

pub fn house_name(h: House) -> &'static str {
    match h {
        House::Gryffindor => "Grifinória",
        House::Hufflepuff => "Lufa-Lufa",
        House::Ravenclaw => "Corvinal",
        House::Slytherin => "Sonserina",
        House::Unknown => "—",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(id: PlayerId, name: &str, house: House, online: u64) -> OnlinePlayer {
        OnlinePlayer {
            player_id: id,
            account_id: u64::from(id),
            nickname: name.into(),
            house,
            position: None,
            online_secs: online,
        }
    }

    fn names(list: &PlayerList) -> Vec<String> {
        (0..list.visible())
            .filter_map(|i| list.row(i).map(|p| p.nickname.clone()))
            .collect()
    }

    #[test]
    fn filters_and_sorts_only_when_dirty() {
        let mut list = PlayerList::default();
        list.set_players(vec![
            player(1, "carol", House::Slytherin, 30),
            player(2, "Alice", House::Ravenclaw, 10),
            player(3, "bob", House::Gryffindor, 20),
        ]);
        list.refresh();
        assert_eq!(names(&list), ["Alice", "bob", "carol"]);

        list.sort_by(SortKey::Name);
        list.refresh();
        assert_eq!(names(&list), ["carol", "bob", "Alice"]);

        list.sort_by(SortKey::Online);
        list.refresh();
        assert_eq!(
            names(&list),
            ["carol", "bob", "Alice"],
            "mais tempo online primeiro"
        );

        list.sort_by(SortKey::House);
        list.refresh();
        assert_eq!(names(&list), ["Alice", "bob", "carol"]);

        list.query = "O".into();
        list.query_changed();
        list.refresh();
        assert_eq!(names(&list), ["bob", "carol"]);
        assert_eq!((list.visible(), list.total()), (2, 3));

        // Sem mudanças: nada é refeito.
        list.set_players(list.players.clone());
        assert!(!list.dirty);
    }

    /// Desenha a lista sem janela (contexto egui "headless"), vários quadros.
    #[test]
    fn renders_headless_with_many_players() {
        let mut list = PlayerList::default();
        list.set_players(
            (0..2000)
                .map(|i| player(i, &format!("bruxo{i:04}"), House::Gryffindor, 5))
                .collect(),
        );
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(list.show(ui), None);
            });
            // Sem renderizador: descarta as texturas pendentes.
            out.textures_delta.clear();
        }
        assert_eq!(list.visible(), 2000);
    }

    #[test]
    fn handles_a_thousand_players() {
        let mut list = PlayerList::default();
        list.set_players(
            (0..1000)
                .map(|i| player(i, &format!("bruxo{i:04}"), House::Hufflepuff, u64::from(i)))
                .collect(),
        );
        list.query = "bruxo09".into();
        list.query_changed();
        list.refresh();
        assert_eq!(list.visible(), 100);
        assert_eq!(names(&list).first().map(String::as_str), Some("bruxo0900"));
    }
}
