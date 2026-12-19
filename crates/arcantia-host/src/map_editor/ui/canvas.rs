//! Canvas 2D: desenho das camadas e interação (selecionar, arrastar, alças, caixa, medir,
//! criar, pan e zoom, menu de contexto).

use std::collections::BTreeSet;

use arcantia_protocol::{EntityKind, NativeRuleAction};
use arcantia_server::map::{MapFile, ObjectType, ZoneShape};
use arcantia_ui::theme;
use eframe::egui::{
    self, Color32, FontId, Key, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Vec2,
    pos2, vec2,
};

use super::{Drag, Layer, MapTab, Side, Tool};
use crate::map_editor::calib::Calibration;
use crate::map_editor::doc::{self, Category, Kind, Ref};
use crate::map_editor::handles::{self, HandleSnap};
use crate::map_editor::select::{self, Mode, from_local};
use crate::map_editor::view::{self, View};

/// Objetos nativos importados.
pub const NATIVE_COLOR: Color32 = Color32::from_rgb(0x9a, 0x8f, 0xb8);
/// Distância (px) para acertar um marcador ou alça.
const HIT_PX: f32 = 9.0;
/// A partir deste zoom (px/cm) os nomes aparecem.
const LABEL_ZOOM: f32 = 0.03;

/// Cor de cada categoria (mapa, legenda, lista).
pub fn color(category: Category) -> Color32 {
    match category {
        Category::Prop => theme::MIST,
        Category::Door => theme::EMBER,
        Category::Chest => theme::GOLD,
        Category::Label => theme::PARCHMENT,
        Category::Teleport => theme::ARCANE,
        Category::Waypoint => theme::POTION,
        Category::Zone => Color32::from_rgb(0xb0, 0x8c, 0xff),
        Category::Spawn => theme::CURSE,
        Category::Native => Color32::from_rgb(0xd9, 0x7c, 0xe8),
        Category::PlayerSpawn => Color32::from_rgb(0x5c, 0xe1, 0xe6),
    }
}

/// Converte entre mundo e tela para um quadro.
#[derive(Clone, Copy)]
struct Frame {
    view: View,
    origin: [f32; 2],
    rect: Rect,
}

impl Frame {
    fn screen(&self, w: [f32; 2]) -> Pos2 {
        let s = self.view.to_screen(self.origin, w);
        pos2(s[0], s[1])
    }

    fn world(&self, p: Pos2) -> [f32; 2] {
        self.view.to_world(self.origin, [p.x, p.y])
    }

    fn px(&self, cm: f32) -> f32 {
        cm * self.view.zoom
    }

    /// O ponto (com uma folga em cm) aparece na tela.
    fn visible(&self, w: [f32; 2], margin_cm: f32) -> bool {
        let p = self.screen(w);
        let m = self.px(margin_cm) + 40.0;
        self.rect.expand(m).contains(p)
    }
}

pub(super) fn show(tab: &mut MapTab, ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if !tab.fitted && rect.width() > 10.0 {
        tab.frame(true, [rect.width(), rect.height()]);
        tab.fitted = true;
    }
    input(tab, ui, &response, rect);
    let frame = Frame {
        view: tab.view,
        origin: [rect.center().x, rect.center().y],
        rect,
    };
    let painter = ui.painter_at(rect);
    draw(tab, &painter, frame);
    context_menu(tab, &response);
}

fn input(tab: &mut MapTab, ui: &egui::Ui, response: &egui::Response, rect: Rect) {
    let origin = [rect.center().x, rect.center().y];
    let to_world = |view: &View, p: Pos2| view.to_world(origin, [p.x, p.y]);
    let pointer = response.hover_pos().or(response.interact_pointer_pos());
    tab.cursor = response.hover_pos().map(|p| to_world(&tab.view, p));

    // Zoom na roda (ou pinça), no cursor.
    if response.hovered()
        && let Some(p) = response.hover_pos()
    {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = (scroll * 0.0015).exp() * pinch;
        if (factor - 1.0).abs() > 1e-4 {
            tab.view.zoom_at(origin, [p.x, p.y], factor);
        }
    }

    let (space, modifiers) = ui.input(|i| (i.key_down(Key::Space), i.modifiers));
    let mode = Mode::from_modifiers(modifiers.shift, modifiers.command);

    // Pan: botão do meio, ou espaço + arrastar.
    if response.dragged_by(PointerButton::Middle) || matches!(tab.drag, Some(Drag::Pan)) {
        let d = response.drag_delta();
        tab.view.pan([d.x, d.y]);
        tab.follow = None;
    }

    if response.drag_started_by(PointerButton::Primary) {
        let press = ui
            .input(|i| i.pointer.press_origin())
            .or(pointer)
            .unwrap_or(rect.center());
        let at = to_world(&tab.view, press);
        tab.drag = if space {
            Some(Drag::Pan)
        } else {
            match tab.tool {
                Tool::Measure => {
                    tab.measure = Some((at, at));
                    Some(Drag::Measure)
                }
                Tool::Create(_) => None,
                Tool::Select => start_drag(tab, at, mode),
            }
        };
    }

    if response.dragged_by(PointerButton::Primary)
        && let Some(p) = pointer
    {
        let at = to_world(&tab.view, p);
        drag_to(tab, at, modifiers.shift);
    }

    if response.drag_stopped() {
        finish_drag(tab);
    }

    if response.clicked()
        && let Some(p) = pointer
    {
        click(tab, to_world(&tab.view, p), mode, modifiers.shift);
    }

    if response.secondary_clicked()
        && let Some(p) = pointer
    {
        tab.menu_at = to_world(&tab.view, p);
    }
}

