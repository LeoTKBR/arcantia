//! Mods do servidor: scripts em JavaScript (QuickJS) que reagem ao jogo e criam comandos.
//!
//! Guia do autor e da API: docs/mods.md. Decisões: docs/adr/0015-mods-do-servidor.md.
//!
//! - [`manifest`]: pasta, `mod.toml`/`package.json`, arquivos, ordem de carga;
//! - [`permissions`]: o que cada mod pode fazer;
//! - [`engine`]: um runtime isolado por mod, com limite de tempo e memória (`js/api.js` e
//!   `js/compat.js` são a parte em JavaScript);
//! - [`manager`]: a thread dos mods: entrega eventos, executa pedidos, carrega e suspende;
//! - [`storage`]: `arcantia.storage` no banco.
//!
//! Tudo roda numa thread própria. O mundo entrega eventos por um canal limitado, sem esperar, e
//! recebe pedidos como qualquer outro comando (ver `crate::world::mods`). O mundo nunca espera os
//! mods; os mods esperam o mundo.

mod engine;
mod manager;
pub mod manifest;
mod permissions;
mod storage;

use std::collections::BTreeSet;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub use manifest::Format;
pub use permissions::Permission;

use self::manager::{Control, Setup};
use self::manifest::Manifest;
use crate::config::ModsConfig;
use crate::db::Store;
use crate::world::WorldHandle;
use crate::world::mods::{ModEvent, ModSinkControl};

/// Prazo para os mods encerrarem (`modStop` e o que falta gravar).
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModState {
    Running,
    /// Carrega quando o servidor iniciar.
    Ready,
    /// Desligado pelo dono (`[mods] disabled`).
    Disabled,
    /// Parado pelo servidor, por erros seguidos.
    Suspended(String),
    /// Não pôde carregar.
    Failed(String),
}

impl ModState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Running => "rodando",
            Self::Ready => "pronto",
            Self::Disabled => "desligado",
            Self::Suspended(_) => "suspenso",
            Self::Failed(_) => "com erro",
        }
    }
}

/// Um mod instalado, para o painel e o console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub format: Format,
    pub state: ModState,
    /// Permissões em vigor.
    pub permissions: BTreeSet<Permission>,
    pub warnings: Vec<String>,
    /// Comandos que ele criou.
    pub commands: Vec<String>,
    /// Erros desde que foi carregado.
    pub errors: u64,
    pub last_error: Option<String>,
}

impl ModInfo {
    fn new(manifest: &Manifest, config: &ModsConfig, state: ModState) -> Self {
        Self {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            author: manifest.author.clone(),
            description: manifest.description.clone(),
            format: manifest.format,
            state,
            permissions: permissions::effective(manifest, config),
            warnings: manifest.warnings.clone(),
            commands: Vec::new(),
            errors: 0,
            last_error: None,
        }
    }

    /// Pasta que nem dá para ler como mod.
    fn broken(id: &str, why: String) -> Self {
        Self {
            id: id.to_owned(),
            name: id.to_owned(),
            version: String::new(),
            author: String::new(),
            description: String::new(),
            format: Format::Native,
            state: ModState::Failed(why),
            permissions: BTreeSet::new(),
            warnings: Vec::new(),
            commands: Vec::new(),
            errors: 0,
            last_error: None,
        }
    }
}

/// Mods instalados, lidos do disco sem executar nada (painel com o servidor parado).
pub fn installed(config: &ModsConfig) -> Result<Vec<ModInfo>, String> {
    Ok(manifest::scan(&config.dir, config.compat)?
        .into_iter()
        .map(|(id, found)| {
            let off = config.disabled.contains(&id);
            match found {
                Ok(source) => {
                    let state = if off {
                        ModState::Disabled
                    } else {
                        ModState::Ready
                    };
                    ModInfo::new(&source.manifest, config, state)
                }
                Err(_) if off => ModInfo {
                    state: ModState::Disabled,
                    ..ModInfo::broken(&id, String::new())
                },
                Err(why) => ModInfo::broken(&id, why),
            }
        })
        .collect())
}

/// Controle dos mods de um servidor em execução.
#[derive(Debug, Clone)]
pub struct ModsHandle {
    control: mpsc::Sender<Control>,
    list: watch::Receiver<Vec<ModInfo>>,
    sink: ModSinkControl,
}

impl ModsHandle {
    /// Em ordem alfabética de id.
    pub fn list(&self) -> Vec<ModInfo> {
        self.list.borrow().clone()
    }

    /// Eventos descartados porque os mods não deram conta.
    pub fn dropped_events(&self) -> u64 {
        self.sink.dropped()
    }

    /// Liga ou desliga agora (junto com quem depende dele). Não grava no `server.toml`.
    pub async fn set_enabled(&self, id: &str, enabled: bool) {
        self.ask(|done| Control::SetEnabled {
            id: id.to_owned(),
            enabled,
            done,
        })
        .await;
    }

    /// Lê o mod do disco de novo e o reinicia. `None` = todos.
    pub async fn reload(&self, id: Option<&str>) {
        self.ask(|done| Control::Reload {
            id: id.map(str::to_owned),
            done,
        })
        .await;
    }

    pub(crate) async fn stop(&self) {
        if tokio::time::timeout(STOP_TIMEOUT, self.ask(|done| Control::Stop { done }))
            .await
            .is_err()
        {
            warn!("os mods não encerraram em {} s", STOP_TIMEOUT.as_secs());
        }
    }

    /// Envia e espera terminar.
    async fn ask(&self, command: impl FnOnce(oneshot::Sender<()>) -> Control) {
        let (done, finished) = oneshot::channel();
        if self.control.send(command(done)).await.is_ok() {
            let _ = finished.await;
        }
    }
}

/// Sobe a thread dos mods e espera a primeira carga. A task devolvida grava `arcantia.storage` e termina
/// depois de [`ModsHandle::stop`].
pub(crate) async fn spawn(
    config: ModsConfig,
    world: WorldHandle,
    sink: ModSinkControl,
    events: mpsc::Receiver<ModEvent>,
    store: Store,
) -> anyhow::Result<(ModsHandle, JoinHandle<()>)> {
    let (control, control_rx) = mpsc::channel(16);
    let (list_tx, list) = watch::channel(Vec::new());
    let (storage, storage_rx) = mpsc::channel(storage::QUEUE);
    let (ready, loaded) = oneshot::channel();
    let setup = Setup {
        config,
        world,
        sink: sink.clone(),
        storage,
        list: list_tx,
    };
    std::thread::Builder::new()
        .name("mods".into())
        .stack_size(engine::THREAD_STACK)
        .spawn(move || manager::run(setup, control_rx, events, ready))
        .map_err(|e| anyhow::anyhow!("não foi possível criar a thread dos mods: {e}"))?;
    let writer = tokio::spawn(storage::run(store, storage_rx));
    if loaded.await.is_err() {
        anyhow::bail!("a thread dos mods terminou antes da hora");
    }
    let handle = ModsHandle {
        control,
        list,
        sink,
    };
    let list = handle.list();
    let running = list.iter().filter(|m| m.state == ModState::Running).count();
    if !list.is_empty() {
        info!(
            instalados = list.len(),
            rodando = running,
            "mods carregados"
        );
    }
    Ok((handle, writer))
}
