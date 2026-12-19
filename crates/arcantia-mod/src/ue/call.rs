//! Chamadas de funções refletidas com parâmetros **resolvidos por nome em runtime**.
//!
//! Em vez de structs `repr(C)` com offsets fixos (que quebram em silêncio se o layout mudar),
//! [`CallFrame`] lê da própria `UFunction` o tamanho do bloco de parâmetros
//! (`UStruct::PropertiesSize`) e a lista de `FProperty` (`ChildProperties`: nome, offset,
//! tamanho). Escrever um parâmetro com nome ou tamanho errado vira **erro**, não corrupção.
//!
//! Também ficam aqui os construtores de tipos UE que passamos como parâmetro (`FString`,
//! `TArray`) e a leitura de `TMap<u8, FName>` devolvido pelo jogo.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use arcantia_sdk::FunctionRef;
use arcantia_sdk::ue::containers::TMAP_SIZE;
use arcantia_sdk::ue::{FName, reflection};

use super::memory::read_checked;
use super::{Engine, ObjectPtr};

/// Um parâmetro da função: offset e tamanho no bloco de parâmetros.
#[derive(Debug, Clone, Copy)]
struct Param {
    offset: usize,
    size: usize,
}

/// Bloco de parâmetros pronto para `ProcessEvent`. Clonar é barato (a tabela de parâmetros é
/// compartilhada); cada clone tem o próprio buffer zerado.
#[derive(Debug, Clone)]
pub struct CallFrame {
    pub function: ObjectPtr,
    name: &'static str,
    buf: Vec<u8>,
    /// Poucos por função: busca linear, sem diferenciar maiúsculas (como o `FName`).
    params: Arc<Vec<(String, Param)>>,
}

impl Engine {
    /// Monta o quadro de chamada de `function` lendo a reflexão do jogo (uma vez por função;
    /// depois vem do cache).
    pub fn frame(&self, function: &FunctionRef) -> Result<CallFrame> {
        if let Some(cached) = self
            .frames
            .lock()
            .ok()
            .and_then(|f| f.get(function.full_name).cloned())
            // Funções de Blueprint mudam de endereço quando o mapa é recarregado.
            && self.is_live(cached.function)
        {
            return Ok(cached);
        }
        let frame = self.build_frame(function)?;
        if let Ok(mut frames) = self.frames.lock() {
            frames.insert(function.full_name, frame.clone());
        }
        Ok(frame)
    }

    fn build_frame(&self, function: &FunctionRef) -> Result<CallFrame> {
        let func = self
            .find_function(function)
            .with_context(|| format!("{} não encontrada no GObjects", function.full_name))?;
        let size: i32 = read_checked(func + reflection::USTRUCT_PROPERTIES_SIZE)
            .context("PropertiesSize ilegível")?;
        let size = usize::try_from(size)
            .ok()
            .filter(|s| *s <= 4096)
            .with_context(|| {
                format!(
                    "tamanho de parâmetros implausível em {}: {size}",
                    function.name
                )
            })?;
        let mut params = Vec::new();
        let mut field: usize =
            read_checked(func + reflection::USTRUCT_CHILD_PROPERTIES).unwrap_or(0);
        let mut guard = 0;
        while field != 0 && guard < 64 {
            guard += 1;
            let name: FName = read_checked(field + reflection::FFIELD_NAME).context("FField")?;
            // SAFETY: `name` foi lido do FField; o pool de nomes foi validado em Engine::init.
            let name = unsafe { self.names.resolve(name) }.context("nome de parâmetro")?;
            let offset: i32 =
                read_checked(field + reflection::FPROPERTY_OFFSET).context("Offset")?;
            let elem: i32 =
                read_checked(field + reflection::FPROPERTY_ELEMENT_SIZE).context("ElementSize")?;
            let (offset, elem) = (usize::try_from(offset)?, usize::try_from(elem)?);
            if offset + elem > size {
                bail!("parâmetro {name} fora do bloco ({offset}+{elem} > {size})");
            }
            params.push((name, Param { offset, size: elem }));
            field = read_checked(field + reflection::FFIELD_NEXT).unwrap_or(0);
        }
        Ok(CallFrame {
            function: func,
            name: function.name,
            buf: vec![0u8; size.max(1)],
            params: Arc::new(params),
        })
    }