/// Começo de um arrasto com a ferramenta de seleção.
fn start_drag(tab: &mut MapTab, at: [f32; 2], mode: Mode) -> Option<Drag> {
    if tab.side == Side::Import && tab.visible(Layer::Imported) && !tab.import.natives.is_empty() {
        return Some(Drag::Box {
            from: at,
            to: at,
            mode,
            natives: true,
        });
    }
    let zoom = tab.view.zoom;
    let tolerance = HIT_PX / zoom;
    let d = tab.data.as_ref()?;
    let map = &d.doc.map;
    // Alças da entrada selecionada (só com uma).
    if tab.selection.len() == 1
        && let Some(&target) = tab.selection.first()
    {
        for (handle, pos) in handles::handles(map, target, zoom) {
            if view::distance2(pos, at) <= tolerance {
                return Some(Drag::Handle { target, handle });
            }
        }
    }
    let hidden = &tab.hidden;
    let hit = select::pick(map, at, tolerance, |c| {
        !hidden.contains(&Layer::Category(c))
    });
    match hit {
        Some(r) => {
            if !tab.selection.contains(&r) {
                if mode == Mode::Replace {
                    tab.selection.clear();
                }
                tab.selection.insert(r);
            }
            tab.other_pick = None;
            let start: Vec<(Ref, [f32; 3])> = tab
                .selection
                .iter()
                .filter_map(|&s| doc::position(map, s).map(|p| (s, p)))
                .collect();
            let anchor = doc::position(map, r)?;
            Some(Drag::Move {
                origin: at,
                start,
                anchor,
            })
        }
        None => Some(Drag::Box {
            from: at,
            to: at,
            mode,
            natives: false,
        }),
    }
}

fn drag_to(tab: &mut MapTab, at: [f32; 2], shift: bool) {
    let grid = tab.snap_step();
    match &mut tab.drag {
        Some(Drag::Move {
            origin,
            start,
            anchor,
        }) => {
            let wanted = [anchor[0] + at[0] - origin[0], anchor[1] + at[1] - origin[1]];
            let snapped = [view::snap(wanted[0], grid), view::snap(wanted[1], grid)];
            let delta = [snapped[0] - anchor[0], snapped[1] - anchor[1]];
            if let Some(d) = &mut tab.data {
                for (r, p) in start.iter() {
                    doc::set_position(&mut d.doc.map, *r, [p[0] + delta[0], p[1] + delta[1], p[2]]);
                }
            }
        }
        Some(Drag::Handle { target, handle }) => {
            let snapping = HandleSnap {
                grid,
                angle: if tab.snap || shift { 15.0 } else { 0.0 },
            };
            if let Some(d) = &mut tab.data {
                handles::drag(&mut d.doc.map, *target, *handle, at, snapping);
            }
        }
        Some(Drag::Box { to, .. }) => *to = at,
        Some(Drag::Measure) => {
            if let Some((_, end)) = &mut tab.measure {
                *end = at;
            }
        }
        Some(Drag::Pan) | None => {}
    }
}

fn finish_drag(tab: &mut MapTab) {
    match tab.drag.take() {
        Some(Drag::Move { start, .. }) => tab.commit(&format!("mover {}", start.len()), None),
        Some(Drag::Handle { handle, .. }) => {
            tab.commit(&format!("alterar {}", handle.label()), None)
        }
        Some(Drag::Box {
            from,
            to,
            mode,
            natives,
        }) => {
            if natives {
                let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
                let (y0, y1) = (from[1].min(to[1]), from[1].max(to[1]));
                if tab.import.filter_dirty {
                    tab.refilter_natives();
                }
                let hits: Vec<usize> = tab
                    .import
                    .filtered
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let p = tab.import.natives[i].transform.position;
                        (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y)
                    })
                    .collect();
                combine_natives(&mut tab.import.selected, hits, mode);
            } else if let Some(d) = &tab.data {
                let hidden = &tab.hidden;
                let hits = select::in_rect(&d.doc.map, from, to, |c| {
                    !hidden.contains(&Layer::Category(c))
                });
                select::combine(&mut tab.selection, hits, mode);
                tab.other_pick = None;
            }
        }
        Some(Drag::Measure | Drag::Pan) | None => {}
    }
}

fn combine_natives(selected: &mut BTreeSet<usize>, hits: Vec<usize>, mode: Mode) {
    if mode == Mode::Replace {
        selected.clear();
    }
    for i in hits {
        if mode == Mode::Toggle && selected.contains(&i) {
            selected.remove(&i);
        } else {
            selected.insert(i);
        }
    }
}

