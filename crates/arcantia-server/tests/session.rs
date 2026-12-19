//! Testes de ponta a ponta: servidor real em 127.0.0.1 (banco em memória) + clientes reais
//! (`arcantia-net`) pelo portal de contas TCP e pelo jogo QUIC.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::time::Duration;

use arcantia_net::{ClientSession, NetError};
use arcantia_protocol::accounts::{AccountAction, AccountError, AccountResponse, Registration};
use arcantia_protocol::*;
use arcantia_server::ServerConfig;
use arcantia_server::testkit::{PASSWORD, TestServer, credentials, hello};

async fn server(config: ServerConfig) -> TestServer {
    TestServer::start(config).await.unwrap()
}

/// Próxima mensagem, pulando as listas do mapa que todo jogador recebe ao entrar (`NativeRules` e
/// `Waypoints`, mesmo vazias): estes testes não são sobre o mapa (ver `tests/map.rs`).
async fn recv(session: &mut ClientSession) -> ServerMessage {
    loop {
        let msg = tokio::time::timeout(
            Duration::from_secs(5),
            session.control.recv::<ServerMessage>(),
        )
        .await
        .expect("tempo esgotado esperando mensagem")
        .unwrap();
        if !matches!(
            msg,
            ServerMessage::NativeRules(_) | ServerMessage::Waypoints(_)
        ) {
            return msg;
        }
    }
}

fn submit(look: CharacterLook) -> ClientMessage {
    ClientMessage::SubmitLook {
        gender: Gender::Female,
        look,
    }
}

fn look() -> CharacterLook {
    CharacterLook {
        presets: vec![
            AvatarPreset {
                slot: AvatarSlot::HeadStyle,
                name: "HeadStyle_F_03".into(),
            },
            AvatarPreset {
                slot: AvatarSlot::SkinColor,
                name: "SkinColor_07".into(),
            },
            AvatarPreset {
                slot: AvatarSlot::HairStyle,
                name: "Hair_Braid_02".into(),
            },
        ],
    }
}

