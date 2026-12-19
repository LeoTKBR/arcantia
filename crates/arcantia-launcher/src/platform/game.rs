//! Localiza a instalação do Hogwarts Legacy e decide **como** iniciá-lo.
//!
//! O jogo é sempre iniciado pela loja onde foi comprado (Steam/Epic), como o próprio jogador
//! faria: o launcher não contorna DRM nem a loja. Só a instalação manual (sem loja detectada)
//! abre o executável diretamente.
//!
//! A instalação pode estar em **qualquer pasta**: ela vem da loja, das chaves de desinstalação
//! do Windows, do próprio jogo aberto ou do que o jogador apontar ([`GameInstall::from_path`]).
//!
//! Os parsers (`libraryfolders.vdf`, `appmanifest_*.acf`, manifestos `.item` da Epic) e a
//! normalização de caminhos são puros e testados; o acesso ao registro/arquivos fica em
//! [`detect`].

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::launch::{self, sys};
use super::process::{GAME_BINARY_DIR, GAME_PROCESS};

/// AppID do Hogwarts Legacy na Steam.
pub const STEAM_APP_ID: u32 = 990_080;
/// Executável da raiz da instalação (o real fica em `Phoenix\Binaries\Win64`).
pub const ROOT_EXE: &str = GAME_PROCESS;

/// De onde o jogo veio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Store {
    Steam,
    /// `launch_id` = `namespace:item:app` (ou só `app`), usado na URL da Epic.
    Epic {
        launch_id: String,
    },
    /// Executável escolhido à mão.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInstall {
    /// `...\Hogwarts Legacy\HogwartsLegacy.exe`.
    pub exe: PathBuf,
    pub store: Store,
}

impl GameInstall {
    /// URL de inicialização da loja, se houver.
    pub fn launch_url(&self) -> Option<String> {
        match &self.store {
            Store::Steam => Some(format!("steam://rungameid/{STEAM_APP_ID}")),
            Store::Epic { launch_id } => Some(format!(
                "com.epicgames.launcher://apps/{}?action=launch&silent=true",
                launch_id.replace(':', "%3A")
            )),
            Store::Manual => None,
        }
    }

    pub fn store_label(&self) -> &'static str {
        match self.store {
            Store::Steam => "Steam",
            Store::Epic { .. } => "Epic Games",
            Store::Manual => "manual",
        }
    }

    /// Instalação a partir do que o jogador apontou: a pasta do jogo, o executável da raiz ou
    /// o executável real. Se a pasta é de uma loja, usa a loja para iniciar.
    pub fn from_path(path: &Path) -> Self {
        let root = install_root(path);
        let known = [detect_steam(), detect_epic()];
        if let Some(store) = known
            .into_iter()
            .flatten()
            .find(|g| same_path(g.root(), &root))
        {
            return store;
        }
        let store = if in_steam_library(&root) {
            Store::Steam
        } else {
            Store::Manual
        };
        Self {
            exe: root.join(ROOT_EXE),
            store,
        }
    }

    /// Pasta da instalação.
    pub fn root(&self) -> &Path {
        self.exe.parent().unwrap_or(Path::new(""))
    }

    /// Executável real (`Phoenix\Binaries\Win64\HogwartsLegacy.exe`).
    pub fn real_exe(&self) -> PathBuf {
        let dir: PathBuf = GAME_BINARY_DIR.iter().collect();
        self.root().join(dir).join(GAME_PROCESS)
    }

    /// O que abrir na instalação manual: o executável da raiz ou, sem ele, o real.
    pub fn launch_exe(&self) -> PathBuf {
        if self.exe.exists() {
            self.exe.clone()
        } else {
            self.real_exe()
        }
    }

    /// O que falta para esta instalação servir (`None` = está completa).
    pub fn problem(&self) -> Option<String> {
        let real = self.real_exe();
        if real.exists() {
            None
        } else if !self.root().exists() {
            Some(format!("a pasta {} não existe", self.root().display()))
        } else {
            Some(format!(
                "{} não parece ser a pasta do jogo: falta {}",
                self.root().display(),
                real.display()
            ))
        }
    }
}

/// Pasta raiz da instalação a partir da própria pasta, do executável da raiz, do executável
/// real ou de qualquer pasta no caminho até ele.
pub fn install_root(path: &Path) -> PathBuf {
    let is_exe = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    let dir = match path.parent() {
        Some(parent) if is_exe => parent,
        _ => path,
    };
    // Sobe de `Phoenix\Binaries\Win64`, `Phoenix\Binaries` ou `Phoenix` até a raiz.
    for depth in (1..=GAME_BINARY_DIR.len()).rev() {
        let names = dir.iter().rev().take(depth);
        let expected = GAME_BINARY_DIR[..depth].iter().rev();
        if dir.iter().count() > depth && names.zip(expected).all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return dir.ancestors().nth(depth).unwrap_or(dir).to_path_buf();
        }
    }
    dir.to_path_buf()
}

