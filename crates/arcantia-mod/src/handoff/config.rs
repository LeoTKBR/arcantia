//! Configuração opcional do mod (`%LOCALAPPDATA%\arcantia\data\mod.toml`).
//!
//! Serve para **sobrescrever endereços** quando as assinaturas (padrões de bytes) não forem
//! encontradas após um patch do jogo (RVAs: offset a partir da base do `HogwartsLegacy.exe`),
//! para **diagnóstico/calibração** no jogo real e para ajustes do HUD e dos bonecos. Tudo tem
//! padrão; o arquivo pode não existir. Veja `docs/mod-runtime.md`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, bail};
use serde::Deserialize;

use crate::diagnostics::MovementThresholds;
use crate::hud::keys::{KeyBindings, KeyConfig};

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModConfig {
    // --- Endereços ---
    /// RVA do início de `FUObjectArray` (GUObjectArray, como o UE4SS exibe). O mod soma o
    /// offset de `ObjObjects` sozinho. Se `None`, usa varredura de assinatura.
    pub gobjects_rva: Option<u64>,
    /// RVA do `FNamePool`. Se `None`, usa varredura de assinatura.
    pub gnames_rva: Option<u64>,
    /// Índice de `UObject::ProcessEvent` na vtable (UE 4.27 costuma ser 0x44; **validar**).
    pub process_event_vtable_index: usize,

    // --- Diagnóstico ---
    /// Roda o autoteste na inicialização e grava `logs/verificacao.toml`.
    pub diagnostics: bool,
    /// Registra no log, a cada 10 s, as velocidades medidas por modo de movimento.
    pub calibration_log: bool,
    /// Velocidade horizontal (cm/s) abaixo da qual o jogador está parado.
    pub idle_speed: f32,
    /// A partir desta velocidade (cm/s) o jogador está correndo.
    pub jog_speed: f32,
    /// A partir desta velocidade (cm/s) o jogador está em sprint.
    pub sprint_speed: f32,

    // --- Sincronização ---
    /// Frequência do loop de sincronização (Hz).
    pub sync_rate: u32,
    /// Atraso **inicial** de reprodução dos jogadores e entidades remotos (ms). Depois ele se
    /// ajusta sozinho ao jitter medido da rede, entre 40 e 400 ms (`sync::playout`).
    pub interpolation_delay_ms: u64,
    /// Carrega o mundo sozinho (sem o jogador passar pelo menu). `false` = o jogador usa o
    /// menu do jogo e o mod só aplica o personagem quando ele entrar no mundo.
    pub auto_enter_world: bool,
    /// Reconecta sozinho quando a conexão cair (#28).
    pub reconnect: bool,
    /// Tentativas seguidas de reconexão (0 = sem limite).
    pub reconnect_max_attempts: u32,

    // --- Personagem e mundo ---
    /// Aplica a casa do servidor ao personagem.
    pub apply_house: bool,
    /// Bloqueia o save local do jogo enquanto conectado (`SaveManager.AddBlockRequest`).
    pub block_local_saves: bool,
    /// Aplica a hora do dia e o clima do servidor (#27).
    pub sync_world_time: bool,
    /// Preset de clima do jogo para cada clima do servidor (chaves: clear, cloudy, rain,
    /// storm, fog, snow). Sem entrada, o mod procura por palavra-chave nos presets do jogo.
    pub weather_presets: BTreeMap<String, String>,

    // --- Bonecos ---
    /// Classe usada para os jogadores remotos (nome no formato do dump).
    pub puppet_class: String,
    /// Bonecos colidem com o jogador local.
    pub puppet_collision: bool,
    /// Máximo de bonecos criados por segundo (spawn roda na game thread).
    pub puppet_spawns_per_second: f32,
    /// Distância máxima (cm) para mostrar nomes sobre a cabeça.
    pub nameplate_distance: f32,
    /// Distância máxima (cm) para falar com um NPC.
    pub interact_distance: f32,
    /// Reproduz o efeito visual dos feitiços dos outros (sem dano).
    pub spell_effects: bool,
    /// Relata ao servidor os feitiços lançados pelo jogador local (#19).
    pub report_spells: bool,

    // --- Mapa do servidor (v6) ---
    /// Atores de objetos do mapa criados por tick (spawn roda na game thread).
    pub map_spawns_per_tick: usize,
    /// Distância máxima (cm) para mostrar os textos do mapa no mundo.
    pub map_label_distance: f32,

    // --- HUD ---
    /// Desenha o HUD do ARCANTIA no canvas do jogo.
    pub hud: bool,
    /// Teclas do HUD.
    pub keys: KeyConfig,
}

/// Classe padrão dos bonecos de jogadores: estudante (NPC humano), conferida no dump
/// (`BP_Student_classes.h`). Pelo caminho: a classe nem sempre está carregada (depende do lugar do
/// mapa), e assim o mod a carrega quando precisa.
pub const DEFAULT_PUPPET_CLASS: &str =
    "/Game/Pawn/NPC/Enemy/Character/Student/BP_Student.BP_Student_C";

