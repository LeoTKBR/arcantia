//! Administração pelo painel de ponta a ponta: `Host` real (banco em memória) + clientes reais
//! pelo portal de contas TCP e pelo jogo QUIC. Cobre convites (uso único, código fixo, inválido),
//! aviso global e banir/desbanir com o jogador online.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::{Path, PathBuf};
use std::time::Duration;

use arcantia_net::accounts::request_addr;
use arcantia_net::{CertVerification, ClientSession};
use arcantia_protocol::accounts::{
    AccountAction, AccountError, AccountResponse, CharacterCreation, Registration,
};
use arcantia_protocol::{ClientMessage, Gender, House, ServerMessage};
use arcantia_server::ServerConfig;
use arcantia_server::admin::InviteState;
use arcantia_server::config::DatabaseMode;
use arcantia_server::host::Host;
use arcantia_server::testkit::{PASSWORD, credentials, hello};

const FIXED_CODE: &str = "codigo-fixo-do-dono";

struct Harness {
    host: Host,
    dir: PathBuf,
}

impl Harness {
    async fn start(name: &str, invite_code: Option<&str>) -> Self {
        Self::start_with(name, invite_code, false).await
    }

    async fn start_with(name: &str, invite_code: Option<&str>, invite_only: bool) -> Self {
        let dir =
            std::env::temp_dir().join(format!("arcantia-admin-{name}-{}", std::process::id()));
        let mut config = ServerConfig {
            bind: ([127, 0, 0, 1], 0).into(),
            accounts_port: Some(0),
            upnp: false,
            invite_code: invite_code.map(str::to_owned),
            invite_only,
            data_dir: dir.join("data"),
            content_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/content"),
            ..ServerConfig::default()
        };
        config.database.mode = DatabaseMode::Memory;
        Self {
            host: Host::start(config).await.unwrap(),
            dir,
        }
    }

    fn pinned(&self) -> CertVerification {
        CertVerification::Pinned(self.host.server.fingerprint.clone())
    }

    async fn accounts(&self, action: AccountAction) -> AccountResponse {
        request_addr(self.host.server.accounts_addr, self.pinned(), action)
            .await
            .unwrap()
            .response
    }

    async fn register(&self, username: &str, code: Option<&str>) -> AccountResponse {
        self.accounts(AccountAction::Register(Registration {
            credentials: credentials(username, PASSWORD),
            invite_code: code.map(str::to_owned),
        }))
        .await
    }

    async fn login(&self, username: &str) -> AccountResponse {
        self.accounts(AccountAction::Login(credentials(username, PASSWORD)))
            .await
    }

    /// Faz login, cria o personagem e entra no jogo.
    async fn enter(&self, username: &str) -> ClientSession {
        let AccountResponse::LoggedIn(grant) = self.login(username).await else {
            panic!("login de {username} falhou");
        };
        let created = self
            .accounts(AccountAction::CreateCharacter(CharacterCreation {
                session_token: grant.session_token.clone(),
                house: House::Ravenclaw,
                gender: Gender::Female,
            }))
            .await;
        assert!(
            matches!(created, AccountResponse::CharacterCreated(_)),
            "{created:?}"
        );
        ClientSession::connect(
            &self.host.server.local_addr.to_string(),
            self.pinned(),
            hello(&grant.session_token),
        )
        .await
        .unwrap()
    }

    async fn shutdown(self) {
        self.host.shutdown().await;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Próxima mensagem de controle que satisfaz `want` (ignora as outras).
async fn wait_for(
    session: &mut ClientSession,
    want: impl Fn(&ServerMessage) -> bool,
) -> ServerMessage {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let msg = session.control.recv::<ServerMessage>().await.unwrap();
            if want(&msg) {
                return msg;
            }
        }
    })
    .await
    .expect("tempo esgotado esperando mensagem")
}