    /// Objeto padrão (CDO) de uma classe, para chamar funções estáticas
    /// (ex.: `"Phoenix.AvatarPresetsManager"`).
    pub fn default_object(&self, class_full: &str) -> Option<ObjectPtr> {
        let (package, class) = class_full.split_once('.')?;
        self.find_object(&format!("{class} {package}.Default__{class}"))
    }

    /// Primeira instância real de uma classe (ex.: o `PhoenixGameInstance`).
    pub fn first_instance(&self, class_full: &str) -> Option<ObjectPtr> {
        let class = self.find_class(class_full)?;
        self.instances_of(class).into_iter().next()
    }

    /// Executa a chamada.
    ///
    /// # Safety
    /// Somente na game thread; `obj` deve ser um `UObject` vivo compatível com a função, e
    /// todos os ponteiros escritos no quadro devem continuar válidos durante a chamada.
    pub unsafe fn invoke(&self, obj: ObjectPtr, frame: &mut CallFrame) {
        let function = frame.function;
        // SAFETY: o buffer tem exatamente `PropertiesSize` bytes (lido da própria UFunction).
        unsafe { self.process_event_raw(obj, function, frame.buf.as_mut_ptr()) }
    }

    /// `ProcessEvent` com um ponteiro de parâmetros cru.
    ///
    /// # Safety
    /// Ver [`Engine::invoke`].
    pub unsafe fn process_event_raw(&self, obj: ObjectPtr, function: ObjectPtr, params: *mut u8) {
        type ProcessEventFn = unsafe extern "C" fn(usize, usize, *mut core::ffi::c_void);
        // SAFETY: `process_event` foi validado em `init` como endereço dentro do executável.
        unsafe {
            let f: ProcessEventFn =
                core::mem::transmute(super::hooks::original_or(self.process_event));
            f(obj, function, params.cast());
        }
    }

    /// `FName` a partir de texto, via `KismetStringLibrary.Conv_StringToName`.
    ///
    /// # Safety
    /// Somente na game thread.
    pub unsafe fn make_name(&self, text: &str) -> Result<FName> {
        let cdo = self
            .default_object("Engine.KismetStringLibrary")
            .context("KismetStringLibrary não encontrada")?;
        let mut frame = self
            .frame(&arcantia_sdk::engine::kismet_string_library::functions::CONV_STRING_TO_NAME)?;
        let s = UeString::new(text);
        frame.set("inString", s.as_fstring())?;
        // SAFETY: game thread (contrato); `s` vive até o fim da chamada.
        unsafe { self.invoke(cdo, &mut frame) };
        frame.get::<FName>("ReturnValue")
    }
}

impl CallFrame {
    /// Offset de um parâmetro no bloco (para observadores que leem o bloco do jogo).
    pub fn offset_of(&self, name: &str) -> Result<usize> {
        Ok(self.param(name)?.offset)
    }

    /// Tamanho de um parâmetro no bloco.
    pub fn size_of(&self, name: &str) -> Result<usize> {
        Ok(self.param(name)?.size)
    }

    /// Zera o buffer para reutilizar o quadro em outra chamada.
    pub fn reset(&mut self) {
        self.buf.fill(0);
    }

    fn param(&self, name: &str) -> Result<Param> {
        self.params
            .iter()
            .find(|(param, _)| param.eq_ignore_ascii_case(name))
            .map(|(_, param)| *param)
            .with_context(|| format!("{} não tem o parâmetro {name}", self.name))
    }

