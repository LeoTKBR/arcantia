//! Servidor dedicado do HLMP.
//!
//! Estrutura:
//! - [`config`]: `ServerConfig` lido de TOML;
//! - `world`: estado autoritativo (ator único, sem locks);
//! - `session`: uma task por conexão (handshake, leitura, escrita).
//!
//! O binário (`main.rs`) só faz CLI/logs e chama [`start`]. Testes de integração em `tests/`
//! sobem o servidor em `127.0.0.1:0` com [`start`] e conectam clientes reais via `hlmp-net`.

pub mod config;
mod session;
mod world;

use std::net::SocketAddr;

use hlmp_net::ServerIdentity;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::info;

pub use config::ServerConfig;

/// Servidor em execução.
#[derive(Debug)]
pub struct ServerHandle {
    pub local_addr: SocketAddr,
    pub fingerprint: String,
    shutdown: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl ServerHandle {
    /// Avisa os jogadores, encerra o mundo e fecha o endpoint.
    pub async fn shutdown(self) {
        let _ = self.shutdown.send(true);
        let _ = self.task.await;
    }
}

/// Sobe o servidor e retorna imediatamente (o loop de aceitação roda em background).
pub async fn start(config: ServerConfig, identity: ServerIdentity) -> anyhow::Result<ServerHandle> {
    config.validate()?;
    let endpoint = hlmp_net::endpoint::server(config.bind, &identity)?;
    let local_addr = endpoint.local_addr()?;
    let fingerprint = identity.fingerprint();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let world = world::spawn(config, shutdown_rx.clone());

    let mut shutdown_rx = shutdown_rx;
    let task = tokio::spawn(async move {
        loop {
            tokio::select! {
                incoming = endpoint.accept() => match incoming {
                    Some(incoming) => {
                        tokio::spawn(session::run(incoming, world.clone()));
                    }
                    None => break,
                },
                _ = shutdown_rx.changed() => break,
            }
        }
        // Dá um instante para as mensagens de "servidor encerrando" saírem.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        endpoint.close(0u32.into(), b"server shutdown");
        endpoint.wait_idle().await;
        info!("servidor encerrado");
    });

    Ok(ServerHandle {
        local_addr,
        fingerprint,
        shutdown: shutdown_tx,
        task,
    })
}
