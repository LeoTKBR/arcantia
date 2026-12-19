//! Servidor dedicado do ARCANTIA. **É a única fonte de verdade**: contas, personagens, posições e
//! regras ficam aqui; o cliente só exibe e executa.
//!
//! Estrutura:
//! - [`config`]: `ServerConfig` lido de TOML (inclui a política de saves);
//! - [`content`]: criaturas, NPCs, spawns, itens e feitiços definidos em arquivos (`content/`);
//! - [`db`]: banco (MySQL gerenciado ou externo; memória para testes), um arquivo por domínio;
//! - [`security`]: senhas (Argon2id), tokens, limite de tentativas, cifra em repouso;
//! - [`net`]: portal de contas TCP+TLS, sessões QUIC do jogo e abertura de portas no roteador;
//! - [`world`]: estado autoritativo do jogo (ator único, sem locks): combate, criaturas, lojas,
//!   relógio e quando salvar;
//! - [`mods`]: scripts do dono do servidor, cada um isolado, numa thread própria;
//! - [`admin`]: moderação pelo painel (banir/desbanir, convites, avisos);
//! - [`host`]: sobe/derruba tudo na ordem certa (conteúdo, TLS, MySQL, servidor, rede).
//!
//! O binário (`main.rs`) cuida de CLI e logs e chama [`host::Host::start`]. Testes de
//! integração sobem o servidor em `127.0.0.1:0` com [`Store::memory`].

pub mod admin;
pub mod config;
pub mod content;
pub mod db;
pub mod host;
pub mod map;
pub mod mods;
pub mod net;
pub mod security;
#[doc(hidden)]
pub mod testkit;
pub mod world;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use arcantia_net::ServerIdentity;
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub use config::ServerConfig;
pub use db::Store;
pub use net::accounts::{LOCK_SECS, MAX_FAILED_LOGINS};
pub use security::crypto::DataKey;

use crate::db::StoreResult;
use crate::net::reach::{OutsideContact, Ports};
use crate::security::auth::RateLimiter;
use crate::world::chat::ChatRecord;
use crate::world::mods::{ModSink, ModSinkControl};
use crate::world::{PersistCmd, WorldHandle, WorldIo};

/// Retenção da auditoria de login.
pub const AUDIT_RETENTION_SECS: u64 = 90 * 24 * 60 * 60;
/// Frequência da limpeza do banco (sessões vencidas, auditoria antiga).
const MAINTENANCE_PERIOD: Duration = Duration::from_secs(60 * 60);
/// Fila de mensagens do chat à espera de gravação e quantas vão por transação.
const CHAT_QUEUE: usize = 4096;
const CHAT_BATCH: usize = 128;
/// Esperas entre tentativas quando o banco não responde. O chat insiste por minutos (a fila dele é
/// só dele); os saves, por poucos segundos (há outros esperando, e XP e itens voltam no próximo
/// save).
const CHAT_RETRY_SECS: &[u64] = &[1, 2, 5, 10, 30, 30, 60, 60, 60, 60];
const PERSIST_RETRY_SECS: &[u64] = &[1, 2, 4];
/// Prazo para esvaziar as filas ao desligar (com o servidor cheio são milhares de gravações).
const SHUTDOWN_WRITE_TIMEOUT: Duration = Duration::from_secs(60);
/// Gravações que cabem na fila, no mínimo (no desligamento são até 3 por jogador de uma vez).
const PERSIST_QUEUE_MIN: usize = 4096;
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
    pub contact: Arc<OutsideContact>,
}

/// Servidor em execução.
#[derive(Debug)]
pub struct ServerHandle {
    /// Endereço UDP do jogo (QUIC).
    pub local_addr: SocketAddr,
    /// Endereço TCP do portal de contas.
    pub accounts_addr: SocketAddr,
    /// Portas para quem vem de fora (ver [`Ports::accounts`]).
    pub ports: Ports,
    /// Também atende em IPv6.
    pub ipv6: bool,
    /// Última entrada de alguém da internet.
    pub contact: Arc<OutsideContact>,
    pub fingerprint: String,
    world: WorldHandle,
    shutdown: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    /// Gravação dos saves e do chat: terminam quando o mundo fecha os canais.
    persist_task: JoinHandle<()>,
    chat_task: JoinHandle<()>,
    /// `None` = mods desligados.
    mods: Option<mods::ModsHandle>,
    /// Gravação do que os mods guardam.
    mods_task: Option<JoinHandle<()>>,
}