fn in_steam_library(root: &Path) -> bool {
    let lower = root
        .to_string_lossy()
        .to_ascii_lowercase()
        .replace('\\', "/");
    lower.contains("/steamapps/common/")
}

/// Mesmo caminho, sem diferenciar maiúsculas, o tipo de barra nem a barra final.
fn same_path(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        p.to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_lowercase()
    };
    key(a) == key(b)
}

/// Valores das chaves `key` num arquivo VDF/ACF da Steam (formato `"chave"  "valor"`).
pub fn vdf_values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('"').skip(1).step_by(2);
            let k = parts.next()?;
            let v = parts.next()?;
            k.eq_ignore_ascii_case(key).then(|| v.replace(r"\\", r"\"))
        })
        .collect()
}

/// Pastas de biblioteca listadas em `steamapps/libraryfolders.vdf`.
pub fn steam_libraries(steam_root: &Path, vdf: &str) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    for path in vdf_values(vdf, "path") {
        let p = PathBuf::from(path);
        if !libs.contains(&p) {
            libs.push(p);
        }
    }
    libs
}

/// Manifesto `.item` da Epic (somente os campos usados).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicManifest {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    app_name: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
}

/// Instalação descrita por um manifesto da Epic, se for o Hogwarts Legacy.
pub fn parse_epic_manifest(json: &str) -> Option<GameInstall> {
    let m: EpicManifest = serde_json::from_str(json).ok()?;
    let is_game = m
        .display_name
        .to_ascii_lowercase()
        .contains("hogwarts legacy")
        || m.launch_executable
            .to_ascii_lowercase()
            .ends_with("hogwartslegacy.exe");
    if !is_game || m.install_location.is_empty() || m.app_name.is_empty() {
        return None;
    }
    let launch_id = if m.catalog_namespace.is_empty() || m.catalog_item_id.is_empty() {
        m.app_name.clone()
    } else {
        format!(
            "{}:{}:{}",
            m.catalog_namespace, m.catalog_item_id, m.app_name
        )
    };
    Some(GameInstall {
        exe: PathBuf::from(&m.install_location).join(ROOT_EXE),
        store: Store::Epic { launch_id },
    })
}

/// Procura o jogo: lojas, jogo aberto agora e programas instalados no Windows.
pub fn detect() -> Option<GameInstall> {
    detect_steam()
        .or_else(detect_epic)
        .or_else(detect_running)
        .or_else(detect_installed)
}

/// Instalação salva na configuração, se ainda vale; senão, a detectada. Se nada servir, devolve
/// a salva mesmo assim, para a interface explicar o que falta nela ([`GameInstall::problem`]).
pub fn saved_or_detected(saved: Option<&Path>) -> Option<GameInstall> {
    let saved = saved.map(GameInstall::from_path);
    if saved.as_ref().is_some_and(|g| g.problem().is_none()) {
        return saved;
    }
    detect().or(saved)
}

/// Aprende o caminho pelo jogo que está aberto agora.
pub fn detect_running() -> Option<GameInstall> {
    launch::running_game_exe()
        .map(|exe| GameInstall::from_path(&exe))
        .filter(|g| g.problem().is_none())
}

/// Chaves de desinstalação do Windows.
fn detect_installed() -> Option<GameInstall> {
    sys::installed_programs()
        .into_iter()
        .filter_map(|(name, location)| uninstall_location(&name, &location))
        .map(|dir| GameInstall::from_path(&dir))
        .find(|g| g.problem().is_none())
}

/// Pasta de um programa instalado, se for o jogo.
fn uninstall_location(display_name: &str, install_location: &str) -> Option<PathBuf> {
    let location = install_location.trim().trim_matches('"').trim();
    (display_name
        .to_ascii_lowercase()
        .contains("hogwarts legacy")
        && !location.is_empty())
    .then(|| PathBuf::from(location))
}

fn detect_steam() -> Option<GameInstall> {
    let root = sys::steam_path()?;
    let vdf = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf"))
        .unwrap_or_default();
    steam_libraries(&root, &vdf).into_iter().find_map(|lib| {
        let steamapps = lib.join("steamapps");
        let acf =
            std::fs::read_to_string(steamapps.join(format!("appmanifest_{STEAM_APP_ID}.acf")))
                .ok()?;
        let dir = vdf_values(&acf, "installdir").into_iter().next()?;
        let exe = steamapps.join("common").join(dir).join(ROOT_EXE);
        Some(GameInstall {
            exe,
            store: Store::Steam,
        })
        .filter(|g| g.problem().is_none())
    })
}

