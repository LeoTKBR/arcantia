//! Win32: processos, módulos, injeção (`VirtualAllocEx` + `WriteProcessMemory` +
//! `CreateRemoteThread(LoadLibraryW)`), registro, console e abertura de URLs/pastas.
//!
//! Único lugar do launcher com `unsafe`.

#[cfg(not(windows))]
pub use fallback::*;
#[cfg(windows)]
pub use win32::*;

#[cfg(windows)]
mod win32 {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use anyhow::{Result, bail};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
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
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows_sys::Win32::System::Threading::{
        CreateRemoteThread, GetExitCodeProcess, GetExitCodeThread, OpenProcess,
        PROCESS_CREATE_THREAD, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    use crate::platform::process::{GAME_PROCESS, ProcessInfo, error_advice, is_access_denied};

    /// Quanto esperar o `LoadLibraryW` remoto terminar.
    const LOAD_TIMEOUT_MS: u32 = 15_000;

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

    /// Chave de registro aberta por [`open_key`] (nunca as predefinidas, como `HKCU`).
    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: chave aberta por `RegOpenKeyExW` e fechada uma única vez.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(Some(0)).collect()
    }

    fn utf16_until_nul(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn last_error() -> u32 {
        // SAFETY: só lê o último erro da thread atual.
        unsafe { GetLastError() }
    }

    /// Mensagem com a etapa, o código do Windows e o que o jogador pode fazer.
    fn win_error(step: &str, code: u32) -> anyhow::Error {
        // O texto do sistema já traz o código: "Acesso negado. (os error 5)".
        let text = std::io::Error::from_raw_os_error(code.cast_signed());
        anyhow::anyhow!("{step} falhou: {text} — {}", error_advice(code))
    }

    /// Abre uma URL (`steam://`, `com.epicgames.launcher://`) ou pasta com o programa registrado.
    pub fn shell_open(target: &str) -> Result<()> {
        let verb = wide("open");
        let file = wide(target);
        // SAFETY: strings terminadas em zero que vivem durante a chamada.
        let result = unsafe {
            ShellExecuteW(
                core::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute retorna um valor > 32 em caso de sucesso.
        let code = result as usize;
        if code <= 32 {
            bail!("o Windows não conseguiu abrir {target} (código {code})");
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
            let mut buf = [0u16; 2048];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) == 0
            {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// Processos vivos. O caminho só é consultado para os que têm o nome do jogo.
    pub fn processes() -> Vec<ProcessInfo> {
        let mut list = Vec::new();
        // SAFETY: snapshot de processos; `entry.dwSize` inicializado como exigido pela API.
        unsafe {
            let snap = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0));
            if snap.0 == INVALID_HANDLE_VALUE {
                return list;
            }
            let mut entry: PROCESSENTRY32W = core::mem::zeroed();
            entry.dwSize = core::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap.0, &mut entry);
            while ok != 0 {
                let pid = entry.th32ProcessID;
                let name = utf16_until_nul(&entry.szExeFile);
                let is_game = name.eq_ignore_ascii_case(GAME_PROCESS);
                if !is_game || is_alive(pid) {
                    list.push(ProcessInfo {
                        pid,
                        parent: entry.th32ParentProcessID,
                        path: if is_game { image_path(pid) } else { None },
                        name,
                    });
                }
                ok = Process32NextW(snap.0, &mut entry);
            }
        }
        list
    }

    pub fn is_alive(pid: u32) -> bool {
        // SAFETY: handle de consulta fechado pelo `Handle`.
        unsafe {
            let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
            if h.0.is_null() {
                // Acesso negado: existe, mas não temos permissão para consultar.
                return is_access_denied(last_error());
            }
            let mut code = 0u32;
            GetExitCodeProcess(h.0, &mut code) != 0 && code == STILL_ACTIVE as u32
        }
    }

    /// Nomes dos módulos carregados (o primeiro é o executável) ou o código do erro. Falha de
    /// forma passageira enquanto o processo ainda está sendo criado.
    pub fn modules(pid: u32) -> Result<Vec<String>, u32> {
        // SAFETY: snapshot de módulos; `dwSize` inicializado como exigido pela API.
        unsafe {
            let snap = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid));
            if snap.0 == INVALID_HANDLE_VALUE {
                return Err(last_error());
            }
            let mut entry: MODULEENTRY32W = core::mem::zeroed();
            entry.dwSize = core::mem::size_of::<MODULEENTRY32W>() as u32;
            let mut list = Vec::new();
            let mut ok = Module32FirstW(snap.0, &mut entry);
            while ok != 0 {
                list.push(utf16_until_nul(&entry.szModule));
                ok = Module32NextW(snap.0, &mut entry);
            }
            Ok(list)
        }
    }