impl ServerHandle {
    /// Status público (o mesmo que o portal de contas responde).
    pub async fn status(&self) -> Option<arcantia_protocol::ServerStatus> {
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
        killer: arcantia_protocol::PlayerId,
        victim: arcantia_protocol::PlayerId,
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
    pub async fn kick(&self, player_id: arcantia_protocol::PlayerId, reason: &str) {
        let _ = self
            .world
            .send(world::WorldCmd::Kick {
                player_id,
                reason: reason.to_owned(),
            })
            .await;
    }

    /// O mapa que vale agora no mundo (todas as camadas somadas).
    pub async fn map(&self) -> Option<map::MapFile> {
        let (reply, rx) = tokio::sync::oneshot::channel();
        self.world
            .send(world::WorldCmd::MapGet { reply })
            .await
            .ok()?;
        rx.await.ok()
    }

    /// Publica um mapa (todas as camadas somadas): valida e atualiza quem está online.
    pub async fn apply_map(
        &self,
        map: map::MapFile,
    ) -> Result<world::map::MapApplied, Vec<String>> {
        let (reply, rx) = tokio::sync::oneshot::channel();
        let closed = || vec!["o servidor não está no ar".to_owned()];
        self.world
            .send(world::WorldCmd::MapApply {
                map: Box::new(map),
                reply,
            })
            .await
            .map_err(|_| closed())?;
        rx.await.map_err(|_| closed())?
    }

    /// Pede ao cliente de um jogador os objetos nativos do jogo em volta dele (`radius` em cm),
    /// para o editor usar o mapa do jogo como base.
    pub async fn export_native_map(
        &self,
        player_id: arcantia_protocol::PlayerId,
        radius: f32,
    ) -> Result<Vec<arcantia_protocol::NativeObject>, String> {
        let (reply, rx) = tokio::sync::oneshot::channel();
        self.world
            .send(world::WorldCmd::MapExport {
                player_id,
                radius,
                reply,
            })
            .await
            .map_err(|_| "o servidor não está no ar".to_owned())?;
        rx.await
            .map_err(|_| "o servidor não está no ar".to_owned())?
    }

    /// Posições ao vivo de jogadores e entidades (editor do mapa).
    pub async fn live_view(&self) -> world::map::LiveView {
        let (reply, rx) = tokio::sync::oneshot::channel();
        if self
            .world
            .send(world::WorldCmd::LiveView { reply })
            .await
            .is_err()
        {
            return world::map::LiveView::default();
        }
        rx.await.unwrap_or_default()
    }

    /// Leva um jogador a um lugar. `Err` diz em pt-BR por que não deu (fora do mundo, jogador
    /// que saiu ou está derrotado, servidor parando).
    pub async fn teleport_player(
        &self,
        player_id: arcantia_protocol::PlayerId,
        position: arcantia_protocol::Vec3,
        yaw: f32,
        reason: &str,
    ) -> Result<(), String> {
        let (reply, rx) = tokio::sync::oneshot::channel();
        self.world
            .send(world::WorldCmd::TeleportPlayer {
                player_id,
                position,
                yaw,
                reason: reason.to_owned(),
                reply,
            })
            .await
            .map_err(|_| "o servidor está parando".to_owned())?;
        rx.await
            .unwrap_or_else(|_| Err("o servidor está parando".to_owned()))
    }

    /// Mods em execução. `None` = desligados (`[mods] enabled`).
    pub fn mods(&self) -> Option<&mods::ModsHandle> {
        self.mods.as_ref()
    }

    /// Encerra os mods (ainda com o mundo no ar), avisa os jogadores, salva as posições, fecha os
    /// endpoints e espera a persistência.
    pub async fn shutdown(self) {
        if let Some(mods) = &self.mods {
            mods.stop().await;
        }
        let _ = self.shutdown.send(true);
        for task in self.tasks {
            let _ = task.await;
        }
        // O mundo grava as posições ao encerrar; o canal fecha quando ele termina.
        let writers = async {
            let _ = self.persist_task.await;
            let _ = self.chat_task.await;
            if let Some(task) = self.mods_task {
                let _ = task.await;
            }
        };
        if tokio::time::timeout(SHUTDOWN_WRITE_TIMEOUT, writers)
            .await
            .is_err()
        {
            warn!(
                "persistência não terminou em {} s",
                SHUTDOWN_WRITE_TIMEOUT.as_secs()
            );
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
    let endpoint = arcantia_net::endpoint::server(config.bind, &identity)?;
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
    let extra = ExtraListeners::open(local_addr, accounts_addr, &identity).await;
    let ports = Ports {
        game: local_addr.port(),
        accounts: match &extra.shared {
            Some(_) => local_addr.port(),
            None => accounts_addr.port(),
        },
    };
    let ipv6 = extra.game_v6.is_some();
    let acceptor = arcantia_net::accounts::acceptor(&identity)?;
    let fingerprint = identity.fingerprint();

    let closed = store.close_dangling_play_sessions(now_unix()).await?;
    if closed > 0 {
        info!(
            closed,
            "sessões de jogo abertas de uma execução anterior foram fechadas"
        );
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let (persist_tx, persist_rx) =
        mpsc::channel(PERSIST_QUEUE_MIN.max(usize::from(config.max_players) * 4));
    let persist_task = tokio::spawn(persist_loop(store.clone(), persist_rx));
    let recent_chat = store
        .recent_chat(u32::from(config.chat.history_on_join))
        .await?;
    let chat_config = config.chat.clone();
    let (chat_tx, chat_rx) = mpsc::channel(CHAT_QUEUE);
    let chat_task = tokio::spawn(chat_loop(store.clone(), chat_rx));
    let (mod_sink, mod_events) = if config.mods.enabled {
        let (sink, events) = ModSink::channel();
        (Some(sink), Some(events))
    } else {
        (None, None)
    };
    let mod_control = mod_sink.as_ref().map(ModSinkControl::of);
    let world = world::spawn(
        config.clone(),
        content,
        local_addr.port(),
        WorldIo {
            persist: persist_tx,
            chat: chat_tx,
            recent_chat,
            mods: mod_sink,
        },
        shutdown_rx.clone(),
    );
    // Antes de aceitar jogadores: o primeiro a entrar já encontra os mods no lugar.
    let (mods, mods_task) = match (mod_control, mod_events) {
        (Some(control), Some(events)) => {
            let options = config.mods.clone();
            let (handle, task) =
                mods::spawn(options, world.clone(), control, events, store.clone()).await?;
            (Some(handle), Some(task))
        }
        _ => (None, None),
    };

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
        contact: Arc::default(),
    });

    let mut tasks = Vec::new();
    for endpoint in [Some(endpoint), extra.game_v6].into_iter().flatten() {
        tasks.push(tokio::spawn(game_loop(
            endpoint,
            shared.clone(),
            shutdown_rx.clone(),
        )));
    }
    let connections = Arc::new(Semaphore::new(net::accounts::MAX_CONNECTIONS));
    for listener in [accounts_listener]
        .into_iter()
        .chain(extra.shared)
        .chain(extra.accounts_v6)
    {
        tasks.push(tokio::spawn(net::accounts::run(
            listener,
            acceptor.clone(),
            connections.clone(),
            shared.clone(),
            shutdown_rx.clone(),
        )));
    }
    let save_retention = world::persistence::SavePolicy::new(shared.config.persistence.clone())
        .history_retention_secs();
    tasks.push(tokio::spawn(maintenance_loop(
        store,
        save_retention,
        chat_config,
        shutdown_rx,
    )));

    Ok(ServerHandle {
        local_addr,
        accounts_addr,
        ports,
        ipv6,
        contact: shared.contact.clone(),
        fingerprint,
        world: shared.world.clone(),
        shutdown: shutdown_tx,
        tasks,
        persist_task,
        chat_task,
        mods,
        mods_task,
    })
}

/// Escutas além das obrigatórias. São conveniências: se alguma falhar, o servidor sobe sem ela.
#[derive(Debug, Default)]
struct ExtraListeners {
    /// Portal de contas em TCP na porta do jogo: basta abrir uma porta no roteador.
    shared: Option<tokio::net::TcpListener>,
    /// IPv6, quando o servidor escuta em todos os endereços (`0.0.0.0`).
    game_v6: Option<quinn::Endpoint>,
    accounts_v6: Vec<tokio::net::TcpListener>,
}

impl ExtraListeners {
    async fn open(game: SocketAddr, accounts: SocketAddr, identity: &ServerIdentity) -> Self {
        let mut extra = Self::default();
        if accounts.port() != game.port() {
            match tokio::net::TcpListener::bind(game).await {
                Ok(listener) => extra.shared = Some(listener),
                Err(e) => warn!(
                    "outro programa usa TCP {}; contas só em TCP {}: {e}",
                    game.port(),
                    accounts.port()
                ),
            }
        }
        if game.ip() != IpAddr::V4(Ipv4Addr::UNSPECIFIED) {
            return extra;
        }
        match arcantia_net::endpoint::server_v6(game.port(), identity) {
            Ok(endpoint) => extra.game_v6 = Some(endpoint),
            Err(e) => {
                info!("sem IPv6: {e}");
                return extra;
            }
        }
        let shared = extra.shared.as_ref().map(|_| game.port());
        for port in shared.into_iter().chain([accounts.port()]) {
            match arcantia_net::endpoint::listen_tcp_v6(port) {
                Ok(listener) => extra.accounts_v6.push(listener),
                Err(e) => warn!("portal de contas sem IPv6 na porta {port}: {e}"),
            }
        }
        extra
    }
}

/// Aceita conexões do jogo até o servidor encerrar.
async fn game_loop(
    endpoint: quinn::Endpoint,
    shared: Arc<Shared>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            incoming = endpoint.accept() => match incoming {
                Some(incoming) => {
                    tokio::spawn(net::session::run(incoming, shared.clone()));
                }
                None => break,
            },
            _ = shutdown.changed() => break,
        }
    }
    // Dá um instante para as mensagens de "servidor encerrando" saírem.
    tokio::time::sleep(Duration::from_millis(200)).await;
    endpoint.close(0u32.into(), b"server shutdown");
    endpoint.wait_idle().await;
}

