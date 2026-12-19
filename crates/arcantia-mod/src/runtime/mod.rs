//! Orquestração do mod: logs → ticket → rede → engine → bootstrap → sincronização.
//!
//! - [`bootstrap`]: máquina de estados (pura) que leva o jogador do menu ao mundo do servidor;
//! - [`net`]: cliente QUIC (stream de controle + datagramas) em uma thread tokio própria,
//!   com reconexão automática ([`reconnect`]);
//! - [`world`]: detecção de troca de mapa (bonecos recriados no mundo novo).
//!
//! Toda mensagem do servidor é tratada no `match` de [`Client::on_message`]. O runtime nunca
//! chama `ue::*`: tudo passa por [`GameBridge`].

pub mod bootstrap;
pub mod net;
pub mod reconnect;
pub mod world;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use arcantia_protocol::handoff::ModStage;
use arcantia_protocol::{
    Actor, EntityKind, MovementMode, PlayerId, PlayerState, SavedTransform, ServerMessage,
    SpellInfo, SpellKind, Target, Vec3, Vitals, Weather, Welcome,
};
use tracing::{debug, error, info, warn};

use self::bootstrap::{Action, Bootstrap, WorldPhase};
use self::net::{NetClient, NetEvent, NetOptions};
use self::reconnect::Backoff;
use self::world::{WorldTracker, WorldTransition};
use crate::diagnostics::Calibration;
use crate::game::{GameBridge, SpellVisual};
use crate::handoff::config::ModConfig;
use crate::handoff::status::{FileReporter, Reporter};
use crate::hud::{
    ConnectionState, Hud, HudCommand, InteractAction, InteractHint, Nameplate, NoticeKind,
    PlateKind,
};
use crate::sync::RemotePlayers;
use crate::sync::clock::{self, WorldClock};
use crate::sync::entities::RemoteEntities;
use crate::sync::loadout;
use crate::sync::map::{self, MapOp, ServerMap};
use crate::sync::spells::{
    CastGate, CastTarget, LocalCast, SpellBook, aimed_target, protocol_target,
};

/// Altura (cm) do nome acima da posição do personagem (a posição é a do centro da cápsula).
const NAMEPLATE_HEIGHT: f32 = 110.0;
/// Intervalo entre tentativas de bloquear o save local / conferir o bloqueio.
const SAVE_CHECK_INTERVAL: Duration = Duration::from_secs(30);
/// Quanto o jogo leva para carregar os feitiços na varinha.
const LOADOUT_SETTLE: Duration = Duration::from_secs(2);
/// Intervalo entre tentativas de aplicar travas e feitiços.
const LOADOUT_RETRY: Duration = Duration::from_secs(5);
/// Intervalo entre tentativas de aplicar o clima depois de uma falha.
const WEATHER_RETRY: Duration = Duration::from_secs(30);

/// Ponto de entrada da thread do mod: nunca deixa um pânico escapar.
pub fn run_guarded() {
    let _guard = crate::logging::init();
    info!(
        version = env!("CARGO_PKG_VERSION"),
        "arcantia-mod carregado"
    );
    #[cfg(all(windows, feature = "dev-console"))]
    crate::ue::console::spawn();
    let reporter = crate::data_dir().map(|d| FileReporter::new(&d));
    if let Some(r) = &reporter {
        r.stage(ModStage::Loaded, "Mod carregado no jogo");
    }
    let result = std::panic::catch_unwind(|| run(reporter.as_ref()));
    let (stage, message) = match result {
        Ok(Ok(())) => (ModStage::Finished, "Sessão encerrada".to_owned()),
        Ok(Err(e)) => {
            error!("arcantia-mod finalizado com erro: {e:#}");
            (ModStage::Error, format!("{e:#}"))
        }
        Err(_) => {
            error!("arcantia-mod entrou em pânico");
            (
                ModStage::Error,
                "erro interno do mod (veja mod.log)".to_owned(),
            )
        }
    };
    if let Some(r) = &reporter {
        r.stage(stage, &message);
    }
}

fn run(reporter: Option<&FileReporter>) -> Result<()> {
    let dir = crate::data_dir().context("diretório de dados indisponível")?;
    let reporter: &dyn Reporter = match reporter {
        Some(r) => r,
        None => &crate::handoff::status::NullReporter,
    };
    let config = ModConfig::load(&dir)?;
    let ticket = crate::handoff::ticket::read(&dir)?;
    reporter.stage(
        ModStage::Connecting,
        &format!(
            "Conectando a {} como {}",
            ticket.server_address, ticket.username
        ),
    );
    let net = NetClient::start_with(ticket, net_options(&config));
    reporter.stage(ModStage::WaitingEngine, "Aguardando a engine do jogo");
    let mut bridge = make_bridge(&config);
    if config.diagnostics {
        run_diagnostics(bridge.as_mut(), &dir);
    }
    let reason = sync_loop(
        bridge.as_mut(),
        &net,
        &config,
        reporter,
        &AtomicBool::new(false),
    );
    info!(%reason, "sessão encerrada");
    net.shutdown();
    anyhow::ensure!(reason == "interrompido", "desconectado: {reason}");
    Ok(())
}

/// Opções de rede a partir do `mod.toml`.
pub fn net_options(config: &ModConfig) -> NetOptions {
    NetOptions {
        reconnect: config.reconnect,
        backoff: Backoff::new(
            Duration::from_secs(1),
            Duration::from_secs(30),
            config.reconnect_max_attempts,
        ),
    }
}

