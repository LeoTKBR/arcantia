//! Iniciar o jogo: grava o ticket, abre o executável e injeta o `hlmp_mod.dll`.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use hlmp_protocol::handoff::{LaunchTicket, TICKET_FILE_NAME};

/// Nome da DLL do mod (gerada por `cargo build -p hlmp-mod`).
pub const MOD_DLL: &str = "hlmp_mod.dll";
/// Executável real do jogo (o da raiz é só um bootstrap).
pub const GAME_PROCESS: &str = "HogwartsLegacy.exe";
/// Trecho do caminho que identifica o executável real.
pub const GAME_BINARY_DIR: &str = r"Phoenix\Binaries\Win64";
/// Tempo máximo esperando o processo do jogo aparecer.
pub const PROCESS_TIMEOUT: Duration = Duration::from_secs(180);

/// Grava o ticket que o mod lerá ao iniciar.
pub fn write_ticket(mut ticket: LaunchTicket) -> Result<PathBuf> {
    let dir = directories::ProjectDirs::from("", "", "hlmp")
        .map(|d| d.data_local_dir().to_path_buf())
        .context("diretório de dados indisponível")?;
    std::fs::create_dir_all(&dir)?;
    ticket.created_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let path = dir.join(TICKET_FILE_NAME);
    std::fs::write(&path, serde_json::to_string_pretty(&ticket)?)?;
    Ok(path)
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
            "{} não encontrado. Rode `cargo build-client` e mantenha a DLL ao lado do launcher.",
            dll.display()
        );
    }
    Ok(dll)
}

/// Abre o jogo (se `game_exe` for informado), espera o processo e injeta a DLL.
/// `progress` recebe mensagens de andamento para a UI.
pub fn launch_and_inject(game_exe: Option<&Path>, progress: &dyn Fn(String)) -> Result<()> {
    let dll = mod_dll_path()?;
    if let Some(exe) = game_exe {
        if !exe.exists() {
            bail!("jogo não encontrado em {}", exe.display());
        }
        progress(format!("Iniciando {}...", exe.display()));
        std::process::Command::new(exe)
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .spawn()
            .with_context(|| format!("falha ao iniciar {}", exe.display()))?;
    }
    progress("Aguardando o processo do jogo...".into());
    let pid = inject::wait_for_process(GAME_PROCESS, GAME_BINARY_DIR, PROCESS_TIMEOUT)?;
    progress(format!("Jogo encontrado (PID {pid}). Injetando o mod..."));
    // Pequena espera para o processo terminar a inicialização do loader.
    std::thread::sleep(Duration::from_secs(2));
    inject::inject(pid, &dll)?;
    progress("Mod carregado. Bom jogo!".into());
    Ok(())
}

#[cfg(windows)]
mod inject {
    //! Injeção clássica: `VirtualAllocEx` + `WriteProcessMemory` + `CreateRemoteThread(LoadLibraryW)`.

    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, bail};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows_sys::Win32::System::Threading::{
        CreateRemoteThread, GetExitCodeThread, OpenProcess, PROCESS_CREATE_THREAD,
        PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
        PROCESS_VM_WRITE, QueryFullProcessImageNameW, WaitForSingleObject,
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

    fn image_path(pid: u32) -> Option<String> {
        // SAFETY: handle de consulta; buffer local com tamanho informado.
        unsafe {
            let h = Handle(OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid));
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

    fn find_process(name: &str, path_hint: &str) -> Option<u32> {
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
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if exe.eq_ignore_ascii_case(name)
                    && image_path(entry.th32ProcessID).is_some_and(|p| {
                        p.to_ascii_lowercase()
                            .contains(&path_hint.to_ascii_lowercase())
                    })
                {
                    return Some(entry.th32ProcessID);
                }
                ok = Process32NextW(snap.0, &mut entry);
            }
            None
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
mod inject {
    use std::path::Path;
    use std::time::Duration;

    pub fn wait_for_process(_: &str, _: &str, _: Duration) -> anyhow::Result<u32> {
        anyhow::bail!("injeção só é suportada no Windows")
    }

    pub fn inject(_: u32, _: &Path) -> anyhow::Result<()> {
        anyhow::bail!("injeção só é suportada no Windows")
    }
}
