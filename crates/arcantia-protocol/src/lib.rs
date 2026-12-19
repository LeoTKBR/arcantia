//! Protocolo de rede do ARCANTIA (Hogwarts Legacy Multiplayer).
//!
//! Este crate é **puro**: não faz IO, não depende de tokio nem do jogo. Ele define:
//!
//! - [`messages`]: o que trafega na conexão de jogo (QUIC/UDP);
//! - [`portal de contas`]: cadastro, login, criação de personagem e status (TCP+TLS);
//! - [`address`]: endereço do servidor (`host:porta`), como é divulgado e digitado;
//! - [`character`]: personagem (o servidor é a fonte de verdade);
//! - [`gameplay`]: combate, feitiços, criaturas/NPCs, inventário, lojas, hora e clima (v3);
//! - [`codec`]: serialização (postcard) e enquadramento por tamanho;
//! - [`validate`]: regras compartilhadas (usuário, senha, chat), usadas pelo servidor e pelo launcher;
//! - [`handoff`]: os arquivos trocados entre o launcher e o mod dentro do jogo;
//! - [`world_map`]: mapa do servidor (objetos, regras sobre o nativo, viagem rápida, zonas) (v6).
//!
//! Regra: qualquer mudança incompatível no formato das mensagens **exige** incrementar
//! [`PROTOCOL_VERSION`] e atualizar `docs/protocol.md`.

pub mod accounts;
pub mod address;
pub mod character;
pub mod codec;
pub mod gameplay;
pub mod handoff;
pub mod math;
pub mod messages;
pub mod rules;
pub mod validate;
pub mod world_map;

pub use address::{HostPort, ServerAddress};
pub use character::{AvatarPreset, AvatarSlot, Character, CharacterLook, SavedTransform};
pub use codec::{CodecError, MAX_FRAME_SIZE};
pub use gameplay::{
    Actor, DamageEvent, Dialogue, Disposition, EntityAction, EntityId, EntityInfo, EntityKind,
    EntitySnapshot, EntityState, Inventory, ItemInfo, ItemStack, ShopOffer, SpellInfo, SpellKind,
    Target, Vitals, Weather, WorldTime,
};
pub use math::{Rot3, Vec3};
pub use messages::*;
pub use rules::{PvpMode, ServerRules};
pub use world_map::{
    DoorState, MapObjectId, MapObjectInfo, MapObjectKind, MapObjectState, NativeObject, NativeRule,
    NativeRuleAction, Transform, WaypointInfo, ZoneInfo,
};

/// Versão do protocolo. Cliente e servidor precisam ter exatamente o mesmo valor.
///
/// Histórico: 1 = apelido livre no `Hello`; 2 = contas (portal de contas TCP + token de sessão);
/// 3 = combate, feitiços, criaturas/NPCs, inventário, lojas, hora e clima; 4 = histórico do chat,
/// rates e limite de nível do PvP nas regras, experiência por evento em 64 bits;
/// 5 = o corpo escolhido no criador do jogo vai junto com o visual; travas do jogo liberadas pelo
/// servidor no `Welcome`; 6 = mapa do servidor (objetos, portas, baús, teleportes, viagem rápida,
/// zonas, regras sobre o que é nativo do jogo e importação do mapa do jogo).
pub const PROTOCOL_VERSION: u16 = 6;

/// Identificador ALPN negociado no handshake QUIC/TLS.
pub const ALPN: &[u8] = b"arcantia/1";

/// Identificador ALPN do portal de contas (TCP+TLS).
pub const ACCOUNTS_ALPN: &[u8] = b"arcantia-accounts/1";

/// Nome de servidor (SNI) usado no TLS. O certificado é autoassinado e validado por
/// impressão digital (fingerprint), então o nome é fixo.
pub const TLS_SERVER_NAME: &str = "arcantia.server";

/// Porta UDP padrão do servidor de jogo (QUIC). O portal de contas usa [`portal de contas::DEFAULT_ACCOUNTS_PORT`] (TCP).
pub const DEFAULT_PORT: u16 = 7777;

/// Identificador de jogador atribuído pelo servidor durante a sessão.
pub type PlayerId = u32;
