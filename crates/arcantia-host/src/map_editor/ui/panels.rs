//! Painéis laterais: lista e busca, problemas, ao vivo, importação do jogo e imagem de fundo.

use arcantia_protocol::NativeRuleAction;
use arcantia_server::map::MapFile;
use arcantia_ui::theme;
use arcantia_ui::widgets::{self, Status};
use eframe::egui::{self, DragValue, RichText};

use super::{Layer, MapTab, Side, Wizard, applied_text};
use crate::map_editor::calib::Calibration;
use crate::map_editor::doc::{self, Category, Kind, Ref};
use crate::map_editor::import::{self, ConvertTo};
use crate::map_editor::prefs::Background;
use crate::map_editor::select::{self, Mode};
use crate::map_editor::validate::Target;

const ROW: f32 = 22.0;

/// Texto em que a busca procura: título, classe, entidade.
fn search_text(map: &MapFile, r: Ref) -> String {
    let extra = match r.kind {
        Kind::Object => map.object.get(r.index).map(|o| o.archetype.clone()),
        Kind::Teleport => map.teleport.get(r.index).and_then(|t| t.archetype.clone()),
        Kind::Waypoint => map.waypoint.get(r.index).and_then(|w| w.archetype.clone()),
        Kind::Native => map.native.get(r.index).map(|n| n.class.clone()),
        Kind::Spawn => map.spawn.get(r.index).map(|s| s.entity.clone()),
        Kind::Zone | Kind::PlayerSpawn => None,
    };
    format!("{} {}", doc::title(map, r), extra.unwrap_or_default()).to_lowercase()
}

pub(super) fn list(tab: &mut MapTab, ui: &mut egui::Ui) {
    let Some(d) = &tab.data else { return };
    let mut changed = false;
    ui.horizontal(|ui| {
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut tab.list.text)
                    .hint_text("buscar id, nome, classe")
                    .desired_width(170.0),
            )
            .changed();
        let shown = tab.list.category.map_or("Todos os tipos", Category::label);
        egui::ComboBox::from_id_salt("map_list_category")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut tab.list.category, None, "Todos os tipos")
                    .changed();
                for c in Category::ALL {
                    changed |= ui
                        .selectable_value(&mut tab.list.category, Some(c), c.label())
                        .changed();
                }
            });
    });
    changed |= ui
        .checkbox(
            &mut tab.list.include_other,
            "incluir as outras camadas (só leitura)",
        )
        .changed();
    let key = (
        d.doc.revision(),
        tab.list.text.clone(),
        tab.list.category,
        tab.list.include_other,
    );
    if changed || tab.list.key.as_ref() != Some(&key) || tab.needs_validation {
        let text = tab.list.text.trim().to_lowercase();
        let wanted = |map: &MapFile, r: Ref| {
            tab.list
                .category
                .is_none_or(|c| Category::of(map, r) == Some(c))
                && (text.is_empty() || search_text(map, r).contains(&text))
        };
        let mut rows: Vec<(bool, Ref)> = doc::all_refs(&d.doc.map)
            .filter(|&r| wanted(&d.doc.map, r))
            .map(|r| (true, r))
            .collect();
        if tab.list.include_other {
            rows.extend(
                doc::all_refs(&d.other)
                    .filter(|&r| wanted(&d.other, r))
                    .map(|r| (false, r)),
            );
        }
        tab.list.rows = rows;
        tab.list.key = Some(key);
    }
    widgets::hint(
        ui,
        format!(
            "{} de {} entradas{}",
            tab.list.rows.len(),
            d.doc.map.len(),
            if d.other.is_empty() {
                String::new()
            } else {
                format!(" (+{} em outras camadas)", d.other.len())
            }
        ),
    );
    let modifiers = ui.input(|i| i.modifiers);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .id_salt("map_list_rows")
        .auto_shrink([false, false])
        .show_rows(ui, ROW, tab.list.rows.len(), |ui, range| {
            for &(editor, r) in &tab.list.rows[range] {
                let map = if editor { &d.doc.map } else { &d.other };
                let category = Category::of(map, r);
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    let color = category.map_or(theme::MIST, super::canvas::color);
                    ui.painter().circle_filled(
                        rect.center(),
                        4.0,
                        if editor {
                            color
                        } else {
                            color.gamma_multiply(0.45)
                        },
                    );
                    let selected = if editor {
                        tab.selection.contains(&r)
                    } else {
                        tab.other_pick == Some(r)
                    };
                    let mut title = doc::title(map, r);
                    if !editor {
                        title.push_str("  (outra camada)");
                    }
                    let text = RichText::new(title).color(if editor {
                        theme::PARCHMENT
                    } else {
                        theme::MIST
                    });
                    if ui.selectable_label(selected, text).clicked() {
                        clicked = Some((editor, r));
                    }
                });
            }
        });
    match clicked {
        Some((true, r)) if modifiers.shift || modifiers.command => {
            select::combine(
                &mut tab.selection,
                [r],
                Mode::from_modifiers(modifiers.shift, modifiers.command),
            );
        }
        Some((true, r)) => {
            tab.focus(Target::Editor(r));
            tab.side = Side::List;
        }
        Some((false, r)) => {
            tab.focus(Target::Other(r));
            tab.side = Side::List;
        }
        None => {}
    }
}