fn click(tab: &mut MapTab, at: [f32; 2], mode: Mode, shift: bool) {
    // Calibração esperando um ponto da imagem.
    if let Some(wizard) = &mut tab.bg.wizard
        && let Some(i) = wizard.picking.take()
    {
        let calibration = tab
            .prefs
            .background
            .as_ref()
            .and_then(|b| b.calibration)
            .unwrap_or_else(Calibration::identity_meters);
        if let Some(t) = calibration.transform() {
            wizard.image[i] = Some(t.to_image(at));
        }
        return;
    }
    match tab.tool {
        Tool::Create(category) => {
            let z = tab.default_z();
            tab.create(category, [at[0], at[1], z]);
            if !shift {
                tab.tool = Tool::Select;
            }
        }
        Tool::Measure => tab.measure = None,
        Tool::Select => {
            let tolerance = HIT_PX / tab.view.zoom;
            if tab.side == Side::Import && tab.visible(Layer::Imported) {
                if tab.import.filter_dirty {
                    tab.refilter_natives();
                }
                let nearest = tab
                    .import
                    .filtered
                    .iter()
                    .copied()
                    .map(|i| {
                        let p = tab.import.natives[i].transform.position;
                        (view::distance2(at, [p.x, p.y]), i)
                    })
                    .filter(|(d, _)| *d <= tolerance)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                combine_natives(
                    &mut tab.import.selected,
                    nearest.map(|(_, i)| i).into_iter().collect(),
                    mode,
                );
                return;
            }
            let Some(d) = &tab.data else { return };
            let hidden = &tab.hidden;
            let visible = |c: Category| !hidden.contains(&Layer::Category(c));
            if let Some(r) = select::pick(&d.doc.map, at, tolerance, visible) {
                select::combine(&mut tab.selection, [r], mode);
                tab.other_pick = None;
            } else if let Some(r) = tab
                .visible(Layer::Other)
                .then(|| select::pick(&d.other, at, tolerance, visible))
                .flatten()
            {
                tab.selection.clear();
                tab.other_pick = Some(r);
                tab.side = Side::Inspector;
            } else if mode == Mode::Replace {
                tab.selection.clear();
                tab.other_pick = None;
            }
        }
    }
}

fn context_menu(tab: &mut MapTab, response: &egui::Response) {
    response.context_menu(|ui| {
        let at = tab.menu_at;
        let z = tab.default_z();
        ui.label(
            egui::RichText::new(format!("{:.1}, {:.1} m", at[0] / 100.0, at[1] / 100.0))
                .small()
                .color(theme::MIST),
        );
        ui.menu_button("Criar aqui", |ui| {
            for category in Category::ALL {
                if ui.button(category.label()).clicked() {
                    tab.create(category, [at[0], at[1], z]);
                    ui.close();
                }
            }
        });
        if ui
            .add_enabled(tab.clip.is_some(), egui::Button::new("Colar aqui"))
            .clicked()
        {
            if let Some(clip) = tab.clip.clone() {
                tab.paste(clip, Some(at), "colar");
            }
            ui.close();
        }
        if ui
            .add_enabled(
                !tab.selection.is_empty(),
                egui::Button::new("Mover a seleção para cá"),
            )
            .clicked()
        {
            move_selection_to(tab, at);
            ui.close();
        }
        let players = tab.players();
        ui.add_enabled_ui(tab.running && !players.is_empty(), |ui| {
            ui.menu_button("Teleportar jogador para cá", |ui| {
                for (id, nick, pos, yaw) in &players {
                    if ui.button(nick).clicked() {
                        tab.teleport(*id, nick.clone(), [at[0], at[1], pos[2]], *yaw);
                        ui.close();
                    }
                }
            });
        });
        if let Some(w) = &mut tab.bg.wizard {
            for i in 0..2 {
                if ui
                    .button(format!("Calibração: ponto {} da imagem aqui", i + 1))
                    .clicked()
                {
                    w.picking = Some(i);
                    ui.close();
                }
            }
        }
        ui.separator();
        if ui.button("Centralizar aqui").clicked() {
            tab.view.center = at;
            tab.follow = None;
            ui.close();
        }
        if ui
            .button("Copiar coordenadas (cm)")
            .on_hover_text("No formato do arquivo do mapa: [x, y, z]")
            .clicked()
        {
            ui.ctx()
                .copy_text(format!("[{:.1}, {:.1}, {:.1}]", at[0], at[1], z));
            ui.close();
        }
    });
}

fn move_selection_to(tab: &mut MapTab, at: [f32; 2]) {
    let step = tab.snap_step();
    let Some(d) = &mut tab.data else { return };
    let Some(center) = select::centroid(&d.doc.map, &tab.selection) else {
        return;
    };
    let target = [view::snap(at[0], step), view::snap(at[1], step)];
    let delta = [target[0] - center[0], target[1] - center[1]];
    for &r in &tab.selection {
        if let Some(mut p) = doc::position(&d.doc.map, r) {
            p[0] += delta[0];
            p[1] += delta[1];
            doc::set_position(&mut d.doc.map, r, p);
        }
    }
    tab.commit("mover para o ponto", None);
}

// ---------------------------------------------------------------------------------------------
// Desenho
// ---------------------------------------------------------------------------------------------

fn draw(tab: &mut MapTab, painter: &Painter, f: Frame) {
    painter.rect_filled(f.rect, 0.0, theme::NIGHT);
    if tab.visible(Layer::Background) {
        draw_background(tab, painter, f);
    }
    if tab.visible(Layer::Grid) {
        draw_grid(painter, f);
    }
    let hidden = tab.hidden.clone();
    let shown = |c: Category| !hidden.contains(&Layer::Category(c));
    if let Some(d) = &tab.data {
        if tab.visible(Layer::Other) {
            draw_map(painter, f, &d.other, true, &shown);
        }
        draw_map(painter, f, &d.doc.map, false, &shown);
    }
    if tab.visible(Layer::Imported) && !tab.import.natives.is_empty() {
        if tab.import.filter_dirty {
            tab.refilter_natives();
        }
        draw_natives(tab, painter, f);
    }
    if tab.visible(Layer::Entities) {
        draw_live_entities(tab, painter, f);
    }
    if tab.visible(Layer::Players) {
        draw_live_players(tab, painter, f);
    }
    draw_selection(tab, painter, f);
    draw_overlays(tab, painter, f);
    draw_scale(painter, f);
    if tab.show_legend {
        draw_legend(tab, painter, f);
    }
}

