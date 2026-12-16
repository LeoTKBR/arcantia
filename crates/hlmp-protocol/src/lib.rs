//! Protocolo de rede do HLMP (Hogwarts Legacy Multiplayer).
//!
//! Este crate é **puro**: não faz IO, não depende de tokio nem do jogo. Ele define:
//!
//! - [`messages`]: tudo o que trafega entre cliente e servidor;
//! - [`codec`]: serialização (postcard) e enquadramento por tamanho;
//! - [`validate`]: regras compartilhadas (apelido, chat), usadas pelo servidor e pelo launcher;
//! - [`handoff`]: o arquivo que o launcher entrega ao mod dentro do jogo.
//!
//! Regra: qualquer mudança incompatível no formato das mensagens **exige** incrementar
//! [`PROTOCOL_VERSION`] e atualizar `docs/protocol.md`.

pub mod codec;
pub mod handoff;
pub mod math;
pub mod messages;
pub mod validate;

pub use codec::{CodecError, MAX_FRAME_SIZE};
pub use math::{Rot3, Vec3};
pub use messages::*;

/// Versão do protocolo. Cliente e servidor precisam ter exatamente o mesmo valor.
pub const PROTOCOL_VERSION: u16 = 1;

/// Identificador ALPN negociado no handshake QUIC/TLS.
pub const ALPN: &[u8] = b"hlmp/1";

/// Nome de servidor (SNI) usado no TLS. O certificado é autoassinado e validado por
/// impressão digital (fingerprint), então o nome é fixo.
pub const TLS_SERVER_NAME: &str = "hlmp.server";

/// Porta UDP padrão do servidor.
pub const DEFAULT_PORT: u16 = 7777;

/// Identificador de jogador atribuído pelo servidor durante a sessão.
pub type PlayerId = u32;
