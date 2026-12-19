//! Tipos de jogo do protocolo v3: combate, feitiços, criaturas/NPCs (entidades), inventário,
//! lojas e relógio do mundo.
//!
//! Tudo aqui é **decidido pelo servidor**. O cliente só relata intenções (lançar um feitiço,
//! interagir, comprar) e exibe o resultado. Os tipos são próprios do protocolo: nada de
//! `arcantia-sdk` aqui.

use serde::{Deserialize, Serialize};

use crate::PlayerId;
use crate::math::Vec3;

/// Identificador de uma entidade do servidor (criatura ou NPC), atribuído ao subir o mundo.
pub type EntityId = u32;

/// Quem age ou sofre uma ação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Actor {
    Player(PlayerId),
    Entity(EntityId),
}

/// Alvo de um feitiço.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// O próprio lançador (cura, escudo...).
    Caster,
    Player(PlayerId),
    Entity(EntityId),
    /// Um ponto no mundo (feitiço de área).
    Point(Vec3),
}

/// Vida atual e máxima.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vitals {
    pub health: f32,
    pub max_health: f32,
}

impl Vitals {
    pub fn full(max_health: f32) -> Self {
        Self {
            health: max_health,
            max_health,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }
}

/// O que um feitiço faz.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellKind {
    /// Causa dano no alvo.
    #[default]
    Damage,
    /// Recupera vida do alvo (ou do lançador).
    Heal,
}

/// Feitiço disponível no servidor (definido em `content/` pelo dono, enviado no `Welcome`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellInfo {
    /// Id do conteúdo (`a-z`, `0-9`, `_`).
    pub id: String,
    pub name: String,
    pub kind: SpellKind,
    /// Escola/elemento (casa com as resistências das criaturas).
    pub school: String,
    /// Nome do feitiço **no jogo** que dispara este feitiço do servidor (o mod relata o que o
    /// jogador lançou por esse nome) e cujo efeito visual é reproduzido nos outros clientes.
    pub effect: String,
    /// Dano ou cura base.
    pub amount: f32,
    /// Alcance máximo em cm.
    pub range: f32,
    pub cooldown_ms: u32,
    pub level_required: u32,
}

/// Criatura ou NPC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityKind {
    #[default]
    Creature,
    Npc,
}

/// Disposição de uma entidade em relação aos jogadores.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Disposition {
    #[default]
    Hostile,
    Neutral,
    Friendly,
}

/// Dados de uma entidade quando ela entra na área de interesse do jogador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityInfo {
    pub entity: EntityId,
    pub kind: EntityKind,
    pub name: String,
    /// Classe do jogo que o mod usa para representar a entidade (do dump).
    pub archetype: String,
    pub level: u32,
    pub scale: f32,
    pub disposition: Disposition,
    pub vitals: Vitals,
    pub position: Vec3,
    pub yaw: f32,
    /// Tem falas ou loja (o mod mostra a dica de interação).
    pub interactive: bool,
    /// Pode ser atacada.
    pub attackable: bool,
}

/// O que a entidade está fazendo (para a animação no cliente).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityAction {
    #[default]
    Idle,
    Move,
    Attack,
    /// Voltando ao ponto de origem (desistiu da perseguição).
    Return,
    Dead,
}

/// Estado contínuo de uma entidade (datagrama, a cada tick).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct EntityState {
    pub entity: EntityId,
    pub position: Vec3,
    pub yaw: f32,
    pub action: EntityAction,
}

/// Datagrama com estados de entidades próximas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntitySnapshot {
    pub tick: u64,
    pub entities: Vec<EntityState>,
}

/// Dano aplicado pelo servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamageEvent {
    /// `None` = ambiente/sistema.
    pub source: Option<Actor>,
    pub target: Actor,
    /// Feitiço ou habilidade que causou o dano (id do conteúdo).
    pub spell: Option<String>,
    pub amount: f32,
    /// Vida do alvo depois do dano.
    pub vitals: Vitals,
}

/// Uma pilha de itens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    /// Id do item no conteúdo.
    pub item: String,
    pub quantity: u32,
}

/// Item do catálogo do servidor (enviado no `Welcome`, para exibir nomes em vez de ids).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInfo {
    pub id: String,
    pub name: String,
}

/// Inventário do personagem (fonte de verdade: banco do servidor).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub gold: u64,
    pub items: Vec<ItemStack>,
}

/// Item à venda numa loja.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopOffer {
    pub item: String,
    /// Nome exibido do item.
    pub name: String,
    pub price: u32,
    /// `None` = estoque infinito.
    pub stock: Option<u32>,
}

/// Resposta a uma interação com um NPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dialogue {
    pub entity: EntityId,
    pub name: String,
    pub lines: Vec<String>,
    pub shop: Vec<ShopOffer>,
}

/// Clima do mundo, decidido pelo servidor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Clear,
    Cloudy,
    Rain,
    Storm,
    Fog,
    Snow,
}

impl Weather {
    pub const ALL: [Weather; 6] = [
        Weather::Clear,
        Weather::Cloudy,
        Weather::Rain,
        Weather::Storm,
        Weather::Fog,
        Weather::Snow,
    ];

    /// Nome em pt-BR.
    pub fn label(self) -> &'static str {
        match self {
            Weather::Clear => "Céu limpo",
            Weather::Cloudy => "Nublado",
            Weather::Rain => "Chuva",
            Weather::Storm => "Tempestade",
            Weather::Fog => "Neblina",
            Weather::Snow => "Neve",
        }
    }
}

/// Hora do dia e clima do servidor. O cliente avança o relógio sozinho entre atualizações.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldTime {
    /// Hora do dia, de 0 (meia-noite) a 24.
    pub hour: f32,
    /// Duração de um dia do jogo em segundos reais (0 = relógio parado).
    pub day_length_secs: u32,
    pub weather: Weather,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vitals() {
        let mut v = Vitals::full(100.0);
        assert!(!v.is_dead());
        v.health = 0.0;
        assert!(v.is_dead());
    }

    #[test]
    fn weather_labels_are_unique() {
        let labels: std::collections::BTreeSet<_> =
            Weather::ALL.iter().map(|w| w.label()).collect();
        assert_eq!(labels.len(), Weather::ALL.len());
    }
}
