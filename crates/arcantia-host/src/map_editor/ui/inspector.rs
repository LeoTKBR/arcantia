//! Inspetor: todos os campos de cada tipo de entrada (`arcantia_server::map::model`).

use arcantia_protocol::{NativeRuleAction, PlayerId, PvpMode};
use arcantia_server::content::{LootDef, SpawnDef};
use arcantia_server::map::{
    NativeRuleDef, ObjectDef, ObjectType, PlayerSpawnDef, TeleportDef, WaypointDef, ZoneDef,
    ZoneShape,
};
use arcantia_ui::{theme, widgets};
use eframe::egui::{self, DragValue, RichText};

use super::{Data, MapTab, imported_classes, lookup, merge_key};
use crate::map_editor::archetypes::{self, Group};
use crate::map_editor::doc::{self, Category, Kind, Ref};

/// Jogador ao vivo para os botões "posição do jogador": id, apelido, posição, giro.
type Player = (PlayerId, String, [f32; 3], f32);

/// O que mudou no formulário neste quadro.
#[derive(Default)]
struct Form {
    changed: Option<&'static str>,
}

impl Form {
    fn mark(&mut self, changed: bool, field: &'static str) {
        if changed {
            self.changed = Some(field);
        }
    }
}

/// Ações dos botões do inspetor (aplicadas depois, fora do empréstimo do documento).
enum Action {
    Delete,
    Duplicate,
    Frame,
    CopyToEditor(Ref),
}

pub(super) fn show(tab: &mut MapTab, ui: &mut egui::Ui) {
    let players = tab.players();
    let mut imported = imported_classes(&tab.import.natives);
    imported.truncate(300);
    let mut action = None;
    let mut commit: Option<(String, Option<u64>)> = None;

    if tab.selection.is_empty() {
        match (tab.other_pick, &tab.data) {
            (Some(r), Some(d)) => read_only(ui, d, r, &mut action),
            _ => empty_hint(ui),
        }
    } else if tab.selection.len() > 1 {
        let selection = tab.selection.clone();
        if let Some(d) = &mut tab.data
            && let Some(changed) = multi(ui, d, &selection, &players, &mut action)
        {
            commit = Some((changed, None));
        }
    } else if let Some(&r) = tab.selection.first()
        && let Some(d) = &mut tab.data
    {
        let category = Category::of(&d.doc.map, r);
        ui.horizontal(|ui| {
            let color = category.map_or(theme::MIST, super::canvas::color);
            ui.label(
                RichText::new(category.map_or("?", Category::label))
                    .strong()
                    .color(color),
            );
            ui.label(RichText::new(doc::title(&d.doc.map, r)).color(theme::PARCHMENT));
        });
        ui.horizontal(|ui| {
            if ui.small_button("Centralizar (F)").clicked() {
                action = Some(Action::Frame);
            }
            if ui.small_button("Duplicar (Ctrl+D)").clicked() {
                action = Some(Action::Duplicate);
            }
            if ui
                .small_button(RichText::new("Apagar (Del)").color(theme::CURSE))
                .clicked()
            {
                action = Some(Action::Delete);
            }
        });
        ui.separator();
        let mut form = Form::default();
        let Data {
            doc,
            items,
            entities,
            ..
        } = d;
        let map = &mut doc.map;
        let i = r.index;
        match r.kind {
            Kind::Object => {
                if let Some(o) = map.object.get_mut(i) {
                    object(ui, o, items, &imported, &players, &mut form);
                }
            }
            Kind::Teleport => {
                if let Some(t) = map.teleport.get_mut(i) {
                    teleport(ui, t, &imported, &players, &mut form);
                }
            }
            Kind::Waypoint => {
                if let Some(w) = map.waypoint.get_mut(i) {
                    waypoint(ui, w, &imported, &players, &mut form);
                }
            }
            Kind::Zone => {
                if let Some(z) = map.zone.get_mut(i) {
                    zone(ui, z, &players, &mut form);
                }
            }
            Kind::Spawn => {
                if let Some(s) = map.spawn.get_mut(i) {
                    spawn(ui, s, entities, &players, &mut form);
                }
            }
            Kind::Native => {
                if let Some(n) = map.native.get_mut(i) {
                    native(ui, n, &imported, &players, &mut form);
                }
            }
            Kind::PlayerSpawn => {
                let mut made_default = false;
                if let Some(p) = map.player_spawn.get_mut(i) {
                    let was = p.default;
                    player_spawn(ui, p, &players, &mut form);
                    made_default = !was && p.default;
                }
                // Só um ponto padrão: marcar este desmarca os outros.
                if made_default {
                    for (j, other) in map.player_spawn.iter_mut().enumerate() {
                        if j != i {
                            other.default = false;
                        }
                    }
                }
            }
        }
        if let Some(field) = form.changed {
            commit = Some((format!("editar {field}"), Some(merge_key(&(r, field)))));
        }
    }

    if let Some((label, merge)) = commit {
        tab.commit(&label, merge);
    }
    match action {
        Some(Action::Delete) => tab.delete_selection(),
        Some(Action::Duplicate) => tab.duplicate_selection(),
        Some(Action::Frame) => {
            let size = ui.ctx().content_rect().size();
            tab.frame(false, [size.x * 0.6, size.y * 0.6]);
        }
        Some(Action::CopyToEditor(r)) => copy_to_editor(tab, r),
        None => {}
    }
}