    /// Escreve um parâmetro. O tamanho de `T` precisa ser exatamente o da propriedade.
    pub fn set<T: Copy>(&mut self, name: &str, value: T) -> Result<()> {
        let p = self.param(name)?;
        if core::mem::size_of::<T>() != p.size {
            bail!(
                "{}.{name}: tamanho {} no Rust, {} no jogo",
                self.name,
                core::mem::size_of::<T>(),
                p.size
            );
        }
        // SAFETY: offset + size cabem no buffer (verificado em `frame`); escrita sem
        // alinhamento porque o buffer é de bytes.
        unsafe {
            core::ptr::write_unaligned(self.buf.as_mut_ptr().add(p.offset).cast::<T>(), value);
        }
        Ok(())
    }

    /// Escreve um `bool` (1 byte no UE; bitfields de parâmetro não existem).
    pub fn set_bool(&mut self, name: &str, value: bool) -> Result<()> {
        self.set::<u8>(name, u8::from(value))
    }

    /// Lê um parâmetro/retorno. Para `bool`, use [`Self::get_bool`].
    pub fn get<T: Copy>(&self, name: &str) -> Result<T> {
        let p = self.param(name)?;
        if core::mem::size_of::<T>() != p.size {
            bail!("{}.{name}: tamanho incompatível", self.name);
        }
        // SAFETY: dentro do buffer; `T: Copy` sem invariantes de valor (só tipos POD aqui).
        Ok(unsafe { core::ptr::read_unaligned(self.buf.as_ptr().add(p.offset).cast::<T>()) })
    }

    pub fn get_bool(&self, name: &str) -> Result<bool> {
        Ok(self.get::<u8>(name)? != 0)
    }

    /// Bytes crus de um parâmetro (para repassar estruturas opacas, como um `TMap`).
    pub fn raw(&self, name: &str) -> Result<&[u8]> {
        let p = self.param(name)?;
        Ok(&self.buf[p.offset..p.offset + p.size])
    }

    pub fn set_raw(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        let p = self.param(name)?;
        if bytes.len() != p.size {
            bail!("{}.{name}: tamanho incompatível", self.name);
        }
        self.buf[p.offset..p.offset + p.size].copy_from_slice(bytes);
        Ok(())
    }
}

/// `TArray` como fica na memória (ponteiro, quantidade, capacidade).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RawArray {
    pub data: usize,
    pub num: i32,
    pub max: i32,
}

/// Texto UTF-16 terminado em zero, mantido vivo pelo Rust, para passar como `FString`.
/// O jogo **copia** parâmetros por valor; ele nunca libera esta memória.
#[derive(Debug)]
pub struct UeString(Vec<u16>);

impl UeString {
    pub fn new(text: &str) -> Self {
        Self(text.encode_utf16().chain(Some(0)).collect())
    }

    pub fn as_fstring(&self) -> RawArray {
        let n = i32::try_from(self.0.len()).unwrap_or(0);
        RawArray {
            data: self.0.as_ptr() as usize,
            num: n,
            max: n,
        }
    }
}

/// `TMap<u8 (enum), TSoftObjectPtr>` montado pelo Rust, só para leitura pelo jogo (UE 4.27).
///
/// Elemento do `TSparseArray`: par (chave em 0, valor em 8) + `HashNextId` + `HashIndex`.
/// Todos os elementos ficam numa única lista da tabela de espalhamento (tamanho 1), então tanto
/// percorrer quanto procurar por chave funcionam.
#[derive(Debug, Default)]
pub struct SoftPtrMap {
    data: Vec<[u64; Self::ELEMENT / 8]>,
}

impl SoftPtrMap {
    const VALUE: usize = 0x28;
    const ELEMENT: usize = 8 + Self::VALUE + 8;
    /// Cabe no trecho embutido do `TBitArray`.
    const MAX: usize = 32;

