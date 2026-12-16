//! `hlmp-mod`: DLL injetada no processo do Hogwarts Legacy pelo launcher.
//!
//! Fluxo (ver `docs/architecture.md`):
//! 1. `DllMain` cria uma thread e retorna imediatamente (nada pesado sob o loader lock);
//! 2. [`runtime::run`] inicia logs, lê o ticket do launcher e conecta ao servidor ([`net`]);
//! 3. inicializa a ponte com a engine ([`game`]: GObjects, FNamePool, hook de ProcessEvent);
//! 4. loop de sincronização: envia o estado local e aplica o estado remoto
//!    interpolado ([`sync`]).
//!
//! Módulos sem dependência do Windows (`net`, `sync`, `ticket`, `config`) têm testes
//! unitários e compilam em qualquer plataforma; o que toca a memória do jogo fica em
//! `ue` e `game::ue_bridge` (somente Windows).

pub mod config;
pub mod game;
pub mod logging;
pub mod net;
pub mod runtime;
pub mod scan;
pub mod sync;
pub mod ticket;
#[cfg(windows)]
pub mod ue;

/// Diretórios locais do HLMP (`%LOCALAPPDATA%\hlmp\...` no Windows).
pub fn data_dir() -> Option<std::path::PathBuf> {
    directories::ProjectDirs::from("", "", "hlmp").map(|d| d.data_local_dir().to_path_buf())
}

#[cfg(windows)]
mod dll {
    use core::ffi::c_void;

    use windows_sys::Win32::Foundation::{HINSTANCE, TRUE};
    use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
    use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

    /// Ponto de entrada da DLL.
    ///
    /// Regra: **nunca** faça trabalho pesado aqui (o loader lock está ativo). Apenas
    /// dispare a thread do runtime.
    #[unsafe(no_mangle)]
    #[allow(non_snake_case)]
    extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            // SAFETY: `module` é o handle desta DLL, fornecido pelo loader.
            unsafe { DisableThreadLibraryCalls(module) };
            let _ = std::thread::Builder::new()
                .name("hlmp-runtime".into())
                .spawn(crate::runtime::run_guarded);
        }
        TRUE
    }
}
