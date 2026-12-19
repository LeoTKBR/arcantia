//! Formato dos arquivos de conteúdo (TOML). Documentação para quem edita: `config/content/README.md`.

use std::collections::BTreeMap;

use arcantia_protocol::{SpellInfo, SpellKind};
use serde::{Deserialize, Serialize};

/// Um arquivo de conteúdo: pode ter quantas entradas de cada tipo quiser.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ContentFile {
    pub creature: Vec<CreatureDef>,
    pub npc: Vec<NpcDef>,
    pub spawn: Vec<SpawnDef>,
    pub item: Vec<ItemDef>,
    pub spell: Vec<SpellDef>,
}

/// Item de inventário (saque de criaturas, lojas dos NPCs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: String,
    /// Nome exibido.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Máximo de unidades no inventário.
    #[serde(default = "default_max_stack")]
    pub max_stack: u32,
    /// Valor de referência em ouro.
    #[serde(default)]
    pub value: u32,
}

fn default_max_stack() -> u32 {
    99
}

/// Feitiço do servidor: o jogador lança no jogo, o mod relata pelo `effect` e o servidor decide
/// o resultado com estes números.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: SpellKind,
    /// Escola/elemento; casa com `resistances` das criaturas.
    #[serde(default = "default_school")]
    pub school: String,
    /// Nome do feitiço **no jogo** (classe do dump, ex.: `ConfringoSpellTool`): o mod relata o
    /// lançamento por este nome e reproduz o efeito nos outros clientes.
    pub effect: String,
    /// Dano ou cura base.
    pub amount: f32,
    /// Alcance em cm.
    pub range: f32,
    #[serde(default)]
    pub cooldown_secs: f32,
    #[serde(default = "one")]
    pub level_required: u32,
}

impl SpellDef {
    /// Como o feitiço vai para o cliente (`Welcome::spells`).
    pub fn info(&self) -> SpellInfo {
        SpellInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            school: self.school.clone(),
            effect: self.effect.clone(),
            amount: self.amount,
            range: self.range,
            cooldown_ms: (self.cooldown_secs * 1000.0)
                .round()
                .clamp(0.0, u32::MAX as f32) as u32,
            level_required: self.level_required,
        }
    }
}

/// Disposição em relação aos jogadores.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Attitude {
    /// Ataca jogadores dentro de `aggro_radius`.
    #[default]
    Hostile,
    /// Só revida.
    Neutral,
    /// Nunca ataca.
    Friendly,
}

/// Faixa de dano por golpe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageRange {
    pub min: f32,
    pub max: f32,
}

/// Habilidade de uma criatura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityDef {
    pub id: String,
    /// Nome exibido.
    #[serde(default)]
    pub name: String,
    pub damage: f32,
    /// Alcance em cm.
    pub range: f32,
    pub cooldown_secs: f32,
    /// Escola de magia/elemento (ex.: "fogo", "gelo", "fisico"); casa com `resistances`.
    #[serde(default = "default_school")]
    pub school: String,
}

fn default_school() -> String {
    "fisico".into()
}

/// Ouro concedido ao derrotar a criatura (sorteado entre `min` e `max`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoldRange {
    pub min: u32,
    pub max: u32,
}

/// Item que pode cair ao derrotar a criatura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootDef {
    pub item: String,
    /// Probabilidade de 0 a 1.
    pub chance: f32,
    #[serde(default = "one")]
    pub min: u32,
    #[serde(default = "one")]
    pub max: u32,
}

fn one() -> u32 {
    1
}

/// Criatura/monstro customizável.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureDef {
    /// Identificador único (`a-z`, `0-9`, `_`), usado em spawns.
    pub id: String,
    /// Nome exibido aos jogadores.
    pub name: String,
    /// Classe do jogo usada pelo mod para representar a criatura (do dump, ex.:
    /// `"BP_Enemy_Character_C"`). Validada no cliente; o servidor só guarda.
    pub archetype: String,
    #[serde(default = "one")]
    pub level: u32,
    pub health: f32,
    #[serde(default)]
    pub attitude: Attitude,
    /// Escala visual (1 = tamanho normal).
    #[serde(default = "unit")]
    pub scale: f32,
    /// Velocidade de movimento em cm/s.
    #[serde(default = "default_speed")]
    pub speed: f32,
    /// Distância em que percebe jogadores (cm).
    #[serde(default = "default_aggro")]
    pub aggro_radius: f32,
    /// Distância máxima do ponto de spawn antes de voltar (cm).
    #[serde(default = "default_leash")]
    pub leash_radius: f32,
    /// Tempo para renascer após derrotada.
    #[serde(default = "default_respawn")]
    pub respawn_secs: u32,
    pub damage: DamageRange,
    /// Resistência por escola (0 = nenhuma, 1 = imune).
    #[serde(default)]
    pub resistances: BTreeMap<String, f32>,
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    #[serde(default)]
    pub loot: Vec<LootDef>,
    /// Ouro concedido a quem derrota (padrão: nenhum).
    #[serde(default)]
    pub gold: GoldRange,
    /// Experiência concedida ao derrotar.
    #[serde(default)]
    pub experience: u32,
    /// Marcadores livres (ex.: "chefe", "noturna").
    #[serde(default)]
    pub tags: Vec<String>,
}

fn unit() -> f32 {
    1.0
}
fn default_speed() -> f32 {
    300.0
}
fn default_aggro() -> f32 {
    1500.0
}
fn default_leash() -> f32 {
    4000.0
}
fn default_respawn() -> u32 {
    300
}

/// Papel de um NPC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NpcRole {
    /// Só ambienta (anda, conversa).
    #[default]
    Ambient,
    Merchant,
    QuestGiver,
    Trainer,
    Guard,
}

/// Item à venda.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopItem {
    pub item: String,
    pub price: u32,
    /// `None` = estoque infinito.
    #[serde(default)]
    pub stock: Option<u32>,
}

/// NPC customizável.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    pub archetype: String,
    #[serde(default)]
    pub role: NpcRole,
    #[serde(default = "friendly")]
    pub attitude: Attitude,
    /// Falas exibidas ao interagir (em ordem ou sorteadas pelo cliente).
    #[serde(default)]
    pub dialogue: Vec<String>,
    /// Itens à venda (`role = "merchant"`).
    #[serde(default)]
    pub shop: Vec<ShopItem>,
    #[serde(default = "yes")]
    pub invulnerable: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn friendly() -> Attitude {
    Attitude::Friendly
}
fn yes() -> bool {
    true
}

/// Ponto onde criaturas/NPCs aparecem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnDef {
    pub id: String,
    /// `id` de uma criatura ou NPC.
    pub entity: String,
    /// Posição no mundo do jogo, em cm `[x, y, z]`.
    pub position: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    #[serde(default = "one")]
    pub count: u32,
    /// Espalha as `count` entidades num círculo deste raio (cm).
    #[serde(default)]
    pub radius: f32,
    /// Sobrescreve o `respawn_secs` da criatura.
    #[serde(default)]
    pub respawn_secs: Option<u32>,
    #[serde(default = "yes")]
    pub enabled: bool,
}
