//! Mapa do servidor de ponta a ponta: servidor real em 127.0.0.1 (banco em memória), mapa
//! publicado como o editor do painel faz (`ServerHandle::apply_map`) e clientes reais (`arcantia-net`).

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::PathBuf;
use std::time::Duration;

use arcantia_net::ClientSession;
use arcantia_protocol::*;
use arcantia_server::ServerConfig;
use arcantia_server::config::GameplayConfig;
use arcantia_server::content::{ContentPack, GoldRange, LootDef, SpawnDef};
use arcantia_server::map::{
    ChestDef, DoorDef, MapFile, ObjectDef, ObjectType, PlayerSpawnDef, TeleportDef, WaypointDef,
    ZoneDef, ZoneShape,
};
use arcantia_server::testkit::TestServer;

const CONTENT: &str = r#"
[[item]]
id = "chave"
name = "Chave da Torre"

[[item]]
id = "pocao"
name = "Poção"
max_stack = 5

[[spell]]
id = "raio"
name = "Raio"
effect = "ConfringoSpellTool"
amount = 300.0
range = 2000.0

[[creature]]
id = "fera"
name = "Fera"
archetype = "BP_Enemy_Character_C"
health = 100000.0
speed = 600.0
aggro_radius = 1500.0
damage = { min = 20.0, max = 20.0 }
"#;

fn content() -> ContentPack {
    ContentPack::from_sources([(PathBuf::from("teste.toml"), CONTENT)]).unwrap()
}

async fn server(pvp_mode: PvpMode) -> TestServer {
    let config = ServerConfig {
        tick_rate: 30,
        gameplay: GameplayConfig {
            pvp_mode,
            ..GameplayConfig::default()
        },
        ..ServerConfig::default()
    };
    TestServer::start_with_content(config, content())
        .await
        .unwrap()
}

/// Espera a primeira mensagem que `pick` aceitar, descartando as outras.
async fn wait_for<T>(
    session: &mut ClientSession,
    what: &str,
    mut pick: impl FnMut(&ServerMessage) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let msg = session.control.recv::<ServerMessage>().await.unwrap();
            if let Some(v) = pick(&msg) {
                return v;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("tempo esgotado esperando {what}"))
}

/// Nenhuma mensagem que `bad` aponte durante `secs`.
async fn none_for(
    session: &mut ClientSession,
    secs: f32,
    mut bad: impl FnMut(&ServerMessage) -> bool,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs_f32(secs);
    while let Ok(msg) =
        tokio::time::timeout_at(deadline, session.control.recv::<ServerMessage>()).await
    {
        let msg = msg.unwrap();
        assert!(!bad(&msg), "mensagem inesperada: {msg:?}");
    }
}

async fn notice(session: &mut ClientSession) -> String {
    wait_for(session, "Notice", |m| match m {
        ServerMessage::Notice { text } => Some(text.clone()),
        _ => None,
    })
    .await
}

async fn join(s: &TestServer, name: &str) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

/// Informa a posição ao servidor (algumas vezes: datagramas podem se perder).
async fn place(session: &ClientSession, seq: &mut u32, x: f32, y: f32) {
    for _ in 0..3 {
        *seq += 1;
        session
            .send_state(PlayerState {
                seq: *seq,
                position: Vec3::new(x, y, 0.0),
                ..Default::default()
            })
            .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(250)).await;
}

/// Espera os objetos chegarem e devolve `nome → objeto`.
async fn spawned(session: &mut ClientSession, count: usize) -> Vec<MapObjectInfo> {
    let mut all: Vec<MapObjectInfo> = Vec::new();
    while all.len() < count {
        let batch = wait_for(session, "MapObjectsSpawned", |m| match m {
            ServerMessage::MapObjectsSpawned(list) => Some(list.clone()),
            _ => None,
        })
        .await;
        all.extend(batch);
    }
    all
}

fn named<'a>(objects: &'a [MapObjectInfo], name: &str) -> &'a MapObjectInfo {
    objects.iter().find(|o| o.name == name).unwrap()
}

async fn interact(session: &mut ClientSession, object: MapObjectId) {
    session
        .control
        .send(&ClientMessage::InteractObject { object })
        .await
        .unwrap();
}