fn empty_hint(ui: &mut egui::Ui) {
    widgets::hint(ui, "Nada selecionado.");
    ui.add_space(4.0);
    ui.label(RichText::new("Atalhos").color(theme::GOLD));
    for (keys, what) in [
        ("Clique / caixa", "selecionar (Shift soma, Ctrl alterna)"),
        ("Arrastar", "mover (com encaixe, se ligado)"),
        ("Botão do meio / Espaço+arrastar", "mover a vista"),
        ("Roda", "zoom no cursor"),
        ("Clique direito", "criar, colar, teleportar jogador"),
        ("Del", "apagar"),
        ("Ctrl+C / Ctrl+V", "copiar / colar no cursor"),
        ("Ctrl+D", "duplicar"),
        ("Ctrl+Z / Ctrl+Y", "desfazer / refazer (Ctrl+Shift+Z)"),
        ("Setas", "mover a seleção (Shift ×10)"),
        ("Ctrl+S", "salvar"),
        ("Ctrl+A", "selecionar tudo o que está visível"),
        ("V / M", "selecionar / medir"),
        ("G", "liga/desliga o encaixe"),
        ("F / Home", "enquadrar a seleção / tudo"),
        ("Esc", "cancelar / limpar a seleção"),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(keys).monospace().color(theme::PARCHMENT));
            widgets::hint(ui, what);
        });
    }
}

/// Entrada de outra camada: mostra como está no arquivo, sem editar.
fn read_only(ui: &mut egui::Ui, d: &Data, r: Ref, action: &mut Option<Action>) {
    let Some(entry) = doc::get(&d.other, r) else {
        empty_hint(ui);
        return;
    };
    ui.label(
        RichText::new(format!(
            "{} (camada só de leitura)",
            entry.category().label()
        ))
        .strong()
        .color(theme::MIST),
    );
    if let Some(path) = d.other_source(r) {
        widgets::hint(ui, format!("Arquivo: {}", path.display()));
    }
    widgets::hint(
        ui,
        "Esta entrada vem de outro arquivo da pasta do mapa, escrito à mão. Edite o arquivo, ou \
         traga uma cópia para o editor.",
    );
    let mut single = arcantia_server::map::MapFile::default();
    entry.push_into(&mut single);
    let text = toml::to_string_pretty(&single).unwrap_or_default();
    ui.add(
        egui::TextEdit::multiline(&mut text.as_str())
            .code_editor()
            .desired_width(f32::INFINITY),
    );
    if ui.button("Trazer uma cópia para o editor").clicked() {
        *action = Some(Action::CopyToEditor(r));
    }
}

fn copy_to_editor(tab: &mut MapTab, r: Ref) {
    let Some(d) = &mut tab.data else { return };
    let Some(mut entry) = doc::get(&d.other, r) else {
        return;
    };
    let mut taken = d.taken();
    if let Some(id) = entry.id().map(str::to_owned) {
        entry.set_id(taken.fresh(entry.kind(), &id));
    }
    let new = entry.push_into(&mut d.doc.map);
    tab.selection = [new].into();
    tab.other_pick = None;
    tab.commit("copiar de outra camada", None);
}

/// Várias entradas: altura para todas, apagar, duplicar.
fn multi(
    ui: &mut egui::Ui,
    d: &mut Data,
    selection: &std::collections::BTreeSet<Ref>,
    players: &[Player],
    action: &mut Option<Action>,
) -> Option<String> {
    ui.label(
        RichText::new(format!("{} entradas selecionadas", selection.len()))
            .strong()
            .color(theme::GOLD),
    );
    let mut counts = std::collections::BTreeMap::new();
    for &r in selection {
        if let Some(c) = Category::of(&d.doc.map, r) {
            *counts.entry(c).or_insert(0usize) += 1;
        }
    }
    for (c, n) in counts {
        widgets::hint(ui, format!("{n} × {}", c.label()));
    }
    ui.horizontal(|ui| {
        if ui.button("Enquadrar").clicked() {
            *action = Some(Action::Frame);
        }
        if ui.button("Duplicar").clicked() {
            *action = Some(Action::Duplicate);
        }
        if ui
            .button(RichText::new("Apagar").color(theme::CURSE))
            .clicked()
        {
            *action = Some(Action::Delete);
        }
    });
    ui.separator();
    let first_z = selection
        .iter()
        .find_map(|&r| doc::position(&d.doc.map, r))
        .map_or(0.0, |p| p[2]);
    let mut z_m = first_z / 100.0;
    let mut set_z = None;
    ui.horizontal(|ui| {
        ui.label("Altura (Z) de todas");
        if ui
            .add(
                DragValue::new(&mut z_m)
                    .speed(0.1)
                    .max_decimals(2)
                    .suffix(" m"),
            )
            .changed()
        {
            set_z = Some(z_m * 100.0);
        }
        ui.menu_button("Z do jogador ▾", |ui| {
            if players.is_empty() {
                widgets::hint(ui, "Nenhum jogador online.");
            }
            for (_, nick, pos, _) in players {
                if ui.button(nick).clicked() {
                    set_z = Some(pos[2]);
                    ui.close();
                }
            }
        });
    });
    let z = set_z?;
    for &r in selection {
        if let Some(mut p) = doc::position(&d.doc.map, r) {
            p[2] = z;
            doc::set_position(&mut d.doc.map, r, p);
        }
    }
    Some("altura".into())
}

