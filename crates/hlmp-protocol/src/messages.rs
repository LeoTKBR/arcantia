//! Mensagens trocadas entre cliente (mod no jogo / launcher) e servidor.
//!
//! Há dois canais lógicos sobre uma única conexão QUIC:
//!
//! | Canal | Transporte QUIC | Tipos | Uso |
//! |---|---|---|---|
//! | Controle | stream bidirecional, confiável e ordenado | [`ClientMessage`] / [`ServerMessage`] | handshake, entrar/sair, chat, eventos |
//! | Estado | datagramas, não confiáveis | [`ClientDatagram`] / [`ServerDatagram`] | posição/rotação/animação a cada tick |
//!
//! **Atenção (postcard):** variantes de enum são codificadas pelo índice. Reordenar,
//! remover ou mudar campos é uma mudança incompatível: incremente
//! [`crate::PROTOCOL_VERSION`]. Novas variantes vão sempre **no final**.

use serde::{Deserialize, Serialize};

use crate::PlayerId;
use crate::math::{Rot3, Vec3};

// ---------------------------------------------------------------------------
// Canal de controle (confiável)
// ---------------------------------------------------------------------------

/// Cliente → servidor, no stream de controle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Primeira mensagem de uma sessão de jogo.
    Hello(Hello),
    /// Primeira (e única) mensagem de uma consulta de status (lista de servidores do launcher).
    StatusRequest,
    /// Mensagem de chat para todos os jogadores.
    Chat { text: String },
    /// Saída voluntária. O servidor encerra a conexão em seguida.
    Leave,
    /// Mudança de aparência/casa enviada após entrar.
    UpdateAppearance(Appearance),
}

/// Servidor → cliente, no stream de controle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Resposta positiva ao [`Hello`].
    Welcome(Welcome),
    /// Resposta negativa ao [`Hello`]. A conexão é fechada em seguida.
    Rejected(RejectReason),
    /// Resposta ao [`ClientMessage::StatusRequest`].
    Status(ServerStatus),
    PlayerJoined(PlayerInfo),
    PlayerLeft {
        player_id: PlayerId,
    },
    PlayerUpdated(PlayerInfo),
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// Deve ser igual a [`crate::PROTOCOL_VERSION`].
    pub protocol_version: u16,
    /// Versão do mod (`CARGO_PKG_VERSION`), apenas para diagnóstico.
    pub client_version: String,
    pub nickname: String,
    pub appearance: Appearance,
    /// Senha do servidor, se configurada.
    pub password: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub player_id: PlayerId,
    pub server_name: String,
    pub motd: String,
    /// Frequência (Hz) com que o servidor envia [`ServerDatagram::Snapshot`].
    pub tick_rate: u16,
    /// Jogadores já conectados (sem incluir o próprio cliente).
    pub players: Vec<PlayerInfo>,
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
    InvalidNickname(String),
    NicknameTaken,
    WrongPassword,
    Banned,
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
            Self::InvalidNickname(why) => write!(f, "apelido inválido: {why}"),
            Self::NicknameTaken => f.write_str("apelido já está em uso"),
            Self::WrongPassword => f.write_str("senha incorreta"),
            Self::Banned => f.write_str("você está banido deste servidor"),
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
    pub password_required: bool,
}

/// Informações públicas de um jogador conectado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub player_id: PlayerId,
    pub nickname: String,
    pub appearance: Appearance,
}

/// Aparência mínima para o "boneco" (puppet) remoto. Será expandida conforme o mod
/// conseguir ler/aplicar a customização do `UCustomizableCharacterComponent`.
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