async fn changed(session: &mut ClientSession, object: MapObjectId) -> MapObjectState {
    wait_for(session, "MapObjectChanged", |m| match m {
        ServerMessage::MapObjectChanged { object: o, state } if *o == object => Some(*state),
        _ => None,
    })
    .await
}

fn door(id: &str, name: &str, x: f32, y: f32, rules: DoorDef) -> ObjectDef {
    let mut o = ObjectDef::new(id, ObjectType::Door, Vec3::new(x, y, 0.0));
    o.name = name.into();
    o.archetype = "BP_Door_Template_C".into();
    o.door = rules;
    o
}

fn prop(id: &str, name: &str, x: f32) -> ObjectDef {
    let mut o = ObjectDef::new(id, ObjectType::Prop, Vec3::new(x, 0.0, 0.0));
    o.name = name.into();
    o.archetype = "BP_Crate_C".into();
    o
}

async fn with_key(s: &TestServer, name: &str) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    let account = s.account_id(name).await.unwrap();
    let inventory = Inventory {
        gold: 0,
        items: vec![ItemStack {
            item: "chave".into(),
            quantity: 1,
        }],
    };
    s.store
        .save_inventory(account, &inventory, 1)
        .await
        .unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

#[tokio::test]
async fn doors_open_close_and_need_the_key() {
    let s = server(PvpMode::NoPvp).await;
    let map = MapFile {
        object: vec![
            door("livre", "Porta livre", 100.0, 0.0, DoorDef::default()),
            door(
                "torre",
                "Porta da torre",
                0.0,
                100.0,
                DoorDef {
                    locked: true,
                    key_item: Some("chave".into()),
                    ..DoorDef::default()
                },
            ),
        ],
        player_spawn: vec![PlayerSpawnDef {
            id: "dormitorio".into(),
            name: "Dormitório".into(),
            position: [10.0, 20.0, 30.0],
            yaw: 45.0,
            default: true,
        }],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();

    let mut a = with_key(&s, "Chaveiro").await;
    let mut b = join(&s, "SemChave").await;
    assert_eq!(
        b.welcome.character.spawn,
        Some(SavedTransform {
            position: Vec3::new(10.0, 20.0, 30.0),
            yaw: 45.0
        }),
        "personagem novo começa no nascimento do mapa"
    );
    let (mut sa, mut sb) = (0, 0);
    place(&a, &mut sa, 0.0, 0.0).await;
    place(&b, &mut sb, 0.0, 0.0).await;
    let seen = spawned(&mut a, 2).await;
    spawned(&mut b, 2).await;
    let (free, tower) = (named(&seen, "Porta livre"), named(&seen, "Porta da torre"));
    assert!(free.interactive && tower.interactive);
    assert!(matches!(
        tower.kind,
        MapObjectKind::Door {
            state: DoorState::Locked,
            ..
        }
    ));
    let (free, tower) = (free.id, tower.id);

    interact(&mut b, tower).await;
    assert_eq!(notice(&mut b).await, "Trancada: precisa de Chave da Torre.");

    interact(&mut a, tower).await;
    assert_eq!(
        changed(&mut a, tower).await,
        MapObjectState::Door(DoorState::Open)
    );
    assert_eq!(
        changed(&mut b, tower).await,
        MapObjectState::Door(DoorState::Open),
        "quem vê também recebe"
    );
    interact(&mut b, tower).await;
    assert_eq!(
        changed(&mut b, tower).await,
        MapObjectState::Door(DoorState::Locked),
        "qualquer um fecha; ela volta trancada"
    );

    interact(&mut b, free).await;
    assert_eq!(
        changed(&mut b, free).await,
        MapObjectState::Door(DoorState::Open)
    );
    interact(&mut b, free).await;
    assert_eq!(
        changed(&mut b, free).await,
        MapObjectState::Door(DoorState::Closed)
    );

    place(&b, &mut sb, 3000.0, 0.0).await;
    interact(&mut b, free).await;
    assert_eq!(notice(&mut b).await, "Chegue mais perto.");
    s.shutdown().await;
}

#[tokio::test]
async fn chests_give_loot_once() {
    let s = server(PvpMode::NoPvp).await;
    let chest = |id: &str, name: &str, x: f32, shared: bool| {
        let mut o = ObjectDef::new(id, ObjectType::Chest, Vec3::new(x, 0.0, 0.0));
        o.name = name.into();
        o.archetype = "BP_Chest_C".into();
        o.chest = ChestDef {
            loot: vec![LootDef {
                item: "pocao".into(),
                chance: 1.0,
                min: 2,
                max: 2,
            }],
            gold: GoldRange { min: 7, max: 7 },
            respawn_secs: 600,
            shared,
            level_required: 0,
        };
        o
    };
    let map = MapFile {
        object: vec![
            chest("proprio", "Baú", 100.0, false),
            chest("comum", "Baú comum", -100.0, true),
        ],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();
    let mut a = join(&s, "Saqueador").await;
    let mut b = join(&s, "Segundo").await;
    let (mut sa, mut sb) = (0, 0);
    place(&a, &mut sa, 0.0, 0.0).await;
    place(&b, &mut sb, 0.0, 0.0).await;
    let seen = spawned(&mut a, 2).await;
    spawned(&mut b, 2).await;
    let (own, shared) = (named(&seen, "Baú").id, named(&seen, "Baú comum").id);

    interact(&mut a, own).await;
    let (items, gold) = wait_for(&mut a, "ItemsReceived", |m| match m {
        ServerMessage::ItemsReceived { items, gold, .. } => Some((items.clone(), *gold)),
        _ => None,
    })
    .await;
    assert_eq!(
        items,
        [ItemStack {
            item: "pocao".into(),
            quantity: 2
        }]
    );
    assert_eq!(gold, 7);
    assert_eq!(
        changed(&mut a, own).await,
        MapObjectState::Chest { opened: true }
    );
    interact(&mut a, own).await;
    assert!(notice(&mut a).await.starts_with("Este baú está vazio"));

    // Não compartilhado: o outro ainda saqueia o mesmo baú.
    interact(&mut b, own).await;
    wait_for(&mut b, "ItemsReceived", |m| {
        matches!(m, ServerMessage::ItemsReceived { .. }).then_some(())
    })
    .await;

    // Compartilhado: o primeiro leva, o outro vê aberto e não leva nada.
    interact(&mut a, shared).await;
    assert_eq!(
        changed(&mut b, shared).await,
        MapObjectState::Chest { opened: true }
    );
    interact(&mut b, shared).await;
    assert!(notice(&mut b).await.starts_with("Este baú está vazio"));

    // Gravado no banco.
    let account = s.account_id("Saqueador").await.unwrap();
    let mut saved = Inventory::default();
    for _ in 0..50 {
        saved = s.store.inventory(account, 0).await.unwrap();
        if saved
            .items
            .iter()
            .any(|i| i.item == "pocao" && i.quantity == 4)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        saved
            .items
            .iter()
            .any(|i| i.item == "pocao" && i.quantity == 4),
        "{saved:?}"
    );
    s.shutdown().await;
}

/// Posição do jogador que o servidor conhece (a mesma que o editor mostra).
async fn server_position(s: &TestServer, id: PlayerId) -> Option<Vec3> {
    s.handle
        .live_view()
        .await
        .players
        .into_iter()
        .find(|p| p.player_id == id)
        .map(|p| p.position)
}

#[tokio::test]
async fn teleport_area_moves_the_player_and_old_states_do_not_pull_back() {
    let s = server(PvpMode::NoPvp).await;
    let map = MapFile {
        teleport: vec![TeleportDef {
            id: "portal".into(),
            name: "Portal da vila".into(),
            position: [0.0, 0.0, 0.0],
            radius: 150.0,
            destination: [50_000.0, 0.0, 0.0],
            destination_yaw: 90.0,
            level_required: 0,
            archetype: None,
            cooldown_secs: 3,
            enabled: true,
        }],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();
    let mut c = join(&s, "Viajante").await;
    let id = c.welcome.player_id;
    let mut seq = 0;
    place(&c, &mut seq, 2_000.0, 0.0).await;
    place(&c, &mut seq, 50.0, 0.0).await;
    let (position, yaw, reason) = wait_for(&mut c, "Teleported", |m| match m {
        ServerMessage::Teleported {
            position,
            yaw,
            reason,
        } => Some((*position, *yaw, reason.clone())),
        _ => None,
    })
    .await;
    assert_eq!(position, Vec3::new(50_000.0, 0.0, 0.0));
    assert_eq!((yaw, reason.as_str()), (90.0, "Portal da vila"));

    // Datagramas atrasados com a posição de antes (e `seq` maior) são ignorados.
    place(&c, &mut seq, 50.0, 0.0).await;
    assert_eq!(server_position(&s, id).await, Some(position));
    none_for(&mut c, 0.5, |m| {
        matches!(
            m,
            ServerMessage::Teleported { .. } | ServerMessage::Kicked { .. }
        )
    })
    .await;
    // O cliente chegou: a posição nova vale.
    place(&c, &mut seq, 50_100.0, 0.0).await;
    assert_eq!(
        server_position(&s, id).await,
        Some(Vec3::new(50_100.0, 0.0, 0.0))
    );

    // O painel usa o mesmo caminho.
    s.handle
        .teleport_player(id, Vec3::new(1.0, 2.0, 3.0), 0.0, "Ordem do admin")
        .await
        .unwrap();
    let reason = wait_for(&mut c, "Teleported", |m| match m {
        ServerMessage::Teleported { reason, .. } => Some(reason.clone()),
        _ => None,
    })
    .await;
    assert_eq!(reason, "Ordem do admin");
    s.shutdown().await;
}

#[tokio::test]
async fn waypoint_is_discovered_saved_and_travelled_to() {
    let s = server(PvpMode::NoPvp).await;
    let waypoint = |id: &str, name: &str, x: f32| WaypointDef {
        yaw: 180.0,
        ..WaypointDef::new(id, name, [x, 0.0, 0.0])
    };
    // Destino separado do marcador: chega na frente dele, olhando para outro lado.
    let porto = WaypointDef {
        unlocked: true,
        arrival: Some([60_000.0, 500.0, 200.0]),
        arrival_yaw: Some(-90.0),
        ..waypoint("porto", "Porto", 60_000.0)
    };
    let map = MapFile {
        waypoint: vec![
            waypoint("vila", "Vila", 10_000.0),
            waypoint("torre", "Torre", 30_000.0),
            porto,
        ],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();
    let mut c = join(&s, "Andarilho").await;
    let first = wait_for(&mut c, "Waypoints", |m| match m {
        ServerMessage::Waypoints(list) => Some(list.clone()),
        _ => None,
    })
    .await;
    assert_eq!(first.len(), 3);
    assert!(first.iter().all(|w| w.discovered == (w.id == "porto")));
    // A lista mostra o marcador (origem), não a chegada.
    assert!(
        first
            .iter()
            .any(|w| w.id == "porto" && w.position == Vec3::new(60_000.0, 0.0, 0.0))
    );
    let mut seq = 0;
    place(&c, &mut seq, 0.0, 0.0).await;

    c.control
        .send(&ClientMessage::TravelTo {
            waypoint: "vila".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        notice(&mut c).await,
        "Você ainda não descobriu este ponto de viagem."
    );

    place(&c, &mut seq, 10_300.0, 0.0).await;
    assert_eq!(notice(&mut c).await, "Ponto de viagem descoberto: Vila");
    let list = wait_for(&mut c, "Waypoints", |m| match m {
        ServerMessage::Waypoints(list) => Some(list.clone()),
        _ => None,
    })
    .await;
    assert!(list.iter().any(|w| w.id == "vila" && w.discovered));
    assert!(list.iter().any(|w| w.id == "torre" && !w.discovered));

    let account = s.account_id("Andarilho").await.unwrap();
    let mut saved = Default::default();
    for _ in 0..50 {
        saved = s.store.discovered_waypoints(account).await.unwrap();
        if !saved.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(saved.into_iter().collect::<Vec<_>>(), ["vila"]);

    place(&c, &mut seq, 0.0, 0.0).await;
    c.control
        .send(&ClientMessage::TravelTo {
            waypoint: "vila".into(),
        })
        .await
        .unwrap();
    let (position, yaw, reason) = wait_for(&mut c, "Teleported", |m| match m {
        ServerMessage::Teleported {
            position,
            yaw,
            reason,
        } => Some((*position, *yaw, reason.clone())),
        _ => None,
    })
    .await;
    assert_eq!(position, Vec3::new(10_000.0, 0.0, 0.0));
    assert_eq!((yaw, reason.as_str()), (180.0, "Viagem rápida: Vila"));

    // Com `arrival`, a viagem leva ao destino do ponto, e a posição no servidor já é ele.
    let id = c.welcome.player_id;
    place(&c, &mut seq, 10_100.0, 0.0).await; // confirma a chegada na vila
    c.control
        .send(&ClientMessage::TravelTo {
            waypoint: "porto".into(),
        })
        .await
        .unwrap();
    let (position, yaw) = wait_for(&mut c, "Teleported", |m| match m {
        ServerMessage::Teleported { position, yaw, .. } => Some((*position, *yaw)),
        _ => None,
    })
    .await;
    let arrival = Vec3::new(60_000.0, 500.0, 200.0);
    assert_eq!((position, yaw), (arrival, -90.0));
    assert_eq!(server_position(&s, id).await, Some(arrival));
    s.shutdown().await;
}

#[tokio::test]
async fn safe_zone_blocks_damage_from_players_and_creatures() {
    let s = server(PvpMode::Pvp).await;
    let map = MapFile {
        zone: vec![ZoneDef {
            id: "santuario".into(),
            name: "Santuário".into(),
            shape: ZoneShape::Circle,
            center: [0.0; 3],
            radius: 3_000.0,
            size: [0.0; 2],
            yaw: 0.0,
            pvp: None,
            safe: true,
            announce: true,
            respawn: None,
            priority: 0,
            enabled: true,
        }],
        // Uma criatura hostil colocada pelo próprio mapa, ao lado dos jogadores.
        spawn: vec![SpawnDef {
            id: "fera_do_santuario".into(),
            entity: "fera".into(),
            position: [300.0, 0.0, 0.0],
            yaw: 0.0,
            count: 1,
            radius: 0.0,
            respawn_secs: None,
            enabled: true,
        }],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();
    assert_eq!(s.handle.metrics().await.entities_total, 1, "spawn do mapa");
    let mut a = join(&s, "Atacante").await;
    let mut b = join(&s, "Alvo").await;
    let b_id = b.welcome.player_id;
    let (mut sa, mut sb) = (0, 0);
    place(&a, &mut sa, 0.0, 0.0).await;
    place(&b, &mut sb, 100.0, 0.0).await;
    let zone = wait_for(&mut b, "ZoneChanged", |m| match m {
        ServerMessage::ZoneChanged(z) => Some(z.clone()),
        _ => None,
    })
    .await
    .unwrap();
    assert!(zone.safe && zone.id == "santuario");
    assert_eq!(
        notice(&mut b).await,
        "Você entrou em Santuário. Área segura."
    );

    a.control
        .send(&ClientMessage::CastSpell {
            spell: "raio".into(),
            target: Target::Player(b_id),
        })
        .await
        .unwrap();
    let reason = wait_for(&mut a, "SpellRejected", |m| match m {
        ServerMessage::SpellRejected { reason, .. } => Some(reason.clone()),
        _ => None,
    })
    .await;
    assert_eq!(reason, "o alvo está numa área segura");
    // A fera está a 2-3 m e é hostil, mas ninguém leva dano dentro da zona.
    none_for(&mut b, 1.5, |m| matches!(m, ServerMessage::Damaged(_))).await;
    s.shutdown().await;
}

#[tokio::test]
async fn republish_sends_the_difference() {
    let s = server(PvpMode::NoPvp).await;
    let first = MapFile {
        object: vec![
            prop("fica", "Fica", 100.0),
            prop("sai", "Sai", 200.0),
            prop("muda", "Muda", 300.0),
        ],
        ..MapFile::default()
    };
    s.handle.apply_map(first).await.unwrap();
    let mut c = join(&s, "Observador").await;
    let mut seq = 0;
    place(&c, &mut seq, 0.0, 0.0).await;
    let seen = spawned(&mut c, 3).await;
    let id = |name: &str| named(&seen, name).id;
    let (stays, gone, moved) = (id("Fica"), id("Sai"), id("Muda"));

    let second = MapFile {
        object: vec![
            prop("fica", "Fica", 100.0),
            prop("muda", "Muda", 350.0),
            prop("novo", "Novo", 400.0),
        ],
        native: vec![arcantia_server::map::NativeRuleDef {
            class: "BP_HW_RavenclawArmor_C".into(),
            center: [0.0; 3],
            radius: 0.0,
            action: NativeRuleAction::Keep,
            note: String::new(),
        }],
        ..MapFile::default()
    };
    s.handle.apply_map(second).await.unwrap();
    let mut despawned = wait_for(&mut c, "MapObjectsDespawned", |m| match m {
        ServerMessage::MapObjectsDespawned(ids) => Some(ids.clone()),
        _ => None,
    })
    .await;
    despawned.sort_unstable();
    let mut expected = vec![gone, moved];
    expected.sort_unstable();
    assert_eq!(despawned, expected);
    let rules = wait_for(&mut c, "NativeRules", |m| match m {
        ServerMessage::NativeRules(r) => Some(r.clone()),
        _ => None,
    })
    .await;
    assert_eq!(rules.len(), 1);
    let again = spawned(&mut c, 2).await;
    let back = named(&again, "Muda");
    assert_eq!(back.id, moved, "mesmo id do TOML, mesmo id no mundo");
    assert_eq!(back.transform.position, Vec3::new(350.0, 0.0, 0.0));
    assert!(
        again.iter().all(|o| o.id != stays),
        "o que não mudou não volta"
    );
    assert!(again.iter().any(|o| o.name == "Novo"));

    // Um mapa inválido não é publicado.
    let mut bad = MapFile::default();
    bad.object.push(prop("x", "X", f32::NAN));
    assert!(s.handle.apply_map(bad).await.is_err());
    assert_eq!(s.handle.map().await.unwrap().object.len(), 3);
    s.shutdown().await;
}

/// Pasta de mods temporária (some no fim do teste).
struct ModDir(PathBuf);

impl ModDir {
    fn new(name: &str, script: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("arcantia-map-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mapa/server")).unwrap();
        std::fs::write(
            dir.join("mapa/mod.toml"),
            "id = 'mapa'\nname = 'mapa'\nversion = '1'\napi = 1\n\
             permissions = ['chat', 'commands', 'map']\n",
        )
        .unwrap();
        std::fs::write(dir.join("mapa/server/main.js"), script).unwrap();
        Self(dir)
    }
}

impl Drop for ModDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lê mensagens, guardando todas em `log`, até `done(log)` (os eventos dos mods chegam em qualquer
/// ordem em relação às mensagens do mundo).
async fn gather(
    session: &mut ClientSession,
    log: &mut Vec<ServerMessage>,
    what: &str,
    done: impl Fn(&[ServerMessage]) -> bool,
) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !done(log) {
            log.push(session.control.recv::<ServerMessage>().await.unwrap());
        }
    })
    .await
    .unwrap_or_else(|_| panic!("tempo esgotado esperando {what}: {log:?}"));
}

fn has_notice(log: &[ServerMessage], text: &str) -> bool {
    log.iter()
        .any(|m| matches!(m, ServerMessage::Notice { text: t } if t == text))
}

fn spawned_in(log: &[ServerMessage]) -> Vec<MapObjectInfo> {
    log.iter()
        .filter_map(|m| match m {
            ServerMessage::MapObjectsSpawned(list) => Some(list.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

#[tokio::test]
async fn mods_see_map_events_and_use_the_map_api() {
    let mods = ModDir::new(
        "api",
        r#"
        arcantia.on("zoneEntered", (p, z) => p.sendMessage(`zona ${z.id} ${z.safe}`));
        arcantia.on("zoneLeft", (p, z) => p.sendMessage(`saiu ${z.id}`));
        arcantia.on("waypointDiscovered", (p, w) => p.sendMessage(`descobriu ${w.id} ${w.name}`));
        arcantia.on("doorChanged", (o, state, p) =>
          arcantia.world.broadcast(`porta ${o.key} ${state} ${p ? p.nickname : "-"}`));
        arcantia.on("chestOpened", (p, o, loot) => p.sendMessage(`bau ${o.key} ${loot.gold}`));
        arcantia.on("teleported", (p, pos, yaw, reason) =>
          p.sendMessage(`teleporte ${Math.round(pos.x)} ${yaw} ${reason}`));
        arcantia.command("tranca", (p) => {
          const porta = arcantia.map.objects().find((o) => o.type === "door");
          arcantia.map.setDoor(porta.id, "locked");
          const agora = arcantia.map.objects().find((o) => o.id === porta.id).door;
          let erro = "";
          try { arcantia.map.setDoor(porta.id, "aberta"); } catch (e) { erro = e.message; }
          const z = arcantia.map.zoneOf(p);
          p.sendMessage(`tranca ${porta.key} ${agora} ${z ? z.id : "-"} ${erro.includes("open, closed")}`);
        });
        arcantia.command("leva", (p) => p.sendMessage(`leva ${arcantia.map.teleport(p, 9000, 0, 0, 45)}`));
        "#,
    );
    let config = ServerConfig {
        tick_rate: 30,
        mods: arcantia_server::config::ModsConfig {
            dir: mods.0.clone(),
            ..Default::default()
        },
        ..ServerConfig::default()
    };
    let s = TestServer::start_with_content(config, content())
        .await
        .unwrap();
    let mut chest = ObjectDef::new("bau", ObjectType::Chest, Vec3::new(-100.0, 0.0, 0.0));
    chest.name = "Baú".into();
    chest.archetype = "BP_Chest_C".into();
    chest.chest = ChestDef {
        gold: GoldRange { min: 3, max: 3 },
        ..ChestDef::default()
    };
    let map = MapFile {
        object: vec![
            door("portao", "Portão", 100.0, 0.0, DoorDef::default()),
            chest,
        ],
        zone: vec![ZoneDef {
            id: "praca".into(),
            name: "Praça".into(),
            shape: ZoneShape::Box,
            center: [0.0; 3],
            radius: 0.0,
            size: [4_000.0, 1_000.0],
            yaw: 0.0,
            pvp: None,
            safe: true,
            announce: false,
            respawn: None,
            priority: 0,
            enabled: true,
        }],
        waypoint: vec![WaypointDef::new("fonte", "Fonte", [0.0, 300.0, 0.0])],
        ..MapFile::default()
    };
    s.handle.apply_map(map).await.unwrap();
    let mut c = join(&s, "Luna").await;
    let mut seq = 0;
    let mut log = Vec::new();
    place(&c, &mut seq, 0.0, 0.0).await;
    gather(&mut c, &mut log, "zona, ponto de viagem e objetos", |l| {
        has_notice(l, "zona praca true")
            && has_notice(l, "descobriu fonte Fonte")
            && spawned_in(l).len() >= 3
    })
    .await;
    let seen = spawned_in(&log);
    let (portao, bau) = (named(&seen, "Portão").id, named(&seen, "Baú").id);

    interact(&mut c, portao).await;
    interact(&mut c, bau).await;
    gather(&mut c, &mut log, "porta e baú", |l| {
        has_notice(l, "porta portao open Luna") && has_notice(l, "bau bau 3")
    })
    .await;

    c.control
        .send(&ClientMessage::Chat {
            text: "/tranca".into(),
        })
        .await
        .unwrap();
    let locked = ServerMessage::MapObjectChanged {
        object: portao,
        state: MapObjectState::Door(DoorState::Locked),
    };
    gather(&mut c, &mut log, "porta trancada pelo mod", |l| {
        l.contains(&locked)
            && has_notice(l, "porta portao locked -")
            && has_notice(l, "tranca portao locked praca true")
    })
    .await;

    c.control
        .send(&ClientMessage::Chat {
            text: "/leva".into(),
        })
        .await
        .unwrap();
    gather(&mut c, &mut log, "teleporte do mod", |l| {
        has_notice(l, "leva true")
            && has_notice(l, "teleporte 9000 45 Teleporte do servidor")
            // A posição nova já vale no servidor: saiu da zona.
            && has_notice(l, "saiu praca")
    })
    .await;
    assert!(log.iter().any(|m| matches!(
        m,
        ServerMessage::Teleported { position, .. } if *position == Vec3::new(9_000.0, 0.0, 0.0)
    )));
    s.shutdown().await;
}
