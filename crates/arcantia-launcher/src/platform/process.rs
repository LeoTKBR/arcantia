//! Regras puras para reconhecer o processo do jogo e decidir quando dá para injetar o mod.
//! O acesso ao Windows (listar processos, módulos, injetar) fica em `launch::sys`.

use std::collections::HashSet;
use std::time::Duration;

/// Executável do jogo. O da raiz (bootstrap) e o real têm o **mesmo nome**.
pub const GAME_PROCESS: &str = "HogwartsLegacy.exe";
/// Pastas, a partir da raiz da instalação, até o executável real.
pub const GAME_BINARY_DIR: [&str; 3] = ["Phoenix", "Binaries", "Win64"];
/// Tempo de vida a partir do qual o processo é considerado assentado.
pub const SETTLE_TIME: Duration = Duration::from_secs(2);

const ERROR_ACCESS_DENIED: u32 = 5;

/// Processo em execução (só o que as regras usam).
#[derive(Debug, Clone, Default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// Caminho completo; `None` se o Windows não deixou consultar.
    pub path: Option<String>,
}

impl ProcessInfo {
    fn is_game_name(&self) -> bool {
        self.name.eq_ignore_ascii_case(GAME_PROCESS)
    }
}

fn normalized(path: &str) -> String {
    path.replace('/', r"\").to_ascii_lowercase()
}

/// O caminho é o do executável real (`...\Phoenix\Binaries\Win64\HogwartsLegacy.exe`)?
pub fn is_real_exe(path: &str) -> bool {
    let tail = format!(r"\{}\{GAME_PROCESS}", GAME_BINARY_DIR.join(r"\"));
    normalized(path).ends_with(&normalized(&tail))
}

/// Escolhe o processo do jogo onde o mod deve entrar:
/// 1. o executável real, pelo caminho;
/// 2. senão, um `HogwartsLegacy.exe` que descenda do que abrimos (`launched`) ou do executável
///    da raiz (`bootstrap`), sem ser o próprio executável da raiz.
pub fn pick_game(
    processes: &[ProcessInfo],
    bootstrap: Option<&str>,
    launched: Option<u32>,
) -> Option<u32> {
    let real = processes
        .iter()
        .find(|p| p.is_game_name() && p.path.as_deref().is_some_and(is_real_exe));
    if let Some(p) = real {
        return Some(p.pid);
    }
    let bootstrap = bootstrap.map(normalized);
    let is_bootstrap =
        |p: &ProcessInfo| bootstrap.is_some() && p.path.as_deref().map(normalized) == bootstrap;
    let mut roots: HashSet<u32> = processes
        .iter()
        .filter(|p| p.is_game_name() && is_bootstrap(p))
        .map(|p| p.pid)
        .collect();
    roots.extend(launched);
    processes
        .iter()
        .find(|p| {
            p.is_game_name() && !roots.contains(&p.pid) && descends_from(processes, p, &roots)
        })
        .map(|p| p.pid)
}

fn descends_from(processes: &[ProcessInfo], process: &ProcessInfo, roots: &HashSet<u32>) -> bool {
    let mut parent = process.parent;
    // O PID do pai pode ter sido reaproveitado: o limite evita andar em círculos.
    for _ in 0..8 {
        if roots.contains(&parent) {
            return true;
        }
        match processes.iter().find(|p| p.pid == parent) {
            Some(p) => parent = p.parent,
            None => return false,
        }
    }
    false
}

/// Já dá para injetar? Precisa do executável mapeado e do `kernel32` (onde fica o
/// `LoadLibraryW`), e de o processo ter assentado: API gráfica carregada ou [`SETTLE_TIME`] de
/// vida. Não espera a janela, que só aparece dezenas de segundos depois.
pub fn ready_to_inject(modules: &[String], age: Duration) -> bool {
    let has = |name: &str| modules.iter().any(|m| m.eq_ignore_ascii_case(name));
    let mapped = modules
        .first()
        .is_some_and(|m| m.to_ascii_lowercase().ends_with(".exe"))
        && has("kernel32.dll");
    let graphics = has("user32.dll") && (has("dxgi.dll") || has("d3d11.dll") || has("d3d12.dll"));
    mapped && (graphics || age >= SETTLE_TIME)
}

/// Orientação para um código de erro do Windows ao mexer no processo do jogo.
pub fn error_advice(code: u32) -> &'static str {
    if is_access_denied(code) {
        "sem permissão: feche o jogo e o launcher e abra os dois do mesmo jeito (se o jogo ou a \
         loja roda como administrador, o launcher também precisa rodar); se já for assim, \
         verifique o antivírus"
    } else {
        "verifique se o antivírus bloqueou o launcher ou o arcantia_mod.dll e adicione a pasta do \
         launcher às exceções"
    }
}

/// Permissão negada não se resolve esperando.
pub fn is_access_denied(code: u32) -> bool {
    code == ERROR_ACCESS_DENIED
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = r"D:\Meus Jogos\HL\HogwartsLegacy.exe";
    const REAL: &str = r"D:\Meus Jogos\HL\Phoenix\Binaries\Win64\HogwartsLegacy.exe";

    fn proc(pid: u32, parent: u32, name: &str, path: Option<&str>) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent,
            name: name.into(),
            path: path.map(Into::into),
        }
    }

    #[test]
    fn real_exe_is_found_by_path() {
        let list = [
            proc(10, 1, GAME_PROCESS, Some(ROOT)),
            proc(11, 10, "hogwartslegacy.EXE", Some(&REAL.replace('\\', "/"))),
        ];
        assert_eq!(pick_game(&list, None, None), Some(11));
    }

    #[test]
    fn bootstrap_is_never_the_game() {
        let list = [proc(10, 1, GAME_PROCESS, Some(ROOT))];
        assert_eq!(pick_game(&list, Some(ROOT), Some(10)), None);
        assert_eq!(pick_game(&list, Some(ROOT), None), None);
    }

    #[test]
    fn descendant_is_accepted_when_path_does_not_match() {
        let odd = Some(r"D:\outra\HogwartsLegacy.exe");
        let list = [
            proc(10, 1, GAME_PROCESS, Some(ROOT)),
            proc(12, 10, "ajudante.exe", None),
            proc(13, 12, GAME_PROCESS, odd),
        ];
        assert_eq!(pick_game(&list, Some(ROOT), Some(10)), Some(13), "neto");
        assert_eq!(pick_game(&list, Some(ROOT), None), Some(13), "pela loja");
        // O pai já saiu, mas continua registrado como pai.
        assert_eq!(pick_game(&list[2..], None, Some(12)), Some(13));
        let stranger = [proc(20, 4, GAME_PROCESS, odd)];
        assert_eq!(pick_game(&stranger, Some(ROOT), Some(10)), None);
    }

    #[test]
    fn injection_waits_for_the_process_to_settle() {
        let m = |names: &[&str]| names.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(!ready_to_inject(&[], SETTLE_TIME));
        assert!(!ready_to_inject(
            &m(&[GAME_PROCESS, "ntdll.dll"]),
            SETTLE_TIME
        ));
        let early = m(&[GAME_PROCESS, "ntdll.dll", "KERNEL32.DLL"]);
        assert!(!ready_to_inject(&early, Duration::ZERO));
        assert!(ready_to_inject(&early, SETTLE_TIME));
        let graphics = m(&[GAME_PROCESS, "KERNEL32.DLL", "USER32.dll", "dxgi.dll"]);
        assert!(ready_to_inject(&graphics, Duration::ZERO));
    }
}
