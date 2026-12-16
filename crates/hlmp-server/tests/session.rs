//! Testes de ponta a ponta: servidor real em 127.0.0.1 + clientes `hlmp-net`.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::time::Duration;

use hlmp_net::{CertVerification, ClientSession, NetError, ServerIdentity, query_status};
use hlmp_protocol::*;
use hlmp_server::{ServerConfig, ServerHandle};

async fn start_server(config: ServerConfig) -> ServerHandle {
    let config = ServerConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        ..config
    };
    hlmp_server::start(config, ServerIdentity::generate().unwrap())
        .await
        .unwrap()
}

fn hello(nickname: &str) -> Hello {
    Hello {
        protocol_version: PROTOCOL_VERSION,
        client_version: "test".into(),
        nickname: nickname.into(),
        appearance: Appearance::default(),
        password: None,
    }
}

fn pinned(server: &ServerHandle) -> CertVerification {
    CertVerification::Pinned(server.fingerprint.clone())
}

async fn connect(server: &ServerHandle, nickname: &str) -> ClientSession {
    ClientSession::connect(
        &server.local_addr.to_string(),
        pinned(server),
        hello(nickname),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn status_query_reports_players() {
    let server = start_server(ServerConfig {
        name: "Teste".into(),
        ..Default::default()
    })
    .await;
    let _a = connect(&server, "Alice").await;

    let (status, _rtt) = query_status(&server.local_addr.to_string(), pinned(&server))
        .await
        .unwrap();
    assert_eq!(status.server_name, "Teste");
    assert_eq!(status.players_online, 1);
    assert_eq!(status.protocol_version, PROTOCOL_VERSION);
    server.shutdown().await;
}

#[tokio::test]
async fn wrong_fingerprint_is_refused() {
    let server = start_server(ServerConfig::default()).await;
    let result = ClientSession::connect(
        &server.local_addr.to_string(),
        CertVerification::Pinned("00".repeat(32)),
        hello("Alice"),
    )
    .await;
    assert!(
        result.is_err(),
        "conexÃ£o deveria falhar com fingerprint errado"
    );
    server.shutdown().await;
}

#[tokio::test]
async fn rejects_version_mismatch_and_duplicate_nickname() {
    let server = start_server(ServerConfig::default()).await;
    let addr = server.local_addr.to_string();

    let mut old = hello("Alice");
    old.protocol_version = PROTOCOL_VERSION + 1;
    let err = ClientSession::connect(&addr, pinned(&server), old)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            NetError::Rejected(RejectReason::VersionMismatch { .. })
        ),
        "{err:?}"
    );

    let _a = connect(&server, "Alice").await;
    let err = ClientSession::connect(&addr, pinned(&server), hello("alice"))
        .await
        .unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::NicknameTaken)),
        "{err:?}"
    );
    server.shutdown().await;
}

#[tokio::test]
async fn server_full_is_rejected() {
    let server = start_server(ServerConfig {
        max_players: 1,
        ..Default::default()
    })
    .await;
    let _a = connect(&server, "Alice").await;
    let err = ClientSession::connect(
        &server.local_addr.to_string(),
        pinned(&server),
        hello("Bob"),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::ServerFull { .. })),
        "{err:?}"
    );
    server.shutdown().await;
}

#[tokio::test]
async fn join_events_and_state_relay() {
    let server = start_server(ServerConfig {
        tick_rate: 30,
        ..Default::default()
    })
    .await;
    let mut alice = connect(&server, "Alice").await;
    let mut bob = connect(&server, "Bob").await;

    // Bob vÃª Alice no Welcome; Alice Ã© notificada da entrada de Bob.
    assert_eq!(bob.welcome.players.len(), 1);
    assert_eq!(bob.welcome.players[0].nickname, "Alice");
    match alice.control.recv::<ServerMessage>().await.unwrap() {
        ServerMessage::PlayerJoined(info) => assert_eq!(info.nickname, "Bob"),
        other => panic!("esperava PlayerJoined, veio {other:?}"),
    }

    // Alice envia seu estado; Bob deve recebÃª-lo em um snapshot.
    let state = PlayerState {
        seq: 1,
        position: Vec3::new(100.0, 200.0, 300.0),
        movement: MovementMode::Jog,
        ..Default::default()
    };
    let received = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            alice.send_state(state).unwrap();
            if let Ok(Ok(ServerDatagram::Snapshot(snap))) =
                tokio::time::timeout(Duration::from_millis(200), bob.recv_datagram()).await
                && let Some(p) = snap
                    .players
                    .iter()
                    .find(|p| p.player_id == alice.welcome.player_id)
            {
                return p.state;
            }
        }
    })
    .await
    .expect("Bob nÃ£o recebeu o estado de Alice");
    assert_eq!(received.position, state.position);
    assert_eq!(received.movement, MovementMode::Jog);

    // Chat chega para todos (inclusive o remetente).
    bob.control
        .send
        .send(&ClientMessage::Chat {
            text: "OlÃ¡!".into(),
        })
        .await
        .unwrap();
    match alice.control.recv::<ServerMessage>().await.unwrap() {
        ServerMessage::Chat { from, text } => {
            assert_eq!(from, bob.welcome.player_id);
            assert_eq!(text, "OlÃ¡!");
        }
        other => panic!("esperava Chat, veio {other:?}"),
    }

    // Bob sai; Alice Ã© notificada.
    let bob_id = bob.welcome.player_id;
    bob.leave().await;
    let left = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let ServerMessage::PlayerLeft { player_id } =
                alice.control.recv::<ServerMessage>().await.unwrap()
            {
                return player_id;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(left, bob_id);
    server.shutdown().await;
}
