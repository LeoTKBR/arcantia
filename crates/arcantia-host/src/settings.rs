//! Aba **Configurações**: formulário com as opções mais usadas do `server.toml`.
//!
//! Salvar edita o arquivo **preservando comentários e opções não exibidas** (`toml_edit`) e
//! valida o resultado com as mesmas regras do servidor antes de gravar. As mudanças valem na
//! próxima vez que o servidor iniciar.

use std::path::Path;

use anyhow::{Context, Result};
use arcantia_protocol::{PvpMode, Weather};
use arcantia_server::ServerConfig;
use arcantia_server::config::{ChatConfig, ModsConfig, RatesConfig, WeatherWeights};
use toml_edit::{Array, DocumentMut, value};

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsForm {
    pub name: String,
    pub motd: String,
    pub max_players: u16,
    pub registration_open: bool,
    pub invite_code: String,
    pub invite_only: bool,
    pub tls_signature: arcantia_server::config::CertAlgorithm,
    pub upnp: bool,
    pub discover_public_ip: bool,
    /// Vazio = descobrir.
    pub public_address: String,
    /// Pasta do mapa do servidor (`map_dir`), como escrita no `server.toml` (relativa à pasta
    /// dele, se for o caso).
    pub map_dir: String,
    pub pvp_mode: PvpMode,
    pub pvp_max_level_diff: u32,
    pub level_xp_base: u32,
    pub max_level: u32,
    pub rates: RatesConfig,
    pub chat: ChatConfig,
    /// Só as opções gerais: a lista de desligados é da aba Mods.
    pub mods: ModsConfig,
    /// Em metros na tela; gravado em cm.
    pub view_distance_m: f32,
    pub max_visible_players: u16,
    pub max_visible_entities: u16,
    pub player_base_health: f32,
    pub player_health_per_level: f32,
    pub player_regen_per_sec: f32,
    pub respawn_secs: u32,
    pub respawn_protection_secs: u32,
    /// Reaparecer num ponto fixo (senão, onde caiu).
    pub respawn_fixed: bool,
    /// Em metros na tela; gravado em cm.
    pub respawn_point_m: [f32; 3],
    pub starting_gold: u64,
    pub simulate_creatures: bool,
    /// Travas do jogo liberadas, uma por linha.
    pub game_unlocks: String,
    /// `0` = relógio parado.
    pub day_length_minutes: f32,
    pub start_hour: f32,
    pub dynamic_weather: bool,
    pub weather_change_minutes: u32,
    pub start_weather: Weather,
    pub weather_weights: WeatherWeights,
    /// Em minutos na tela; gravado em segundos.
    pub autosave_minutes: u64,
    pub save_on_login: bool,
    pub save_on_logout: bool,
    pub save_on_shutdown: bool,
    pub history_retention_days: u32,
}

impl SettingsForm {
    pub fn from_config(c: &ServerConfig) -> Self {
        Self {
            name: c.name.clone(),
            motd: c.motd.clone(),
            max_players: c.max_players,
            registration_open: c.registration_open,
            invite_code: c.invite_code.clone().unwrap_or_default(),
            invite_only: c.invite_only,
            tls_signature: c.tls_signature,
            upnp: c.upnp,
            discover_public_ip: c.discover_public_ip,
            public_address: c.public_address.clone().unwrap_or_default(),
            map_dir: c.map_dir.display().to_string(),
            pvp_mode: c.gameplay.pvp_mode,
            pvp_max_level_diff: c.gameplay.pvp_max_level_diff,
            level_xp_base: c.gameplay.level_xp_base,
            max_level: c.gameplay.max_level,
            rates: c.rates,
            chat: c.chat.clone(),
            mods: c.mods.clone(),
            view_distance_m: c.gameplay.view_distance / 100.0,
            max_visible_players: c.gameplay.max_visible_players,
            max_visible_entities: c.gameplay.max_visible_entities,
            player_base_health: c.gameplay.player_base_health,
            player_health_per_level: c.gameplay.player_health_per_level,
            player_regen_per_sec: c.gameplay.player_regen_per_sec,
            respawn_secs: c.gameplay.respawn_secs,
            respawn_protection_secs: c.gameplay.respawn_protection_secs,
            respawn_fixed: c.gameplay.respawn_point.is_some(),
            respawn_point_m: c
                .gameplay
                .respawn_point
                .map_or([0.0; 3], |p| p.map(|v| v / 100.0)),
            starting_gold: c.gameplay.starting_gold,
            simulate_creatures: c.gameplay.simulate_creatures,
            game_unlocks: c.gameplay.game_unlocks.join("\n"),
            day_length_minutes: c.world.day_length_minutes,
            start_hour: c.world.start_hour,
            dynamic_weather: c.world.dynamic_weather,
            weather_change_minutes: c.world.weather_change_minutes,
            start_weather: c.world.start_weather,
            weather_weights: c.world.weather_weights,
            autosave_minutes: c.persistence.autosave_interval_secs / 60,
            save_on_login: c.persistence.save_on_login,
            save_on_logout: c.persistence.save_on_logout,
            save_on_shutdown: c.persistence.save_on_shutdown,
            history_retention_days: c.persistence.history_retention_days,
        }
    }

