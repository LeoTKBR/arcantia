//! Configuração do servidor (`server.toml`).
//!
//! Sem `--config`, o binário usa `server.toml` ao lado do executável e o cria com os valores
//! padrão se não existir. Caminhos relativos (`data_dir`, `mods.dir`...) são resolvidos a partir da pasta do arquivo de configuração, não do diretório atual.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

pub use hlmp_net::tls::CertAlgorithm;
use hlmp_protocol::{CHAT_HISTORY_MAX, PvpMode, ServerAddress, ServerRules, Weather};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::mods::Permission;
use crate::world::progression::LevelCurve;

/// Modelo comentado usado para criar o `server.toml` na primeira execução.
pub const TEMPLATE: &str = include_str!("../../../config/server.example.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    /// Nome exibido na lista de servidores do launcher.
    pub name: String,
    /// Mensagem do dia, exibida ao entrar.
    pub motd: String,
    /// Endereço UDP de escuta do jogo (QUIC).
    pub bind: SocketAddr,
    /// Porta TCP do portal de contas (cadastro/login). `None` = porta do jogo + 1.
    pub accounts_port: Option<u16>,
    /// Jogadores simultâneos no mundo (1 a 65535). Não há salas: todos dividem o mesmo mundo;
    /// cada um recebe só quem está por perto (`[gameplay] view_distance`).
    pub max_players: u16,
    /// Snapshots por segundo enviados aos clientes.
    pub tick_rate: u16,
    /// Se novos jogadores podem criar conta pelo launcher.
    pub registration_open: bool,
    /// Código exigido no cadastro (servidor só para convidados). `None` = cadastro livre.
    pub invite_code: Option<String>,
    /// Cadastro só com convite: o código fixo (`invite_code`, se houver) ou um convite de uso
    /// único gerado no painel.
    pub invite_only: bool,
    /// Contas banidas por nome (além da coluna `banned` no banco). Sem diferenciar maiúsculas.
    pub banned_usernames: Vec<String>,
    /// Algoritmo de assinatura do certificado TLS gerado na primeira execução: `"ecdsa-p256"`
    /// (padrão) ou `"ml-dsa-65"` (pós-quântico; ver ADR 0012). Um certificado existente nunca é
    /// trocado: para mudar, apague `data/tls` (o fingerprint muda e os jogadores confirmam de novo).
    pub tls_signature: CertAlgorithm,
    /// Abre as portas automaticamente no roteador (UPnP, NAT-PMP ou PCP).
    pub upnp: bool,
    /// Descobre o IP público perguntando a servidores STUN (nada além do pedido é enviado).
    pub discover_public_ip: bool,
    /// Endereço para os jogadores, quando o servidor não consegue descobri-lo: domínio, túnel...
    /// Formatos em [`hlmp_protocol::ServerAddress`]. `None` ou vazio = descobrir.
    pub public_address: Option<String>,
    /// Diretório de dados persistentes (certificado TLS, MySQL, logs).
    pub data_dir: PathBuf,
    /// Definições de criaturas, NPCs e spawns (ver `crate::content`).
    pub content_dir: PathBuf,
    pub database: DatabaseConfig,
    /// Quando salvar o estado dos jogadores.
    pub persistence: PersistenceConfig,
    /// Regras de jogo: PvP, experiência, vida, reaparecimento e alcance de visão.
    pub gameplay: GameplayConfig,
    /// Multiplicadores de experiência, saque e spawn.
    pub rates: RatesConfig,
    /// Chat global: histórico, limite de envio e retenção do registro.
    pub chat: ChatConfig,
    /// Mods (scripts do servidor).
    pub mods: ModsConfig,
    /// Relógio e clima do mundo.
    pub world: WorldConfig,
}