/// Autoteste: grava `logs/verificacao.toml`.
fn run_diagnostics(bridge: &mut dyn GameBridge, dir: &std::path::Path) {
    let Some(report) = bridge.run_diagnostics() else {
        warn!("diagnóstico indisponível (engine não localizada)");
        return;
    };
    if report.is_ok() {
        info!(build = %report.game_build, "verificação passou: endereços conferidos");
    } else {
        for p in &report.problems {
            warn!(problema = %p, "verificação");
        }
    }
    let path = dir.join("logs").join(crate::diagnostics::REPORT_FILE_NAME);
    match report.to_toml() {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, text) {
                warn!("não foi possível gravar {}: {e}", path.display());
            } else {
                info!(path = %path.display(), "relatório de verificação gravado");
            }
        }
        Err(e) => warn!("relatório de verificação: {e}"),
    }
}

#[cfg(windows)]
fn make_bridge(config: &ModConfig) -> Box<dyn GameBridge> {
    use std::sync::Arc;

    // O GObjects só fica completo depois que o jogo carrega (a primeira execução ainda compila
    // shaders); tentamos por até 5 minutos.
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        match crate::ue::Engine::init(config) {
            Ok(engine) => {
                // SAFETY: endereço validado em `Engine::init`.
                if let Err(e) = unsafe { crate::ue::hooks::install(engine.process_event) } {
                    warn!("hook de ProcessEvent falhou (sem tarefas na game thread): {e:#}");
                }
                return Box::new(crate::game::ue_bridge::UeBridge::new(
                    Arc::new(engine),
                    config.clone(),
                ));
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

/// Executa as ações pedidas pelo bootstrap.
fn perform(
    actions: Vec<Action>,
    bridge: &mut dyn GameBridge,
    net: &NetClient,
    boot: &mut Bootstrap,
    reporter: &dyn Reporter,
) {
    let mut queue = actions;
    while !queue.is_empty() {
        let mut next = Vec::new();
        for action in queue {
            match action {
                Action::StartWorld => {
                    if let Err(e) = bridge.start_world() {
                        warn!("não foi possível carregar o mundo (nova tentativa a seguir): {e:#}");
                        reporter.stage(ModStage::EnteringWorld, &format!("Aguardando o jogo: {e}"));
                        boot.on_request_failed(Instant::now());
                    }
                }
                Action::OpenCreator => {
                    if let Err(e) = bridge.open_creator() {
                        warn!("não foi possível abrir o criador (nova tentativa a seguir): {e:#}");
                        boot.on_request_failed(Instant::now());
                    }
                }
                Action::ApplyCharacter(character) => {
                    if let Err(e) = bridge.apply_character(&character) {
                        warn!("falha ao aplicar o personagem do servidor: {e:#}");
                    }
                }
                Action::CaptureLook => {
                    let look = bridge.capture_look();
                    next.extend(boot.on_captured(look, Instant::now()));
                }
                Action::SubmitLook(c) => net.submit_look(c.gender, c.look),
                Action::Status(stage, message) => reporter.stage(stage, &message),
            }
        }
        queue = next;
    }
}

/// Estado do cliente durante a sessão.
struct Client<'a> {
    bridge: &'a mut dyn GameBridge,
    net: &'a NetClient,
    config: &'a ModConfig,
    reporter: &'a dyn Reporter,
    remotes: RemotePlayers,
    entities: RemoteEntities,
    boot: Bootstrap,
    hud: Hud,
    spells: SpellBook,
    gate: CastGate,
    clock: WorldClock,
    world: WorldTracker,
    /// Mapa do servidor (objetos, regras nativas, viagem rápida, zona, exportação).
    map: ServerMap,
    /// Teleporte do servidor em andamento: destino e quando. As posições locais só voltam a ser
    /// enviadas quando o personagem chega (ver [`map::teleport_settled`]).
    teleport_hold: Option<(Vec3, Instant)>,
    seq: u32,
    /// Travas do jogo que o servidor libera.
    game_unlocks: Vec<String>,
    /// Travas e feitiços a aplicar (entrada, mapa novo, nível novo) e desde quando tentar.
    loadout_at: Option<Instant>,
    /// Espaços da barra de feitiços que o mod já preencheu.
    equipped: usize,
    /// O próximo pacote vem de um nível novo: deixar o jogo avisar.
    announce: bool,
    /// Carregar os feitiços dispara os mesmos eventos de um lançamento: ignorar até aqui.
    ignore_casts_until: Option<Instant>,
    pvp: bool,
    /// Vida do jogador local segundo o servidor.
    vitals: Option<Vitals>,
    /// Vida dos outros jogadores (barra sobre a cabeça).
    player_vitals: std::collections::HashMap<PlayerId, Vitals>,
    local_id: Option<PlayerId>,
    nickname: String,
    level: u32,
    last_local: Option<PlayerState>,
    capture: bool,
    connected_once: bool,
    calibration: Option<Calibration>,
    save_protected: bool,
    last_save_check: Option<Instant>,
    last_clock_check: Option<Instant>,
    applied_weather: Option<Weather>,
    last_weather_attempt: Option<Instant>,
    applied_frozen: Option<bool>,
    /// O autoteste já rodou com o personagem no mundo (testa também `K2_GetActorLocation`).
    diagnosed_in_world: bool,
}

impl<'a> Client<'a> {
    fn new(
        bridge: &'a mut dyn GameBridge,
        net: &'a NetClient,
        config: &'a ModConfig,
        reporter: &'a dyn Reporter,
    ) -> Self {
        let delay = Duration::from_millis(config.interpolation_delay_ms);
        Self {
            bridge,
            net,
            config,
            reporter,
            remotes: RemotePlayers::new(delay),
            entities: RemoteEntities::new(delay),
            boot: Bootstrap::new(config.auto_enter_world),
            hud: Hud::new(config.key_bindings()),
            spells: SpellBook::default(),
            gate: CastGate::default(),
            clock: WorldClock::default(),
            world: WorldTracker::default(),
            map: ServerMap::new(),
            teleport_hold: None,
            seq: 0,
            game_unlocks: Vec::new(),
            loadout_at: None,
            equipped: 0,
            announce: false,
            ignore_casts_until: None,
            pvp: false,
            vitals: None,
            player_vitals: std::collections::HashMap::new(),
            local_id: None,
            nickname: String::new(),
            level: 0,
            last_local: None,
            capture: false,
            connected_once: false,
            calibration: config.calibration_log.then(Calibration::default),
            save_protected: false,
            last_save_check: None,
            last_clock_check: None,
            applied_weather: None,
            last_weather_attempt: None,
            applied_frozen: None,
            diagnosed_in_world: false,
        }
    }

    /// Nome legível de um jogador.
    fn player_name(&self, id: PlayerId) -> String {
        if Some(id) == self.local_id {
            return self.nickname.clone();
        }
        self.remotes
            .get(id)
            .map(|p| p.info.nickname.clone())
            .unwrap_or_else(|| format!("#{id}"))
    }

    fn actor_name(&self, actor: Actor) -> String {
        match actor {
            Actor::Player(id) if Some(id) == self.local_id => "você".into(),
            Actor::Player(id) => self.player_name(id),
            Actor::Entity(id) => self
                .entities
                .get(id)
                .map(|e| e.info.name.clone())
                .unwrap_or_else(|| format!("criatura #{id}")),
        }
    }

    fn is_local(&self, actor: Actor) -> bool {
        matches!(actor, Actor::Player(id) if Some(id) == self.local_id)
    }

    fn actor_position(&self, actor: Actor) -> Option<Vec3> {
        match actor {
            Actor::Player(id) if Some(id) == self.local_id => self.last_local.map(|s| s.position),
            Actor::Player(id) => self.remotes.position(id),
            Actor::Entity(id) => self.entities.get(id).map(|e| e.position()),
        }
    }

    fn spell_label(&self, spell: &str) -> String {
        self.spells
            .by_id(spell)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| spell.to_owned())
    }

    /// Entrou (ou reentrou) no servidor.
    fn on_connected(&mut self, welcome: Welcome, now: Instant) {
        self.reporter.connected();
        self.reporter.stage(
            ModStage::Connected,
            &format!(
                "Conectado a {} como {}",
                welcome.server_name, welcome.nickname
            ),
        );
        let reconnect = self.connected_once;
        self.connected_once = true;
        self.local_id = Some(welcome.player_id);
        self.nickname = welcome.nickname.clone();
        self.level = welcome.level;
        // Relógio de reprodução no tempo do servidor (recomeça a cada sessão).
        self.remotes.set_tick_rate(welcome.tick_rate);
        self.entities.set_tick_rate(welcome.tick_rate);

        if reconnect {
            // Reconciliação (#28): quem sumiu perde o boneco; entidades serão reenviadas.
            for id in self.remotes.reconcile(&welcome.players) {
                self.bridge.on_player_left(id);
            }
            for id in self.entities.ids() {
                self.bridge.on_entity_despawned(id);
            }
            self.entities.clear();
            // O servidor reenvia os objetos do mapa, a viagem rápida e a zona.
            for actor in self.map.clear() {
                self.bridge.destroy_map_actor(actor);
            }
            self.hud.set_destinations(Vec::new());
            self.teleport_hold = None;
            self.hud.system("Reconectado ao servidor", now);
            self.hud.notify("Reconectado", NoticeKind::Good, now);
        } else {
            for p in &welcome.players {
                self.remotes.upsert(p.clone());
            }
            self.hud
                .system(&format!("{} — {}", welcome.server_name, welcome.motd), now);
            self.bridge
                .show_message(&format!("{} — {}", welcome.server_name, welcome.motd));
        }
        for p in &welcome.players {
            self.bridge.on_player_joined(p);
        }
        let pvp = format!(
            "Modo de combate: {} — {}",
            welcome.rules.pvp.label(),
            welcome.rules.pvp.description()
        );
        self.bridge.show_message(&pvp);
        self.hud.system(&pvp, now);
        self.hud
            .set_server(&welcome.server_name, welcome.rules.pvp.label());
        self.hud.set_connection(ConnectionState::Connected);
        self.hud.set_player_name(&welcome.nickname);
        self.hud.set_vitals(welcome.vitals);
        self.hud.set_progress(welcome.level, welcome.experience);
        self.hud.set_item_names(&welcome.items);
        self.hud.set_inventory(welcome.inventory.clone());
        self.spells = SpellBook::new(welcome.spells.clone());
        self.gate.clear();
        self.game_unlocks = welcome.game_unlocks;
        self.loadout_at = Some(now);
        self.pvp = welcome.rules.pvp.allows_player_damage();
        self.vitals = Some(welcome.vitals);
        self.clock.update(welcome.world_time, now);
        self.last_clock_check = None;
        self.applied_weather = None;
        self.applied_frozen = None;
        self.boot.on_welcome(welcome.character);
    }

    /// Trata uma mensagem do servidor. **Toda variante nova entra aqui.**
    fn on_message(&mut self, msg: ServerMessage, actions: &mut Vec<Action>, now: Instant) {
        match msg {
            ServerMessage::PlayerJoined(info) => {
                self.hud.system(&format!("{} entrou", info.nickname), now);
                self.hud
                    .notify(format!("{} entrou", info.nickname), NoticeKind::Info, now);
                self.bridge
                    .show_message(&format!("{} entrou", info.nickname));
                self.bridge.on_player_joined(&info);
                self.remotes.upsert(info);
            }
            ServerMessage::PlayerLeft { player_id } => {
                let name = self.player_name(player_id);
                self.remotes.remove(player_id);
                self.player_vitals.remove(&player_id);
                self.bridge.on_player_left(player_id);
                self.bridge.show_message(&format!("{name} saiu"));
                self.hud.system(&format!("{name} saiu"), now);
                self.hud
                    .notify(format!("{name} saiu"), NoticeKind::Info, now);
            }
            ServerMessage::PlayerUpdated(info) => {
                self.bridge.on_player_joined(&info);
                self.remotes.upsert(info);
            }
            ServerMessage::Chat { from, text } => {
                let name = self.player_name(from);
                self.bridge.show_message(&format!("{name}: {text}"));
                self.hud.chat(&name, &text, now);
            }
            ServerMessage::ChatHistory(entries) => self.hud.chat_history(&entries, now),
            // --- v6: mapa do servidor (`sync::map`) ---
            ServerMessage::MapObjectsSpawned(list) => self.map.spawned(list),
            ServerMessage::MapObjectsDespawned(ids) => self.map.despawned(&ids),
            ServerMessage::MapObjectChanged { object, state } => {
                if !self.map.changed(object, state) {
                    debug!(object, ?state, "estado de objeto do mapa desconhecido");
                }
            }
            ServerMessage::NativeRules(rules) => {
                if self.map.set_rules(rules) {
                    info!(
                        regras = self.map.rules().len(),
                        "regras nativas do servidor recebidas"
                    );
                    self.bridge.set_native_rules(self.map.rules());
                }
            }
            ServerMessage::Waypoints(list) => {
                self.map.set_waypoints(list);
                self.hud.set_destinations(self.map.travel_destinations());
            }
            ServerMessage::Teleported {
                position,
                yaw,
                reason,
            } => self.on_teleported(position, yaw, &reason, now),
            ServerMessage::ZoneChanged(zone) => {
                if let Some(change) = self.map.set_zone(zone) {
                    self.hud.zone_changed(&change, now);
                }
            }
            ServerMessage::MapExportRequest { request, radius } => {
                let radius = self.map.begin_export(request, radius);
                info!(
                    request,
                    radius, "o editor do mapa pediu os objetos nativos em volta"
                );
                if !self.bridge.begin_native_scan(radius) {
                    warn!("varredura de objetos nativos indisponível: exportação vazia");
                    self.map.export_scanned(Vec::new(), None);
                }
            }
            ServerMessage::Notice { text } => {
                self.bridge.show_message(&text);
                self.hud.system(&text, now);
                self.hud.notify(text, NoticeKind::Warn, now);
            }
            ServerMessage::Kicked { reason } => {
                let text = format!("Removido do servidor: {reason}");
                self.bridge.show_message(&text);
                self.hud.system(&text, now);
                self.hud.notify(text, NoticeKind::Bad, now);
            }
            ServerMessage::LookSaved { gender, look } => {
                actions.extend(self.boot.on_look_saved(gender, look));
            }
            ServerMessage::LookRejected { reason } => {
                actions.extend(self.boot.on_look_rejected(&reason, now));
            }
            ServerMessage::ExperienceGained {
                amount,
                total,
                level,
                reason,
            } => {
                let text = format!("+{amount} XP ({reason})");
                self.bridge
                    .show_message(&format!("{text} — nível {level}, total {total}"));
                self.hud.notify(text, NoticeKind::Good, now);
                if level > self.level {
                    self.hud.notify(
                        format!("Você subiu para o nível {level}!"),
                        NoticeKind::Good,
                        now,
                    );
                    self.loadout_at = Some(now);
                    self.announce = true;
                }
                self.level = level;
                self.hud.set_progress(level, total);
            }
            // --- v3 ---
            ServerMessage::SpellCast {
                caster,
                spell,
                target,
            } => self.on_spell_cast(caster, &spell, target),
            ServerMessage::SpellRejected { spell, reason } => {
                let name = self.spell_label(&spell);
                self.hud
                    .notify(format!("{name}: {reason}"), NoticeKind::Warn, now);
            }
            ServerMessage::Damaged(event) => {
                self.apply_vitals(event.target, event.vitals);
                if let Some(source @ Actor::Entity(_)) = event.source {
                    self.bridge.on_attack(source);
                }
                let amount = event.amount.round();
                if self.is_local(event.target) {
                    let by = event
                        .source
                        .map(|s| format!(" ({})", self.actor_name(s)))
                        .unwrap_or_default();
                    self.hud
                        .notify(format!("-{amount} de vida{by}"), NoticeKind::Bad, now);
                } else if event.source.is_some_and(|s| self.is_local(s)) {
                    let name = self.actor_name(event.target);
                    self.hud
                        .notify(format!("{amount} de dano em {name}"), NoticeKind::Good, now);
                }
            }
            ServerMessage::VitalsChanged { actor, vitals } => self.apply_vitals(actor, vitals),
            ServerMessage::Died { actor, killer } => {
                let by = killer
                    .map(|k| format!(" por {}", self.actor_name(k)))
                    .unwrap_or_default();
                if self.is_local(actor) {
                    self.hud.set_dead(true);
                    self.hud
                        .notify(format!("Você foi derrotado{by}"), NoticeKind::Bad, now);
                } else {
                    if let Actor::Entity(id) = actor
                        && let Some(e) = self.entities.get(id)
                    {
                        let max_health = e.info.vitals.max_health;
                        self.entities.set_vitals(
                            id,
                            Vitals {
                                health: 0.0,
                                max_health,
                            },
                        );
                    }
                    self.bridge.set_vitals(
                        actor,
                        Vitals {
                            health: 0.0,
                            max_health: 1.0,
                        },
                    );
                    let name = self.actor_name(actor);
                    let kind = if killer.is_some_and(|k| self.is_local(k)) {
                        NoticeKind::Good
                    } else {
                        NoticeKind::Info
                    };
                    self.hud
                        .notify(format!("{name} foi derrotado{by}"), kind, now);
                }
            }
            ServerMessage::Respawned {
                player_id,
                position,
                yaw,
                vitals,
            } => {
                if Some(player_id) == self.local_id {
                    if let Err(e) = self.bridge.teleport_local(position, yaw) {
                        warn!("não foi possível reaparecer no ponto do servidor: {e:#}");
                    }
                    self.apply_vitals(Actor::Player(player_id), vitals);
                    self.hud.set_dead(false);
                    self.hud.notify("Você reapareceu", NoticeKind::Good, now);
                } else {
                    self.bridge.set_vitals(Actor::Player(player_id), vitals);
                }
            }
            ServerMessage::EntitiesSpawned(list) => {
                for info in list {
                    if self.entities.spawn(info.clone(), now) {
                        self.bridge.on_entity_spawned(&info);
                    } else {
                        warn!(entity = info.entity, "limite de entidades atingido");
                    }
                }
            }
            ServerMessage::EntitiesDespawned(ids) => {
                for id in ids {
                    if self.entities.despawn(id).is_some() {
                        self.bridge.on_entity_despawned(id);
                    }
                }
            }
            ServerMessage::Inventory(inventory) => self.hud.set_inventory(inventory),
            ServerMessage::ItemsReceived {
                items,
                gold,
                reason,
            } => {
                let mut parts: Vec<String> = items
                    .iter()
                    .map(|s| format!("{}× {}", s.quantity, self.hud.item_name(&s.item)))
                    .collect();
                if gold > 0 {
                    parts.push(format!("{gold} ouro"));
                }
                if !parts.is_empty() {
                    self.hud.notify(
                        format!("Recebido: {} ({reason})", parts.join(", ")),
                        NoticeKind::Good,
                        now,
                    );
                }
            }
            ServerMessage::Dialogue(dialogue) => self.hud.open_dialogue(dialogue),
            ServerMessage::PurchaseCompleted {
                item,
                quantity,
                total_price,
            } => {
                let name = self.hud.item_name(&item);
                self.hud.notify(
                    format!("Comprado: {quantity}× {name} por {total_price} ouro"),
                    NoticeKind::Good,
                    now,
                );
            }
            ServerMessage::PurchaseRejected { reason } => {
                self.hud
                    .notify(format!("Compra recusada: {reason}"), NoticeKind::Bad, now);
            }
            ServerMessage::WorldTime(time) => {
                if self.clock.weather() != Some(time.weather) {
                    self.hud.notify(
                        format!("Clima: {}", time.weather.label()),
                        NoticeKind::Info,
                        now,
                    );
                }
                self.clock.update(time, now);
                self.last_clock_check = None;
            }
            ServerMessage::Welcome(_) | ServerMessage::Rejected(_) | ServerMessage::Status(_) => {}
        }
    }

    /// O servidor mudou o jogador de lugar: move o personagem já e segura o envio de posições
    /// até ele chegar (o teleporte longo do jogo espera o chão carregar).
    fn on_teleported(&mut self, position: Vec3, yaw: f32, reason: &str, now: Instant) {
        if !position.is_finite() || !yaw.is_finite() {
            warn!(?position, yaw, "teleporte do servidor com posição inválida");
            return;
        }
        info!(?position, yaw, reason, "teleporte do servidor");
        if let Err(e) = self.bridge.teleport_local(position, yaw) {
            warn!("não foi possível aplicar o teleporte do servidor: {e:#}");
        }
        self.teleport_hold = Some((position, now));
        self.boot.set_position(SavedTransform { position, yaw });
        if !reason.is_empty() {
            self.hud.notify(reason.to_owned(), NoticeKind::Info, now);
        }
    }

    /// Objetos do mapa: respostas das criações, fila com orçamento por tick e estados.
    fn sync_map_objects(&mut self) {
        for result in self.bridge.poll_map_spawns() {
            self.map.spawn_finished(result);
        }
        let mut spawns = Vec::new();
        for op in self.map.tick(self.config.map_spawns_per_tick) {
            match op {
                MapOp::Spawn(request) => spawns.push(request),
                MapOp::Destroy(actor) => self.bridge.destroy_map_actor(actor),
                MapOp::State(actor, kind) => self.bridge.apply_map_state(actor, &kind),
            }
        }
        if !spawns.is_empty() {
            self.bridge.spawn_map_objects(&spawns);
        }
    }

    /// Exportação do mapa do jogo: resultado da varredura e envio em pedaços.
    fn sync_map_export(&mut self) {
        if self.map.export_scanning()
            && let Some(candidates) = self.bridge.poll_native_scan()
        {
            let origin = self.last_local.map(|s| s.position);
            self.map.export_scanned(candidates, origin);
        }
        for chunk in self.map.export_chunks(map::EXPORT_CHUNKS_PER_TICK) {
            if chunk.done {
                info!(
                    request = chunk.request,
                    "exportação do mapa do jogo enviada"
                );
            }
            self.net
                .map_export(chunk.request, chunk.objects, chunk.done);
        }
    }

    fn apply_vitals(&mut self, actor: Actor, vitals: Vitals) {
        if self.is_local(actor) {
            self.vitals = Some(vitals);
            self.hud.set_vitals(vitals);
            self.bridge.set_local_vitals(vitals);
            return;
        }
        match actor {
            Actor::Entity(id) => self.entities.set_vitals(id, vitals),
            Actor::Player(id) => {
                self.player_vitals.insert(id, vitals);
            }
        }
        self.bridge.set_vitals(actor, vitals);
    }

    /// Abre no jogo o que o servidor liberou e equipa os feitiços do nível do personagem.
    fn sync_loadout(&mut self, now: Instant) {
        if self.loadout_at.is_none_or(|at| now < at) {
            return;
        }
        let locks = self.bridge.game_locks();
        if locks.is_empty() && self.game_unlocks.iter().any(|u| u == "*") {
            self.loadout_at = Some(now + LOADOUT_RETRY);
            return;
        }
        let mut loadout = loadout::build(
            &self.spells,
            self.level,
            &self.game_unlocks,
            &locks,
            self.equipped,
        );
        loadout.announce = std::mem::take(&mut self.announce);
        self.ignore_casts_until = Some(now + LOADOUT_SETTLE);
        match self.bridge.apply_loadout(&loadout) {
            Ok(()) => {
                self.equipped += loadout.slots.len();
                self.loadout_at = None;
                if let Some(vitals) = self.vitals {
                    self.bridge.set_local_vitals(vitals);
                }
            }
            Err(e) => {
                warn!("travas e feitiços não aplicados (nova tentativa a seguir): {e:#}");
                self.loadout_at = Some(now + LOADOUT_RETRY);
            }
        }
    }

    /// Alvo do feitiço: o que o jogo travou ou, sem isso, quem está na mira.
    fn cast_target(&self, spell: &SpellInfo, cast: &LocalCast) -> CastTarget {
        let locked = matches!(cast.target, CastTarget::Player(_) | CastTarget::Entity(_));
        let (false, SpellKind::Damage, Some(aim), Some(local)) =
            (locked, spell.kind, cast.aim, self.last_local)
        else {
            return cast.target;
        };
        let players = self
            .remotes
            .ids()
            .into_iter()
            .filter(|_| self.pvp)
            .filter_map(|id| Some((CastTarget::Player(id), self.remotes.position(id)?)));
        let entities = self
            .entities
            .iter()
            .filter(|e| e.info.attackable && !e.is_dead())
            .map(|e| (CastTarget::Entity(e.info.entity), e.position()));
        aimed_target(local.position, aim, spell.range, players.chain(entities))
    }

    /// Feitiço lançado por alguém por perto: só o efeito visual.
    fn on_spell_cast(&mut self, caster: Actor, spell: &str, target: Target) {
        if self.is_local(caster) || !self.config.spell_effects {
            return; // o jogo já desenhou o nosso
        }
        self.bridge.on_attack(caster);
        let Some(info) = self.spells.by_id(spell) else {
            debug!(spell, "feitiço desconhecido no SpellCast");
            return;
        };
        let target_position = match target {
            Target::Caster => self.actor_position(caster),
            Target::Player(id) => self.actor_position(Actor::Player(id)),
            Target::Entity(id) => self.actor_position(Actor::Entity(id)),
            Target::Point(p) => Some(p),
        };
        let visual = SpellVisual {
            caster,
            effect: info.effect.clone(),
            target,
            target_position,
        };
        self.bridge.play_spell_effect(&visual);
    }

    /// Feitiços do jogador local → servidor (#19).
    fn report_local_casts(&mut self, now: Instant) {
        let loading = self.ignore_casts_until.is_some_and(|until| now < until);
        for cast in self.bridge.poll_local_casts() {
            if !self.config.report_spells || loading {
                continue;
            }
            let Some(spell) = self.spells.resolve(&cast.game_spell) else {
                debug!(game_spell = %cast.game_spell, "feitiço do jogo sem correspondente no servidor");
                continue;
            };
            let Some(target) = protocol_target(spell, self.cast_target(spell, &cast)) else {
                debug!(spell = %spell.id, "feitiço de dano sem alvo: não relatado");
                continue;
            };
            if !self.gate.allow(spell, now) {
                continue;
            }
            self.net.cast_spell(spell.id.clone(), target);
        }
    }

    /// Hora do dia e clima do servidor (#27).
    fn sync_world_time(&mut self, now: Instant) {
        if !self.config.sync_world_time {
            return;
        }
        if let Some(weather) = self.clock.weather()
            && self.applied_weather != Some(weather)
            && self
                .last_weather_attempt
                .is_none_or(|t| now.saturating_duration_since(t) >= WEATHER_RETRY)
        {
            self.last_weather_attempt = Some(now);
            match self.bridge.set_weather(weather) {
                Ok(()) => self.applied_weather = Some(weather),
                Err(e) => warn!("clima do servidor não aplicado: {e:#}"),
            }
        }
        if self
            .last_clock_check
            .is_some_and(|t| now.saturating_duration_since(t) < clock::CHECK_INTERVAL)
        {
            return;
        }
        self.last_clock_check = Some(now);
        let Some(server_hour) = self.clock.hour_at(now) else {
            return;
        };
        let frozen = self.clock.frozen();
        let frozen_changed = self.applied_frozen != Some(frozen);
        let target = match self.bridge.game_hour() {
            Some(game_hour) => clock::correction(server_hour, game_hour),
            None => return,
        };
        if target.is_some() || frozen_changed {
            match self.bridge.set_game_time(server_hour, frozen) {
                Ok(()) => self.applied_frozen = Some(frozen),
                Err(e) => warn!("hora do servidor não aplicada: {e:#}"),
            }
        }
    }

    /// Bloqueia o save local e confere periodicamente.
    fn protect_save(&mut self, phase: WorldPhase, now: Instant) {
        if !self.config.block_local_saves || phase == WorldPhase::NotReady {
            return;
        }
        if self
            .last_save_check
            .is_some_and(|t| now.saturating_duration_since(t) < SAVE_CHECK_INTERVAL)
        {
            return;
        }
        self.last_save_check = Some(now);
        match self.bridge.protect_local_save() {
            Ok(true) => {
                if !self.save_protected {
                    info!("save local bloqueado durante a sessão");
                }
                self.save_protected = true;
            }
            Ok(false) => {
                if self.save_protected {
                    warn!("o bloqueio do save local foi removido pelo jogo; reaplicando");
                }
                self.save_protected = false;
            }
            Err(e) => debug!("bloqueio do save local ainda indisponível: {e:#}"),
        }
    }

    fn on_world_transition(&mut self, transition: WorldTransition) {
        match transition {
            WorldTransition::Unloaded => {
                info!("mundo descarregado: bonecos serão recriados no próximo mapa");
                self.bridge.on_world_unloaded();
                self.map.world_unloaded();
                self.save_protected = false;
                self.last_save_check = None;
                self.applied_weather = None;
                self.applied_frozen = None;
                self.last_clock_check = None;
                // Voltar ao menu zera o jogo: a barra de feitiços precisa ser montada de novo.
                self.equipped = 0;
            }
            WorldTransition::Loaded => {
                info!("personagem local no mundo");
                // O jogo zera o bloqueio de save a cada mapa: reaplicar já.
                self.last_save_check = None;
                self.loadout_at = Some(Instant::now());
                if self.config.diagnostics
                    && !self.diagnosed_in_world
                    && let Some(dir) = crate::data_dir()
                {
                    // Segunda rodada, agora com o personagem: inclui o teste de ProcessEvent
                    // real (`K2_GetActorLocation` × memória).
                    self.diagnosed_in_world = true;
                    run_diagnostics(&mut *self.bridge, &dir);
                }
            }
        }
    }

    /// Sincronização por tick, depois que o personagem do servidor foi aplicado.
    fn sync_playing(&mut self, now: Instant) {
        if let Some(mut state) = self.bridge.local_state() {
            let holding = self.teleport_hold.is_some_and(|(target, since)| {
                !map::teleport_settled(target, Some(state.position), since, now)
            });
            if !holding {
                self.teleport_hold = None;
                self.seq = self.seq.wrapping_add(1);
                state.seq = self.seq;
                self.net.send_state(state);
            }
            self.last_local = Some(state);
            self.boot.set_position(SavedTransform {
                position: state.position,
                yaw: state.rotation.yaw,
            });
        } else {
            self.last_local = None;
        }
        if let Some(cal) = self.calibration.as_mut()
            && let Some(sample) = self.bridge.movement_sample()
        {
            let v = sample.velocity;
            let horizontal = (v.x * v.x + v.y * v.y).sqrt();
            let class = self
                .last_local
                .map(|s| s.movement)
                .unwrap_or(MovementMode::Idle);
            cal.record(sample.engine_mode, class, horizontal, v.z);
            if cal.due(now) {
                info!("{}", cal.report());
            }
        }
        let remote_states: Vec<(PlayerId, PlayerState)> = self.remotes.sample(now).collect();
        for (id, state) in &remote_states {
            self.bridge.apply_remote(*id, state);
        }
        let entity_states: Vec<_> = self.entities.sample(now).collect();
        for (id, state) in &entity_states {
            self.bridge.apply_entity(*id, state);
        }
        self.sync_loadout(now);
        self.report_local_casts(now);
        self.sync_world_time(now);
        self.sync_map_objects();

        // HUD: NPC ou objeto do mapa ao alcance (o mais perto), textos do mapa e nomes sobre a
        // cabeça.
        let local = self.last_local.map(|s| s.position);
        let hint = local.and_then(|p| self.interact_hint(p));
        self.hud.set_interact_hint(hint);
        let labels = local
            .map(|p| self.map.labels(p, self.config.map_label_distance))
            .unwrap_or_default();
        self.hud.set_map_labels(labels);
        let mut plates = Vec::new();
        if let Some(local) = local {
            let max = self.config.nameplate_distance;
            for (id, state) in &remote_states {
                if state.position.distance(local) <= max {
                    plates.push(Nameplate {
                        world: self.above_head(Actor::Player(*id), state.position),
                        text: self.player_name(*id),
                        kind: PlateKind::Player,
                        level: None,
                        health: self.player_vitals.get(id).map(|v| vitals_fraction(*v)),
                    });
                }
            }
            for (id, state) in &entity_states {
                if state.position.distance(local) > max {
                    continue;
                }
                if let Some(e) = self.entities.get(*id).filter(|e| !e.is_dead()) {
                    let (kind, level) = match e.info.kind {
                        EntityKind::Npc => (PlateKind::Npc, None),
                        EntityKind::Creature => (
                            PlateKind::Creature {
                                hostile: e.info.disposition
                                    == arcantia_protocol::Disposition::Hostile,
                            },
                            Some(e.info.level),
                        ),
                    };
                    plates.push(Nameplate {
                        world: self.above_head(Actor::Entity(*id), state.position),
                        text: e.info.name.clone(),
                        kind,
                        level,
                        health: Some(vitals_fraction(e.info.vitals)),
                    });
                }
            }
        }
        self.hud.set_nameplates(plates);
    }

    /// O que a tecla de interagir faz em `from`: o NPC ou o objeto do mapa mais perto.
    fn interact_hint(&self, from: Vec3) -> Option<InteractHint> {
        let max = self.config.interact_distance;
        let npc = self.entities.nearest_interactive(from, max).map(|e| {
            let distance = self
                .entities
                .get(e.entity)
                .map_or(max, |r| r.position().distance(from));
            (
                distance,
                InteractHint {
                    action: InteractAction::Npc(e.entity),
                    text: format!("Falar com {}", e.name),
                },
            )
        });
        let object = self.map.nearest_interactive(from, max).map(|m| {
            let travel = self.map.get(m.object).is_some_and(|s| {
                matches!(
                    s.info.kind,
                    arcantia_protocol::MapObjectKind::Waypoint { .. }
                )
            });
            (
                m.distance,
                InteractHint {
                    action: InteractAction::Object {
                        id: m.object,
                        travel,
                    },
                    text: m.text,
                },
            )
        });
        [npc, object]
            .into_iter()
            .flatten()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, hint)| hint)
    }

    /// Onde escrever o nome: acima da cabeça do boneco ou, sem boneco ainda, da posição dele.
    fn above_head(&self, actor: Actor, position: Vec3) -> Vec3 {
        self.bridge
            .head_position(actor)
            .unwrap_or_else(|| Vec3::new(position.x, position.y, position.z + NAMEPLATE_HEIGHT))
    }

    fn on_hud_commands(&mut self, commands: Vec<HudCommand>) {
        for cmd in commands {
            match cmd {
                HudCommand::SendChat(text) => self.net.chat(text),
                HudCommand::Interact(entity) => self.net.interact(entity),
                HudCommand::Buy { npc, item } => self.net.buy(npc, item, 1),
                HudCommand::Respawn => self.net.respawn(),
                HudCommand::InteractObject(object) => self.net.interact_object(object),
                HudCommand::TravelTo(waypoint) => self.net.travel_to(waypoint),
            }
        }
    }

    fn update_hud(&mut self, now: Instant) {
        for event in self.bridge.poll_input() {
            let cmds = self.hud.on_input(event, now);
            self.on_hud_commands(cmds);
        }
        let capture = self.hud.wants_capture();
        if capture != self.capture {
            self.capture = capture;
            self.bridge.set_text_capture(capture);
        }
        self.hud.prune(now);
        self.hud
            .set_players(self.remotes.infos().map(|p| p.nickname.clone()).collect());
        self.hud
            .set_clock(self.clock.hour_at(now).zip(self.clock.weather()));
        if self.config.hud {
            let frame = self.hud.frame(now);
            self.bridge.render_hud(&frame);
        }
    }

    /// Sessão encerrada de vez: limpa tudo.
    fn on_disconnected(&mut self, reason: &str) {
        for id in self.remotes.ids() {
            self.bridge.on_player_left(id);
        }
        for id in self.entities.ids() {
            self.bridge.on_entity_despawned(id);
        }
        self.remotes.clear();
        self.player_vitals.clear();
        self.entities.clear();
        for actor in self.map.clear() {
            self.bridge.destroy_map_actor(actor);
        }
        self.bridge.clear_remotes();
        self.bridge.show_message(&format!("Desconectado: {reason}"));
        self.hud
            .set_connection(ConnectionState::Disconnected(reason.to_owned()));
        if self.capture {
            self.capture = false;
            self.bridge.set_text_capture(false);
        }
        if self.config.hud {
            let frame = self.hud.frame(Instant::now());
            self.bridge.render_hud(&frame);
        }
        self.reporter
            .stage(ModStage::Error, &format!("Desconectado: {reason}"));
    }
}