    /// Mostra `map_dir` relativo a `base` (a pasta do `server.toml`) quando estiver dentro dela,
    /// como o dono costuma escrever (`ServerConfig::load` torna os caminhos absolutos).
    pub fn relative_to(&mut self, base: &Path) {
        if let Ok(rel) = Path::new(&self.map_dir).strip_prefix(base) {
            self.map_dir = rel.display().to_string();
        }
    }

    /// Aplica o formulário ao texto TOML, preservando o resto. Retorna o texto novo já validado.
    pub fn apply_to(&self, original: &str) -> Result<String> {
        let mut doc: DocumentMut = original
            .parse()
            .context("server.toml com sintaxe inválida")?;
        doc["name"] = value(self.name.trim());
        doc["motd"] = value(self.motd.trim());
        doc["max_players"] = value(i64::from(self.max_players));
        doc["registration_open"] = value(self.registration_open);
        if self.invite_code.trim().is_empty() {
            doc.remove("invite_code");
        } else {
            doc["invite_code"] = value(self.invite_code.trim());
        }
        doc["invite_only"] = value(self.invite_only);
        doc["tls_signature"] = value(match self.tls_signature {
            arcantia_server::config::CertAlgorithm::EcdsaP256 => "ecdsa-p256",
            arcantia_server::config::CertAlgorithm::MlDsa65 => "ml-dsa-65",
        });
        let map_dir = self.map_dir.trim();
        anyhow::ensure!(!map_dir.is_empty(), "a pasta do mapa não pode ficar vazia");
        let current = doc.get("map_dir").and_then(|v| v.as_str());
        // Só regrava se mudou (o padrão "mapa" pode nem estar escrito no arquivo).
        if current.unwrap_or("mapa") != map_dir {
            doc["map_dir"] = value(map_dir);
        }
        doc["upnp"] = value(self.upnp);
        doc["discover_public_ip"] = value(self.discover_public_ip);
        if self.public_address.trim().is_empty() {
            doc.remove("public_address");
        } else {
            doc["public_address"] = value(self.public_address.trim());
        }

        let pvp = match self.pvp_mode {
            PvpMode::NoPvp => "no_pvp",
            PvpMode::Pvp => "pvp",
            PvpMode::PvpEnforced => "pvp_enforced",
        };
        doc["gameplay"]["pvp_mode"] = value(pvp);
        doc["gameplay"]["pvp_max_level_diff"] = value(i64::from(self.pvp_max_level_diff));
        doc["gameplay"]["level_xp_base"] = value(i64::from(self.level_xp_base));
        // Opções de versões anteriores, sem efeito.
        if let Some(g) = doc.get_mut("gameplay").and_then(|g| g.as_table_like_mut()) {
            g.remove("pvp_kill_xp");
            g.remove("pvp_level_scaling");
        }
        doc["gameplay"]["max_level"] = value(i64::from(self.max_level));
        doc["gameplay"]["view_distance"] = value(f64::from(self.view_distance_m) * 100.0);
        doc["gameplay"]["max_visible_players"] = value(i64::from(self.max_visible_players));
        doc["gameplay"]["max_visible_entities"] = value(i64::from(self.max_visible_entities));
        doc["gameplay"]["player_base_health"] = value(float(self.player_base_health));
        doc["gameplay"]["player_health_per_level"] = value(float(self.player_health_per_level));
        doc["gameplay"]["player_regen_per_sec"] = value(float(self.player_regen_per_sec));
        doc["gameplay"]["respawn_secs"] = value(i64::from(self.respawn_secs));
        doc["gameplay"]["respawn_protection_secs"] = value(i64::from(self.respawn_protection_secs));
        if self.respawn_fixed {
            let point: Array = self
                .respawn_point_m
                .iter()
                .map(|m| float(m * 100.0))
                .collect();
            doc["gameplay"]["respawn_point"] = value(point);
        } else if let Some(g) = doc.get_mut("gameplay").and_then(|g| g.as_table_like_mut()) {
            g.remove("respawn_point");
        }
        doc["gameplay"]["starting_gold"] =
            value(i64::try_from(self.starting_gold).unwrap_or(i64::MAX));
        doc["gameplay"]["simulate_creatures"] = value(self.simulate_creatures);
        let unlocks: Vec<&str> = self
            .game_unlocks
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        // Só regrava a lista se mudou: preserva os comentários do dono dentro dela.
        let current: Vec<&str> = doc["gameplay"]
            .get("game_unlocks")
            .and_then(|i| i.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if current != unlocks {
            doc["gameplay"]["game_unlocks"] = value(unlocks.into_iter().collect::<Array>());
        }

        // Seções que um server.toml antigo não tem (sem isto viriam como tabela em linha).
        for section in ["rates", "chat", "mods"] {
            ensure_section(&mut doc, section);
        }
        doc["rates"]["exp"] = value(self.rates.exp);
        doc["rates"]["loot"] = value(self.rates.loot);
        doc["rates"]["spawn"] = value(self.rates.spawn);
        doc["chat"]["history_on_join"] = value(i64::from(self.chat.history_on_join));
        doc["chat"]["flood_max_messages"] = value(i64::from(self.chat.flood_max_messages));
        doc["chat"]["flood_window_secs"] = value(i64::from(self.chat.flood_window_secs));
        doc["chat"]["retention_days"] = value(i64::from(self.chat.retention_days));

        doc["mods"]["enabled"] = value(self.mods.enabled);
        doc["mods"]["compat"] = value(self.mods.compat);
        doc["mods"]["time_limit_ms"] = value(i64::from(self.mods.time_limit_ms));
        doc["mods"]["memory_mb"] = value(i64::from(self.mods.memory_mb));
        doc["mods"]["command_prefix"] = value(self.mods.command_prefix.trim());

        doc["world"]["day_length_minutes"] = value(float(self.day_length_minutes));
        doc["world"]["start_hour"] = value(float(self.start_hour));
        doc["world"]["dynamic_weather"] = value(self.dynamic_weather);
        doc["world"]["weather_change_minutes"] = value(i64::from(self.weather_change_minutes));
        doc["world"]["start_weather"] = value(weather_key(self.start_weather));
        for w in Weather::ALL {
            doc["world"]["weather_weights"][weather_key(w)] =
                value(i64::from(self.weather_weights.weight(w)));
        }

        let autosave = i64::try_from(self.autosave_minutes.saturating_mul(60)).unwrap_or(i64::MAX);
        doc["persistence"]["autosave_interval_secs"] = value(autosave);
        doc["persistence"]["save_on_login"] = value(self.save_on_login);
        doc["persistence"]["save_on_logout"] = value(self.save_on_logout);
        doc["persistence"]["save_on_shutdown"] = value(self.save_on_shutdown);
        doc["persistence"]["history_retention_days"] =
            value(i64::from(self.history_retention_days));

        checked(&doc)
    }

    /// Grava em `path` (o arquivo precisa existir: o servidor o cria na primeira execução).
    pub fn save(&self, path: &Path) -> Result<()> {
        edit_file(path, |original| self.apply_to(original))
    }
}

/// Troca o conteúdo de `path` pelo que `edit` devolver, de uma vez só.
pub fn edit_file(path: &Path, edit: impl FnOnce(&str) -> Result<String>) -> Result<()> {
    let original = std::fs::read_to_string(path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let text = edit(&original)?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    Ok(())
}

/// Cria a seção que falta (por atribuição direta viraria uma tabela em linha).
pub fn ensure_section(doc: &mut DocumentMut, section: &str) {
    if !doc.contains_key(section) {
        doc[section] = toml_edit::table();
    }
}

/// O texto do documento, se o servidor o aceitar.
pub fn checked(doc: &DocumentMut) -> Result<String> {
    let text = doc.to_string();
    let parsed: ServerConfig = toml::from_str(&text).context("configuração inválida")?;
    parsed.validate()?;
    Ok(text)
}

/// Valor em f64 com a mesma grafia curta do f32 (`0.1`, não `0.10000000149011612`).
fn float(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(f64::from(v))
}

/// Nome do clima no `server.toml` (igual ao serde do protocolo).
pub fn weather_key(w: Weather) -> &'static str {
    match w {
        Weather::Clear => "clear",
        Weather::Cloudy => "cloudy",
        Weather::Rain => "rain",
        Weather::Storm => "storm",
        Weather::Fog => "fog",
        Weather::Snow => "snow",
    }
}

/// Peso editável de um clima (os campos de [`WeatherWeights`] são um por clima).
pub fn weight_mut(w: &mut WeatherWeights, weather: Weather) -> &mut u32 {
    match weather {
        Weather::Clear => &mut w.clear,
        Weather::Cloudy => &mut w.cloudy,
        Weather::Rain => &mut w.rain,
        Weather::Storm => &mut w.storm,
        Weather::Fog => &mut w.fog,
        Weather::Snow => &mut w.snow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_comments_and_validate() {
        let template = arcantia_server::config::TEMPLATE;
        let config: ServerConfig = toml::from_str(template).unwrap();
        let mut form = SettingsForm::from_config(&config);
        assert_eq!(form.autosave_minutes, 60);
        form.name = "Castelo dos Amigos".into();
        form.max_players = 2500;
        form.pvp_mode = PvpMode::PvpEnforced;
        form.view_distance_m = 150.0;
        form.invite_code = "lumos".into();
        form.invite_only = true;
        form.tls_signature = arcantia_server::config::CertAlgorithm::MlDsa65;
        form.autosave_minutes = 30;
        form.discover_public_ip = false;
        form.public_address = " a.tunel.gg:12/900 ".into();
        form.map_dir = " mapas/castelo ".into();

        let text = form.apply_to(template).unwrap();
        assert!(
            text.contains("# Combate entre jogadores"),
            "comentários preservados"
        );
        let back: ServerConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.name, "Castelo dos Amigos");
        assert_eq!(back.max_players, 2500);
        assert_eq!(back.gameplay.pvp_mode, PvpMode::PvpEnforced);
        assert_eq!(back.gameplay.view_distance, 15_000.0);
        assert_eq!(back.invite_code.as_deref(), Some("lumos"));
        assert!(back.invite_only && back.invite_required());
        assert_eq!(
            back.tls_signature,
            arcantia_server::config::CertAlgorithm::MlDsa65
        );
        assert_eq!(back.persistence.autosave_interval_secs, 1800);

        assert!(!back.discover_public_ip);
        assert_eq!(back.map_dir, std::path::PathBuf::from("mapas/castelo"));
        assert_eq!(back.public_address.as_deref(), Some("a.tunel.gg:12/900"));

        form.public_address = "http://errado".into();
        assert!(form.apply_to(&text).is_err());
        form.public_address.clear();
        form.map_dir = "  ".into();
        assert!(form.apply_to(&text).is_err(), "pasta do mapa vazia");
        form.map_dir = "mapas/castelo".into();
        form.invite_code.clear();
        let back: ServerConfig = toml::from_str(&form.apply_to(&text).unwrap()).unwrap();
        assert_eq!(back.invite_code, None);
        assert_eq!(back.public_address, None);
    }

    #[test]
    fn gameplay_and_world_options_roundtrip() {
        let template = arcantia_server::config::TEMPLATE;
        let config: ServerConfig = toml::from_str(template).unwrap();
        let mut form = SettingsForm::from_config(&config);
        form.player_base_health = 750.5;
        form.player_health_per_level = 0.1;
        form.player_regen_per_sec = 2.0;
        form.respawn_secs = 30;
        form.respawn_protection_secs = 8;
        form.respawn_fixed = true;
        form.respawn_point_m = [12.5, -40.0, 3.0];
        form.max_visible_entities = 128;
        form.starting_gold = 5000;
        form.simulate_creatures = false;
        form.game_unlocks = "Spell_Lumos\n\n FT_Hogsmeade_South ".into();
        form.day_length_minutes = 0.0;
        form.start_hour = 21.5;
        form.dynamic_weather = false;
        form.weather_change_minutes = 45;
        form.start_weather = Weather::Fog;
        *weight_mut(&mut form.weather_weights, Weather::Snow) = 7;

        let text = form.apply_to(template).unwrap();
        assert!(text.contains("player_health_per_level = 0.1"), "{text}");
        let back: ServerConfig = toml::from_str(&text).unwrap();
        let g = &back.gameplay;
        assert_eq!(g.player_base_health, 750.5);
        assert_eq!(g.player_health_per_level, 0.1);
        assert_eq!((g.respawn_secs, g.respawn_protection_secs), (30, 8));
        assert_eq!(g.respawn_point, Some([1250.0, -4000.0, 300.0]));
        assert_eq!(g.max_visible_entities, 128);
        assert_eq!(g.starting_gold, 5000);
        assert!(!g.simulate_creatures);
        assert_eq!(g.game_unlocks, ["Spell_Lumos", "FT_Hogsmeade_South"]);
        form.game_unlocks = g.game_unlocks.join("\n");
        let w = &back.world;
        assert_eq!(w.day_length_minutes, 0.0);
        assert_eq!(w.start_hour, 21.5);
        assert!(!w.dynamic_weather);
        assert_eq!(w.weather_change_minutes, 45);
        assert_eq!(w.start_weather, Weather::Fog);
        assert_eq!(w.weather_weights.snow, 7);
        assert_eq!(SettingsForm::from_config(&back), form);

        // Voltar a "onde caiu" remove a chave.
        form.respawn_fixed = false;
        let back: ServerConfig = toml::from_str(&form.apply_to(&text).unwrap()).unwrap();
        assert_eq!(back.gameplay.respawn_point, None);
    }

    #[test]
    fn rates_and_chat_roundtrip_even_in_an_old_file() {
        // server.toml de uma versão anterior: sem [rates] nem [chat], com opções que saíram.
        let old = "name = \"Castelo\"\n\n[gameplay]\npvp_mode = \"pvp_enforced\"\n\
                   # Experiência base\npvp_kill_xp = 100\npvp_level_scaling = true\n\
                   max_level = 40\n\n[database]\nmode = \"memory\"\n";
        for original in [old, arcantia_server::config::TEMPLATE] {
            let config: ServerConfig = toml::from_str(original).unwrap();
            let mut form = SettingsForm::from_config(&config);
            form.rates = RatesConfig {
                exp: 2.5,
                loot: 0.1,
                spawn: 3.0,
            };
            form.pvp_max_level_diff = 0;
            form.level_xp_base = 250;
            form.chat.retention_days = 30;
            form.chat.history_on_join = 10;
            form.chat.flood_max_messages = 8;
            form.chat.flood_window_secs = 20;
            form.mods.enabled = false;
            form.mods.compat = true;
            form.mods.time_limit_ms = 80;
            form.mods.memory_mb = 64;
            form.mods.command_prefix = "!".into();
            let text = form.apply_to(original).unwrap();
            assert!(
                text.contains("[rates]") && text.contains("[chat]") && text.contains("[mods]"),
                "{text}"
            );
            assert!(text.contains("exp = 2.5") && text.contains("loot = 0.1"));
            let back: ServerConfig = toml::from_str(&text).unwrap();
            assert!(back.obsolete_options().is_empty(), "{text}");
            assert_eq!(back.rates, form.rates);
            assert_eq!(back.rules().pvp_max_level_diff, 0);
            assert_eq!(SettingsForm::from_config(&back), form);
        }
    }

    #[test]
    fn invalid_values_are_refused() {
        let config: ServerConfig = toml::from_str(arcantia_server::config::TEMPLATE).unwrap();
        let mut form = SettingsForm::from_config(&config);
        form.autosave_minutes = 0;
        assert!(form.apply_to(arcantia_server::config::TEMPLATE).is_err());
        let mut form = SettingsForm::from_config(&config);
        form.dynamic_weather = true;
        form.weather_weights = WeatherWeights {
            clear: 0,
            cloudy: 0,
            rain: 0,
            storm: 0,
            fog: 0,
            snow: 0,
        };
        assert!(form.apply_to(arcantia_server::config::TEMPLATE).is_err());
        let mut form = SettingsForm::from_config(&config);
        form.day_length_minutes = 0.5;
        assert!(form.apply_to(arcantia_server::config::TEMPLATE).is_err());
    }
}
