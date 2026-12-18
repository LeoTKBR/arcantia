//! Mensagens trocadas entre cliente (mod no jogo / launcher) e servidor.
//!
//! Há dois canais lógicos sobre uma única conexão QUIC (UDP):
//!
//! | Canal | Transporte QUIC | Tipos | Uso |
//! |---|---|---|---|
//! | Controle | stream bidirecional, confiável e ordenado | [`ClientMessage`] / [`ServerMessage`] | handshake, entrar/sair, chat, eventos |
//! | Estado | datagramas, não confiáveis | [`ClientDatagram`] / [`ServerDatagram`] | posição/rotação/animação a cada tick |
//!
//! Cadastro e login **não** passam por aqui: ficam no portal de contas TCP+TLS ([`crate::accounts`]), que
//! entrega um token de sessão. O [`Hello`] apresenta esse token.
//!
//! **Atenção (postcard):** variantes de enum são codificadas pelo índice. Reordenar,
//! remover ou mudar campos é uma mudança incompatível: incremente
//! [`crate::PROTOCOL_VERSION`]. Novas variantes vão sempre **no final**.

use serde::{Deserialize, Serialize};

use crate::PlayerId;
use crate::character::{Character, CharacterLook};
use crate::gameplay::{
    Actor, DamageEvent, Dialogue, EntityId, EntityInfo, EntitySnapshot, Inventory, ItemStack,
    SpellInfo, Target, Vitals, WorldTime,
};
use crate::math::{Rot3, Vec3};
use crate::world_map::{
    MapObjectId, MapObjectInfo, MapObjectState, NativeObject, NativeRule, WaypointInfo, ZoneInfo,
};

// ---------------------------------------------------------------------------
// Canal de controle (confiável)
// ---------------------------------------------------------------------------

/// Cliente → servidor, no stream de controle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Primeira mensagem de uma sessão de jogo.
    Hello(Hello),
    /// Primeira (e única) mensagem de uma consulta de status via QUIC. O launcher usa o portal de contas
    /// ([`crate::accounts::AccountAction::Status`]); esta variante serve a ferramentas como o bot.
    StatusRequest,
    /// Mensagem do chat global. Limpa e validada no servidor ([`crate::validate::chat`]), que
    /// também limita a quantidade por jogador (a recusa volta como [`ServerMessage::Notice`]).
    Chat { text: String },
    /// Saída voluntária. O servidor encerra a conexão em seguida.
    Leave,
    /// Visual escolhido no criador de personagem do jogo. Só é aceito uma vez, enquanto o
    /// personagem ainda não tem visual (`Character::look == None`).
    ///
    /// `gender` é o corpo escolhido lá: os presets são diferentes por corpo e o criador permite
    /// trocar o que foi marcado no launcher.
    SubmitLook { gender: Gender, look: CharacterLook },
    // --- v3 ---
    /// O jogador lançou um feitiço no jogo. O servidor valida (existe, recarga, nível, alcance,
    /// regras de PvP) e decide o resultado; a origem é a posição que o **servidor** conhece.
    CastSpell { spell: String, target: Target },
    /// Pedido para reaparecer depois de derrotado (respeita `[gameplay] respawn_secs`).
    Respawn,
    /// Falar com um NPC (precisa estar perto).
    Interact { entity: EntityId },
    /// Comprar `quantity` unidades de `item` na loja do NPC `npc` (precisa estar perto).
    BuyItem {
        npc: EntityId,
        item: String,
        quantity: u32,
    },
    // --- v6 ---
    /// Usar um objeto do mapa (abrir porta, saquear baú, descobrir ponto de viagem). O servidor
    /// confere distância, chave, nível e estado.
    InteractObject { object: MapObjectId },
    /// Viajar para um ponto de viagem rápida já descoberto. O servidor confere e responde com
    /// [`ServerMessage::Teleported`] (ou um aviso).
    TravelTo { waypoint: String },
    /// Resposta a [`ServerMessage::MapExportRequest`], em pedaços de até
    /// [`crate::world_map::MAP_EXPORT_CHUNK_MAX`] objetos; `done` no último. Só é aceita do
    /// jogador a quem o pedido foi feito, com o mesmo `request`.
    MapExport {
        request: u32,
        objects: Vec<NativeObject>,
        done: bool,
    },
}