pub(super) fn problems(tab: &mut MapTab, ui: &mut egui::Ui) {
    let Some(d) = &tab.data else { return };
    if !d.from_server {
        widgets::hint(
            ui,
            "Servidor parado: a pasta do mapa e o conteúdo foram lidos do disco. Ao iniciar o \
             servidor, a aba relê o que estiver em vigor (se não houver alterações).",
        );
    }
    if let Some(e) = &d.content_error {
        widgets::status_line(ui, Status::Warn, "Conteúdo não lido");
        widgets::hint(
            ui,
            format!("Itens, criaturas e NPCs não foram conferidos: {e}"),
        );
    }
    if tab.problems.is_empty() {
        widgets::status_line(ui, Status::Ok, "Nenhum problema: pronto para publicar.");
    } else {
        widgets::status_line(
            ui,
            Status::Error,
            format!(
                "{} problemas. Publicar fica bloqueado; salvar avisa antes.",
                tab.problems.len()
            ),
        );
    }
    if let Some(applied) = &tab.applied {
        widgets::hint(ui, format!("Último publicado: {}.", applied_text(applied)));
    }
    if !tab.publish_errors.is_empty() {
        ui.label(RichText::new("O servidor recusou:").color(theme::CURSE));
        for e in &tab.publish_errors {
            ui.label(RichText::new(format!("• {e}")).small().color(theme::CURSE));
        }
    }
    ui.separator();
    let mut focus = None;
    egui::ScrollArea::vertical()
        .id_salt("map_problems")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for p in &tab.problems {
                match p.target {
                    Some(target) => {
                        let mut text = p.text.clone();
                        if matches!(target, Target::Other(_)) {
                            text.push_str("  (outra camada)");
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new(text).color(theme::CURSE))
                                    .frame(false)
                                    .wrap(),
                            )
                            .on_hover_text("Selecionar e centralizar")
                            .clicked()
                        {
                            focus = Some(target);
                        }
                    }
                    None => {
                        ui.label(RichText::new(&p.text).color(theme::CURSE));
                    }
                }
            }
        });
    if let Some(target) = focus {
        tab.focus(target);
    }
}

