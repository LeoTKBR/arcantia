//! Servidor dedicado do HLMP. **É a única fonte de verdade**: contas, personagens, posições e
//! regras ficam aqui; o cliente só exibe e executa.
//!
//! Estrutura:
//! - [`config`]: `ServerConfig` lido de TOML (inclui a política de saves);
//! - [`content`]: criaturas, NPCs, spawns, itens e feitiços definidos em arquivos (`content/`);
//! - [`db`]: banco (MySQL gerenciado ou externo; memória para testes), um arquivo por domínio;
//! - [`security`]: senhas (Argon2id), tokens, limite de tentativas, cifra em repouso;
//! - [`net`]: portal de contas TCP+TLS, sessões QUIC do jogo e UPnP;
//! - [`world`]: estado autoritativo do jogo (ator único, sem locks): combate, criaturas, lojas,
//!   relógio e quando salvar;
//! - [`admin`]: moderação pelo painel (banir/desbanir, convites, avisos);
//! - [`host`]: sobe/derruba tudo na ordem certa (conteúdo, TLS, MySQL, servidor, UPnP).
//!
//! O binário (`main.rs`) cuida de CLI, logs, MySQL e UPnP e chama [`start`]. Testes de
//! integração sobem o servidor em `127.0.0.1:0` com [`Store::memory`].

pub mod admin;
pub mod config;
pub mod content;
pub mod db;
pub mod host;
pub mod net;
pub mod security;
#[doc(hidden)]
pub mod testkit;
pub mod world;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hlmp_net::ServerIdentity;
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub use config::ServerConfig;
pub use db::Store;
pub use net::accounts::{LOCK_SECS, MAX_FAILED_LOGINS};
pub use security::crypto::DataKey;

use crate::security::auth::RateLimiter;
use crate::world::{PersistCmd, WorldHandle};

/// Retenção da auditoria de login.
pub const AUDIT_RETENTION_SECS: u64 = 90 * 24 * 60 * 60;
/// Frequência da limpeza do banco (sessões vencidas, auditoria antiga).
const MAINTENANCE_PERIOD: Duration = Duration::from_secs(60 * 60);
/// Tentativas de cadastro/login por IP por minuto.
const ATTEMPTS_PER_MINUTE: usize = 10;

/// Segundos desde UNIX_EPOCH.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Dependências compartilhadas por portal de contas e sessões.
#[derive(Debug)]
pub(crate) struct Shared {
    pub config: ServerConfig,
    pub store: Store,
    pub keys: DataKey,
    pub world: WorldHandle,
    pub hash_permits: Semaphore,
    /// Proteção contra força bruta (não é estado de jogo; seção crítica sem `await`).
    pub limiter: Mutex<RateLimiter>,
}

/// Servidor em execução.
#[derive(Debug)]
pub struct ServerHandle {
    /// Endereço UDP do jogo (QUIC).
    pub local_addr: SocketAddr,
    /// Endereço TCP do portal de contas.
    pub accounts_addr: SocketAddr,
    pub fingerprint: String,
    world: WorldHandle,
    shutdown: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    persist_task: JoinHandle<()>,
}

impl ServerHandle {
    /// Status público (o mesmo que o portal de contas responde).
    pub async fn status(&self) -> Option<hlmp_protocol::ServerStatus> {
        self.world.status().await.ok()
    }

    /// Jogadores online.
    pub async fn players(&self) -> Vec<world::OnlinePlayer> {
        self.world.players().await.unwrap_or_default()
    }

    /// Salva todos os jogadores online agora; retorna quantos.
    pub async fn save_now(&self) -> usize {
        self.world.save_now().await.unwrap_or(0)
    }

    /// Registra que `killer` derrotou `victim` (aplica `[gameplay] pvp_mode`). O combate do
    /// servidor já chama isto sozinho quando a vida da vítima chega a zero; aqui fica para o
    /// painel/administração.
    pub async fn player_killed(
        &self,
        killer: hlmp_protocol::PlayerId,
        victim: hlmp_protocol::PlayerId,
    ) {
        let _ = self
            .world
            .send(world::WorldCmd::PlayerKilled { killer, victim })
            .await;
    }

    /// Envia um aviso a todos os jogadores online.
    pub async fn notice(&self, text: &str) {
        let _ = self
            .world
            .send(world::WorldCmd::Notice {
                text: text.to_owned(),
            })
            .await;
    }

    /// Métricas locais do mundo (para o painel).
    pub async fn metrics(&self) -> world::WorldMetrics {
        let (reply, rx) = tokio::sync::oneshot::channel();
        if self
            .world
            .send(world::WorldCmd::Metrics { reply })
            .await
            .is_err()
        {
            return world::WorldMetrics::default();
        }
        rx.await.unwrap_or_default()
    }

    /// Expulsa um jogador (a conta pode entrar de novo).
    pub async fn kick(&self, player_id: hlmp_protocol::PlayerId, reason: &str) {
        let _ = self
            .world
            .send(world::WorldCmd::Kick {
                player_id,
                reason: reason.to_owned(),
            })
            .await;
    }

    /// Avisa os jogadores, salva as posições, fecha os endpoints e espera a persistência.
    pub async fn shutdown(self) {
        let _ = self.shutdown.send(true);
        for task in self.tasks {
            let _ = task.await;
        }
        // O mundo grava as posições ao encerrar; o canal fecha quando ele termina.
        if tokio::time::timeout(Duration::from_secs(15), self.persist_task)
            .await
            .is_err()
        {
            warn!("persistência não terminou em 15 s");
        }
    }
}

