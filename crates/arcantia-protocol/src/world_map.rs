//! Mapa do servidor (v6): o que o dono monta no editor do painel e o mod materializa no jogo.
//!
//! O **mapa do servidor é a fonte de verdade**. O jogo continua desenhando o terreno, os
//! prédios e a iluminação dele (nada disso trafega nem é copiado), mas tudo o que é *sistema* vem
//! do servidor:
//!
//! - **objetos** ([`MapObjectInfo`]): cenário (`Prop`), portas, baús, marcadores de teleporte, pontos
//!   de viagem rápida e textos, com estado decidido pelo servidor (porta aberta, baú saqueado);
//! - **regras sobre o que é nativo do jogo** ([`NativeRule`]): manter, esconder ou deixar
//!   atravessável um personagem/objeto do próprio jogo, por classe e área. Substituem a regra
//!   padrão do mod (que esconde a população do modo história);
//! - **viagem rápida** ([`WaypointInfo`]): pontos do servidor, descobertos ao chegar perto;
//! - **zonas** ([`ZoneInfo`]): áreas com nome e regras próprias (PvP, área segura);
//! - **teleporte**: o servidor detecta o jogador na área do teleporte e manda
//!   [`crate::ServerMessage::Teleported`]; o cliente só obedece;
//! - **importação**: o editor pede a um cliente ([`crate::ServerMessage::MapExportRequest`]) a
//!   lista de objetos nativos em volta dele ([`NativeObject`]), para usar o mapa do jogo como base.
//!
//! Tipos próprios do protocolo: nada de `arcantia-sdk` aqui. Classes do jogo são só nomes (`String`),
//! validados no cliente.

use serde::{Deserialize, Serialize};

use crate::math::{Rot3, Vec3};
use crate::rules::PvpMode;

/// Identificador de um objeto do mapa, atribuído pelo servidor ao carregar/publicar o mapa.
pub type MapObjectId = u32;

/// Máximo de objetos por [`crate::ServerMessage::MapObjectsSpawned`] / `MapObjectsDespawned`.
pub const MAP_OBJECT_BATCH_MAX: usize = 32;
/// Máximo de regras em [`crate::ServerMessage::NativeRules`].
pub const NATIVE_RULES_MAX: usize = 512;
/// Máximo de pontos em [`crate::ServerMessage::Waypoints`].
pub const WAYPOINTS_MAX: usize = 512;
/// Máximo de objetos por pedaço de [`crate::ClientMessage::MapExport`].
pub const MAP_EXPORT_CHUNK_MAX: usize = 256;
/// Máximo de objetos numa exportação inteira (soma dos pedaços).
pub const MAP_EXPORT_MAX: usize = 20_000;
/// Raio máximo pedido numa exportação (cm).
pub const MAP_EXPORT_RADIUS_MAX: f32 = 200_000.0;
/// Tamanho máximo de um nome de classe do jogo ou padrão de classe.
pub const CLASS_NAME_MAX: usize = 128;
/// Tamanho máximo de nomes e textos exibidos de objetos do mapa.
pub const MAP_TEXT_MAX: usize = 200;

/// Posição, rotação e escala de um objeto (cm, graus, fator por eixo).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Rot3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Rot3::default(),
            scale: Vec3::new(1.0, 1.0, 1.0),
        }
    }
}

impl Transform {
    pub fn at(position: Vec3, yaw: f32) -> Self {
        Self {
            position,
            rotation: Rot3::new(0.0, yaw, 0.0),
            ..Self::default()
        }
    }

    pub fn is_finite(&self) -> bool {
        self.position.is_finite()
            && [self.rotation.pitch, self.rotation.yaw, self.rotation.roll]
                .iter()
                .all(|v| v.is_finite())
            && self.scale.is_finite()
    }
}

/// Estado de uma porta (decidido pelo servidor).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorState {
    #[default]
    Closed,
    Open,
    /// Fechada e trancada: só abre com a chave, o nível ou a ordem do servidor.
    Locked,
}

