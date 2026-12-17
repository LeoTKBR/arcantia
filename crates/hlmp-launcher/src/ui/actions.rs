//! Ações em background e tratamento das respostas. A rede roda no runtime tokio; a
//! inicialização do jogo, numa thread (bloqueia esperando o processo). Os resultados voltam
//! pela fila `events` e são aplicados em [`LauncherApp::drain_events`] a cada quadro.

use std::time::{Duration, Instant};

use eframe::egui;
use hlmp_net::CertVerification;
use hlmp_net::accounts::AccountReply;
use hlmp_protocol::accounts::{AccountAction, AccountError, AccountResponse, Credentials};
use hlmp_protocol::handoff::{LaunchTicket, ModStage, ModStatus};

use super::LauncherApp;
use super::state::{AccountFailure, AuthTab, Event, Probe, Request, Session};
use crate::platform::launch;

/// Intervalo de leitura do `mod-status.json` enquanto o jogo está aberto.
const STATUS_POLL: Duration = Duration::from_secs(1);

impl LauncherApp {
    pub(super) fn save(&mut self) {
        if let Err(e) = self.config.save() {
            self.log.push(format!("Falha ao salvar configuração: {e}"));
        }
    }

    pub(super) fn info(&mut self, text: impl Into<String>) {
        self.message = Some((false, text.into()));
    }

    pub(super) fn error(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.log.push(format!("Erro: {text}"));
        self.message = Some((true, text));
    }

    /// Envia uma requisição ao portal de contas do servidor `index` em background.
    pub(super) fn send(
        &mut self,
        index: usize,
        kind: Request,
        action: AccountAction,
        ctx: Option<&egui::Context>,
    ) {
        let Some(entry) = self.config.servers.get(index).cloned() else {
            return;
        };
        if kind == Request::Status {
            if let Some(p) = self.probes.get_mut(index) {
                *p = Probe::Pending;
            }
        } else {
            self.busy = true;
            self.message = None;
        }
        let verification = CertVerification::pinned_or_first_use(entry.pinned().as_deref());
        let tx = self.events_tx.clone();
        let ctx = ctx.cloned();
        self.runtime.spawn(async move {
            let result = hlmp_net::accounts::request(&entry.address, verification, action)
                .await
                .map_err(AccountFailure::from);
            let _ = tx.send(Event::Account {
                server: index,
                kind,
                result,
            });
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn refresh(&mut self, index: usize, ctx: &egui::Context) {
        self.send(index, Request::Status, AccountAction::Status, Some(ctx));
    }

    pub(super) fn select_server(&mut self, index: usize, ctx: &egui::Context) {
        if self.config.selected != Some(index) {
            self.session = None;
            self.message = None;
            self.form.clear_secrets();
            self.form.username = self.config.servers[index].username.clone();
        }
        self.config.selected = Some(index);
        self.refresh(index, ctx);
    }

    pub(super) fn login(&mut self, server: usize, ctx: Option<&egui::Context>) {
        let action = AccountAction::Login(Credentials {
            username: self.form.username.trim().to_owned(),
            password: self.form.password.clone(),
        });
        self.send(server, Request::Login, action, ctx);
    }

    fn handle_accounts(
        &mut self,
        server: usize,
        kind: Request,
        result: Result<AccountReply, AccountFailure>,
    ) {
        if kind != Request::Status {
            self.busy = false;
        }
        let reply = match result {
            Ok(reply) => reply,
            Err(AccountFailure::Mismatch(m)) => {
                if let Some(p) = self.probes.get_mut(server) {
                    *p = Probe::Mismatch(m);
                }
                self.error("o certificado do servidor mudou — veja o aviso acima");
                return;
            }
            Err(AccountFailure::Other(e)) => {
                if kind == Request::Status {
                    if let Some(p) = self.probes.get_mut(server) {
                        *p = Probe::Failed(e);
                    }
                } else {
                    self.error(format!("servidor indisponível: {e}"));
                }
                return;
            }
        };

        // TOFU: primeiro contato bem-sucedido grava o fingerprint.
        if let Some(entry) = self.config.servers.get_mut(server)
            && entry.pinned().is_none()
        {
            entry.fingerprint = reply.fingerprint.clone();
            self.log.push(format!(
                "Certificado de \"{}\" registrado: {}",
                entry.name, reply.fingerprint
            ));
            self.save();
        }

        match reply.response {
            AccountResponse::Status(status) => {
                // Primeiro contato com um servidor "Novo servidor": usa o nome que ele anuncia.
                if let Some(entry) = self.config.servers.get_mut(server)
                    && entry.name == crate::config::NEW_SERVER_NAME
                    && !status.server_name.trim().is_empty()
                {
                    entry.name = status.server_name.clone();
                    self.save();
                }
                if let Some(p) = self.probes.get_mut(server) {
                    *p = Probe::Ok(status, reply.elapsed);
                }
            }
            AccountResponse::Registered { username } => {
                self.info(format!("Conta \"{username}\" criada. Entrando..."));
                self.form.tab = AuthTab::Login;
                self.login(server, None);
            }
            AccountResponse::LoggedIn(grant) => {
                self.form.clear_secrets();
                if let Some(entry) = self.config.servers.get_mut(server) {
                    entry.username = grant.username.clone();
                }
                self.save();
                self.message = None;
                self.log.push(format!("Conectado como {}.", grant.username));
                self.session = Some(Session { server, grant });
            }
            AccountResponse::CharacterCreated(character) => {
                if let Some(s) = &mut self.session {
                    s.grant.character = Some(character);
                }
                self.info("Personagem criado! Agora é só clicar em Jogar.");
            }
            AccountResponse::Error(e) => {
                if matches!(e, AccountError::InvalidSession) {
                    self.session = None;
                }
                self.error(e.to_string());
            }
        }
    }

    /// Abre o jogo e entrega a sessão ao mod (thread própria: espera o processo e a janela).
    pub(super) fn play(&mut self, ctx: &egui::Context) {
        let (Some(session), Some(game)) = (&self.session, self.game.clone()) else {
            return;
        };
        let Some(entry) = self.config.servers.get(session.server) else {
            return;
        };
        // O endereço que funcionou para entrar na conta, e não a porta que o servidor informa: num
        // roteador ou túnel, a porta de fora pode ser outra.
        let address = match hlmp_protocol::ServerAddress::parse(&entry.address) {
            Ok(a) => a.to_string(),
            Err(e) => {
                self.error(e);
                return;
            }
        };
        let ticket = LaunchTicket {
            server_address: address,
            cert_fingerprint: entry.pinned(),
            username: session.grant.username.clone(),
            session_token: session.grant.session_token.clone(),
            created_at: 0,
        };
        self.launching = true;
        self.mod_status = None;
        let tx = self.events_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress = |msg: String| {
                let _ = tx.send(Event::Progress(msg));
                ctx.request_repaint();
            };
            let result = launch::play(&game, ticket, &progress).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Event::LaunchFinished(result));
            ctx.request_repaint();
        });
    }