#[tokio::test]
async fn account_and_character_lifecycle() {
    let s = server(ServerConfig {
        name: "Teste".into(),
        ..Default::default()
    })
    .await;

    // Status pelo portal de contas
    match s.accounts_response(AccountAction::Status).await {
        AccountResponse::Status(st) => {
            assert_eq!(st.server_name, "Teste");
            assert_eq!(st.protocol_version, PROTOCOL_VERSION);
            assert_eq!(st.game_port, s.handle.local_addr.port());
            assert!(st.registration_open && !st.invite_required);
        }
        other => panic!("{other:?}"),
    }

    // Cadastro (duplicado ignora maiúsculas)
    assert!(matches!(
        s.register("Alice").await,
        AccountResponse::Registered { .. }
    ));
    assert_eq!(
        s.register("ALICE").await,
        AccountResponse::Error(AccountError::UsernameTaken)
    );
    assert!(matches!(
        s.accounts_response(AccountAction::Register(Registration {
            credentials: credentials("Bob", "curta"),
            invite_code: None,
        }))
        .await,
        AccountResponse::Error(AccountError::InvalidPassword(_))
    ));

    // Login
    assert_eq!(
        s.login("alice", "errada-errada").await,
        AccountResponse::Error(AccountError::InvalidCredentials)
    );
    assert_eq!(
        s.login("ninguem", PASSWORD).await,
        AccountResponse::Error(AccountError::InvalidCredentials),
        "usuário inexistente dá o mesmo erro"
    );
    let grant = match s.login("alice", PASSWORD).await {
        AccountResponse::LoggedIn(g) => g,
        other => panic!("{other:?}"),
    };
    assert_eq!(grant.username, "Alice", "nome como foi cadastrado");
    assert!(grant.character.is_none(), "conta nova não tem personagem");
    assert!(validate::session_token(&grant.session_token));

    // Sem personagem não entra no jogo
    let err = s.connect(&grant.session_token).await.unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::NoCharacter)),
        "{err:?}"
    );

    // Criação de personagem (validação + uma única vez)
    assert!(matches!(
        s.create_character(&grant.session_token, House::Unknown, Gender::Male)
            .await,
        AccountResponse::Error(AccountError::InvalidCharacter(_))
    ));
    assert_eq!(
        s.create_character(&"ab".repeat(32), House::Slytherin, Gender::Male)
            .await,
        AccountResponse::Error(AccountError::InvalidSession)
    );
    let character = match s
        .create_character(&grant.session_token, House::Ravenclaw, Gender::Female)
        .await
    {
        AccountResponse::CharacterCreated(c) => c,
        other => panic!("{other:?}"),
    };
    assert_eq!(character.name, "Alice");
    assert_eq!(character.appearance.house, House::Ravenclaw);
    assert!(character.look.is_none());
    assert_eq!(
        s.create_character(&grant.session_token, House::Slytherin, Gender::Male)
            .await,
        AccountResponse::Error(AccountError::CharacterExists)
    );

    // Entrar no jogo: o personagem vem do servidor
    let mut alice = s.connect(&grant.session_token).await.unwrap();
    assert_eq!(alice.welcome.nickname, "Alice");
    assert_eq!(alice.welcome.character, character);

    // Visual: inválido é recusado; válido é gravado uma vez
    alice
        .control
        .send(&submit(CharacterLook::default()))
        .await
        .unwrap();
    assert!(matches!(
        recv(&mut alice).await,
        ServerMessage::LookRejected { .. }
    ));
    alice.control.send(&submit(look())).await.unwrap();
    assert_eq!(
        recv(&mut alice).await,
        ServerMessage::LookSaved {
            gender: Gender::Female,
            look: look()
        }
    );
    alice.control.send(&submit(look())).await.unwrap();
    assert!(matches!(
        recv(&mut alice).await,
        ServerMessage::LookRejected { .. }
    ));

    // Posição é persistida ao sair e volta no próximo Welcome
    let state = PlayerState {
        seq: 1,
        position: Vec3::new(1000.0, -2000.0, 150.0),
        rotation: Rot3::new(0.0, 45.0, 0.0),
        ..Default::default()
    };
    alice.send_state(state).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    alice.leave().await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    let alice = s.connect(&grant.session_token).await.unwrap();
    let back = alice.welcome.character.clone();
    assert_eq!(back.look, Some(look()));
    let spawn = back.spawn.expect("posição salva");
    assert_eq!(spawn.position, state.position);
    assert_eq!(spawn.yaw, 45.0);
    alice.leave().await;
    s.shutdown().await;
}

#[tokio::test]
async fn invalid_token_wrong_version_and_wrong_fingerprint() {
    let s = server(ServerConfig::default()).await;
    let addr = s.game_address();

    let err = s.connect("nao-e-um-token").await.unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::InvalidSession)),
        "{err:?}"
    );
    let err = s.connect(&"ab".repeat(32)).await.unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::InvalidSession)),
        "{err:?}"
    );

    let mut old = hello(&"ab".repeat(32));
    old.protocol_version = PROTOCOL_VERSION + 1;
    let err = ClientSession::connect(&addr, s.pinned(), old)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            NetError::Rejected(RejectReason::VersionMismatch { .. })
        ),
        "{err:?}"
    );

    let wrong = arcantia_net::CertVerification::Pinned("00".repeat(32));
    assert!(
        ClientSession::connect(&addr, wrong, hello(&"ab".repeat(32)))
            .await
            .is_err()
    );
    s.shutdown().await;
}