/// Loop de sincronização. Retorna o motivo do fim (desconexão ou `stop`).
pub fn sync_loop(
    bridge: &mut dyn GameBridge,
    net: &NetClient,
    config: &ModConfig,
    reporter: &dyn Reporter,
    stop: &AtomicBool,
) -> String {
    let period = Duration::from_secs_f64(1.0 / f64::from(config.sync_rate.max(1)));
    let mut client = Client::new(bridge, net, config, reporter);

    loop {
        let tick_start = Instant::now();
        if stop.load(Ordering::Relaxed) {
            for actor in client.map.clear() {
                client.bridge.destroy_map_actor(actor);
            }
            client.bridge.clear_remotes();
            return "interrompido".into();
        }
        let now = Instant::now();

        let mut actions = Vec::new();
        for event in net.poll() {
            match event {
                NetEvent::Connected(welcome) => client.on_connected(*welcome, now),
                NetEvent::Message(msg) => client.on_message(*msg, &mut actions, now),
                NetEvent::Snapshot(snapshot) => client.remotes.apply_snapshot(&snapshot, now),
                NetEvent::Entities(snapshot) => client.entities.apply_snapshot(&snapshot, now),
                NetEvent::ConnectionLost {
                    reason,
                    retry_in,
                    attempt,
                } => {
                    warn!(%reason, attempt, "conexão perdida; tentando de novo");
                    client.hud.set_connection(ConnectionState::Reconnecting {
                        attempt,
                        retry_at: now + retry_in,
                    });
                    client
                        .hud
                        .notify(format!("Conexão perdida: {reason}"), NoticeKind::Warn, now);
                    client.reporter.stage(
                        ModStage::Connecting,
                        &format!("Conexão perdida ({reason}); reconectando..."),
                    );
                }
                NetEvent::Disconnected(reason) => {
                    client.on_disconnected(&reason);
                    return reason;
                }
            }
        }

        let phase = client.bridge.world_phase();
        if let Some(t) = client.world.update(phase) {
            client.on_world_transition(t);
        }
        if client.bridge.creator_finished() {
            info!("personagem confirmado no criador do jogo");
            client.boot.on_creator_finished();
        }
        actions.extend(client.boot.step(phase, now));
        perform(
            actions,
            client.bridge,
            net,
            &mut client.boot,
            client.reporter,
        );
        client.protect_save(phase, now);

        // Só sincroniza depois que o personagem do servidor foi aplicado.
        if client.boot.is_playing() {
            client.sync_playing(now);
        }
        // A exportação responde mesmo fora do mundo (vazia), para o editor não esperar à toa.
        client.sync_map_export();
        client.update_hud(now);
        client.bridge.end_tick();

        if let Some(rest) = period.checked_sub(tick_start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

/// Vida de 0 a 1 (barras do HUD).
fn vitals_fraction(v: Vitals) -> f32 {
    if v.is_dead() || v.max_health <= 0.0 {
        0.0
    } else {
        (v.health / v.max_health).clamp(0.0, 1.0)
    }
}