/// O que é um objeto do mapa e como o mod o representa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MapObjectKind {
    /// Qualquer classe do jogo como cenário (`archetype`, do dump). `collision = false` deixa
    /// atravessar.
    Prop { archetype: String, collision: bool },
    /// Porta: aberta = sem colisão (e animação, se a classe tiver), fechada/trancada = bloqueia.
    Door { archetype: String, state: DoorState },
    /// Baú com saque do servidor. `opened` = já saqueado por este jogador (ou por todos, se o
    /// baú for compartilhado) e ainda sem renascer.
    Chest { archetype: String, opened: bool },
    /// Marcador visual da área de um teleporte (`archetype` opcional: efeito/objeto do jogo). A
    /// troca de lugar é do servidor ([`crate::ServerMessage::Teleported`]).
    Teleport {
        radius: f32,
        archetype: Option<String>,
    },
    /// Ponto de viagem rápida (`waypoint` = id em [`WaypointInfo::id`]).
    Waypoint {
        waypoint: String,
        archetype: Option<String>,
    },
    /// Texto flutuante no mundo (cor RGBA).
    Label { text: String, color: [u8; 4] },
}

impl MapObjectKind {
    /// Classe do jogo usada para representar o objeto, se houver.
    pub fn archetype(&self) -> Option<&str> {
        match self {
            Self::Prop { archetype, .. }
            | Self::Door { archetype, .. }
            | Self::Chest { archetype, .. } => Some(archetype),
            Self::Teleport { archetype, .. } | Self::Waypoint { archetype, .. } => {
                archetype.as_deref()
            }
            Self::Label { .. } => None,
        }
    }
}

/// Um objeto do mapa quando entra na área de interesse do jogador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapObjectInfo {
    pub id: MapObjectId,
    /// Nome exibido (dica de interação, rótulo). Pode ser vazio.
    pub name: String,
    pub kind: MapObjectKind,
    pub transform: Transform,
    /// Pode ser usado com a tecla de interagir (porta, baú, ponto de viagem):
    /// [`crate::ClientMessage::InteractObject`].
    pub interactive: bool,
}

/// Mudança de estado de um objeto já visível.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapObjectState {
    Door(DoorState),
    Chest { opened: bool },
}

/// O que fazer com um personagem ou objeto **nativo** do jogo que casa com a regra.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeRuleAction {
    /// Fica como o jogo deixou (ex.: um vendedor, uma porta nativa que o dono quer manter).
    #[default]
    Keep,
    /// Sai de cena: invisível e sem colisão.
    Hide,
    /// Fica visível, mas não bloqueia a passagem.
    Passable,
}

/// Regra sobre o que é nativo do jogo, aplicada pelo mod **antes** da regra padrão.
///
/// Quando várias casam, vale a de raio menor (a mais específica); empate = a última da lista.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeRule {
    /// Nome da classe do jogo ou padrão com `*` (`BP_HW_RavenclawArmor_C`, `BP_Door*`, `*Guard*`).
    pub class: String,
    /// Centro da área (cm).
    pub center: Vec3,
    /// Raio da área no plano (cm); `0` = o mapa todo.
    pub radius: f32,
    pub action: NativeRuleAction,
}

/// Ponto de viagem rápida do servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaypointInfo {
    /// Id do mapa (`a-z`, `0-9`, `_`).
    pub id: String,
    pub name: String,
    pub position: Vec3,
    /// O jogador já esteve lá (ou o ponto vem liberado): pode viajar para ele.
    pub discovered: bool,
}

/// Zona em que o jogador está (para o HUD); as regras são aplicadas pelo servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneInfo {
    pub id: String,
    pub name: String,
    /// Modo de combate dentro da zona (`None` = o do servidor).
    pub pvp: Option<PvpMode>,
    /// Área segura: ninguém sofre dano.
    pub safe: bool,
}

/// Objeto nativo encontrado pelo mod em volta do jogador, na importação do mapa do jogo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeObject {
    /// Classe do jogo (`BP_FastTravel_C`).
    pub class: String,
    /// Nome do objeto no nível (`BP_FastTravel_Hogsmeade_2`), para o dono reconhecer.
    pub name: String,
    pub transform: Transform,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archetype_of_each_kind() {
        let prop = MapObjectKind::Prop {
            archetype: "BP_Crate_C".into(),
            collision: true,
        };
        assert_eq!(prop.archetype(), Some("BP_Crate_C"));
        let teleport = MapObjectKind::Teleport {
            radius: 100.0,
            archetype: None,
        };
        assert_eq!(teleport.archetype(), None);
        let label = MapObjectKind::Label {
            text: "Oi".into(),
            color: [255; 4],
        };
        assert_eq!(label.archetype(), None);
    }

    #[test]
    fn transform_rejects_nan() {
        let mut t = Transform::at(Vec3::new(1.0, 2.0, 3.0), 90.0);
        assert!(t.is_finite());
        t.scale.x = f32::NAN;
        assert!(!t.is_finite());
    }
}
