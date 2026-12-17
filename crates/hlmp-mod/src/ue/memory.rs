//! Acesso de baixo nível à memória do próprio processo (Windows).
//!
//! Tudo aqui é `unsafe` por natureza: lemos estruturas da engine sem garantias do
//! compilador. Regras do módulo (ver `crates/hlmp-mod/CLAUDE.md`):
//! - valide ponteiros vindos do jogo com [`is_readable`] antes de seguir cadeias longas;
//! - nunca crie `&T`/`&mut T` para memória do jogo: use [`read`] (cópia) e [`write`];
//! - nunca use `bool`/`enum` Rust para ler bytes do jogo (valores inválidos = UB).

use core::ffi::c_void;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};

/// Imagem do executável principal carregada na memória.
#[derive(Debug, Clone, Copy)]
pub struct ModuleImage {
    pub base: usize,
    pub size: usize,
}

impl ModuleImage {
    /// Módulo principal do processo (`HogwartsLegacy.exe`).
    pub fn main() -> Option<Self> {
        // SAFETY: `null` pede o handle do executável principal; não há ponteiros nossos envolvidos.
        let base = unsafe { GetModuleHandleW(core::ptr::null()) } as usize;
        if base == 0 {
            return None;
        }
        // Cabeçalhos PE: e_lfanew em 0x3C; SizeOfImage em NT + 0x18 (OptionalHeader) + 0x38.
        // SAFETY: a imagem mapeada sempre começa com os cabeçalhos DOS/PE válidos.
        unsafe {
            let e_lfanew = read::<u32>(base + 0x3C)? as usize;
            let size = read::<u32>(base + e_lfanew + 0x18 + 0x38)? as usize;
            Some(Self { base, size })
        }
    }

    /// Bytes da imagem inteira (para varredura de assinaturas).
    ///
    /// # Safety
    /// A imagem precisa estar mapeada (sempre verdadeiro para o módulo principal).
    pub unsafe fn bytes(&self) -> &'static [u8] {
        // SAFETY: garantido pelo chamador; a imagem do exe vive até o fim do processo.
        unsafe { core::slice::from_raw_parts(self.base as *const u8, self.size) }
    }

    /// `TimeDateStamp` (data de compilação) do cabeçalho PE: identifica o build do jogo.
    pub fn time_date_stamp(&self) -> Option<u32> {
        // SAFETY: cabeçalhos DOS/PE do módulo principal, sempre mapeados.
        unsafe {
            let e_lfanew = read::<u32>(self.base + 0x3C)? as usize;
            // IMAGE_NT_HEADERS: Signature (4) + FileHeader.Machine (2) + NumberOfSections (2).
            read::<u32>(self.base + e_lfanew + 8)
        }
    }

    pub fn contains(&self, addr: usize) -> bool {
        (self.base..self.base + self.size).contains(&addr)
    }
}

/// `true` se `[addr, addr+len)` está em páginas comprometidas e legíveis.
pub fn is_readable(addr: usize, len: usize) -> bool {
    if addr == 0 {
        return false;
    }
    let mut cursor = addr;
    let end = addr.saturating_add(len);
    while cursor < end {
        let mut info = MEMORY_BASIC_INFORMATION {
            BaseAddress: core::ptr::null_mut(),
            AllocationBase: core::ptr::null_mut(),
            AllocationProtect: 0,
            PartitionId: 0,
            RegionSize: 0,
            State: 0,
            Protect: 0,
            Type: 0,
        };
        // SAFETY: VirtualQuery apenas consulta; `info` é um buffer local válido.
        let ok = unsafe {
            VirtualQuery(
                cursor as *const c_void,
                &mut info,
                core::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if ok == 0
            || info.State != MEM_COMMIT
            || info.Protect & (PAGE_NOACCESS | PAGE_GUARD) != 0
            || info.Protect == 0
        {
            return false;
        }
        cursor = info.BaseAddress as usize + info.RegionSize;
    }
    true
}

/// Lê um `T` (cópia) de `addr`. Retorna `None` para ponteiro nulo.
///
/// # Safety
/// `addr` deve apontar para memória legível contendo um `T` válido.
pub unsafe fn read<T: Copy>(addr: usize) -> Option<T> {
    if addr == 0 {
        return None;
    }
    // SAFETY: garantido pelo chamador; `read_unaligned` evita exigir alinhamento.
    Some(unsafe { core::ptr::read_unaligned(addr as *const T) })
}

/// Como [`read`], mas verifica antes se a memória é legível (mais lento: uma syscall).
pub fn read_checked<T: Copy>(addr: usize) -> Option<T> {
    if !is_readable(addr, core::mem::size_of::<T>()) {
        return None;
    }
    // SAFETY: acabamos de verificar que a região está comprometida e legível.
    unsafe { read(addr) }
}

/// Escreve `value` em `addr`.
///
/// # Safety
/// `addr` deve apontar para memória gravável de um `T`, e a escrita não pode violar
/// invariantes da engine (prefira chamar funções do jogo via ProcessEvent).
pub unsafe fn write<T: Copy>(addr: usize, value: T) {
    // SAFETY: garantido pelo chamador.
    unsafe { core::ptr::write_unaligned(addr as *mut T, value) }
}