/// Servidor → cliente, no stream de controle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Resposta positiva ao [`Hello`]. Em `Box` porque é muito maior que as outras variantes
    /// (o formato no fio é o mesmo: postcard serializa o conteúdo do `Box`).
    Welcome(Box<Welcome>),
    /// Resposta negativa ao [`Hello`]. A conexão é fechada em seguida.
    Rejected(RejectReason),
    /// Resposta ao [`ClientMessage::StatusRequest`].
    Status(ServerStatus),
    PlayerJoined(PlayerInfo),
    PlayerLeft {
        player_id: PlayerId,
    },
    PlayerUpdated(PlayerInfo),
    /// Chat global: vai para todos, inclusive quem enviou.
    Chat {
        from: PlayerId,
        text: String,
    },
    /// Mensagem do sistema (avisos do admin, reinício etc.).
    Notice {
        text: String,
    },
    /// O servidor vai encerrar a conexão.
    Kicked {
        reason: String,
    },
    /// Resposta a [`ClientMessage::SubmitLook`]: visual validado e gravado.
    LookSaved {
        gender: Gender,
        look: CharacterLook,
    },
    /// Resposta a [`ClientMessage::SubmitLook`]: visual recusado (motivo legível).
    LookRejected {
        reason: String,
    },
    /// O jogador ganhou experiência (ex.: abate em PvP Enforced). Valores já somados pelo
    /// servidor, que é a fonte de verdade.
    ExperienceGained {
        /// Já multiplicado pelo rate do servidor (u64 desde a v4).
        amount: u64,
        total: u64,
        level: u32,
        reason: String,
    },
    // --- v3 ---
    /// Alguém lançou um feitiço por perto (para o efeito visual).
    SpellCast {
        caster: Actor,
        spell: String,
        target: Target,
    },
    /// Resposta a [`ClientMessage::CastSpell`] recusado (recarga, alcance, regras...).
    SpellRejected {
        spell: String,
        reason: String,
    },
    /// Dano aplicado pelo servidor (a um jogador ou entidade visível).
    Damaged(DamageEvent),
    /// Vida mudou sem dano (cura, regeneração, reaparecimento).
    VitalsChanged {
        actor: Actor,
        vitals: Vitals,
    },
    /// Jogador ou entidade derrotado.
    Died {
        actor: Actor,
        killer: Option<Actor>,
    },
    /// Um jogador reapareceu (o próprio cliente teleporta o personagem para cá).
    Respawned {
        player_id: PlayerId,
        position: Vec3,
        yaw: f32,
        vitals: Vitals,
    },
    /// Entidades que entraram na área de interesse (até [`ENTITY_BATCH_MAX`] por mensagem).
    EntitiesSpawned(Vec<EntityInfo>),
    /// Entidades que saíram da área de interesse (ou sumiram do mundo).
    EntitiesDespawned(Vec<EntityId>),
    /// Inventário completo, depois de qualquer mudança.
    Inventory(Inventory),
    /// Itens/ouro recebidos (saque, compra...), para a notificação.
    ItemsReceived {
        items: Vec<ItemStack>,
        gold: u64,
        reason: String,
    },
    /// Resposta a [`ClientMessage::Interact`].
    Dialogue(Dialogue),
    PurchaseCompleted {
        item: String,
        quantity: u32,
        total_price: u64,
    },
    PurchaseRejected {
        reason: String,
    },
    /// Hora do dia e clima (no `Welcome`, a cada minuto e quando o clima muda).
    WorldTime(WorldTime),
    // --- v4 ---
    /// Últimas mensagens do chat global, da mais antiga para a mais nova. Vem uma vez, logo depois
    /// do `Welcome` (só se houver alguma); as seguintes chegam como [`ServerMessage::Chat`].
    ChatHistory(Vec<ChatEntry>),
    // --- v6 ---
    /// Objetos do mapa do servidor que entraram na área de interesse (até
    /// [`crate::world_map::MAP_OBJECT_BATCH_MAX`] por mensagem).
    MapObjectsSpawned(Vec<MapObjectInfo>),
    /// Objetos do mapa que saíram da área de interesse ou foram tirados do mapa.
    MapObjectsDespawned(Vec<MapObjectId>),
    /// Estado de um objeto visível mudou (porta abriu, baú saqueado ou renascido).
    MapObjectChanged {
        object: MapObjectId,
        state: MapObjectState,
    },
    /// Regras sobre o que é nativo do jogo (lista completa; substitui a anterior). Vem logo
    /// depois do `Welcome` e quando o dono publica o mapa.
    NativeRules(Vec<NativeRule>),
    /// Pontos de viagem rápida do servidor para este jogador (lista completa).
    Waypoints(Vec<WaypointInfo>),
    /// O servidor mudou o jogador de lugar (teleporte do mapa, viagem rápida, ordem do admin).
    Teleported {
        position: Vec3,
        yaw: f32,
        reason: String,
    },
    /// O jogador entrou numa zona (`Some`) ou saiu de todas (`None`).
    ZoneChanged(Option<ZoneInfo>),
    /// O editor do mapa pede os objetos nativos em volta do jogador (raio em cm), para usar o
    /// mapa do jogo como base. Resposta: [`ClientMessage::MapExport`].
    MapExportRequest {
        request: u32,
        radius: f32,
    },
}

