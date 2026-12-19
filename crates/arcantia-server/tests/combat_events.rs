//! Destinatários dos eventos de combate: os envolvidos recebem sempre; os demais, só quem vê o ator
//! pela área de interesse (o mesmo conjunto que recebe os estados dele). Servidor real em
//! 127.0.0.1 (banco em memória) + clientes reais (`arcantia-net`).

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::PathBuf;
use std::time::Duration;

use arcantia_net::ClientSession;
use arcantia_protocol::*;
use arcantia_server::ServerConfig;
use arcantia_server::config::GameplayConfig;
use arcantia_server::content::ContentPack;
use arcantia_server::testkit::TestServer;

const CONTENT: &str = r#"
[[spell]]
id = "raio"
name = "Raio"
effect = "ConfringoSpellTool"
amount = 100.0
range = 2000.0
"#;

/// Mensagens até a primeira que `pick` aceitar (inclusive).
async fn until(
    session: &mut ClientSession,
    what: &str,
    mut pick: impl FnMut(&ServerMessage) -> bool,
) -> Vec<ServerMessage> {
    tokio::time::timeout(Duration::from_secs(5), async {
        let mut seen = Vec::new();
        loop {
            let msg = session.control.recv::<ServerMessage>().await.unwrap();
            let done = pick(&msg);
            seen.push(msg);
            if done {
                return seen;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("tempo esgotado esperando {what}"))
}

async fn join(s: &TestServer, name: &str) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

async fn place(session: &ClientSession, x: f32) {
    for seq in 1..=3 {
        session
            .send_state(PlayerState {
                seq,
                position: Vec3::new(x, 0.0, 0.0),
                ..Default::default()
            })
            .unwrap();
    }
}

fn damaged(msg: &ServerMessage, target: PlayerId) -> bool {
    matches!(msg, ServerMessage::Damaged(ev) if ev.target == Actor::Player(target))
}

#[tokio::test]
async fn combat_events_go_to_those_involved_and_to_who_sees_the_actor() {
    // Teto de 1 jogador visível: numa linha, cada um vê só o vizinho mais perto.
    //   Luna (-300) → Harry · Harry (0) → Luna · Draco (500) → Neville · Neville (900) → Draco
    // Todos estão a menos de `view_distance` uns dos outros (o critério antigo mandava tudo a todos).
    let s = TestServer::start_with_content(
        ServerConfig {
            tick_rate: 30,
            gameplay: GameplayConfig {
                pvp_mode: PvpMode::Pvp,
                view_distance: 5000.0,
                max_visible_players: 1,
                simulate_creatures: false,
                ..Default::default()
            },
            ..Default::default()
        },
        ContentPack::from_sources([(PathBuf::from("teste.toml"), CONTENT)]).unwrap(),
    )
    .await
    .unwrap();
    let mut luna = join(&s, "Luna").await;
    let mut harry = join(&s, "Harry").await;
    let mut draco = join(&s, "Draco").await;
    let mut neville = join(&s, "Neville").await;
    let (h, d) = (harry.welcome.player_id, draco.welcome.player_id);
    place(&luna, -300.0).await;
    place(&harry, 0.0).await;
    place(&draco, 500.0).await;
    place(&neville, 900.0).await;
    // Alguns ticks para a área de interesse ser calculada com as quatro posições.
    tokio::time::sleep(Duration::from_millis(300)).await;

    harry
        .control
        .send(&ClientMessage::CastSpell {
            spell: "raio".into(),
            target: Target::Player(d),
        })
        .await
        .unwrap();

    // Envolvidos: a vítima e o atacante (que nem vê a vítima: vê só a Luna).
    let seen = until(&mut draco, "Damaged na vítima", |m| damaged(m, d)).await;
    assert!(
        seen.iter().any(
            |m| matches!(m, ServerMessage::SpellCast { caster, .. } if *caster == Actor::Player(h))
        ),
        "o alvo do feitiço recebe o SpellCast"
    );
    until(&mut harry, "Damaged no atacante", |m| damaged(m, d)).await;

    // Quem vê a vítima recebe o dano, mas não o feitiço de quem ele não vê.
    let seen = until(&mut neville, "Damaged em quem vê a vítima", |m| {
        damaged(m, d)
    })
    .await;
    assert!(
        !seen
            .iter()
            .any(|m| matches!(m, ServerMessage::SpellCast { .. })),
        "Neville não vê o Harry: {seen:?}"
    );

    // Luna vê o Harry (recebe o SpellCast) mas não a vítima: não recebe o Damaged. O chat, que
    // vai para todos, entra na fila dela depois do que o golpe teria gerado.
    harry
        .control
        .send(&ClientMessage::Chat { text: "fim".into() })
        .await
        .unwrap();
    let seen = until(
        &mut luna,
        "chat",
        |m| matches!(m, ServerMessage::Chat { text, .. } if text == "fim"),
    )
    .await;
    assert!(
        seen.iter().any(
            |m| matches!(m, ServerMessage::SpellCast { caster, .. } if *caster == Actor::Player(h))
        ),
        "Luna vê o Harry: {seen:?}"
    );
    assert!(
        !seen.iter().any(|m| damaged(m, d)),
        "Luna não vê o Draco e não pode receber o dano dele: {seen:?}"
    );
    s.shutdown().await;
}
