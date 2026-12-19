//! `arcantia-mod`: DLL injetada no processo do Hogwarts Legacy pelo launcher.
//!
//! Fluxo (ver `docs/architecture.md` e `docs/mod-runtime.md`):
//! 1. `DllMain` cria uma thread e retorna imediatamente (nada pesado sob o loader lock);
//! 2. [`runtime`] inicia logs, lê o ticket do launcher ([`handoff`]) e conecta ao servidor
//!    ([`runtime::net`]);
//! 3. inicializa a ponte com a engine ([`game`]: GObjects, FNamePool, hook de ProcessEvent);
//! 4. [`runtime::bootstrap`]: entra no mundo sem o menu, cria (conta nova) ou aplica o
//!    personagem que veio do servidor — o servidor é a fonte de verdade;
//! 5. loop de sincronização: envia o estado local e aplica o estado remoto interpolado
//!    ([`sync`]). O andamento vai para o launcher via [`handoff::status`].
//!
//! Organização das pastas:
//! - `handoff/` — arquivos trocados com o launcher: `config`, `ticket`, `status`;
//! - `runtime/` — orquestração, `bootstrap` (máquina de estados) e `net` (cliente);
//! - `sync/` — interpolação, bonecos remotos, entidades, feitiços e relógio do mundo;
//! - `hud/` — modelo puro da interface na tela (chat, avisos, painéis, teclas);
//! - `diagnostics` — relatório de verificação (`verificacao.toml`) e calibração;
//! - `game/` — trait [`game::GameBridge`] e sua implementação na engine (`ue_bridge`);
//! - `ue/` — acesso cru à Unreal Engine (memória, chamadas, hooks). Só Windows;
//! - `scan.rs` — busca de assinaturas (pura, testada em qualquer plataforma).
//!
//! Tudo fora de `ue/` e `game::ue_bridge` é livre de `unsafe` e de Windows, com testes
//! unitários que rodam em qualquer plataforma.

pub mod diagnostics;
pub mod game;
pub mod handoff;
pub mod hud;
pub mod logging;
pub mod runtime;
pub mod scan;
pub mod sync;
#[cfg(windows)]
pub mod ue;

/// Diretórios locais do ARCANTIA (`%LOCALAPPDATA%\arcantia\data\...` no Windows).
pub fn data_dir() -> Option<std::path::PathBuf> {
    directories::ProjectDirs::from("", "", "arcantia").map(|d| d.data_local_dir().to_path_buf())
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
                .name("arcantia-runtime".into())
                .spawn(crate::runtime::run_guarded);
        }
        TRUE
    }
}