// ---------------------------------------------------------------------------------------------
// Campos
// ---------------------------------------------------------------------------------------------

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([10.0, 6.0])
        .show(ui, add);
}

fn text(ui: &mut egui::Ui, value: &mut String, hint: &str) -> bool {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(220.0),
    )
    .changed()
}

/// Comprimento em cm editado em metros.
fn meters(ui: &mut egui::Ui, cm: &mut f32, min_m: f32) -> bool {
    let mut m = *cm / 100.0;
    let changed = ui
        .add(
            DragValue::new(&mut m)
                .speed(0.1)
                .range(min_m..=100_000.0)
                .max_decimals(2)
                .suffix(" m"),
        )
        .changed();
    if changed {
        *cm = m * 100.0;
    }
    changed
}

/// Posição em cm editada em metros, com "posição do jogador" e "Z do jogador".
fn position(ui: &mut egui::Ui, p: &mut [f32; 3], players: &[Player]) -> bool {
    place(ui, p, None, players, "📍 posição do jogador ▾")
}

/// Posição em cm editada em metros, com o botão `button` (põe a posição do jogador escolhido e,
/// com `yaw`, também o giro dele) e "Z do jogador".
fn place(
    ui: &mut egui::Ui,
    p: &mut [f32; 3],
    mut yaw: Option<&mut f32>,
    players: &[Player],
    button: &str,
) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            for (axis, v) in ["x", "y", "z"].into_iter().zip(p.iter_mut()) {
                let mut m = *v / 100.0;
                if ui
                    .add(
                        DragValue::new(&mut m)
                            .speed(0.1)
                            .max_decimals(2)
                            .prefix(format!("{axis} "))
                            .suffix(" m"),
                    )
                    .changed()
                {
                    *v = m * 100.0;
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!players.is_empty(), |ui| {
                ui.menu_button(button, |ui| {
                    for (_, nick, pos, player_yaw) in players {
                        if ui.button(nick).clicked() {
                            *p = *pos;
                            if let Some(yaw) = yaw.as_deref_mut() {
                                *yaw = doc::normalize_yaw(*player_yaw);
                            }
                            changed = true;
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text("Nenhum jogador online.");
                ui.menu_button("Z do jogador ▾", |ui| {
                    for (_, nick, pos, _) in players {
                        if ui.button(nick).clicked() {
                            p[2] = pos[2];
                            changed = true;
                            ui.close();
                        }
                    }
                });
            });
        });
    });
    changed
}

fn degrees(ui: &mut egui::Ui, v: &mut f32) -> bool {
    ui.add(
        DragValue::new(v)
            .speed(1.0)
            .range(-360.0..=360.0)
            .max_decimals(1)
            .suffix("°"),
    )
    .changed()
}

/// Classe do jogo com sugestões (lista curada + classes da importação).
fn archetype(
    ui: &mut egui::Ui,
    value: &mut String,
    category: Category,
    imported: &[String],
    pattern: bool,
) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let hint = if pattern {
                "BP_Door* ou classe exata"
            } else {
                "BP_..._C"
            };
            changed |= text(ui, value, hint);
            ui.menu_button("▾", |ui| {
                ui.set_max_height(420.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut group: Option<Group> = None;
                    for s in archetypes::for_category(category) {
                        if group != Some(s.group) {
                            group = Some(s.group);
                            ui.label(RichText::new(s.group.label()).color(theme::GOLD));
                        }
                        if ui.button(format!("{} — {}", s.label, s.name)).clicked() {
                            *value = s.name.clone();
                            changed = true;
                            ui.close();
                        }
                    }
                    if !imported.is_empty() {
                        ui.label(RichText::new("Vistas na importação").color(theme::GOLD));
                        for class in imported {
                            if ui.button(class).clicked() {
                                *value = class.clone();
                                changed = true;
                                ui.close();
                            }
                        }
                    }
                });
            });
        });
        if let Some(label) = archetypes::describe(value) {
            widgets::hint(ui, label);
        }
    });
    changed
}

fn optional_archetype(
    ui: &mut egui::Ui,
    value: &mut Option<String>,
    category: Category,
    imported: &[String],
) -> bool {
    let mut on = value.is_some();
    let mut changed = false;
    ui.vertical(|ui| {
        if ui
            .checkbox(&mut on, "marcar com um objeto do jogo")
            .changed()
        {
            *value = on.then(|| {
                archetypes::for_category(category)
                    .first()
                    .map(|s| s.name.clone())
                    .unwrap_or_default()
            });
            changed = true;
        }
        if let Some(v) = value {
            changed |= archetype(ui, v, category, imported, false);
        }
    });
    changed
}