impl Default for ModConfig {
    fn default() -> Self {
        let speeds = MovementThresholds::default();
        Self {
            gobjects_rva: None,
            gnames_rva: None,
            process_event_vtable_index: 0x44,
            diagnostics: false,
            calibration_log: false,
            idle_speed: speeds.idle,
            jog_speed: speeds.jog,
            sprint_speed: speeds.sprint,
            sync_rate: 30,
            interpolation_delay_ms: 100,
            auto_enter_world: true,
            reconnect: true,
            reconnect_max_attempts: 20,
            apply_house: true,
            block_local_saves: true,
            sync_world_time: true,
            weather_presets: BTreeMap::new(),
            puppet_class: DEFAULT_PUPPET_CLASS.into(),
            puppet_collision: false,
            puppet_spawns_per_second: 4.0,
            nameplate_distance: 3_000.0,
            interact_distance: 400.0,
            spell_effects: true,
            report_spells: true,
            map_spawns_per_tick: 2,
            map_label_distance: 5_000.0,
            hud: true,
            keys: KeyConfig::default(),
        }
    }
}

impl ModConfig {
    /// Carrega `mod.toml` de `dir`, ou o padrão se não existir. Valida os valores.
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        let path = dir.join("mod.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path)?;
        let config: Self =
            toml::from_str(&text).with_context(|| format!("{} inválido", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    /// Limiares de classificação de movimento.
    pub fn thresholds(&self) -> MovementThresholds {
        MovementThresholds {
            idle: self.idle_speed,
            jog: self.jog_speed,
            sprint: self.sprint_speed,
        }
    }

    /// Teclas convertidas (válidas depois de [`Self::validate`]).
    pub fn key_bindings(&self) -> KeyBindings {
        self.keys.resolve().unwrap_or_default()
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        self.thresholds().validate().map_err(anyhow::Error::msg)?;
        self.keys.resolve().map_err(anyhow::Error::msg)?;
        if !(1..=120).contains(&self.sync_rate) {
            bail!(
                "sync_rate precisa estar entre 1 e 120 (recebido {})",
                self.sync_rate
            );
        }
        if self.interpolation_delay_ms > 2_000 {
            bail!("interpolation_delay_ms acima de 2000 ms");
        }
        if !(self.process_event_vtable_index > 0 && self.process_event_vtable_index < 0x200) {
            bail!("process_event_vtable_index fora do intervalo plausível");
        }
        for (what, v) in [
            ("nameplate_distance", self.nameplate_distance),
            ("interact_distance", self.interact_distance),
            ("puppet_spawns_per_second", self.puppet_spawns_per_second),
            ("map_label_distance", self.map_label_distance),
        ] {
            if !v.is_finite() || v < 0.0 {
                bail!("{what} inválido: {v}");
            }
        }
        if !(1..=16).contains(&self.map_spawns_per_tick) {
            bail!(
                "map_spawns_per_tick precisa estar entre 1 e 16 (recebido {})",
                self.map_spawns_per_tick
            );
        }
        let known_format = self.puppet_class.starts_with('/') || self.puppet_class.contains(' ');
        if !known_format || !self.puppet_class.contains('.') {
            bail!(
                "puppet_class precisa ser o caminho da classe no jogo (ex.: \"{DEFAULT_PUPPET_CLASS}\") \
                 ou o nome no formato do dump (\"BlueprintGeneratedClass X.X_C\")"
            );
        }
        for key in self.weather_presets.keys() {
            if !["clear", "cloudy", "rain", "storm", "fog", "snow"].contains(&key.as_str()) {
                bail!("weather_presets: clima desconhecido {key:?}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_overrides() {
        let c: ModConfig = toml::from_str("gobjects_rva = 0x8a1b2c0\nsync_rate = 20").unwrap();
        assert_eq!(c.gobjects_rva, Some(0x8a1b2c0));
        assert_eq!(c.sync_rate, 20);
        assert_eq!(c.process_event_vtable_index, 0x44);
        assert!(c.validate().is_ok());
    }

    #[test]
    fn default_is_valid() {
        assert!(ModConfig::default().validate().is_ok());
    }

    #[test]
    fn parses_nested_sections() {
        let c: ModConfig = toml::from_str(
            "jog_speed = 300.0\n[keys]\nchat = \"F7\"\n[weather_presets]\nrain = \"Rain_Heavy\"",
        )
        .unwrap();
        assert!(c.validate().is_ok());
        assert_eq!(c.key_bindings().chat, crate::hud::keys::Key(0x76));
        assert_eq!(c.weather_presets["rain"], "Rain_Heavy");
        assert_eq!(c.thresholds().jog, 300.0);
    }

    #[test]
    fn rejects_bad_values() {
        for bad in [
            "jog_speed = 9000.0",
            "sync_rate = 0",
            "puppet_class = \"BP_Student_C\"",
            "nameplate_distance = -1.0",
            "map_spawns_per_tick = 0",
            "[keys]\ntravel = \"Up\"",
            "[weather_presets]\nhail = \"x\"",
            "[keys]\nchat = \"Banana\"",
        ] {
            let c: ModConfig = toml::from_str(bad).unwrap();
            assert!(c.validate().is_err(), "{bad}");
        }
        assert!(toml::from_str::<ModConfig>("campo_novo = 1").is_err());
    }

    #[test]
    fn load_missing_file_uses_defaults() {
        let dir = std::env::temp_dir().join(format!("arcantia-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = ModConfig::load(&dir).unwrap();
        assert_eq!(c.sync_rate, 30);
        std::fs::write(dir.join("mod.toml"), "sync_rate = 500").unwrap();
        assert!(ModConfig::load(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
