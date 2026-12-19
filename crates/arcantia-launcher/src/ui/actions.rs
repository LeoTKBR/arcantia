//! Ações em background e tratamento das respostas. A rede roda no runtime tokio; a
//! inicialização do jogo, numa thread (bloqueia esperando o processo). Os resultados voltam
//! pela fila `events` e são aplicados em [`LauncherApp::drain_events`] a cada quadro.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arcantia_net::CertVerification;
use arcantia_net::accounts::AccountReply;
use arcantia_protocol::accounts::{AccountAction, AccountError, AccountResponse, Credentials};
use arcantia_protocol::handoff::ModStage;

use super::LauncherApp;
use super::format::now_unix;
use super::state::{AccountFailure, AuthTab, Event, Probe, Request, Session};
use crate::entry::{self, MOD_SILENCE};
use crate::platform::game;
use crate::platform::launch::{self, LaunchEvent};

/// Intervalo entre consultas ao jogo aberto e ao `mod-status.json`.
const GAME_POLL: Duration = Duration::from_secs(1);
/// Entrada automática esperando o servidor (lotado, fora do ar): intervalo entre consultas.
const SERVER_RETRY: Duration = Duration::from_secs(15);

impl LauncherApp {
    pub(super) fn save(&mut self) {
        if let Err(e) = self.config.save() {
            self.note(format!("Falha ao salvar configuração: {e}"));
        }
    }