/// Máximo de mensagens em [`ServerMessage::ChatHistory`] (cabe com folga num quadro de controle).
pub const CHAT_HISTORY_MAX: usize = 100;

/// Uma mensagem antiga do chat. Traz o apelido, e não o id: quem falou pode já ter saído.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub nickname: String,
    pub text: String,
    /// Quando o servidor recebeu (segundos UNIX).
    pub sent_at: u64,
}

/// Máximo de entidades por [`ServerMessage::EntitiesSpawned`] / `EntitiesDespawned`.
pub const ENTITY_BATCH_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// Deve ser igual a [`crate::PROTOCOL_VERSION`]. **Precisa continuar sendo o primeiro
    /// campo** para o servidor conseguir responder `VersionMismatch` a clientes antigos.
    pub protocol_version: u16,
    /// Versão do mod (`CARGO_PKG_VERSION`), apenas para diagnóstico.
    pub client_version: String,
    /// Token entregue pelo portal de contas no login ([`crate::accounts::LoginGrant::session_token`]).
    /// Nome, casa, visual e posição vêm da conta associada ao token, nunca do cliente.
    pub session_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub player_id: PlayerId,
    /// Apelido da conta (definido no cadastro).
    pub nickname: String,
    pub server_name: String,
    pub motd: String,
    /// Frequência (Hz) com que o servidor envia [`ServerDatagram::Snapshot`].
    pub tick_rate: u16,
    /// Jogadores já conectados (sem incluir o próprio cliente).
    pub players: Vec<PlayerInfo>,
    /// Personagem do jogador, como está no banco do servidor. O mod aplica isto na engine.
    pub character: Character,
    /// Regras do servidor (PvP etc.).
    pub rules: crate::ServerRules,
    // --- v3 ---
    /// Vida ao entrar.
    pub vitals: Vitals,
    pub level: u32,
    pub experience: u64,
    pub inventory: Inventory,
    /// Feitiços do servidor (o mod relata lançamentos pelo `effect`).
    pub spells: Vec<SpellInfo>,
    pub world_time: WorldTime,
    /// Catálogo de itens do servidor (id → nome exibido).
    pub items: Vec<crate::gameplay::ItemInfo>,
    // --- v5 ---
    /// Travas do jogo (menus, feitiços, viagens) que o servidor libera para todos. No modo
    /// história elas só abrem com as missões. Ver [`crate::validate::game_unlock`].
    pub game_unlocks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    VersionMismatch {
        server: u16,
        client: u16,
    },
    ServerFull {
        max_players: u16,
    },
    /// Token ausente, expirado ou desconhecido: faça login de novo no launcher.
    InvalidSession,
    Banned,
    /// A conta ainda não criou personagem (faça isso no launcher).
    NoCharacter,
    /// O cliente não seguiu o protocolo (ex.: primeira mensagem inesperada).
    ProtocolViolation(String),
}