#[tokio::test]
async fn registration_rules() {
    let s = server(ServerConfig {
        invite_code: Some("alohomora".into()),
        banned_usernames: vec!["Draco".into()],
        ..Default::default()
    })
    .await;
    let reg = |name: &str, code: Option<&str>| {
        AccountAction::Register(Registration {
            credentials: credentials(name, PASSWORD),
            invite_code: code.map(Into::into),
        })
    };
    assert_eq!(
        s.accounts_response(reg("Harry", None)).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    assert!(matches!(
        s.accounts_response(reg("Harry", Some("alohomora"))).await,
        AccountResponse::Registered { .. }
    ));
    assert!(matches!(
        s.accounts_response(reg("draco", Some("alohomora"))).await,
        AccountResponse::Error(AccountError::InvalidUsername(_))
    ));
    s.shutdown().await;

    let closed = server(ServerConfig {
        registration_open: false,
        ..Default::default()
    })
    .await;
    assert_eq!(
        closed.register("Harry").await,
        AccountResponse::Error(AccountError::RegistrationClosed)
    );
    closed.shutdown().await;
}

#[tokio::test]
async fn account_locks_after_repeated_failures() {
    let s = server(ServerConfig::default()).await;
    assert!(matches!(
        s.register("Neville").await,
        AccountResponse::Registered { .. }
    ));
    let mut last = None;
    for _ in 0..arcantia_server::MAX_FAILED_LOGINS {
        last = Some(s.login("Neville", "senha-errada-1").await);
    }
    assert!(
        matches!(
            last,
            Some(AccountResponse::Error(AccountError::AccountLocked { .. }))
        ),
        "{last:?}"
    );
    s.shutdown().await;
}

#[tokio::test]
async fn ban_blocks_login() {
    let s = server(ServerConfig::default()).await;
    let grant = s.create_player("Crabbe").await.unwrap();
    let account = s.store.find_account("crabbe").await.unwrap().unwrap();
    s.store
        .ban(
            account.id,
            "teste",
            "console",
            arcantia_server::now_unix(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        s.login("Crabbe", PASSWORD).await,
        AccountResponse::Error(AccountError::Banned)
    );
    // O banimento revoga as sessões existentes.
    let err = s.connect(&grant.session_token).await.unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::InvalidSession)),
        "{err:?}"
    );
    s.shutdown().await;
}

#[tokio::test]
async fn same_account_reconnect_kicks_old_session() {
    let s = server(ServerConfig::default()).await;
    let grant = s.create_player("Luna").await.unwrap();
    let mut first = s.connect(&grant.session_token).await.unwrap();
    let _second = s.connect(&grant.session_token).await.unwrap();
    match recv(&mut first).await {
        ServerMessage::Kicked { .. } => {}
        other => panic!("esperava Kicked, veio {other:?}"),
    }
    s.shutdown().await;
}

#[tokio::test]
async fn server_full_is_rejected() {
    let s = server(ServerConfig {
        max_players: 1,
        ..Default::default()
    })
    .await;
    let a = s.create_player("Alice").await.unwrap();
    let b = s.create_player("Bob").await.unwrap();
    let _a = s.connect(&a.session_token).await.unwrap();
    let err = s.connect(&b.session_token).await.unwrap_err();
    assert!(
        matches!(err, NetError::Rejected(RejectReason::ServerFull { .. })),
        "{err:?}"
    );
    s.shutdown().await;
}

