//! Layouts centrais do Unreal Engine 4.27 (versão usada pelo Hogwarts Legacy).
//!
//! O dump de `sdk/headers` usa estes tipos (`FName`, `TArray`, `FString`...) sem defini-los.
//! Os valores abaixo são os **padrão do UE 4.27** e batem com os tamanhos do dump
//! (`UObject` 0x28, `UStruct` 0xB0, `UFunction` 0xE0, `UClass` 0x230, `FName` 0x08,
//! `TArray` 0x10). Ainda assim, **valide em runtime** antes de confiar (ver
//! `docs/mod-runtime.md`): o estúdio pode ter alterado a engine.

use core::ffi::c_void;

/// `FName`: índice no FNamePool + número (sufixo `_N`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct FName {
    pub comparison_index: u32,
    pub number: u32,
}

/// `TArray<T>`: ponteiro + quantidade + capacidade.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TArray<T> {
    pub data: *mut T,
    pub num: i32,
    pub max: i32,
}

/// `FString`: `TArray<TCHAR>` com TCHAR = UTF-16 no Windows, terminado em `\0`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FString(pub TArray<u16>);

/// Cabeçalho de todo `UObject` (0x28 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct UObjectBase {
    pub vtable: *const *const c_void,
    pub object_flags: i32,
    /// Índice deste objeto no GObjects.
    pub internal_index: i32,
    /// `UClass*` do objeto.
    pub class_private: *mut UObjectBase,
    pub name_private: FName,
    /// `UObject*` que contém este objeto (pacote, classe, ...).
    pub outer_private: *mut UObjectBase,
}

/// Item do array global de objetos (`FUObjectItem`, 0x18 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FUObjectItem {
    pub object: *mut UObjectBase,
    pub flags: i32,
    pub cluster_root_index: i32,
    pub serial_number: i32,
    pub _pad: i32,
}

/// `FChunkedFixedUObjectArray` (dentro de `FUObjectArray`, o "GObjects").
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FChunkedFixedUObjectArray {
    pub objects: *mut *mut FUObjectItem,
    pub pre_allocated_objects: *mut FUObjectItem,
    pub max_elements: i32,
    pub num_elements: i32,
    pub max_chunks: i32,
    pub num_chunks: i32,
}

/// Objetos por chunk no GObjects.
pub const NUM_ELEMENTS_PER_CHUNK: usize = 64 * 1024;

/// Offset de `ObjObjects` dentro de `FUObjectArray` (após `ObjFirstGCIndex`,
/// `ObjLastNonGCIndex`, `MaxObjectsNotConsideredByGC`, `OpenForDisregardForGC`).
pub const FUOBJECTARRAY_OBJOBJECTS_OFFSET: usize = 0x10;

/// FNamePool (UE ≥ 4.23).
pub mod name_pool {
    /// Offset do array `Blocks[]` dentro de `FNamePool` (após `FRWLock` + 2×u32).
    pub const BLOCKS_OFFSET: usize = 0x10;
    /// Bits do offset dentro de um bloco (`FNameBlockOffsetBits`).
    pub const BLOCK_OFFSET_BITS: u32 = 16;
    /// Tamanho do array `Blocks[]` (`FNameMaxBlocks`).
    pub const MAX_BLOCKS: usize = 1 << 13;
    /// Alinhamento de `FNameEntry` (multiplica o offset).
    pub const STRIDE: usize = 2;
    /// Tamanho do cabeçalho de `FNameEntry`.
    pub const ENTRY_HEADER_SIZE: usize = 2;

    /// Divide um `FNameEntryId` em (bloco, offset em bytes no bloco).
    pub const fn locate(entry_id: u32) -> (usize, usize) {
        let block = (entry_id >> BLOCK_OFFSET_BITS) as usize;
        let offset = (entry_id & ((1 << BLOCK_OFFSET_BITS) - 1)) as usize * STRIDE;
        (block, offset)
    }