/// Lista suspensa de ids do conteúdo (itens, criaturas/NPCs).
fn content_combo(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    value: &mut String,
    list: &[(String, String)],
) -> bool {
    let mut changed = false;
    let shown = lookup(list, value).map_or_else(
        || {
            if value.is_empty() {
                "(escolha)".to_owned()
            } else {
                format!("{value} (não existe no conteúdo)")
            }
        },
        str::to_owned,
    );
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(230.0)
        .height(320.0)
        .show_ui(ui, |ui| {
            if list.is_empty() {
                widgets::hint(ui, "O conteúdo não foi carregado.");
            }
            for (key, label) in list {
                if ui.selectable_label(value == key, label).clicked() {
                    *value = key.clone();
                    changed = true;
                }
            }
        });
    changed
}

// ---------------------------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------------------------

fn object(
    ui: &mut egui::Ui,
    o: &mut ObjectDef,
    items: &[(String, String)],
    imported: &[String],
    players: &[Player],
    f: &mut Form,
) {
    let category = match o.kind {
        ObjectType::Prop => Category::Prop,
        ObjectType::Door => Category::Door,
        ObjectType::Chest => Category::Chest,
        ObjectType::Label => Category::Label,
    };
    grid(ui, "map_object", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut o.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Tipo");
        let mut kind = o.kind;
        egui::ComboBox::from_id_salt("object_kind")
            .selected_text(kind.label())
            .show_ui(ui, |ui| {
                for k in ObjectType::ALL {
                    ui.selectable_value(&mut kind, k, k.label());
                }
            });
        if kind != o.kind {
            o.kind = kind;
            if o.archetype.is_empty() {
                let category = match kind {
                    ObjectType::Door => Category::Door,
                    ObjectType::Chest => Category::Chest,
                    _ => Category::Prop,
                };
                o.archetype = archetypes::default_for(category)
                    .unwrap_or_default()
                    .to_owned();
            }
            f.mark(true, "tipo");
        }
        ui.end_row();
        ui.label("Nome");
        f.mark(
            text(ui, &mut o.name, "dica de interação (opcional)"),
            "nome",
        );
        ui.end_row();
        ui.label("Archetype");
        f.mark(
            archetype(ui, &mut o.archetype, category, imported, false),
            "archetype",
        );
        ui.end_row();
        ui.label("Posição");
        f.mark(position(ui, &mut o.position, players), "posição");
        ui.end_row();
        ui.label("Rotação");
        ui.horizontal(|ui| {
            for (name, v) in ["pitch", "yaw", "roll"]
                .into_iter()
                .zip(o.rotation.iter_mut())
            {
                let changed = ui
                    .add(
                        DragValue::new(v)
                            .speed(1.0)
                            .range(-360.0..=360.0)
                            .max_decimals(1)
                            .prefix(format!("{name} "))
                            .suffix("°"),
                    )
                    .changed();
                f.mark(changed, "rotação");
            }
        });
        ui.end_row();
        ui.label("Escala");
        ui.horizontal(|ui| {
            for v in o.scale.iter_mut() {
                let changed = ui
                    .add(
                        DragValue::new(v)
                            .speed(0.01)
                            .range(0.01..=100.0)
                            .max_decimals(3),
                    )
                    .changed();
                f.mark(changed, "escala");
            }
        });
        ui.end_row();
        ui.label("Colisão");
        f.mark(
            ui.checkbox(&mut o.collision, "bloqueia a passagem")
                .changed(),
            "colisão",
        );
        ui.end_row();
        ui.label("Ativo");
        f.mark(ui.checkbox(&mut o.enabled, "").changed(), "ativo");
        ui.end_row();
        ui.label("Marcadores");
        f.mark(tags(ui, &mut o.tags), "marcadores");
        ui.end_row();
    });

    match o.kind {
        ObjectType::Door => {
            ui.separator();
            ui.label(RichText::new("Porta").color(theme::GOLD));
            grid(ui, "map_door", |ui| {
                ui.label("Começa aberta");
                f.mark(ui.checkbox(&mut o.door.open, "").changed(), "porta");
                ui.end_row();
                ui.label("Trancada");
                f.mark(ui.checkbox(&mut o.door.locked, "").changed(), "porta");
                ui.end_row();
                ui.label("Item-chave");
                let mut key = o.door.key_item.clone().unwrap_or_default();
                let mut none = o.door.key_item.is_none();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut none, "nenhum").changed() {
                        o.door.key_item = if none {
                            None
                        } else {
                            Some(items.first().map(|i| i.0.clone()).unwrap_or_default())
                        };
                        f.mark(true, "chave");
                    }
                    if !none && content_combo(ui, "door_key", &mut key, items) {
                        o.door.key_item = Some(key);
                        f.mark(true, "chave");
                    }
                });
                ui.end_row();
                ui.label("Nível mínimo");
                f.mark(
                    ui.add(DragValue::new(&mut o.door.level_required).range(0..=1000))
                        .changed(),
                    "porta",
                );
                ui.end_row();
                ui.label("Fecha sozinha após");
                f.mark(
                    ui.add(
                        DragValue::new(&mut o.door.auto_close_secs)
                            .range(0..=86_400)
                            .suffix(" s"),
                    )
                    .on_hover_text("0 = fica aberta")
                    .changed(),
                    "porta",
                );
                ui.end_row();
            });
        }
        ObjectType::Chest => {
            ui.separator();
            ui.label(RichText::new("Baú").color(theme::GOLD));
            f.mark(loot(ui, &mut o.chest.loot, items), "saque");
            grid(ui, "map_chest", |ui| {
                ui.label("Ouro");
                ui.horizontal(|ui| {
                    let a = ui
                        .add(
                            DragValue::new(&mut o.chest.gold.min)
                                .range(0..=1_000_000)
                                .prefix("de "),
                        )
                        .changed();
                    let b = ui
                        .add(
                            DragValue::new(&mut o.chest.gold.max)
                                .range(0..=1_000_000)
                                .prefix("até "),
                        )
                        .changed();
                    f.mark(a || b, "ouro");
                });
                ui.end_row();
                ui.label("Enche de novo após");
                f.mark(
                    ui.add(
                        DragValue::new(&mut o.chest.respawn_secs)
                            .range(0..=604_800)
                            .suffix(" s"),
                    )
                    .changed(),
                    "baú",
                );
                ui.end_row();
                ui.label("Compartilhado");
                f.mark(
                    ui.checkbox(&mut o.chest.shared, "o primeiro leva tudo")
                        .on_hover_text("Desligado: cada jogador saqueia uma vez por renascimento.")
                        .changed(),
                    "baú",
                );
                ui.end_row();
                ui.label("Nível mínimo");
                f.mark(
                    ui.add(DragValue::new(&mut o.chest.level_required).range(0..=1000))
                        .changed(),
                    "baú",
                );
                ui.end_row();
            });
        }
        ObjectType::Label => {
            ui.separator();
            ui.label(RichText::new("Texto").color(theme::GOLD));
            grid(ui, "map_label", |ui| {
                ui.label("Texto");
                f.mark(
                    text(ui, &mut o.label.text, "o que aparece no mundo"),
                    "texto",
                );
                ui.end_row();
                ui.label("Cor");
                f.mark(
                    ui.color_edit_button_srgba_unmultiplied(&mut o.label.color)
                        .changed(),
                    "cor",
                );
                ui.end_row();
            });
        }
        ObjectType::Prop => {}
    }
}

