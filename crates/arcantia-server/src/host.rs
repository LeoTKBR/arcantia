//! Orquestração de um servidor completo na máquina do anfitrião.
//!
//! Ordem de subida ([`Host::start`]):
//! 1. conteúdo (`content_dir`) e mapa (`map_dir`) — validados antes de tudo, para errar cedo;
//! 2. identidade TLS e chave mestra de dados (`data_dir`);
//! 3. banco: MySQL gerenciado (inicia o `mysqld`), externo ou memória;
//! 4. servidor (mundo, mods, QUIC/UDP do jogo e portal de contas TCP);
//! 5. rede ([`reach`]): abre as portas no roteador e acompanha, em segundo plano, como os
//!    jogadores chegam até aqui. O servidor não espera por isso.
//!
//! O desligamento ([`Host::shutdown`]) é o inverso: encerra os mods, avisa os jogadores e salva →
//! fecha as portas no roteador → fecha o pool → desliga o MySQL. Usado pelo binário de console (`arcantia-server`) e pelo
//! painel gráfico (`arcantia-host`).

use anyhow::Context;
use arcantia_net::ServerIdentity;
use tracing::{info, warn};

use crate::config::DatabaseMode;
use crate::content::ContentPack;
use crate::db::managed::ManagedMySql;
use crate::map::MapPack;
use crate::net::reach::{self, ReachHandle};
use crate::{DataKey, ServerConfig, ServerHandle, Store};

/// Servidor completo em execução.
#[derive(Debug)]
pub struct Host {
    pub server: ServerHandle,
    pub config: ServerConfig,
    pub content: ContentPack,
    /// Mapa lido ao subir (o editor relê do disco; o que vale no mundo é `server.map()`).
    pub map: MapPack,
    pub reach: ReachHandle,
    pub(crate) store: Store,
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
        let map = MapPack::load(&config.map_dir, &content)?;
        let merged = map.merged();
        info!(
            arquivos = map.sources.len(),
            objetos = merged.object.len(),
            teleportes = merged.teleport.len(),
            viagem = merged.waypoint.len(),
            zonas = merged.zone.len(),
            spawns = merged.spawn.len(),
            regras_nativas = merged.native.len(),
            "mapa do servidor carregado"
        );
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

        if let Err(errors) = server.apply_map(merged).await {
            // Já validado acima: só falha se o mundo caiu.
            warn!("mapa não publicado: {}", errors.join("; "));
        }

        let reach = reach::spawn(reach::Settings {
            bind: server.local_addr.ip(),
            ports: server.ports,
            ipv6: server.ipv6,
            automatic: config.upnp,
            discover_public: config.discover_public_ip,
            announced: config.announced_address(),
            fingerprint: server.fingerprint.clone(),
            contact: server.contact.clone(),
        });

        Ok(Self {
            server,
            config,
            content,
            map,
            reach,
            store,
            mysql,
        })
    }

    pub fn game_port(&self) -> u16 {
        self.server.local_addr.port()
    }

    pub fn accounts_port(&self) -> u16 {
        self.server.accounts_addr.port()
    }

    /// Encerra na ordem segura (ver doc do módulo).
    pub async fn shutdown(self) {
        info!("encerrando...");
        self.server.shutdown().await;
        self.reach.shutdown().await;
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
        let dir = std::env::temp_dir().join(format!("arcantia-host-{}", std::process::id()));
        let mut config = ServerConfig {
            bind: ([127, 0, 0, 1], 0).into(),
            accounts_port: Some(0),
            upnp: false,
            data_dir: dir.join("data"),
            content_dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../config/content"),
            ..ServerConfig::default()
        };
        config.mods.enabled = false;
        config.database.mode = DatabaseMode::Memory;
        let host = Host::start(config).await.unwrap();
        assert!(host.content.creatures.contains_key("troll_da_montanha"));
        assert!(host.server.status().await.is_some());
        assert!(host.server.mods().is_none());
        let metrics = host.server.metrics().await;
        assert_eq!(metrics.entities_total, 7, "spawns de exemplo no mundo");
        assert_eq!(metrics.entities_alive, 7);
        assert_eq!(host.server.save_now().await, 0);
        host.reach.ready(std::time::Duration::from_secs(5)).await;
        assert!(host.reach.current().share().is_some());
        host.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