/// Regras de jogo (`[gameplay]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameplayConfig {
    /// `"no_pvp"`, `"pvp"` ou `"pvp_enforced"` (abater quem tem mais experiência rende a
    /// diferença entre os dois; ver `world::progression`).
    pub pvp_mode: PvpMode,
    /// Em `pvp_enforced`, quantos níveis acima do matador a vítima pode estar para o abate render
    /// experiência. `0` = sem limite.
    pub pvp_max_level_diff: u32,
    /// Curva de níveis: a barra do nível N vai de 0 a `level_xp_base × N²`.
    pub level_xp_base: u32,
    /// Nível máximo de personagem.
    pub max_level: u32,
    /// Opção antiga, sem efeito (a experiência por abate passou a ser a diferença entre os dois).
    /// Continua aceita para um `server.toml` de versão anterior não impedir o servidor de subir.
    #[serde(skip_serializing)]
    pub pvp_kill_xp: Option<IgnoredAny>,
    /// Opção antiga, sem efeito (ver `pvp_kill_xp`).
    #[serde(skip_serializing)]
    pub pvp_level_scaling: Option<IgnoredAny>,
    /// Distância (cm) até onde um jogador recebe a posição dos outros. 20000 = 200 m.
    pub view_distance: f32,
    /// Máximo de jogadores próximos enviados a cada jogador por tick (os mais perto vencem).
    pub max_visible_players: u16,
    /// Vida do personagem no nível 1.
    pub player_base_health: f32,
    /// Vida a mais por nível acima do 1.
    pub player_health_per_level: f32,
    /// Vida recuperada por segundo fora de combate.
    pub player_regen_per_sec: f32,
    /// Segundos derrotado antes de poder reaparecer.
    pub respawn_secs: u32,
    /// Segundos sem receber dano depois de reaparecer.
    pub respawn_protection_secs: u32,
    /// Onde o jogador reaparece (`[x, y, z]` em cm). `None` = onde caiu.
    pub respawn_point: Option<[f32; 3]>,
    /// Máximo de criaturas/NPCs enviados a cada jogador (os mais perto vencem).
    pub max_visible_entities: u16,
    /// Ouro de um personagem novo.
    pub starting_gold: u64,
    /// Liga a IA das criaturas (perseguir, atacar). `false` = ficam paradas no spawn.
    pub simulate_creatures: bool,
    /// Travas do jogo liberadas para todos (menus, feitiços de uso geral, viagens). No modo
    /// história elas só abrem com as missões.
    pub game_unlocks: Vec<String>,
}

/// Travas liberadas por padrão. Nomes conferidos no jogo (`LockManager`).
pub const DEFAULT_GAME_UNLOCKS: [&str; 49] = [
    // Menus e feitiços do dia a dia (os de combate seguem o nível pedido em content/feiticos).
    "Menu_SpellSelection",
    "Spell_AimMode",
    "Spell_Lumos",
    "Spell_Revelio",
    "Spell_Reparo",
    "Spell_Accio",
    "Spell_Levioso",
    "Spell_Wingardium",
    "Spell_Disillusionment",
    "Spell_Alohomora",
    // Vassoura e montaria.
    "BroomAvailable",
    "MountAvailable",
    "Vendor_Broom_Acquired",
    // Viagem rápida: castelo.
    "FT_HW_GreatHall",
    "FT_HW_Library",
    "FT_HW_CentralTower",
    "FT_HW_GrandStaircaseTower",
    "FT_HW_Grandstaircase",
    "FT_HW_LowerGrandstaircase",
    "FT_HW_AstronomyTower",
    "FT_HW_BellTowerCourtyard",
    "FT_HW_Boathouse",
    "FT_HW_CharmsClass",
    "FT_HW_ClockTowerCourtyard",
    "FT_HW_DADATower",
    "FT_HW_DivinationClass",
    "FT_HW_FacultyTower",
    "FT_HW_FlyingClass",
    "FT_HW_Greenhouses",
    "FT_HW_HospitalWing",
    "FT_HW_MagicalCreatures",
    "FT_HW_NorthExitHogwarts",
    "FT_HW_NorthTower",
    "FT_HW_PotionsClass",
    "FT_HW_QuadCourtyard",
    "FT_HW_RavenclawTower",
    "FT_HW_SouthExitHogwarts",
    "FT_HW_TransfigurationCourtyard",
    "FT_HW_TrophyRoom",
    "FT_HW_ViaductCourtyard",
    // Viagem rápida: Hogsmeade.
    "FT_Hogsmeade_North",
    "FT_Hogsmeade_South",
    "FT_Hogsmeade_West",
    // Viagem rápida: vilarejos e arredores.
    "FT_OL_Forbidden_Forest_Entrance_HN_AV",
    "FT_OL_HamletIrondale_HS_AY",
    "FT_OL_HamletKeenbridge_HS_AR",
    "FT_OL_HamletLowerHogsfield_HN_BG",
    "FT_OL_NorthFeldcroft_HS_AG",
    "FT_OL_Pitt-UponFord_HN_AK",
];

impl Default for GameplayConfig {
    fn default() -> Self {
        Self {
            pvp_mode: PvpMode::NoPvp,
            pvp_max_level_diff: 5,
            level_xp_base: 100,
            max_level: 40,
            pvp_kill_xp: None,
            pvp_level_scaling: None,
            view_distance: 20_000.0,
            max_visible_players: 64,
            player_base_health: 500.0,
            player_health_per_level: 25.0,
            player_regen_per_sec: 5.0,
            respawn_secs: 10,
            respawn_protection_secs: 5,
            respawn_point: None,
            max_visible_entities: 64,
            starting_gold: 100,
            simulate_creatures: true,
            game_unlocks: DEFAULT_GAME_UNLOCKS.map(str::to_owned).into(),
        }
    }
}

/// Multiplicadores do servidor (`[rates]`). `1.0` = normal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RatesConfig {
    /// Toda experiência ganha (criaturas e abates em `pvp_enforced`). `0` = ninguém ganha.
    pub exp: f64,
    /// Saque das criaturas: chance dos itens e quantidade de ouro. `0` = sem saque.
    pub loot: f64,
    /// Velocidade com que criaturas derrotadas renascem (2 = na metade do tempo).
    pub spawn: f64,
}