fn detect_epic() -> Option<GameInstall> {
    let program_data = std::env::var_os("ProgramData")?;
    let dir = PathBuf::from(program_data).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|json| parse_epic_manifest(&json))
        .find(|g| g.problem().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_library_folders() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps"
		{
			"228980"		"0"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
			"990080"		"85000000000"
		}
	}
}"#;
        let libs = steam_libraries(Path::new(r"C:\Program Files (x86)\Steam"), vdf);
        assert_eq!(
            libs,
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"990080\"\n\t\"installdir\"\t\t\"Hogwarts Legacy\"\n}";
        assert_eq!(vdf_values(acf, "installdir"), ["Hogwarts Legacy"]);
    }

    #[test]
    fn epic_manifest() {
        let json = r#"{
            "DisplayName": "Hogwarts Legacy",
            "InstallLocation": "E:\\Epic\\HogwartsLegacy",
            "LaunchExecutable": "HogwartsLegacy.exe",
            "AppName": "app123",
            "CatalogNamespace": "ns",
            "CatalogItemId": "item"
        }"#;
        let game = parse_epic_manifest(json).unwrap();
        assert_eq!(
            game.exe,
            PathBuf::from(r"E:\Epic\HogwartsLegacy").join(ROOT_EXE)
        );
        assert_eq!(
            game.launch_url().unwrap(),
            "com.epicgames.launcher://apps/ns%3Aitem%3Aapp123?action=launch&silent=true"
        );
        assert!(
            parse_epic_manifest(
                r#"{"DisplayName":"Outro jogo","InstallLocation":"x","AppName":"a"}"#
            )
            .is_none()
        );
    }

    /// Caminho com o separador da plataforma do teste.
    fn path(parts: &[&str]) -> PathBuf {
        parts.iter().collect()
    }

    #[test]
    fn any_chosen_path_leads_to_the_root() {
        let root = path(&["Jogos", "HL"]);
        for tail in [
            &[][..],
            &["HogwartsLegacy.exe"],
            &["Phoenix"],
            &["Phoenix", "Binaries"],
            &["phoenix", "binaries", "win64"],
            &["Phoenix", "Binaries", "Win64", "hogwartslegacy.EXE"],
        ] {
            assert_eq!(install_root(&root.join(path(tail))), root, "{tail:?}");
        }
        // "Phoenix" solto não tem raiz acima; uma pasta Win64 qualquer não é a do jogo.
        assert_eq!(install_root(Path::new("Phoenix")), Path::new("Phoenix"));
        let other = path(&["Jogos", "Outro", "Binaries", "Win64"]);
        assert_eq!(install_root(&other), other);
    }

    #[test]
    fn manual_install_explains_what_is_missing() {
        let dir = std::env::temp_dir().join(format!("arcantia-jogo-{}", std::process::id()));
        let game = GameInstall::from_path(&dir);
        assert_eq!(game.store, Store::Manual);
        assert!(game.launch_url().is_none());
        assert!(game.problem().unwrap().contains("não existe"));

        let bin = dir.join(path(&GAME_BINARY_DIR));
        std::fs::create_dir_all(&bin).unwrap();
        assert!(game.problem().unwrap().contains("falta"));
        std::fs::write(bin.join(GAME_PROCESS), b"").unwrap();
        assert_eq!(game.problem(), None);
        assert_eq!(game.launch_exe(), game.real_exe(), "sem o exe da raiz");
        assert_eq!(GameInstall::from_path(&game.real_exe()), game);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn path_inside_steam_library_uses_steam() {
        let g = GameInstall::from_path(&path(&[
            "Biblioteca",
            "SteamApps",
            "common",
            "Hogwarts Legacy",
        ]));
        assert_eq!(g.store, Store::Steam);
        assert_eq!(g.launch_url().unwrap(), "steam://rungameid/990080");
    }

    #[test]
    fn uninstall_entries() {
        let dir = Some(PathBuf::from(r"D:\Meus Jogos\HL\"));
        assert_eq!(
            uninstall_location("Hogwarts Legacy", "\"D:\\Meus Jogos\\HL\\\""),
            dir
        );
        assert_eq!(uninstall_location("Outro jogo", r"D:\x"), None);
        assert_eq!(uninstall_location("Hogwarts Legacy", " "), None);
    }
}