    pub(super) fn drain_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            match event {
                Event::Account {
                    server,
                    kind,
                    result,
                } => self.handle_accounts(server, kind, result),
                Event::Progress(msg) => self.log.push(msg),
                Event::LaunchFinished(result) => {
                    self.launching = false;
                    match result {
                        Ok(pid) => self.game_pid = Some(pid),
                        Err(e) => self.error(e),
                    }
                }
            }
        }
    }

    /// Acompanha o mod dentro do jogo.
    pub(super) fn poll_game(&mut self, ctx: &egui::Context) {
        let Some(pid) = self.game_pid else {
            return;
        };
        if self.last_poll.is_some_and(|t| t.elapsed() < STATUS_POLL) {
            ctx.request_repaint_after(STATUS_POLL);
            return;
        }
        self.last_poll = Some(Instant::now());
        if !launch::is_alive(pid) {
            self.game_pid = None;
            self.log.push("O jogo foi fechado.".into());
            return;
        }
        if let Some(status) = launch::read_mod_status(pid)
            && self.mod_status.as_ref() != Some(&status)
        {
            self.log.push(format!("[mod] {}", status.message));
            self.mod_status = Some(status);
        }
        ctx.request_repaint_after(STATUS_POLL);
    }
}

/// O mod já está rodando neste jogo (não adianta injetar de novo).
pub(super) fn in_game_with_mod(status: Option<&ModStatus>) -> bool {
    status.is_some_and(|s| !matches!(s.stage, ModStage::Finished | ModStage::Error))
}