    pub fn push(&mut self, key: u8, value: &[u8]) -> Result<()> {
        if value.len() != Self::VALUE {
            bail!("TSoftObjectPtr com tamanho inesperado ({})", value.len());
        }
        if self.data.len() >= Self::MAX {
            bail!("visual com peças demais");
        }
        let previous = i32::try_from(self.data.len())? - 1;
        let mut bytes = [0u8; Self::ELEMENT];
        bytes[0] = key;
        bytes[8..8 + Self::VALUE].copy_from_slice(value);
        bytes[8 + Self::VALUE..12 + Self::VALUE].copy_from_slice(&previous.to_le_bytes());
        let mut element = [0u64; Self::ELEMENT / 8];
        for (word, chunk) in element.iter_mut().zip(bytes.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*chunk);
        }
        self.data.push(element);
        Ok(())
    }

    /// Os 0x50 bytes do `TMap`. Valem enquanto `self` não mudar.
    pub fn as_tmap(&self) -> [u8; TMAP_SIZE] {
        let mut map = [0u8; TMAP_SIZE];
        let count = self.data.len() as u32; // ≤ MAX
        let mut put = |at: usize, bytes: &[u8]| map[at..at + bytes.len()].copy_from_slice(bytes);
        if count > 0 {
            put(0x00, &(self.data.as_ptr() as u64).to_le_bytes());
        }
        put(0x08, &count.to_le_bytes());
        put(0x0c, &count.to_le_bytes());
        let used = ((1u64 << count) - 1) as u32;
        put(0x10, &used.to_le_bytes());
        put(0x28, &count.to_le_bytes()); // NumBits
        put(0x2c, &128u32.to_le_bytes()); // MaxBits
        put(0x30, &(-1i32).to_le_bytes()); // FirstFreeIndex
        put(0x38, &(count as i32 - 1).to_le_bytes()); // início da lista
        put(0x48, &1u32.to_le_bytes()); // HashSize
        map
    }
}

/// Lê um `TMap<u8 (enum), FName>` (layout UE 4.27) a partir dos 0x50 bytes do mapa.
///
/// Layout: `TSet { TSparseArray { TArray Data; TBitArray AllocationFlags; ... } ... }`.
/// Cada elemento: `TPair<u8, FName>` (12 bytes: chave em 0, valor em 4) + `HashNextId` +
/// `HashIndex` = 20 bytes. Só lemos (nunca liberamos) a memória do jogo.
pub fn read_u8_name_map(map: &[u8]) -> Result<Vec<(u8, FName)>> {
    use arcantia_sdk::ue::containers::{SPARSE_FLAGS_OFFSET, sparse_is_allocated};
    const ELEMENT_SIZE: usize = 20;

    let word = |off: usize| -> Result<[u8; 8]> {
        map.get(off..off + 8)
            .and_then(|b| b.try_into().ok())
            .context("TMap truncado")
    };
    let data = usize::from_le_bytes(word(0)?);
    let num = i32::from_le_bytes(word(8)?[..4].try_into()?);
    let num = usize::try_from(num)
        .ok()
        .filter(|n| *n <= 1024)
        .context("TMap com tamanho implausível")?;
    if num == 0 || data == 0 {
        return Ok(Vec::new());
    }
    // AllocationFlags: 4 u32 inline + ponteiro secundário (usado se não nulo).
    let flags = SPARSE_FLAGS_OFFSET;
    let inline: Vec<u32> = (0..4)
        .map(|i| {
            map.get(flags + i * 4..flags + i * 4 + 4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .unwrap_or(0)
        })
        .collect();
    let secondary = usize::from_le_bytes(word(flags + 16)?);
    let words: Vec<u32> = if secondary != 0 {
        (0..num.div_ceil(32))
            .map(|i| read_checked::<u32>(secondary + i * 4).unwrap_or(0))
            .collect()
    } else {
        inline
    };

    let mut out = Vec::new();
    for i in 0..num {
        if !sparse_is_allocated(&words, i) {
            continue;
        }
        let elem = data + i * ELEMENT_SIZE;
        let key: u8 = read_checked(elem).context("chave do TMap ilegível")?;
        let value: FName = read_checked(elem + 4).context("valor do TMap ilegível")?;
        out.push((key, value));
    }
    Ok(out)
}
