//! Runtime da Unreal Engine dentro do processo do jogo (somente Windows).
//!
//! - [`memory`]: leitura/escrita de memória e imagem do executável;
//! - [`signatures`]: padrões de bytes para achar GObjects e FNamePool;
//! - [`hooks`]: hook de `UObject::ProcessEvent` e fila de tarefas da *game thread*;
//! - [`call`]: chamadas refletidas com parâmetros resolvidos por nome em runtime;
//! - [`overlay`]: HUD do HLMP desenhado no canvas do `AHUD` do jogo;
//! - [`input`]: teclado (subclasse da janela do jogo) para o chat e atalhos;
//! - [`events`]: eventos do jogo capturados no ProcessEvent (feitiço lançado);
//! - [`diagnostics`]: autoteste de assinaturas, vtable e game thread;
//! - [`Engine`]: GObjects + FNamePool + busca de objetos por nome + chamada de funções.
//!
//! Layouts usados: `hlmp_sdk::ue` (núcleo UE 4.27) e `hlmp_sdk::<pacote>` (gerados).

pub mod call;
#[cfg(feature = "dev-console")]
pub mod console;
#[cfg(feature = "dev-console")]
pub mod dump;
pub mod diagnostics;
pub mod events;
pub mod hooks;
pub mod input;
pub mod memory;
pub mod overlay;
pub mod signatures;

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use hlmp_sdk::FunctionRef;
use hlmp_sdk::ue::{
    FChunkedFixedUObjectArray, FName, FUObjectItem, NUM_ELEMENTS_PER_CHUNK, UObjectBase, name_pool,
    reflection,
};
use tracing::{debug, info};

use self::memory::{ModuleImage, read, read_checked};
use self::signatures::Signature;
use crate::handoff::config::ModConfig;
use crate::scan::{Pattern, rip_target};

/// `RF_ClassDefaultObject`: objeto "Default__" (modelo da classe), nunca uma instância real.
pub const RF_CLASS_DEFAULT_OBJECT: i32 = 0x10;
/// `EInternalObjectFlags::Unreachable` e `PendingKill` (UE 4.27), em `FUObjectItem::Flags`.
pub const INTERNAL_UNREACHABLE: i32 = 1 << 28;
pub const INTERNAL_PENDING_KILL: i32 = 1 << 29;

/// Ponteiro cru para um `UObject` do jogo.
pub type ObjectPtr = usize;

/// Leitor do FNamePool.
#[derive(Debug)]
pub struct Names {
    pool: usize,
}

impl Names {
    /// Texto de uma entrada do pool.
    ///
    /// # Safety
    /// `self.pool` precisa apontar para o FNamePool real (validado em [`Engine::init`]).
    pub unsafe fn entry(&self, entry_id: u32) -> Option<String> {
        let (block, offset) = name_pool::locate(entry_id);
        // SAFETY: leitura dentro do array `Blocks[]` do pool; blocos inexistentes são nulos.
        unsafe {
            let block_ptr: usize = read(self.pool + name_pool::BLOCKS_OFFSET + block * 8)?;
            let entry = block_ptr.checked_add(offset)?;
            let header: u16 = read(entry)?;
            let (wide, len) = name_pool::decode_header(header);
            if len == 0 || len > 1024 {
                return None;
            }
            let chars = entry + name_pool::ENTRY_HEADER_SIZE;
            if wide {
                let units: Vec<u16> = (0..len)
                    .filter_map(|i| read::<u16>(chars + i * 2))
                    .collect();
                Some(String::from_utf16_lossy(&units))
            } else {
                // Nomes "ANSI" do UE são Latin-1.
                Some(
                    (0..len)
                        .filter_map(|i| read::<u8>(chars + i))
                        .map(char::from)
                        .collect(),
                )
            }
        }
    }

    /// Texto completo de um `FName` (com sufixo `_N` quando `number > 0`).
    ///
    /// # Safety
    /// Ver [`Names::entry`].
    pub unsafe fn resolve(&self, name: FName) -> Option<String> {
        // SAFETY: repassado ao chamador.
        let base = unsafe { self.entry(name.comparison_index)? };
        Some(if name.number > 0 {
            format!("{base}_{}", name.number - 1)
        } else {
            base
        })
    }
}

/// Leitor do GObjects (`FChunkedFixedUObjectArray`).
#[derive(Debug)]
pub struct Objects {
    array: usize,
}

impl Objects {
    fn header(&self) -> Option<FChunkedFixedUObjectArray> {
        read_checked(self.array)
    }

