//! Ponta a ponta sem o jogo: servidor real (banco em memória) + dois mods
//! (`NetClient` + `sync_loop`) com pontes falsas.
//!
//! Cobre o fluxo de conta nova: o servidor manda o personagem sem visual → o mod "abre o
//! criador" na tela de título → captura corpo e visual → envia → o servidor grava (fonte de
//! verdade) → o mod entra no mundo, aplica o personagem do servidor e só então sincroniza.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arcantia_mod::game::{CreatedCharacter, GameBridge, WorldPhase};
use arcantia_mod::handoff::config::ModConfig;
use arcantia_mod::handoff::status::NullReporter;
use arcantia_mod::runtime::net::NetClient;
use arcantia_mod::runtime::sync_loop;
use arcantia_protocol::accounts::AccountResponse;
use arcantia_protocol::handoff::LaunchTicket;
use arcantia_protocol::{
    AvatarPreset, AvatarSlot, Character, CharacterLook, Gender, PlayerId, PlayerInfo, PlayerState,
    Vec3,
};
use arcantia_server::ServerConfig;
use arcantia_server::testkit::{PASSWORD, TestServer};

fn look(hair: &str) -> CharacterLook {
    let preset = |slot, name: &str| AvatarPreset {
        slot,
        name: name.into(),
    };
    CharacterLook {
        presets: vec![
            preset(AvatarSlot::HeadStyle, "HUM_F_Head_03"),
            preset(AvatarSlot::SkinColor, "Skin_07"),
            preset(AvatarSlot::HairStyle, hair),
        ],
    }
}

/// Ponte falsa: começa no título, abre o criador ou "carrega o mundo" quando pedido, anda em
/// linha reta e registra o que recebe do servidor.
#[derive(Default)]
struct FakeBridge {
    x: f32,
    in_world: bool,
    /// O criador foi aberto e o jogador ainda não confirmou.
    creating: bool,
    hair: &'static str,
    /// Pedidos feitos ao jogo, em ordem.
    requests: Arc<Mutex<Vec<&'static str>>>,
    applied: Arc<Mutex<Vec<Character>>>,
    joined: Arc<Mutex<Vec<String>>>,
    remote: Arc<Mutex<Option<(PlayerId, PlayerState)>>>,
}

