//! Combate, criaturas, lojas e relógio de ponta a ponta: servidor real em 127.0.0.1 (banco em
//! memória) com conteúdo de teste + clientes reais (`arcantia-net`).

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::PathBuf;
use std::time::Duration;

use arcantia_net::ClientSession;
use arcantia_protocol::*;
use arcantia_server::ServerConfig;
use arcantia_server::config::{GameplayConfig, WorldConfig};
use arcantia_server::content::ContentPack;
use arcantia_server::testkit::TestServer;

/// Conteúdo dos testes. `{lobo}`, `{fera}` e `{loja}` = posições dos spawns.
const CONTENT: &str = r#"
[[item]]
id = "pocao"
name = "Poção"
max_stack = 5

[[item]]
id = "osso"
name = "Osso"

[[spell]]
id = "raio"
name = "Raio"
effect = "ConfringoSpellTool"
amount = 300.0
range = 2000.0

[[spell]]
id = "lento"
name = "Lento"
effect = "StupefySpellTool"
amount = 1.0
range = 2000.0
cooldown_secs = 60.0

[[spell]]
id = "mestre"
name = "Mestre"
effect = "DiffindoSpellTool"
amount = 1.0
range = 2000.0
level_required = 5

[[spell]]
id = "cura"
name = "Cura"
kind = "heal"
effect = "EpiskeySpellTool"
amount = 50.0
range = 2000.0

[[creature]]
id = "lobo"
name = "Lobo"
archetype = "BP_Enemy_Character_C"
attitude = "neutral"
health = 10.0
damage = { min = 5.0, max = 5.0 }
experience = 150
gold = { min = 7, max = 7 }
loot = [{ item = "osso", chance = 1.0, min = 2, max = 2 }]

[[creature]]
id = "fera"
name = "Fera"
archetype = "BP_Enemy_Character_C"
health = 100000.0
speed = 600.0
aggro_radius = 1500.0
damage = { min = 20.0, max = 20.0 }

[[npc]]
id = "vendedora"
name = "Vendedora"
archetype = "NPC_Character"
role = "merchant"
dialogue = ["Olá, bruxo!"]
shop = [
  { item = "pocao", price = 30, stock = 2 },
  { item = "osso", price = 1000 },
]

[[spawn]]
id = "lobo"
entity = "lobo"
position = {lobo}

[[spawn]]
id = "fera"
entity = "fera"
position = {fera}

[[spawn]]
id = "loja"
entity = "vendedora"
position = {loja}
"#;

const FAR: &str = "[900000.0, 900000.0, 0.0]";

fn content(lobo: &str, fera: &str, loja: &str) -> ContentPack {
    let text = CONTENT
        .replace("{lobo}", lobo)
        .replace("{fera}", fera)
        .replace("{loja}", loja);
    ContentPack::from_sources([(PathBuf::from("teste.toml"), text.as_str())]).unwrap()
}

fn config(gameplay: GameplayConfig) -> ServerConfig {
    ServerConfig {
        tick_rate: 30,
        gameplay: GameplayConfig {
            view_distance: 5000.0,
            ..gameplay
        },
        ..Default::default()
    }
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

async fn rejected(session: &mut ClientSession) -> String {
    wait_for(session, "SpellRejected", |m| match m {
        ServerMessage::SpellRejected { reason, .. } => Some(reason.clone()),
        _ => None,
    })
    .await
}

/// Conta + personagem + conexão.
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
    tokio::time::sleep(Duration::from_millis(150)).await;
}

async fn cast(session: &mut ClientSession, spell: &str, target: Target) {
    session
        .control
        .send(&ClientMessage::CastSpell {
            spell: spell.into(),
            target,
        })
        .await
        .unwrap();
}

async fn account(s: &TestServer, name: &str) -> u64 {
    s.store
        .find_account(&name.to_lowercase())
        .await
        .unwrap()
        .unwrap()
        .id
}

/// Resposta a um `BuyItem`: preço total ou motivo da recusa.
async fn purchase(session: &mut ClientSession) -> Result<u64, String> {
    wait_for(session, "resposta de compra", |m| match m {
        ServerMessage::PurchaseCompleted { total_price, .. } => Some(Ok(*total_price)),
        ServerMessage::PurchaseRejected { reason } => Some(Err(reason.clone())),
        _ => None,
    })
    .await
}