pub(super) fn live(tab: &mut MapTab, ui: &mut egui::Ui) {
    if !tab.running {
        widgets::hint(
            ui,
            "Inicie o servidor para ver jogadores e criaturas ao vivo.",
        );
        return;
    }
    let players = tab.players();
    let alive = tab.live.entities.iter().filter(|e| e.alive).count();
    widgets::hint(
        ui,
        format!(
            "{} jogadores · {alive} de {} criaturas/NPCs vivas · atualiza 2× por segundo",
            players.len(),
            tab.live.entities.len()
        ),
    );
    ui.horizontal(|ui| {
        for layer in [Layer::Players, Layer::Entities] {
            let mut on = tab.visible(layer);
            if ui.checkbox(&mut on, layer.label()).changed() {
                if on {
                    tab.hidden.remove(&layer);
                } else {
                    tab.hidden.insert(layer);
                }
                tab.save_prefs();
            }
        }
    });
    ui.separator();
    let single = tab.selection.len() == 1;
    let has_selection = !tab.selection.is_empty();
    let selected_pos = tab.data.as_ref().and_then(|d| {
        tab.selection
            .first()
            .and_then(|&r| doc::position(&d.doc.map, r).map(|p| (p, doc::yaw(&d.doc.map, r))))
    });
    // Destino da entrada selecionada (teleporte, viagem rápida, renascer da zona).
    let selected_destination = tab.data.as_ref().and_then(|d| {
        tab.selection
            .first()
            .and_then(|&r| doc::destination(&d.doc.map, r))
    });
    let has_destination = tab.selection.iter().any(|r| doc::has_destination(r.kind));
    for (id, nick, pos, yaw) in players {
        arcantia_ui::widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&nick).strong().color(theme::POTION));
                widgets::hint(
                    ui,
                    format!(
                        "{:.1}, {:.1}, {:.1} m · {:.0}°",
                        pos[0] / 100.0,
                        pos[1] / 100.0,
                        pos[2] / 100.0,
                        yaw
                    ),
                );
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Centralizar").clicked() {
                    tab.view.center = [pos[0], pos[1]];
                    tab.view.zoom = tab.view.zoom.max(0.05);
                }
                let mut following = tab.follow == Some(id);
                if ui.checkbox(&mut following, "seguir").changed() {
                    tab.follow = following.then_some(id);
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Pegar posição").small())
                    .on_hover_text(
                        "Põe a posição e o giro do jogador na seleção (em teleportes e pontos de \
                         viagem, na origem)",
                    )
                    .on_disabled_hover_text("Selecione uma entrada antes")
                    .clicked()
                {
                    tab.take_player_position(pos, yaw, false);
                }
                if ui
                    .add_enabled(has_destination, egui::Button::new("Pegar destino").small())
                    .on_hover_text(
                        "Põe a posição e o giro do jogador no destino da seleção (teleporte, \
                         chegada da viagem rápida, renascer da zona)",
                    )
                    .on_disabled_hover_text(
                        "Selecione um teleporte, um ponto de viagem ou uma zona antes",
                    )
                    .clicked()
                {
                    tab.take_player_destination(pos, yaw);
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Pegar Z").small())
                    .on_hover_text("Só a altura")
                    .clicked()
                {
                    tab.take_player_position(pos, yaw, true);
                }
                ui.menu_button("Criar aqui ▾", |ui| {
                    for category in Category::ALL {
                        if ui.button(category.label()).clicked() {
                            tab.create_at_player(category, pos, yaw);
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Teleportar ▾", |ui| {
                    if ui.button("para o centro da vista").clicked() {
                        let c = tab.view.center;
                        tab.teleport(id, nick.clone(), [c[0], c[1], pos[2]], yaw);
                        ui.close();
                    }
                    if let Some((p, entry_yaw)) = selected_pos
                        && single
                        && ui.button("para a entrada selecionada").clicked()
                    {
                        tab.teleport(id, nick.clone(), p, entry_yaw.unwrap_or(yaw));
                        ui.close();
                    }
                    if let Some((p, dest_yaw)) = selected_destination
                        && single
                        && ui.button("para o destino da entrada selecionada").clicked()
                    {
                        tab.teleport(id, nick.clone(), p, dest_yaw.unwrap_or(yaw));
                        ui.close();
                    }
                    widgets::hint(
                        ui,
                        "Ou clique com o botão direito no mapa: \"Teleportar jogador para cá\".",
                    );
                });
            });
        });
    }
}