/// Grava o chat em lotes, até o canal fechar (mundo encerrado).
async fn chat_loop(store: Store, mut rx: mpsc::Receiver<ChatRecord>) {
    let mut batch = Vec::with_capacity(CHAT_BATCH);
    while rx.recv_many(&mut batch, CHAT_BATCH).await > 0 {
        let saved = retry(
            "o chat",
            CHAT_RETRY_SECS,
            || rx.is_closed(),
            || store.save_chat(&batch),
        );
        match saved.await {
            Ok(()) => {}
            Err(e) if e.is_transient() => warn!(
                mensagens = batch.len(),
                "banco indisponível: mensagens do chat só no log: {e}"
            ),
            // Uma linha ruim não pode levar as outras junto.
            Err(_) => {
                for record in &batch {
                    if let Err(e) = store.save_chat(std::slice::from_ref(record)).await {
                        warn!(
                            account_id = record.account_id,
                            "mensagem do chat não gravada no banco (está no log): {e}"
                        );
                    }
                }
            }
        }
        batch.clear();
    }
}

/// Executa `attempt` e repete, com as esperas dadas, enquanto a falha for passageira
/// ([`db::StoreError::is_transient`]). Com o servidor encerrando, não espera mais.
async fn retry<F, Fut>(
    what: &str,
    waits: &[u64],
    closing: impl Fn() -> bool,
    mut attempt: F,
) -> StoreResult<()>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = StoreResult<()>>,
{
    for &secs in waits {
        match attempt().await {
            Err(e) if e.is_transient() && !closing() => {
                warn!("banco indisponível ao gravar {what}; nova tentativa em {secs} s: {e}");
                // Aos poucos, para o desligamento não ficar preso numa espera longa.
                for _ in 0..secs {
                    if closing() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
            result => return result,
        }
    }
    attempt().await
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
                let now = now_unix();
                let saved = retry(
                    "um abate",
                    PERSIST_RETRY_SECS,
                    || rx.is_closed(),
                    || store.record_pvp_kill(killer, killer_progress, victim, mode, xp, now),
                );
                if let Err(e) = saved.await {
                    warn!(killer, victim, "falha ao registrar abate: {e}");
                }
            }
            PersistCmd::SaveProgress {
                account_id,
                progress,
            } => {
                let now = now_unix();
                let saved = retry(
                    "o progresso",
                    PERSIST_RETRY_SECS,
                    || rx.is_closed(),
                    || store.save_progress(account_id, progress, now),
                );
                if let Err(e) = saved.await {
                    warn!(account_id, "falha ao salvar progresso: {e}");
                }
            }
            PersistCmd::SaveInventory {
                account_id,
                inventory,
            } => {
                let now = now_unix();
                let saved = retry(
                    "o inventário",
                    PERSIST_RETRY_SECS,
                    || rx.is_closed(),
                    || store.save_inventory(account_id, &inventory, now),
                );
                if let Err(e) = saved.await {
                    warn!(account_id, "falha ao salvar inventário: {e}");
                }
            }
            PersistCmd::DiscoverWaypoint {
                account_id,
                waypoint,
            } => {
                let now = now_unix();
                let saved = retry(
                    "um ponto de viagem",
                    PERSIST_RETRY_SECS,
                    || rx.is_closed(),
                    || store.discover_waypoint(account_id, &waypoint, now),
                );
                if let Err(e) = saved.await {
                    warn!(account_id, waypoint, "falha ao salvar ponto de viagem: {e}");
                }
            }
        }
    }
}