/// Espera a entidade `name` aparecer (`EntitiesSpawned`) e devolve o id.
async fn entity_named(session: &mut ClientSession, name: &str) -> EntityInfo {
    wait_for(session, "EntitiesSpawned", |m| match m {
        ServerMessage::EntitiesSpawned(list) => list.iter().find(|e| e.name == name).cloned(),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn pvp_damage_death_and_respawn_in_every_mode() {
    for mode in PvpMode::ALL {
        let s = TestServer::start_with_content(
            config(GameplayConfig {
                pvp_mode: mode,
                respawn_secs: 1,
                respawn_protection_secs: 30,
                simulate_creatures: false,
                ..Default::default()
            }),
            content(FAR, FAR, FAR),
        )
        .await
        .unwrap();
        let mut harry = join(&s, "Harry").await;
        let grant = s.create_player("Draco").await.unwrap();
        s.set_experience("Draco", 60).await.unwrap();
        let mut draco = s.connect(&grant.session_token).await.unwrap();
        let (h, d) = (harry.welcome.player_id, draco.welcome.player_id);
        assert_eq!(draco.welcome.vitals, Vitals::full(500.0));
        let (mut hs, mut ds) = (0, 0);
        place(&harry, &mut hs, 0.0, 0.0).await;
        place(&draco, &mut ds, 500.0, 0.0).await;

        cast(&mut harry, "raio", Target::Player(d)).await;
        if mode == PvpMode::NoPvp {
            assert!(
                rejected(&mut harry).await.contains("não permite"),
                "{mode:?}"
            );
            s.shutdown().await;
            continue;
        }

        // Primeiro golpe: 300 de 500.
        let hit = wait_for(&mut draco, "Damaged", |m| match m {
            ServerMessage::Damaged(ev) if ev.target == Actor::Player(d) => Some(ev.clone()),
            _ => None,
        })
        .await;
        assert_eq!(hit.source, Some(Actor::Player(h)));
        assert_eq!(hit.spell.as_deref(), Some("raio"));
        assert_eq!((hit.amount, hit.vitals.health), (300.0, 200.0));

        // Segundo golpe derruba.
        cast(&mut harry, "raio", Target::Player(d)).await;
        let killer = wait_for(&mut draco, "Died", |m| match m {
            ServerMessage::Died { actor, killer } if *actor == Actor::Player(d) => Some(*killer),
            _ => None,
        })
        .await;
        assert_eq!(killer, Some(Actor::Player(h)));
        if mode == PvpMode::PvpEnforced {
            let (amount, total) = wait_for(&mut harry, "ExperienceGained", |m| match m {
                ServerMessage::ExperienceGained { amount, total, .. } => Some((*amount, *total)),
                _ => None,
            })
            .await;
            assert_eq!((amount, total), (60, 60), "diferença entre os dois");
        }

        // Derrotado: não apanha mais, não lança.
        cast(&mut harry, "raio", Target::Player(d)).await;
        assert!(rejected(&mut harry).await.contains("derrotado"));
        cast(&mut draco, "raio", Target::Player(h)).await;
        assert!(rejected(&mut draco).await.contains("derrotado"));

        // Pedido antes da hora: reaparece assim que der, onde caiu, com vida cheia.
        draco.control.send(&ClientMessage::Respawn).await.unwrap();
        let (position, vitals) = wait_for(&mut draco, "Respawned", |m| match m {
            ServerMessage::Respawned {
                player_id,
                position,
                vitals,
                ..
            } if *player_id == d => Some((*position, *vitals)),
            _ => None,
        })
        .await;
        assert_eq!(position, Vec3::new(500.0, 0.0, 0.0));
        assert_eq!(vitals, Vitals::full(500.0));

        // Proteção ao reaparecer.
        cast(&mut harry, "raio", Target::Player(d)).await;
        assert!(rejected(&mut harry).await.contains("protegido"));

        tokio::time::sleep(Duration::from_millis(300)).await;
        let (kp, vp) = (
            s.store.progress(account(&s, "Harry").await).await.unwrap(),
            s.store.progress(account(&s, "Draco").await).await.unwrap(),
        );
        assert_eq!((kp.pvp_kills, vp.pvp_deaths), (1, 1), "{mode:?}");
        let xp = if mode == PvpMode::PvpEnforced { 60 } else { 0 };
        assert_eq!(kp.experience, xp, "{mode:?}");
        s.shutdown().await;
    }
}

#[tokio::test]
async fn spell_rejections_cooldown_range_level_and_format() {
    let s = TestServer::start_with_content(
        config(GameplayConfig {
            pvp_mode: PvpMode::Pvp,
            simulate_creatures: false,
            ..Default::default()
        }),
        content(FAR, FAR, FAR),
    )
    .await
    .unwrap();
    let mut harry = join(&s, "Harry").await;
    let draco = join(&s, "Draco").await;
    let d = draco.welcome.player_id;
    let ids: Vec<&str> = harry.welcome.spells.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["cura", "lento", "mestre", "raio"]);
    let lento = harry
        .welcome
        .spells
        .iter()
        .find(|s| s.id == "lento")
        .unwrap();
    assert_eq!(
        (lento.effect.as_str(), lento.cooldown_ms),
        ("StupefySpellTool", 60_000)
    );

    // Sem posição conhecida pelo servidor.
    cast(&mut harry, "lento", Target::Point(Vec3::ZERO)).await;
    assert!(rejected(&mut harry).await.contains("posição"));

    let (mut hs, mut ds) = (0, 0);
    place(&harry, &mut hs, 0.0, 0.0).await;
    place(&draco, &mut ds, 3000.0, 0.0).await;

    cast(&mut harry, "raio", Target::Caster).await;
    assert!(
        rejected(&mut harry).await.contains("inválido"),
        "dano em si mesmo"
    );
    let h = harry.welcome.player_id;
    cast(&mut harry, "raio", Target::Player(h)).await;
    assert!(
        rejected(&mut harry).await.contains("inválido"),
        "dano em si mesmo"
    );

    cast(&mut harry, "nao_existe", Target::Caster).await;
    assert!(rejected(&mut harry).await.contains("desconhecido"));
    cast(&mut harry, "Raio!", Target::Caster).await;
    assert!(rejected(&mut harry).await.contains("inválido"), "formato");
    cast(&mut harry, "mestre", Target::Point(Vec3::ZERO)).await;
    assert!(rejected(&mut harry).await.contains("nível 5"));
    cast(&mut harry, "raio", Target::Player(d)).await;
    assert!(rejected(&mut harry).await.contains("alcance"));
    cast(&mut harry, "raio", Target::Entity(9999)).await;
    assert!(rejected(&mut harry).await.contains("não está mais"));
    cast(&mut harry, "cura", Target::Entity(1)).await;
    assert!(rejected(&mut harry).await.contains("inválido"));

    // Recarga: o primeiro passa (sem resposta), o segundo é recusado.
    cast(
        &mut harry,
        "lento",
        Target::Point(Vec3::new(100.0, 0.0, 0.0)),
    )
    .await;
    cast(
        &mut harry,
        "lento",
        Target::Point(Vec3::new(100.0, 0.0, 0.0)),
    )
    .await;
    let reason = rejected(&mut harry).await;
    assert!(reason.contains("recarga"), "{reason}");
    s.shutdown().await;
}

#[tokio::test]
async fn hostile_creature_chases_and_attacks() {
    let s = TestServer::start_with_content(
        config(GameplayConfig {
            simulate_creatures: true,
            ..Default::default()
        }),
        content(FAR, "[1000.0, 0.0, 0.0]", FAR),
    )
    .await
    .unwrap();
    let mut neville = join(&s, "Neville").await;
    let me = neville.welcome.player_id;
    let mut seq = 0;
    place(&neville, &mut seq, 0.0, 0.0).await;

    let fera = entity_named(&mut neville, "Fera").await;
    assert_eq!(fera.kind, EntityKind::Creature);
    assert_eq!(fera.disposition, Disposition::Hostile);
    assert!(fera.attackable && !fera.interactive);

    // Estados da fera chegam por datagrama e mostram a perseguição.
    let moving = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(ServerDatagram::Entities(snap)) = neville.recv_datagram().await
                && let Some(st) = snap.entities.iter().find(|e| e.entity == fera.entity)
                && matches!(st.action, EntityAction::Move | EntityAction::Attack)
                && st.position.x < 1000.0
            {
                return *st;
            }
        }
    })
    .await
    .expect("a fera não se moveu");
    assert!(moving.position.x > 0.0, "parou antes do jogador");

    let hit = wait_for(&mut neville, "Damaged pela fera", |m| match m {
        ServerMessage::Damaged(ev) if ev.target == Actor::Player(me) => Some(ev.clone()),
        _ => None,
    })
    .await;
    assert_eq!(hit.source, Some(Actor::Entity(fera.entity)));
    assert_eq!(hit.amount, 20.0);
    assert_eq!(hit.vitals.health, 480.0);
    s.shutdown().await;
}

