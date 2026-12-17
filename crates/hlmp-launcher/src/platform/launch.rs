//! Iniciar o jogo e entregar a sessão ao mod.
//!
//! Sequência ([`play`]):
//! 1. jogo já aberto? usa esse processo; senão inicia pela loja ([`GameInstall::launch_url`]);
//! 2. espera o executável real (`Phoenix\Binaries\Win64\HogwartsLegacy.exe`) **com janela
//!    visível** (a engine já está de pé);
//! 3. grava o ticket (token de sessão, sem senha) e apaga o status antigo;
//! 4. injeta `hlmp_mod.dll` e confirma que o módulo aparece no processo.
//!
//! Depois disso o launcher só acompanha `mod-status.json` ([`read_mod_status`]).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use hlmp_protocol::handoff::{LaunchTicket, ModStatus, STATUS_FILE_NAME, TICKET_FILE_NAME};

use super::game::GameInstall;

/// Nome da DLL do mod (gerada por `cargo build -p hlmp-mod`).
pub const MOD_DLL: &str = "hlmp_mod.dll";
/// Executável real do jogo (o da raiz é só um bootstrap).
pub const GAME_PROCESS: &str = "HogwartsLegacy.exe";
/// Trecho do caminho que identifica o executável real.
pub const GAME_BINARY_DIR: &str = r"Phoenix\Binaries\Win64";
/// Tempo máximo esperando o processo (a loja pode atualizar/verificar antes de abrir).
pub const PROCESS_TIMEOUT: Duration = Duration::from_secs(600);
/// Tempo máximo esperando a janela do jogo (primeira execução compila shaders).
pub const WINDOW_TIMEOUT: Duration = Duration::from_secs(600);

/// Diretório de dados local (`%LOCALAPPDATA%\hlmp`): ticket, status e logs do mod.
pub fn data_dir() -> Result<PathBuf> {
    directories::ProjectDirs::from("", "", "hlmp")
        .map(|d| d.data_local_dir().to_path_buf())
        .context("diretório de dados indisponível")
}

/// Grava o ticket que o mod lerá ao iniciar.
pub fn write_ticket(mut ticket: LaunchTicket) -> Result<()> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    ticket.created_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let path = dir.join(TICKET_FILE_NAME);
    std::fs::write(&path, serde_json::to_string_pretty(&ticket)?)
        .with_context(|| format!("falha ao gravar {}", path.display()))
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

/// Caminho da DLL do mod: ao lado do executável do launcher.
pub fn mod_dll_path() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dll = exe
        .parent()
        .context("launcher sem diretório")?
        .join(MOD_DLL);
    if !dll.exists() {
        bail!(
            "{} não encontrado. Mantenha a DLL ao lado do launcher (o build.bat já faz isso).",
            dll.display()
        );
    }
    Ok(dll)
}

/// PID do jogo, se estiver aberto.
pub fn running_game() -> Option<u32> {
    sys::find_process(GAME_PROCESS, GAME_BINARY_DIR)
}

pub fn is_alive(pid: u32) -> bool {
    sys::is_alive(pid)
}

/// Abre o jogo (ou usa o que já está aberto), entrega o ticket e injeta o mod.
/// Retorna o PID do jogo. `progress` recebe mensagens para a interface.
pub fn play(install: &GameInstall, ticket: LaunchTicket, progress: &dyn Fn(String)) -> Result<u32> {
    let dll = mod_dll_path()?;
    let pid = match running_game() {
        Some(pid) => {
            if sys::has_module(pid, MOD_DLL) {
                bail!(
                    "o mod já foi carregado neste jogo (PID {pid}). Feche o Hogwarts Legacy e \
                     clique em Jogar novamente."
                );
            }
            progress(format!("Jogo já está aberto (PID {pid})."));
            pid
        }
        None => {
            if !install.exe.exists() {
                bail!("jogo não encontrado em {}", install.exe.display());
            }
            match install.launch_url() {
                Some(url) => {
                    progress(format!("Iniciando pela {}...", install.store_label()));
                    sys::shell_open(&url)?;
                }
                None => {
                    progress(format!("Iniciando {}...", install.exe.display()));
                    std::process::Command::new(&install.exe)
                        .current_dir(install.exe.parent().unwrap_or(Path::new(".")))
                        .spawn()
                        .with_context(|| format!("falha ao iniciar {}", install.exe.display()))?;
                }
            }
            progress("Aguardando o processo do jogo...".into());
            sys::wait_for_process(GAME_PROCESS, GAME_BINARY_DIR, PROCESS_TIMEOUT)?
        }
    };

    progress("Aguardando a janela do jogo...".into());
    sys::wait_for_window(pid, WINDOW_TIMEOUT)?;

    clear_mod_status();
    write_ticket(ticket)?;
    progress(format!("Injetando o mod no jogo (PID {pid})..."));
    sys::inject(pid, &dll)?;
    if !sys::has_module(pid, MOD_DLL) {
        bail!("o mod não aparece entre os módulos do jogo após a injeção");
    }
    progress("Mod carregado: entrando no servidor...".into());
    Ok(pid)
}

