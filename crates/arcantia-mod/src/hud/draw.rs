//! Comandos de desenho do HUD: o modelo ([`super::Hud`]) gera um [`HudFrame`] puro, e a camada
//! gráfica (no jogo: `ue::overlay`, sobre o canvas do `AHUD`) só executa os comandos.
//!
//! Coordenadas em uma tela **virtual de 1920×1080**; quem desenha escala para o tamanho real
//! (`x · largura/1920`, `y · altura/1080`). O tamanho do texto ([`TextStyle::size`]) é a altura
//! da linha em pixels virtuais; a camada gráfica mede a fonte e escala para chegar nela.
//!
//! Os blocos visuais (painéis com faixa de título e moldura dourada, barras com degradê, selos de
//! tecla) ficam aqui, puros e testados; a camada gráfica só conhece retângulos e texto.

use arcantia_protocol::Vec3;

pub const VIRTUAL_WIDTH: f32 = 1920.0;
pub const VIRTUAL_HEIGHT: f32 = 1080.0;

/// Cor RGBA (0–1), igual ao `FLinearColor` do UE.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// A mesma cor com outra opacidade.
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Mistura linear com `other` (`t` = 0 → esta, 1 → a outra).
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            mix(self.r, other.r),
            mix(self.g, other.g),
            mix(self.b, other.b),
            mix(self.a, other.a),
        )
    }
}

/// Paleta do tema do ARCANTIA (pergaminho escuro, ouro velho e tinta), como em `arcantia-ui`.
pub mod palette {
    use super::Rgba;
    /// Fundo dos painéis (tinta quase preta, translúcida).
    pub const PANEL: Rgba = Rgba::new(0.035, 0.028, 0.022, 0.80);
    pub const PANEL_LIGHT: Rgba = Rgba::new(0.10, 0.08, 0.06, 0.80);
    /// Faixa de título dos painéis (degradê de cima para baixo).
    pub const HEADER_TOP: Rgba = Rgba::new(0.30, 0.21, 0.09, 0.95);
    pub const HEADER_BOTTOM: Rgba = Rgba::new(0.13, 0.09, 0.04, 0.95);
    /// Linhas alternadas em listas.
    pub const STRIPE: Rgba = Rgba::new(1.0, 0.92, 0.75, 0.05);
    pub const FRAME: Rgba = Rgba::new(0.80, 0.63, 0.30, 0.90);
    pub const FRAME_DIM: Rgba = Rgba::new(0.80, 0.63, 0.30, 0.35);
    pub const TEXT: Rgba = Rgba::new(0.97, 0.94, 0.86, 1.0);
    pub const MUTED: Rgba = Rgba::new(0.74, 0.70, 0.62, 1.0);
    pub const GOLD: Rgba = Rgba::new(1.0, 0.80, 0.36, 1.0);
    pub const GOOD: Rgba = Rgba::new(0.48, 0.90, 0.46, 1.0);
    pub const BAD: Rgba = Rgba::new(1.0, 0.38, 0.32, 1.0);
    pub const WARN: Rgba = Rgba::new(1.0, 0.76, 0.28, 1.0);
    pub const INFO: Rgba = Rgba::new(0.55, 0.78, 1.0, 1.0);
    pub const HEALTH_TOP: Rgba = Rgba::new(0.92, 0.22, 0.18, 1.0);
    pub const HEALTH_BOTTOM: Rgba = Rgba::new(0.55, 0.06, 0.06, 1.0);
    pub const HEALTH_BACK: Rgba = Rgba::new(0.12, 0.03, 0.03, 0.85);
    pub const FRIEND_BAR: Rgba = Rgba::new(0.35, 0.80, 0.40, 1.0);
    /// Contorno do texto (legível sobre qualquer cenário).
    pub const OUTLINE: Rgba = Rgba::new(0.0, 0.0, 0.0, 0.90);
    pub const SHADOW: Rgba = Rgba::new(0.0, 0.0, 0.0, 0.65);
}

/// Peso da fonte: no jogo, `Regular` = Roboto e `Bold` = Roboto Black (a fonte de campo de
/// distância da engine, nítida em qualquer tamanho).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Bold,
}

/// Alinhamento horizontal em relação ao `x` do texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Aparência de um texto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Altura da linha em pixels da tela virtual.
    pub size: f32,
    pub weight: Weight,
    pub color: Rgba,
    /// Contorno em volta das letras.
    pub outline: Option<Rgba>,
    /// Sombra projetada (para baixo e à direita).
    pub shadow: bool,
    pub align: Align,
}

