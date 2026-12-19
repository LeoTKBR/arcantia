//! Testes do mapa dentro do mundo (com jogadores de verdade no ator, sem sessão de rede).

use std::time::Instant;

use arcantia_net::{CertVerification, ServerIdentity};
use arcantia_protocol::{
    Appearance, Character, Inventory, NativeObject, PlayerState, Rot3, Transform,
};
use tokio::sync::mpsc;

use super::*;
use crate::config::ServerConfig;
use crate::db::Role;
use crate::map::{ObjectDef, TeleportDef, WaypointDef, ZoneShape};
use crate::world::progression::Progress;
use crate::world::rng::Rng;
use crate::world::{JoinRequest, WorldIo};

/// Uma conexão QUIC de verdade (o mundo guarda uma por jogador). Os endpoints precisam continuar
/// vivos enquanto a conexão for usada.
struct Link {
    _server: quinn::Endpoint,
    _client: quinn::Endpoint,
    _accepted: quinn::Connection,
    connection: quinn::Connection,
}

async fn link() -> Link {
    let identity = ServerIdentity::generate().unwrap();
    let server = arcantia_net::endpoint::server(([127, 0, 0, 1], 0).into(), &identity).unwrap();
    let addr = server.local_addr().unwrap();
    let client =
        arcantia_net::endpoint::client(CertVerification::Pinned(identity.fingerprint()), addr)
            .unwrap();
    let accepting = server.clone();
    let accept = tokio::spawn(async move { accepting.accept().await.unwrap().await.unwrap() });
    let connection = client
        .connect(addr, arcantia_protocol::TLS_SERVER_NAME)
        .unwrap()
        .await
        .unwrap();
    Link {
        _accepted: accept.await.unwrap(),
        _server: server,
        _client: client,
        connection,
    }
}

fn world(view_distance: f32) -> World {
    let (persist, _) = mpsc::channel(8);
    let (chat, _) = mpsc::channel(8);
    let io = WorldIo {
        persist,
        chat,
        recent_chat: Vec::new(),
        mods: None,
    };
    let mut config = ServerConfig::default();
    config.gameplay.view_distance = view_distance;
    World::new(config, ContentPack::default(), 1, io, Rng::new(7))
}

/// Põe um jogador no mundo. A fila de saída é devolvida para não fechar.
fn join(
    w: &mut World,
    link: &Link,
    account_id: AccountId,
) -> (PlayerId, mpsc::Receiver<ServerMessage>) {
    let (outbound, rx) = mpsc::channel(super::super::OUTBOUND_CAPACITY);
    let joined = w
        .join(JoinRequest {
            account_id,
            username: format!("Jogador{account_id}"),
            role: Role::Player,
            character: Character {
                name: format!("Jogador{account_id}"),
                appearance: Appearance::default(),
                look: None,
                spawn: None,
            },
            progress: Progress {
                level: 1,
                ..Progress::default()
            },
            inventory: Inventory::default(),
            waypoints: BTreeSet::new(),
            client_version: "teste".into(),
            connection: link.connection.clone(),
            outbound,
        })
        .unwrap();
    (joined.welcome.player_id, rx)
}

fn place(w: &mut World, pid: PlayerId, seq: u32, position: Vec3) {
    w.update_state(
        pid,
        PlayerState {
            seq,
            position,
            rotation: Rot3::default(),
            ..PlayerState::default()
        },
    );
}

fn native(i: usize) -> NativeObject {
    NativeObject {
        class: "BP_Door_C".into(),
        name: format!("BP_Door_{i}"),
        transform: Transform::default(),
    }
}

