//! Modo de linha de comando (`--play`), para testes automatizados: faz o mesmo caminho da
//! interface, sem abrir janela, e acompanha o mod até o jogo fechar.
//!
//! O launcher é um app de janela: a saída vai para o terminal de quem chamou (ou para o arquivo
//! ou pipe redirecionado) e **sempre** também para `launcher.log`.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use arcantia_net::CertVerification;
use arcantia_protocol::accounts::{
    AccountAction, AccountError, AccountResponse, CharacterCreation, Credentials, LoginGrant,
    Registration,
};
use arcantia_protocol::handoff::{ModStage, ModStatus};
use arcantia_protocol::{Gender, House};
use tracing::{error, info};

use crate::config::{LauncherConfig, gender_label, house_label};
use crate::entry::{self, MOD_SILENCE};
use crate::platform::game::{self, GameInstall};
use crate::platform::launch::{self, LaunchEvent};

pub const USAGE: &str = "\
Uso: arcantia-launcher --play --server <endereço> --user <nome> --password-stdin [opções]

Entra no servidor sem abrir a janela do launcher. A senha é lida da entrada padrão.

  --server <endereço>   servidor (host[:porta])
  --user <nome>         conta neste servidor
  --password-stdin      lê a senha (uma linha) da entrada padrão
  --register            cadastra a conta se ela ainda não existir
  --invite <código>     código de convite para o cadastro
  --house <casa>        gryffindor (padrão), hufflepuff, ravenclaw ou slytherin
  --gender <corpo>      male (padrão) ou female
  --game <caminho>      pasta ou executável do jogo (padrão: configuração ou detecção)
  --timeout <s>         encerra o acompanhamento depois deste tempo (o jogo continua aberto)

O progresso também vai para launcher.log. O launcher é um app de janela: num script do cmd, use
start /wait para esperar ele terminar.

Saída: 0 = entrou no mundo do servidor; 1 = falhou ou não chegou lá; 2 = uso incorreto.";

/// Intervalo de leitura do status do mod.
const POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayArgs {
    pub server: String,
    pub user: String,
    pub register: bool,
    pub invite: Option<String>,
    pub house: House,
    pub gender: Gender,
    pub game: Option<PathBuf>,
    pub timeout: Option<Duration>,
}

/// O que a linha de comando pede.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Gui,
    Help,
    Play(PlayArgs),
}

/// Interpreta os argumentos (sem o nome do programa).
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter().peekable();
    if args.peek().is_none() {
        return Ok(Command::Gui);
    }
    let (mut play, mut password_stdin) = (false, false);
    let (mut server, mut user) = (None, None);
    let mut out = PlayArgs {
        server: String::new(),
        user: String::new(),
        register: false,
        invite: None,
        house: House::Gryffindor,
        gender: Gender::Male,
        game: None,
        timeout: None,
    };
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("{flag} precisa de um valor"))
        };
        match flag.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--play" => play = true,
            "--password-stdin" => password_stdin = true,
            "--register" => out.register = true,
            "--server" => server = Some(value()?),
            "--user" => user = Some(value()?),
            "--invite" => out.invite = Some(value()?),
            "--game" => out.game = Some(value()?.into()),
            "--house" => out.house = parse_house(&value()?)?,
            "--gender" => out.gender = parse_gender(&value()?)?,
            "--timeout" => {
                let text = value()?;
                let secs = text
                    .parse()
                    .map_err(|_| format!("--timeout: {text:?} não é um número de segundos"))?;
                out.timeout = Some(Duration::from_secs(secs));
            }
            _ => return Err(format!("opção desconhecida: {flag}")),
        }
    }
    if !play {
        return Err("falta --play (sem opções, o launcher abre a janela)".into());
    }
    if !password_stdin {
        return Err("falta --password-stdin (a senha nunca vai na linha de comando)".into());
    }
    out.server = server.ok_or("falta --server")?;
    out.user = user.ok_or("falta --user")?;
    Ok(Command::Play(out))
}

fn parse_house(text: &str) -> Result<House, String> {
    match text.to_ascii_lowercase().as_str() {
        "gryffindor" => Ok(House::Gryffindor),
        "hufflepuff" => Ok(House::Hufflepuff),
        "ravenclaw" => Ok(House::Ravenclaw),
        "slytherin" => Ok(House::Slytherin),
        _ => Err(format!("--house: casa desconhecida {text:?}")),
    }
}