    pub fn len(&self) -> usize {
        self.header()
            .map(|h| h.num_elements.max(0) as usize)
            .unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Item `index` do GObjects.
    ///
    /// # Safety
    /// `self.array` precisa apontar para o GObjects real (validado em [`Engine::init`]).
    pub unsafe fn item(&self, index: usize) -> Option<FUObjectItem> {
        let h = self.header()?;
        if index >= h.num_elements.max(0) as usize {
            return None;
        }
        // SAFETY: índice dentro de `num_elements`; chunks são alocados conforme o array cresce.
        unsafe {
            let chunk: usize = read(h.objects as usize + (index / NUM_ELEMENTS_PER_CHUNK) * 8)?;
            read(chunk + (index % NUM_ELEMENTS_PER_CHUNK) * core::mem::size_of::<FUObjectItem>())
        }
    }

    /// Objeto no índice `index` (ou `None` se o slot estiver vazio).
    ///
    /// # Safety
    /// Ver [`Objects::item`].
    pub unsafe fn get(&self, index: usize) -> Option<ObjectPtr> {
        // SAFETY: repassado ao chamador.
        let item = unsafe { self.item(index)? };
        (!item.object.is_null()).then_some(item.object as usize)
    }
}

/// Acesso à engine: nomes, objetos, reflexão e ProcessEvent.
#[derive(Debug)]
pub struct Engine {
    pub image: ModuleImage,
    pub names: Names,
    pub objects: Objects,
    /// Endereço de `UObject::ProcessEvent`.
    pub process_event: usize,
    /// De onde vieram os endereços: `assinatura` ou `mod.toml`.
    pub address_source: &'static str,
    /// Índice usado para o ProcessEvent na vtable.
    pub process_event_index: usize,
    cache: Mutex<HashMap<String, ObjectPtr>>,
    /// Quadros de chamada já montados (a reflexão é lida uma vez por função).
    frames: Mutex<HashMap<&'static str, call::CallFrame>>,
}

impl Engine {
    /// Localiza GObjects/FNamePool/ProcessEvent e valida que fazem sentido.
    ///
    /// Pode falhar enquanto o jogo ainda está carregando: o chamador deve tentar de novo.
    pub fn init(config: &ModConfig) -> Result<Self> {
        let image = ModuleImage::main().context("módulo principal não encontrado")?;
        // `gobjects_rva` aponta para o início de `GUObjectArray` (valor exibido pelo UE4SS);
        // a assinatura já resolve direto para `ObjObjects`. Ambos terminam em `ObjObjects`.
        let gobjects = locate(
            &image,
            signatures::GOBJECTS,
            config
                .gobjects_rva
                .map(|rva| rva + hlmp_sdk::ue::FUOBJECTARRAY_OBJOBJECTS_OFFSET as u64),
        )
        .context("GObjects não localizado (ajuste `gobjects_rva` em mod.toml)")?;
        let gnames = locate(&image, signatures::GNAMES, config.gnames_rva)
            .context("FNamePool não localizado (ajuste `gnames_rva` em mod.toml)")?;

        let address_source = if config.gobjects_rva.is_some() || config.gnames_rva.is_some() {
            "mod.toml"
        } else {
            "assinatura"
        };
        let mut engine = Self {
            image,
            names: Names { pool: gnames },
            objects: Objects { array: gobjects },
            process_event: 0,
            address_source,
            process_event_index: config.process_event_vtable_index,
            cache: Mutex::new(HashMap::new()),
            frames: Mutex::new(HashMap::new()),
        };
        engine.validate()?;

        // ProcessEvent: entrada da vtable de qualquer UObject (não é sobrescrito pelas classes).
        // SAFETY: objeto 0 validado acima; a vtable fica na imagem do executável.
        let process_event = unsafe {
            let obj = engine.objects.get(0).context("GObjects[0] vazio")?;
            let vtable: usize = read(obj).context("vtable nula")?;
            read_checked::<usize>(vtable + config.process_event_vtable_index * 8)
                .context("entrada da vtable ilegível")?
        };
        if !engine.image.contains(process_event) {
            bail!(
                "ProcessEvent (vtable[0x{:x}]) = 0x{process_event:x} fora do executável; \
                 ajuste `process_event_vtable_index` em mod.toml",
                config.process_event_vtable_index
            );
        }
        engine.process_event = process_event;
        info!(
            gobjects = format_args!("0x{gobjects:x}"),
            gnames = format_args!("0x{gnames:x}"),
            process_event = format_args!("0x{process_event:x}"),
            objects = engine.objects.len(),
            "engine localizada"
        );
        Ok(engine)
    }

    /// Verificações de sanidade: o primeiro objeto do UE é sempre o pacote `/Script/CoreUObject`.
    fn validate(&self) -> Result<()> {
        let count = self.objects.len();
        if !(1_000..50_000_000).contains(&count) {
            bail!("GObjects com {count} objetos: endereço provavelmente errado");
        }
        // SAFETY: leituras protegidas por `read_checked` dentro de `item`/`header`.
        let name = unsafe { self.objects.get(0).and_then(|o| self.name_of(o)) };
        match name.as_deref() {
            Some("/Script/CoreUObject") => Ok(()),
            other => {
                bail!("validação falhou: GObjects[0] = {other:?}, esperado \"/Script/CoreUObject\"")
            }
        }
    }

