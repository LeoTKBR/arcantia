//! Acesso de baixo nível à memória do próprio processo (Windows).
//!
//! Tudo aqui é `unsafe` por natureza: lemos estruturas da engine sem garantias do
//! compilador. Regras do módulo (ver `crates/arcantia-mod/CLAUDE.md`):
//! - memória que o jogo pode liberar (objetos, atores) só é lida com [`read_checked`]: fora da
//!   game thread, uma troca de mapa libera o objeto entre qualquer verificação e a leitura;
//! - nunca crie `&T`/`&mut T` para memória do jogo: use [`read`] (cópia) e [`write`];
//! - nunca use `bool`/`enum` Rust para ler bytes do jogo (valores inválidos = UB).

use core::ffi::c_void;
use core::ops::Range;

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::scan;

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

    /// Cópia dos cabeçalhos DOS/PE e da tabela de seções (vazia se ilegíveis).
    fn headers(&self) -> Vec<u8> {
        const MAX_HEADERS: usize = 0x1_0000;
        let size = read_checked::<u32>(self.base + 0x3C)
            // OptionalHeader (NT + 0x18) + SizeOfHeaders (0x3C).
            .and_then(|e_lfanew| read_checked::<u32>(self.base + e_lfanew as usize + 0x18 + 0x3C))
            .map_or(0, |size| (size as usize).min(MAX_HEADERS));
        if size == 0 || !is_readable(self.base, size) {
            return Vec::new();
        }
        // SAFETY: páginas legíveis conferidas acima; os bytes são copiados na hora.
        unsafe { core::slice::from_raw_parts(self.base as *const u8, size) }.to_vec()
    }

    /// Trechos legíveis das seções de código (executáveis e não graváveis pelas flags do
    /// cabeçalho PE; ver [`scan::Section::is_code`]), para a varredura de assinaturas.
    ///
    /// Os trechos são fatias da imagem, que vive até o fim do processo. O código do jogo não
    /// muda de lugar nem é descarregado; hooks (nossos ou de outro mod) trocam poucos bytes.
    pub fn readable_code(&self) -> Vec<&'static [u8]> {
        let headers = self.headers();
        scan::parse_sections(&headers)
            .unwrap_or_default()
            .iter()
            .filter(|s| s.is_code() && s.rva < self.size)
            .flat_map(|s| {
                let start = self.base + s.rva;
                readable_ranges(start, start + s.size.min(self.size - s.rva))
            })
            .map(|r| {
                // SAFETY: `readable_ranges` acabou de conferir que as páginas estão
                // comprometidas e legíveis; são da imagem do exe, mapeada até o fim.
                unsafe { core::slice::from_raw_parts(r.start as *const u8, r.len()) }
            })
            .collect()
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

/// Região de páginas que contém `addr`: (fim da região, legível). `None` se a consulta falhar.
fn query(addr: usize) -> Option<(usize, bool)> {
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
            addr as *const c_void,
            &mut info,
            core::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if ok == 0 {
        return None;
    }
    // PAGE_EXECUTE puro executa, mas não garante leitura.
    let readable = info.State == MEM_COMMIT
        && info.Protect != 0
        && info.Protect & (PAGE_NOACCESS | PAGE_GUARD | PAGE_EXECUTE) == 0;
    Some((info.BaseAddress as usize + info.RegionSize, readable))
}

/// `true` se `[addr, addr+len)` está em páginas comprometidas e legíveis.
pub fn is_readable(addr: usize, len: usize) -> bool {
    if addr == 0 {
        return false;
    }
    let mut cursor = addr;
    let end = addr.saturating_add(len);
    while cursor < end {
        match query(cursor) {
            Some((next, true)) => cursor = next,
            _ => return false,
        }
    }
    true
}

/// Fim da região legível que contém `addr`.
#[cfg(feature = "dev-console")]
pub fn readable_until(addr: usize) -> Option<usize> {
    if addr == 0 {
        return None;
    }
    query(addr).and_then(|(next, readable)| readable.then_some(next))
}

/// Partes legíveis de `[start, end)`, juntando regiões vizinhas.
fn readable_ranges(start: usize, end: usize) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut cursor = start;
    while cursor < end {
        let Some((next, readable)) = query(cursor) else {
            break;
        };
        let next = next.min(end);
        if readable {
            match out.last_mut() {
                Some(last) if last.end == cursor => last.end = next,
                _ => out.push(cursor..next),
            }
        }
        cursor = next;
    }
    out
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

/// Como [`read`], mas nunca falha com violação de acesso: a cópia é feita pelo sistema, que
/// devolve erro se a página sumir no meio do caminho. Custa uma syscall.
pub fn read_checked<T: Copy>(addr: usize) -> Option<T> {
    if addr == 0 {
        return None;
    }
    let size = core::mem::size_of::<T>();
    let mut value = core::mem::MaybeUninit::<T>::uninit();
    let mut copied = 0usize;
    // SAFETY: o destino é um buffer local de `size` bytes; a origem é validada pelo sistema.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const c_void,
            value.as_mut_ptr().cast(),
            size,
            &mut copied,
        )
    };
    // SAFETY: o sistema confirmou a cópia de todos os bytes; `T: Copy` é dado simples do jogo
    // (as regras do módulo proíbem `bool`/`enum` aqui).
    (ok != 0 && copied == size).then(|| unsafe { value.assume_init() })
}

/// Copia `out.len()` bytes a partir de `addr`. `false` = algum trecho não é legível.
pub fn read_bytes(addr: usize, out: &mut [u8]) -> bool {
    let mut copied = 0usize;
    // SAFETY: o sistema confere a origem; o destino é a fatia inteira.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const _,
            out.as_mut_ptr().cast(),
            out.len(),
            &mut copied,
        )
    };
    ok != 0 && copied == out.len()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// O próprio executável de teste serve de imagem PE real.
    #[test]
    fn readable_code_covers_our_own_functions() {
        let image = ModuleImage::main().unwrap();
        let code = image.readable_code();
        let here = is_readable as fn(usize, usize) -> bool as usize;
        assert!(
            code.iter()
                .any(|c| c.as_ptr_range().contains(&(here as *const u8)))
        );
        let data = &raw const VERSION as usize;
        assert!(
            !code
                .iter()
                .any(|c| c.as_ptr_range().contains(&(data as *const u8)))
        );
    }

    static VERSION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

    #[test]
    fn checked_reads_reject_unmapped_memory() {
        assert_eq!(read_checked::<u32>(0), None);
        assert_eq!(read_checked::<u32>(0x10), None);
        assert_eq!(read_checked::<u64>(usize::MAX - 3), None);
        let value = 7u32;
        assert_eq!(read_checked::<u32>(&raw const value as usize), Some(7));
    }
}