impl Default for RatesConfig {
    fn default() -> Self {
        Self {
            exp: 1.0,
            loot: 1.0,
            spawn: 1.0,
        }
    }
}

/// Chat global (`[chat]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChatConfig {
    /// Quantas das últimas mensagens quem entra recebe. `0` = nenhuma.
    pub history_on_join: u16,
    /// Cada jogador envia no máximo `flood_max_messages` mensagens...
    pub flood_max_messages: u32,
    /// ...a cada `flood_window_secs` segundos.
    pub flood_window_secs: u32,
    /// Dias que as mensagens ficam no banco (tabela `chat_messages`). `0` = para sempre.
    pub retention_days: u32,
}

impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            history_on_join: 50,
            flood_max_messages: 5,
            flood_window_secs: 10,
            retention_days: 0,
        }
    }
}

impl ChatConfig {
    /// Mensagens mais antigas que isto (segundos UNIX) já venceram; `0` = nenhuma vence.
    pub fn cutoff(&self, now: u64) -> u64 {
        self.retention_secs().map_or(0, |r| now.saturating_sub(r))
    }

    /// Retenção em segundos; `None` = guardar para sempre.
    pub fn retention_secs(&self) -> Option<u64> {
        (self.retention_days > 0).then(|| u64::from(self.retention_days) * 24 * 60 * 60)
    }
}

/// Mods do servidor (`[mods]`). Ver `crate::mods` e docs/mods.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModsConfig {
    pub enabled: bool,
    /// Uma pasta por mod.
    pub dir: PathBuf,
    /// Mods desligados (nome da pasta).
    pub disabled: Vec<String>,
    /// Lê também recursos com `package.json` e bloco `mafiahub`.
    pub compat: bool,
    /// Tempo máximo de um mod por evento.
    pub time_limit_ms: u32,
    /// Memória máxima de cada mod.
    pub memory_mb: u32,
    /// Eventos seguidos com erro até o mod ser suspenso.
    pub max_errors: u32,
    /// Mensagens do chat que começam assim são comandos.
    pub command_prefix: String,
    /// Contas tratadas como administradoras pelos mods (além do papel gravado no banco).
    pub admins: Vec<String>,
    /// Teto de permissões por mod. Sem entrada: o que o próprio mod declara (formato da HLMP) ou
    /// nenhuma (formato compatível, que não declara).
    pub permissions: BTreeMap<String, Vec<Permission>>,
}

impl Default for ModsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dir: PathBuf::from("mods"),
            disabled: Vec::new(),
            compat: false,
            time_limit_ms: 50,
            memory_mb: 32,
            max_errors: 10,
            command_prefix: "/".into(),
            admins: Vec::new(),
            permissions: BTreeMap::new(),
        }
    }
}

impl ModsConfig {
    pub fn is_admin(&self, username: &str) -> bool {
        !self.admins.is_empty() && {
            let key = hlmp_protocol::validate::username_key(username);
            self.admins
                .iter()
                .any(|a| hlmp_protocol::validate::username_key(a) == key)
        }
    }

    fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (5..=1000).contains(&self.time_limit_ms),
            "mods.time_limit_ms deve estar entre 5 e 1000"
        );
        anyhow::ensure!(
            (8..=1024).contains(&self.memory_mb),
            "mods.memory_mb deve estar entre 8 e 1024"
        );
        anyhow::ensure!(
            (1..=1000).contains(&self.max_errors),
            "mods.max_errors deve estar entre 1 e 1000"
        );
        let prefix = &self.command_prefix;
        anyhow::ensure!(
            (1..=3).contains(&prefix.chars().count())
                && prefix
                    .chars()
                    .all(|c| !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control()),
            "mods.command_prefix deve ter de 1 a 3 símbolos, sem letras, números ou espaços"
        );
        Ok(())
    }
}

/// Relógio e clima do mundo (`[world]`). O servidor é a autoridade; o cliente só exibe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorldConfig {
    /// Duração de um dia do jogo em minutos reais. `0` = relógio parado em `start_hour`.
    pub day_length_minutes: f32,
    /// Hora do dia ao ligar o servidor (0 a 24).
    pub start_hour: f32,
    /// Sorteia o clima periodicamente (pesos em `weather_weights`).
    pub dynamic_weather: bool,
    /// Minutos entre sorteios de clima.
    pub weather_change_minutes: u32,
    /// Clima ao ligar o servidor (e fixo, se `dynamic_weather = false`).
    pub start_weather: Weather,
    pub weather_weights: WeatherWeights,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            day_length_minutes: 48.0,
            start_hour: 9.0,
            dynamic_weather: true,
            weather_change_minutes: 20,
            start_weather: Weather::Clear,
            weather_weights: WeatherWeights::default(),
        }
    }
}

