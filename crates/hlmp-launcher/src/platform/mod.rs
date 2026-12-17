//! Integração com o Windows: localizar o jogo, iniciá-lo pela loja, injetar o mod e ler o
//! status que o mod publica. Nada de interface aqui: a `ui` só chama estas funções.

pub mod game;
pub mod launch;
