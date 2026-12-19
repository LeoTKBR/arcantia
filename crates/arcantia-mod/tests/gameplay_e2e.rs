//! Ponta a ponta sem o jogo, com conteúdo no servidor: criaturas replicadas para o mod,
//! feitiço lançado por um mod relatado ao servidor (#19) e efeito visual no outro mod.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arcantia_mod::game::{
    CastTarget, GameBridge, GameLock, Loadout, LocalCast, SpellVisual, WorldPhase,
};
use arcantia_mod::handoff::config::ModConfig;
use arcantia_mod::handoff::status::NullReporter;
use arcantia_mod::runtime::net::NetClient;
use arcantia_mod::runtime::sync_loop;
use arcantia_protocol::handoff::LaunchTicket;
use arcantia_protocol::{
    Actor, AvatarPreset, AvatarSlot, CharacterLook, EntityId, EntityInfo, EntityState, PlayerId,
    PlayerInfo, PlayerState, Rot3, Target, Vec3, Vitals,
};
use arcantia_server::ServerConfig;
use arcantia_server::content::ContentPack;
use arcantia_server::testkit::TestServer;

const CONTENT: &str = r#"
[[spell]]
id = "rajada"
name = "Rajada"
kind = "damage"
school = "fogo"
effect = "ConfringoSpellTool"
amount = 5.0
range = 2500.0
cooldown_secs = 0.5

[[creature]]
id = "lobo"
name = "Lobo"
archetype = "BP_Wolf_C"
health = 10000.0
damage = { min = 1.0, max = 2.0 }

[[spawn]]
id = "toca"
entity = "lobo"
position = [300.0, 0.0, 0.0]
count = 1
"#;

fn look() -> CharacterLook {
    CharacterLook {
        presets: vec![AvatarPreset {
            slot: AvatarSlot::HairStyle,
            name: "Hair_Short_01".into(),
        }],
    }
}

#[derive(Default)]
struct Seen {
    entities: Vec<EntityInfo>,
    entity_updates: usize,
    visuals: Vec<SpellVisual>,
    remotes: Vec<PlayerId>,
    loadouts: Vec<Loadout>,
    vitals: Vec<(Actor, Vitals)>,
}

/// Ponte falsa: já no mundo, parada perto da criatura. Se `caster`, "lança" Confringo na
/// primeira entidade vista, de tempos em tempos.
struct FakeBridge {
    seen: Arc<Mutex<Seen>>,
    caster: bool,
    tick: u32,
}