/// Limpeza periódica: sessões vencidas, auditoria antiga, histórico de saves antigo e, se o dono
/// definiu uma retenção, mensagens antigas do chat.
async fn maintenance_loop(
    store: Store,
    save_retention: u64,
    chat: config::ChatConfig,
    mut shutdown: watch::Receiver<bool>,
) {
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
                // Em lotes, atenta ao desligamento: pode haver milhões de mensagens vencidas.
                let cutoff = chat.cutoff(now);
                let mut removed = 0;
                let mut more = cutoff > 0;
                while more {
                    match store.purge_chat(cutoff).await {
                        Ok(n) => {
                            removed += n;
                            more = n >= db::PURGE_BATCH;
                        }
                        Err(e) => {
                            warn!("limpeza do chat falhou: {e}");
                            more = false;
                        }
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(50)) => {}
                        _ = shutdown.changed() => return,
                    }
                }
                if removed > 0 {
                    info!(mensagens = removed, "mensagens antigas do chat removidas");
                }
            }
            _ = shutdown.changed() => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn offline() -> StoreResult<()> {
        Err(db::StoreError::Database(sqlx::Error::PoolTimedOut))
    }

    #[tokio::test]
    async fn retry_insists_only_on_passing_failures() {
        let calls = Cell::new(0);
        let run = |fail_until: i32| {
            calls.set(0);
            let calls = &calls;
            move || {
                calls.set(calls.get() + 1);
                let result = if calls.get() < fail_until {
                    offline()
                } else {
                    Ok(())
                };
                async move { result }
            }
        };
        assert!(retry("x", &[0, 0, 0], || false, run(3)).await.is_ok());
        assert_eq!(calls.get(), 3, "voltou na terceira");
        assert!(retry("x", &[0, 0, 0], || false, run(99)).await.is_err());
        assert_eq!(calls.get(), 4, "desiste depois das esperas");
        assert!(retry("x", &[0, 0, 0], || true, run(99)).await.is_err());
        assert_eq!(calls.get(), 1, "encerrando: não espera");

        calls.set(0);
        let bad_data = || {
            calls.set(calls.get() + 1);
            async { Err(db::StoreError::NoCharacter) }
        };
        assert!(retry("x", &[0, 0], || false, bad_data).await.is_err());
        assert_eq!(calls.get(), 1, "erro do próprio dado não melhora");
    }
}