fn parse_gender(text: &str) -> Result<Gender, String> {
    match text.to_ascii_lowercase().as_str() {
        "male" => Ok(Gender::Male),
        "female" => Ok(Gender::Female),
        _ => Err(format!("--gender: use male ou female, não {text:?}")),
    }
}

/// Escreve no terminal sem falhar se não houver um.
pub fn print(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn say(text: impl AsRef<str>) {
    info!("cli: {}", text.as_ref());
    print(text.as_ref());
}

/// Executa o `--play`. `true` = o jogador chegou ao mundo do servidor.
pub fn run(args: &PlayArgs, password: String, runtime: &tokio::runtime::Runtime) -> bool {
    match play(args, password, runtime) {
        Ok(entered) => entered,
        Err(e) => {
            error!("cli: {e:#}");
            print(&format!("ERRO: {e:#}"));
            false
        }
    }
}

/// Lê a senha (uma linha) da entrada padrão.
pub fn read_password() -> std::io::Result<String> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(clean_password(&line).to_owned())
}

/// Tira a quebra de linha e o BOM que o PowerShell pode pôr no começo.
fn clean_password(line: &str) -> &str {
    line.trim_start_matches('\u{feff}')
        .trim_end_matches(['\r', '\n'])
}

/// Conversa com o portal de contas sempre com o mesmo certificado.
struct Portal<'a> {
    runtime: &'a tokio::runtime::Runtime,
    address: &'a str,
    fingerprint: Option<String>,
}

impl Portal<'_> {
    fn request(&mut self, action: AccountAction) -> Result<AccountResponse> {
        let verification = CertVerification::pinned_or_first_use(self.fingerprint.as_deref());
        let reply = self
            .runtime
            .block_on(arcantia_net::accounts::request(
                self.address,
                verification,
                action,
            ))
            .with_context(|| format!("servidor {} indisponível", self.address))?;
        if self.fingerprint.is_none() {
            say(format!("Certificado do servidor: {}", reply.fingerprint));
            self.fingerprint = Some(reply.fingerprint);
        }
        Ok(reply.response)
    }
}

fn play(args: &PlayArgs, password: String, runtime: &tokio::runtime::Runtime) -> Result<bool> {
    let config = LauncherConfig::load();
    let mut portal = Portal {
        runtime,
        address: &args.server,
        // O certificado que o jogador já aceitou pela interface, se o servidor é conhecido.
        fingerprint: config
            .servers
            .iter()
            .find(|s| s.address.trim() == args.server.trim())
            .and_then(|s| s.pinned()),
    };
    let grant = enter(&mut portal, args, password)?;
    let game = match &args.game {
        Some(path) => GameInstall::from_path(path),
        None => game::saved_or_detected(config.game_exe.as_deref())
            .context("Hogwarts Legacy não encontrado: informe a pasta com --game")?,
    };
    if let Some(problem) = game.problem() {
        bail!("jogo: {problem}");
    }
    say(format!(
        "Jogo ({}): {}",
        game.store_label(),
        game.exe.display()
    ));
    let ticket = launch::ticket(&args.server, portal.fingerprint, &grant)
        .map_err(|e| anyhow::anyhow!("endereço do servidor: {e}"))?;

    let started = Instant::now();
    let deadline = args.timeout.map(|t| started + t);
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(timeout) = args.timeout {
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(timeout);
            cancel.store(true, Ordering::Relaxed);
        });
    }
    let pid = launch::play(&game, ticket, &cancel, &|event| match event {
        LaunchEvent::Step(text) => {
            print(&format!(
                "[{:6.1}s] {text}",
                started.elapsed().as_secs_f32()
            ));
        }
        LaunchEvent::Injected(_) => {}
    })?;
    Ok(follow(pid, started, deadline))
}

