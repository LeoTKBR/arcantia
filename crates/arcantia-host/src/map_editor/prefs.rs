//! Preferências locais do editor do mapa: imagem de fundo e calibração, grade e camadas.
//!
//! Ficam **nesta máquina**, fora do mapa e do repositório: `%APPDATA%\arcantia\config\painel-mapa.toml`
//! (mesma pasta do `launcher.toml`), uma entrada por pasta de mapa. A imagem nunca é copiada:
//! guarda-se só o caminho.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::calib::Calibration;

/// Imagem de fundo de um mapa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Background {
    pub path: PathBuf,
    #[serde(default)]
    pub calibration: Option<Calibration>,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default = "yes")]
    pub visible: bool,
}

impl Background {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            calibration: None,
            opacity: default_opacity(),
            visible: true,
        }
    }
}

/// Preferências de uma pasta de mapa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapPrefs {
    pub background: Option<Background>,
    /// Encaixar na grade ao arrastar e criar.
    pub snap: bool,
    /// Passo do encaixe (m).
    pub snap_m: f32,
    /// Categorias e sobreposições escondidas (nomes de `LayerId`).
    pub hidden: Vec<String>,
}

impl Default for MapPrefs {
    fn default() -> Self {
        Self {
            background: None,
            snap: false,
            snap_m: 1.0,
            hidden: Vec::new(),
        }
    }
}

/// Arquivo inteiro: preferências por pasta de mapa.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrefsFile {
    pub maps: BTreeMap<String, MapPrefs>,
}

impl PrefsFile {
    /// Onde o arquivo fica nesta máquina.
    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "arcantia")
            .map(|d| d.config_dir().join("painel-mapa.toml"))
    }

    /// Lê (arquivo ausente ou quebrado = vazio: são só preferências).
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    pub fn for_map(&self, map_dir: &Path) -> MapPrefs {
        self.maps.get(&key(map_dir)).cloned().unwrap_or_default()
    }

    pub fn set_for_map(&mut self, map_dir: &Path, prefs: MapPrefs) {
        self.maps.insert(key(map_dir), prefs);
    }
}

fn key(map_dir: &Path) -> String {
    map_dir.display().to_string()
}

fn default_opacity() -> f32 {
    0.6
}

fn yes() -> bool {
    true
}
