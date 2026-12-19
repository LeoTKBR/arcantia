//! Widgets com a cara do ARCANTIA.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};

use crate::art::{Art, Icon};
use crate::theme;

/// Banner com a arte do app e título sobreposto.
pub fn banner(ui: &mut egui::Ui, art: &Art, title: &str, subtitle: &str) {
    let width = ui.available_width();
    let height = (width * 160.0 / 400.0).clamp(90.0, 150.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    if let Some(tex) = &art.banner {
        // Preenche a largura cortando em cima/embaixo, mantendo a proporção 400×160.
        let uv_h = (height / width) * (400.0 / 160.0);
        let top = ((1.0 - uv_h) / 2.0).max(0.0);
        let uv =
            egui::Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(1.0, (top + uv_h).min(1.0)));
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    } else {
        painter.rect_filled(rect, 0.0, theme::NIGHT);
    }
    // Véu escuro embaixo para o texto ler bem.
    let veil = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 58.0), rect.max);
    painter.rect_filled(veil, 0.0, Color32::from_black_alpha(150));
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(2.0, theme::GOLD),
    );
    let mut x = rect.left() + 14.0;
    if let Some(logo) = &art.logo {
        let size = 48.0;
        let r =
            egui::Rect::from_min_size(egui::pos2(x, rect.bottom() - size - 5.0), Vec2::splat(size));
        painter.image(
            logo.id(),
            r,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        x += size + 10.0;
    }
    painter.text(
        egui::pos2(x, rect.bottom() - 34.0),
        egui::Align2::LEFT_BOTTOM,
        title,
        egui::FontId::proportional(24.0),
        theme::GOLD,
    );
    painter.text(
        egui::pos2(x, rect.bottom() - 12.0),
        egui::Align2::LEFT_BOTTOM,
        subtitle,
        egui::FontId::proportional(13.0),
        theme::PARCHMENT,
    );
}

/// Título de seção com ícone e filete dourado.
pub fn section(ui: &mut egui::Ui, art: &Art, icon: Icon, title: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if let Some(tex) = art.icon(icon) {
            ui.add(egui::Image::from_texture((tex.id(), Vec2::splat(24.0))));
        }
        ui.label(RichText::new(title).heading().color(theme::GOLD));
    });
    let rect = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [rect.left_top(), egui::pos2(rect.right(), rect.top())],
        Stroke::new(1.0, theme::BRASS),
    );
    ui.add_space(6.0);
}

/// Cartão (moldura de pergaminho noturno).
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::VELVET)
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x4a, 0x3a, 0x72)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Estado com bolinha colorida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Pending,
    Warn,
    Error,
    Off,
}

impl Status {
    pub fn color(self) -> Color32 {
        match self {
            Status::Ok => theme::POTION,
            Status::Pending => theme::ARCANE,
            Status::Warn => theme::EMBER,
            Status::Error => theme::CURSE,
            Status::Off => theme::MIST,
        }
    }
}

/// Linha "● texto".
pub fn status_line(ui: &mut egui::Ui, status: Status, text: impl Into<String>) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 5.0, status.color());
        if status == Status::Ok {
            ui.painter().circle_stroke(
                rect.center(),
                6.5,
                Stroke::new(1.0, status.color().gamma_multiply(0.5)),
            );
        }
        ui.label(text.into());
    });
}

/// Botão principal dourado ("JOGAR", "INICIAR SERVIDOR").
pub fn primary_button(
    ui: &mut egui::Ui,
    art: &Art,
    icon: Icon,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let text = RichText::new(label).size(19.0).strong().color(if enabled {
        theme::NIGHT
    } else {
        theme::MIST
    });
    let button = match art.icon(icon) {
        Some(tex) => egui::Button::image_and_text(
            egui::Image::from_texture((tex.id(), Vec2::splat(26.0))),
            text,
        ),
        None => egui::Button::new(text),
    }
    .fill(if enabled { theme::GOLD } else { theme::VELVET })
    .stroke(Stroke::new(
        2.0,
        if enabled {
            theme::PARCHMENT
        } else {
            theme::BRASS
        },
    ))
    .corner_radius(CornerRadius::same(10))
    .min_size(Vec2::new(200.0, 46.0));
    ui.add_enabled(enabled, button)
}

/// Rótulo pequeno e discreto.
pub fn hint(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).small().color(theme::MIST));
}

/// Número em destaque com rótulo embaixo (métricas do painel).
pub fn stat_tile(ui: &mut egui::Ui, value: impl Into<String>, label: &str) {
    egui::Frame::new()
        .fill(theme::DUSK)
        .stroke(Stroke::new(1.0, theme::BRASS.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(120.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(value.into())
                        .size(20.0)
                        .strong()
                        .color(theme::PARCHMENT),
                );
                ui.label(RichText::new(label).small().color(theme::MIST));
            });
        });
}

