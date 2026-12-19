//! Arquivos trocados entre o launcher e o mod (em `%LOCALAPPDATA%\arcantia\data`):
//! - [`config`]: configuração local do mod (`mod.toml`);
//! - [`ticket`]: sessão entregue pelo launcher (token de sessão, nunca a senha; o arquivo é
//!   apagado assim que o mod se conecta);
//! - [`status`]: andamento publicado para o launcher (`mod-status.json`).
//!
//! Formatos definidos em `arcantia_protocol::handoff`. Sem `unsafe` e sem Windows.

pub mod config;
pub mod status;
pub mod ticket;
