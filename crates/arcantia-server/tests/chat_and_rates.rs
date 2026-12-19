//! Chat global, rates e experiência do PvP Enforced de ponta a ponta: servidor real em 127.0.0.1
//! (banco em memória) + clientes reais (`arcantia-net`).

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::PathBuf;
use std::time::{Duration, Instant};

use arcantia_net::ClientSession;
use arcantia_protocol::*;
use arcantia_server::ServerConfig;
use arcantia_server::config::{ChatConfig, GameplayConfig, RatesConfig};
use arcantia_server::content::ContentPack;
use arcantia_server::testkit::TestServer;

/// Espera a primeira mensagem que `pick` aceitar, descartando as outras.
async fn wait_for<T>(
    session: &mut ClientSession,
    what: &str,
    mut pick: impl FnMut(&ServerMessage) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(8), async {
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

/// Próxima mensagem do chat: (remetente, texto).
async fn heard(session: &mut ClientSession) -> (PlayerId, String) {
    wait_for(session, "Chat", |m| match m {
        ServerMessage::Chat { from, text } => Some((*from, text.clone())),
        _ => None,
    })
    .await
}

async fn history(session: &mut ClientSession) -> Vec<ChatEntry> {
    wait_for(session, "ChatHistory", |m| match m {
        ServerMessage::ChatHistory(list) => Some(list.clone()),
        _ => None,
    })
    .await
}

async fn notice(session: &mut ClientSession) -> String {
    wait_for(session, "Notice", |m| match m {
        ServerMessage::Notice { text } => Some(text.clone()),
        _ => None,
    })
    .await
}

async fn say(session: &mut ClientSession, text: &str) {
    session
        .control
        .send(&ClientMessage::Chat { text: text.into() })
        .await
        .unwrap();
}

async fn join(s: &TestServer, name: &str) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

/// Conta + personagem com `experience` no banco + conexão.
async fn join_with_xp(s: &TestServer, name: &str, experience: u64) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    s.set_experience(name, experience).await.unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

#[tokio::test]
async fn chat_is_global_stored_and_replayed() {
    let config = ServerConfig {
        chat: ChatConfig {
            history_on_join: 2,
            ..Default::default()
        },
        ..Default::default()
    };
    let s = TestServer::start(config.clone()).await.unwrap();
    let mut luna = join(&s, "Luna").await;
    let mut ron = join(&s, "Ron").await;
    let (l, r) = (luna.welcome.player_id, ron.welcome.player_id);
    // Longe um do outro (muito além do alcance de visão): o chat é global mesmo assim.
    for (session, x) in [(&luna, 0.0), (&ron, 1_900_000.0)] {
        session
            .send_state(PlayerState {
                seq: 1,
                position: Vec3::new(x, 0.0, 0.0),
                ..Default::default()
            })
            .unwrap();
    }
    say(&mut luna, "  olá,\nmundo!\u{202E}  ").await;
    for session in [&mut luna, &mut ron] {
        assert_eq!(heard(session).await, (l, "olá, mundo!".into()));
    }
    say(&mut ron, "oi 🧙").await;
    say(&mut ron, "tudo bem?").await;
    for session in [&mut luna, &mut ron] {
        assert_eq!(heard(session).await, (r, "oi 🧙".into()));
        assert_eq!(heard(session).await, (r, "tudo bem?".into()));
    }

    // Quem entra recebe as últimas (2) e depois só as novas, sem repetição.
    let mut neville = join(&s, "Neville").await;
    let expected = |list: &[ChatEntry]| {
        list.iter()
            .map(|e| (e.nickname.clone(), e.text.clone()))
            .collect::<Vec<_>>()
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    let got = history(&mut neville).await;
    assert_eq!(
        expected(&got),
        [pair("Ron", "oi 🧙"), pair("Ron", "tudo bem?")]
    );
    assert!(got.iter().all(|e| e.sent_at > 1_700_000_000));
    say(&mut luna, "bem-vindo").await;
    assert_eq!(heard(&mut neville).await, (l, "bem-vindo".into()));

    // Tudo no banco, com conta e apelido, inclusive o que chegou logo antes de desligar.
    let store = s.store.clone();
    let (luna_id, ron_id) = (
        s.account_id("Luna").await.unwrap(),
        s.account_id("Ron").await.unwrap(),
    );
    s.shutdown().await;
    let log = store.chat_log(None, None, 10).await.unwrap();
    let rows: Vec<_> = log
        .iter()
        .rev()
        .map(|m| {
            (
                m.record.account_id,
                m.record.nickname.as_str(),
                m.record.text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (luna_id, "Luna", "olá, mundo!"),
            (ron_id, "Ron", "oi 🧙"),
            (ron_id, "Ron", "tudo bem?"),
            (luna_id, "Luna", "bem-vindo"),
        ]
    );

    // A conversa continua depois de reiniciar o servidor.
    let s = TestServer::start_with_store(config, ContentPack::default(), store)
        .await
        .unwrap();
    let mut ginny = join(&s, "Ginny").await;
    assert_eq!(
        expected(&history(&mut ginny).await),
        [pair("Ron", "tudo bem?"), pair("Luna", "bem-vindo")]
    );
    s.shutdown().await;
}

#[tokio::test]
async fn chat_flood_and_invalid_text_are_refused() {
    let s = TestServer::start(ServerConfig {
        chat: ChatConfig {
            flood_max_messages: 3,
            flood_window_secs: 4,
            ..Default::default()
        },
        ..Default::default()
    })
    .await
    .unwrap();
    let grant = s.create_player("Draco").await.unwrap();
    let mut draco = s.connect(&grant.session_token).await.unwrap();
    let mut harry = join(&s, "Harry").await;
    let d = draco.welcome.player_id;

    say(&mut draco, &"x".repeat(validate::CHAT_MAX + 1)).await;
    assert!(notice(&mut draco).await.contains("excede"));
    for i in 0..50 {
        say(&mut draco, &format!("spam {i}")).await;
    }
    // A inválida gastou 1 das 3: passam duas, e há um aviso só.
    for session in [&mut draco, &mut harry] {
        assert_eq!(heard(session).await, (d, "spam 0".into()));
        assert_eq!(heard(session).await, (d, "spam 1".into()));
    }
    assert!(notice(&mut draco).await.contains("rápido demais"));

    // Sair e entrar não zera o limite.
    drop(draco);
    let mut draco = s.connect(&grant.session_token).await.unwrap();
    let d2 = draco.welcome.player_id;
    say(&mut draco, "voltei").await;

    // O limite é por jogador.
    say(&mut harry, "para com isso").await;
    let h = harry.welcome.player_id;
    assert_eq!(heard(&mut harry).await, (h, "para com isso".into()));
    // Nada além disso chegou ao Draco (nem spam, nem o "voltei", nem outro aviso).
    let next = wait_for(&mut draco, "chat do Harry", |m| match m {
        ServerMessage::Notice { .. } | ServerMessage::Chat { .. } => Some(m.clone()),
        _ => None,
    })
    .await;
    assert_eq!(
        next,
        ServerMessage::Chat {
            from: h,
            text: "para com isso".into()
        }
    );

    // Passada a janela, volta a falar.
    tokio::time::sleep(Duration::from_millis(4_100)).await;
    say(&mut draco, "desculpa").await;
    assert_eq!(heard(&mut harry).await, (d2, "desculpa".into()));

    let store = s.store.clone();
    s.shutdown().await;
    let log = store.chat_log(None, None, 100).await.unwrap();
    assert_eq!(log.len(), 4, "só o que foi distribuído é gravado");
}

/// Experiência total para chegar a cada nível com `level_xp_base = 100`.
const LEVEL_5: u64 = 3_000;
const LEVEL_10: u64 = 28_500;
const LEVEL_11: u64 = 38_500;

fn enforced(pvp_max_level_diff: u32, exp: f64) -> ServerConfig {
    ServerConfig {
        gameplay: GameplayConfig {
            pvp_mode: PvpMode::PvpEnforced,
            pvp_max_level_diff,
            ..Default::default()
        },
        rates: RatesConfig {
            exp,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// (XP ganho, total, nível) do `ExperienceGained`.
async fn experience(session: &mut ClientSession) -> (u64, u64, u32) {
    wait_for(session, "ExperienceGained", |m| match m {
        ServerMessage::ExperienceGained {
            amount,
            total,
            level,
            ..
        } => Some((*amount, *total, *level)),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn pvp_enforced_pays_the_difference_within_the_level_limit() {
    let s = TestServer::start(enforced(5, 1.0)).await.unwrap();
    let mut neville = join_with_xp(&s, "Neville", LEVEL_5).await;
    let mut bellatrix = join_with_xp(&s, "Bellatrix", LEVEL_11).await;
    let mut draco = join_with_xp(&s, "Draco", LEVEL_10).await;
    assert_eq!(
        [&neville, &draco, &bellatrix].map(|p| p.welcome.level),
        [5, 10, 11]
    );
    let rules = neville.welcome.rules;
    assert_eq!((rules.pvp_max_level_diff, rules.exp_rate), (5, 1.0));
    let (n, d, b) = (
        neville.welcome.player_id,
        draco.welcome.player_id,
        bellatrix.welcome.player_id,
    );

    // 6 níveis acima: conta como abate, mas não rende. 5 níveis acima: rende a diferença.
    s.handle.player_killed(n, b).await;
    s.handle.player_killed(n, d).await;
    assert_eq!(experience(&mut neville).await, (25_500, LEVEL_10, 10));
    // Agora iguais em experiência: nenhum dos dois rende para o outro.
    s.handle.player_killed(n, d).await;
    s.handle.player_killed(d, n).await;
    // Mais forte derrotando mais fraco também não. Agora a Bellatrix está 1 nível acima.
    s.handle.player_killed(b, n).await;
    s.handle.player_killed(d, b).await;
    assert_eq!(experience(&mut draco).await, (10_000, LEVEL_11, 11));
    s.handle.notice("fim").await;
    for session in [&mut neville, &mut bellatrix] {
        let next = wait_for(session, "fim", |m| match m {
            ServerMessage::ExperienceGained { .. } | ServerMessage::Notice { .. } => {
                Some(m.clone())
            }
            _ => None,
        })
        .await;
        assert_eq!(next, ServerMessage::Notice { text: "fim".into() });
    }

    let store = s.store.clone();
    let ids = [
        s.account_id("Neville").await.unwrap(),
        s.account_id("Draco").await.unwrap(),
        s.account_id("Bellatrix").await.unwrap(),
    ];
    s.shutdown().await;
    let mut saved = Vec::new();
    for id in ids {
        let p = store.progress(id).await.unwrap();
        saved.push((p.experience, p.level, p.pvp_kills, p.pvp_deaths));
    }
    assert_eq!(
        saved,
        [
            (LEVEL_10, 10, 3, 2),
            (LEVEL_11, 11, 2, 2),
            (LEVEL_11, 11, 1, 2)
        ]
    );
}

#[tokio::test]
async fn pvp_enforced_applies_rate_and_unlimited_level_gap() {
    let s = TestServer::start(enforced(0, 2.0)).await.unwrap();
    let mut colin = join(&s, "Colin").await;
    let voldemort = join_with_xp(&s, "Tom", LEVEL_11).await;
    s.handle
        .player_killed(colin.welcome.player_id, voldemort.welcome.player_id)
        .await;
    let (amount, total, level) = experience(&mut colin).await;
    assert_eq!((amount, total), (2 * LEVEL_11, 2 * LEVEL_11));
    assert_eq!(level, 13, "65.000 para o 13, 81.900 para o 14");
    // Vida máxima acompanha o nível novo.
    let max = wait_for(&mut colin, "VitalsChanged", |m| match m {
        ServerMessage::VitalsChanged { vitals, .. } => Some(vitals.max_health),
        _ => None,
    })
    .await;
    assert_eq!(max, 500.0 + 12.0 * 25.0);
    s.shutdown().await;
}

const WOLF: &str = r#"
[[item]]
id = "osso"
name = "Osso"
max_stack = 1000

[[spell]]
id = "raio"
name = "Raio"
effect = "ConfringoSpellTool"
amount = 300.0
range = 2000.0

[[creature]]
id = "lobo"
name = "Lobo"
archetype = "BP_Enemy_Character_C"
attitude = "neutral"
health = 10.0
damage = { min = 5.0, max = 5.0 }
experience = 150
respawn_secs = 1
gold = { min = 7, max = 7 }
loot = [{ item = "osso", chance = 1.0, min = 2, max = 2 }]

[[spawn]]
id = "lobo"
entity = "lobo"
position = [800.0, 0.0, 0.0]
"#;

#[tokio::test]
async fn rates_multiply_creature_xp_loot_and_respawn() {
    let content = ContentPack::from_sources([(PathBuf::from("lobo.toml"), WOLF)]).unwrap();
    let s = TestServer::start_with_content(
        ServerConfig {
            gameplay: GameplayConfig {
                starting_gold: 0,
                ..Default::default()
            },
            rates: RatesConfig {
                exp: 1.5,
                loot: 3.0,
                spawn: 0.5,
            },
            ..Default::default()
        },
        content,
    )
    .await
    .unwrap();
    let mut luna = join(&s, "Luna").await;
    for seq in 1..=3 {
        luna.send_state(PlayerState {
            seq,
            ..Default::default()
        })
        .unwrap();
    }
    let wolf = wait_for(&mut luna, "EntitiesSpawned", |m| match m {
        ServerMessage::EntitiesSpawned(list) => list.first().map(|e| e.entity),
        _ => None,
    })
    .await;
    luna.control
        .send(&ClientMessage::CastSpell {
            spell: "raio".into(),
            target: Target::Entity(wolf),
        })
        .await
        .unwrap();
    let died = wait_for(&mut luna, "Died", |m| {
        matches!(m, ServerMessage::Died { .. }).then(Instant::now)
    })
    .await;
    assert_eq!(experience(&mut luna).await, (225, 225, 2));
    let (items, gold) = wait_for(&mut luna, "ItemsReceived", |m| match m {
        ServerMessage::ItemsReceived { items, gold, .. } => Some((items.clone(), *gold)),
        _ => None,
    })
    .await;
    assert_eq!((items[0].quantity, gold), (6, 21));
    // 1 s de conteúdo com rate 0.5 = 2 s.
    wait_for(&mut luna, "lobo de volta", |m| match m {
        ServerMessage::EntitiesSpawned(list) if list.iter().any(|e| e.entity == wolf) => Some(()),
        ServerMessage::VitalsChanged { actor, .. } if *actor == Actor::Entity(wolf) => Some(()),
        _ => None,
    })
    .await;
    let waited = died.elapsed().as_secs_f32();
    assert!((1.8..3.5).contains(&waited), "{waited} s");
    s.shutdown().await;
}

/// O nível gravado por uma curva antiga é recalculado, e a sessão que substitui outra da mesma
/// conta continua com o que a antiga ganhou.
#[tokio::test]
async fn level_is_recomputed_and_reconnect_keeps_gains() {
    let s = TestServer::start(enforced(0, 1.0)).await.unwrap();
    let grant = s.create_player("Harry").await.unwrap();
    s.set_experience("Harry", 499).await.unwrap(); // gravado como nível 1
    let harry = s.connect(&grant.session_token).await.unwrap();
    assert_eq!((harry.welcome.level, harry.welcome.experience), (2, 499));
    let draco = join_with_xp(&s, "Draco", LEVEL_5).await;
    s.handle
        .player_killed(harry.welcome.player_id, draco.welcome.player_id)
        .await;
    // Entra de novo sem sair antes.
    let again = s.connect(&grant.session_token).await.unwrap();
    assert_eq!(
        (again.welcome.level, again.welcome.experience),
        (5, LEVEL_5)
    );

    // Saiu de vez e voltou logo: o estado vem da memória do mundo, não de um banco atrasado.
    again.leave().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    s.set_experience("Harry", 0).await.unwrap(); // como se a gravação ainda não tivesse chegado
    let back = s.connect(&grant.session_token).await.unwrap();
    assert_eq!((back.welcome.level, back.welcome.experience), (5, LEVEL_5));
    s.shutdown().await;
}

/// Reconectar não devolve a vida nem desfaz a derrota (e o abate já valeu para quem derrotou).
#[tokio::test]
async fn reconnecting_does_not_undo_damage_or_defeat() {
    let content = ContentPack::from_sources([(PathBuf::from("lobo.toml"), WOLF)]).unwrap();
    let mut config = enforced(0, 1.0);
    config.gameplay.respawn_secs = 1;
    config.gameplay.player_regen_per_sec = 0.0;
    let s = TestServer::start_with_content(config, content)
        .await
        .unwrap();
    let mut harry = join(&s, "Harry").await;
    let grant = s.create_player("Draco").await.unwrap();
    s.set_experience("Draco", 60).await.unwrap();
    let mut draco = s.connect(&grant.session_token).await.unwrap();
    let place = |session: &ClientSession| {
        for seq in 1..=3 {
            session
                .send_state(PlayerState {
                    seq,
                    ..Default::default()
                })
                .unwrap();
        }
    };
    place(&harry);
    for left in [200.0, 0.0] {
        place(&draco);
        tokio::time::sleep(Duration::from_millis(200)).await;
        harry
            .control
            .send(&ClientMessage::CastSpell {
                spell: "raio".into(),
                target: Target::Player(draco.welcome.player_id),
            })
            .await
            .unwrap();
        wait_for(&mut draco, "Damaged", |m| {
            matches!(m, ServerMessage::Damaged(_)).then_some(())
        })
        .await;
        draco = s.connect(&grant.session_token).await.unwrap();
        assert_eq!(draco.welcome.vitals.health, left);
        assert!(
            draco.welcome.character.spawn.is_some(),
            "volta de onde saiu, sem esperar o banco"
        );
    }
    assert_eq!(experience(&mut harry).await, (60, 60, 1));
    // Voltou derrotado: é avisado e reaparece pelo caminho normal.
    let d = draco.welcome.player_id;
    wait_for(&mut draco, "Died", |m| match m {
        ServerMessage::Died { actor, .. } if *actor == Actor::Player(d) => Some(()),
        _ => None,
    })
    .await;
    draco.control.send(&ClientMessage::Respawn).await.unwrap();
    let health = wait_for(&mut draco, "Respawned", |m| match m {
        ServerMessage::Respawned { vitals, .. } => Some(vitals.health),
        _ => None,
    })
    .await;
    assert_eq!(health, 500.0);
    s.shutdown().await;
}
