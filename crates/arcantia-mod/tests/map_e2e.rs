//! Ponta a ponta sem o jogo, mapa do servidor (v6): o painel pede a exportação dos objetos
//! nativos em volta de um jogador e o mod responde só com o que o servidor aceita (um objeto
//! inválido derrubaria a sessão); o servidor leva o jogador a outro lugar e o mod move o
//! personagem para lá.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arcantia_mod::game::{GameBridge, NativeCandidate, WorldPhase};
use arcantia_mod::handoff::config::ModConfig;
use arcantia_mod::handoff::status::NullReporter;
use arcantia_mod::runtime::net::NetClient;
use arcantia_mod::runtime::sync_loop;
use arcantia_protocol::handoff::LaunchTicket;
use arcantia_protocol::world_map::Transform;
use arcantia_protocol::{
    AvatarPreset, AvatarSlot, CharacterLook, NativeObject, PlayerId, PlayerInfo, PlayerState, Rot3,
    Vec3,
};
use arcantia_server::ServerConfig;
use arcantia_server::testkit::TestServer;

#[derive(Default)]
struct Seen {
    scans: Vec<f32>,
    teleports: Vec<(Vec3, f32)>,
}

/// Ponte falsa: já no mundo, parada na origem (ou onde o servidor a pôs). A "varredura" acha
/// uma estátua válida, um ator do próprio mod, uma classe com nome inválido e um controlador.
struct FakeBridge {
    seen: Arc<Mutex<Seen>>,
    position: Vec3,
    scan_ready: bool,
}

fn candidate(class: &str, chain: &[&str], x: f32, ours: bool) -> NativeCandidate {
    NativeCandidate {
        object: NativeObject {
            class: class.into(),
            name: format!("{}_1", class.replace(' ', "")),
            transform: Transform {
                position: Vec3::new(x, 0.0, 0.0),
                rotation: Rot3::new(0.0, 90.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
            },
        },
        chain: chain.iter().map(|c| (*c).to_owned()).collect(),
        ours,
    }
}

impl GameBridge for FakeBridge {
    fn world_phase(&mut self) -> WorldPhase {
        WorldPhase::InWorld
    }
    fn local_state(&mut self) -> Option<PlayerState> {
        Some(PlayerState {
            position: self.position,
            ..Default::default()
        })
    }
    fn on_player_joined(&mut self, _info: &PlayerInfo) {}
    fn on_player_left(&mut self, _player_id: PlayerId) {}
    fn apply_remote(&mut self, _player_id: PlayerId, _state: &PlayerState) {}
    fn show_message(&mut self, _text: &str) {}
    fn teleport_local(&mut self, position: Vec3, yaw: f32) -> anyhow::Result<()> {
        self.seen.lock().unwrap().teleports.push((position, yaw));
        self.position = position;
        Ok(())
    }
    fn begin_native_scan(&mut self, radius: f32) -> bool {
        self.seen.lock().unwrap().scans.push(radius);
        self.scan_ready = true;
        true
    }
    fn poll_native_scan(&mut self) -> Option<Vec<NativeCandidate>> {
        if !std::mem::take(&mut self.scan_ready) {
            return None;
        }
        Some(vec![
            candidate(
                "BP_Statue_C",
                &["BP_Statue_C", "StaticMeshActor", "Actor"],
                900.0,
                false,
            ),
            candidate("BP_Bench_C", &["BP_Bench_C", "Actor"], 200.0, false),
            candidate("BP_Puppet_C", &["BP_Puppet_C", "Actor"], 100.0, true),
            candidate("Bad Class", &["Bad Class", "Actor"], 50.0, false),
            candidate(
                "BP_AIController_C",
                &["BP_AIController_C", "Controller", "Actor"],
                10.0,
                false,
            ),
        ])
    }
}

fn ticket(server: &TestServer, username: &str, token: &str) -> LaunchTicket {
    LaunchTicket {
        server_address: server.game_address(),
        cert_fingerprint: Some(server.handle.fingerprint.clone()),
        username: username.into(),
        session_token: token.into(),
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    }
}

async fn wait_for<T>(mut probe: impl AsyncFnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(v) = probe().await {
            return Some(v);
        }
        if Instant::now() > deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn export_answers_only_valid_objects_and_teleport_moves_the_player() {
    let server = TestServer::start(ServerConfig::default()).await.unwrap();
    let grant = server.create_player("Gina").await.unwrap();
    let account = server.store.find_account("gina").await.unwrap().unwrap().id;
    let look = CharacterLook {
        presets: vec![AvatarPreset {
            slot: AvatarSlot::HairStyle,
            name: "Hair_Short_01".into(),
        }],
    };
    server
        .store
        .save_look(account, arcantia_protocol::Gender::Female, &look, 0)
        .await
        .unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let config = ModConfig {
        sync_rate: 30,
        interpolation_delay_ms: 50,
        ..Default::default()
    };
    let seen = Arc::new(Mutex::new(Seen::default()));
    let thread = {
        let (stop, config, seen) = (stop.clone(), config.clone(), seen.clone());
        let ticket = ticket(&server, "Gina", &grant.session_token);
        std::thread::spawn(move || {
            let mut bridge = FakeBridge {
                seen,
                position: Vec3::default(),
                scan_ready: false,
            };
            let net = NetClient::start(ticket);
            sync_loop(&mut bridge, &net, &config, &NullReporter, &stop);
            net.shutdown();
        })
    };

    // O jogador entrou e já mandou posição.
    let handle = &server.handle;
    let player_id = wait_for(async || {
        handle
            .players()
            .await
            .into_iter()
            .find(|p| p.position.is_some())
            .map(|p| p.player_id)
    })
    .await
    .expect("o jogador não entrou no mundo");

    let exported = handle.export_native_map(player_id, 5_000.0).await;

    let target = Vec3::new(4_000.0, -2_500.0, 120.0);
    handle
        .teleport_player(player_id, target, 45.0, "teste")
        .await
        .expect("teleporte recusado");
    let teleported = wait_for(async || seen.lock().unwrap().teleports.first().copied()).await;
    // Depois do teleporte o servidor passa a ver o jogador no lugar novo.
    let moved = wait_for(async || {
        handle
            .players()
            .await
            .into_iter()
            .find(|p| p.player_id == player_id)
            .and_then(|p| p.position)
            .filter(|p| p.distance(target) < 1.0)
    })
    .await;

    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap();
    server.shutdown().await;

    let exported = exported.expect("a exportação falhou");
    let classes: Vec<&str> = exported.iter().map(|o| o.class.as_str()).collect();
    assert_eq!(
        classes,
        ["BP_Bench_C", "BP_Statue_C"],
        "só os válidos, do mais perto ao mais longe"
    );
    assert_eq!(seen.lock().unwrap().scans, [5_000.0]);

    let (position, yaw) = teleported.expect("o teleporte não chegou à ponte");
    assert!(position.distance(target) < 1.0, "{position:?}");
    assert!((yaw - 45.0).abs() < 0.01);
    assert!(
        moved.is_some(),
        "o servidor não viu o jogador no lugar novo"
    );
}