impl WorldConfig {
    /// Duração do dia em segundos reais (0 = parado).
    pub fn day_length_secs(&self) -> u32 {
        (self.day_length_minutes * 60.0)
            .round()
            .clamp(0.0, u32::MAX as f32) as u32
    }
}

/// Peso de cada clima no sorteio (`[world.weather_weights]`). 0 = nunca acontece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherWeights {
    pub clear: u32,
    pub cloudy: u32,
    pub rain: u32,
    pub storm: u32,
    pub fog: u32,
    pub snow: u32,
}

impl Default for WeatherWeights {
    fn default() -> Self {
        Self {
            clear: 50,
            cloudy: 25,
            rain: 15,
            storm: 5,
            fog: 5,
            snow: 0,
        }
    }
}

impl WeatherWeights {
    pub fn weight(&self, weather: Weather) -> u32 {
        match weather {
            Weather::Clear => self.clear,
            Weather::Cloudy => self.cloudy,
            Weather::Rain => self.rain,
            Weather::Storm => self.storm,
            Weather::Fog => self.fog,
            Weather::Snow => self.snow,
        }
    }

    pub fn total(&self) -> u64 {
        Weather::ALL
            .iter()
            .map(|&w| u64::from(self.weight(w)))
            .sum()
    }
}

impl GameplayConfig {
    /// Curva de níveis (`level_xp_base` e `max_level`).
    pub fn curve(&self) -> LevelCurve {
        LevelCurve {
            base: self.level_xp_base,
            max_level: self.max_level,
        }
    }
}

/// Política de saves (`[persistence]`). Ver `world::persistence`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PersistenceConfig {
    /// Intervalo do save automático, em segundos (60 a 86400). Padrão: 3600 (1 hora).
    pub autosave_interval_secs: u64,
    /// Salva a primeira posição válida depois que o jogador entra.
    pub save_on_login: bool,
    /// Salva quando o jogador sai (ou cai).
    pub save_on_logout: bool,
    /// Salva todos ao desligar o servidor.
    pub save_on_shutdown: bool,
    /// Dias de histórico de saves (`save_log`) mantidos para restauração. Mínimo 1.
    pub history_retention_days: u32,
}

impl Default for PersistenceConfig {
    fn default() -> Self {
        Self {
            autosave_interval_secs: 3600,
            save_on_login: true,
            save_on_logout: true,
            save_on_shutdown: true,
            history_retention_days: 30,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseMode {
    /// O servidor inicia e encerra o próprio MySQL (padrão; zero configuração).
    #[default]
    Managed,
    /// MySQL já existente, informado em `database.url`.
    External,
    /// Sem banco: contas somem ao reiniciar. Só para testes.
    Memory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DatabaseConfig {
    pub mode: DatabaseMode,
    /// Modo `external`: `mysql://usuario:senha@host:porta/banco`.
    pub url: Option<String>,
    /// Modo `managed`: pasta do MySQL (contém `bin/mysqld`). `None` = procurar automaticamente
    /// (`mysql/` ao lado do executável ou `.cache/mysql/runtime` no repositório).
    pub mysql_dir: Option<PathBuf>,
    /// Modo `managed`: porta TCP local (só 127.0.0.1). Se ocupada, usa a próxima livre.
    pub port: u16,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            mode: DatabaseMode::Managed,
            url: None,
            mysql_dir: None,
            port: 3307,
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: "Servidor HLMP".into(),
            motd: "Bem-vindo a Hogwarts!".into(),
            bind: ([0, 0, 0, 0], hlmp_protocol::DEFAULT_PORT).into(),
            accounts_port: None,
            max_players: 1000,
            tick_rate: 20,
            registration_open: true,
            invite_code: None,
            invite_only: false,
            tls_signature: CertAlgorithm::default(),
            banned_usernames: Vec::new(),
            upnp: true,
            discover_public_ip: true,
            public_address: None,
            data_dir: PathBuf::from("data"),
            content_dir: PathBuf::from("content"),
            database: DatabaseConfig::default(),
            persistence: PersistenceConfig::default(),
            gameplay: GameplayConfig::default(),
            rates: RatesConfig::default(),
            chat: ChatConfig::default(),
            mods: ModsConfig::default(),
            world: WorldConfig::default(),
        }
    }
}

/// Pasta **absoluta** do arquivo de configuração. Com `--config server.toml` (relativo), a pasta
/// seria vazia e os caminhos continuariam relativos — e o `mysqld` resolveria `--datadir` a partir
/// da própria pasta dele, não da do servidor.
pub fn base_dir(config_path: &Path) -> PathBuf {
    let absolute = std::path::absolute(config_path).unwrap_or_else(|_| config_path.to_path_buf());
    match absolute.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

impl ServerConfig {
    /// Lê e valida `path`, resolvendo caminhos relativos a partir da pasta do arquivo.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("não foi possível ler {}: {e}", path.display()))?;
        let mut config: Self = toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("configuração inválida em {}: {e}", path.display()))?;
        config.resolve_paths(&base_dir(path));
        config.validate()?;
        Ok(config)
    }

    /// Lê `path`; se não existir, cria a partir de [`TEMPLATE`] e lê em seguida.
    pub fn load_or_create(path: &Path) -> anyhow::Result<(Self, bool)> {
        let created = !path.exists();
        if created {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, TEMPLATE)
                .map_err(|e| anyhow::anyhow!("não foi possível criar {}: {e}", path.display()))?;
        }
        Ok((Self::load(path)?, created))
    }