impl TextStyle {
    /// Texto corrido: regular, com sombra.
    pub const fn body(size: f32, color: Rgba) -> Self {
        Self {
            size,
            weight: Weight::Regular,
            color,
            outline: None,
            shadow: true,
            align: Align::Left,
        }
    }

    /// Destaque: negrito, com sombra.
    pub const fn bold(size: f32, color: Rgba) -> Self {
        Self {
            weight: Weight::Bold,
            ..Self::body(size, color)
        }
    }

    /// Sobre o cenário (sem painel atrás): negrito com contorno.
    pub const fn outlined(size: f32, color: Rgba) -> Self {
        Self {
            outline: Some(palette::OUTLINE),
            shadow: false,
            ..Self::bold(size, color)
        }
    }

    pub const fn align(self, align: Align) -> Self {
        Self { align, ..self }
    }
}

/// Tamanhos de texto do HUD (altura da linha na tela virtual).
pub mod size {
    pub const SMALL: f32 = 22.0;
    pub const BODY: f32 = 26.0;
    pub const LARGE: f32 = 30.0;
    pub const TITLE: f32 = 36.0;
    pub const HUGE: f32 = 64.0;
}

/// Um comando de desenho.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCmd {
    /// Retângulo preenchido.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    },
    /// Retângulo em degradê vertical (`top` em cima, `bottom` embaixo).
    Gradient {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        top: Rgba,
        bottom: Rgba,
    },
    /// Texto; `y` é o topo da linha e `x` depende do alinhamento.
    Text {
        x: f32,
        y: f32,
        text: String,
        style: TextStyle,
    },
    /// Trechos com estilos diferentes na mesma linha, um depois do outro (quem desenha mede
    /// cada trecho): `Ana:` em negrito dourado e a mensagem em texto corrido.
    Spans {
        x: f32,
        y: f32,
        spans: Vec<(String, TextStyle)>,
    },
    /// Texto preso a um ponto do mundo (nome sobre a cabeça), deslocado `dy` pixels virtuais na
    /// tela. A camada gráfica projeta com a câmera do jogo e descarta o que estiver atrás dela.
    WorldText {
        world: Vec3,
        dy: f32,
        text: String,
        style: TextStyle,
    },
    /// Barra (vida) centrada num ponto do mundo, deslocada `dy` pixels virtuais na tela.
    WorldBar {
        world: Vec3,
        dy: f32,
        w: f32,
        h: f32,
        fraction: f32,
        fill: Rgba,
        back: Rgba,
    },
}

/// Tudo o que o HUD desenha em um quadro.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HudFrame {
    pub commands: Vec<DrawCmd>,
}

/// Altura da faixa de título dos painéis.
pub const HEADER_HEIGHT: f32 = 44.0;
/// Altura de uma linha de lista nos painéis.
pub const ROW_HEIGHT: f32 = 34.0;
/// Margem interna dos painéis.
pub const PAD: f32 = 14.0;

/// Linha de um painel: texto à esquerda e, opcionalmente, um valor alinhado à direita.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub text: String,
    pub color: Rgba,
    pub value: Option<(String, Rgba)>,
}

impl Row {
    pub fn new(text: impl Into<String>, color: Rgba) -> Self {
        Self {
            text: text.into(),
            color,
            value: None,
        }
    }

    pub fn value(mut self, value: impl Into<String>, color: Rgba) -> Self {
        self.value = Some((value.into(), color));
        self
    }
}

