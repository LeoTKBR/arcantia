//! Integração com o Windows: localizar o jogo, iniciá-lo pela loja, injetar o mod, ler o
//! status que o mod publica e registrar tudo em arquivo. Nada de interface aqui: a `ui` e a
//! `cli` só chamam estas funções.

pub mod game;
pub mod launch;
pub mod logging;
pub mod process;