impl GameBridge for FakeBridge {
    fn world_phase(&mut self) -> WorldPhase {
        if self.in_world {
            WorldPhase::InWorld
        } else if self.creating {
            WorldPhase::Creator
        } else {
            WorldPhase::Title
        }
    }
    fn start_world(&mut self) -> anyhow::Result<()> {
        self.requests.lock().unwrap().push("mundo");
        self.in_world = true;
        Ok(())
    }
    fn open_creator(&mut self) -> anyhow::Result<()> {
        self.requests.lock().unwrap().push("criador");
        self.creating = true;
        Ok(())
    }
    fn creator_finished(&mut self) -> bool {
        std::mem::take(&mut self.creating)
    }
    fn apply_character(&mut self, character: &Character) -> anyhow::Result<()> {
        self.applied.lock().unwrap().push(character.clone());
        Ok(())
    }
    fn capture_look(&mut self) -> Option<CreatedCharacter> {
        Some(CreatedCharacter {
            gender: Gender::Male,
            look: look(self.hair),
        })
    }
    fn local_state(&mut self) -> Option<PlayerState> {
        if !self.in_world {
            return None;
        }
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

async fn wait_for<T>(mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(v) = probe() {
            return Some(v);
        }
        if Instant::now() > deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn new_accounts_create_character_and_see_each_other() {
    let server = TestServer::start(ServerConfig::default()).await.unwrap();
    let alice_grant = server.create_player("Alice").await.unwrap();
    let bob_grant = server.create_player("Bob").await.unwrap();
    assert!(alice_grant.character.as_ref().unwrap().look.is_none());

    let stop = Arc::new(AtomicBool::new(false));
    let config = ModConfig {
        sync_rate: 30,
        interpolation_delay_ms: 50,
        ..Default::default()
    };

    let spawn_mod = |ticket: LaunchTicket, bridge: FakeBridge| {
        let (stop, config) = (stop.clone(), config.clone());
        std::thread::spawn(move || {
            let mut bridge = bridge;
            let net = NetClient::start(ticket);
            sync_loop(&mut bridge, &net, &config, &NullReporter, &stop);
            net.shutdown();
        })
    };

    let alice_requests = Arc::new(Mutex::new(Vec::new()));
    let alice_applied = Arc::new(Mutex::new(Vec::new()));
    let alice = spawn_mod(
        ticket(&server, "Alice", &alice_grant.session_token),
        FakeBridge {
            hair: "Hair_Long_02",
            requests: alice_requests.clone(),
            applied: alice_applied.clone(),
            ..Default::default()
        },
    );

    let bob_joined = Arc::new(Mutex::new(Vec::new()));
    let bob_remote = Arc::new(Mutex::new(None));
    let bob = spawn_mod(
        ticket(&server, "Bob", &bob_grant.session_token),
        FakeBridge {
            hair: "Hair_Short_01",
            joined: bob_joined.clone(),
            remote: bob_remote.clone(),
            ..Default::default()
        },
    );

    // Bob só recebe posição de Alice depois que o visual dela foi salvo no servidor.
    let remote = wait_for(|| *bob_remote.lock().unwrap()).await;

    stop.store(true, Ordering::Relaxed);
    alice.join().unwrap();
    bob.join().unwrap();

    assert_eq!(
        *alice_requests.lock().unwrap(),
        ["criador", "mundo"],
        "conta nova: criador do jogo e depois o mundo"
    );
    let applied = alice_applied.lock().unwrap().clone();
    let applied = applied
        .last()
        .expect("Alice não recebeu o personagem aplicado");
    assert_eq!(applied.look, Some(look("Hair_Long_02")));
    assert_eq!(
        applied.appearance.gender,
        Gender::Male,
        "vale o corpo escolhido no jogo"
    );
    assert!(bob_joined.lock().unwrap().iter().any(|n| n == "Alice"));
    let (_, state) = remote.expect("Bob não recebeu o estado de Alice");
    assert!(
        state.position.x > 0.0,
        "posição de Alice: {:?}",
        state.position
    );

    // O servidor é a fonte de verdade: um novo login devolve o visual gravado.
    match server.login("Alice", PASSWORD).await {
        AccountResponse::LoggedIn(grant) => {
            let character = grant.character.unwrap();
            assert_eq!(character.look, Some(look("Hair_Long_02")));
            assert_eq!(character.appearance.gender, Gender::Male);
        }
        other => panic!("login falhou: {other:?}"),
    }
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn existing_character_enters_world_without_creator() {
    let server = TestServer::start(ServerConfig::default()).await.unwrap();
    let grant = server.create_player("Carol").await.unwrap();
    server
        .store
        .save_look(
            account_id(&server, "carol").await,
            Gender::Female,
            &look("Hair_Bun_01"),
            0,
        )
        .await
        .unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let applied = Arc::new(Mutex::new(Vec::new()));
    let bridge = FakeBridge {
        requests: requests.clone(),
        applied: applied.clone(),
        ..Default::default()
    };
    let ticket = ticket(&server, "Carol", &grant.session_token);
    let thread = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut bridge = bridge;
            let net = NetClient::start(ticket);
            sync_loop(
                &mut bridge,
                &net,
                &ModConfig::default(),
                &NullReporter,
                &stop,
            );
            net.shutdown();
        })
    };

    let character = wait_for(|| applied.lock().unwrap().first().cloned()).await;
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap();
    server.shutdown().await;

    assert_eq!(
        *requests.lock().unwrap(),
        ["mundo"],
        "sem criador de personagem"
    );
    let character = character.expect("personagem do servidor não foi aplicado");
    assert_eq!(character.look, Some(look("Hair_Bun_01")));
}

async fn account_id(server: &TestServer, username_key: &str) -> u64 {
    server
        .store
        .find_account(username_key)
        .await
        .unwrap()
        .expect("conta existe")
        .id
}
