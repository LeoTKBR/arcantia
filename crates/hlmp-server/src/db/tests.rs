//! Testes do banco (memória sempre; MySQL real se `HLMP_TEST_MYSQL_URL` estiver definido).

use super::*;

/// Exercita a API completa. Roda com o banco em memória e, se `HLMP_TEST_MYSQL_URL`
/// estiver definido (ex.: `mysql://hlmp:senha@127.0.0.1:3307/hlmp_test`), com MySQL real.
async fn exercise(store: Store) {
    let suffix = std::process::id() % 100_000;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
        % 10_000;
    let name = format!("T{suffix}x{nonce}");
    let key = name.to_lowercase();

    // Conta
    let id = store
        .create_account(&name, &key, "hash", 100)
        .await
        .unwrap();
    assert!(matches!(
        store
            .create_account(&name.to_uppercase(), &key, "h", 100)
            .await,
        Err(StoreError::UsernameTaken)
    ));
    let acc = store.find_account(&key).await.unwrap().unwrap();
    assert_eq!(
        (acc.id, acc.username.as_str(), acc.role),
        (id, name.as_str(), Role::Player)
    );

    // Bloqueio por tentativas
    assert_eq!(
        store.record_login_failure(id, 100, 3, 900).await.unwrap(),
        None
    );
    assert_eq!(
        store.record_login_failure(id, 100, 3, 900).await.unwrap(),
        None
    );
    assert_eq!(
        store.record_login_failure(id, 100, 3, 900).await.unwrap(),
        Some(1000)
    );
    assert_eq!(
        store
            .find_account(&key)
            .await
            .unwrap()
            .unwrap()
            .locked_until,
        Some(1000)
    );
    store.record_login_success(id, 101).await.unwrap();
    assert_eq!(
        store
            .find_account(&key)
            .await
            .unwrap()
            .unwrap()
            .locked_until,
        None
    );

    // Sessão
    let (_, hash) = crate::security::auth::new_session_token().unwrap();
    store
        .create_session(NewSession {
            token_hash: hash,
            account_id: id,
            created_at: 100,
            expires_at: 200,
            client_version: Some("teste".into()),
            ip_enc: Some(vec![1, 2, 3]),
        })
        .await
        .unwrap();
    assert_eq!(
        store.session_account(hash, 150).await.unwrap().unwrap().id,
        id
    );
    assert!(
        store.session_account(hash, 200).await.unwrap().is_none(),
        "expirada"
    );

    // Personagem
    assert!(store.load_full_character(&acc).await.unwrap().is_none());
    let appearance = Appearance {
        house: House::Ravenclaw,
        gender: Gender::Female,
    };
    store.create_character(id, &appearance, 100).await.unwrap();
    assert!(matches!(
        store.create_character(id, &appearance, 100).await,
        Err(StoreError::CharacterExists)
    ));
    let look = CharacterLook {
        presets: vec![
            AvatarPreset {
                slot: AvatarSlot::HeadStyle,
                name: "Head_03".into(),
            },
            AvatarPreset {
                slot: AvatarSlot::SkinColor,
                name: "Skin_07".into(),
            },
        ],
    };
    assert!(store.save_look(id, &look, 110).await.unwrap());
    assert!(
        !store.save_look(id, &look, 111).await.unwrap(),
        "visual é imutável"
    );
    let t = SavedTransform {
        position: Vec3::new(1.5, -2.0, 300.25),
        yaw: 90.0,
    };
    store
        .save_transform(id, t, SaveReason::Login, 10)
        .await
        .unwrap();
    store
        .save_transform(id, t, SaveReason::Logout, 11)
        .await
        .unwrap();
    let (_, reason, at) = store.last_save(id).await.unwrap().unwrap();
    assert_eq!((reason, at), (SaveReason::Logout, 11));
    let history = store.save_history(id, 10).await.unwrap();
    assert_eq!(
        history.iter().map(|e| e.reason).collect::<Vec<_>>(),
        [SaveReason::Logout, SaveReason::Login]
    );
    assert_eq!(store.purge_save_log(1_000, 989).await.unwrap(), 1);

    // Progressão / PvP: a vítima precisa de personagem (FK).
    let victim_name = format!("vitima{suffix}{nonce}");
    let victim = store
        .create_account(&victim_name, &victim_name.to_lowercase(), "hash", 1)
        .await
        .unwrap();
    store
        .create_character(
            victim,
            &Appearance {
                house: House::Slytherin,
                gender: Gender::Male,
            },
            1,
        )
        .await
        .unwrap();
    assert_eq!(store.progress(id).await.unwrap().level, 1);
    let gained = crate::world::progression::Progress {
        experience: 150,
        level: 2,
        pvp_kills: 1,
        pvp_deaths: 0,
    };
    store
        .record_pvp_kill(
            id,
            gained,
            victim,
            hlmp_protocol::PvpMode::PvpEnforced,
            150,
            20,
        )
        .await
        .unwrap();
    assert_eq!(store.progress(id).await.unwrap(), gained);
    assert_eq!(store.progress(victim).await.unwrap().pvp_deaths, 1);
    let full = store.load_full_character(&acc).await.unwrap().unwrap();
    assert_eq!(full.appearance, appearance);
    assert_eq!(full.look, Some(look));
    assert_eq!(full.spawn, Some(t));

    // Inventário: sem linha = ouro inicial; gravação substitui tudo, na ordem.
    use hlmp_protocol::{Inventory, ItemStack};
    let empty = store.inventory(id, 100).await.unwrap();
    assert_eq!(
        empty,
        Inventory {
            gold: 100,
            items: vec![]
        }
    );
    let stack = |item: &str, quantity| ItemStack {
        item: item.into(),
        quantity,
    };
    let inv = Inventory {
        gold: 37,
        items: vec![stack("seda_de_aranha", 3), stack("osso_de_troll", 1)],
    };
    store.save_inventory(id, &inv, 30).await.unwrap();
    assert_eq!(store.inventory(id, 100).await.unwrap(), inv);
    let inv2 = Inventory {
        gold: 0,
        items: vec![stack("osso_de_troll", 2), stack("vazio", 0)],
    };
    store.save_inventory(id, &inv2, 31).await.unwrap();
    assert_eq!(
        store.inventory(id, 100).await.unwrap(),
        Inventory {
            gold: 0,
            items: vec![stack("osso_de_troll", 2)]
        },
        "ouro zero não volta ao inicial; quantidade zero some"
    );

    // Progresso gravado depois de abater criaturas (mantém o placar de PvP).
    let progress = crate::world::progression::Progress {
        experience: 420,
        level: 3,
        pvp_kills: 1,
        pvp_deaths: 0,
    };
    store.save_progress(id, progress, 32).await.unwrap();
    assert_eq!(store.progress(id).await.unwrap(), progress);

    // Sessões de jogo e estatísticas
    let play = store
        .start_play_session(id, 1000, "0.1", None)
        .await
        .unwrap();
    store
        .end_play_session(play, id, 1060, "saiu")
        .await
        .unwrap();
    store
        .end_play_session(play, id, 2000, "dupla")
        .await
        .unwrap();
    assert_eq!(store.play_stats(id).await.unwrap(), (60, 1));

    // Auditoria e limpeza
    store
        .audit(Some(id), &key, AuditEvent::LoginOk, None, 50)
        .await
        .unwrap();
    let (sessions, audit) = store.purge(10_000, 100).await.unwrap();
    assert!(sessions >= 1 && audit >= 1);

    // Banimento
    assert!(store.active_ban(id, 100).await.unwrap().is_none());
    store
        .ban(id, "trapaça", "console", 100, Some(500))
        .await
        .unwrap();
    assert_eq!(
        store.active_ban(id, 200).await.unwrap().unwrap().reason,
        "trapaça"
    );
    assert!(
        store.active_ban(id, 600).await.unwrap().is_none(),
        "ban temporário vence"
    );
}

#[tokio::test]
async fn memory_store() {
    exercise(Store::memory()).await;
}

#[tokio::test]
async fn mysql_store_when_configured() {
    let Ok(url) = std::env::var("HLMP_TEST_MYSQL_URL") else {
        eprintln!("HLMP_TEST_MYSQL_URL não definido; teste com MySQL real ignorado");
        return;
    };
    let options: MySqlConnectOptions = url.parse().unwrap();
    exercise(Store::connect_mysql(options).await.unwrap()).await;
}
