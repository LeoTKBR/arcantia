//! Artes em pixel art (geradas no Pixellab, revisadas e versionadas em `assets/ui/`).
//!
//! Os PNGs são embutidos no binário (`include_bytes!`): o executável funciona sozinho, sem
//! pasta de assets. Para trocar uma arte: `node tools/assets/pixellab-generate.mjs <nome>`,
//! revise em `assets/generated/` e copie para `assets/ui/`.

use eframe::egui::{self, ColorImage, IconData, TextureHandle, TextureOptions};

macro_rules! asset {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/ui/",
            $name,
            ".png"
        ))
    };
}

const APP_ICON: &[u8] = asset!("app-icon");
const SERVER_ICON: &[u8] = asset!("server-icon");
const LAUNCHER_BANNER: &[u8] = asset!("launcher-banner");
const SERVER_BANNER: &[u8] = asset!("server-banner");

/// Ícones pequenos (32×32) para títulos e botões.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Varinha com faísca: jogar / iniciar.
    Wand,
    /// Chapéu de bruxo: jogadores / conta.
    Hat,
    /// Bola de cristal: servidor.
    Crystal,
    /// Escudo com runa: segurança.
    Shield,
    /// Pergaminho: registro / log.
    Scroll,
    /// Poção: personagem / saves.
    Potion,
}

impl Icon {
    pub const ALL: [Icon; 6] = [
        Icon::Wand,
        Icon::Hat,
        Icon::Crystal,
        Icon::Shield,
        Icon::Scroll,
        Icon::Potion,
    ];

    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Wand => asset!("icon-play"),
            Icon::Hat => asset!("icon-players"),
            Icon::Crystal => asset!("icon-server"),
            Icon::Shield => asset!("icon-shield"),
            Icon::Scroll => asset!("icon-scroll"),
            Icon::Potion => asset!("icon-potion"),
        }
    }
}

/// Qual aplicativo (muda ícone e banner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    Launcher,
    Server,
}

fn decode(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

/// Ícone da janela (barra de título / barra de tarefas).
pub fn window_icon(app: App) -> Option<IconData> {
    let bytes = match app {
        App::Launcher => APP_ICON,
        App::Server => SERVER_ICON,
    };
    let (rgba, width, height) = decode(bytes)?;
    Some(IconData {
        rgba,
        width,
        height,
    })
}

fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let (rgba, w, h) = decode(bytes)?;
    let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    // Pixel art: sem suavização ao ampliar.
    Some(ctx.load_texture(name, image, TextureOptions::NEAREST))
}

/// Texturas carregadas uma vez por aplicativo.
#[derive(Clone)]
pub struct Art {
    pub logo: Option<TextureHandle>,
    pub banner: Option<TextureHandle>,
    icons: Vec<(Icon, TextureHandle)>,
}

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Art")
            .field("logo", &self.logo.is_some())
            .field("banner", &self.banner.is_some())
            .field("icons", &self.icons.len())
            .finish()
    }
}

impl Art {
    pub fn load(ctx: &egui::Context, app: App) -> Self {
        let (logo, banner) = match app {
            App::Launcher => (APP_ICON, LAUNCHER_BANNER),
            App::Server => (SERVER_ICON, SERVER_BANNER),
        };
        Self {
            logo: texture(ctx, "arcantia-logo", logo),
            banner: texture(ctx, "arcantia-banner", banner),
            icons: Icon::ALL
                .iter()
                .filter_map(|&i| {
                    texture(ctx, &format!("arcantia-icon-{i:?}"), i.bytes()).map(|t| (i, t))
                })
                .collect(),
        }
    }

    pub fn icon(&self, icon: Icon) -> Option<&TextureHandle> {
        self.icons.iter().find(|(i, _)| *i == icon).map(|(_, t)| t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_art_decodes() {
        for app in [App::Launcher, App::Server] {
            let icon = window_icon(app).unwrap();
            assert_eq!((icon.width, icon.height), (128, 128));
        }
        for bytes in [LAUNCHER_BANNER, SERVER_BANNER] {
            let (_, w, h) = decode(bytes).unwrap();
            assert_eq!((w, h), (400, 160));
        }
        for icon in Icon::ALL {
            let (_, w, h) = decode(icon.bytes()).unwrap();
            assert_eq!((w, h), (32, 32), "{icon:?}");
        }
    }
}