    /// Decodifica o cabeçalho `FNameEntryHeader` (UE 4.27: `bIsWide:1, LowercaseProbeHash:5, Len:10`).
    /// Retorna `(is_wide, len_em_caracteres)`.
    pub const fn decode_header(header: u16) -> (bool, usize) {
        (header & 1 != 0, (header >> 6) as usize)
    }
}

/// Offsets da reflexão do UE 4.27 (permitem resolver offsets de propriedades em runtime,
/// o que sobrevive a patches do jogo melhor que offsets fixos do dump).
pub mod reflection {
    /// `UField::Next`.
    pub const UFIELD_NEXT: usize = 0x28;
    /// `UStruct::SuperStruct`.
    pub const USTRUCT_SUPER: usize = 0x40;
    /// `UStruct::Children` (UField*: funções).
    pub const USTRUCT_CHILDREN: usize = 0x48;
    /// `UStruct::ChildProperties` (FField*: propriedades, UE ≥ 4.25).
    pub const USTRUCT_CHILD_PROPERTIES: usize = 0x50;
    /// `UStruct::PropertiesSize`.
    pub const USTRUCT_PROPERTIES_SIZE: usize = 0x58;
    /// `UFunction::FunctionFlags`.
    pub const UFUNCTION_FLAGS: usize = 0xB0;
    /// `UFunction::Func` (ponteiro nativo).
    pub const UFUNCTION_FUNC: usize = 0xD8;
    /// `FField::Next`.
    pub const FFIELD_NEXT: usize = 0x20;
    /// `FField::NamePrivate`.
    pub const FFIELD_NAME: usize = 0x28;
    /// `FProperty::ElementSize`.
    pub const FPROPERTY_ELEMENT_SIZE: usize = 0x3C;
    /// `FProperty::Offset_Internal`.
    pub const FPROPERTY_OFFSET: usize = 0x4C;
}

/// Layout de contêineres UE 4.27 (`TMap`/`TSet`/`TSparseArray`) — só cálculos, sem memória.
pub mod containers {
    /// Tamanho de um `TMap`/`TSet`.
    pub const TMAP_SIZE: usize = 0x50;
    /// Offset de `TSparseArray::AllocationFlags` (logo após o `TArray Data`).
    pub const SPARSE_FLAGS_OFFSET: usize = 0x10;

    /// O índice `i` do `TSparseArray` está ocupado? (`words` = dados do `TBitArray`).
    pub fn sparse_is_allocated(words: &[u32], i: usize) -> bool {
        words.get(i / 32).is_some_and(|w| (w >> (i % 32)) & 1 == 1)
    }
}

const _: () = {
    assert!(core::mem::size_of::<FName>() == 0x08);
    assert!(core::mem::size_of::<TArray<u8>>() == 0x10);
    assert!(core::mem::size_of::<FString>() == 0x10);
    assert!(core::mem::size_of::<UObjectBase>() == 0x28);
    assert!(core::mem::size_of::<FUObjectItem>() == 0x18);
    assert!(core::mem::offset_of!(UObjectBase, class_private) == 0x10);
    assert!(core::mem::offset_of!(UObjectBase, name_private) == 0x18);
    assert!(core::mem::offset_of!(UObjectBase, outer_private) == 0x20);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_pool_locate() {
        assert_eq!(name_pool::locate(0x0002_0010), (2, 0x20));
    }

    #[test]
    fn sparse_bits() {
        let words = [0b1010u32, 1];
        assert!(!containers::sparse_is_allocated(&words, 0));
        assert!(containers::sparse_is_allocated(&words, 1));
        assert!(containers::sparse_is_allocated(&words, 3));
        assert!(containers::sparse_is_allocated(&words, 32));
        assert!(
            !containers::sparse_is_allocated(&words, 64),
            "fora do vetor"
        );
    }

    #[test]
    fn name_header() {
        // len 4, não-wide
        assert_eq!(name_pool::decode_header(4 << 6), (false, 4));
        assert_eq!(name_pool::decode_header((7 << 6) | 1), (true, 7));
    }
}