impl HudFrame {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        self.commands.push(DrawCmd::Rect { x, y, w, h, color });
    }

    pub fn gradient(&mut self, x: f32, y: f32, w: f32, h: f32, top: Rgba, bottom: Rgba) {
        self.commands.push(DrawCmd::Gradient {
            x,
            y,
            w,
            h,
            top,
            bottom,
        });
    }

    /// Moldura de espessura `t` por dentro do retângulo.
    pub fn border(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: Rgba) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y + t, t, h - 2.0 * t, color);
        self.rect(x + w - t, y + t, t, h - 2.0 * t, color);
    }

    pub fn text(&mut self, x: f32, y: f32, text: impl Into<String>, style: TextStyle) {
        self.commands.push(DrawCmd::Text {
            x,
            y,
            text: text.into(),
            style,
        });
    }

    pub fn spans(&mut self, x: f32, y: f32, spans: Vec<(String, TextStyle)>) {
        self.commands.push(DrawCmd::Spans { x, y, spans });
    }

    pub fn world_text(&mut self, world: Vec3, dy: f32, text: impl Into<String>, style: TextStyle) {
        self.commands.push(DrawCmd::WorldText {
            world,
            dy,
            text: text.into(),
            style,
        });
    }

    pub fn world_bar(&mut self, world: Vec3, dy: f32, w: f32, h: f32, fraction: f32, fill: Rgba) {
        self.commands.push(DrawCmd::WorldBar {
            world,
            dy,
            w,
            h,
            fraction: fraction.clamp(0.0, 1.0),
            fill,
            back: palette::HEALTH_BACK,
        });
    }

    /// Fundo de painel: corpo escuro, moldura dourada e cantos marcados.
    pub fn frame_box(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.gradient(x, y, w, h, palette::PANEL_LIGHT, palette::PANEL);
        self.border(x, y, w, h, 2.0, palette::FRAME_DIM);
        // Cantos dourados (detalhe de moldura de pergaminho).
        let c = 14.0;
        for (cx, cy) in [
            (x, y),
            (x + w - c, y),
            (x, y + h - 3.0),
            (x + w - c, y + h - 3.0),
        ] {
            self.rect(cx, cy, c, 3.0, palette::FRAME);
        }
        for (cx, cy) in [
            (x, y),
            (x + w - 3.0, y),
            (x, y + h - c),
            (x + w - 3.0, y + h - c),
        ] {
            self.rect(cx, cy, 3.0, c, palette::FRAME);
        }
    }

    /// Painel com faixa de título e linhas (texto à esquerda, valor à direita). Devolve a altura.
    pub fn panel(&mut self, x: f32, y: f32, width: f32, title: &str, rows: &[Row]) -> f32 {
        let height = HEADER_HEIGHT + ROW_HEIGHT * rows.len() as f32 + PAD;
        self.frame_box(x, y, width, height);
        self.gradient(
            x + 3.0,
            y + 3.0,
            width - 6.0,
            HEADER_HEIGHT - 3.0,
            palette::HEADER_TOP,
            palette::HEADER_BOTTOM,
        );
        self.rect(x + 3.0, y + HEADER_HEIGHT, width - 6.0, 2.0, palette::FRAME);
        self.text(
            x + PAD,
            y + (HEADER_HEIGHT - size::LARGE) / 2.0 + 1.0,
            title,
            TextStyle::bold(size::LARGE, palette::GOLD),
        );
        let mut row_y = y + HEADER_HEIGHT + PAD / 2.0;
        for (i, row) in rows.iter().enumerate() {
            if i % 2 == 1 {
                self.rect(x + 4.0, row_y, width - 8.0, ROW_HEIGHT, palette::STRIPE);
            }
            let text_y = row_y + (ROW_HEIGHT - size::BODY) / 2.0;
            self.text(
                x + PAD,
                text_y,
                row.text.clone(),
                TextStyle::bold(size::BODY, row.color),
            );
            if let Some((value, color)) = &row.value {
                self.text(
                    x + width - PAD,
                    text_y,
                    value.clone(),
                    TextStyle::bold(size::BODY, *color).align(Align::Right),
                );
            }
            row_y += ROW_HEIGHT;
        }
        height
    }

    /// Barra com fundo, preenchimento em degradê, brilho no topo, moldura e texto central.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fraction: f32,
        (top, bottom): (Rgba, Rgba),
        label: Option<String>,
    ) {
        let fraction = fraction.clamp(0.0, 1.0);
        self.rect(x, y, w, h, palette::HEALTH_BACK);
        if fraction > 0.0 {
            let fill = (w - 4.0) * fraction;
            self.gradient(x + 2.0, y + 2.0, fill, h - 4.0, top, bottom);
            self.rect(
                x + 2.0,
                y + 2.0,
                fill,
                (h - 4.0) * 0.3,
                Rgba::new(1.0, 1.0, 1.0, 0.18),
            );
        }
        self.border(x, y, w, h, 2.0, palette::FRAME);
        if let Some(label) = label {
            let s = (h - 4.0).clamp(size::SMALL, size::BODY);
            self.text(
                x + w / 2.0,
                y + (h - s) / 2.0,
                label,
                TextStyle::outlined(s, palette::TEXT).align(Align::Center),
            );
        }
    }

    /// Selo de tecla (`[E]`): caixa dourada com a letra. Devolve a largura usada.
    pub fn key_badge(&mut self, x: f32, y: f32, label: &str, height: f32) -> f32 {
        let w = (text_width(label, height * 0.75, Weight::Bold) + 16.0).max(height);
        self.gradient(
            x,
            y,
            w,
            height,
            palette::GOLD,
            palette::WARN.lerp(palette::HEADER_BOTTOM, 0.5),
        );
        self.border(x, y, w, height, 2.0, palette::HEADER_BOTTOM);
        self.text(
            x + w / 2.0,
            y + height * 0.125,
            label,
            TextStyle::bold(height * 0.75, palette::HEADER_BOTTOM).align(Align::Center),
        );
        w
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// A fonte em negrito do jogo (de campo de distância, gerada só com Latin-1) não tem travessões,
/// reticências nem aspas curvas: viram os equivalentes ASCII, e o resto fora do Latin-1 vira `?`
/// (melhor que um quadrado vazio).
pub fn bold_safe(text: &str) -> std::borrow::Cow<'_, str> {
    if text.chars().all(|c| (c as u32) < 0x100) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{2013}' | '\u{2014}' | '\u{2212}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2026}' => out.push_str("..."),
            '\u{2022}' | '\u{25CF}' => out.push('\u{B7}'),
            c if (c as u32) < 0x100 => out.push(c),
            _ => out.push('?'),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Largura aproximada de um texto na tela virtual (para montar caixas em volta). A camada