#[cfg(windows)]
mod sys {
    //! Win32: processos, janelas, injeção (`VirtualAllocEx` + `WriteProcessMemory` +
    //! `CreateRemoteThread(LoadLibraryW)`) e abertura de URLs da loja.

    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, bail};
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
        Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows_sys::Win32::System::Threading::{
        CreateRemoteThread, GetExitCodeProcess, GetExitCodeThread, OpenProcess,
        PROCESS_CREATE_THREAD, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SW_SHOWNORMAL,
    };

    /// Fecha o handle ao sair do escopo.
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: handle válido obtido de uma API Win32 e fechado uma única vez.
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    fn utf16_until_nul(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    /// Abre uma URL (`steam://`, `com.epicgames.launcher://`) com o programa registrado.
    pub fn shell_open(url: &str) -> Result<()> {
        let verb = wide(std::ffi::OsStr::new("open"));
        let target = wide(std::ffi::OsStr::new(url));
        // SAFETY: strings terminadas em zero que vivem durante a chamada.
        let result = unsafe {
            ShellExecuteW(
                core::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute retorna um valor > 32 em caso de sucesso.
        if result as usize <= 32 {
            bail!("não foi possível abrir {url} (a loja está instalada?)");
        }
        Ok(())
    }

    fn image_path(pid: u32) -> Option<String> {
        // SAFETY: handle de consulta; buffer local com tamanho informado.
        unsafe {
            let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
            if h.0.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) == 0
            {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    pub fn find_process(name: &str, path_hint: &str) -> Option<u32> {
        let hint = path_hint.to_ascii_lowercase();
        // SAFETY: snapshot de processos; `entry.dwSize` inicializado como exigido pela API.
        unsafe {
            let snap = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0));
            if snap.0 == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut entry: PROCESSENTRY32W = core::mem::zeroed();
            entry.dwSize = core::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap.0, &mut entry);
            while ok != 0 {
                if utf16_until_nul(&entry.szExeFile).eq_ignore_ascii_case(name)
                    && image_path(entry.th32ProcessID)
                        .is_some_and(|p| p.to_ascii_lowercase().contains(&hint))
                {
                    return Some(entry.th32ProcessID);
                }
                ok = Process32NextW(snap.0, &mut entry);
            }
            None
        }
    }

    pub fn is_alive(pid: u32) -> bool {
        // SAFETY: handle de consulta fechado pelo `Handle`.
        unsafe {
            let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
            if h.0.is_null() {
                return false;
            }
            let mut code = 0u32;
            GetExitCodeProcess(h.0, &mut code) != 0 && code == STILL_ACTIVE as u32
        }
    }

    /// `true` se o processo `pid` já carregou um módulo chamado `module`.
    pub fn has_module(pid: u32, module: &str) -> bool {
        // SAFETY: snapshot de módulos; `dwSize` inicializado como exigido pela API.
        unsafe {
            let snap = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid));
            if snap.0 == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut entry: MODULEENTRY32W = core::mem::zeroed();
            entry.dwSize = core::mem::size_of::<MODULEENTRY32W>() as u32;
            let mut ok = Module32FirstW(snap.0, &mut entry);
            while ok != 0 {
                if utf16_until_nul(&entry.szModule).eq_ignore_ascii_case(module) {
                    return true;
                }
                ok = Module32NextW(snap.0, &mut entry);
            }
            false
        }
    }

    pub fn wait_for_process(name: &str, path_hint: &str, timeout: Duration) -> Result<u32> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(pid) = find_process(name, path_hint) {
                return Ok(pid);
            }
            if Instant::now() > deadline {
                bail!("o processo {name} não apareceu em {}s", timeout.as_secs());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    struct WindowSearch {
        pid: u32,
        found: bool,
    }

    unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: `lparam` é o `&mut WindowSearch` passado por `has_visible_window`, vivo
        // durante todo o `EnumWindows`.
        unsafe {
            let search = &mut *(lparam as *mut WindowSearch);
            let mut owner = 0u32;
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == search.pid && IsWindowVisible(hwnd) != 0 {
                search.found = true;
                return 0; // para a enumeração
            }
        }
        1
    }

    fn has_visible_window(pid: u32) -> bool {
        let mut search = WindowSearch { pid, found: false };
        // SAFETY: o callback só usa `search` durante a chamada síncrona.
        unsafe {
            EnumWindows(
                Some(enum_window),
                &mut search as *mut WindowSearch as LPARAM,
            )
        };
        search.found
    }

    pub fn wait_for_window(pid: u32, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if has_visible_window(pid) {
                return Ok(());
            }
            if !is_alive(pid) {
                bail!("o jogo foi fechado antes de abrir a janela");
            }
            if Instant::now() > deadline {
                bail!("a janela do jogo não apareceu em {}s", timeout.as_secs());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    pub fn inject(pid: u32, dll: &Path) -> Result<()> {
        let path = wide(dll.as_os_str());
        let bytes = path.len() * 2;
        // SAFETY: sequência padrão de injeção; todos os handles/ponteiros são verificados e
        // liberados; o buffer remoto tem exatamente `bytes` bytes.
        unsafe {
            let process = Handle(OpenProcess(
                PROCESS_CREATE_THREAD
                    | PROCESS_QUERY_INFORMATION
                    | PROCESS_VM_OPERATION
                    | PROCESS_VM_WRITE
                    | PROCESS_VM_READ,
                0,
                pid,
            ));
            if process.0.is_null() {
                bail!("OpenProcess falhou (execute o launcher com as mesmas permissões do jogo)");
            }
            let remote = VirtualAllocEx(
                process.0,
                core::ptr::null(),
                bytes,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            if remote.is_null() {
                bail!("VirtualAllocEx falhou");
            }
            let result = (|| -> Result<()> {
                if WriteProcessMemory(
                    process.0,
                    remote,
                    path.as_ptr().cast(),
                    bytes,
                    core::ptr::null_mut(),
                ) == 0
                {
                    bail!("WriteProcessMemory falhou");
                }
                let kernel32 = wide(std::ffi::OsStr::new("kernel32.dll"));
                let module = GetModuleHandleW(kernel32.as_ptr());
                let load_library = GetProcAddress(module, c"LoadLibraryW".as_ptr().cast())
                    .context("LoadLibraryW não encontrado")?;
                let thread = Handle(CreateRemoteThread(
                    process.0,
                    core::ptr::null(),
                    0,
                    Some(core::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
                    >(load_library)),
                    remote,
                    0,
                    core::ptr::null_mut(),
                ));
                if thread.0.is_null() {
                    bail!("CreateRemoteThread falhou");
                }
                WaitForSingleObject(thread.0, 15_000);
                let mut exit_code = 0u32;
                GetExitCodeThread(thread.0, &mut exit_code);
                if exit_code == 0 {
                    bail!("LoadLibraryW retornou NULL no processo do jogo (DLL incompatível?)");
                }
                Ok(())
            })();
            VirtualFreeEx(process.0, remote, 0, MEM_RELEASE);
            result
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use std::path::Path;
    use std::time::Duration;

    use anyhow::{Result, bail};

    pub fn shell_open(_: &str) -> Result<()> {
        bail!("somente Windows")
    }
    pub fn find_process(_: &str, _: &str) -> Option<u32> {
        None
    }
    pub fn is_alive(_: u32) -> bool {
        false
    }
    pub fn has_module(_: u32, _: &str) -> bool {
        false
    }
    pub fn wait_for_process(_: &str, _: &str, _: Duration) -> Result<u32> {
        bail!("injeção só é suportada no Windows")
    }
    pub fn wait_for_window(_: u32, _: Duration) -> Result<()> {
        bail!("somente Windows")
    }
    pub fn inject(_: u32, _: &Path) -> Result<()> {
        bail!("injeção só é suportada no Windows")
    }
}
