//! Formato dos arquivos do mapa do servidor (TOML). Documentação para quem edita: `docs/map.md`.
//!
//! Posições em cm `[x, y, z]` (coordenadas do jogo), rotações em graus `[pitch, yaw, roll]`.

use arcantia_protocol::{NativeRuleAction, PvpMode, Rot3, Transform, Vec3};
use serde::{Deserialize, Serialize};

use crate::content::{GoldRange, LootDef, SpawnDef};

/// Um arquivo do mapa: pode ter quantas entradas de cada tipo quiser.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MapFile {
    /// Objetos colocados no mundo: cenário, portas, baús e textos.
    pub object: Vec<ObjectDef>,
    /// Áreas que levam o jogador a outro lugar (origem → alcance → destino).
    pub teleport: Vec<TeleportDef>,
    /// Pontos de viagem rápida do servidor (marcador → descoberta → chegada).
    pub waypoint: Vec<WaypointDef>,
    /// Áreas com nome e regras próprias (PvP, área segura, renascimento).
    pub zone: Vec<ZoneDef>,
    /// Criaturas e NPCs do conteúdo colocados por este mapa (mesmo formato de `content/`).
    pub spawn: Vec<SpawnDef>,
    /// Regras sobre o que é nativo do jogo (manter, esconder, atravessável).
    pub native: Vec<NativeRuleDef>,
    /// Onde personagens novos começam e quem não tem zona de renascimento reaparece.
    pub player_spawn: Vec<PlayerSpawnDef>,
}

impl MapFile {
    /// Soma outro arquivo a este (as entradas dele vão depois).
    pub fn extend(&mut self, other: MapFile) {
        self.object.extend(other.object);
        self.teleport.extend(other.teleport);
        self.waypoint.extend(other.waypoint);
        self.zone.extend(other.zone);
        self.spawn.extend(other.spawn);
        self.native.extend(other.native);
        self.player_spawn.extend(other.player_spawn);
    }

    /// Nenhuma entrada.
    pub fn is_empty(&self) -> bool {
        self.object.is_empty()
            && self.teleport.is_empty()
            && self.waypoint.is_empty()
            && self.zone.is_empty()
            && self.spawn.is_empty()
            && self.native.is_empty()
            && self.player_spawn.is_empty()
    }

    /// Total de entradas.
    pub fn len(&self) -> usize {
        self.object.len()
            + self.teleport.len()
            + self.waypoint.len()
            + self.zone.len()
            + self.spawn.len()
            + self.native.len()
            + self.player_spawn.len()
    }
}

/// Tipo de um [`ObjectDef`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectType {
    /// Qualquer classe do jogo como cenário.
    #[default]
    Prop,
    /// Porta que o servidor abre e fecha (chave, nível, tempo).
    Door,
    /// Baú com saque do servidor.
    Chest,
    /// Texto flutuante.
    Label,
}

impl ObjectType {
    pub const ALL: [ObjectType; 4] = [Self::Prop, Self::Door, Self::Chest, Self::Label];

    /// Nome em pt-BR.
    pub fn label(self) -> &'static str {
        match self {
            Self::Prop => "Cenário",
            Self::Door => "Porta",
            Self::Chest => "Baú",
            Self::Label => "Texto",
        }
    }

    /// Precisa de `archetype` (classe do jogo).
    pub fn needs_archetype(self) -> bool {
        !matches!(self, Self::Label)
    }
}

/// Objeto colocado no mundo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectDef {
    /// Identificador único no mapa (`a-z`, `0-9`, `_`).
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: ObjectType,
    /// Nome exibido (dica de interação, rótulo).
    #[serde(default)]
    pub name: String,
    /// Classe do jogo que o mod cria (do dump, ex.: `"BP_Door_Template_C"`). Validada no
    /// cliente; o servidor só confere o formato.
    #[serde(default)]
    pub archetype: String,
    pub position: [f32; 3],
    /// `[pitch, yaw, roll]` em graus.
    #[serde(default)]
    pub rotation: [f32; 3],
    #[serde(default = "ones")]
    pub scale: [f32; 3],
    /// `false` = dá para atravessar.
    #[serde(default = "yes")]
    pub collision: bool,
    /// Regras da porta (`type = "door"`).
    #[serde(default)]
    pub door: DoorDef,
    /// Saque do baú (`type = "chest"`).
    #[serde(default)]
    pub chest: ChestDef,
    /// Texto (`type = "label"`).
    #[serde(default)]
    pub label: LabelDef,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Marcadores livres (organização no editor, filtros dos mods).
    #[serde(default)]
    pub tags: Vec<String>,
}