#[tokio::test]
async fn export_gives_up_on_timeout_and_when_the_player_leaves() {
    let link = link().await;
    let mut w = world(20_000.0);
    let (pid, _rx) = join(&mut w, &link, 1);

    // Sem resposta: vence o prazo.
    let (reply, mut rx) = oneshot::channel();
    w.request_map_export(pid, 5_000.0, reply);
    let request = w.map.export.as_ref().unwrap().request;
    w.expire_map_export(Instant::now());
    assert!(rx.try_recv().is_err(), "ainda no prazo");
    w.map_export_chunk(pid, request + 1, vec![native(0)], true);
    w.map_export_chunk(pid + 1, request, vec![native(0)], true);
    assert!(
        w.map.export.is_some(),
        "pedaço de outro pedido ou jogador é ignorado"
    );
    w.map_export_chunk(pid, request, vec![native(1), native(2)], false);
    w.expire_map_export(Instant::now() + EXPORT_TIMEOUT + Duration::from_secs(1));
    let err = rx.try_recv().unwrap().unwrap_err();
    assert!(err.contains("não respondeu"), "{err}");

    // Completa em pedaços.
    let (reply, mut rx) = oneshot::channel();
    w.request_map_export(pid, f32::NAN, reply);
    let request = w.map.export.as_ref().unwrap().request;
    w.map_export_chunk(pid, request, vec![native(1)], false);
    w.map_export_chunk(pid, request, vec![native(2)], true);
    assert_eq!(rx.try_recv().unwrap().unwrap().len(), 2);

    // O jogador sai no meio: a resposta vem na hora, sem esperar o prazo.
    let (reply, mut rx) = oneshot::channel();
    w.request_map_export(pid, 5_000.0, reply);
    w.leave(pid);
    let err = rx.try_recv().unwrap().unwrap_err();
    assert!(err.contains("saiu"), "{err}");

    let (reply, mut rx) = oneshot::channel();
    w.request_map_export(pid, 5_000.0, reply);
    assert!(rx.try_recv().unwrap().is_err(), "offline");
}

#[tokio::test]
async fn teleport_grace_ignores_old_states_and_zone_respawn() {
    let link = link().await;
    let mut w = world(20_000.0);
    let map = MapFile {
        zone: vec![ZoneDef {
            id: "arena".into(),
            name: "Arena".into(),
            shape: ZoneShape::Circle,
            center: [0.0; 3],
            radius: 1_000.0,
            size: [0.0; 2],
            yaw: 0.0,
            pvp: None,
            safe: false,
            announce: false,
            respawn: Some([5_000.0, 0.0, 0.0]),
            priority: 0,
            enabled: true,
        }],
        ..MapFile::default()
    };
    w.apply_map(map).unwrap();
    let (pid, _rx) = join(&mut w, &link, 1);
    place(&mut w, pid, 1, Vec3::ZERO);
    let dest = Vec3::new(100_000.0, 0.0, 0.0);
    assert!(w.teleport(pid, dest, 90.0, "teste", w.now()));
    place(&mut w, pid, 2, Vec3::new(10.0, 0.0, 0.0));
    assert_eq!(
        w.players[&pid].position(),
        Some(dest),
        "estado antigo ignorado"
    );
    place(&mut w, pid, 3, Vec3::new(100_200.0, 0.0, 0.0));
    assert_eq!(
        w.players[&pid].position(),
        Some(Vec3::new(100_200.0, 0.0, 0.0)),
        "confirmou"
    );
    place(&mut w, pid, 4, Vec3::ZERO);
    assert_eq!(w.players[&pid].position(), Some(Vec3::ZERO), "graça acabou");
    assert!(!w.teleport(pid, Vec3::new(f32::NAN, 0.0, 0.0), 0.0, "x", 0.0));

    // Derrotado dentro da zona: reaparece no `respawn` dela.
    let now = w.now();
    w.damage_player(None, pid, 1e9, 1, None, now);
    assert!(w.players[&pid].life.is_dead());
    // Derrotado só sai do lugar pelo renascimento: painel e mods não o levam.
    assert!(!w.teleport(pid, dest, 0.0, "x", now));
    assert_eq!(
        w.teleport_player(pid, dest, 0.0, "painel"),
        Err("o jogador está derrotado; espere ele reaparecer".into())
    );
    assert_eq!(
        w.teleport_player(pid + 1, dest, 0.0, "painel"),
        Err("o jogador não está mais no mundo".into())
    );
    w.respawn(pid, now + 100.0);
    assert_eq!(
        w.players[&pid].position(),
        Some(Vec3::new(5_000.0, 0.0, 0.0))
    );
}