pub(super) fn import(tab: &mut MapTab, ui: &mut egui::Ui) {
    widgets::hint(
        ui,
        "Pede ao mod de um jogador conectado a lista dos objetos do jogo em volta dele, para \
         usar o mapa do jogo como base. Com esta aba aberta, clique e caixa no mapa selecionam \
         os objetos importados.",
    );
    if !tab.running {
        widgets::status_line(
            ui,
            Status::Off,
            "Inicie o servidor e entre no jogo para importar.",
        );
    } else {
        let players = tab.players();
        if tab
            .import
            .player
            .is_some_and(|p| !players.iter().any(|(id, ..)| *id == p))
        {
            tab.import.player = None;
        }
        ui.horizontal(|ui| {
            ui.label("Jogador");
            let shown = tab
                .import
                .player
                .and_then(|p| players.iter().find(|(id, ..)| *id == p))
                .map_or("(escolha)".to_owned(), |(_, n, ..)| n.clone());
            egui::ComboBox::from_id_salt("import_player")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (id, nick, ..) in &players {
                        ui.selectable_value(&mut tab.import.player, Some(*id), nick);
                    }
                });
            ui.label("raio");
            ui.add(
                DragValue::new(&mut tab.import.radius_m)
                    .range(1.0..=arcantia_protocol::world_map::MAP_EXPORT_RADIUS_MAX / 100.0)
                    .speed(5.0)
                    .suffix(" m"),
            );
        });
        match tab.import.pending.clone() {
            Some((_, nick, since)) => {
                let elapsed = tab.clock - since;
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "Aguardando o jogo de {nick}... {elapsed:.0} s de até {:.0} s",
                        super::EXPORT_TIMEOUT_SECS
                    ));
                    if ui.button("Cancelar").clicked() {
                        tab.import.pending = None;
                        tab.out.push(super::MapCommand::CancelExport);
                    }
                });
            }
            None => {
                let ready = tab.import.player.is_some();
                if ui
                    .add_enabled(
                        ready,
                        egui::Button::new("Importar objetos em volta do jogador"),
                    )
                    .clicked()
                    && let Some(id) = tab.import.player
                {
                    let nick = players
                        .iter()
                        .find(|(p, ..)| *p == id)
                        .map(|(_, n, ..)| n.clone())
                        .unwrap_or_default();
                    tab.import.pending = Some((id, nick, tab.clock));
                    tab.import.error = None;
                    tab.out.push(super::MapCommand::Export {
                        player_id: id,
                        radius: tab.import.radius_m * 100.0,
                    });
                }
            }
        }
    }
    if let Some(e) = &tab.import.error {
        ui.colored_label(theme::CURSE, e);
    }
    if tab.import.natives.is_empty() {
        return;
    }
    ui.separator();
    let counts = import::class_counts(&tab.import.natives);
    let class_list: Vec<(String, usize)> =
        counts.iter().map(|(c, n)| ((*c).to_owned(), *n)).collect();
    ui.horizontal(|ui| {
        ui.label(format!(
            "{} objetos, {} classes",
            tab.import.natives.len(),
            class_list.len()
        ));
        if ui.small_button("Limpar importação").clicked() {
            tab.import.natives.clear();
            tab.import.selected.clear();
            tab.import.filter_dirty = true;
        }
    });
    if tab.import.natives.is_empty() {
        return;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        let shown = tab
            .import
            .class
            .clone()
            .unwrap_or_else(|| "Todas as classes".into());
        egui::ComboBox::from_id_salt("import_class")
            .selected_text(shown)
            .width(220.0)
            .height(360.0)
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut tab.import.class, None, "Todas as classes")
                    .changed();
                for (class, n) in &class_list {
                    changed |= ui
                        .selectable_value(
                            &mut tab.import.class,
                            Some(class.clone()),
                            format!("{class} ({n})"),
                        )
                        .changed();
                }
            });
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut tab.import.text)
                    .hint_text("filtrar nome")
                    .desired_width(110.0),
            )
            .changed();
    });
    if changed {
        tab.import.filter_dirty = true;
    }
    if tab.import.filter_dirty {
        tab.refilter_natives();
    }
    ui.horizontal(|ui| {
        if ui.small_button("Selecionar os filtrados").clicked() {
            tab.import
                .selected
                .extend(tab.import.filtered.iter().copied());
        }
        if ui.small_button("Limpar seleção").clicked() {
            tab.import.selected.clear();
        }
        widgets::hint(
            ui,
            format!(
                "{} filtrados · {} selecionados",
                tab.import.filtered.len(),
                tab.import.selected.len()
            ),
        );
    });
    let mut center = None;
    egui::ScrollArea::vertical()
        .id_salt("import_rows")
        .max_height(260.0)
        .auto_shrink([false, true])
        .show_rows(ui, ROW, tab.import.filtered.len(), |ui, range| {
            for &i in &tab.import.filtered[range] {
                let n = &tab.import.natives[i];
                ui.horizontal(|ui| {
                    let mut on = tab.import.selected.contains(&i);
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            tab.import.selected.insert(i);
                        } else {
                            tab.import.selected.remove(&i);
                        }
                    }
                    if ui
                        .add(egui::Button::new(RichText::new(&n.name).small()).frame(false))
                        .on_hover_text(format!(
                            "{}\n{:.1}, {:.1}, {:.1} m",
                            n.class,
                            n.transform.position.x / 100.0,
                            n.transform.position.y / 100.0,
                            n.transform.position.z / 100.0
                        ))
                        .clicked()
                    {
                        center = Some([n.transform.position.x, n.transform.position.y]);
                    }
                });
            }
        });
    if let Some(c) = center {
        tab.view.center = c;
        tab.view.zoom = tab.view.zoom.max(0.05);
    }

    ui.separator();
    ui.label(RichText::new("Converter a seleção").color(theme::GOLD));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("import_convert")
            .selected_text(tab.import.convert.label())
            .show_ui(ui, |ui| {
                for to in [
                    ConvertTo::Prop,
                    ConvertTo::Door,
                    ConvertTo::Chest,
                    ConvertTo::Waypoint,
                    ConvertTo::Teleport,
                    ConvertTo::Rule(NativeRuleAction::Hide),
                    ConvertTo::Rule(NativeRuleAction::Passable),
                    ConvertTo::Rule(NativeRuleAction::Keep),
                ] {
                    ui.selectable_value(&mut tab.import.convert, to, to.label());
                }
            });
    });
    if matches!(tab.import.convert, ConvertTo::Rule(_)) {
        ui.horizontal(|ui| {
            ui.label("Raio da regra");
            let mut m = tab.import.options.rule_radius / 100.0;
            if ui
                .add(
                    DragValue::new(&mut m)
                        .range(0.0..=2000.0)
                        .speed(0.1)
                        .suffix(" m"),
                )
                .on_hover_text("Pequeno = só aquele objeto. 0 = a classe no mapa todo.")
                .changed()
            {
                tab.import.options.rule_radius = m * 100.0;
            }
        });
    } else {
        ui.checkbox(
            &mut tab.import.options.hide_original,
            "esconder o original do jogo (cria uma regra nativa)",
        );
    }
    let n = tab.import.selected.len();
    if ui
        .add_enabled(
            n > 0,
            egui::Button::new(format!("Converter {n} selecionados")),
        )
        .clicked()
    {
        convert_selected(tab);
    }
}