impl std::fmt::Display for RejectReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VersionMismatch { server, client } => write!(
                f,
                "versão de protocolo incompatível (servidor {server}, cliente {client})"
            ),
            Self::ServerFull { max_players } => write!(f, "servidor cheio ({max_players} vagas)"),
            Self::InvalidSession => {
                f.write_str("sessão inválida ou expirada — entre novamente pelo launcher")
            }
            Self::Banned => f.write_str("você está banido deste servidor"),
            Self::NoCharacter => f.write_str("crie seu personagem no launcher antes de jogar"),
            Self::ProtocolViolation(why) => write!(f, "violação de protocolo: {why}"),
        }
    }
}

/// Informações públicas de um servidor, exibidas na lista do launcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerStatus {
    pub protocol_version: u16,
    pub server_name: String,
    pub motd: String,
    pub players_online: u16,
    pub max_players: u16,
    /// Porta UDP (QUIC) do jogo. O portal de contas fica em outra porta TCP.
    pub game_port: u16,
    /// Se o servidor aceita novos cadastros.
    pub registration_open: bool,
    /// Se o cadastro exige código de convite.
    pub invite_required: bool,
    /// Regras do servidor (PvP etc.), exibidas no launcher.
    pub rules: crate::ServerRules,
}

/// Informações públicas de um jogador conectado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub player_id: PlayerId,
    pub nickname: String,
    pub appearance: Appearance,
    /// Visual completo (vindo do banco) para o boneco remoto.
    pub look: Option<CharacterLook>,
}

/// Casa e tipo de corpo, escolhidos na criação do personagem (no launcher).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub house: House,
    pub gender: Gender,
}

/// Casa de Hogwarts. Espelha o conceito do jogo, mas é um tipo próprio do protocolo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum House {
    #[default]
    Unknown,
    Gryffindor,
    Hufflepuff,
    Ravenclaw,
    Slytherin,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gender {
    #[default]
    Unknown,
    Male,
    Female,
}

// ---------------------------------------------------------------------------
// Canal de estado (datagramas, não confiável)
// ---------------------------------------------------------------------------

/// Cliente → servidor, via datagrama QUIC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientDatagram {
    State(PlayerState),
}

/// Servidor → cliente, via datagrama QUIC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerDatagram {
    Snapshot(Snapshot),
    /// v3: estados das criaturas/NPCs próximos.
    Entities(EntitySnapshot),
}

/// Estado instantâneo do personagem local, lido da memória do jogo pelo mod.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    /// Número de sequência crescente do cliente. Datagramas fora de ordem (seq menor
    /// ou igual ao último aceito) são descartados.
    pub seq: u32,
    pub position: Vec3,
    pub rotation: Rot3,
    pub velocity: Vec3,
    pub movement: MovementMode,
    /// Bits de estado (ver [`state_flags`]).
    pub flags: u16,
}

/// Bits de [`PlayerState::flags`].
pub mod state_flags {
    pub const IN_COMBAT: u16 = 1 << 0;
    pub const WAND_OUT: u16 = 1 << 1;
    pub const ON_MOUNT: u16 = 1 << 2;
    pub const FLYING: u16 = 1 << 3;
    pub const SWIMMING: u16 = 1 << 4;
    pub const CROUCHING: u16 = 1 << 5;
}

/// Modo de locomoção simplificado (o jogo tem estados mais finos em `EEdgeState`,
/// `EMovementMode` etc.; o mod traduz para este conjunto).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MovementMode {
    #[default]
    Idle,
    Walk,
    Jog,
    Sprint,
    Jump,
    Fall,
    Swim,
    Fly,
    Mounted,
}

/// Snapshot do mundo enviado pelo servidor a cada tick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Tick do servidor (monotônico).
    pub tick: u64,
    /// Estados dos **outros** jogadores (o destinatário não recebe o próprio estado).
    pub players: Vec<PlayerSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub player_id: PlayerId,
    pub state: PlayerState,
}