    /// # Safety
    /// `obj` deve ser um `UObject` válido.
    pub unsafe fn header(&self, obj: ObjectPtr) -> Option<UObjectBase> {
        // SAFETY: repassado ao chamador.
        unsafe { read(obj) }
    }

    /// # Safety
    /// `obj` deve ser um `UObject` válido.
    pub unsafe fn name_of(&self, obj: ObjectPtr) -> Option<String> {
        // SAFETY: repassado ao chamador.
        unsafe { self.names.resolve(self.header(obj)?.name_private) }
    }

    /// Nome no formato do dump: `Class Engine.Actor`, `Function Engine.Actor.K2_GetActorLocation`.
    /// Pacotes `/Script/Engine` e `/Game/.../BP_X` viram `Engine` e `BP_X`.
    ///
    /// # Safety
    /// `obj` deve ser um `UObject` válido.
    pub unsafe fn full_name(&self, obj: ObjectPtr) -> Option<String> {
        // SAFETY: percorremos `class_private`/`outer_private`, ponteiros mantidos pela engine.
        unsafe {
            let header = self.header(obj)?;
            let class_name = self.name_of(header.class_private as usize)?;
            let mut parts = vec![self.name_of(obj)?];
            let mut outer = header.outer_private as usize;
            while outer != 0 && parts.len() < 16 {
                parts.push(self.name_of(outer)?);
                outer = self.header(outer)?.outer_private as usize;
            }
            parts.reverse();
            if let Some(first) = parts.first_mut()
                && let Some(idx) = first.rfind('/')
            {
                *first = first[idx + 1..].to_owned();
            }
            Some(format!("{class_name} {}", parts.join(".")))
        }
    }

    /// Procura um objeto pelo nome no formato do dump (com cache).
    pub fn find_object(&self, full_name: &str) -> Option<ObjectPtr> {
        // O ponteiro guardado pode ter morrido numa troca de mapa (classe de blueprint
        // descarregada): só vale se o objeto ainda existir com o mesmo nome.
        if let Some(&ptr) = self.cache.lock().ok()?.get(full_name)
            && self.is_live(ptr)
            // SAFETY: `is_live` confirmou que o objeto ainda está no GObjects.
            && unsafe { self.full_name(ptr) }.as_deref() == Some(full_name)
        {
            return Some(ptr);
        }
        let found = (0..self.objects.len()).find_map(|i| {
            // SAFETY: índices dentro de `len`; objetos vêm do próprio GObjects.
            unsafe {
                let obj = self.objects.get(i)?;
                (self.full_name(obj)?.as_str() == full_name).then_some(obj)
            }
        })?;
        debug!(
            full_name,
            ptr = format_args!("0x{found:x}"),
            "objeto localizado"
        );
        self.cache.lock().ok()?.insert(full_name.to_owned(), found);
        Some(found)
    }

    /// `UClass*` pelo `Pacote.Nome` (ex.: `hlmp_sdk::phoenix::biped_player::FULL_NAME`).
    pub fn find_class(&self, full_name: &str) -> Option<ObjectPtr> {
        self.find_object(&format!("Class {full_name}"))
    }

    /// `UFunction*` de uma função gerada no SDK.
    pub fn find_function(&self, function: &FunctionRef) -> Option<ObjectPtr> {
        self.find_object(function.full_name)
    }

    /// `true` se a classe de `obj` é `class` ou deriva dela.
    ///
    /// # Safety
    /// `obj` e `class` devem ser `UObject`s válidos.
    pub unsafe fn is_a(&self, obj: ObjectPtr, class: ObjectPtr) -> bool {
        // SAFETY: percorre `SuperStruct` da cadeia de UClass.
        unsafe {
            let Some(mut current) = self.header(obj).map(|h| h.class_private as usize) else {
                return false;
            };
            for _ in 0..64 {
                if current == class {
                    return true;
                }
                match read::<usize>(current + reflection::USTRUCT_SUPER) {
                    Some(next) if next != 0 => current = next,
                    _ => return false,
                }
            }
            false
        }
    }