#[tokio::test]
async fn defeated_creature_gives_persisted_xp_and_loot() {
    let s = TestServer::start_with_content(
        config(GameplayConfig {
            starting_gold: 100,
            ..Default::default()
        }),
        content("[800.0, 0.0, 0.0]", FAR, FAR),
    )
    .await
    .unwrap();
    let mut luna = join(&s, "Luna").await;
    let mut seq = 0;
    place(&luna, &mut seq, 0.0, 0.0).await;
    let lobo = entity_named(&mut luna, "Lobo").await;
    assert_eq!(lobo.vitals, Vitals::full(10.0));

    cast(&mut luna, "raio", Target::Entity(lobo.entity)).await;
    let hit = wait_for(&mut luna, "Damaged no lobo", |m| match m {
        ServerMessage::Damaged(ev) if ev.target == Actor::Entity(lobo.entity) => Some(ev.clone()),
        _ => None,
    })
    .await;
    assert_eq!((hit.amount, hit.vitals.health), (10.0, 0.0));
    wait_for(&mut luna, "Died", |m| match m {
        ServerMessage::Died { actor, .. } if *actor == Actor::Entity(lobo.entity) => Some(()),
        _ => None,
    })
    .await;
    let (amount, total, level) = wait_for(&mut luna, "ExperienceGained", |m| match m {
        ServerMessage::ExperienceGained {
            amount,
            total,
            level,
            ..
        } => Some((*amount, *total, *level)),
        _ => None,
    })
    .await;
    assert_eq!((amount, total, level), (150, 150, 2));
    let (items, gold) = wait_for(&mut luna, "ItemsReceived", |m| match m {
        ServerMessage::ItemsReceived { items, gold, .. } => Some((items.clone(), *gold)),
        _ => None,
    })
    .await;
    let osso = vec![ItemStack {
        item: "osso".into(),
        quantity: 2,
    }];
    assert_eq!((items, gold), (osso.clone(), 7));
    let inventory = wait_for(&mut luna, "Inventory", |m| match m {
        ServerMessage::Inventory(inv) => Some(inv.clone()),
        _ => None,
    })
    .await;
    let expected = Inventory {
        gold: 107,
        items: osso,
    };
    assert_eq!(inventory, expected);
    // Subiu para o nível 2: vida máxima 525.
    let vitals = wait_for(&mut luna, "VitalsChanged", |m| match m {
        ServerMessage::VitalsChanged { vitals, .. } => Some(*vitals),
        _ => None,
    })
    .await;
    assert_eq!(vitals.max_health, 525.0);

    // Morta não apanha de novo.
    cast(&mut luna, "raio", Target::Entity(lobo.entity)).await;
    assert!(rejected(&mut luna).await.contains("derrotado"));

    tokio::time::sleep(Duration::from_millis(300)).await;
    let id = account(&s, "Luna").await;
    assert_eq!(s.store.progress(id).await.unwrap().experience, 150);
    assert_eq!(s.store.inventory(id, 100).await.unwrap(), expected);

    let metrics = s.handle.metrics().await;
    assert_eq!((metrics.entities_total, metrics.entities_alive), (3, 2));
    assert_eq!(metrics.players, 1);
    assert!(metrics.tick > 0 && metrics.messages_sent > 0 && metrics.datagrams_sent > 0);
    assert!(metrics.tick_max_ms >= metrics.tick_avg_ms);
    s.shutdown().await;
}