/// Marcadores livres: um chip por marcador e um campo para acrescentar.
fn tags(ui: &mut egui::Ui, tags: &mut Vec<String>) -> bool {
    let mut changed = false;
    let id = ui.scope_id().with("new_tag");
    let mut new: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            let mut remove = None;
            for (i, tag) in tags.iter().enumerate() {
                if ui.small_button(format!("{tag} ✕")).clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                tags.remove(i);
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut new)
                    .hint_text("novo marcador")
                    .desired_width(140.0),
            );
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("+").clicked() || enter) && !new.trim().is_empty() {
                tags.push(new.trim().to_owned());
                new.clear();
                changed = true;
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(id, new));
    changed
}

/// Tabela de saque (`LootDef`): item, quantidade e chance.
fn loot(ui: &mut egui::Ui, loot: &mut Vec<LootDef>, items: &[(String, String)]) -> bool {
    let mut changed = false;
    let mut remove = None;
    egui::Grid::new("map_loot")
        .num_columns(4)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Item").small());
            ui.label(RichText::new("Qtd.").small());
            ui.label(RichText::new("Chance").small());
            ui.label("");
            ui.end_row();
            for (i, l) in loot.iter_mut().enumerate() {
                changed |= content_combo(ui, ("loot", i), &mut l.item, items);
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(DragValue::new(&mut l.min).range(0..=10_000))
                        .changed();
                    ui.label("–");
                    changed |= ui
                        .add(DragValue::new(&mut l.max).range(0..=10_000))
                        .changed();
                });
                let mut pct = l.chance * 100.0;
                if ui
                    .add(
                        DragValue::new(&mut pct)
                            .range(0.0..=100.0)
                            .speed(0.5)
                            .max_decimals(1)
                            .suffix("%"),
                    )
                    .changed()
                {
                    l.chance = (pct / 100.0).clamp(0.0, 1.0);
                    changed = true;
                }
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        loot.remove(i);
        changed = true;
    }
    if ui.button("+ item no saque").clicked() {
        loot.push(LootDef {
            item: items.first().map(|i| i.0.clone()).unwrap_or_default(),
            chance: 1.0,
            min: 1,
            max: 1,
        });
        changed = true;
    }
    changed
}

/// Título de um grupo do inspetor (Origem, Alcance, Destino...) com uma linha de explicação.
fn section(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).strong().color(theme::GOLD));
    if !hint.is_empty() {
        widgets::hint(ui, hint);
    }
}

