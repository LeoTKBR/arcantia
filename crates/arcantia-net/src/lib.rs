//! Transporte de rede do ARCANTIA sobre QUIC.
//!
//! - [`tls`]: certificado autoassinado do servidor e verificação por fingerprint SHA-256;
//! - [`endpoint`]: criação de endpoints QUIC de servidor e cliente;
//! - [`control`]: stream de controle confiável com frames `postcard`;
//! - [`client`]: API de alto nível usada pelo mod e pelo launcher;
//! - [`portal de contas`]: cadastro/login/status sobre TCP+TLS (o que não precisa ser rápido).
//!
//! Por que QUIC: um único socket UDP oferece streams confiáveis (controle) **e** datagramas
//! não confiáveis (estado de movimento), com criptografia TLS 1.3. Ver `docs/adr/0002`.

pub mod accounts;
pub mod client;
pub mod control;
pub mod endpoint;
mod race;
pub mod tls;

pub use client::{ClientSession, query_status};
pub use control::{ControlRecv, ControlSend, ControlStream};
pub use tls::{CertVerification, FingerprintMismatch, ServerIdentity};

use arcantia_protocol::CodecError;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("erro de codec: {0}")]
    Codec(#[from] CodecError),
    #[error("falha ao conectar: {0}")]
    Connect(#[from] quinn::ConnectError),
    #[error("conexão perdida: {0}")]
    Connection(#[from] quinn::ConnectionError),
    #[error("erro de escrita no stream: {0}")]
    Write(#[from] quinn::WriteError),
    #[error("erro de leitura no stream: {0}")]
    Read(#[from] quinn::ReadExactError),
    #[error("stream encerrado")]
    StreamClosed,
    #[error("falha ao enviar datagrama: {0}")]
    Datagram(#[from] quinn::SendDatagramError),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[error("{0}")]
    FingerprintMismatch(FingerprintMismatch),
    #[error("certificado: {0}")]
    Certificate(String),
    #[error("endereço inválido ou não resolvido: {0}")]
    Address(String),
    #[error("servidor recusou a conexão: {0}")]
    Rejected(arcantia_protocol::RejectReason),
    #[error("resposta inesperada do servidor: {0}")]
    UnexpectedMessage(String),
    #[error("tempo esgotado")]
    Timeout,
    #[error("IO: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T, E = NetError> = std::result::Result<T, E>;
