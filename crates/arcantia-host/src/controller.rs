//! Dono do servidor em execução: recebe comandos da interface e devolve eventos.
//!
//! Roda numa task do tokio; a interface (thread do egui) nunca bloqueia esperando o servidor.
//! As ações de administração (banir, convites, aviso) também passam por aqui e respondem com
//! um evento [`Event::Admin`] (mensagem de sucesso ou erro para a interface).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};

use arcantia_protocol::{PlayerId, ServerStatus};
use arcantia_server::ServerConfig;
use arcantia_server::admin::{BanRecord, CreatedInvite, InviteRecord, describe_duration};
use arcantia_server::config::PersistenceConfig;
use arcantia_server::db::{AccountId, ChatMessage};
use arcantia_server::host::Host;
use arcantia_server::mods::ModState;
use arcantia_server::net::reach::Reachability;
use arcantia_server::world::OnlinePlayer;
use eframe::egui;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::map_editor::{MapCommand, MapEvent, backend as map_backend};
use crate::metrics::Sample;
use crate::mods::{ModsView, save_enabled};

/// Intervalo de atualização de status, jogadores e métricas.
pub const REFRESH: Duration = Duration::from_secs(2);
/// A cada quantas atualizações as listas de moderação são relidas (expirações).
const MODERATION_EVERY: u32 = 15;

/// Quem banir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BanTarget {
    /// Jogador da lista (online).
    Account {
        account_id: AccountId,
        username: String,
    },
    /// Nome digitado (online ou não).
    Username(String),
}

#[derive(Debug)]
pub enum Command {
    Start,
    Stop,
    SaveNow,
    Kick(PlayerId),
    Notice(String),
    Ban {
        target: BanTarget,
        reason: String,
        /// `None` = permanente.
        duration: Option<Duration>,
    },
    Unban {
        account_id: AccountId,
        username: String,
    },
    CreateInvite {
        label: String,
        /// `None` = sem validade.
        valid_for: Option<Duration>,
    },
    RevokeInvite(u64),
    RefreshModeration,
    /// Verifica a rede (portas, IP público) de novo agora.
    CheckNetwork,
    /// Registro do chat. `before_id` = continuar da mensagem mais antiga já carregada.
    LoadChat {
        /// Vazio = todos os jogadores.
        username: String,
        before_id: Option<u64>,
    },
    /// Relê os mods do disco; no ar, reinicia-os. `None` = todos.
    ReloadMods(Option<String>),
    /// Liga ou desliga um mod, agora e no `server.toml`.
    SetModEnabled {
        id: String,
        enabled: bool,
    },
    /// Editor do mapa (aba Mapa).
    Map(MapCommand),
}

/// Resumo fixo de uma execução.
#[derive(Debug, Clone)]
pub struct RunInfo {
    pub name: String,
    pub fingerprint: String,
    pub creatures: usize,
    pub npcs: usize,
    pub spawns: usize,
    pub persistence: PersistenceConfig,
    pub tick_rate: u16,
    pub invite_required: bool,
}

#[derive(Debug)]
pub enum Event {
    Starting,
    Started(Box<RunInfo>),
    /// A situação da rede mudou.
    Network(Box<Reachability>),
    Failed(String),
    Live {
        status: ServerStatus,
        players: Vec<OnlinePlayer>,
        sample: Sample,
    },
    Moderation {
        bans: Vec<BanRecord>,
        invites: Vec<InviteRecord>,
    },
    /// Página do registro do chat (mais novas primeiro); `older` = continuação da anterior.
    Chat {
        result: Result<Vec<ChatMessage>, String>,
        older: bool,
    },
    Mods(Box<ModsView>),
    /// Resultado de uma ação da aba Mods.
    ModsDone(Result<String, String>),
    InviteCreated(CreatedInvite),
    /// Resultado de uma ação de administração: `Ok(mensagem)` ou `Err(erro)`.
    Admin(Result<String, String>),
    Saved(usize),
    Stopped,
    /// Resposta ao editor do mapa.
    Map(MapEvent),
}