#[tokio::test]
async fn shop_checks_gold_stock_and_distance() {
    let s = TestServer::start_with_content(
        config(GameplayConfig {
            starting_gold: 100,
            simulate_creatures: false,
            ..Default::default()
        }),
        content(FAR, FAR, "[300.0, 0.0, 0.0]"),
    )
    .await
    .unwrap();
    let mut ginny = join(&s, "Ginny").await;
    assert_eq!(ginny.welcome.inventory.gold, 100);
    let mut seq = 0;
    place(&ginny, &mut seq, 0.0, 0.0).await;
    let npc = entity_named(&mut ginny, "Vendedora").await;
    assert_eq!(npc.kind, EntityKind::Npc);
    assert!(npc.interactive && !npc.attackable);

    ginny
        .control
        .send(&ClientMessage::Interact { entity: npc.entity })
        .await
        .unwrap();
    let dialogue = wait_for(&mut ginny, "Dialogue", |m| match m {
        ServerMessage::Dialogue(d) => Some(d.clone()),
        _ => None,
    })
    .await;
    assert_eq!(dialogue.lines, ["Olá, bruxo!"]);
    assert_eq!(
        dialogue.shop[0],
        ShopOffer {
            item: "pocao".into(),
            name: "Poção".into(),
            price: 30,
            stock: Some(2),
        }
    );
    assert_eq!(dialogue.shop[1].stock, None);

    let buy = |item: &str, quantity| ClientMessage::BuyItem {
        npc: npc.entity,
        item: item.into(),
        quantity,
    };

    ginny.control.send(&buy("pocao", 1)).await.unwrap();
    assert_eq!(purchase(&mut ginny).await, Ok(30));
    ginny.control.send(&buy("pocao", 2)).await.unwrap();
    assert!(purchase(&mut ginny).await.unwrap_err().contains("restam 1"));
    ginny.control.send(&buy("osso", 1)).await.unwrap();
    assert!(purchase(&mut ginny).await.unwrap_err().contains("ouro"));
    ginny.control.send(&buy("nada", 1)).await.unwrap();
    assert!(purchase(&mut ginny).await.unwrap_err().contains("venda"));
    ginny.control.send(&buy("pocao", 0)).await.unwrap();
    assert!(
        purchase(&mut ginny)
            .await
            .unwrap_err()
            .contains("quantidade")
    );
    ginny.control.send(&buy("pocao", 1)).await.unwrap();
    assert_eq!(purchase(&mut ginny).await, Ok(30));
    ginny.control.send(&buy("pocao", 1)).await.unwrap();
    assert!(purchase(&mut ginny).await.unwrap_err().contains("restam 0"));

    // Longe da loja.
    place(&ginny, &mut seq, 4000.0, 0.0).await;
    ginny.control.send(&buy("osso", 1)).await.unwrap();
    assert!(purchase(&mut ginny).await.unwrap_err().contains("perto"));

    tokio::time::sleep(Duration::from_millis(300)).await;
    let id = account(&s, "Ginny").await;
    assert_eq!(
        s.store.inventory(id, 100).await.unwrap(),
        Inventory {
            gold: 40,
            items: vec![ItemStack {
                item: "pocao".into(),
                quantity: 2
            }],
        }
    );
    s.shutdown().await;
}