impl GameBridge for FakeBridge {
    fn world_phase(&mut self) -> WorldPhase {
        WorldPhase::InWorld
    }
    fn local_state(&mut self) -> Option<PlayerState> {
        self.tick += 1;
        Some(PlayerState {
            position: Vec3::new(0.0, 0.0, 0.0),
            ..Default::default()
        })
    }
    fn on_player_joined(&mut self, _info: &PlayerInfo) {}
    fn on_player_left(&mut self, _player_id: PlayerId) {}
    fn apply_remote(&mut self, player_id: PlayerId, _state: &PlayerState) {
        self.seen.lock().unwrap().remotes.push(player_id);
    }
    fn show_message(&mut self, _text: &str) {}
    fn on_entity_spawned(&mut self, info: &EntityInfo) {
        self.seen.lock().unwrap().entities.push(info.clone());
    }
    fn apply_entity(&mut self, _entity: EntityId, _state: &EntityState) {
        self.seen.lock().unwrap().entity_updates += 1;
    }
    fn poll_local_casts(&mut self) -> Vec<LocalCast> {
        if !self.caster || !self.tick.is_multiple_of(15) {
            return Vec::new();
        }
        let seen = self.seen.lock().unwrap();
        // Só depois de ver o outro jogador: assim ele já está na área de interesse.
        match (seen.entities.first(), seen.remotes.is_empty()) {
            (Some(_), false) => vec![LocalCast {
                game_spell: "BP_ConfringoSpell_C".into(),
                // O jogo não travou em ninguém: vale quem está na mira (a criatura, em +X).
                target: CastTarget::None,
                aim: Some(Rot3::default()),
            }],
            _ => Vec::new(),
        }
    }
    fn game_locks(&mut self) -> Vec<GameLock> {
        // Parte da lista que o jogo carrega: os padrões do servidor (`Menu_*`) abrem só o que casa.
        ["Menu_SpellSelection", "M_Story_Checkpoint"]
            .map(|name| GameLock {
                name: name.to_owned(),
                locked: true,
            })
            .to_vec()
    }
    fn apply_loadout(&mut self, loadout: &Loadout) -> anyhow::Result<()> {
        self.seen.lock().unwrap().loadouts.push(loadout.clone());
        Ok(())
    }
    fn set_vitals(&mut self, actor: Actor, vitals: Vitals) {
        self.seen.lock().unwrap().vitals.push((actor, vitals));
    }
    fn play_spell_effect(&mut self, visual: &SpellVisual) {
        self.seen.lock().unwrap().visuals.push(visual.clone());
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

async fn wait_for(mut probe: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if probe() {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn player_with_look(server: &TestServer, name: &str) -> String {
    let grant = server.create_player(name).await.unwrap();
    let account = server
        .store
        .find_account(&name.to_lowercase())
        .await
        .unwrap()
        .unwrap()
        .id;
    server
        .store
        .save_look(account, arcantia_protocol::Gender::Female, &look(), 0)
        .await
        .unwrap();
    grant.session_token
}

#[tokio::test(flavor = "multi_thread")]
async fn entities_and_spells_reach_the_mods() {
    let content = ContentPack::from_sources([(PathBuf::from("c.toml"), CONTENT)]).unwrap();
    let server = TestServer::start_with_content(ServerConfig::default(), content)
        .await
        .unwrap();
    let dora = player_with_look(&server, "Dora").await;
    let enzo = player_with_look(&server, "Enzo").await;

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

    let dora_seen = Arc::new(Mutex::new(Seen::default()));
    let enzo_seen = Arc::new(Mutex::new(Seen::default()));
    let dora_thread = spawn_mod(
        ticket(&server, "Dora", &dora),
        FakeBridge {
            seen: dora_seen.clone(),
            caster: true,
            tick: 0,
        },
    );
    let enzo_thread = spawn_mod(
        ticket(&server, "Enzo", &enzo),
        FakeBridge {
            seen: enzo_seen.clone(),
            caster: false,
            tick: 0,
        },
    );

    let replicated = wait_for(|| {
        let s = dora_seen.lock().unwrap();
        !s.entities.is_empty() && s.entity_updates > 0
    })
    .await;
    let visual = wait_for(|| !enzo_seen.lock().unwrap().visuals.is_empty()).await;
    // O dano chega a quem lançou quase junto com o efeito no outro mod: espera os dois.
    wait_for(|| {
        let s = dora_seen.lock().unwrap();
        s.entities.first().is_some_and(|entity| {
            s.vitals.iter().any(|(actor, vitals)| {
                *actor == Actor::Entity(entity.entity) && vitals.health < vitals.max_health
            })
        })
    })
    .await;

    stop.store(true, Ordering::Relaxed);
    dora_thread.join().unwrap();
    enzo_thread.join().unwrap();
    server.shutdown().await;

    assert!(replicated, "a criatura não chegou ao mod");
    let dora_seen = dora_seen.lock().unwrap();
    let wolf = &dora_seen.entities[0];
    assert_eq!(wolf.archetype, "BP_Wolf_C");

    assert_eq!(dora_seen.loadouts.len(), 1, "aplicado uma vez por entrada");
    let loadout = &dora_seen.loadouts[0];
    assert!(loadout.unlocks.contains(&"Menu_SpellSelection".to_owned()));
    assert!(
        !loadout
            .unlocks
            .iter()
            .any(|u| u.contains('*') || u == "M_Story_Checkpoint")
    );
    assert!(loadout.unlocks.contains(&"Spell_Confringo".to_owned()));
    assert_eq!(loadout.slots[0].spell, "Confringo");
    assert!(
        dora_seen
            .vitals
            .iter()
            .any(|(a, v)| *a == Actor::Entity(wolf.entity) && v.health < v.max_health),
        "a vida da criatura não chegou à ponte"
    );

    assert!(visual, "o efeito do feitiço não chegou ao outro mod");
    let enzo_seen = enzo_seen.lock().unwrap();
    let v = &enzo_seen.visuals[0];
    assert_eq!(v.effect, "ConfringoSpellTool");
    assert!(matches!(v.caster, Actor::Player(_)), "{v:?}");
    assert_eq!(v.target, Target::Entity(wolf.entity));
}
