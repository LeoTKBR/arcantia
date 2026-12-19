//! Iniciar o jogo e entregar a sessão ao mod.
//!
//! Sequência ([`play`]):
//! 1. apaga o status antigo e grava o ticket (token de sessão, sem senha), **antes** de abrir;
//! 2. jogo já aberto? usa esse processo; senão inicia pela loja ([`GameInstall::launch_url`]) ou
//!    direto pelo executável;
//! 3. encontra o processo real (`Phoenix\Binaries\Win64\HogwartsLegacy.exe`) e, assim que ele
//!    assenta ([`process::ready_to_inject`]), injeta `arcantia_mod.dll`. **Não espera a janela**;
//! 4. confirma que o módulo aparece no processo e acompanha os primeiros segundos: se a loja
//!    reiniciar o jogo, recomeça no processo novo.
//!
//! Depois disso o launcher só acompanha `mod-status.json` ([`read_mod_status`]). Cada etapa vai
//! para `logs/launcher.log` com o tempo decorrido.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use arcantia_protocol::accounts::LoginGrant;
use arcantia_protocol::handoff::{
    LaunchTicket, ModStage, ModStatus, STATUS_FILE_NAME, TICKET_FILE_NAME,
};
use tracing::{error, info, warn};

use super::game::GameInstall;
use super::process::{self, ProcessInfo};

pub(crate) mod sys;

/// Nome da DLL do mod (gerada por `cargo build -p arcantia-mod`).
pub const MOD_DLL: &str = "arcantia_mod.dll";
/// Tempo máximo esperando o processo (a loja pode atualizar/verificar antes de abrir).
const PROCESS_TIMEOUT: Duration = Duration::from_secs(600);
/// O executável que abrimos saiu: quanto esperar o jogo aparecer.
const EXITED_TIMEOUT: Duration = Duration::from_secs(30);
/// O jogo fechou logo depois de abrir: quanto esperar a loja abri-lo de novo.
const RESTART_TIMEOUT: Duration = Duration::from_secs(45);
/// Reinícios seguidos tolerados.
const MAX_RESTARTS: u32 = 4;
/// Tempo máximo para o processo assentar.
const SETTLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Acesso negado por este tempo não é mais "processo ainda nascendo".
const DENIED_TIMEOUT: Duration = Duration::from_secs(5);
const INJECT_ATTEMPTS: u32 = 10;
const INJECT_RETRY: Duration = Duration::from_millis(500);
/// Depois de injetar: por quanto tempo vigiar se a loja reinicia o jogo.
const WATCH_TIME: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(150);
/// Intervalo entre avisos de "ainda aguardando".
const WAIT_NOTICE: Duration = Duration::from_secs(15);

/// Andamento do [`play`] para quem chamou (interface ou linha de comando).
#[derive(Debug, Clone)]
pub enum LaunchEvent {
    Step(String),
    /// O mod foi carregado neste processo. Pode se repetir se o jogo reiniciar.
    Injected(u32),
}

/// Diretório de dados local (`%LOCALAPPDATA%\arcantia\data`): ticket, status e logs.
pub fn data_dir() -> Result<PathBuf> {
    directories::ProjectDirs::from("", "", "arcantia")
        .map(|d| d.data_local_dir().to_path_buf())
        .context("diretório de dados indisponível")
}

/// Pasta dos logs do launcher e do mod.
pub fn log_dir() -> Result<PathBuf> {
    Ok(data_dir()?.join("logs"))
}

/// Log do mod (gravado de dentro do jogo).
pub fn mod_log_path() -> PathBuf {
    log_dir().unwrap_or_default().join("mod.log")
}

/// Abre a pasta de logs no Explorer.
pub fn open_log_dir() -> Result<()> {
    let dir = log_dir()?;
    std::fs::create_dir_all(&dir)?;
    sys::shell_open(&dir.to_string_lossy())
}

/// Monta o ticket. `address` é o endereço que funcionou para entrar na conta, e não a porta que
/// o servidor informa: num roteador ou túnel, a porta de fora pode ser outra.
pub fn ticket(
    address: &str,
    fingerprint: Option<String>,
    grant: &LoginGrant,
) -> Result<LaunchTicket, String> {
    Ok(LaunchTicket {
        server_address: arcantia_protocol::ServerAddress::parse(address)?.to_string(),
        cert_fingerprint: fingerprint,
        username: grant.username.clone(),
        session_token: grant.session_token.clone(),
        created_at: 0,
    })
}