pub fn spawn(
    runtime: &tokio::runtime::Runtime,
    config_path: PathBuf,
    ctx: egui::Context,
) -> (mpsc::UnboundedSender<Command>, std_mpsc::Receiver<Event>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel();
    let (ev_tx, ev_rx) = std_mpsc::channel();
    runtime.spawn(async move {
        let send = |e: Event| {
            let _ = ev_tx.send(e);
            ctx.request_repaint();
        };
        // Em `Arc` para a importação do mapa do jogo (até 60 s) rodar numa task própria.
        let mut host: Option<Arc<Host>> = None;
        let mut export: Option<tokio::task::JoinHandle<()>> = None;
        let mut refresh = tokio::time::interval(REFRESH);
        let mut last_sample = Instant::now();
        let mut ticks: u32 = 0;
        let mut network = None;
        let mut mods = mods_view(None, &config_path).await;
        send(Event::Mods(Box::new(mods.clone())));
        loop {
            tokio::select! {
                cmd = cmd_rx.recv() => match cmd {
                    None => break,
                    Some(Command::Start) if host.is_none() => {
                        send(Event::Starting);
                        match start(&config_path).await {
                            Ok(h) => {
                                send(Event::Started(Box::new(info_of(&h))));
                                send(moderation(&h).await);
                                last_sample = Instant::now();
                                network = None;
                                mods = mods_view(Some(&h), &config_path).await;
                                send(Event::Mods(Box::new(mods.clone())));
                                host = Some(Arc::new(h));
                            }
                            Err(e) => {
                                error!("falha ao iniciar: {e:#}");
                                send(Event::Failed(format!("{e:#}")));
                            }
                        }
                    }
                    Some(Command::Start) => {}
                    Some(Command::Stop) => {
                        stop_export(&mut export).await;
                        if let Some(h) = host.take() {
                            shutdown(h).await;
                        }
                        send(Event::Stopped);
                        mods = mods_view(None, &config_path).await;
                        send(Event::Mods(Box::new(mods.clone())));
                    }
                    Some(cmd @ (Command::ReloadMods(_) | Command::SetModEnabled { .. })) => {
                        let result = change_mods(host.as_deref(), &config_path, cmd).await;
                        if let Err(e) = &result {
                            warn!("mods: {e:#}");
                        }
                        mods = mods_view(host.as_deref(), &config_path).await;
                        send(Event::Mods(Box::new(mods.clone())));
                        send(Event::ModsDone(result.map_err(|e| format!("{e:#}"))));
                    }
                    Some(Command::Map(cmd)) => {
                        let h = host.as_deref();
                        let event = match cmd {
                            MapCommand::Load => Some(MapEvent::Loaded(Box::new(
                                map_backend::load(h, &config_path).await,
                            ))),
                            MapCommand::Save { path, map, publish } => {
                                let saved = map_backend::save(path, *map).await;
                                let ok = saved.is_ok();
                                send(Event::Map(MapEvent::Saved(saved)));
                                match publish {
                                    Some(all) if ok => Some(MapEvent::Published(
                                        map_backend::publish(h, *all).await,
                                    )),
                                    _ => None,
                                }
                            }
                            MapCommand::Publish(all) => {
                                Some(MapEvent::Published(map_backend::publish(h, *all).await))
                            }
                            MapCommand::Live => match h {
                                Some(h) => Some(MapEvent::Live(Box::new(h.server.live_view().await))),
                                None => None,
                            },
                            MapCommand::Teleport { player_id, nickname, position, yaw } => {
                                Some(MapEvent::Teleported(
                                    map_backend::teleport(h, player_id, &nickname, position, yaw).await,
                                ))
                            }
                            MapCommand::Export { player_id, radius } => {
                                stop_export(&mut export).await;
                                match &host {
                                    Some(h) => {
                                        let h = Arc::clone(h);
                                        let (tx, ctx) = (ev_tx.clone(), ctx.clone());
                                        export = Some(tokio::spawn(async move {
                                            let result =
                                                h.server.export_native_map(player_id, radius).await;
                                            let _ = tx.send(Event::Map(MapEvent::Exported(result)));
                                            ctx.request_repaint();
                                        }));
                                        None
                                    }
                                    None => Some(MapEvent::Exported(Err(
                                        "o servidor não está rodando".into(),
                                    ))),
                                }
                            }
                            MapCommand::CancelExport => {
                                stop_export(&mut export).await;
                                None
                            }
                        };
                        if let Some(event) = event {
                            send(Event::Map(event));
                        }
                    }
                    Some(cmd) => {
                        if let Some(h) = &host {
                            for ev in admin(h, cmd).await {
                                send(ev);
                            }
                        } else {
                            send(Event::Admin(Err("o servidor não está rodando".into())));
                        }
                    }
                },
                _ = refresh.tick() => {
                    if let Some(h) = &host {
                        let now = h.reach.current();
                        if network.as_ref() != Some(&now) {
                            send(Event::Network(Box::new(now.clone())));
                            network = Some(now);
                        }
                        let now = mods_view(Some(&**h), &config_path).await;
                        if mods != now {
                            send(Event::Mods(Box::new(now.clone())));
                            mods = now;
                        }
                    }
                    if let Some(h) = &host
                        && let Some(status) = h.server.status().await
                    {
                        let players = h.server.players().await;
                        let metrics = h.server.metrics().await;
                        let now = Instant::now();
                        let interval_secs = now.duration_since(last_sample).as_secs_f32();
                        last_sample = now;
                        send(Event::Live {
                            status,
                            players,
                            sample: Sample { metrics, interval_secs },
                        });
                        ticks = ticks.wrapping_add(1);
                        if ticks.is_multiple_of(MODERATION_EVERY) {
                            send(moderation(h).await);
                        }
                    }
                }
            }
        }
        // Interface fechou sem parar: desliga com segurança mesmo assim.
        stop_export(&mut export).await;
        if let Some(h) = host {
            shutdown(h).await;
        }
    });
    (cmd_tx, ev_rx)
}