impl ObjectDef {
    /// Objeto novo com os valores padrão.
    pub fn new(id: impl Into<String>, kind: ObjectType, position: Vec3) -> Self {
        Self {
            id: id.into(),
            kind,
            name: String::new(),
            archetype: String::new(),
            position: to_array(position),
            rotation: [0.0; 3],
            scale: ones(),
            collision: true,
            door: DoorDef::default(),
            chest: ChestDef::default(),
            label: LabelDef::default(),
            enabled: true,
            tags: Vec::new(),
        }
    }

    pub fn transform(&self) -> Transform {
        Transform {
            position: to_vec(self.position),
            rotation: Rot3::new(self.rotation[0], self.rotation[1], self.rotation[2]),
            scale: to_vec(self.scale),
        }
    }
}

/// Regras de uma porta.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DoorDef {
    /// Começa aberta.
    pub open: bool,
    /// Começa trancada (só abre com `key_item`, `level_required` ou um mod/admin).
    pub locked: bool,
    /// Item do conteúdo que destranca (fica no inventário).
    pub key_item: Option<String>,
    /// Nível mínimo para abrir (0 = qualquer).
    pub level_required: u32,
    /// Fecha sozinha depois de tantos segundos aberta (0 = fica aberta).
    pub auto_close_secs: u32,
}

/// Saque de um baú.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChestDef {
    pub loot: Vec<LootDef>,
    pub gold: GoldRange,
    /// Tempo para o baú encher de novo.
    pub respawn_secs: u32,
    /// `true` = um só saque para todos (o primeiro leva); `false` = cada conta saqueia uma vez
    /// por renascimento.
    pub shared: bool,
    /// Nível mínimo para abrir (0 = qualquer).
    pub level_required: u32,
}

impl Default for ChestDef {
    fn default() -> Self {
        Self {
            loot: Vec::new(),
            gold: GoldRange::default(),
            respawn_secs: 600,
            shared: false,
            level_required: 0,
        }
    }
}

/// Texto flutuante.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LabelDef {
    pub text: String,
    /// RGBA.
    pub color: [u8; 4],
}

impl Default for LabelDef {
    fn default() -> Self {
        Self {
            text: String::new(),
            color: [255, 255, 255, 255],
        }
    }
}

/// Teleporte por área. Todo sistema de navegação segue o mesmo modelo **origem → alcance →
/// destino** (tabela em `docs/map.md`):
///
/// - **origem**: `position`, o centro da área de entrada;
/// - **alcance**: `radius`, quem entra na esfera com esse raio é levado;
/// - **destino**: `destination` + `destination_yaw`, onde o jogador aparece e para onde olha.
///
/// O destino não pode ficar dentro do próprio raio (o jogador chegaria em cima do teleporte):
/// `validate_map` recusa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeleportDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// **Origem**: centro da área de entrada.
    pub position: [f32; 3],
    /// **Alcance**: raio da área de entrada (cm, esfera em volta da origem).
    #[serde(default = "default_teleport_radius")]
    pub radius: f32,
    /// **Destino**: onde o jogador aparece.
    pub destination: [f32; 3],
    /// Giro (graus) do jogador ao chegar no destino.
    #[serde(default)]
    pub destination_yaw: f32,
    /// Nível mínimo (0 = qualquer).
    #[serde(default)]
    pub level_required: u32,
    /// Objeto/efeito do jogo que marca a área (opcional).
    #[serde(default)]
    pub archetype: Option<String>,
    /// Espera entre dois usos pelo mesmo jogador.
    #[serde(default = "default_teleport_cooldown")]
    pub cooldown_secs: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// Ponto de viagem rápida, no mesmo modelo **origem → alcance → destino** do teleporte:
///
/// - **origem**: `position`, o marcador do ponto (o que o jogador vê e descobre);
/// - **alcance**: `discover_radius`, chegar a essa distância (no plano) descobre o ponto. A viagem
///   em si sai de qualquer lugar, pelo menu de viagem, para um ponto já descoberto;
/// - **destino**: `arrival` + `arrival_yaw`, onde o jogador chega ao viajar. Sem `arrival`, chega
///   no próprio marcador (`position`, com o `yaw`), como antes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaypointDef {
    pub id: String,
    pub name: String,
    /// **Origem**: o marcador do ponto e o centro da área de descoberta. Sem `arrival`, é também
    /// onde o jogador chega.
    pub position: [f32; 3],
    /// Giro (graus) do marcador; sem `arrival_yaw`, também o giro na chegada.
    #[serde(default)]
    pub yaw: f32,
    /// **Alcance**: chegar a esta distância (cm, no plano) descobre o ponto.
    #[serde(default = "default_discover_radius")]
    pub discover_radius: f32,
    /// **Destino**: onde o jogador chega pela viagem rápida (ex.: na frente do marcador, fora de
    /// uma parede). Ausente = em `position`.
    #[serde(default)]
    pub arrival: Option<[f32; 3]>,
    /// Giro (graus) na chegada. Ausente = `yaw`.
    #[serde(default)]
    pub arrival_yaw: Option<f32>,
    /// Já vem descoberto para todos.
    #[serde(default)]
    pub unlocked: bool,
    /// Objeto do jogo que marca o ponto (opcional, ex.: `"BP_FastTravel_C"`).
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl WaypointDef {
    /// Ponto de viagem novo, com chegada no próprio marcador.
    pub fn new(id: impl Into<String>, name: impl Into<String>, position: [f32; 3]) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            position,
            yaw: 0.0,
            discover_radius: default_discover_radius(),
            arrival: None,
            arrival_yaw: None,
            unlocked: false,
            archetype: None,
            enabled: true,
        }
    }

    /// **Destino** da viagem rápida: `arrival`/`arrival_yaw`, ou o marcador (`position`/`yaw`).
    pub fn arrival_point(&self) -> ([f32; 3], f32) {
        (
            self.arrival.unwrap_or(self.position),
            self.arrival_yaw.unwrap_or(self.yaw),
        )
    }
}

/// Forma de uma zona (no plano; a altura não conta).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneShape {
    #[default]
    Circle,
    /// Retângulo `size = [largura, profundidade]`, girado por `yaw`.
    Box,
}

/// Área com nome e regras próprias.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub shape: ZoneShape,
    pub center: [f32; 3],
    /// Raio (`shape = "circle"`), cm.
    #[serde(default = "default_zone_radius")]
    pub radius: f32,
    /// `[largura, profundidade]` (`shape = "box"`), cm.
    #[serde(default = "default_zone_size")]
    pub size: [f32; 2],
    /// Giro do retângulo (graus).
    #[serde(default)]
    pub yaw: f32,
    /// Modo de combate dentro da zona (ausente = o do servidor).
    #[serde(default)]
    pub pvp: Option<PvpMode>,
    /// Ninguém sofre dano dentro da zona.
    #[serde(default)]
    pub safe: bool,
    /// Mostra o nome ao entrar.
    #[serde(default = "yes")]
    pub announce: bool,
    /// **Destino** do renascer: quem é derrotado dentro da zona (a origem e o alcance são a própria
    /// área: `center` + `radius`/`size`) reaparece aqui. Ausente = o nascimento padrão do mapa.
    #[serde(default)]
    pub respawn: Option<[f32; 3]>,
    /// Zonas sobrepostas: vale a de maior prioridade.
    #[serde(default)]
    pub priority: i32,
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// Regra sobre o que é nativo do jogo (ver [`arcantia_protocol::NativeRule`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRuleDef {
    /// Classe do jogo ou padrão com `*`.
    pub class: String,
    #[serde(default)]
    pub center: [f32; 3],
    /// Raio no plano (cm); 0 = o mapa todo.
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub action: NativeRuleAction,
    /// Anotação do dono (só no editor).
    #[serde(default)]
    pub note: String,
}

/// Ponto de nascimento de jogadores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerSpawnDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub position: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    /// Usado para personagens novos (o primeiro marcado vale; sem nenhum marcado, o primeiro da
    /// lista).
    #[serde(default)]
    pub default: bool,
}

pub fn to_vec(a: [f32; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

pub fn to_array(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

fn ones() -> [f32; 3] {
    [1.0; 3]
}
fn yes() -> bool {
    true
}
fn default_teleport_radius() -> f32 {
    150.0
}
fn default_teleport_cooldown() -> u32 {
    3
}
fn default_discover_radius() -> f32 {
    800.0
}
fn default_zone_radius() -> f32 {
    2000.0
}
fn default_zone_size() -> [f32; 2] {
    [4000.0, 4000.0]
}