/// Grava o ticket que o mod lerá ao iniciar, com a validade contada a partir de agora.
fn write_ticket(ticket: &LaunchTicket) -> Result<PathBuf> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("não foi possível criar a pasta {}", dir.display()))?;
    let mut ticket = ticket.clone();
    ticket.created_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let path = dir.join(TICKET_FILE_NAME);
    // Temporário + renomear: o mod nunca lê um arquivo pela metade.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&ticket)?)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .with_context(|| format!("falha ao gravar {}", path.display()))?;
    Ok(path)
}

/// Apaga o ticket: o token não fica em disco quando o jogo não vai usá-lo.
pub fn discard_ticket() {
    if let Ok(dir) = data_dir() {
        let _ = std::fs::remove_file(dir.join(TICKET_FILE_NAME));
    }
}

/// Status mais recente do mod do processo `pid` (ignora arquivos de execuções antigas).
pub fn read_mod_status(pid: u32) -> Option<ModStatus> {
    let text = std::fs::read_to_string(data_dir().ok()?.join(STATUS_FILE_NAME)).ok()?;
    let status: ModStatus = serde_json::from_str(&text).ok()?;
    (status.pid == pid).then_some(status)
}

fn clear_mod_status() {
    if let Ok(dir) = data_dir() {
        let _ = std::fs::remove_file(dir.join(STATUS_FILE_NAME));
    }
}

/// O mod já encerrou nesta etapa?
pub fn is_final(stage: ModStage) -> bool {
    matches!(stage, ModStage::Finished | ModStage::Error)
}

/// Caminho da DLL do mod: ao lado do executável do launcher.
pub fn mod_dll_path() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dll = exe
        .parent()
        .context("launcher sem diretório")?
        .join(MOD_DLL);
    if !dll.exists() {
        bail!(
            "falta o mod: {} não existe. Extraia o pacote do launcher inteiro; se o arquivo \
             sumiu, o antivírus pode tê-lo colocado em quarentena",
            dll.display()
        );
    }
    Ok(dll)
}

/// PID do jogo, se estiver aberto.
pub fn running_game() -> Option<u32> {
    process::pick_game(&sys::processes(), None, None)
}

/// Caminho do executável real do jogo que está aberto.
pub fn running_game_exe() -> Option<PathBuf> {
    let list = sys::processes();
    let pid = process::pick_game(&list, None, None)?;
    find_path(&list, pid).map(PathBuf::from)
}

fn find_path(list: &[ProcessInfo], pid: u32) -> Option<String> {
    list.iter().find(|p| p.pid == pid)?.path.clone()
}

pub fn is_alive(pid: u32) -> bool {
    sys::is_alive(pid)
}

/// O mod está carregado no processo `pid`?
pub fn has_mod(pid: u32) -> bool {
    sys::modules(pid).is_ok_and(|m| m.iter().any(|m| m.eq_ignore_ascii_case(MOD_DLL)))
}

/// Entrega o ticket, abre o jogo (ou usa o que já está aberto) e injeta o mod. Bloqueia até o
/// mod estar carregado e retorna o PID do jogo. `cancel` interrompe a espera.
pub fn play(
    install: &GameInstall,
    ticket: LaunchTicket,
    cancel: &AtomicBool,
    notify: &dyn Fn(LaunchEvent),
) -> Result<u32> {
    let run = Run {
        install,
        ticket,
        cancel,
        notify,
        started: Instant::now(),
    };
    info!(
        servidor = %run.ticket.server_address,
        usuario = %run.ticket.username,
        loja = install.store_label(),
        jogo = %install.exe.display(),
        "jogar: início"
    );
    let result = run.execute();
    let elapsed_ms = run.elapsed_ms();
    match &result {
        Ok(pid) => info!(pid, elapsed_ms, "jogar: mod carregado"),
        Err(e) => {
            error!(elapsed_ms, "jogar: falhou: {e:#}");
            discard_ticket();
        }
    }
    result
}

/// Resultado de tentar carregar o mod em um processo.
enum Load {
    Done,
    /// O processo fechou no meio do caminho.
    Gone,
}

struct Run<'a> {
    install: &'a GameInstall,
    ticket: LaunchTicket,
    cancel: &'a AtomicBool,
    notify: &'a dyn Fn(LaunchEvent),
    started: Instant,
}

