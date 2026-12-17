//! Segurança: senhas e tokens ([`auth`]) e cifra de dados em repouso ([`crypto`]).
//!
//! Troca de chaves pós-quântica (X25519MLKEM768) fica no transporte (`hlmp-net::tls`).

pub mod auth;
pub mod crypto;