    /// Carrega `dll` no processo `pid`. Não confere se o módulo apareceu (ver [`modules`]).
    pub fn inject(pid: u32, dll: &Path) -> Result<()> {
        let path = wide(dll);
        let bytes = path.len() * 2;
        // SAFETY: sequência padrão de injeção; todos os handles/ponteiros são verificados; o
        // buffer remoto tem exatamente `bytes` bytes e só é liberado quando nenhuma thread
        // remota pode mais lê-lo.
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
                return Err(win_error("acesso ao jogo (OpenProcess)", last_error()));
            }
            let module = GetModuleHandleW(wide("kernel32.dll").as_ptr());
            let Some(load_library) = GetProcAddress(module, c"LoadLibraryW".as_ptr().cast()) else {
                return Err(win_error("busca do LoadLibraryW", last_error()));
            };
            let remote = VirtualAllocEx(
                process.0,
                core::ptr::null(),
                bytes,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            if remote.is_null() {
                return Err(win_error("VirtualAllocEx", last_error()));
            }
            let free = || VirtualFreeEx(process.0, remote, 0, MEM_RELEASE);
            if WriteProcessMemory(
                process.0,
                remote,
                path.as_ptr().cast(),
                bytes,
                core::ptr::null_mut(),
            ) == 0
            {
                let code = last_error();
                free();
                return Err(win_error("WriteProcessMemory", code));
            }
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
                let code = last_error();
                free();
                return Err(win_error("CreateRemoteThread", code));
            }
            if WaitForSingleObject(thread.0, LOAD_TIMEOUT_MS) != WAIT_OBJECT_0 {
                // A thread ainda pode ler o caminho: a memória fica com o jogo.
                bail!(
                    "o jogo não terminou de carregar a DLL em {} s",
                    LOAD_TIMEOUT_MS / 1000
                );
            }
            free();
            let mut exit_code = 0u32;
            GetExitCodeThread(thread.0, &mut exit_code);
            if exit_code == 0 {
                bail!(
                    "o jogo recusou a DLL (LoadLibraryW devolveu 0): arquivo bloqueado pelo \
                     antivírus ou danificado. Extraia o pacote do launcher de novo e adicione a \
                     pasta às exceções do antivírus"
                );
            }
            Ok(())
        }
    }

    /// Faz a saída de texto aparecer no terminal de quem chamou (o launcher é um app de janela).
    /// Se a saída foi redirecionada para arquivo ou pipe, não mexe nela.
    pub fn attach_console() {
        // SAFETY: consulta a saída padrão e, se preciso, usa o console do processo pai.
        unsafe {
            let kind = GetFileType(GetStdHandle(STD_OUTPUT_HANDLE));
            if kind != FILE_TYPE_DISK && kind != FILE_TYPE_PIPE {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }

    fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
        let key = wide(key);
        let value = wide(value);
        let mut buf = vec![0u16; 2048];
        let mut bytes = u32::try_from(buf.len() * 2).ok()?;
        // SAFETY: strings terminadas em zero; `buf` tem `bytes` bytes graváveis.
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                core::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        (status == 0)
            .then(|| utf16_until_nul(&buf))
            .filter(|s| !s.trim().is_empty())
    }

    /// `HKCU\Software\Valve\Steam\SteamPath`.
    pub fn steam_path() -> Option<PathBuf> {
        reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
            .map(|p| PathBuf::from(p.replace('/', r"\")))
    }

    /// Programas instalados: `(DisplayName, InstallLocation)` das chaves de desinstalação da
    /// máquina e do usuário, em 64 e 32 bits.
    pub fn installed_programs() -> Vec<(String, String)> {
        const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
        let mut programs = Vec::new();
        for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
                let Some(key) = open_key(root, UNINSTALL, KEY_READ | view) else {
                    continue;
                };
                programs.extend(subkeys(&key).iter().filter_map(|name| {
                    Some((
                        reg_string(key.0, name, "DisplayName")?,
                        reg_string(key.0, name, "InstallLocation")?,
                    ))
                }));
            }
        }
        programs
    }

    fn open_key(root: HKEY, path: &str, access: u32) -> Option<Key> {
        let path = wide(path);
        let mut key: HKEY = core::ptr::null_mut();
        // SAFETY: caminho terminado em zero; `key` recebe a chave aberta, fechada pelo `Key`.
        let status = unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, access, &mut key) };
        (status == 0).then_some(Key(key))
    }

    fn subkeys(key: &Key) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0.. {
            // Nomes de chave têm no máximo 255 caracteres.
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` tem `len` caracteres; os parâmetros opcionais são nulos.
            let status = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    core::ptr::null(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                )
            };
            if status != 0 {
                break;
            }
            names.push(utf16_until_nul(&buf));
        }
        names
    }
}

#[cfg(not(windows))]
mod fallback {
    use std::path::{Path, PathBuf};

    use anyhow::{Result, bail};

    use crate::platform::process::ProcessInfo;

    pub fn shell_open(_: &str) -> Result<()> {
        bail!("somente Windows")
    }
    pub fn processes() -> Vec<ProcessInfo> {
        Vec::new()
    }
    pub fn is_alive(_: u32) -> bool {
        false
    }
    pub fn modules(_: u32) -> Result<Vec<String>, u32> {
        Ok(Vec::new())
    }
    pub fn inject(_: u32, _: &Path) -> Result<()> {
        bail!("injeção só é suportada no Windows")
    }
    pub fn attach_console() {}
    pub fn steam_path() -> Option<PathBuf> {
        None
    }
    pub fn installed_programs() -> Vec<(String, String)> {
        Vec::new()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::platform::process::{SETTLE_TIME, ready_to_inject};

    #[test]
    fn sees_processes_modules_and_registry() {
        let me = std::process::id();
        assert!(processes().iter().any(|p| p.pid == me));
        assert!(is_alive(me));
        assert!(ready_to_inject(&modules(me).unwrap(), SETTLE_TIME));
        assert!(!installed_programs().is_empty());
    }

    #[test]
    #[ignore = "injeta uma DLL do Windows num processo auxiliar; rode à mão"]
    fn injects_into_a_process_just_created() {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let began = std::time::Instant::now();
        while !modules(pid).is_ok_and(|m| ready_to_inject(&m, SETTLE_TIME)) {
            assert!(began.elapsed() < SETTLE_TIME * 5);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let dll = Path::new(r"C:\Windows\System32\winmm.dll");
        let result = inject(pid, dll);
        let loaded = modules(pid).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        result.unwrap();
        assert!(loaded.iter().any(|m| m.eq_ignore_ascii_case("winmm.dll")));
        assert!(!is_alive(pid));
        assert!(inject(pid, dll).is_err());
    }
}