#[tokio::test]
async fn invites_are_single_use_and_coexist_with_fixed_code() {
    let h = Harness::start("convites", Some(FIXED_CODE)).await;
    assert!(h.host.invite_required());

    let invite = h.host.create_invite("para a Alice", None).await.unwrap();
    assert_eq!(invite.code.len(), 14);
    // O código é aceito em minúsculas e sem hífens.
    let typed = invite.code.replace('-', " ").to_lowercase();
    assert!(matches!(
        h.register("Alice", Some(&typed)).await,
        AccountResponse::Registered { .. }
    ));
    // Uso único.
    assert_eq!(
        h.register("Bob", Some(&invite.code)).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    // O código fixo da configuração continua valendo.
    assert!(matches!(
        h.register("Bob", Some(FIXED_CODE)).await,
        AccountResponse::Registered { .. }
    ));
    // Código inexistente / ausente.
    assert_eq!(
        h.register("Carol", Some("ZZZZ-ZZZZ-ZZZZ")).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    assert_eq!(
        h.register("Carol", None).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );

    // Revogado não serve.
    let revoked = h.host.create_invite("", None).await.unwrap();
    assert!(h.host.revoke_invite(revoked.id).await.unwrap());
    assert_eq!(
        h.register("Carol", Some(&revoked.code)).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    // Nome já usado não gasta o convite.
    let spare = h.host.create_invite("reserva", None).await.unwrap();
    assert_eq!(
        h.register("alice", Some(&spare.code)).await,
        AccountResponse::Error(AccountError::UsernameTaken)
    );
    assert!(matches!(
        h.register("Carol", Some(&spare.code)).await,
        AccountResponse::Registered { .. }
    ));

    let now = arcantia_server::now_unix();
    let list = h.host.invites().await.unwrap();
    assert_eq!(list.len(), 3);
    let used_by = |id| {
        list.iter()
            .find(|i| i.id == id)
            .and_then(|i| i.used_by.clone())
    };
    assert_eq!(used_by(invite.id).as_deref(), Some("Alice"));
    assert_eq!(used_by(spare.id).as_deref(), Some("Carol"));
    assert!(
        list.iter()
            .any(|i| i.id == revoked.id && i.state(now) == InviteState::Revoked)
    );
    h.shutdown().await;
}

#[tokio::test]
async fn invites_are_ignored_when_registration_is_open() {
    let h = Harness::start("aberto", None).await;
    assert!(!h.host.invite_required());
    assert!(matches!(
        h.register("Dino", Some("qualquer-coisa")).await,
        AccountResponse::Registered { .. }
    ));
    h.shutdown().await;
}

#[tokio::test]
async fn invite_only_without_fixed_code_accepts_only_panel_invites() {
    let h = Harness::start_with("so-convite", None, true).await;
    assert!(h.host.invite_required());
    let status = h.host.server.status().await.unwrap();
    assert!(
        status.invite_required,
        "o launcher precisa saber que exige convite"
    );
    assert_eq!(
        h.register("Edu", None).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    assert_eq!(
        h.register("Edu", Some("")).await,
        AccountResponse::Error(AccountError::InvalidInviteCode)
    );
    let invite = h.host.create_invite("Edu", None).await.unwrap();
    assert!(matches!(
        h.register("Edu", Some(&invite.code)).await,
        AccountResponse::Registered { .. }
    ));
    h.shutdown().await;
}

#[tokio::test]
async fn notice_ban_and_unban_with_player_online() {
    let h = Harness::start("banir", None).await;
    assert!(matches!(
        h.register("Draco", None).await,
        AccountResponse::Registered { .. }
    ));
    let mut session = h.enter("Draco").await;

    // Aviso global.
    assert!(h.host.broadcast_notice("   ").await.is_err());
    h.host
        .broadcast_notice("Reinício em 5 minutos")
        .await
        .unwrap();
    match wait_for(&mut session, |m| matches!(m, ServerMessage::Notice { .. })).await {
        ServerMessage::Notice { text } => assert_eq!(text, "Reinício em 5 minutos"),
        other => panic!("{other:?}"),
    }

    // Registro do chat: tudo, ou só de uma conta (sem diferenciar maiúsculas).
    session
        .control
        .send(&ClientMessage::Chat {
            text: "alguém aí?".into(),
        })
        .await
        .unwrap();
    wait_for(&mut session, |m| matches!(m, ServerMessage::Chat { .. })).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    for filter in ["", " DRACO "] {
        let log = h.host.chat_log(filter, None).await.unwrap();
        assert_eq!(log.len(), 1, "{filter:?}");
        assert_eq!(log[0].record.text, "alguém aí?");
        let older = h.host.chat_log(filter, Some(log[0].id)).await.unwrap();
        assert!(older.is_empty());
    }
    assert!(h.host.chat_log("Ninguem", None).await.is_err());

    // Banir derruba o jogador online.
    assert!(h.host.ban_username("Ninguem", "x", None).await.is_err());
    assert!(h.host.ban_username("draco", "", None).await.is_err());
    let outcome = h
        .host
        .ban_username("draco", "trapaça", Some(Duration::from_secs(3600)))
        .await
        .unwrap();
    assert_eq!(outcome.username, "Draco");
    assert_eq!(outcome.kicked, 1);
    assert!(outcome.expires_at.is_some());
    match wait_for(&mut session, |m| matches!(m, ServerMessage::Kicked { .. })).await {
        ServerMessage::Kicked { reason } => assert!(reason.contains("trapaça"), "{reason}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        h.login("Draco").await,
        AccountResponse::Error(AccountError::Banned)
    );

    let bans = h.host.active_bans().await.unwrap();
    assert_eq!(bans.len(), 1);
    assert_eq!(bans[0].username, "Draco");
    assert_eq!(bans[0].created_by, arcantia_server::admin::PANEL_ACTOR);

    // Desbanir libera o login.
    assert_eq!(h.host.unban_account(bans[0].account_id).await.unwrap(), 1);
    assert!(h.host.active_bans().await.unwrap().is_empty());
    assert!(matches!(
        h.login("Draco").await,
        AccountResponse::LoggedIn(_)
    ));
    h.shutdown().await;
}