    /// Registra na tela e em `launcher.log`. Nunca passe senha nem token.
    pub(super) fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        tracing::info!("{text}");
        self.log.push(text);
    }

    pub(super) fn note_game(&mut self) {
        let text = match &self.game {
            Some(g) => match g.problem() {
                None => format!("Jogo ({}): {}", g.store_label(), g.exe.display()),
                Some(problem) => format!("Jogo: {problem}"),
            },
            None => "Hogwarts Legacy não encontrado: escolha a pasta do jogo.".into(),
        };
        self.note(text);
    }

    pub(super) fn info(&mut self, text: impl Into<String>) {
        self.message = Some((false, text.into()));
    }

    pub(super) fn error(&mut self, text: impl Into<String>) {
        let text = text.into();
        tracing::error!("{text}");
        self.log.push(format!("Erro: {text}"));
        self.message = Some((true, text));
    }

    /// Envia uma requisição ao portal de contas do servidor `index` em background.
    pub(super) fn send(&mut self, index: usize, kind: Request, action: AccountAction) {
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
        let ctx = self.ctx.clone();
        self.runtime.spawn(async move {
            let result = arcantia_net::accounts::request(&entry.address, verification, action)
                .await
                .map_err(AccountFailure::from);
            let _ = tx.send(Event::Account {
                server: index,
                kind,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub(super) fn refresh(&mut self, index: usize) {
        self.last_refresh = Instant::now();
        self.send(index, Request::Status, AccountAction::Status);
    }

    pub(super) fn select_server(&mut self, index: usize) {
        if self.config.selected != Some(index) {
            self.session = None;
            self.auto.cancel();
            self.message = None;
            self.form.clear_secrets();
            self.form.username = self.config.servers[index].username.clone();
        }
        self.config.selected = Some(index);
        self.refresh(index);
    }

    pub(super) fn login(&mut self, server: usize) {
        let action = AccountAction::Login(Credentials {
            username: self.form.username.trim().to_owned(),
            password: self.form.password.clone(),
        });
        self.send(server, Request::Login, action);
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
                    tracing::warn!(server, "servidor não respondeu: {e}");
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
            let text = format!(
                "Certificado de \"{}\" registrado: {}",
                entry.name, reply.fingerprint
            );
            self.note(text);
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
                self.login(server);
            }
            AccountResponse::LoggedIn(grant) => {
                self.form.clear_secrets();
                if let Some(entry) = self.config.servers.get_mut(server) {
                    entry.username = grant.username.clone();
                }
                self.save();
                self.message = None;
                self.note(format!("Conectado como {}.", grant.username));
                self.session = Some(Session { server, grant });
                self.arm_auto_entry();
            }
            AccountResponse::CharacterCreated(character) => {
                if let Some(s) = &mut self.session {
                    s.grant.character = Some(character);
                }
                self.note("Personagem criado.");
                self.arm_auto_entry();
                self.info(if self.auto.is_armed() {
                    "Personagem criado! Entrando no jogo..."
                } else {
                    "Personagem criado! Agora é só clicar em JOGAR."
                });
            }
            AccountResponse::Error(e) => {
                if matches!(e, AccountError::InvalidSession) {
                    self.session = None;
                }
                self.error(e.to_string());
            }
        }
    }

    /// Depois do login ou de criar o personagem: entra sozinho, se a opção estiver ligada.
    fn arm_auto_entry(&mut self) {
        let has_character = self
            .session
            .as_ref()
            .is_some_and(|s| s.grant.character.is_some());
        self.auto.arm(
            self.config.auto_play && self.launching.is_none() && !self.mod_active(),
            has_character,
        );
        self.auto_waiting.clear();
        if self.game.as_ref().is_none_or(|g| g.problem().is_some()) {
            self.game = game::saved_or_detected(self.config.game_exe.as_deref());
            self.note_game();
        }
        // O status da abertura do launcher pode estar velho (servidor ligado depois, vagas).
        if let Some(server) = self.session.as_ref().map(|s| s.server) {
            self.refresh(server);
        }
    }

    /// Conduz a entrada automática a cada quadro.
    pub(super) fn auto_enter(&mut self) {
        if !self.auto.is_armed() {
            return;
        }
        let here = self
            .selected()
            .filter(|&i| self.session.as_ref().is_some_and(|s| s.server == i));
        let Some(index) = here else {
            self.auto.cancel();
            return;
        };
        let missing = self.missing(index);
        if self.auto.tick(missing.is_empty(), Instant::now()) {
            self.note("Entrada automática: abrindo o jogo.");
            self.play();
            return;
        }
        self.ctx.request_repaint_after(Duration::from_millis(200));
        if matches!(self.probes[index], Probe::Pending) {
            return;
        }
        if self.auto_waiting != missing {
            if !missing.is_empty() {
                self.note(format!("Para entrar falta: {}.", missing.join("; ")));
            }
            self.auto_waiting = missing;
        }
        if self.server_missing(index).is_some() && self.last_refresh.elapsed() > SERVER_RETRY {
            self.refresh(index);
        }
    }

    /// O que falta do lado do servidor para jogar.
    fn server_missing(&self, index: usize) -> Option<String> {
        match &self.probes[index] {
            Probe::Ok(status, _) => entry::server_problem(status),
            Probe::Pending => Some("consultando o servidor...".into()),
            Probe::Unknown => Some("clique em Atualizar para consultar o servidor".into()),
            Probe::Failed(e) => Some(format!("servidor fora do ar ({e})")),
            Probe::Mismatch(_) => Some("o certificado do servidor mudou: confira acima".into()),
        }
    }

    /// Tudo o que falta para jogar no servidor `index` (vazio = pronto).
    pub(super) fn missing(&self, index: usize) -> Vec<String> {
        let mut missing: Vec<String> = self.server_missing(index).into_iter().collect();
        match self.session.as_ref().filter(|s| s.server == index) {
            None => missing.push("entre na sua conta ou crie uma".into()),
            Some(s) if s.grant.expires_at <= now_unix() => {
                missing.push("a sessão expirou: saia da conta e entre de novo".into());
            }
            Some(s) if s.grant.character.is_none() => {
                missing.push("crie o seu personagem".into());
            }
            Some(_) => {}
        }
        match &self.game {
            None => missing.push("Hogwarts Legacy não encontrado: escolha a pasta do jogo".into()),
            Some(g) => missing.extend(g.problem()),
        }
        missing.extend(launch::mod_dll_path().err().map(|e| format!("{e:#}")));
        missing
    }

    /// O mod está carregado e ativo no jogo aberto (não adianta injetar de novo).
    pub(super) fn mod_active(&self) -> bool {
        self.injected_at.is_some()
            && self
                .mod_status
                .as_ref()
                .is_none_or(|s| !launch::is_final(s.stage))
    }

    /// Entrega a sessão ao mod e abre o jogo (thread própria: espera o processo aparecer).
    pub(super) fn play(&mut self) {
        self.auto.cancel();
        self.launch_error = None;
        let (Some(session), Some(game)) = (&self.session, self.game.clone()) else {
            return;
        };
        let Some(entry) = self.config.servers.get(session.server) else {
            return;
        };
        let ticket = match launch::ticket(&entry.address, entry.pinned(), &session.grant) {
            Ok(ticket) => ticket,
            Err(e) => {
                self.error(e);
                return;
            }
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.launching = Some(cancel.clone());
        let tx = self.events_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let notify = |event: LaunchEvent| {
                let _ = tx.send(Event::Launch(event));
                ctx.request_repaint();
            };
            let result = launch::play(&game, ticket, &cancel, &notify);
            let _ = tx.send(Event::LaunchFinished(result.map_err(|e| format!("{e:#}"))));
            ctx.request_repaint();
        });
    }

    /// Desiste da contagem ou da espera pelo jogo.
    pub(super) fn cancel_entry(&mut self) {
        self.auto.cancel();
        if let Some(cancel) = &self.launching {
            cancel.store(true, Ordering::Relaxed);
        }
        self.note("Entrada cancelada pelo jogador.");
    }

    pub(super) fn drain_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            match event {
                Event::Account {
                    server,
                    kind,
                    result,
                } => self.handle_accounts(server, kind, result),
                // O `launch` já registrou no arquivo.
                Event::Launch(LaunchEvent::Step(text)) => self.log.push(text),
                Event::Launch(LaunchEvent::Injected(pid)) => {
                    self.forget_mod();
                    self.game_pid = Some(pid);
                    self.injected_at = Some(Instant::now());
                }
                Event::LaunchFinished(result) => {
                    self.launching = None;
                    if let Err(e) = result {
                        self.log.push(format!("Erro: {e}"));
                        self.launch_error = Some(e);
                    }
                }
            }
        }
    }

    /// Esquece o andamento do mod de um jogo anterior.
    fn forget_mod(&mut self) {
        self.injected_at = None;
        self.mod_status = None;
        self.steps = 0;
        self.silence_warned = false;
    }

    /// Acompanha o jogo aberto e o mod dentro dele.
    pub(super) fn poll_game(&mut self) {
        self.ctx.request_repaint_after(GAME_POLL);
        if self.last_poll.is_some_and(|t| t.elapsed() < GAME_POLL) {
            return;
        }
        self.last_poll = Some(Instant::now());
        match self.game_pid {
            Some(pid) if launch::is_alive(pid) => self.poll_mod(pid),
            Some(_) => self.game_closed(),
            // Enquanto abrimos o jogo, quem procura o processo é o `launch::play`.
            None if self.launching.is_none() => self.find_open_game(),
            None => {}
        }
    }

    /// Jogo aberto por fora (ou antes do launcher): aprende onde ele está e se já tem o mod.
    fn find_open_game(&mut self) {
        let Some(pid) = launch::running_game() else {
            return;
        };
        self.game_pid = Some(pid);
        if self.game.as_ref().is_none_or(|g| g.problem().is_some())
            && let Some(found) = game::detect_running()
        {
            self.config.game_exe = Some(found.exe.clone());
            self.game = Some(found);
            self.note_game();
            self.save();
        }
        if launch::has_mod(pid) {
            self.note(format!("Jogo aberto (PID {pid}) já com o mod."));
            self.injected_at = Some(Instant::now());
        } else {
            self.note(format!("Jogo aberto (PID {pid}) sem o mod."));
        }
    }

    fn poll_mod(&mut self, pid: u32) {
        if let Some(status) = launch::read_mod_status(pid)
            && self.mod_status.as_ref() != Some(&status)
        {
            self.note(format!("[mod] {:?}: {}", status.stage, status.message));
            if let Some(done) = entry::steps_done(status.stage) {
                self.steps = self.steps.max(done);
            }
            self.mod_status = Some(status);
        }
        if self.mod_silent() && !self.silence_warned {
            self.silence_warned = true;
            self.note(format!(
                "O mod não deu sinal em {} s; veja {}",
                MOD_SILENCE.as_secs(),
                launch::mod_log_path().display()
            ));
        }
    }

    /// Mod carregado há tempo demais sem publicar nada.
    pub(super) fn mod_silent(&self) -> bool {
        self.mod_status.is_none() && self.injected_at.is_some_and(|t| t.elapsed() > MOD_SILENCE)
    }

    /// O jogo fechou: libera o JOGAR de novo.
    fn game_closed(&mut self) {
        self.note("O jogo foi fechado.");
        // Guarda o motivo, se o mod deixou um.
        if let Some(status) = self
            .mod_status
            .take_if(|s| s.stage == ModStage::Error && self.launching.is_none())
        {
            self.launch_error = Some(format!("o mod parou: {}", status.message));
        }
        self.game_pid = None;
        self.forget_mod();
    }
}
