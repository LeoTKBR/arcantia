//! Comandos de desenho do HUD: o modelo ([`super::Hud`]) gera um [`HudFrame`] puro, e a camada
//! gráfica (no jogo: `ue::overlay`, sobre o canvas do `AHUD`) só executa os comandos.
//!
//! Coordenadas em uma tela **virtual de 1920×1080**; quem desenha escala para o tamanho real
//! (`x · largura/1920`, `y · altura/1080`, texto · altura/1080).

use hlmp_protocol::Vec3;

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
}

/// Paleta do tema do HLMP (tons de pergaminho e dourado, como em `hlmp-ui`).
pub mod palette {
    use super::Rgba;
    pub const PANEL: Rgba = Rgba::new(0.05, 0.04, 0.03, 0.62);
    pub const TEXT: Rgba = Rgba::new(0.95, 0.91, 0.80, 1.0);
    pub const MUTED: Rgba = Rgba::new(0.70, 0.66, 0.58, 1.0);
    pub const GOLD: Rgba = Rgba::new(0.93, 0.76, 0.35, 1.0);
    pub const GOOD: Rgba = Rgba::new(0.45, 0.85, 0.45, 1.0);
    pub const BAD: Rgba = Rgba::new(0.95, 0.35, 0.30, 1.0);
    pub const WARN: Rgba = Rgba::new(0.98, 0.75, 0.30, 1.0);
    pub const HEALTH: Rgba = Rgba::new(0.75, 0.12, 0.12, 0.9);
    pub const HEALTH_BACK: Rgba = Rgba::new(0.15, 0.05, 0.05, 0.8);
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
    /// Texto na tela (canto superior esquerdo em `x`,`y`).
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Rgba,
        scale: f32,
    },
    /// Texto centrado acima de um ponto do mundo (nome sobre a cabeça). A camada gráfica
    /// projeta com a câmera do jogo e descarta o que estiver atrás dela.
    WorldText {
        world: Vec3,
        text: String,
        color: Rgba,
        scale: f32,
    },
}

/// Tudo o que o HUD desenha em um quadro.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HudFrame {
    pub commands: Vec<DrawCmd>,
}

/// Altura aproximada de uma linha de texto com escala 1 (fonte padrão do UE) na tela virtual.
pub const LINE_HEIGHT: f32 = 20.0;

impl HudFrame {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        self.commands.push(DrawCmd::Rect { x, y, w, h, color });
    }

    pub fn text(&mut self, x: f32, y: f32, text: impl Into<String>, color: Rgba) {
        self.commands.push(DrawCmd::Text {
            x,
            y,
            text: text.into(),
            color,
            scale: 1.0,
        });
    }

    pub fn world_text(&mut self, world: Vec3, text: impl Into<String>, color: Rgba) {
        self.commands.push(DrawCmd::WorldText {
            world,
            text: text.into(),
            color,
            scale: 1.0,
        });
    }

    /// Painel com título e linhas, a partir de (`x`,`y`). Devolve a altura usada.
    pub fn panel(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        title: &str,
        lines: &[(String, Rgba)],
    ) -> f32 {
        let height = LINE_HEIGHT * (lines.len() as f32 + 1.0) + 12.0;
        self.rect(x, y, width, height, palette::PANEL);
        self.text(x + 8.0, y + 4.0, title, palette::GOLD);
        for (i, (line, color)) in lines.iter().enumerate() {
            self.text(
                x + 8.0,
                y + 4.0 + LINE_HEIGHT * (i as f32 + 1.0),
                line.clone(),
                *color,
            );
        }
        height
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// Converte coordenadas virtuais para a tela real.
pub fn to_screen(x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
    (x * width / VIRTUAL_WIDTH, y * height / VIRTUAL_HEIGHT)
}

/// Escala de texto para a tela real (mínimo 0,5 para continuar legível).
pub fn text_scale(scale: f32, height: f32) -> f32 {
    (scale * height / VIRTUAL_HEIGHT).max(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        assert_eq!(to_screen(960.0, 540.0, 3840.0, 2160.0), (1920.0, 1080.0));
        assert!((text_scale(1.0, 2160.0) - 2.0).abs() < 1e-6);
        assert!((text_scale(1.0, 100.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn panel_emits_background_title_and_lines() {
        let mut f = HudFrame::default();
        let h = f.panel(
            10.0,
            10.0,
            200.0,
            "Jogadores",
            &[("Ana".into(), palette::TEXT), ("Bia".into(), palette::TEXT)],
        );
        assert_eq!(f.commands.len(), 4);
        assert!(h > LINE_HEIGHT * 3.0);
        assert!(matches!(f.commands[0], DrawCmd::Rect { .. }));
    }
}