#[tokio::test]
async fn welcome_brings_world_time_vitals_and_inventory() {
    let s = TestServer::start_with_content(
        ServerConfig {
            gameplay: GameplayConfig {
                starting_gold: 250,
                player_base_health: 800.0,
                ..Default::default()
            },
            world: WorldConfig {
                start_hour: 15.0,
                day_length_minutes: 0.0,
                dynamic_weather: false,
                start_weather: Weather::Rain,
                ..Default::default()
            },
            ..Default::default()
        },
        content(FAR, FAR, FAR),
    )
    .await
    .unwrap();
    let hermione = join(&s, "Hermione").await;
    let w = &hermione.welcome;
    assert_eq!(
        w.world_time,
        WorldTime {
            hour: 15.0,
            day_length_secs: 0,
            weather: Weather::Rain,
        }
    );
    assert_eq!(w.vitals, Vitals::full(800.0));
    assert_eq!((w.level, w.experience), (1, 0));
    assert_eq!(w.inventory.gold, 250);
    assert_eq!(w.spells.len(), 4);
    s.shutdown().await;

    // Relógio andando: dia de 24 min começando às 6h.
    let s = TestServer::start_with_content(
        ServerConfig {
            world: WorldConfig {
                start_hour: 6.0,
                day_length_minutes: 24.0,
                ..Default::default()
            },
            ..Default::default()
        },
        ContentPack::default(),
    )
    .await
    .unwrap();
    let ron = join(&s, "Ron").await;
    let t = ron.welcome.world_time;
    assert_eq!(t.day_length_secs, 1440);
    assert!((6.0..6.1).contains(&t.hour), "{}", t.hour);
    assert_eq!(t.weather, Weather::Clear);
    s.shutdown().await;
}
