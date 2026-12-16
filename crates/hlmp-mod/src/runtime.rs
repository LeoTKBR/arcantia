//! Orquestração do mod: logs → ticket → rede → engine → loop de sincronização.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use hlmp_protocol::{PlayerId, ServerMessage};
use tracing::{error, info, warn};

use crate::config::ModConfig;
use crate::game::GameBridge;
use crate::net::{NetClient, NetEvent};
use crate::sync::RemotePlayers;

/// Ponto de entrada da thread do mod: nunca deixa um pânico escapar.
pub fn run_guarded() {
    let _guard = crate::logging::init();
    info!(version = env!("CARGO_PKG_VERSION"), "hlmp-mod carregado");
    match std::panic::catch_unwind(run) {
        Ok(Ok(())) => info!("hlmp-mod finalizado"),
        Ok(Err(e)) => error!("hlmp-mod finalizado com erro: {e:#}"),
        Err(_) => error!("hlmp-mod entrou em pânico"),
    }
}

fn run() -> Result<()> {
    let dir = crate::data_dir().context("diretório de dados indisponível")?;
    let config = ModConfig::load(&dir)?;
    let ticket = crate::ticket::take(&dir)?;
    let net = NetClient::start(ticket);
    let mut bridge = make_bridge(&config);
    let reason = sync_loop(bridge.as_mut(), &net, &config, &AtomicBool::new(false));
    info!(%reason, "sessão encerrada");
    net.shutdown();
    Ok(())
}

#[cfg(windows)]
fn make_bridge(config: &ModConfig) -> Box<dyn GameBridge> {
    use std::sync::Arc;

    // O GObjects só fica completo depois que o jogo carrega; tentamos por até 2 minutos.
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match crate::ue::Engine::init(config) {
            Ok(engine) => {
                // SAFETY: endereço validado em `Engine::init`.
                if let Err(e) = unsafe { crate::ue::hooks::install(engine.process_event) } {
                    warn!("hook de ProcessEvent falhou (sem tarefas na game thread): {e:#}");
                }
                return Box::new(crate::game::ue_bridge::UeBridge::new(Arc::new(engine)));
            }
            Err(e) if Instant::now() < deadline => {
                warn!("engine ainda não disponível: {e:#}");
                std::thread::sleep(Duration::from_secs(3));
            }
            Err(e) => {
                error!("engine não localizada; modo somente-log: {e:#}");
                return Box::new(crate::game::LogOnlyBridge);
            }
        }
    }
}

#[cfg(not(windows))]
fn make_bridge(_config: &ModConfig) -> Box<dyn GameBridge> {
    Box::new(crate::game::LogOnlyBridge)
}

/// Loop de sincronização. Retorna o motivo do fim (desconexão ou `stop`).
pub fn sync_loop(
    bridge: &mut dyn GameBridge,
    net: &NetClient,
    config: &ModConfig,
    stop: &AtomicBool,
) -> String {
    let period = Duration::from_secs_f64(1.0 / f64::from(config.sync_rate.max(1)));
    let mut remotes = RemotePlayers::new(Duration::from_millis(config.interpolation_delay_ms));
    let mut seq: u32 = 0;
    let nickname_of = |remotes: &RemotePlayers, id: PlayerId| {
        remotes
            .get(id)
            .map(|p| p.info.nickname.clone())
            .unwrap_or_else(|| format!("#{id}"))
    };

    loop {
        let tick_start = Instant::now();
        if stop.load(Ordering::Relaxed) {
            return "interrompido".into();
        }

        for event in net.poll() {
            match event {
                NetEvent::Connected(welcome) => {
                    for p in &welcome.players {
                        remotes.upsert(p.clone());
                        bridge.on_player_joined(p);
                    }
                    bridge.show_message(&format!("{} — {}", welcome.server_name, welcome.motd));
                }
                NetEvent::Message(msg) => match msg {
                    ServerMessage::PlayerJoined(info) => {
                        bridge.show_message(&format!("{} entrou", info.nickname));
                        bridge.on_player_joined(&info);
                        remotes.upsert(info);
                    }
                    ServerMessage::PlayerLeft { player_id } => {
                        let name = nickname_of(&remotes, player_id);
                        remotes.remove(player_id);
                        bridge.on_player_left(player_id);
                        bridge.show_message(&format!("{name} saiu"));
                    }
                    ServerMessage::PlayerUpdated(info) => remotes.upsert(info),
                    ServerMessage::Chat { from, text } => {
                        let name = nickname_of(&remotes, from);
                        bridge.show_message(&format!("{name}: {text}"));
                    }
                    ServerMessage::Notice { text } => bridge.show_message(&text),
                    ServerMessage::Kicked { reason } => {
                        bridge.show_message(&format!("Removido do servidor: {reason}"));
                    }
                    ServerMessage::Welcome(_)
                    | ServerMessage::Rejected(_)
                    | ServerMessage::Status(_) => {}
                },
                NetEvent::Snapshot(snapshot) => remotes.apply_snapshot(&snapshot, Instant::now()),
                NetEvent::Disconnected(reason) => {
                    for id in remotes.ids() {
                        bridge.on_player_left(id);
                    }
                    remotes.clear();
                    bridge.show_message(&format!("Desconectado: {reason}"));
                    return reason;
                }
            }
        }

        if let Some(mut state) = bridge.local_state() {
            seq = seq.wrapping_add(1);
            state.seq = seq;
            net.send_state(state);
        }
        for (id, state) in remotes.sample(Instant::now()) {
            bridge.apply_remote(id, &state);
        }

        if let Some(rest) = period.checked_sub(tick_start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}
