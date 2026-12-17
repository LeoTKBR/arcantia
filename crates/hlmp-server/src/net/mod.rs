//! Rede do servidor: tudo que fala com o mundo externo.
//!
//! - [`portal de contas`]: TCP + TLS (status, cadastro, login, criação de personagem);
//! - [`session`]: uma task por conexão QUIC/UDP do jogo;
//! - [`upnp`]: abertura automática de portas no roteador.

pub(crate) mod accounts;
pub(crate) mod session;
pub mod upnp;