#[tokio::test]
async fn join_events_look_and_state_relay() {
    let s = server(ServerConfig {
        tick_rate: 30,
        ..Default::default()
    })
    .await;
    let a = s.create_player("Alice").await.unwrap();
    let b = s.create_player("Bob").await.unwrap();
    let mut alice = s.connect(&a.session_token).await.unwrap();
    let mut bob = s.connect(&b.session_token).await.unwrap();

    // Bob vê Alice no Welcome; Alice é notificada da entrada de Bob.
    assert_eq!(bob.welcome.players.len(), 1);
    assert_eq!(bob.welcome.players[0].nickname, "Alice");
    match recv(&mut alice).await {
        ServerMessage::PlayerJoined(info) => {
            assert_eq!(info.nickname, "Bob");
            assert_eq!(info.appearance.house, House::Hufflepuff);
        }
        other => panic!("esperava PlayerJoined, veio {other:?}"),
    }

    // Visual gravado por Bob chega para Alice.
    bob.control.send(&submit(look())).await.unwrap();
    assert_eq!(
        recv(&mut bob).await,
        ServerMessage::LookSaved {
            gender: Gender::Female,
            look: look()
        }
    );
    match recv(&mut alice).await {
        ServerMessage::PlayerUpdated(info) => {
            assert_eq!(info.look, Some(look()));
            assert_eq!(info.appearance.gender, Gender::Female);
        }
        other => panic!("esperava PlayerUpdated, veio {other:?}"),
    }

    // Alice envia seu estado; Bob deve recebê-lo em um snapshot.
    let state = PlayerState {
        seq: 1,
        position: Vec3::new(100.0, 200.0, 300.0),
        movement: MovementMode::Jog,
        ..Default::default()
    };
    let received = tokio::time::timeout(Duration::from_secs(5), async {
        let mut seq = 0;
        loop {
            seq += 1;
            alice.send_state(PlayerState { seq, ..state }).unwrap();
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
    .expect("Bob não recebeu o estado de Alice");
    assert_eq!(received.position, state.position);
    assert_eq!(received.movement, MovementMode::Jog);

    // Chat chega para todos (inclusive o remetente).
    bob.control
        .send(&ClientMessage::Chat {
            text: "Olá!".into(),
        })
        .await
        .unwrap();
    match recv(&mut alice).await {
        ServerMessage::Chat { from, text } => {
            assert_eq!(from, bob.welcome.player_id);
            assert_eq!(text, "Olá!");
        }
        other => panic!("esperava Chat, veio {other:?}"),
    }

    let bob_id = bob.welcome.player_id;
    bob.leave().await;
    match recv(&mut alice).await {
        ServerMessage::PlayerLeft { player_id } => assert_eq!(player_id, bob_id),
        other => panic!("esperava PlayerLeft, veio {other:?}"),
    }
    s.shutdown().await;
}

/// Saves de login (primeira posição válida), logout, manual e desligamento.
#[tokio::test]
async fn saves_on_login_logout_manual_and_shutdown() {
    use arcantia_server::db::SaveReason;

    let s = server(ServerConfig::default()).await;
    let grant = s.create_player("Hermione").await.unwrap();
    let account = s.store.find_account("hermione").await.unwrap().unwrap().id;
    let history = || async { s.store.save_history(account, 20).await.unwrap() };
    let reasons =
        |h: &[arcantia_server::db::SaveEntry]| h.iter().map(|e| e.reason).collect::<Vec<_>>();

    let at = |seq: u32, x: f32| PlayerState {
        seq,
        position: Vec3::new(x, 10.0, 100.0),
        ..Default::default()
    };

    // Login: a primeira posição válida é salva uma vez; as seguintes, não.
    let alice = s.connect(&grant.session_token).await.unwrap();
    alice.send_state(at(1, 100.0)).unwrap();
    alice.send_state(at(2, 200.0)).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(reasons(&history().await), [SaveReason::Login]);
    assert_eq!(history().await[0].transform.position.x, 100.0);

    // Manual (botão "Salvar agora" do painel).
    assert_eq!(s.handle.save_now().await, 1);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(history().await[0].reason, SaveReason::Manual);
    assert_eq!(history().await[0].transform.position.x, 200.0);

    // Logout.
    alice.send_state(at(3, 300.0)).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    alice.leave().await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (pos, reason, _) = s.store.last_save(account).await.unwrap().unwrap();
    assert_eq!((pos.position.x, reason), (300.0, SaveReason::Logout));

    // Desligamento com o jogador online.
    let bob = s.connect(&grant.session_token).await.unwrap();
    bob.send_state(at(1, 400.0)).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let store = s.store.clone();
    s.shutdown().await;
    let (pos, reason, _) = store.last_save(account).await.unwrap().unwrap();
    assert_eq!((pos.position.x, reason), (400.0, SaveReason::Shutdown));
    drop(bob);
}

/// Abates entre jogadores seguem o modo do servidor: XP só no PvP Enforced; nada no Sem PvP.
#[tokio::test]
async fn pvp_modes_control_kill_rewards() {
    use arcantia_server::config::GameplayConfig;

    for mode in PvpMode::ALL {
        let s = server(ServerConfig {
            gameplay: GameplayConfig {
                pvp_mode: mode,
                ..Default::default()
            },
            ..Default::default()
        })
        .await;
        let a = s.create_player("Harry").await.unwrap();
        let b = s.create_player("Draco").await.unwrap();
        s.set_experience("Draco", 60).await.unwrap();
        let mut harry = s.connect(&a.session_token).await.unwrap();
        let draco = s.connect(&b.session_token).await.unwrap();
        assert_eq!(harry.welcome.rules.pvp, mode);
        // Descarta o aviso de entrada do Draco.
        assert!(matches!(
            recv(&mut harry).await,
            ServerMessage::PlayerJoined(_)
        ));

        s.handle
            .player_killed(harry.welcome.player_id, draco.welcome.player_id)
            .await;
        // Abater a si mesmo nunca conta.
        s.handle
            .player_killed(harry.welcome.player_id, harry.welcome.player_id)
            .await;
        tokio::time::sleep(Duration::from_millis(400)).await;

        let killer = s.store.find_account("harry").await.unwrap().unwrap().id;
        let victim = s.store.find_account("draco").await.unwrap().unwrap().id;
        let (kp, vp) = (
            s.store.progress(killer).await.unwrap(),
            s.store.progress(victim).await.unwrap(),
        );
        match mode {
            PvpMode::NoPvp => {
                assert_eq!((kp.pvp_kills, vp.pvp_deaths, kp.experience), (0, 0, 0));
            }
            PvpMode::Pvp => {
                assert_eq!((kp.pvp_kills, vp.pvp_deaths, kp.experience), (1, 1, 0));
            }
            PvpMode::PvpEnforced => {
                assert_eq!((kp.pvp_kills, vp.pvp_deaths), (1, 1));
                assert_eq!(kp.experience, 60, "mesmo nível, vítima com mais XP");
                match recv(&mut harry).await {
                    ServerMessage::ExperienceGained { amount, total, .. } => {
                        assert_eq!((amount, total), (60, 60));
                    }
                    other => panic!("esperava ExperienceGained, veio {other:?}"),
                }
            }
        }
        s.shutdown().await;
    }
}

/// Uma porta só: o portal de contas também atende em TCP na porta do jogo.
#[tokio::test]
async fn accounts_answer_on_the_game_port() {
    // A porta UDP sorteada pode ter o TCP de mesmo número ocupado por outro teste em paralelo
    // (aí o servidor cai, de propósito, só na porta de contas): sorteia outra.
    let mut s = server(ServerConfig::default()).await;
    for _ in 0..10 {
        if s.handle.ports.accounts == s.handle.ports.game {
            break;
        }
        s.shutdown().await;
        s = server(ServerConfig::default()).await;
    }
    let ports = s.handle.ports;
    assert_eq!(ports.accounts, ports.game);
    let status = AccountAction::Status;
    let reply =
        arcantia_net::accounts::request_addr(s.handle.local_addr, s.pinned(), status.clone());
    assert!(matches!(
        reply.await.unwrap().response,
        AccountResponse::Status(_)
    ));
    // Endereço como o jogador digita, com e sem a porta de contas.
    let accounts = s.handle.accounts_addr.port();
    for address in [s.game_address(), format!("{}/{accounts}", s.game_address())] {
        let reply = arcantia_net::accounts::request(&address, s.pinned(), status.clone()).await;
        assert!(reply.is_ok(), "{address}: {reply:?}");
        assert!(
            arcantia_net::query_status(&address, s.pinned())
                .await
                .is_ok()
        );
    }
    s.shutdown().await;
}

/// Escutando em todos os endereços, o IPv6 vem junto. (No Windows, escutar em `0.0.0.0` abre o
/// aviso do firewall a cada binário de teste.)
#[cfg(not(windows))]
#[tokio::test]
async fn listens_on_ipv6_too() {
    if std::net::UdpSocket::bind("[::1]:0").is_err() {
        return; // máquina sem IPv6
    }
    let config = ServerConfig {
        bind: ([0, 0, 0, 0], 0).into(),
        accounts_port: Some(0),
        ..ServerConfig::default()
    };
    let handle = arcantia_server::start(
        config,
        arcantia_server::content::ContentPack::default(),
        arcantia_net::ServerIdentity::generate().unwrap(),
        arcantia_server::Store::memory(),
        arcantia_server::DataKey::ephemeral().unwrap(),
    )
    .await
    .unwrap();
    assert!(handle.ipv6);
    for host in ["[::1]", "127.0.0.1"] {
        let address = format!("{host}:{}", handle.ports.game);
        let pinned = || arcantia_net::CertVerification::Pinned(handle.fingerprint.clone());
        let status = arcantia_net::query_status(&address, pinned()).await;
        assert!(status.is_ok(), "{address}: {status:?}");
        let reply =
            arcantia_net::accounts::request(&address, pinned(), AccountAction::Status).await;
        assert!(reply.is_ok(), "{address}: {reply:?}");
    }
    handle.shutdown().await;
}
