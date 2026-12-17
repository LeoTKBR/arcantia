//! Orquestração de um servidor completo na máquina do anfitrião.
//!
//! Ordem de subida ([`Host::start`]):
//! 1. conteúdo (`content_dir`) — validado antes de tudo, para errar cedo;
//! 2. identidade TLS e chave mestra de dados (`data_dir`);
//! 3. banco: MySQL gerenciado (inicia o `mysqld`), externo ou memória;
//! 4. servidor (QUIC/UDP do jogo + portal de contas TCP);
//! 5. UPnP (abre as portas no roteador) e descoberta do IP público.
//!
//! O desligamento ([`Host::shutdown`]) é o inverso: avisa os jogadores e salva → fecha portas
//! UPnP → fecha o pool → desliga o MySQL. Usado pelo binário de console (`hlmp-server`) e pelo
//! painel gráfico (`hlmp-host`).

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use anyhow::Context;
use hlmp_net::ServerIdentity;
use tracing::{info, warn};

use crate::config::DatabaseMode;
use crate::content::ContentPack;
use crate::db::managed::ManagedMySql;
use crate::net::upnp::{self, UpnpHandle, UpnpReport};
use crate::{DataKey, ServerConfig, ServerHandle, Store};

/// Quanto esperar a resposta do roteador (UPnP) antes de exibir o resumo.
pub const UPNP_WAIT: Duration = Duration::from_secs(8);

/// Como os jogadores chegam até este servidor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reachability {
    pub lan: Option<IpAddr>,
    /// IP público informado pelo roteador (se não for CGNAT).
    pub public: Option<IpAddr>,
    /// O roteador informou um IP privado: provavelmente CGNAT/dupla NAT.
    pub behind_cgnat: bool,
    pub upnp_enabled: bool,
    pub upnp_mapped: Vec<String>,
    pub upnp_error: Option<String>,
}

impl Reachability {
    fn new(enabled: bool, report: Option<&UpnpReport>) -> Self {
        let lan = upnp::local_ip_towards(SocketAddr::from(([192, 0, 2, 1], 9))).map(IpAddr::V4);
        let mut r = Self {
            lan,
            upnp_enabled: enabled,
            ..Self::default()
        };
        if let Some(report) = report {
            r.behind_cgnat = report.behind_cgnat();
            r.public = report.external_ip.filter(|_| !r.behind_cgnat);
            r.upnp_mapped = report.mapped.clone();
            r.upnp_error = report.error.clone();
        }
        r
    }
}

/// Servidor completo em execução.
#[derive(Debug)]
pub struct Host {
    pub server: ServerHandle,
    pub config: ServerConfig,
    pub content: ContentPack,
    pub reach: Reachability,
    pub(crate) store: Store,
    upnp: Option<UpnpHandle>,
    mysql: Option<ManagedMySql>,
}

impl Host {
    /// Sobe tudo. Em caso de erro, desfaz o que já tinha subido.
    pub async fn start(config: ServerConfig) -> anyhow::Result<Self> {
        for option in config.obsolete_options() {
            warn!(
                "{option} não tem mais efeito e pode ser apagada do server.toml: a experiência por \
                 abate agora é a diferença entre os jogadores (veja pvp_max_level_diff e [rates])"
            );
        }
        let content = ContentPack::load(&config.content_dir)?;
        info!(
            criaturas = content.creatures.len(),
            npcs = content.npcs.len(),
            spawns = content.spawns.len(),
            itens = content.items.len(),
            feiticos = content.spells.len(),
            arquivos = content.files.len(),
            "conteúdo carregado"
        );
        for warning in &content.warnings {
            warn!("conteúdo: {warning}");
        }
        if content.spells.is_empty() {
            warn!(
                "nenhum feitiço ([[spell]]) no conteúdo: os jogadores não conseguem lutar. \
                 Copie os exemplos de modelos/content/feiticos (ou config/content/feiticos) para content/"
            );
        }

        let identity =
            ServerIdentity::load_or_generate_with(&config.tls_dir(), config.tls_signature)?;
        match identity.algorithm() {
            Some(alg) => info!(assinatura = %alg, "certificado TLS pronto"),
            None => warn!("certificado TLS com algoritmo de assinatura não reconhecido"),
        }
        let keys = DataKey::load_or_create(&config.data_dir.join("keys").join("master.key"))?;
        let (store, mysql) = open_database(&config).await?;
        info!("banco de dados pronto (migrações aplicadas)");

        let server = match crate::start(
            config.clone(),
            content.clone(),
            identity,
            store.clone(),
            keys,
        )
        .await
        {
            Ok(s) => s,
            Err(e) => {
                store.close().await;
                if let Some(mysql) = mysql {
                    mysql.shutdown().await;
                }
                return Err(e);
            }
        };

        let mut upnp = config
            .upnp
            .then(|| upnp::spawn(server.local_addr.port(), server.accounts_addr.port()));
        let report = match &mut upnp {
            Some(h) => Some(h.report(UPNP_WAIT).await),
            None => None,
        };
        let reach = Reachability::new(config.upnp, report.as_ref());

        Ok(Self {
            server,
            config,
            content,
            reach,
            store,
            upnp,
            mysql,
        })
    }

