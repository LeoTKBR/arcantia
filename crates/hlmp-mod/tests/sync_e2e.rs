//! Ponta a ponta sem o jogo: servidor real + dois mods (NetClient + sync_loop) com pontes falsas.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hlmp_mod::config::ModConfig;
use hlmp_mod::game::GameBridge;
use hlmp_mod::net::NetClient;
use hlmp_mod::runtime::sync_loop;
use hlmp_net::ServerIdentity;
use hlmp_protocol::handoff::LaunchTicket;
use hlmp_protocol::{Appearance, PlayerId, PlayerInfo, PlayerState, Vec3};
use hlmp_server::ServerConfig;

/// Ponte falsa: anda em linha reta e registra o que recebe dos outros.
#[derive(Default)]
struct FakeBridge {
    x: f32,
    joined: Arc<Mutex<Vec<String>>>,
    remote: Arc<Mutex<Option<(PlayerId, PlayerState)>>>,
}

impl GameBridge for FakeBridge {
    fn local_state(&mut self) -> Option<PlayerState> {
        self.x += 10.0;
        Some(PlayerState {
            position: Vec3::new(self.x, 0.0, 0.0),
            velocity: Vec3::new(300.0, 0.0, 0.0),
            ..Default::default()
        })
    }
    fn on_player_joined(&mut self, info: &PlayerInfo) {
        self.joined.lock().unwrap().push(info.nickname.clone());
    }
    fn on_player_left(&mut self, _player_id: PlayerId) {}
    fn apply_remote(&mut self, player_id: PlayerId, state: &PlayerState) {
        *self.remote.lock().unwrap() = Some((player_id, *state));
    }
    fn show_message(&mut self, _text: &str) {}
}

fn ticket(addr: &str, fingerprint: &str, nickname: &str) -> LaunchTicket {
    LaunchTicket {
        server_address: addr.into(),
        cert_fingerprint: Some(fingerprint.into()),
        nickname: nickname.into(),
        appearance: Appearance::default(),
        password: None,
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_mods_see_each_other() {
    let server = hlmp_server::start(
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            ..Default::default()
        },
        ServerIdentity::generate().unwrap(),
    )
    .await
    .unwrap();
    let addr = server.local_addr.to_string();
    let fp = server.fingerprint.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let config = ModConfig {
        sync_rate: 30,
        interpolation_delay_ms: 50,
        ..Default::default()
    };

    let bob_joined = Arc::new(Mutex::new(Vec::new()));
    let bob_remote = Arc::new(Mutex::new(None));

    let spawn_mod = |nickname: &'static str, bridge: FakeBridge| {
        let (addr, fp, stop, config) = (addr.clone(), fp.clone(), stop.clone(), config.clone());
        std::thread::spawn(move || {
            let mut bridge = bridge;
            let net = NetClient::start(ticket(&addr, &fp, nickname));
            sync_loop(&mut bridge, &net, &config, &stop);
            net.shutdown();
        })
    };

    let alice = spawn_mod("Alice", FakeBridge::default());
    std::thread::sleep(Duration::from_millis(300));
    let bob = spawn_mod(
        "Bob",
        FakeBridge {
            joined: bob_joined.clone(),
            remote: bob_remote.clone(),
            ..Default::default()
        },
    );

    // Espera Bob receber estados interpolados de Alice.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let remote = loop {
        if let Some(r) = *bob_remote.lock().unwrap() {
            break Some(r);
        }
        if std::time::Instant::now() > deadline {
            break None;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };

    stop.store(true, Ordering::Relaxed);
    alice.join().unwrap();
    bob.join().unwrap();
    server.shutdown().await;

    assert_eq!(bob_joined.lock().unwrap().as_slice(), ["Alice"]);
    let (_, state) = remote.expect("Bob não recebeu o estado de Alice");
    assert!(
        state.position.x > 0.0,
        "posição de Alice deveria avançar: {:?}",
        state.position
    );
}