/// Gráfico de linha pequeno com uma única série (histórico recente de uma métrica).
#[derive(Debug, Clone, Copy)]
pub struct Sparkline<'a> {
    pub title: &'a str,
    /// Unidade mostrada junto ao valor ("ms", "/s"; vazio = nenhuma).
    pub unit: &'a str,
    /// Amostras da mais antiga para a mais recente.
    pub values: &'a [f32],
    /// Segundos entre amostras (para o "há N s" da dica).
    pub step_secs: f32,
    /// Linha de referência tracejada (ex.: orçamento do tick), com rótulo.
    pub reference: Option<(f32, &'a str)>,
    /// Casas decimais dos valores.
    pub decimals: usize,
}

impl Sparkline<'_> {
    fn fmt(&self, v: f32) -> String {
        let n = format!("{v:.prec$}", prec = self.decimals);
        if self.unit.is_empty() {
            n
        } else {
            format!("{n} {}", self.unit)
        }
    }

    /// Desenha o cartão com título, valor atual e o gráfico (com dica ao passar o mouse).
    pub fn show(&self, ui: &mut egui::Ui) {
        const HEIGHT: f32 = 72.0;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.title).color(theme::GOLD));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let now = self.values.last().copied().unwrap_or(0.0);
                    ui.label(
                        RichText::new(self.fmt(now))
                            .strong()
                            .color(theme::PARCHMENT),
                    );
                });
            });
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
            let painter = ui.painter_at(rect.expand(2.0));
            // Eixo discreto: só a linha de base.
            painter.line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0, theme::BRASS.gamma_multiply(0.5)),
            );
            if self.values.len() < 2 {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "coletando...",
                    egui::FontId::proportional(12.0),
                    theme::MIST,
                );
                return;
            }
            let peak = self
                .values
                .iter()
                .copied()
                .chain(self.reference.map(|(r, _)| r))
                .fold(0.0_f32, f32::max);
            let top = if peak > 0.0 { peak * 1.15 } else { 1.0 };
            let n = self.values.len();
            let x_of = |i: usize| rect.left() + rect.width() * i as f32 / (n - 1) as f32;
            let y_of = |v: f32| rect.bottom() - rect.height() * (v.max(0.0) / top).min(1.0);

            if let Some((r, label)) = self.reference {
                let y = y_of(r);
                painter.extend(egui::Shape::dashed_line(
                    &[egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(1.0, theme::MIST.gamma_multiply(0.7)),
                    5.0,
                    4.0,
                ));
                painter.text(
                    egui::pos2(rect.left() + 2.0, y - 2.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{label}: {}", self.fmt(r)),
                    egui::FontId::proportional(11.0),
                    theme::MIST,
                );
            }
            let points: Vec<egui::Pos2> = self
                .values
                .iter()
                .enumerate()
                .map(|(i, v)| egui::pos2(x_of(i), y_of(*v)))
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(2.0, theme::ARCANE)));
            ui.label(
                RichText::new(format!(
                    "máx. no período: {}",
                    self.fmt(self.values.iter().copied().fold(0.0_f32, f32::max))
                ))
                .small()
                .color(theme::MIST),
            );

            // Mira + dica com o valor da amostra mais próxima.
            if let Some(pos) = response.hover_pos() {
                let t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                let i = (t * (n - 1) as f32).round() as usize;
                let x = x_of(i);
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    Stroke::new(1.0, theme::MIST.gamma_multiply(0.6)),
                );
                painter.circle(
                    egui::pos2(x, y_of(self.values[i])),
                    4.0,
                    theme::ARCANE,
                    Stroke::new(2.0, theme::VELVET),
                );
                let ago = (n - 1 - i) as f32 * self.step_secs;
                let when = if ago < 1.0 {
                    "agora".to_owned()
                } else if ago < 120.0 {
                    format!("há {ago:.0} s")
                } else {
                    format!("há {:.0} min", ago / 60.0)
                };
                response.on_hover_text_at_pointer(format!("{} — {when}", self.fmt(self.values[i])));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Desenha os widgets de métricas sem janela (contexto egui "headless").
    #[test]
    fn metric_widgets_render_headless() {
        let ctx = egui::Context::default();
        let values: Vec<f32> = (0..300).map(|i| (i % 17) as f32).collect();
        for series in [&values[..], &values[..1], &[]] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                stat_tile(ui, "42", "jogadores online");
                Sparkline {
                    title: "Tick médio",
                    unit: "ms",
                    values: series,
                    step_secs: 2.0,
                    reference: Some((50.0, "orçamento")),
                    decimals: 2,
                }
                .show(ui);
            });
            // Sem renderizador: descarta as texturas pendentes.
            out.textures_delta.clear();
        }
    }
}