    /// `true` se `obj` ainda é um objeto vivo no GObjects (mesmo índice, sem `PendingKill` nem
    /// `Unreachable`). Usado antes de mexer em bonecos: o jogo pode destruí-los (troca de mapa).
    pub fn is_live(&self, obj: ObjectPtr) -> bool {
        let Some(header) = read_checked::<UObjectBase>(obj) else {
            return false;
        };
        let Ok(index) = usize::try_from(header.internal_index) else {
            return false;
        };
        // SAFETY: `item` valida o índice contra `num_elements` e lê o chunk do GObjects.
        let Some(item) = (unsafe { self.objects.item(index) }) else {
            return false;
        };
        item.object as usize == obj
            && item.flags & (INTERNAL_PENDING_KILL | INTERNAL_UNREACHABLE) == 0
    }

    /// Classe (`UClass*`) pelo nome curto, como o servidor usa em `EntityInfo.archetype`
    /// (`BP_Enemy_Character_C`, `NPC_Character`). Varre o GObjects (caro): chame fora da game
    /// thread e guarde o resultado (há cache).
    pub fn find_class_named(&self, short: &str) -> Option<ObjectPtr> {
        let key = format!("#class:{short}");
        if let Some(&ptr) = self.cache.lock().ok()?.get(&key)
            && self.is_live(ptr)
            // SAFETY: `is_live` confirmou que o objeto ainda está no GObjects.
            && unsafe { self.name_of(ptr) }.as_deref() == Some(short)
        {
            return Some(ptr);
        }
        let found = (0..self.objects.len()).find_map(|i| {
            // SAFETY: índices dentro de `len`; objetos vêm do próprio GObjects.
            unsafe {
                let obj = self.objects.get(i)?;
                if self.name_of(obj)? != short {
                    return None;
                }
                let class = self.header(obj)?.class_private as usize;
                let kind = self.name_of(class)?;
                kind.ends_with("Class").then_some(obj)
            }
        })?;
        debug!(
            short,
            ptr = format_args!("0x{found:x}"),
            "classe localizada"
        );
        self.cache.lock().ok()?.insert(key, found);
        Some(found)
    }

    /// Esquece um objeto do cache de buscas (nome completo ou curto de classe): usado quando
    /// o ponteiro guardado deixou de ser válido (classe de blueprint descarregada).
    pub fn evict_cached(&self, name: &str) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.remove(name);
            cache.remove(&format!("#class:{name}"));
        }
    }

    /// Instâncias reais (não CDO) de `class` e subclasses.
    pub fn instances_of(&self, class: ObjectPtr) -> Vec<ObjectPtr> {
        (0..self.objects.len())
            .filter_map(|i| {
                // SAFETY: objetos vêm do GObjects; flags lidas do item.
                unsafe {
                    let item = self.objects.item(i)?;
                    let obj = item.object as usize;
                    if obj == 0 {
                        return None;
                    }
                    let header = self.header(obj)?;
                    let is_cdo = header.object_flags & RF_CLASS_DEFAULT_OBJECT != 0;
                    (!is_cdo && self.is_a(obj, class)).then_some(obj)
                }
            })
            .collect()
    }

    /// Chama uma função refletida em `obj` com a struct de parâmetros `params`.
    ///
    /// # Safety
    /// - **Somente na game thread** (use [`hooks::run_on_game_thread`]);
    /// - `params` deve ter exatamente o layout da `UFunction` (parâmetros + retorno).
    pub unsafe fn process_event<P>(&self, obj: ObjectPtr, function: ObjectPtr, params: &mut P) {
        type ProcessEventFn = unsafe extern "C" fn(usize, usize, *mut core::ffi::c_void);
        // SAFETY: `process_event` foi validado em `init` como endereço dentro do executável.
        unsafe {
            let f: ProcessEventFn = core::mem::transmute(hooks::original_or(self.process_event));
            f(obj, function, (params as *mut P).cast());
        }
    }
}

/// Resolve um endereço global: RVA da configuração ou varredura de assinaturas.
fn locate(image: &ModuleImage, sigs: &[Signature], override_rva: Option<u64>) -> Result<usize> {
    if let Some(rva) = override_rva {
        return Ok(image.base + rva as usize);
    }
    // SAFETY: a imagem do executável está mapeada durante toda a vida do processo.
    let bytes = unsafe { image.bytes() };
    for sig in sigs {
        let pattern = Pattern::parse(sig.pattern)?;
        let Some(pos) = pattern.find(bytes) else {
            debug!(signature = sig.name, "assinatura não encontrada");
            continue;
        };
        let instr = image.base + pos + sig.instruction_offset;
        // SAFETY: o deslocamento está dentro da imagem (o padrão casou ali).
        let disp: i32 = unsafe { read(instr + sig.displacement_offset) }.context("leitura")?;
        let target = rip_target(instr, sig.instruction_len, disp);
        info!(
            signature = sig.name,
            verified = sig.verified_on.unwrap_or("não"),
            rva = format_args!("0x{:x}", target - image.base),
            "assinatura encontrada"
        );
        return Ok(target);
    }
    bail!("nenhuma assinatura casou")
}