fn teleport(
    ui: &mut egui::Ui,
    t: &mut TeleportDef,
    imported: &[String],
    players: &[Player],
    f: &mut Form,
) {
    grid(ui, "map_teleport", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut t.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Nome");
        f.mark(text(ui, &mut t.name, "opcional"), "nome");
        ui.end_row();
    });
    section(
        ui,
        "Origem",
        "De onde o teleporte é: o centro da área de entrada.",
    );
    grid(ui, "map_teleport_origin", |ui| {
        ui.label("Centro");
        f.mark(
            place(
                ui,
                &mut t.position,
                None,
                players,
                "📍 origem = posição do jogador ▾",
            ),
            "origem",
        );
        ui.end_row();
    });
    section(
        ui,
        "Alcance",
        "Quem entra nesta distância da origem (esfera) é levado ao destino.",
    );
    grid(ui, "map_teleport_reach", |ui| {
        ui.label("Raio da entrada");
        f.mark(meters(ui, &mut t.radius, 0.1), "raio");
        ui.end_row();
    });
    section(
        ui,
        "Destino",
        "Para onde o jogador é levado e para onde olha ao chegar (fora do raio da origem).",
    );
    grid(ui, "map_teleport_destination", |ui| {
        ui.label("Posição");
        f.mark(
            place(
                ui,
                &mut t.destination,
                Some(&mut t.destination_yaw),
                players,
                "📍 destino = posição do jogador ▾",
            ),
            "destino",
        );
        ui.end_row();
        ui.label("Giro na chegada");
        f.mark(degrees(ui, &mut t.destination_yaw), "giro no destino");
        ui.end_row();
    });
    section(ui, "Regras", "");
    grid(ui, "map_teleport_rules", |ui| {
        ui.label("Nível mínimo");
        f.mark(
            ui.add(DragValue::new(&mut t.level_required).range(0..=1000))
                .changed(),
            "nível",
        );
        ui.end_row();
        ui.label("Espera entre usos");
        f.mark(
            ui.add(
                DragValue::new(&mut t.cooldown_secs)
                    .range(0..=3600)
                    .suffix(" s"),
            )
            .changed(),
            "espera",
        );
        ui.end_row();
        ui.label("Marcador");
        f.mark(
            optional_archetype(ui, &mut t.archetype, Category::Teleport, imported),
            "archetype",
        );
        ui.end_row();
        ui.label("Ativo");
        f.mark(ui.checkbox(&mut t.enabled, "").changed(), "ativo");
        ui.end_row();
    });
    widgets::hint(
        ui,
        "No mapa: o círculo é o alcance; arraste o losango do destino; a bolinha perto dele gira \
         a chegada.",
    );
}

fn waypoint(
    ui: &mut egui::Ui,
    w: &mut WaypointDef,
    imported: &[String],
    players: &[Player],
    f: &mut Form,
) {
    grid(ui, "map_waypoint", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut w.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Nome");
        f.mark(text(ui, &mut w.name, "aparece na lista de viagem"), "nome");
        ui.end_row();
    });
    section(
        ui,
        "Origem",
        "O marcador do ponto: o que o jogador encontra e descobre.",
    );
    grid(ui, "map_waypoint_origin", |ui| {
        ui.label("Marcador");
        f.mark(
            place(
                ui,
                &mut w.position,
                Some(&mut w.yaw),
                players,
                "📍 origem = posição do jogador ▾",
            ),
            "origem",
        );
        ui.end_row();
        ui.label("Giro do marcador");
        f.mark(degrees(ui, &mut w.yaw), "giro");
        ui.end_row();
        ui.label("Objeto do jogo");
        f.mark(
            optional_archetype(ui, &mut w.archetype, Category::Waypoint, imported),
            "archetype",
        );
        ui.end_row();
    });
    section(
        ui,
        "Alcance",
        "Chegar a esta distância do marcador (no plano) descobre o ponto. A viagem sai de \
         qualquer lugar, pelo menu de viagem, para pontos já descobertos.",
    );
    grid(ui, "map_waypoint_reach", |ui| {
        ui.label("Raio de descoberta");
        f.mark(meters(ui, &mut w.discover_radius, 0.1), "raio");
        ui.end_row();
        ui.label("Liberado para todos");
        f.mark(
            ui.checkbox(&mut w.unlocked, "já vem descoberto").changed(),
            "liberado",
        );
        ui.end_row();
    });
    section(
        ui,
        "Destino",
        "Onde o jogador chega ao viajar para este ponto.",
    );
    grid(ui, "map_waypoint_destination", |ui| {
        ui.label("Chegada");
        ui.vertical(|ui| {
            let mut own = w.arrival.is_some();
            if ui
                .checkbox(&mut own, "destino próprio (senão, chega no marcador)")
                .changed()
            {
                // Ligar começa no marcador; desligar volta a chegar nele, com o giro dele.
                w.arrival = own.then_some(w.position);
                w.arrival_yaw = own.then_some(w.yaw);
                f.mark(true, "destino");
            }
            let (mut arrival, mut yaw) = w.arrival_point();
            if place(
                ui,
                &mut arrival,
                Some(&mut yaw),
                players,
                "📍 destino = posição do jogador ▾",
            ) {
                w.arrival = Some(arrival);
                w.arrival_yaw = Some(yaw);
                f.mark(true, "destino");
            }
        });
        ui.end_row();
        if w.arrival.is_some() {
            ui.label("Giro na chegada");
            let mut yaw = w.arrival_point().1;
            if degrees(ui, &mut yaw) {
                w.arrival_yaw = Some(yaw);
                f.mark(true, "giro no destino");
            }
            ui.end_row();
        }
    });
    if w.arrival.is_none() {
        widgets::hint(
            ui,
            "Sem destino próprio: chega no marcador, com o giro dele. Arraste a alça do destino \
             (losango ao lado do marcador) para criar um.",
        );
    }
    grid(ui, "map_waypoint_rules", |ui| {
        ui.label("Ativo");
        f.mark(ui.checkbox(&mut w.enabled, "").changed(), "ativo");
        ui.end_row();
    });
}