    /// Torna absolutos os caminhos relativos a `base`.
    pub fn resolve_paths(&mut self, base: &Path) {
        if self.data_dir.is_relative() {
            self.data_dir = base.join(&self.data_dir);
        }
        if self.content_dir.is_relative() {
            self.content_dir = base.join(&self.content_dir);
        }
        if self.mods.dir.is_relative() {
            self.mods.dir = base.join(&self.mods.dir);
        }
        if let Some(dir) = &mut self.database.mysql_dir
            && dir.is_relative()
        {
            *dir = base.join(&*dir);
        }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.max_players >= 1, "max_players deve ser >= 1");
        anyhow::ensure!(
            (1..=60).contains(&self.tick_rate),
            "tick_rate deve estar entre 1 e 60"
        );
        anyhow::ensure!(!self.name.trim().is_empty(), "name não pode ser vazio");
        self.parsed_address()
            .map_err(|e| anyhow::anyhow!("public_address: {e}"))?;
        anyhow::ensure!(
            (60..=86_400).contains(&self.persistence.autosave_interval_secs),
            "persistence.autosave_interval_secs deve estar entre 60 e 86400"
        );
        let g = &self.gameplay;
        anyhow::ensure!(
            g.view_distance.is_finite() && (1_000.0..=1_000_000.0).contains(&g.view_distance),
            "gameplay.view_distance deve estar entre 1000 e 1000000 (cm)"
        );
        anyhow::ensure!(
            (1..=1000).contains(&g.max_visible_players),
            "gameplay.max_visible_players deve estar entre 1 e 1000"
        );
        anyhow::ensure!(
            (1..=1000).contains(&g.max_level),
            "gameplay.max_level deve estar entre 1 e 1000"
        );
        anyhow::ensure!(
            g.pvp_max_level_diff <= 1000,
            "gameplay.pvp_max_level_diff deve estar entre 0 (sem limite) e 1000"
        );
        anyhow::ensure!(
            (1..=1_000_000).contains(&g.level_xp_base),
            "gameplay.level_xp_base deve estar entre 1 e 1000000"
        );
        let r = &self.rates;
        // `contains` é falso para NaN e infinito.
        anyhow::ensure!(
            (0.0..=1000.0).contains(&r.exp),
            "rates.exp deve estar entre 0 e 1000"
        );
        anyhow::ensure!(
            (0.0..=100.0).contains(&r.loot),
            "rates.loot deve estar entre 0 e 100"
        );
        anyhow::ensure!(
            (0.01..=100.0).contains(&r.spawn),
            "rates.spawn deve estar entre 0.01 e 100"
        );
        let c = &self.chat;
        anyhow::ensure!(
            usize::from(c.history_on_join) <= CHAT_HISTORY_MAX,
            "chat.history_on_join deve estar entre 0 e {CHAT_HISTORY_MAX}"
        );
        anyhow::ensure!(
            (1..=100).contains(&c.flood_max_messages),
            "chat.flood_max_messages deve estar entre 1 e 100"
        );
        anyhow::ensure!(
            (1..=3600).contains(&c.flood_window_secs),
            "chat.flood_window_secs deve estar entre 1 e 3600"
        );
        anyhow::ensure!(
            c.retention_days <= 36_500,
            "chat.retention_days deve estar entre 0 (para sempre) e 36500"
        );
        self.mods.validate()?;
        let finite_in = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        anyhow::ensure!(
            finite_in(g.player_base_health, 1.0, 1_000_000.0),
            "gameplay.player_base_health deve estar entre 1 e 1000000"
        );
        anyhow::ensure!(
            finite_in(g.player_health_per_level, 0.0, 100_000.0),
            "gameplay.player_health_per_level deve estar entre 0 e 100000"
        );
        anyhow::ensure!(
            finite_in(g.player_regen_per_sec, 0.0, 100_000.0),
            "gameplay.player_regen_per_sec deve estar entre 0 e 100000"
        );
        anyhow::ensure!(
            g.respawn_secs <= 3600,
            "gameplay.respawn_secs deve estar entre 0 e 3600"
        );
        anyhow::ensure!(
            g.respawn_protection_secs <= 600,
            "gameplay.respawn_protection_secs deve estar entre 0 e 600"
        );
        if let Some(p) = g.respawn_point {
            anyhow::ensure!(
                p.iter()
                    .all(|v| v.is_finite() && v.abs() <= hlmp_protocol::validate::WORLD_BOUND),
                "gameplay.respawn_point fora dos limites do mundo"
            );
        }
        anyhow::ensure!(
            (1..=1000).contains(&g.max_visible_entities),
            "gameplay.max_visible_entities deve estar entre 1 e 1000"
        );
        anyhow::ensure!(
            g.starting_gold <= 1_000_000_000_000,
            "gameplay.starting_gold deve ser no máximo 1000000000000"
        );
        anyhow::ensure!(
            g.game_unlocks.len() <= hlmp_protocol::validate::GAME_UNLOCKS_MAX,
            "gameplay.game_unlocks aceita no máximo {} itens",
            hlmp_protocol::validate::GAME_UNLOCKS_MAX
        );
        if let Some(bad) = g
            .game_unlocks
            .iter()
            .find(|u| !hlmp_protocol::validate::game_unlock(u))
        {
            anyhow::bail!("gameplay.game_unlocks: nome de trava inválido: {bad:?}");
        }
        let w = &self.world;
        anyhow::ensure!(
            w.day_length_minutes == 0.0 || finite_in(w.day_length_minutes, 1.0, 10_080.0),
            "world.day_length_minutes deve ser 0 (relógio parado) ou estar entre 1 e 10080"
        );
        anyhow::ensure!(
            w.start_hour.is_finite() && (0.0..24.0).contains(&w.start_hour),
            "world.start_hour deve estar entre 0 e 24"
        );
        anyhow::ensure!(
            (1..=10_080).contains(&w.weather_change_minutes),
            "world.weather_change_minutes deve estar entre 1 e 10080"
        );
        anyhow::ensure!(
            !w.dynamic_weather || w.weather_weights.total() > 0,
            "world.weather_weights: com dynamic_weather = true, ao menos um peso deve ser > 0"
        );
        anyhow::ensure!(
            Weather::ALL
                .iter()
                .all(|&x| w.weather_weights.weight(x) <= 1_000_000),
            "world.weather_weights: cada peso deve ser no máximo 1000000"
        );
        anyhow::ensure!(
            self.persistence.history_retention_days >= 1,
            "persistence.history_retention_days deve ser >= 1"
        );
        if self.database.mode == DatabaseMode::External {
            anyhow::ensure!(
                self.database.url.as_deref().is_some_and(|u| !u.is_empty()),
                "database.mode = \"external\" exige database.url"
            );
        }
        if let Some(code) = &self.invite_code {
            anyhow::ensure!(!code.trim().is_empty(), "invite_code não pode ser vazio");
        }
        Ok(())
    }

    /// Regras públicas (status e `Welcome`).
    pub fn rules(&self) -> ServerRules {
        ServerRules {
            pvp: self.gameplay.pvp_mode,
            pvp_max_level_diff: self.gameplay.pvp_max_level_diff,
            exp_rate: self.rates.exp,
            loot_rate: self.rates.loot,
            spawn_rate: self.rates.spawn,
        }
    }

    /// Opções de versões anteriores presentes no arquivo, que não têm mais efeito.
    pub fn obsolete_options(&self) -> Vec<&'static str> {
        let g = &self.gameplay;
        let mut out = Vec::new();
        if g.pvp_kill_xp.is_some() {
            out.push("gameplay.pvp_kill_xp");
        }
        if g.pvp_level_scaling.is_some() {
            out.push("gameplay.pvp_level_scaling");
        }
        out
    }

    /// Porta TCP do portal de contas para um jogo escutando em `game_port`.
    pub fn accounts_port_for(&self, game_port: u16) -> u16 {
        self.accounts_port
            .unwrap_or_else(|| hlmp_protocol::accounts::accounts_port(game_port))
    }

    fn parsed_address(&self) -> Result<Option<ServerAddress>, String> {
        let Some(text) = self.public_address.as_deref().map(str::trim) else {
            return Ok(None);
        };
        if text.is_empty() {
            return Ok(None);
        }
        let address = ServerAddress::parse(text)?;
        let ip: Option<IpAddr> = address.game.host.parse().ok();
        if ip.is_some_and(|ip| ip.is_loopback() || ip.is_unspecified()) {
            return Err(format!("\"{text}\" só funciona nesta máquina"));
        }
        Ok(Some(address))
    }

    /// `public_address` já conferido, com a porta sempre à mostra.
    pub fn announced_address(&self) -> Option<String> {
        let address = self.parsed_address().ok().flatten()?;
        Some(address.to_string())
    }

    pub fn tls_dir(&self) -> PathBuf {
        self.data_dir.join("tls")
    }

    /// O cadastro exige código de convite (fixo ou de uso único).
    pub fn invite_required(&self) -> bool {
        self.invite_only || self.invite_code.is_some()
    }

    pub fn is_banned(&self, username: &str) -> bool {
        let key = hlmp_protocol::validate::username_key(username);
        self.banned_usernames
            .iter()
            .any(|b| hlmp_protocol::validate::username_key(b) == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_address_is_checked() {
        let with = |text: &str| ServerConfig {
            public_address: Some(text.into()),
            ..ServerConfig::default()
        };
        assert_eq!(with(" ").announced_address(), None);
        assert!(with("").validate().is_ok());
        let tunnel = with("a.tunel.gg:1200/b.tunel.gg:900");
        assert!(tunnel.validate().is_ok());
        let shown = tunnel.announced_address();
        assert_eq!(shown.as_deref(), Some("a.tunel.gg:1200/b.tunel.gg:900"));
        let domain = with("castelo.example").announced_address();
        assert_eq!(domain.as_deref(), Some("castelo.example:7777"));
        for bad in ["http://x", "x:0", "127.0.0.1", "0.0.0.0:7777"] {
            assert!(with(bad).validate().is_err(), "{bad}");
        }
    }

    #[test]
    fn example_config_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/server.example.toml");
        let config = ServerConfig::load(&path).unwrap();
        assert_eq!(config.bind.port(), hlmp_protocol::DEFAULT_PORT);
        assert_eq!(config.accounts_port_for(config.bind.port()), 7778);
        assert_eq!(config.database.mode, DatabaseMode::Managed);
        assert!(config.data_dir.is_absolute() || config.data_dir.starts_with(".."));
        assert_eq!(config.persistence, PersistenceConfig::default());
        assert_eq!(config.gameplay, GameplayConfig::default());
        assert_eq!(config.world, WorldConfig::default());
        assert_eq!(config.rates, RatesConfig::default());
        assert_eq!(config.chat, ChatConfig::default());
        let mods = ModsConfig {
            dir: config.mods.dir.clone(),
            ..ModsConfig::default()
        };
        assert_eq!(config.mods, mods);
        assert!(config.mods.dir.ends_with("mods"));
        assert!(config.obsolete_options().is_empty());
        assert!(config.content_dir.ends_with("content"));
    }

    #[test]
    fn gameplay_and_world_are_validated() {
        let parsed: ServerConfig = toml::from_str(
            "[gameplay]\nrespawn_point = [100.0, -200.0, 50.0]\nstarting_gold = 5\n\
             [world]\nday_length_minutes = 0.0\nstart_weather = \"storm\"\n\
             [world.weather_weights]\nsnow = 10",
        )
        .unwrap();
        assert!(parsed.validate().is_ok());
        assert_eq!(parsed.gameplay.respawn_point, Some([100.0, -200.0, 50.0]));
        assert_eq!(parsed.world.start_weather, Weather::Storm);
        assert_eq!(parsed.world.weather_weights.snow, 10);
        assert_eq!(parsed.world.weather_weights.clear, 50, "padrão mantido");
        assert_eq!(parsed.world.day_length_secs(), 0);
        assert_eq!(WorldConfig::default().day_length_secs(), 48 * 60);

        let bad = |f: fn(&mut ServerConfig)| {
            let mut c = ServerConfig::default();
            f(&mut c);
            c.validate().is_err()
        };
        assert!(bad(|c| c.gameplay.player_base_health = 0.0));
        assert!(bad(|c| c.gameplay.player_regen_per_sec = f32::NAN));
        assert!(bad(|c| c.gameplay.respawn_point = Some([0.0, 0.0, 1e9])));
        assert!(bad(|c| c.gameplay.max_visible_entities = 0));
        assert!(bad(|c| c.gameplay.game_unlocks = vec!["Feitiço".into()]));
        assert!(bad(
            |c| c.gameplay.game_unlocks = vec!["Spell_Lumos".into(); 201]
        ));
        assert!(bad(|c| c.world.start_hour = 24.0));
        assert!(bad(|c| c.world.day_length_minutes = 0.5));
        assert!(bad(|c| c.world.weather_change_minutes = 0));
        assert!(bad(|c| c.world.weather_weights = WeatherWeights {
            clear: 0,
            cloudy: 0,
            rain: 0,
            storm: 0,
            fog: 0,
            snow: 0,
        }));
        assert!(!bad(|c| {
            c.world.dynamic_weather = false;
            c.world.weather_weights.clear = 0;
        }));
    }

    #[test]
    fn persistence_is_validated() {
        let mut c = ServerConfig::default();
        c.persistence.autosave_interval_secs = 10;
        assert!(c.validate().is_err());
        c.persistence.autosave_interval_secs = 7200;
        assert!(c.validate().is_ok());
        let parsed: ServerConfig = toml::from_str(
            "[persistence]\nautosave_interval_secs = 600\nsave_on_login = false\n\
             [gameplay]\npvp_mode = \"pvp_enforced\"\npvp_max_level_diff = 0",
        )
        .unwrap();
        assert_eq!(parsed.rules().pvp, PvpMode::PvpEnforced);
        assert_eq!(parsed.rules().pvp_max_level_diff, 0);
        assert_eq!(parsed.persistence.autosave_interval_secs, 600);
        assert!(!parsed.persistence.save_on_login);
        assert!(parsed.persistence.save_on_logout);
    }

    #[test]
    fn rates_and_chat_are_validated() {
        // Inteiro também vale ("exp = 3"); o que não aparece fica no padrão.
        let parsed: ServerConfig = toml::from_str(
            "[rates]\nexp = 3\nloot = 1.5\n[chat]\nretention_days = 30\nhistory_on_join = 0",
        )
        .unwrap();
        assert!(parsed.validate().is_ok());
        let rules = parsed.rules();
        assert_eq!(
            (rules.exp_rate, rules.loot_rate, rules.spawn_rate),
            (3.0, 1.5, 1.0)
        );
        assert_eq!(parsed.chat.retention_secs(), Some(30 * 86_400));
        assert_eq!(ChatConfig::default().retention_secs(), None, "para sempre");

        let ok = |f: fn(&mut ServerConfig)| {
            let mut c = ServerConfig::default();
            f(&mut c);
            c.validate().is_ok()
        };
        assert!(ok(|c| c.rates.exp = 0.0) && ok(|c| c.rates.loot = 0.0));
        assert!(!ok(|c| c.rates.spawn = 0.0), "nada renasceria nunca");
        for bad in [f64::NAN, f64::INFINITY, -1.0, 1e9] {
            for field in 0..3 {
                let mut c = ServerConfig::default();
                let r = &mut c.rates;
                *[&mut r.exp, &mut r.loot, &mut r.spawn][field] = bad;
                assert!(c.validate().is_err(), "{bad}");
            }
        }
        assert!(ok(|c| c.gameplay.pvp_max_level_diff = 0));
        assert!(!ok(|c| c.gameplay.pvp_max_level_diff = 1001));
        assert!(!ok(|c| c.gameplay.level_xp_base = 0));
        assert!(ok(|c| c.chat.history_on_join = 100) && !ok(|c| c.chat.history_on_join = 101));
        assert!(!ok(|c| c.chat.flood_max_messages = 0));
        assert!(!ok(|c| c.chat.flood_window_secs = 0));
    }

    #[test]
    fn mods_are_validated() {
        let parse = |text: &str| toml::from_str::<ServerConfig>(text);
        let parsed = parse(
            "[mods]\ncompat = true\nadmins = [\"Minerva\"]\ncommand_prefix = \"!\"\n\
             [mods.permissions]\nplacar = [\"chat\", \"players.kick\"]",
        )
        .unwrap();
        assert!(parsed.validate().is_ok());
        assert!(parsed.mods.is_admin("minerva") && !parsed.mods.is_admin("draco"));
        assert_eq!(
            parsed.mods.permissions["placar"],
            [Permission::Chat, Permission::PlayersKick]
        );
        let unknown = parse("[mods.permissions]\nplacar = [\"disco\"]").unwrap_err();
        assert!(unknown.to_string().contains("permissão desconhecida"));
        for bad in [
            "time_limit_ms = 0",
            "memory_mb = 1",
            "max_errors = 0",
            "command_prefix = \"\"",
            "command_prefix = \"a\"",
            "command_prefix = \"/ \"",
        ] {
            let parsed = parse(&format!("[mods]\n{bad}")).unwrap();
            assert!(parsed.validate().is_err(), "{bad}");
        }
    }

    /// Um `server.toml` criado por uma versão anterior continua subindo o servidor.
    #[test]
    fn options_from_older_versions_are_accepted_and_reported() {
        let parsed: ServerConfig = toml::from_str(
            "[gameplay]\npvp_mode = \"pvp_enforced\"\npvp_kill_xp = 250\npvp_level_scaling = true",
        )
        .unwrap();
        assert!(parsed.validate().is_ok());
        assert_eq!(
            parsed.obsolete_options(),
            ["gameplay.pvp_kill_xp", "gameplay.pvp_level_scaling"]
        );
        let text = toml::to_string(&parsed).unwrap();
        assert!(!text.contains("pvp_kill_xp") && !text.contains("pvp_level_scaling"));
    }

    #[test]
    fn relative_config_path_gives_absolute_base() {
        let base = base_dir(Path::new("server.toml"));
        assert!(base.is_absolute(), "{}", base.display());
        assert_eq!(base, std::env::current_dir().unwrap());
        let mut c = ServerConfig::default();
        c.resolve_paths(&base);
        assert!(c.data_dir.is_absolute() && c.content_dir.is_absolute());
    }

    #[test]
    fn template_creates_file_and_resolves_paths() {
        let dir = std::env::temp_dir().join(format!("hlmp-config-{}", std::process::id()));
        let path = dir.join("server.toml");
        let (config, created) = ServerConfig::load_or_create(&path).unwrap();
        assert!(created);
        assert_eq!(config.data_dir, dir.join("data"));
        let (_, created) = ServerConfig::load_or_create(&path).unwrap();
        assert!(!created);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bans_ignore_case() {
        let c = ServerConfig {
            banned_usernames: vec!["Draco".into()],
            ..Default::default()
        };
        assert!(c.is_banned("draco"));
        assert!(!c.is_banned("Harry"));
    }
}