/// Sobe o servidor e retorna imediatamente (os loops rodam em background). `content` são as
/// criaturas, NPCs, spawns, itens e feitiços já validados (`ContentPack::load`).
pub async fn start(
    config: ServerConfig,
    content: content::ContentPack,
    identity: ServerIdentity,
    store: Store,
    keys: DataKey,
) -> anyhow::Result<ServerHandle> {
    config.validate()?;
    let endpoint = hlmp_net::endpoint::server(config.bind, &identity)?;
    let local_addr = endpoint.local_addr()?;
    let accounts_bind = SocketAddr::new(
        config.bind.ip(),
        config.accounts_port_for(local_addr.port()),
    );
    let accounts_listener = tokio::net::TcpListener::bind(accounts_bind)
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "não foi possível abrir o portal de contas (TCP) em {accounts_bind}: {e}"
            )
        })?;
    let accounts_addr = accounts_listener.local_addr()?;
    let acceptor = hlmp_net::accounts::acceptor(&identity)?;
    let fingerprint = identity.fingerprint();

    let closed = store.close_dangling_play_sessions(now_unix()).await?;
    if closed > 0 {
        info!(
            closed,
            "sessões de jogo abertas de uma execução anterior foram fechadas"
        );
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let (persist_tx, persist_rx) = mpsc::channel(4096);
    let persist_task = tokio::spawn(persist_loop(store.clone(), persist_rx));
    let world = world::spawn(
        config.clone(),
        content,
        local_addr.port(),
        persist_tx,
        shutdown_rx.clone(),
    );

    let shared = Arc::new(Shared {
        config,
        store: store.clone(),
        keys,
        world,
        hash_permits: Semaphore::new(net::accounts::HASH_CONCURRENCY),
        limiter: Mutex::new(RateLimiter::new(
            ATTEMPTS_PER_MINUTE,
            Duration::from_secs(60),
        )),
    });

    let quic_task = {
        let shared = shared.clone();
        let mut shutdown_rx = shutdown_rx.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    incoming = endpoint.accept() => match incoming {
                        Some(incoming) => {
                            tokio::spawn(net::session::run(incoming, shared.clone()));
                        }
                        None => break,
                    },
                    _ = shutdown_rx.changed() => break,
                }
            }
            // Dá um instante para as mensagens de "servidor encerrando" saírem.
            tokio::time::sleep(Duration::from_millis(200)).await;
            endpoint.close(0u32.into(), b"server shutdown");
            endpoint.wait_idle().await;
        })
    };
    let accounts_task = tokio::spawn(net::accounts::run(
        accounts_listener,
        acceptor,
        shared.clone(),
        shutdown_rx.clone(),
    ));
    let save_retention = world::persistence::SavePolicy::new(shared.config.persistence.clone())
        .history_retention_secs();
    let maintenance_task = tokio::spawn(maintenance_loop(store, save_retention, shutdown_rx));

    Ok(ServerHandle {
        local_addr,
        accounts_addr,
        fingerprint,
        world: shared.world.clone(),
        shutdown: shutdown_tx,
        tasks: vec![quic_task, accounts_task, maintenance_task],
        persist_task,
    })
}

/// Grava o que o mundo pede, até o canal fechar (mundo encerrado).
async fn persist_loop(store: Store, mut rx: mpsc::Receiver<PersistCmd>) {
    while let Some(cmd) = rx.recv().await {
        match cmd {
            PersistCmd::SaveTransform {
                account_id,
                transform,
                reason,
            } => {
                if let Err(e) = store
                    .save_transform(account_id, transform, reason, now_unix())
                    .await
                {
                    warn!(
                        account_id,
                        reason = reason.as_str(),
                        "falha ao salvar posição: {e}"
                    );
                }
            }
            PersistCmd::PvpKill {
                killer,
                killer_progress,
                victim,
                mode,
                xp,
            } => {
                if let Err(e) = store
                    .record_pvp_kill(killer, killer_progress, victim, mode, xp, now_unix())
                    .await
                {
                    warn!(killer, victim, "falha ao registrar abate: {e}");
                }
            }
            PersistCmd::SaveProgress {
                account_id,
                progress,
            } => {
                if let Err(e) = store.save_progress(account_id, progress, now_unix()).await {
                    warn!(account_id, "falha ao salvar progresso: {e}");
                }
            }
            PersistCmd::SaveInventory {
                account_id,
                inventory,
            } => {
                if let Err(e) = store
                    .save_inventory(account_id, &inventory, now_unix())
                    .await
                {
                    warn!(account_id, "falha ao salvar inventário: {e}");
                }
            }
        }
    }
}

/// Limpeza periódica: sessões vencidas, auditoria antiga e histórico de saves antigo.
async fn maintenance_loop(store: Store, save_retention: u64, mut shutdown: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(MAINTENANCE_PERIOD);
    loop {
        tokio::select! {
            _ = interval.tick() => {
                let now = now_unix();
                match store.purge(now, AUDIT_RETENTION_SECS).await {
                    Ok((0, 0)) => {}
                    Ok((sessions, audit)) => info!(sessions, audit, "limpeza do banco concluída"),
                    Err(e) => warn!("limpeza do banco falhou: {e}"),
                }
                match store.purge_save_log(now, save_retention).await {
                    Ok(0) => {}
                    Ok(saves) => info!(saves, "histórico de saves antigo removido"),
                    Err(e) => warn!("limpeza do histórico de saves falhou: {e}"),
                }
            }
            _ = shutdown.changed() => break,
        }
    }
}