/// Desiste da importação do mapa do jogo em andamento (a task larga a sua cópia do `Host`).
async fn stop_export(export: &mut Option<tokio::task::JoinHandle<()>>) {
    if let Some(task) = export.take() {
        task.abort();
        let _ = task.await;
    }
}

/// Desliga o servidor. As tasks que seguravam o `Host` já foram encerradas; se alguma ainda
/// segurar, espera um pouco antes de desistir (o `Host` precisa ser desligado inteiro).
async fn shutdown(mut h: Arc<Host>) {
    for _ in 0..50 {
        match Arc::try_unwrap(h) {
            Ok(host) => return host.shutdown().await,
            Err(shared) => {
                h = shared;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
    error!("não foi possível desligar o servidor: ainda em uso por outra tarefa");
}

/// Executa uma ação de administração; devolve os eventos para a interface.
async fn admin(h: &Host, cmd: Command) -> Vec<Event> {
    let mut events = Vec::new();
    let mut reload = false;
    let result: anyhow::Result<String> = match cmd {
        Command::Start
        | Command::Stop
        | Command::ReloadMods(_)
        | Command::SetModEnabled { .. }
        | Command::Map(_) => {
            return events;
        }
        Command::SaveNow => {
            let n = h.server.save_now().await;
            info!(jogadores = n, "save manual pelo painel");
            events.push(Event::Saved(n));
            return events;
        }
        Command::Kick(id) => {
            h.server.kick(id, "removido pelo administrador").await;
            info!(player_id = id, "jogador expulso pelo painel");
            Ok("Jogador expulso.".into())
        }
        Command::Notice(text) => h
            .broadcast_notice(&text)
            .await
            .map(|_| "Aviso enviado a todos os jogadores online.".into()),
        Command::Ban {
            target,
            reason,
            duration,
        } => {
            reload = true;
            let outcome = match target {
                BanTarget::Account {
                    account_id,
                    username,
                } => {
                    h.ban_account(account_id, &username, &reason, duration)
                        .await
                }
                BanTarget::Username(name) => h.ban_username(&name, &reason, duration).await,
            };
            outcome.map(|o| {
                let how_long = match duration {
                    Some(d) => format!("por {}", describe_duration(d.as_secs())),
                    None => "permanentemente".into(),
                };
                let kicked = if o.kicked > 0 {
                    " e removido do jogo"
                } else {
                    ""
                };
                format!("{} banido {how_long}{kicked}.", o.username)
            })
        }
        Command::Unban {
            account_id,
            username,
        } => {
            reload = true;
            h.unban_account(account_id).await.map(|n| match n {
                0 => format!("{username} não tinha banimento em vigor."),
                _ => format!("{username} foi desbanido."),
            })
        }
        Command::CreateInvite { label, valid_for } => {
            reload = true;
            match h.create_invite(&label, valid_for).await {
                Ok(invite) => {
                    events.push(Event::InviteCreated(invite));
                    Ok("Convite gerado. Copie o código agora: ele não fica salvo.".into())
                }
                Err(e) => Err(e),
            }
        }
        Command::RevokeInvite(id) => {
            reload = true;
            h.revoke_invite(id).await.map(|ok| {
                if ok {
                    "Convite revogado.".into()
                } else {
                    "Esse convite já foi usado ou revogado.".into()
                }
            })
        }
        Command::LoadChat {
            username,
            before_id,
        } => {
            let result = h.chat_log(&username, before_id).await;
            events.push(Event::Chat {
                result: result.map_err(|e| format!("{e:#}")),
                older: before_id.is_some(),
            });
            return events;
        }
        Command::CheckNetwork => {
            h.reach.check_now();
            return events;
        }
        Command::RefreshModeration => {
            events.push(moderation(h).await);
            return events;
        }
    };
    if let Err(e) = &result {
        warn!("ação do painel falhou: {e:#}");
    }
    events.push(Event::Admin(result.map_err(|e| format!("{e:#}"))));
    if reload {
        events.push(moderation(h).await);
    }
    events
}

async fn change_mods(
    host: Option<&Host>,
    path: &std::path::Path,
    cmd: Command,
) -> anyhow::Result<String> {
    let running = host.and_then(|h| h.server.mods());
    let (id, done) = match cmd {
        Command::SetModEnabled { id, enabled } => {
            save_enabled(path, &id, enabled)?;
            if let Some(mods) = running {
                mods.set_enabled(&id, enabled).await;
            }
            let verb = if enabled { "ligado" } else { "desligado" };
            info!(id, "mod {verb} pelo painel");
            let done = format!("{id} {verb}.");
            (Some(id), done)
        }
        Command::ReloadMods(id) => {
            if let Some(mods) = running {
                mods.reload(id.as_deref()).await;
            }
            let done = match &id {
                Some(id) => format!("{id} recarregado."),
                None => "Lista atualizada.".into(),
            };
            (id, done)
        }
        _ => return Ok(String::new()),
    };
    // O motivo aparece na linha do mod; aqui basta dizer que não funcionou.
    let failed = running.is_some_and(|mods| {
        mods.list()
            .iter()
            .any(|m| Some(&m.id) == id.as_ref() && matches!(m.state, ModState::Failed(_)))
    });
    anyhow::ensure!(!failed, "o mod não carregou: veja o erro abaixo");
    Ok(done)
}

/// No ar, a lista do servidor; parado (ou com os mods desligados), o que há na pasta.
async fn mods_view(host: Option<&Host>, path: &std::path::Path) -> ModsView {
    if let Some(h) = host
        && let Some(mods) = h.server.mods()
    {
        return ModsView {
            dir: h.config.mods.dir.display().to_string(),
            enabled: true,
            running: true,
            list: Ok(mods.list()),
            dropped: mods.dropped_events(),
        };
    }
    let path = path.to_path_buf();
    let read = tokio::task::spawn_blocking(move || {
        let (config, _) = ServerConfig::load_or_create(&path).map_err(|e| format!("{e:#}"))?;
        let list = arcantia_server::mods::installed(&config.mods);
        Ok((config.mods, list))
    });
    let failed = |e: String| ModsView {
        dir: String::new(),
        enabled: true,
        running: false,
        list: Err(e),
        dropped: 0,
    };
    match read.await {
        Ok(Ok((config, list))) => ModsView {
            dir: config.dir.display().to_string(),
            enabled: config.enabled,
            running: false,
            list,
            dropped: 0,
        },
        Ok(Err(e)) => failed(e),
        Err(e) => failed(e.to_string()),
    }
}

/// Relê banimentos e convites.
async fn moderation(h: &Host) -> Event {
    let bans = h.active_bans().await;
    let invites = h.invites().await;
    match (bans, invites) {
        (Ok(bans), Ok(invites)) => Event::Moderation { bans, invites },
        (Err(e), _) | (_, Err(e)) => {
            warn!("não foi possível ler a moderação: {e:#}");
            Event::Admin(Err(format!("não foi possível ler a moderação: {e:#}")))
        }
    }
}

async fn start(path: &std::path::Path) -> anyhow::Result<Host> {
    let (config, created) = ServerConfig::load_or_create(path)?;
    if created {
        info!(path = %path.display(), "configuração criada com os valores padrão");
    }
    Host::start(config).await
}

fn info_of(h: &Host) -> RunInfo {
    RunInfo {
        name: h.config.name.clone(),
        fingerprint: h.server.fingerprint.clone(),
        creatures: h.content.creatures.len(),
        npcs: h.content.npcs.len(),
        spawns: h.content.spawns.len(),
        persistence: h.config.persistence.clone(),
        tick_rate: h.config.tick_rate,
        invite_required: h.invite_required(),
    }
}