/// Status, cadastro (se pedido), login e personagem.
fn enter(portal: &mut Portal<'_>, args: &PlayArgs, password: String) -> Result<LoginGrant> {
    match portal.request(AccountAction::Status)? {
        AccountResponse::Status(s) => {
            say(format!(
                "Servidor \"{}\": {}/{} online, protocolo {}.",
                s.server_name, s.players_online, s.max_players, s.protocol_version
            ));
            if let Some(problem) = entry::server_problem(&s) {
                bail!(problem);
            }
        }
        other => return Err(unexpected("status", &other)),
    }
    let credentials = Credentials {
        username: args.user.trim().to_owned(),
        password,
    };
    if args.register {
        let action = AccountAction::Register(Registration {
            credentials: credentials.clone(),
            invite_code: args.invite.clone(),
        });
        match portal.request(action)? {
            AccountResponse::Registered { username } => {
                say(format!("Conta \"{username}\" criada."));
            }
            AccountResponse::Error(AccountError::UsernameTaken) => {
                say("A conta já existe: entrando nela.");
            }
            other => return Err(unexpected("cadastro", &other)),
        }
    }
    let mut grant = match portal.request(AccountAction::Login(credentials))? {
        AccountResponse::LoggedIn(grant) => grant,
        other => return Err(unexpected("login", &other)),
    };
    say(format!("Conectado como {}.", grant.username));
    if grant.character.is_none() {
        let action = AccountAction::CreateCharacter(CharacterCreation {
            session_token: grant.session_token.clone(),
            house: args.house,
            gender: args.gender,
        });
        match portal.request(action)? {
            AccountResponse::CharacterCreated(character) => {
                say(format!(
                    "Personagem criado: {} · {}.",
                    house_label(args.house),
                    gender_label(args.gender)
                ));
                grant.character = Some(character);
            }
            other => return Err(unexpected("criação do personagem", &other)),
        }
    }
    Ok(grant)
}

fn unexpected(what: &str, response: &AccountResponse) -> anyhow::Error {
    match response {
        AccountResponse::Error(e) => anyhow::anyhow!("{what}: {e}"),
        _ => anyhow::anyhow!("{what}: resposta inesperada do servidor"),
    }
}

/// Acompanha o status do mod até o jogo fechar ou o prazo acabar.
fn follow(pid: u32, started: Instant, deadline: Option<Instant>) -> bool {
    let injected = Instant::now();
    let mut last: Option<ModStatus> = None;
    let mut warned = false;
    let mut entered = false;
    let elapsed = || format!("[{:6.1}s]", started.elapsed().as_secs_f32());
    loop {
        if let Some(status) = launch::read_mod_status(pid)
            && last.as_ref() != Some(&status)
        {
            say(format!(
                "{} [mod] {:?}: {}",
                elapsed(),
                status.stage,
                status.message
            ));
            entered |= status.stage == ModStage::Running;
            last = Some(status);
        }
        if last.is_none() && !warned && injected.elapsed() > MOD_SILENCE {
            warned = true;
            say(format!(
                "{} AVISO: o mod não deu sinal em {} s; veja {}",
                elapsed(),
                MOD_SILENCE.as_secs(),
                launch::mod_log_path().display()
            ));
        }
        if !launch::is_alive(pid) {
            say(format!("{} O jogo foi fechado.", elapsed()));
            break;
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            say(format!(
                "{} Fim do tempo de acompanhamento; o jogo continua aberto.",
                elapsed()
            ));
            break;
        }
        std::thread::sleep(POLL);
    }
    entered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_line(line: &str) -> Result<Command, String> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn no_arguments_opens_the_window() {
        assert_eq!(parse_line(""), Ok(Command::Gui));
        assert_eq!(parse_line("--play --help"), Ok(Command::Help));
    }

    #[test]
    fn full_command_line() {
        let cmd = parse_line(
            "--play --server 10.0.0.1:7777 --user Alice --password-stdin --register --invite ABC \
             --house Slytherin --gender female --game D:/HL --timeout 90",
        );
        assert_eq!(
            cmd,
            Ok(Command::Play(PlayArgs {
                server: "10.0.0.1:7777".into(),
                user: "Alice".into(),
                register: true,
                invite: Some("ABC".into()),
                house: House::Slytherin,
                gender: Gender::Female,
                game: Some("D:/HL".into()),
                timeout: Some(Duration::from_secs(90)),
            }))
        );
    }

    #[test]
    fn mistakes_are_explained() {
        let base = "--play --server s --user u --password-stdin";
        assert!(parse_line(base).is_ok());
        for (line, expected) in [
            ("--server s --user u --password-stdin", "--play"),
            ("--play --server s --user u", "--password-stdin"),
            ("--play --user u --password-stdin", "--server"),
            ("--play --server --user u --password-stdin", "--server"),
            (&format!("{base} --house trouxa"), "--house"),
            (&format!("{base} --timeout muito"), "--timeout"),
            (&format!("{base} --password x"), "--password"),
        ] {
            let error = parse_line(line).unwrap_err();
            assert!(error.contains(expected), "{line}: {error}");
        }
    }

    #[test]
    fn password_line_is_cleaned() {
        assert_eq!(clean_password("\u{feff} com espaço \r\n"), " com espaço ");
    }
}