fn draw_background(tab: &MapTab, painter: &Painter, f: Frame) {
    let (Some(texture), Some(bg)) = (&tab.bg.texture, &tab.prefs.background) else {
        return;
    };
    if !bg.visible {
        return;
    }
    let calibration = bg.calibration.unwrap_or_else(Calibration::identity_meters);
    let Some(t) = calibration.transform() else {
        return;
    };
    let [w, h] = tab.bg.size;
    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let uvs = [
        pos2(0.0, 0.0),
        pos2(1.0, 0.0),
        pos2(1.0, 1.0),
        pos2(0.0, 1.0),
    ];
    let alpha = (bg.opacity.clamp(0.0, 1.0) * 255.0) as u8;
    let tint = Color32::from_white_alpha(alpha);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for (corner, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: f.screen(t.to_world(*corner)),
            uv,
            color: tint,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

fn draw_grid(painter: &Painter, f: Frame) {
    let step = f.view.grid_step(40.0);
    let min = f.world(f.rect.left_top());
    let max = f.world(f.rect.right_bottom());
    let minor = Stroke::new(1.0, theme::AMETHYST.gamma_multiply(0.35));
    let major = Stroke::new(1.0, theme::AMETHYST.gamma_multiply(0.75));
    let axis = Stroke::new(1.5, theme::BRASS.gamma_multiply(0.8));
    let lines = |from: f32, to: f32| {
        let first = (from / step).floor() as i64;
        let last = (to / step).ceil() as i64;
        (first..=last).take(400)
    };
    for i in lines(min[0], max[0]) {
        let x = i as f32 * step;
        let sx = f.screen([x, 0.0]).x;
        let stroke = if i == 0 {
            axis
        } else if i % 5 == 0 {
            major
        } else {
            minor
        };
        painter.line_segment([pos2(sx, f.rect.top()), pos2(sx, f.rect.bottom())], stroke);
    }
    for i in lines(min[1], max[1]) {
        let y = i as f32 * step;
        let sy = f.screen([0.0, y]).y;
        let stroke = if i == 0 {
            axis
        } else if i % 5 == 0 {
            major
        } else {
            minor
        };
        painter.line_segment([pos2(f.rect.left(), sy), pos2(f.rect.right(), sy)], stroke);
    }
}

fn dashed_circle(painter: &Painter, center: Pos2, radius: f32, stroke: Stroke) {
    if radius < 2.0 {
        return;
    }
    let n = (radius / 4.0).clamp(24.0, 180.0) as usize;
    let points: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.extend(Shape::dashed_line(&points, stroke, 6.0, 5.0));
}

fn yaw_tick(painter: &Painter, center: Pos2, yaw: f32, length: f32, stroke: Stroke) {
    let r = yaw.to_radians();
    painter.line_segment([center, center + vec2(r.cos(), r.sin()) * length], stroke);
}

fn diamond(center: Pos2, r: f32) -> Vec<Pos2> {
    vec![
        center + vec2(0.0, -r),
        center + vec2(r, 0.0),
        center + vec2(0.0, r),
        center + vec2(-r, 0.0),
    ]
}

fn small_text(painter: &Painter, at: Pos2, text: &str, color: Color32) {
    painter.text(
        at + vec2(9.0, -9.0),
        egui::Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(11.5),
        color,
    );
}

/// Desenha todas as entradas de um mapa (`dim` = outra camada, só leitura).
fn draw_map(
    painter: &Painter,
    f: Frame,
    map: &MapFile,
    dim: bool,
    shown: &dyn Fn(Category) -> bool,
) {
    let fade = |c: Color32, enabled: bool| {
        let c = if dim { c.gamma_multiply(0.45) } else { c };
        if enabled { c } else { c.gamma_multiply(0.4) }
    };
    let labels = f.view.zoom >= LABEL_ZOOM;
    let outline = |p: Pos2| {
        if dim {
            // Marca de "camada só de leitura": anel pontilhado.
            dashed_circle(
                painter,
                p,
                9.0,
                Stroke::new(1.0, theme::MIST.gamma_multiply(0.6)),
            );
        }
    };

    // Zonas primeiro (ficam por baixo).
    if shown(Category::Zone) {
        for z in &map.zone {
            let c = [z.center[0], z.center[1]];
            let extent = z.radius.max(z.size[0].max(z.size[1]));
            if !f.visible(c, extent) {
                continue;
            }
            let base = match (z.safe, z.pvp) {
                (true, _) => theme::POTION,
                (
                    false,
                    Some(arcantia_protocol::PvpMode::Pvp | arcantia_protocol::PvpMode::PvpEnforced),
                ) => theme::CURSE,
                (false, Some(arcantia_protocol::PvpMode::NoPvp)) => theme::ARCANE,
                (false, None) => color(Category::Zone),
            };
            let line = fade(base, z.enabled);
            let fill = line.gamma_multiply(0.12);
            match z.shape {
                ZoneShape::Circle => {
                    painter.circle(f.screen(c), f.px(z.radius), fill, Stroke::new(1.5, line));
                }
                ZoneShape::Box => {
                    let h = [z.size[0] / 2.0, z.size[1] / 2.0];
                    let points: Vec<Pos2> =
                        [[h[0], h[1]], [-h[0], h[1]], [-h[0], -h[1]], [h[0], -h[1]]]
                            .into_iter()
                            .map(|l| f.screen(from_local(c, z.yaw, l)))
                            .collect();
                    painter.add(Shape::convex_polygon(points, fill, Stroke::new(1.5, line)));
                }
            }
            let p = f.screen(c);
            painter.circle_filled(p, 3.0, line);
            if let Some(r) = z.respawn {
                let rp = f.screen([r[0], r[1]]);
                painter.circle_stroke(rp, 5.0, Stroke::new(1.5, line));
                painter.text(
                    rp,
                    egui::Align2::CENTER_CENTER,
                    "↺",
                    FontId::proportional(10.0),
                    line,
                );
            }
            if labels || f.px(extent) > 60.0 {
                painter.text(
                    p + vec2(0.0, 6.0),
                    egui::Align2::CENTER_TOP,
                    &z.name,
                    FontId::proportional(12.0),
                    line,
                );
            }
            outline(p);
        }
    }

    if shown(Category::Native) {
        for n in &map.native {
            let c = [n.center[0], n.center[1]];
            if !f.visible(c, n.radius) {
                continue;
            }
            let col = fade(color(Category::Native), true);
            let p = f.screen(c);
            dashed_circle(painter, p, f.px(n.radius), Stroke::new(1.2, col));
            let glyph = match n.action {
                NativeRuleAction::Keep => "✓",
                NativeRuleAction::Hide => "×",
                NativeRuleAction::Passable => "≈",
            };
            painter.circle_stroke(p, 7.0, Stroke::new(1.5, col));
            painter.text(
                p,
                egui::Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(11.0),
                col,
            );
            if labels {
                small_text(painter, p, &n.class, col);
            }
            outline(p);
        }
    }

    if shown(Category::Spawn) {
        for s in &map.spawn {
            let c = [s.position[0], s.position[1]];
            if !f.visible(c, s.radius) {
                continue;
            }
            let col = fade(color(Category::Spawn), s.enabled);
            let p = f.screen(c);
            if s.radius > 0.0 {
                dashed_circle(
                    painter,
                    p,
                    f.px(s.radius),
                    Stroke::new(1.0, col.gamma_multiply(0.6)),
                );
            }
            let tri = vec![p + vec2(0.0, -7.0), p + vec2(6.5, 5.0), p + vec2(-6.5, 5.0)];
            painter.add(Shape::convex_polygon(
                tri,
                col.gamma_multiply(0.5),
                Stroke::new(1.5, col),
            ));
            yaw_tick(painter, p, s.yaw, 12.0, Stroke::new(1.0, col));
            if labels {
                small_text(painter, p, &format!("{} × {}", s.count, s.entity), col);
            }
            outline(p);
        }
    }

    if shown(Category::Teleport) {
        for t in &map.teleport {
            let c = [t.position[0], t.position[1]];
            let dest = [t.destination[0], t.destination[1]];
            let col = fade(color(Category::Teleport), t.enabled);
            let p = f.screen(c);
            let q = f.screen(dest);
            if f.visible(c, t.radius) {
                painter.circle(
                    p,
                    f.px(t.radius).max(4.0),
                    col.gamma_multiply(0.15),
                    Stroke::new(1.5, col),
                );
                painter.circle_filled(p, 3.0, col);
                if labels {
                    small_text(
                        painter,
                        p,
                        if t.name.is_empty() { &t.id } else { &t.name },
                        col,
                    );
                }
                outline(p);
            }
            // Seta origem → destino.
            if f.rect.expand(200.0).contains(p) || f.rect.expand(200.0).contains(q) {
                destination_arrow(painter, p, q, t.destination_yaw, col);
            }
        }
    }

    if shown(Category::Waypoint) {
        for w in &map.waypoint {
            let c = [w.position[0], w.position[1]];
            let col = fade(color(Category::Waypoint), w.enabled);
            let p = f.screen(c);
            // Destino próprio: seta do marcador até a chegada (sem ele, chega no marcador).
            if let Some(a) = w.arrival {
                let q = f.screen([a[0], a[1]]);
                if f.rect.expand(200.0).contains(p) || f.rect.expand(200.0).contains(q) {
                    destination_arrow(painter, p, q, w.arrival_point().1, col);
                }
            }
            if !f.visible(c, w.discover_radius) {
                continue;
            }
            dashed_circle(
                painter,
                p,
                f.px(w.discover_radius),
                Stroke::new(1.0, col.gamma_multiply(0.45)),
            );
            let fill = if w.unlocked {
                col
            } else {
                col.gamma_multiply(0.3)
            };
            painter.add(Shape::convex_polygon(
                diamond(p, 7.0),
                fill,
                Stroke::new(1.5, col),
            ));
            yaw_tick(painter, p, w.yaw, 13.0, Stroke::new(1.0, col));
            if labels {
                small_text(painter, p, &w.name, col);
            }
            outline(p);
        }
    }

    if shown(Category::PlayerSpawn) {
        for s in &map.player_spawn {
            let c = [s.position[0], s.position[1]];
            if !f.visible(c, 0.0) {
                continue;
            }
            let col = fade(color(Category::PlayerSpawn), true);
            let p = f.screen(c);
            painter.circle(p, 6.0, col.gamma_multiply(0.4), Stroke::new(1.5, col));
            if s.default {
                painter.circle_stroke(p, 9.5, Stroke::new(1.0, col));
            }
            yaw_tick(painter, p, s.yaw, 14.0, Stroke::new(1.5, col));
            if labels {
                small_text(
                    painter,
                    p,
                    if s.name.is_empty() { &s.id } else { &s.name },
                    col,
                );
            }
            outline(p);
        }
    }

    for o in &map.object {
        let category = match o.kind {
            ObjectType::Prop => Category::Prop,
            ObjectType::Door => Category::Door,
            ObjectType::Chest => Category::Chest,
            ObjectType::Label => Category::Label,
        };
        if !shown(category) {
            continue;
        }
        let c = [o.position[0], o.position[1]];
        if !f.visible(c, 0.0) {
            continue;
        }
        let col = fade(color(category), o.enabled);
        let p = f.screen(c);
        let yaw = o.rotation[1];
        match o.kind {
            ObjectType::Prop => {
                let r = Rect::from_center_size(p, Vec2::splat(9.0));
                painter.rect(
                    r,
                    1.0,
                    col.gamma_multiply(0.35),
                    Stroke::new(1.5, col),
                    egui::StrokeKind::Middle,
                );
            }
            ObjectType::Door => {
                let dir = vec2(yaw.to_radians().cos(), yaw.to_radians().sin());
                let side = vec2(-dir.y, dir.x);
                let points = vec![
                    p + side * 8.0 + dir * 2.5,
                    p - side * 8.0 + dir * 2.5,
                    p - side * 8.0 - dir * 2.5,
                    p + side * 8.0 - dir * 2.5,
                ];
                let fill = if o.door.locked {
                    col
                } else {
                    col.gamma_multiply(0.3)
                };
                painter.add(Shape::convex_polygon(points, fill, Stroke::new(1.5, col)));
            }
            ObjectType::Chest => {
                let r = Rect::from_center_size(p, vec2(12.0, 9.0));
                painter.rect(
                    r,
                    2.0,
                    col.gamma_multiply(0.4),
                    Stroke::new(1.5, col),
                    egui::StrokeKind::Middle,
                );
                painter.line_segment(
                    [
                        pos2(r.left(), r.top() + 3.0),
                        pos2(r.right(), r.top() + 3.0),
                    ],
                    Stroke::new(1.0, col),
                );
            }
            ObjectType::Label => {
                let [r, g, b, a] = o.label.color;
                let text_color = fade(
                    Color32::from_rgba_unmultiplied(r, g, b, a.max(80)),
                    o.enabled,
                );
                if labels {
                    painter.text(
                        p,
                        egui::Align2::CENTER_CENTER,
                        &o.label.text,
                        FontId::proportional(13.0),
                        text_color,
                    );
                } else {
                    painter.circle_stroke(p, 6.0, Stroke::new(1.2, col));
                    painter.text(
                        p,
                        egui::Align2::CENTER_CENTER,
                        "T",
                        FontId::proportional(10.0),
                        text_color,
                    );
                }
            }
        }
        if o.kind != ObjectType::Label {
            yaw_tick(painter, p, yaw, 12.0, Stroke::new(1.0, col));
            if labels {
                small_text(
                    painter,
                    p,
                    if o.name.is_empty() { &o.id } else { &o.name },
                    col,
                );
            }
        }
        outline(p);
    }
}

/// Seta tracejada da origem `p` até o destino `q`, com o losango do destino e o giro na chegada.
fn destination_arrow(painter: &Painter, p: Pos2, q: Pos2, yaw: f32, col: Color32) {
    painter.extend(Shape::dashed_line(&[p, q], Stroke::new(1.2, col), 8.0, 5.0));
    let dir = (q - p).normalized();
    if dir.is_finite() && (q - p).length() > 12.0 {
        let side = vec2(-dir.y, dir.x);
        let head = vec![q, q - dir * 10.0 + side * 5.0, q - dir * 10.0 - side * 5.0];
        painter.add(Shape::convex_polygon(head, col, Stroke::NONE));
    }
    painter.add(Shape::closed_line(diamond(q, 6.0), Stroke::new(1.5, col)));
    yaw_tick(painter, q, yaw, 14.0, Stroke::new(1.0, col));
}

fn draw_natives(tab: &MapTab, painter: &Painter, f: Frame) {
    let labels = f.view.zoom >= LABEL_ZOOM * 2.0;
    for &i in &tab.import.filtered {
        let Some(n) = tab.import.natives.get(i) else {
            continue;
        };
        let c = [n.transform.position.x, n.transform.position.y];
        if !f.visible(c, 0.0) {
            continue;
        }
        let p = f.screen(c);
        let selected = tab.import.selected.contains(&i);
        painter.circle_filled(p, if selected { 4.0 } else { 2.5 }, NATIVE_COLOR);
        if selected {
            painter.circle_stroke(p, 7.0, Stroke::new(1.5, theme::GOLD));
        }
        if labels || selected && f.view.zoom >= LABEL_ZOOM {
            small_text(painter, p, &n.class, NATIVE_COLOR);
        }
    }
}

fn draw_live_entities(tab: &MapTab, painter: &Painter, f: Frame) {
    let labels = f.view.zoom >= LABEL_ZOOM;
    for e in &tab.live.entities {
        let c = [e.position.x, e.position.y];
        if !f.visible(c, 0.0) {
            continue;
        }
        let base = match e.kind {
            EntityKind::Creature => theme::CURSE,
            EntityKind::Npc => theme::ARCANE,
        };
        let col = if e.alive {
            base
        } else {
            base.gamma_multiply(0.3)
        };
        let p = f.screen(c);
        painter.circle(p, 3.5, col, Stroke::new(1.0, theme::NIGHT));
        if labels {
            small_text(painter, p, &e.name, col.gamma_multiply(0.8));
        }
    }
}

fn draw_live_players(tab: &MapTab, painter: &Painter, f: Frame) {
    for p in &tab.live.players {
        let c = [p.position.x, p.position.y];
        if !f.visible(c, 0.0) {
            continue;
        }
        let s = f.screen(c);
        let r = p.yaw.to_radians();
        let dir = vec2(r.cos(), r.sin());
        let side = vec2(-dir.y, dir.x);
        let arrow = vec![
            s + dir * 10.0,
            s - dir * 6.0 + side * 6.0,
            s - dir * 6.0 - side * 6.0,
        ];
        let followed = tab.follow == Some(p.player_id);
        painter.add(Shape::convex_polygon(
            arrow,
            theme::POTION,
            Stroke::new(
                if followed { 2.0 } else { 1.0 },
                if followed { theme::GOLD } else { theme::NIGHT },
            ),
        ));
        painter.text(
            s + vec2(0.0, 10.0),
            egui::Align2::CENTER_TOP,
            &p.nickname,
            FontId::proportional(12.0),
            theme::POTION,
        );
    }
}

fn draw_selection(tab: &MapTab, painter: &Painter, f: Frame) {
    let Some(d) = &tab.data else { return };
    let map = &d.doc.map;
    let ring = Stroke::new(2.0, theme::GOLD);
    for &r in &tab.selection {
        let Some(pos) = doc::position(map, r) else {
            continue;
        };
        let p = f.screen([pos[0], pos[1]]);
        painter.circle_stroke(p, 11.0, ring);
        if r.kind == Kind::Zone
            && let Some(z) = map.zone.get(r.index)
        {
            match z.shape {
                ZoneShape::Circle => {
                    painter.circle_stroke(p, f.px(z.radius), ring);
                }
                ZoneShape::Box => {
                    let h = [z.size[0] / 2.0, z.size[1] / 2.0];
                    let c = [z.center[0], z.center[1]];
                    let points: Vec<Pos2> =
                        [[h[0], h[1]], [-h[0], h[1]], [-h[0], -h[1]], [h[0], -h[1]]]
                            .into_iter()
                            .map(|l| f.screen(from_local(c, z.yaw, l)))
                            .collect();
                    painter.add(Shape::closed_line(points, ring));
                }
            }
        }
    }
    if let Some(r) = tab.other_pick
        && let Some(pos) = doc::position(&d.other, r)
    {
        dashed_circle(
            painter,
            f.screen([pos[0], pos[1]]),
            12.0,
            Stroke::new(2.0, theme::MIST),
        );
    }
    // Alças (uma entrada selecionada).
    if tab.selection.len() == 1
        && let Some(&r) = tab.selection.first()
        && let Some(pos) = doc::position(map, r)
    {
        let center = f.screen([pos[0], pos[1]]);
        for (handle, at) in handles::handles(map, r, f.view.zoom) {
            let p = f.screen(at);
            match handle {
                handles::Handle::Yaw | handles::Handle::DestinationYaw => {
                    let from = if handle == handles::Handle::Yaw {
                        center
                    } else {
                        handles::destination_anchor(map, r)
                            .map(|d| f.screen(d))
                            .unwrap_or(center)
                    };
                    painter
                        .line_segment([from, p], Stroke::new(1.0, theme::GOLD.gamma_multiply(0.6)));
                    painter.circle(p, 5.0, theme::PARCHMENT, Stroke::new(1.5, theme::GOLD));
                }
                handles::Handle::Destination => {
                    // Viagem rápida que chega no próprio marcador: a alça fica ao lado, ligada a
                    // ele, e arrastá-la cria o destino.
                    let on_marker = r.kind == Kind::Waypoint
                        && map
                            .waypoint
                            .get(r.index)
                            .is_some_and(|w| w.arrival.is_none());
                    if on_marker {
                        painter.extend(Shape::dashed_line(
                            &[center, p],
                            Stroke::new(1.0, theme::GOLD.gamma_multiply(0.6)),
                            3.0,
                            3.0,
                        ));
                        small_text(painter, p, "destino = marcador (arraste)", theme::GOLD);
                    }
                    painter.add(Shape::convex_polygon(
                        diamond(p, 6.0),
                        theme::PARCHMENT,
                        Stroke::new(1.5, theme::GOLD),
                    ));
                }
                _ => {
                    let rect = Rect::from_center_size(p, Vec2::splat(9.0));
                    painter.rect(
                        rect,
                        1.0,
                        theme::PARCHMENT,
                        Stroke::new(1.5, theme::GOLD),
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
    }
}

fn draw_overlays(tab: &MapTab, painter: &Painter, f: Frame) {
    if let Some(Drag::Box {
        from, to, natives, ..
    }) = &tab.drag
    {
        let rect = Rect::from_two_pos(f.screen(*from), f.screen(*to));
        let col = if *natives {
            NATIVE_COLOR
        } else {
            theme::ARCANE
        };
        painter.rect(
            rect,
            0.0,
            col.gamma_multiply(0.1),
            Stroke::new(1.0, col),
            egui::StrokeKind::Middle,
        );
    }
    if let Some((a, b)) = tab.measure {
        let (p, q) = (f.screen(a), f.screen(b));
        let stroke = Stroke::new(2.0, theme::ARCANE);
        painter.line_segment([p, q], stroke);
        painter.circle_filled(p, 3.0, theme::ARCANE);
        painter.circle_filled(q, 3.0, theme::ARCANE);
        let mid = p + (q - p) / 2.0;
        painter.text(
            mid + vec2(0.0, -8.0),
            egui::Align2::CENTER_BOTTOM,
            view::format_distance(view::distance2(a, b)),
            FontId::proportional(13.0),
            theme::ARCANE,
        );
    }
    // Pontos marcados na calibração.
    if let Some(w) = &tab.bg.wizard {
        let calibration = tab
            .prefs
            .background
            .as_ref()
            .and_then(|b| b.calibration)
            .unwrap_or_else(Calibration::identity_meters);
        if let Some(t) = calibration.transform() {
            for (i, point) in w.image.iter().enumerate() {
                if let Some(px) = point {
                    let p = f.screen(t.to_world(*px));
                    let stroke = Stroke::new(2.0, theme::EMBER);
                    painter.line_segment([p - vec2(8.0, 0.0), p + vec2(8.0, 0.0)], stroke);
                    painter.line_segment([p - vec2(0.0, 8.0), p + vec2(0.0, 8.0)], stroke);
                    small_text(painter, p, &format!("ponto {}", i + 1), theme::EMBER);
                }
            }
        }
        if w.picking.is_some() {
            painter.text(
                f.rect.center_top() + vec2(0.0, 10.0),
                egui::Align2::CENTER_TOP,
                "Clique no ponto da imagem (Esc cancela)",
                FontId::proportional(14.0),
                theme::EMBER,
            );
        }
    }
    if let Tool::Create(category) = tab.tool {
        painter.text(
            f.rect.center_top() + vec2(0.0, 10.0),
            egui::Align2::CENTER_TOP,
            format!(
                "Clique para criar: {} (Shift mantém a ferramenta, Esc cancela)",
                category.label()
            ),
            FontId::proportional(14.0),
            color(category),
        );
    }
}

fn draw_scale(painter: &Painter, f: Frame) {
    let step = f.view.grid_step(90.0);
    let len = f.px(step);
    let left = f.rect.left_bottom() + vec2(14.0, -16.0);
    let stroke = Stroke::new(2.0, theme::PARCHMENT);
    painter.line_segment([left, left + vec2(len, 0.0)], stroke);
    painter.line_segment([left + vec2(0.0, -5.0), left + vec2(0.0, 5.0)], stroke);
    painter.line_segment([left + vec2(len, -5.0), left + vec2(len, 5.0)], stroke);
    painter.text(
        left + vec2(len / 2.0, -6.0),
        egui::Align2::CENTER_BOTTOM,
        view::format_distance(step),
        FontId::proportional(12.0),
        theme::PARCHMENT,
    );
    // Rosa dos eixos.
    let corner = f.rect.right_top() + vec2(-34.0, 30.0);
    painter.arrow(corner, vec2(22.0, 0.0), Stroke::new(1.5, theme::MIST));
    painter.arrow(corner, vec2(0.0, 22.0), Stroke::new(1.5, theme::MIST));
    painter.text(
        corner + vec2(25.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "X",
        FontId::proportional(10.0),
        theme::MIST,
    );
    painter.text(
        corner + vec2(0.0, 25.0),
        egui::Align2::CENTER_TOP,
        "Y",
        FontId::proportional(10.0),
        theme::MIST,
    );
}

fn draw_legend(tab: &MapTab, painter: &Painter, f: Frame) {
    let rows: Vec<(Color32, &str)> = Category::ALL
        .into_iter()
        .filter(|c| tab.visible(Layer::Category(*c)))
        .map(|c| (color(c), c.label()))
        .chain(
            [
                (Layer::Imported, NATIVE_COLOR, "Nativo importado"),
                (Layer::Players, theme::POTION, "Jogador"),
                (Layer::Entities, theme::CURSE, "Criatura/NPC"),
            ]
            .into_iter()
            .filter(|(l, _, _)| tab.visible(*l))
            .map(|(_, c, t)| (c, t)),
        )
        .collect();
    if rows.is_empty() {
        return;
    }
    let line = 16.0;
    let size = vec2(150.0, rows.len() as f32 * line + 10.0);
    let rect = Rect::from_min_size(f.rect.right_bottom() - size - vec2(10.0, 10.0), size);
    painter.rect(
        rect,
        6.0,
        theme::DUSK.gamma_multiply(0.85),
        Stroke::new(1.0, theme::BRASS.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    for (i, (col, text)) in rows.into_iter().enumerate() {
        let y = rect.top() + 5.0 + line * (i as f32 + 0.5);
        painter.circle_filled(pos2(rect.left() + 12.0, y), 4.5, col);
        painter.text(
            pos2(rect.left() + 24.0, y),
            egui::Align2::LEFT_CENTER,
            text,
            FontId::proportional(11.5),
            theme::PARCHMENT,
        );
    }
}

impl MapTab {
    /// Refaz a lista de nativos que passam no filtro.
    pub(super) fn refilter_natives(&mut self) {
        self.import.filtered = crate::map_editor::import::filter(
            &self.import.natives,
            self.import.class.as_deref(),
            &self.import.text,
        );
        self.import.filter_dirty = false;
    }
}