fn convert_selected(tab: &mut MapTab) {
    let Some(d) = &mut tab.data else { return };
    let picks: Vec<usize> = tab.import.selected.iter().copied().collect();
    let mut taken = d.taken();
    let created = import::convert(
        &mut d.doc.map,
        &tab.import.natives,
        &picks,
        tab.import.convert,
        tab.import.options,
        &mut taken,
    );
    let n = created.len();
    tab.selection = created.into_iter().collect();
    tab.other_pick = None;
    tab.import.selected.clear();
    tab.commit(&format!("converter {n} importados"), None);
    tab.message = Some((false, format!("{n} entradas criadas a partir do jogo.")));
}

/// Passa a usar a imagem `path` como fundo (mantém a calibração se for a mesma imagem).
fn use_background(tab: &mut MapTab, path: std::path::PathBuf) {
    let keep = tab
        .prefs
        .background
        .as_ref()
        .filter(|b| b.path == path)
        .cloned();
    tab.prefs.background = Some(keep.unwrap_or_else(|| Background::new(path.clone())));
    tab.load_background(path);
    tab.save_prefs();
}

pub(super) fn background(tab: &mut MapTab, ui: &mut egui::Ui) {
    widgets::hint(
        ui,
        "Uma imagem (PNG ou JPG) desta máquina como fundo do canvas, para se orientar. Ela não \
         vai para o mapa nem para o servidor: o caminho e a calibração ficam nas preferências \
         locais do painel. Digite o caminho ou arraste o arquivo para a janela.",
    );
    // Arquivo arrastado para a janela com esta aba aberta.
    let dropped = ui
        .ctx()
        .input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    if let Some(path) = dropped {
        tab.bg.path_input = path.display().to_string();
        use_background(tab, path);
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut tab.bg.path_input)
                .hint_text("C:\\caminho\\mapa.png")
                .desired_width(200.0),
        );
        if ui.button("Carregar").clicked() {
            let path = std::path::PathBuf::from(tab.bg.path_input.trim());
            use_background(tab, path);
        }
        if tab.prefs.background.is_some() && ui.button("Remover").clicked() {
            tab.prefs.background = None;
            tab.bg = super::BackgroundState::default();
            tab.save_prefs();
        }
    });
    if tab.bg.loading.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Lendo a imagem...");
        });
    }
    if let Some(e) = &tab.bg.error {
        ui.colored_label(theme::CURSE, e);
    }
    let players = tab.players();
    let Some(bg) = &mut tab.prefs.background else {
        return;
    };
    let mut changed = false;
    if tab.bg.texture.is_some() {
        widgets::hint(
            ui,
            format!("{:.0} × {:.0} px", tab.bg.size[0], tab.bg.size[1]),
        );
    }
    ui.horizontal(|ui| {
        changed |= ui.checkbox(&mut bg.visible, "mostrar").changed();
        ui.label("opacidade");
        changed |= ui
            .add(egui::Slider::new(&mut bg.opacity, 0.05..=1.0).show_value(false))
            .changed();
    });
    ui.separator();
    ui.label(RichText::new("Calibração").color(theme::GOLD));
    match bg.calibration.and_then(|c| c.transform()) {
        Some(t) => widgets::hint(
            ui,
            format!("Calibrada: {:.1} cm do mundo por pixel.", t.cm_per_pixel()),
        ),
        None => widgets::hint(
            ui,
            "Sem calibração: 1 pixel = 1 m, com o canto de cima à esquerda na origem.",
        ),
    }
    match &mut tab.bg.wizard {
        None => {
            ui.horizontal(|ui| {
                if ui.button("Calibrar com dois pontos").clicked() {
                    tab.bg.wizard = Some(Wizard {
                        mirror: bg.calibration.is_some_and(|c| c.mirror),
                        ..Wizard::default()
                    });
                }
                if bg.calibration.is_some() && ui.button("Tirar a calibração").clicked() {
                    bg.calibration = None;
                    changed = true;
                }
            });
        }
        Some(w) => {
            widgets::hint(
                ui,
                "Para cada ponto: marque um lugar fácil de reconhecer na imagem e diga a \
                 coordenada dele no mundo (a posição de um jogador parado lá ajuda).",
            );
            for i in 0..2 {
                ui.label(RichText::new(format!("Ponto {}", i + 1)).strong());
                ui.horizontal(|ui| {
                    let label = if w.picking == Some(i) {
                        "clique na imagem...".to_owned()
                    } else {
                        match w.image[i] {
                            Some(p) => format!("marcado ({:.0}, {:.0} px)", p[0], p[1]),
                            None => "marcar na imagem".to_owned(),
                        }
                    };
                    if ui.button(label).clicked() {
                        w.picking = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("no mundo");
                    for (axis, v) in ["x", "y"].into_iter().zip(w.world_m[i].iter_mut()) {
                        ui.add(
                            DragValue::new(v)
                                .speed(0.5)
                                .max_decimals(2)
                                .prefix(format!("{axis} "))
                                .suffix(" m"),
                        );
                    }
                    ui.add_enabled_ui(!players.is_empty(), |ui| {
                        ui.menu_button("📍 ▾", |ui| {
                            for (_, nick, pos, _) in &players {
                                if ui.button(nick).clicked() {
                                    w.world_m[i] = [pos[0] / 100.0, pos[1] / 100.0];
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Posição de um jogador");
                    });
                });
            }
            ui.checkbox(&mut w.mirror, "imagem espelhada (Y para cima)");
            let mut done = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                let ready = w.image.iter().all(Option::is_some);
                if ui
                    .add_enabled(ready, egui::Button::new("Aplicar"))
                    .clicked()
                    && let [Some(a), Some(b)] = w.image
                {
                    let calibration = Calibration {
                        image: [a, b],
                        world: [
                            [w.world_m[0][0] * 100.0, w.world_m[0][1] * 100.0],
                            [w.world_m[1][0] * 100.0, w.world_m[1][1] * 100.0],
                        ],
                        mirror: w.mirror,
                    };
                    if calibration.transform().is_some() {
                        bg.calibration = Some(calibration);
                        changed = true;
                        done = true;
                    } else {
                        tab.bg.error = Some(
                            "Os dois pontos precisam ser diferentes na imagem e no mundo.".into(),
                        );
                    }
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
            if done || cancel {
                tab.bg.wizard = None;
            }
        }
    }
    if changed {
        tab.save_prefs();
    }
}