impl Run<'_> {
    fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn step(&self, text: impl Into<String>) {
        let text = text.into();
        info!(elapsed_ms = self.elapsed_ms(), "jogar: {text}");
        (self.notify)(LaunchEvent::Step(text));
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Pausa entre consultas; falha se o jogador cancelou.
    fn pause(&self, time: Duration) -> Result<()> {
        std::thread::sleep(time);
        if self.cancelled() {
            bail!("entrada cancelada: se o jogo abrir, ele abre sem o mod");
        }
        Ok(())
    }

    fn execute(&self) -> Result<u32> {
        let dll = mod_dll_path()?;
        let running = running_game();
        if let Some(pid) = running
            && has_mod(pid)
        {
            if read_mod_status(pid).is_some_and(|s| is_final(s.stage)) {
                bail!(
                    "o mod já foi encerrado neste jogo (PID {pid}). Feche o Hogwarts Legacy e \
                     clique em JOGAR novamente"
                );
            }
            self.step(format!("O mod já está ativo no jogo aberto (PID {pid})."));
            (self.notify)(LaunchEvent::Injected(pid));
            return Ok(pid);
        }

        clear_mod_status();
        let path = write_ticket(&self.ticket)?;
        self.step(format!("Sessão gravada em {}.", path.display()));

        let mut launched = None;
        let mut pid = match running {
            Some(pid) => {
                self.step(format!(
                    "O jogo já está aberto (PID {pid}): o mod vai entrar nele."
                ));
                pid
            }
            None => {
                launched = self.open()?;
                self.wait_game(launched.as_mut(), PROCESS_TIMEOUT)?
            }
        };
        for _ in 0..=MAX_RESTARTS {
            match self.load_mod(pid, &dll)? {
                Load::Done => return Ok(pid),
                Load::Gone => {
                    self.step(format!(
                        "O processo {pid} fechou; aguardando a loja abrir o jogo de novo..."
                    ));
                    pid = self
                        .wait_game(launched.as_mut(), RESTART_TIMEOUT)
                        .with_context(|| {
                            format!(
                                "o jogo fechou logo depois de abrir (veja {})",
                                mod_log_path().display()
                            )
                        })?;
                }
            }
        }
        bail!(
            "o jogo reiniciou várias vezes seguidas; abra-o uma vez sem o launcher e tente de novo"
        )
    }

    /// Abre o jogo. Retorna o processo, se o executável foi aberto diretamente.
    fn open(&self) -> Result<Option<Child>> {
        if let Some(problem) = self.install.problem() {
            bail!(problem);
        }
        if let Some(url) = self.install.launch_url() {
            let store = self.install.store_label();
            self.step(format!("Abrindo o jogo pela {store}..."));
            sys::shell_open(&url).with_context(|| format!("a {store} não abriu"))?;
            return Ok(None);
        }
        let exe = self.install.launch_exe();
        self.step(format!("Abrindo {}...", exe.display()));
        let child = Command::new(&exe)
            .arg("-nosplash")
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .spawn()
            .with_context(|| {
                format!(
                    "falha ao iniciar {} (se o jogo pede administrador, abra o launcher como \
                     administrador)",
                    exe.display()
                )
            })?;
        self.step(format!("Executável aberto (PID {}).", child.id()));
        Ok(Some(child))
    }

    /// Espera o processo real do jogo aparecer.
    fn wait_game(&self, mut child: Option<&mut Child>, timeout: Duration) -> Result<u32> {
        let began = Instant::now();
        let mut next_notice = WAIT_NOTICE;
        let mut exited: Option<(Instant, String)> = None;
        let bootstrap = self.install.exe.to_string_lossy();
        self.step("Aguardando o processo do jogo...");
        loop {
            let list = sys::processes();
            let launched = child.as_ref().map(|c| c.id());
            if let Some(pid) = process::pick_game(&list, Some(&bootstrap), launched) {
                let path = find_path(&list, pid).unwrap_or_else(|| "caminho oculto".into());
                self.step(format!("Jogo encontrado: PID {pid} ({path})."));
                return Ok(pid);
            }
            if exited.is_none()
                && let Some(status) = child.as_mut().and_then(|c| c.try_wait().ok().flatten())
            {
                warn!(%status, "jogar: o executável aberto terminou e o jogo não apareceu");
                exited = Some((Instant::now(), status.to_string()));
            }
            if let Some((when, status)) = &exited
                && when.elapsed() > EXITED_TIMEOUT
            {
                bail!("o jogo fechou sem abrir ({status}); tente abri-lo uma vez sem o launcher");
            }
            let waited = began.elapsed();
            if waited > timeout {
                bail!(
                    "o processo do jogo não apareceu em {} s; veja se a loja está atualizando ou \
                     pedindo alguma confirmação",
                    timeout.as_secs()
                );
            }
            if waited > next_notice {
                next_notice += WAIT_NOTICE;
                self.step(format!(
                    "Ainda aguardando o jogo abrir ({} s)...",
                    waited.as_secs()
                ));
            }
            self.pause(POLL)?;
        }
    }

    fn load_mod(&self, pid: u32, dll: &Path) -> Result<Load> {
        if !self.wait_settled(pid)? {
            return Ok(Load::Gone);
        }
        // Renova a validade: a loja pode ter levado minutos para abrir o jogo.
        write_ticket(&self.ticket)?;
        if !self.inject_with_retries(pid, dll)? {
            return Ok(Load::Gone);
        }
        self.step(format!(
            "Mod carregado no jogo (PID {pid}): ele entra sozinho no servidor."
        ));
        (self.notify)(LaunchEvent::Injected(pid));

        // A loja pode reiniciar o jogo nos primeiros segundos, levando o mod junto.
        let began = Instant::now();
        while began.elapsed() < WATCH_TIME && !self.cancelled() {
            if !sys::is_alive(pid) {
                return Ok(Load::Gone);
            }
            if read_mod_status(pid).is_some_and(|s| entered_server(s.stage) || is_final(s.stage)) {
                break;
            }
            std::thread::sleep(POLL);
        }
        Ok(Load::Done)
    }

    /// `false` se o processo fechou antes de assentar.
    fn wait_settled(&self, pid: u32) -> Result<bool> {
        let began = Instant::now();
        loop {
            if !sys::is_alive(pid) {
                return Ok(false);
            }
            let age = began.elapsed();
            match sys::modules(pid) {
                Ok(m) if process::ready_to_inject(&m, age) => {
                    info!(pid, modulos = m.len(), "jogar: processo pronto para o mod");
                    return Ok(true);
                }
                Err(code)
                    if age > SETTLE_TIMEOUT
                        || (process::is_access_denied(code) && age > DENIED_TIMEOUT) =>
                {
                    bail!(
                        "o Windows não deixou consultar o jogo (PID {pid}, erro {code}): {}",
                        process::error_advice(code)
                    )
                }
                Ok(_) if age > SETTLE_TIMEOUT => {
                    bail!("o jogo (PID {pid}) não terminou de carregar; feche-o e tente de novo")
                }
                _ => {}
            }
            self.pause(POLL)?;
        }
    }

    /// `false` se o processo fechou.
    fn inject_with_retries(&self, pid: u32, dll: &Path) -> Result<bool> {
        let mut last = None;
        for attempt in 1..=INJECT_ATTEMPTS {
            if attempt > 1 {
                self.pause(INJECT_RETRY)?;
            }
            // Uma tentativa anterior pode ter terminado depois do prazo.
            if has_mod(pid) {
                return Ok(true);
            }
            if !sys::is_alive(pid) {
                return Ok(false);
            }
            self.step(format!(
                "Carregando o mod no jogo (PID {pid}, tentativa {attempt} de {INJECT_ATTEMPTS})..."
            ));
            let result = sys::inject(pid, dll);
            if has_mod(pid) {
                return Ok(true);
            }
            let error = result.err().unwrap_or_else(|| {
                anyhow::anyhow!("o mod não aparece entre os módulos do jogo após a injeção")
            });
            warn!(pid, attempt, "jogar: injeção falhou: {error:#}");
            last = Some(error);
        }
        if !sys::is_alive(pid) {
            return Ok(false);
        }
        mod_dll_path()?; // se a DLL sumiu no meio do caminho, esta é a explicação
        Err(last
            .unwrap_or_else(|| anyhow::anyhow!("motivo desconhecido"))
            .context("não foi possível carregar o mod no jogo"))
    }
}

/// O servidor já aceitou a entrada nesta etapa?
pub fn entered_server(stage: ModStage) -> bool {
    matches!(
        stage,
        ModStage::Connected
            | ModStage::EnteringWorld
            | ModStage::CreatingCharacter
            | ModStage::Running
    )
}