/// gráfica mede de verdade para alinhar; aqui a conta erra para mais, nunca para menos.
pub fn text_width(text: &str, size: f32, weight: Weight) -> f32 {
    let per_char = match weight {
        Weight::Regular => 0.52,
        Weight::Bold => 0.62,
    };
    text.chars().count() as f32 * size * per_char
}

/// Converte coordenadas virtuais para a tela real.
pub fn to_screen(x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
    (x * width / VIRTUAL_WIDTH, y * height / VIRTUAL_HEIGHT)
}

/// Altura de texto na tela real para um tamanho virtual (mínimo de 10 px para continuar legível).
pub fn screen_text_size(size: f32, height: f32) -> f32 {
    (size * height / VIRTUAL_HEIGHT).max(10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        assert_eq!(to_screen(960.0, 540.0, 3840.0, 2160.0), (1920.0, 1080.0));
        assert!((screen_text_size(24.0, 2160.0) - 48.0).abs() < 1e-4);
        assert!((screen_text_size(24.0, 200.0) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn panel_has_frame_title_rows_and_right_aligned_values() {
        let mut f = HudFrame::default();
        let h = f.panel(
            10.0,
            10.0,
            300.0,
            "Inventário",
            &[
                Row::new("Poção", palette::TEXT).value("×3", palette::GOLD),
                Row::new("Seda", palette::TEXT),
            ],
        );
        assert!(h >= HEADER_HEIGHT + 2.0 * ROW_HEIGHT);
        let texts: Vec<(&str, Align)> = f
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, style, .. } => Some((text.as_str(), style.align)),
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            [
                ("Inventário", Align::Left),
                ("Poção", Align::Left),
                ("×3", Align::Right),
                ("Seda", Align::Left)
            ]
        );
        // A moldura cobre o painel inteiro.
        assert!(f.commands.iter().any(
            |c| matches!(c, DrawCmd::Gradient { x, y, w, h: hh, .. } if *x == 10.0 && *y == 10.0 && *w == 300.0 && (*hh - h).abs() < 1e-3)
        ));
    }

    #[test]
    fn bar_fill_follows_fraction_and_stays_inside() {
        let fills = |fraction: f32| {
            let mut f = HudFrame::default();
            f.bar(
                0.0,
                0.0,
                204.0,
                20.0,
                fraction,
                (palette::HEALTH_TOP, palette::HEALTH_BOTTOM),
                None,
            );
            f.commands
                .iter()
                .filter_map(|c| match c {
                    DrawCmd::Gradient { w, .. } => Some(*w),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(fills(0.5), [100.0]);
        assert_eq!(fills(2.0), [200.0], "nunca passa da moldura");
        assert!(fills(0.0).is_empty());
    }

    #[test]
    fn bold_font_gets_only_latin1() {
        assert!(matches!(
            bold_safe("Nível 3 ×2"),
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(bold_safe("PvP — duelo… “ok” ●"), "PvP - duelo... \"ok\" ·");
        assert_eq!(bold_safe("魔法"), "??");
    }

    #[test]
    fn lerp_mixes_colors() {
        let c = Rgba::new(0.0, 0.0, 0.0, 0.0).lerp(Rgba::new(1.0, 0.5, 0.0, 1.0), 0.5);
        assert_eq!(c, Rgba::new(0.5, 0.25, 0.0, 0.5));
    }
}