fn zone(ui: &mut egui::Ui, z: &mut ZoneDef, players: &[Player], f: &mut Form) {
    grid(ui, "map_zone", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut z.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Nome");
        f.mark(text(ui, &mut z.name, "aparece ao entrar"), "nome");
        ui.end_row();
    });
    section(
        ui,
        "Origem",
        "Onde a zona fica: a forma e o centro da área.",
    );
    grid(ui, "map_zone_origin", |ui| {
        ui.label("Forma");
        ui.horizontal(|ui| {
            let a = ui
                .radio_value(&mut z.shape, ZoneShape::Circle, "círculo")
                .changed();
            let b = ui
                .radio_value(&mut z.shape, ZoneShape::Box, "retângulo")
                .changed();
            f.mark(a || b, "forma");
        });
        ui.end_row();
        ui.label("Centro");
        f.mark(position(ui, &mut z.center, players), "centro");
        ui.end_row();
    });
    section(
        ui,
        "Alcance",
        "Até onde a zona vale, no plano (a altura não conta).",
    );
    grid(ui, "map_zone_reach", |ui| match z.shape {
        ZoneShape::Circle => {
            ui.label("Raio");
            f.mark(meters(ui, &mut z.radius, 0.1), "raio");
            ui.end_row();
        }
        ZoneShape::Box => {
            ui.label("Largura × profundidade");
            ui.horizontal(|ui| {
                let a = meters(ui, &mut z.size[0], 0.1);
                let b = meters(ui, &mut z.size[1], 0.1);
                f.mark(a || b, "tamanho");
            });
            ui.end_row();
            ui.label("Giro");
            f.mark(degrees(ui, &mut z.yaw), "giro");
            ui.end_row();
        }
    });
    section(
        ui,
        "Destino",
        "Opcional: quem é derrotado dentro da zona reaparece aqui.",
    );
    grid(ui, "map_zone_destination", |ui| {
        ui.label("Renascer");
        ui.vertical(|ui| {
            let mut on = z.respawn.is_some();
            if ui
                .checkbox(&mut on, "quem cai dentro reaparece num ponto")
                .changed()
            {
                z.respawn = on.then_some(z.center);
                f.mark(true, "renascer");
            }
            if let Some(r) = &mut z.respawn {
                f.mark(
                    place(ui, r, None, players, "📍 destino = posição do jogador ▾"),
                    "renascer",
                );
            }
        });
        ui.end_row();
    });
    section(ui, "Regras", "");
    grid(ui, "map_zone_rules", |ui| {
        ui.label("Combate");
        let shown = z.pvp.map_or("o do servidor", PvpMode::label);
        egui::ComboBox::from_id_salt("zone_pvp")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                let mut changed = ui
                    .selectable_value(&mut z.pvp, None, "o do servidor")
                    .changed();
                for mode in PvpMode::ALL {
                    changed |= ui
                        .selectable_value(&mut z.pvp, Some(mode), mode.label())
                        .on_hover_text(mode.description())
                        .changed();
                }
                f.mark(changed, "combate");
            });
        ui.end_row();
        ui.label("Área segura");
        f.mark(
            ui.checkbox(&mut z.safe, "ninguém sofre dano").changed(),
            "segura",
        );
        ui.end_row();
        ui.label("Anunciar");
        f.mark(
            ui.checkbox(&mut z.announce, "mostra o nome ao entrar")
                .changed(),
            "anunciar",
        );
        ui.end_row();
        ui.label("Prioridade");
        f.mark(
            ui.add(DragValue::new(&mut z.priority).range(-1000..=1000))
                .on_hover_text("Zonas sobrepostas: vale a de maior prioridade.")
                .changed(),
            "prioridade",
        );
        ui.end_row();
        ui.label("Ativa");
        f.mark(ui.checkbox(&mut z.enabled, "").changed(), "ativa");
        ui.end_row();
    });
}

fn spawn(
    ui: &mut egui::Ui,
    s: &mut SpawnDef,
    entities: &[(String, String)],
    players: &[Player],
    f: &mut Form,
) {
    grid(ui, "map_spawn", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut s.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Criatura/NPC");
        f.mark(
            content_combo(ui, "spawn_entity", &mut s.entity, entities),
            "entidade",
        );
        ui.end_row();
        ui.label("Posição");
        f.mark(position(ui, &mut s.position, players), "posição");
        ui.end_row();
        ui.label("Giro");
        f.mark(degrees(ui, &mut s.yaw), "giro");
        ui.end_row();
        ui.label("Quantidade");
        f.mark(
            ui.add(DragValue::new(&mut s.count).range(1..=100))
                .changed(),
            "quantidade",
        );
        ui.end_row();
        ui.label("Espalhar num raio");
        f.mark(meters(ui, &mut s.radius, 0.0), "raio");
        ui.end_row();
        ui.label("Renascer após");
        ui.horizontal(|ui| {
            let mut own = s.respawn_secs.is_some();
            if ui.checkbox(&mut own, "próprio").changed() {
                s.respawn_secs = own.then_some(60);
                f.mark(true, "renascer");
            }
            if let Some(secs) = &mut s.respawn_secs {
                f.mark(
                    ui.add(DragValue::new(secs).range(1..=604_800).suffix(" s"))
                        .changed(),
                    "renascer",
                );
            } else {
                widgets::hint(ui, "o da criatura");
            }
        });
        ui.end_row();
        ui.label("Ativo");
        f.mark(ui.checkbox(&mut s.enabled, "").changed(), "ativo");
        ui.end_row();
    });
}

