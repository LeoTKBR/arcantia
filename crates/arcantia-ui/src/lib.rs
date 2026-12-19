//! Identidade visual do ARCANTIA: tema **bruxo** (violeta-noite, ouro e azul arcano), artes em
//! pixel art geradas no Pixellab (`assets/ui/`, embutidas no binário) e widgets prontos.
//!
//! Usado pelo launcher (jogadores) e pelo `arcantia-host` (painel do anfitrião). Nada aqui
//! conhece rede ou jogo: só aparência.

pub mod art;
pub mod theme;
pub mod widgets;

pub use art::{Art, Icon};
pub use eframe::egui;