    pub fn game_port(&self) -> u16 {
        self.server.local_addr.port()
    }

    pub fn accounts_port(&self) -> u16 {
        self.server.accounts_addr.port()
    }

    /// Endereço para divulgar aos jogadores (público se houver, senão o da rede local).
    pub fn share_address(&self) -> Option<String> {
        self.reach
            .public
            .or(self.reach.lan)
            .map(|ip| format!("{ip}:{}", self.game_port()))
    }

    /// Encerra na ordem segura (ver doc do módulo).
    pub async fn shutdown(self) {
        info!("encerrando...");
        self.server.shutdown().await;
        if let Some(h) = self.upnp {
            h.shutdown().await;
        }
        self.store.close().await;
        if let Some(mysql) = self.mysql {
            mysql.shutdown().await;
        }
        info!("servidor encerrado");
    }
}

async fn open_database(config: &ServerConfig) -> anyhow::Result<(Store, Option<ManagedMySql>)> {
    match config.database.mode {
        DatabaseMode::Managed => {
            let mysql = ManagedMySql::start(&config.database, &config.data_dir).await?;
            match Store::connect_mysql(mysql.connect_options()).await {
                Ok(store) => Ok((store, Some(mysql))),
                Err(e) => {
                    mysql.shutdown().await;
                    Err(e).context("não foi possível conectar ao MySQL gerenciado")
                }
            }
        }
        DatabaseMode::External => {
            let url = config.database.url.as_deref().unwrap_or_default();
            let options = url.parse().context(
                "database.url inválida (formato: mysql://usuario:senha@host:porta/banco)",
            )?;
            let store = Store::connect_mysql(options)
                .await
                .context("não foi possível conectar ao MySQL externo")?;
            Ok((store, None))
        }
        DatabaseMode::Memory => {
            warn!("database.mode = \"memory\": contas e personagens somem ao reiniciar");
            Ok((Store::memory(), None))
        }
    }
}

/// Espera Ctrl+C, fechar a janela, logoff/desligamento (Windows) ou SIGTERM.
pub async fn wait_for_shutdown_signal() {
    #[cfg(windows)]
    {
        use tokio::signal::windows;
        let mut close = windows::ctrl_close().ok();
        let mut brk = windows::ctrl_break().ok();
        let mut shutdown = windows::ctrl_shutdown().ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            Some(_) = async { match close.as_mut() { Some(s) => s.recv().await, None => None } } => {}
            Some(_) = async { match brk.as_mut() { Some(s) => s.recv().await, None => None } } => {}
            Some(_) = async { match shutdown.as_mut() { Some(s) => s.recv().await, None => None } } => {}
        }
    }
    #[cfg(not(windows))]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            Some(_) = async { match term.as_mut() { Some(s) => s.recv().await, None => None } } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_host_starts_and_stops() {
        let dir = std::env::temp_dir().join(format!("hlmp-host-{}", std::process::id()));
        let mut config = ServerConfig {
            bind: ([127, 0, 0, 1], 0).into(),
            accounts_port: Some(0),
            upnp: false,
            data_dir: dir.join("data"),
            content_dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../config/content"),
            ..ServerConfig::default()
        };
        config.database.mode = DatabaseMode::Memory;
        let host = Host::start(config).await.unwrap();
        assert!(host.content.creatures.contains_key("troll_da_montanha"));
        assert!(host.server.status().await.is_some());
        let metrics = host.server.metrics().await;
        assert_eq!(metrics.entities_total, 7, "spawns de exemplo no mundo");
        assert_eq!(metrics.entities_alive, 7);
        assert_eq!(host.server.save_now().await, 0);
        assert!(host.share_address().is_some() || host.reach.lan.is_none());
        host.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