fn native(
    ui: &mut egui::Ui,
    n: &mut NativeRuleDef,
    imported: &[String],
    players: &[Player],
    f: &mut Form,
) {
    grid(ui, "map_native", |ui| {
        ui.label("Classe");
        f.mark(
            archetype(ui, &mut n.class, Category::Native, imported, true),
            "classe",
        );
        ui.end_row();
        ui.label("Ação");
        ui.horizontal(|ui| {
            let mut changed = false;
            for (action, label, tip) in [
                (NativeRuleAction::Keep, "manter", "Fica como o jogo deixou."),
                (
                    NativeRuleAction::Hide,
                    "esconder",
                    "Invisível e sem colisão.",
                ),
                (
                    NativeRuleAction::Passable,
                    "atravessável",
                    "Visível, mas não bloqueia a passagem.",
                ),
            ] {
                changed |= ui
                    .radio_value(&mut n.action, action, label)
                    .on_hover_text(tip)
                    .changed();
            }
            f.mark(changed, "ação");
        });
        ui.end_row();
        ui.label("Centro");
        f.mark(position(ui, &mut n.center, players), "centro");
        ui.end_row();
        ui.label("Raio");
        ui.horizontal(|ui| {
            f.mark(meters(ui, &mut n.radius, 0.0), "raio");
            widgets::hint(ui, "0 = o mapa todo");
        });
        ui.end_row();
        ui.label("Anotação");
        f.mark(text(ui, &mut n.note, "só no editor"), "anotação");
        ui.end_row();
    });
    widgets::hint(
        ui,
        "Quando várias regras casam, vale a de menor raio; empate = a última da lista.",
    );
}

fn player_spawn(ui: &mut egui::Ui, p: &mut PlayerSpawnDef, players: &[Player], f: &mut Form) {
    grid(ui, "map_player_spawn", |ui| {
        ui.label("Id");
        f.mark(text(ui, &mut p.id, "a-z, 0-9, _"), "id");
        ui.end_row();
        ui.label("Nome");
        f.mark(text(ui, &mut p.name, "opcional"), "nome");
        ui.end_row();
    });
    section(
        ui,
        "Destino",
        "Onde o personagem aparece (o padrão também é onde reaparece fora de zonas com renascer). \
         Não tem origem nem alcance: ninguém \"entra\" num ponto de nascimento.",
    );
    grid(ui, "map_player_spawn_destination", |ui| {
        ui.label("Posição");
        f.mark(
            place(
                ui,
                &mut p.position,
                Some(&mut p.yaw),
                players,
                "📍 destino = posição do jogador ▾",
            ),
            "posição",
        );
        ui.end_row();
        ui.label("Giro na chegada");
        f.mark(degrees(ui, &mut p.yaw), "giro");
        ui.end_row();
    });
    grid(ui, "map_player_spawn_rules", |ui| {
        ui.label("Padrão");
        f.mark(
            ui.checkbox(&mut p.default, "personagens novos começam aqui")
                .changed(),
            "padrão",
        );
        ui.end_row();
    });
}

impl MapTab {
    /// Para a aba "Ao vivo": põe a posição (e o giro) de um jogador na entrada selecionada.
    pub(super) fn take_player_position(&mut self, pos: [f32; 3], yaw: f32, only_z: bool) {
        let Some(d) = &mut self.data else { return };
        for &r in &self.selection {
            if let Some(mut p) = doc::position(&d.doc.map, r) {
                if only_z {
                    p[2] = pos[2];
                } else {
                    p = pos;
                    if doc::yaw(&d.doc.map, r).is_some() {
                        doc::set_yaw(&mut d.doc.map, r, yaw);
                    }
                }
                doc::set_position(&mut d.doc.map, r, p);
            }
        }
        self.commit(
            if only_z {
                "altura do jogador"
            } else {
                "posição do jogador"
            },
            None,
        );
    }

    /// Para a aba "Ao vivo": põe a posição e o giro de um jogador no **destino** das entradas
    /// selecionadas (teleporte, viagem rápida, renascer da zona).
    pub(super) fn take_player_destination(&mut self, pos: [f32; 3], yaw: f32) {
        let Some(d) = &mut self.data else { return };
        let mut changed = false;
        for &r in &self.selection {
            changed |= doc::set_destination(&mut d.doc.map, r, pos, Some(yaw));
        }
        if changed {
            self.commit("destino = posição do jogador", None);
        }
    }

    /// Cria uma entrada na posição exata de um jogador (sem encaixe), com o giro dele.
    pub(super) fn create_at_player(&mut self, category: Category, pos: [f32; 3], yaw: f32) {
        let Some(r) = self.create_entry(category, pos, false) else {
            return;
        };
        if let Some(d) = &mut self.data
            && doc::yaw(&d.doc.map, r).is_some()
        {
            doc::set_yaw(&mut d.doc.map, r, yaw);
        }
        self.commit(&format!("criar {}", category.label().to_lowercase()), None);
    }
}