/// Viagem rápida: sai de qualquer lugar e leva ao **destino** do ponto (`arrival`), não ao
/// marcador; sem `arrival`, ao marcador. Teleporte por área: entra no alcance da origem e vai ao
/// destino, uma vez só (chegar não dispara de novo).
#[tokio::test]
async fn travel_and_teleport_take_the_player_to_the_destination() {
    let link = link().await;
    let mut w = world(20_000.0);
    let mut fonte = WaypointDef::new("fonte", "Fonte", [10_000.0, 0.0, 0.0]);
    fonte.unlocked = true;
    fonte.yaw = 30.0;
    fonte.arrival = Some([10_000.0, 600.0, 120.0]);
    fonte.arrival_yaw = Some(-90.0);
    let mut torre = WaypointDef::new("torre", "Torre", [40_000.0, 0.0, 0.0]);
    torre.unlocked = true;
    torre.yaw = 45.0;
    let map = MapFile {
        waypoint: vec![fonte, torre],
        teleport: vec![TeleportDef {
            id: "portal".into(),
            name: "Portal".into(),
            position: [-5_000.0, 0.0, 0.0],
            radius: 200.0,
            destination: [-20_000.0, 0.0, 0.0],
            destination_yaw: 180.0,
            level_required: 0,
            archetype: None,
            cooldown_secs: 3,
            enabled: true,
        }],
        ..MapFile::default()
    };
    w.apply_map(map).unwrap();
    let (pid, _rx) = join(&mut w, &link, 1);
    place(&mut w, pid, 1, Vec3::ZERO);
    // O último `Teleported` deste jogador na caixa de saída (que é esvaziada).
    let teleported = |w: &mut World| {
        std::mem::take(&mut w.outbox)
            .into_iter()
            .rev()
            .find_map(|(to, m)| match m {
                ServerMessage::Teleported { position, yaw, .. } if to == pid => {
                    Some((position, yaw))
                }
                _ => None,
            })
    };

    w.travel_to(pid, "fonte");
    let arrival = Vec3::new(10_000.0, 600.0, 120.0);
    assert_eq!(teleported(&mut w), Some((arrival, -90.0)));
    assert_eq!(w.players[&pid].position(), Some(arrival));

    w.travel_to(pid, "torre");
    let marker = Vec3::new(40_000.0, 0.0, 0.0);
    assert_eq!(teleported(&mut w), Some((marker, 45.0)), "sem arrival");

    // Teleporte por área: fora do alcance nada acontece; dentro, vai ao destino.
    place(&mut w, pid, 2, Vec3::new(40_100.0, 0.0, 0.0)); // confirma a chegada
    place(&mut w, pid, 3, Vec3::new(-5_000.0, 500.0, 0.0));
    w.tick = 0;
    w.map_tick(w.now());
    assert_eq!(teleported(&mut w), None, "fora do raio");
    place(&mut w, pid, 4, Vec3::new(-5_000.0, 150.0, 0.0));
    w.map_tick(w.now());
    let dest = Vec3::new(-20_000.0, 0.0, 0.0);
    assert_eq!(teleported(&mut w), Some((dest, 180.0)));
    assert_eq!(w.players[&pid].position(), Some(dest));
}

