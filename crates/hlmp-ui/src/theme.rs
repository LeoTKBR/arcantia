//! Paleta e estilo do egui no tema bruxo.

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle};

/// Céu noturno (fundo).
pub const NIGHT: Color32 = Color32::from_rgb(0x14, 0x0f, 0x24);
/// Painéis.
pub const DUSK: Color32 = Color32::from_rgb(0x1f, 0x17, 0x38);
/// Cartões e campos.
pub const VELVET: Color32 = Color32::from_rgb(0x2b, 0x20, 0x4d);
/// Hover.
pub const AMETHYST: Color32 = Color32::from_rgb(0x4a, 0x35, 0x7f);
/// Destaques, bordas e títulos.
pub const GOLD: Color32 = Color32::from_rgb(0xe8, 0xbf, 0x5a);
/// Ouro escuro (bordas discretas).
pub const BRASS: Color32 = Color32::from_rgb(0x8a, 0x6d, 0x33);
/// Texto principal (pergaminho).
pub const PARCHMENT: Color32 = Color32::from_rgb(0xef, 0xe6, 0xd2);
/// Texto secundário.
pub const MIST: Color32 = Color32::from_rgb(0xb4, 0xa8, 0xc8);
/// Sucesso / online (verde-poção).
pub const POTION: Color32 = Color32::from_rgb(0x7c, 0xd9, 0x8b);
/// Informação / magia (azul arcano).
pub const ARCANE: Color32 = Color32::from_rgb(0x7f, 0xc4, 0xff);
/// Aviso.
pub const EMBER: Color32 = Color32::from_rgb(0xff, 0xb3, 0x47);
/// Erro.
pub const CURSE: Color32 = Color32::from_rgb(0xff, 0x6b, 0x7a);

/// Aplica o tema a todas as telas (claro/escuro do sistema são ignorados: sempre noite).
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.interact_size.y = 26.0;

        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(21.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.5));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(12.5));

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(PARCHMENT);
        v.panel_fill = DUSK;
        v.window_fill = DUSK;
        v.window_stroke = Stroke::new(1.0, BRASS);
        v.window_corner_radius = CornerRadius::same(10);
        v.window_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(140),
        };
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = NIGHT;
        v.faint_bg_color = VELVET;
        v.text_edit_bg_color = Some(NIGHT);
        v.hyperlink_color = ARCANE;
        v.warn_fg_color = EMBER;
        v.error_fg_color = CURSE;
        v.selection.bg_fill = AMETHYST;
        v.selection.stroke = Stroke::new(1.0, GOLD);
        v.grid.striped = true;
        v.table.striped = true;

        let radius = CornerRadius::same(7);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = DUSK;
        w.noninteractive.weak_bg_fill = DUSK;
        w.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x2c, 0x5e));
        w.noninteractive.fg_stroke = Stroke::new(1.0, MIST);
        w.noninteractive.corner_radius = radius;

        w.inactive.bg_fill = VELVET;
        w.inactive.weak_bg_fill = VELVET;
        w.inactive.bg_stroke = Stroke::new(1.0, BRASS);
        w.inactive.fg_stroke = Stroke::new(1.0, PARCHMENT);
        w.inactive.corner_radius = radius;

        w.hovered.bg_fill = AMETHYST;
        w.hovered.weak_bg_fill = AMETHYST;
        w.hovered.bg_stroke = Stroke::new(1.5, GOLD);
        w.hovered.fg_stroke = Stroke::new(1.5, PARCHMENT);
        w.hovered.corner_radius = radius;
        w.hovered.expansion = 1.0;

        w.active.bg_fill = Color32::from_rgb(0x5c, 0x42, 0x9c);
        w.active.weak_bg_fill = Color32::from_rgb(0x5c, 0x42, 0x9c);
        w.active.bg_stroke = Stroke::new(2.0, GOLD);
        w.active.fg_stroke = Stroke::new(2.0, PARCHMENT);
        w.active.corner_radius = radius;

        w.open = w.hovered;
    });
}
