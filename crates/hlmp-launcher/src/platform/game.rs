//! Localiza a instalação do Hogwarts Legacy e decide **como** iniciá-lo.
//!
//! O jogo é sempre iniciado pela loja onde foi comprado (Steam/Epic), como o próprio jogador
//! faria: o launcher não contorna DRM nem a loja. Só a instalação manual (sem loja detectada)
//! abre o executável diretamente.
//!
//! Os parsers (`libraryfolders.vdf`, `appmanifest_*.acf`, manifestos `.item` da Epic) são
//! puros e testados; o acesso ao registro/arquivos fica em [`detect`].

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// AppID do Hogwarts Legacy na Steam.
pub const STEAM_APP_ID: u32 = 990_080;
/// Executável da raiz da instalação (o real fica em `Phoenix\Binaries\Win64`).
pub const ROOT_EXE: &str = "HogwartsLegacy.exe";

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

    /// Instalação a partir de um executável escolhido pelo jogador. Se o caminho estiver
    /// dentro de uma biblioteca Steam, usa a Steam para iniciar.
    pub fn from_manual(exe: PathBuf) -> Self {
        let lower = exe.to_string_lossy().to_ascii_lowercase();
        let store = if lower.contains(r"steamapps\common") || lower.contains("steamapps/common") {
            Store::Steam
        } else {
            Store::Manual
        };
        Self { exe, store }
    }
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

/// Procura o jogo: Steam (todas as bibliotecas) e depois Epic.
pub fn detect() -> Option<GameInstall> {
    detect_steam().or_else(detect_epic)
}

fn detect_steam() -> Option<GameInstall> {
    let root = registry::steam_path()?;
    let vdf = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf"))
        .unwrap_or_default();
    steam_libraries(&root, &vdf).into_iter().find_map(|lib| {
        let steamapps = lib.join("steamapps");
        let acf =
            std::fs::read_to_string(steamapps.join(format!("appmanifest_{STEAM_APP_ID}.acf")))
                .ok()?;
        let dir = vdf_values(&acf, "installdir").into_iter().next()?;
        let exe = steamapps.join("common").join(dir).join(ROOT_EXE);
        exe.exists().then_some(GameInstall {
            exe,
            store: Store::Steam,
        })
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
        .find(|g| g.exe.exists())
}

#[cfg(windows)]
mod registry {
    use std::path::PathBuf;

    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// `HKCU\Software\Valve\Steam\SteamPath`.
    pub fn steam_path() -> Option<PathBuf> {
        let key = wide(r"Software\Valve\Steam");
        let value = wide("SteamPath");
        let mut buf = vec![0u16; 1024];
        let mut bytes = u32::try_from(buf.len() * 2).ok()?;
        // SAFETY: strings terminadas em zero; `buf` tem `bytes` bytes graváveis.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                core::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..len]).replace('/', r"\");
        (!text.is_empty()).then(|| PathBuf::from(text))
    }
}

#[cfg(not(windows))]
mod registry {
    pub fn steam_path() -> Option<std::path::PathBuf> {
        None
    }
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

    #[test]
    fn manual_path_inside_steam_uses_steam() {
        let g = GameInstall::from_manual(PathBuf::from(
            r"D:\SteamLibrary\steamapps\common\Hogwarts Legacy\HogwartsLegacy.exe",
        ));
        assert_eq!(g.store, Store::Steam);
        assert_eq!(g.launch_url().unwrap(), "steam://rungameid/990080");
        let g = GameInstall::from_manual(PathBuf::from(r"C:\Jogos\HL\HogwartsLegacy.exe"));
        assert_eq!(g.store, Store::Manual);
        assert!(g.launch_url().is_none());
    }
}