/// Custo do mapa no tick com ~20 mil objetos e 200 jogadores andando.
#[tokio::test]
async fn map_tick_cost_with_20k_objects_and_200_players() {
    const SIDE: usize = 142; // 142² ≈ 20 mil objetos, um a cada 10 m
    const SPACING: f32 = 1_000.0;
    const PLAYERS: u64 = 200;
    let link = link().await;
    let mut w = world(20_000.0);
    let half = SIDE as f32 * SPACING / 2.0;
    let object = |i: usize| {
        let mut o = ObjectDef::new(
            format!("o{i}"),
            ObjectType::Prop,
            Vec3::new(
                (i % SIDE) as f32 * SPACING - half,
                (i / SIDE) as f32 * SPACING - half,
                0.0,
            ),
        );
        o.archetype = "BP_Crate_C".into();
        o
    };
    let ring = |i: usize| {
        let a = i as f32 * 0.7;
        [a.cos() * half * 0.8, a.sin() * half * 0.8, 0.0]
    };
    let map = MapFile {
        object: (0..SIDE * SIDE).map(object).collect(),
        teleport: (0..50)
            .map(|i| TeleportDef {
                id: format!("t{i}"),
                name: String::new(),
                position: ring(i),
                radius: 150.0,
                destination: [0.0, 0.0, 500.0],
                destination_yaw: 0.0,
                level_required: 0,
                archetype: None,
                cooldown_secs: 3,
                enabled: true,
            })
            .collect(),
        waypoint: (0..50)
            .map(|i| WaypointDef::new(format!("w{i}"), format!("Ponto {i}"), ring(i + 50)))
            .collect(),
        zone: (0..50)
            .map(|i| ZoneDef {
                id: format!("z{i}"),
                name: format!("Zona {i}"),
                shape: if i % 2 == 0 {
                    ZoneShape::Circle
                } else {
                    ZoneShape::Box
                },
                center: ring(i + 100),
                radius: 5_000.0,
                size: [8_000.0, 3_000.0],
                yaw: i as f32 * 10.0,
                pvp: None,
                safe: i % 3 == 0,
                announce: true,
                respawn: None,
                priority: i as i32,
                enabled: true,
            })
            .collect(),
        ..MapFile::default()
    };
    let started = Instant::now();
    w.apply_map(map).unwrap();
    let publish_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut queues = Vec::new();
    let mut players = Vec::new();
    for account in 1..=PLAYERS {
        let (pid, rx) = join(&mut w, &link, account);
        queues.push(rx);
        players.push(pid);
    }
    let rate = u64::from(w.config.tick_rate);
    let ticks = rate * 3;
    let mut total = 0.0f64;
    let mut worst = 0.0f64;
    for t in 1..=ticks {
        // Cada um anda em linha reta, a 30 m/s, a partir de um ponto do quadrado.
        for (n, &pid) in players.iter().enumerate() {
            let a = n as f32 * 2.4;
            let step = t as f32 * 3_000.0 / rate as f32;
            let start = Vec3::new(a.cos() * half * 0.6, a.sin() * half * 0.6, 0.0);
            let pos = Vec3::new(start.x + step * a.sin(), start.y - step * a.cos(), 0.0);
            place(&mut w, pid, t as u32, pos);
        }
        w.tick = t;
        let now = t as f64 / rate as f64;
        let started = Instant::now();
        w.map_tick(now);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        total += ms;
        worst = worst.max(ms);
        w.outbox.clear();
    }
    let avg = total / ticks as f64;
    eprintln!(
        "mapa: publicar {publish_ms:.1} ms; tick médio {avg:.3} ms, pior {worst:.3} ms \
         ({} objetos, {PLAYERS} jogadores, {ticks} ticks)",
        SIDE * SIDE
    );
    let known: usize = w.map.players.values().map(|m| m.known.len()).sum();
    assert!(known > 0, "os jogadores receberam objetos");
    assert!(
        w.map
            .players
            .values()
            .all(|m| m.known.len() <= MAP_VISIBLE_MAX),
        "teto por jogador"
    );
    // Caso pesado de propósito: um objeto a cada 10 m, ~1.500 no raio de cada um e todos andando, então
    // todo jogador recalcula e recebe lotes em toda passada. Medido (máquina de desenvolvimento,
    // compartilhada com outras compilações): release ~5 ms de média por tick, debug ~100–150 ms. Os
    // limites são folgados; o que importa é a ordem de grandeza (para ver: `--release -- --nocapture`).
    let limit = if cfg!(debug_assertions) { 500.0 } else { 15.0 };
    assert!(
        avg < limit,
        "tick do mapa médio {avg:.1} ms (limite {limit} ms)"
    );
}
