//! Rede do servidor: tudo que fala com o mundo externo.
//!
//! - [`portal de contas`]: TCP + TLS (status, cadastro, login, criação de personagem);
//! - [`session`]: uma task por conexão QUIC/UDP do jogo;
//! - [`reach`]: como os jogadores chegam aqui (portas no roteador, IP público, teste do endereço).

pub(crate) mod accounts;
pub mod reach;
pub(crate) mod session;
