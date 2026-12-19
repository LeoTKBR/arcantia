//! Runtime da Unreal Engine dentro do processo do jogo (somente Windows).
//!
//! - [`memory`]: leitura/escrita de memória e imagem do executável;
//! - [`signatures`]: padrões de bytes para achar GObjects e FNamePool;
//! - [`hooks`]: hook de `UObject::ProcessEvent` e fila de tarefas da *game thread*;
//! - [`call`]: chamadas refletidas com parâmetros resolvidos por nome em runtime;
//! - [`overlay`]: HUD do ARCANTIA desenhado no canvas do `AHUD` do jogo;
//! - [`input`]: teclado (subclasse da janela do jogo) para o chat e atalhos;
//! - [`events`]: eventos do jogo capturados no ProcessEvent (feitiço lançado);
//! - [`diagnostics`]: autoteste de assinaturas, vtable e game thread;
//! - [`Engine`]: GObjects + FNamePool + busca de objetos por nome + chamada de funções.
//!
//! Layouts usados: `arcantia_sdk::ue` (núcleo UE 4.27) e `arcantia_sdk::<pacote>` (gerados).

pub mod call;
#[cfg(feature = "dev-console")]
pub mod console;
pub mod diagnostics;
#[cfg(feature = "dev-console")]
pub mod dump;
pub mod events;
pub mod hooks;
pub mod input;
pub mod memory;
pub mod overlay;
pub mod signatures;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use arcantia_sdk::FunctionRef;
use arcantia_sdk::ue::{
    FChunkedFixedUObjectArray, FName, FUOBJECTARRAY_OBJOBJECTS_OFFSET, FUObjectItem,
    NUM_ELEMENTS_PER_CHUNK, UObjectBase, name_pool, reflection,
};
use tracing::{debug, info, warn};

use self::memory::{ModuleImage, read, read_checked};
use self::signatures::Signature;
use crate::handoff::config::ModConfig;
use crate::scan::{Targets, find_vtable_index};

/// `RF_ClassDefaultObject`: objeto "Default__" (modelo da classe), nunca uma instância real.
pub const RF_CLASS_DEFAULT_OBJECT: i32 = 0x10;
/// `RF_ArchetypeObject`: modelo usado para criar outros objetos (inclui os de blueprint).
pub const RF_ARCHETYPE_OBJECT: i32 = 0x20;
/// `RF_NeedInitialization`: o construtor ainda não terminou (a vtable pode não ser a final).
pub const RF_NEED_INITIALIZATION: i32 = 0x200;
/// `EInternalObjectFlags::Unreachable` e `PendingKill` (UE 4.27), em `FUObjectItem::Flags`.
pub const INTERNAL_UNREACHABLE: i32 = 1 << 28;
pub const INTERNAL_PENDING_KILL: i32 = 1 << 29;

/// Quantas entradas da vtable de `UObject` procurar pelo `ProcessEvent`.
const VTABLE_SEARCH: usize = 0x60;

/// Ponteiro cru para um `UObject` do jogo.
pub type ObjectPtr = usize;

/// Lê com ou sem a conferência de páginas: a conferida é para endereços ainda não validados
/// (uma syscall por leitura); a direta, para varreduras depois da validação.
///
/// # Safety
/// Com `CHECKED = false`, ver [`read`].
unsafe fn fetch<T: Copy, const CHECKED: bool>(addr: usize) -> Option<T> {
    if CHECKED {
        read_checked(addr)
    } else {
        // SAFETY: repassado ao chamador.
        unsafe { read(addr) }
    }
}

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
        // SAFETY: repassado ao chamador.
        unsafe { self.entry_with::<false>(entry_id) }
    }

    /// Como [`Names::entry`], mas conferindo cada leitura: vale com o pool ainda não construído
    /// ou com um endereço errado.
    fn entry_checked(&self, entry_id: u32) -> Option<String> {
        // SAFETY: todas as leituras são conferidas.
        unsafe { self.entry_with::<true>(entry_id) }
    }

    /// # Safety
    /// Com `CHECKED = false`, ver [`Names::entry`].
    unsafe fn entry_with<const CHECKED: bool>(&self, entry_id: u32) -> Option<String> {
        let (block, offset) = name_pool::locate(entry_id);
        if block >= name_pool::MAX_BLOCKS {
            return None; // lixo lido de um objeto que está sendo destruído
        }
        // SAFETY: leitura dentro do array `Blocks[]` do pool; blocos inexistentes são nulos.
        unsafe {
            let block_ptr: usize =
                fetch::<_, CHECKED>(self.pool + name_pool::BLOCKS_OFFSET + block * 8)?;
            if block_ptr == 0 {
                return None;
            }
            let entry = block_ptr.checked_add(offset)?;
            let header: u16 = fetch::<_, CHECKED>(entry)?;
            let (wide, len) = name_pool::decode_header(header);
            if len == 0 || len > 1024 {
                return None;
            }
            let chars = entry + name_pool::ENTRY_HEADER_SIZE;
            if wide {
                let units: Vec<u16> = (0..len)
                    .filter_map(|i| fetch::<u16, CHECKED>(chars + i * 2))
                    .collect();
                Some(String::from_utf16_lossy(&units))
            } else {
                // Nomes "ANSI" do UE são Latin-1.
                Some(
                    (0..len)
                        .filter_map(|i| fetch::<u8, CHECKED>(chars + i))
                        .map(char::from)
                        .collect(),
                )
            }
        }
    }

    /// Percorre todas as entradas do pool até `visit` devolver `false`. Copia um bloco por vez:
    /// são milhões de nomes, então chame fora da game thread.
    pub fn for_each(&self, mut visit: impl FnMut(&str) -> bool) {
        const BLOCK: usize = name_pool::STRIDE << name_pool::BLOCK_OFFSET_BITS;
        let mut bytes = vec![0u8; BLOCK];
        for block in 0..name_pool::MAX_BLOCKS {
            let Some(base) =
                read_checked::<usize>(self.pool + name_pool::BLOCKS_OFFSET + block * 8)
                    .filter(|b| *b != 0)
            else {
                return;
            };
            if !memory::read_bytes(base, &mut bytes) {
                continue;
            }
            let mut at = 0usize;
            while let Some(&[low, high]) = bytes.get(at..at + name_pool::ENTRY_HEADER_SIZE) {
                let (wide, len) = name_pool::decode_header(u16::from_le_bytes([low, high]));
                let start = at + name_pool::ENTRY_HEADER_SIZE;
                let size = if wide { len * 2 } else { len };
                // Entrada vazia = resto do bloco não usado.
                let Some(text) = bytes.get(start..start + size).filter(|t| !t.is_empty()) else {
                    break;
                };
                // Caminhos de asset são sempre ASCII: o resto não interessa aqui.
                if !wide
                    && let Ok(text) = std::str::from_utf8(text)
                    && !visit(text)
                {
                    return;
                }
                at = (start + size).next_multiple_of(name_pool::STRIDE);
            }
        }
    }

    /// Caminho (`/Game/.../BP_X.BP_X_C`) da classe de blueprint `short` (`BP_X_C`), mesmo que ela
    /// ainda não esteja carregada: o registro de assets do jogo mantém o nome de todos.
    pub fn blueprint_path(&self, short: &str) -> Option<String> {
        let asset = short.strip_suffix("_C")?;
        let ending = format!("/{asset}.{asset}");
        let mut found = None;
        self.for_each(|name| {
            if name.starts_with("/Game/")
                && name.len() >= ending.len()
                && name
                    .get(name.len() - ending.len()..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(&ending))
            {
                found = Some(format!("{name}_C"));
            }
            found.is_none()
        });
        found
    }

    /// Como [`Names::resolve`], conferindo cada leitura: vale para um `FName` lido de memória
    /// nativa sem reflexão (layout que pode ter mudado com uma atualização do jogo).
    pub fn resolve_checked(&self, name: FName) -> Option<String> {
        let base = self.entry_checked(name.comparison_index)?;
        Some(if name.number > 0 {
            format!("{base}_{}", name.number - 1)
        } else {
            base
        })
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
        // SAFETY: repassado ao chamador.
        unsafe { self.item_with::<false>(index) }
    }

    /// # Safety
    /// Com `CHECKED = false`, ver [`Objects::item`].
    unsafe fn item_with<const CHECKED: bool>(&self, index: usize) -> Option<FUObjectItem> {
        let h = self.header()?;
        if index >= h.num_elements.max(0) as usize {
            return None;
        }
        // SAFETY: índice dentro de `num_elements`; chunks são alocados conforme o array cresce.
        unsafe {
            if h.objects.is_null() {
                return None;
            }
            let chunk: usize = fetch::<_, CHECKED>(
                (h.objects as usize).checked_add((index / NUM_ELEMENTS_PER_CHUNK) * 8)?,
            )?;
            if chunk == 0 {
                return None;
            }
            let offset = (index % NUM_ELEMENTS_PER_CHUNK) * core::mem::size_of::<FUObjectItem>();
            fetch::<_, CHECKED>(chunk.checked_add(offset)?)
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

    /// Primeiro objeto, conferindo cada leitura (antes de o endereço ser validado).
    fn first_checked(&self) -> Option<ObjectPtr> {
        // SAFETY: todas as leituras são conferidas.
        let item = unsafe { self.item_with::<true>(0)? };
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
    /// Índice do ProcessEvent na vtable: descoberto pela assinatura ou, sem ela, o do `mod.toml`.
    pub process_event_index: usize,
    /// Override de `AActor` para o ProcessEvent (`Some(None)` = não há). Vazio enquanto o CDO
    /// de `AActor` não existe.
    actor_process_event: OnceLock<Option<usize>>,
    cache: Mutex<HashMap<String, ObjectPtr>>,
    /// Quadros de chamada já montados (a reflexão é lida uma vez por função).
    frames: Mutex<HashMap<&'static str, call::CallFrame>>,
}

impl Engine {
    /// Localiza GObjects/FNamePool/ProcessEvent e valida que fazem sentido.
    ///
    /// Pode falhar enquanto o jogo ainda está carregando (GObjects vazio, pool de nomes não
    /// construído): o chamador deve tentar de novo. É seguro chamar logo que o processo nasce:
    /// até a validação passar, toda leitura confere a página antes. As varreduras de
    /// assinatura ficam em cache entre as tentativas.
    pub fn init(config: &ModConfig) -> Result<Self> {
        let image = ModuleImage::main().context("módulo principal não encontrado")?;
        // `gobjects_rva` aponta para o início de `GUObjectArray` (valor exibido pelo UE4SS);
        // a assinatura já resolve direto para `ObjObjects`. Ambos terminam em `ObjObjects`.
        let gobjects = locate(
            &image,
            signatures::GOBJECTS,
            config
                .gobjects_rva
                .map(|rva| rva.saturating_add(FUOBJECTARRAY_OBJOBJECTS_OFFSET as u64)),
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
            actor_process_event: OnceLock::new(),
            cache: Mutex::new(HashMap::new()),
            frames: Mutex::new(HashMap::new()),
        };
        let first = engine.validate()?;
        (engine.process_event_index, engine.process_event) =
            engine.find_process_event(first, config.process_event_vtable_index)?;

        match signatures::locate(&image, signatures::GAME_THREAD_ID) {
            // SAFETY: `locate` só devolve endereços dentro da imagem do executável, e o alvo é o
            // operando de 32 bits de um `cmp` do próprio jogo.
            Ok(rva) => unsafe { hooks::set_game_thread_id_address(image.base + rva) },
            Err(e) => warn!("GGameThreadId não localizado (usando a thread da janela): {e:#}"),
        }
        info!(
            gobjects = format_args!("0x{gobjects:x}"),
            gnames = format_args!("0x{gnames:x}"),
            process_event = format_args!("0x{:x}", engine.process_event),
            process_event_index = format_args!("0x{:x}", engine.process_event_index),
            objects = engine.objects.len(),
            "engine localizada"
        );
        Ok(engine)
    }

    /// Verificações de sanidade: o primeiro objeto do UE é sempre o pacote `/Script/CoreUObject`.
    /// Devolve esse objeto. Só leituras conferidas: os endereços ainda podem estar errados.
    fn validate(&self) -> Result<ObjectPtr> {
        let count = self.objects.len();
        if !(1_000..50_000_000).contains(&count) {
            bail!("GObjects com {count} objetos: jogo ainda carregando ou endereço errado");
        }
        let first = self.objects.first_checked().context("GObjects[0] vazio")?;
        let name = read_checked::<UObjectBase>(first)
            .and_then(|h| self.names.entry_checked(h.name_private.comparison_index));
        match name.as_deref() {
            Some("/Script/CoreUObject") => Ok(first),
            other => {
                bail!("validação falhou: GObjects[0] = {other:?}, esperado \"/Script/CoreUObject\"")
            }
        }
    }

    /// (índice na vtable, endereço) de `UObject::ProcessEvent`, a partir de um objeto cuja
    /// classe não o sobrescreve (`GObjects[0]`, um `UPackage`). O índice vem da assinatura da
    /// função; se ela não casar, vale `configured`.
    fn find_process_event(&self, obj: ObjectPtr, configured: usize) -> Result<(usize, usize)> {
        let vtable: usize = read_checked(obj).context("vtable ilegível")?;
        let entries: Vec<usize> = (0..VTABLE_SEARCH)
            .map_while(|i| read_checked::<usize>(vtable.checked_add(i * 8)?))
            .take_while(|entry| self.image.contains(*entry))
            .collect();
        let mut targets = Targets::default();
        for sig in signatures::PROCESS_EVENT {
            for rva in signatures::resolve(&self.image, sig)?.iter() {
                targets.add(self.image.base + rva);
            }
        }
        if let Some(index) = find_vtable_index(&entries, &targets, configured) {
            return Ok((index, entries[index]));
        }
        warn!(
            index = format_args!("0x{configured:x}"),
            "ProcessEvent não identificado pela assinatura: usando o índice configurado"
        );
        let entry = configured
            .checked_mul(8)
            .and_then(|offset| vtable.checked_add(offset))
            .and_then(read_checked::<usize>)
            .context("entrada da vtable ilegível")?;
        if !self.image.contains(entry) {
            bail!(
                "ProcessEvent (vtable[0x{configured:x}]) = 0x{entry:x} fora do executável; \
                 ajuste `process_event_vtable_index` em mod.toml"
            );
        }
        Ok((configured, entry))
    }

    /// Endereço de `AActor::ProcessEvent`, se `AActor` sobrescreve a função (lido do CDO
    /// `Engine.Default__Actor`). `None` também enquanto o CDO não existe; nesse caso, a busca
    /// no GObjects se repete a cada chamada.
    pub fn actor_process_event(&self) -> Option<usize> {
        if let Some(known) = self.actor_process_event.get() {
            return *known;
        }
        let cdo = self.default_object("Engine.Actor")?;
        let header = read_checked::<UObjectBase>(cdo)?;
        if header.object_flags & RF_NEED_INITIALIZATION != 0 {
            return None;
        }
        let entry = read_checked::<usize>(header.vtable as usize + self.process_event_index * 8)?;
        let found = (entry != self.process_event && self.image.contains(entry)).then_some(entry);
        info!(
            rva = ?found.map(|a| format!("0x{:x}", a - self.image.base)),
            "override de AActor para o ProcessEvent"
        );
        *self.actor_process_event.get_or_init(|| found)
    }

    /// Intercepta também o `AActor::ProcessEvent`, para os observadores verem as chamadas que
    /// ele descarta. Sem efeito se já feito, se o hook principal não está instalado ou se o CDO
    /// de `AActor` ainda não existe. Chame fora da game thread (busca no GObjects).
    pub fn ensure_actor_hook(&self) {
        if !hooks::is_installed() || hooks::is_actor_installed() {
            return;
        }
        let Some(address) = self.actor_process_event() else {
            debug!("AActor::ProcessEvent não localizado (ainda sem CDO ou sem override)");
            return;
        };
        // SAFETY: entrada do ProcessEvent na vtable de `AActor`, dentro do executável e
        // diferente de `UObject::ProcessEvent`.
        if let Err(e) = unsafe { hooks::install_actor(address) } {
            warn!("hook de AActor::ProcessEvent falhou: {e:#}");
        }
    }

    /// # Safety
    /// `obj` deve ser um `UObject` válido.
    pub unsafe fn header(&self, obj: ObjectPtr) -> Option<UObjectBase> {
        // Conferida mesmo com o contrato: as varreduras rodam fora da game thread, e a coleta de
        // lixo do jogo pode liberar o objeto a qualquer momento.
        read_checked(obj)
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

    /// Nome do mundo (mapa) de um ator do nível persistente: `RootLevel`, `Overland`...
    pub fn world_name(&self, actor: ObjectPtr) -> Option<String> {
        // SAFETY: `header` confere cada leitura; ator → ULevel → UWorld pela cadeia de outers.
        unsafe {
            let level = self.header(actor)?.outer_private as usize;
            let world = self.header(level)?.outer_private as usize;
            self.name_of(world)
        }
    }

    /// Procura um objeto pelo nome no formato do dump (com cache). Como na engine, maiúsculas
    /// não contam: o `FName` guarda a grafia de quem registrou o nome primeiro, e isso muda
    /// conforme a ordem de carregamento (`Font` aparece como `font`).
    pub fn find_object(&self, full_name: &str) -> Option<ObjectPtr> {
        // O ponteiro guardado pode ter morrido numa troca de mapa (classe de blueprint
        // descarregada): só vale se o objeto ainda existir com o mesmo nome.
        if let Some(&ptr) = self.cache.lock().ok()?.get(full_name)
            && self.is_live(ptr)
            // SAFETY: `is_live` confirmou que o objeto ainda está no GObjects.
            && unsafe { self.full_name(ptr) }.is_some_and(|n| n.eq_ignore_ascii_case(full_name))
        {
            return Some(ptr);
        }
        // O nome curto descarta quase todos os objetos sem montar o caminho completo.
        // Sem ponto é um pacote, cujo nome curto tem o caminho (`/Script/...`).
        let short = full_name.rsplit_once('.').map(|(_, short)| short);
        let found = (0..self.objects.len()).find_map(|i| {
            // SAFETY: índices dentro de `len`; objetos vêm do próprio GObjects.
            unsafe {
                let obj = self.objects.get(i)?;
                let name = self.name_of(obj)?;
                if short.is_some_and(|short| !name.eq_ignore_ascii_case(short)) {
                    return None;
                }
                self.full_name(obj)?
                    .eq_ignore_ascii_case(full_name)
                    .then_some(obj)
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

    /// `UClass*` pelo `Pacote.Nome` (ex.: `arcantia_sdk::phoenix::biped_player::FULL_NAME`).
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
                match read_checked::<usize>(current + reflection::USTRUCT_SUPER) {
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
            && unsafe { self.name_of(ptr) }.is_some_and(|n| n.eq_ignore_ascii_case(short))
        {
            return Some(ptr);
        }
        let found = (0..self.objects.len()).find_map(|i| {
            // SAFETY: índices dentro de `len`; objetos vêm do próprio GObjects.
            unsafe {
                let obj = self.objects.get(i)?;
                if !self.name_of(obj)?.eq_ignore_ascii_case(short) {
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

    /// Instâncias vivas cuja classe, ou uma ancestral dela, tem o nome curto `class_short`
    /// (`Biped_Player`, `BP_Student_C`). Ignora CDOs, arquétipos e objetos já destruídos. Varre
    /// o GObjects (caro): chame fora da game thread.
    pub fn find_objects_by_class_short(&self, class_short: &str) -> Vec<ObjectPtr> {
        self.find_objects_by_class_rule(|name| name.eq_ignore_ascii_case(class_short))
    }

    /// Como [`Self::find_objects_by_class_short`], numa só passada para várias classes: objetos
    /// cuja classe, ou uma ancestral, tem um nome curto aceito por `rule`.
    pub fn find_objects_by_class_rule(&self, rule: impl Fn(&str) -> bool) -> Vec<ObjectPtr> {
        // São poucas classes para centenas de milhares de objetos: resolve cada uma só uma vez.
        let mut verdicts: HashMap<ObjectPtr, bool> = HashMap::new();
        (0..self.objects.len())
            .filter_map(|i| {
                // SAFETY: objetos vêm do GObjects; flags lidas do item.
                unsafe {
                    let item = self.objects.item(i)?;
                    let obj = item.object as usize;
                    if obj == 0 || item.flags & (INTERNAL_PENDING_KILL | INTERNAL_UNREACHABLE) != 0
                    {
                        return None;
                    }
                    let header = self.header(obj)?;
                    if header.object_flags & (RF_CLASS_DEFAULT_OBJECT | RF_ARCHETYPE_OBJECT) != 0 {
                        return None;
                    }
                    let class = header.class_private as usize;
                    verdicts
                        .entry(class)
                        .or_insert_with(|| self.class_chain_any(class, &rule))
                        .then_some(obj)
                }
            })
            .collect()
    }

    /// Nomes curtos de `class` e das ancestrais, da mais específica à mais geral (`BP_Door_C`,
    /// `PadlockDoor`, `Door`, `Lockable`, `Actor`, `Object`). Só leituras conferidas.
    pub fn class_chain_names(&self, class: ObjectPtr) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = class;
        while current != 0 && out.len() < 64 {
            // SAFETY: `name_of` confere cada leitura; a cadeia vem de `SuperStruct`.
            match unsafe { self.name_of(current) } {
                Some(name) => out.push(name),
                None => break,
            }
            current = read_checked(current + reflection::USTRUCT_SUPER).unwrap_or(0);
        }
        out
    }

    /// `class` é `parent` ou deriva dele (cadeia de `SuperStruct`, leituras conferidas).
    pub fn class_is_child_of(&self, class: ObjectPtr, parent: ObjectPtr) -> bool {
        let mut current = class;
        for _ in 0..64 {
            if current == 0 {
                return false;
            }
            if current == parent {
                return true;
            }
            current = read_checked(current + reflection::USTRUCT_SUPER).unwrap_or(0);
        }
        false
    }

    /// `true` se `class` ou uma ancestral tem um nome curto aceito por `rule`.
    ///
    /// # Safety
    /// `class` deve ser nula ou uma `UClass` válida.
    unsafe fn class_chain_any(&self, class: ObjectPtr, rule: &dyn Fn(&str) -> bool) -> bool {
        let mut current = class;
        for _ in 0..64 {
            if current == 0 {
                return false;
            }
            // SAFETY: percorre `SuperStruct` da cadeia de UClass.
            unsafe {
                if self.name_of(current).is_some_and(|n| rule(&n)) {
                    return true;
                }
                current = read_checked(current + reflection::USTRUCT_SUPER).unwrap_or(0);
            }
        }
        false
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
    let rva = match override_rva {
        Some(rva) => usize::try_from(rva)
            .ok()
            .filter(|rva| *rva < image.size)
            .ok_or_else(|| anyhow!("RVA 0x{rva:x} fora do executável"))?,
        None => signatures::locate(image, sigs)?,
    };
    Ok(image.base + rva)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Engine falsa em memória: pool de nomes com um bloco e GObjects com um chunk.
    struct Fake {
        names: Vec<u8>,
        pool: Box<[usize; 3]>,
        items: Vec<FUObjectItem>,
        chunks: Box<[*mut FUObjectItem; 1]>,
        array: Box<FChunkedFixedUObjectArray>,
        objects: Vec<Vec<u64>>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                names: Vec::new(),
                pool: Box::new([0; 3]),
                items: Vec::new(),
                chunks: Box::new([core::ptr::null_mut()]),
                array: Box::new(FChunkedFixedUObjectArray {
                    objects: core::ptr::null_mut(),
                    pre_allocated_objects: core::ptr::null_mut(),
                    max_elements: 0,
                    num_elements: 0,
                    max_chunks: 0,
                    num_chunks: 0,
                }),
                objects: Vec::new(),
            }
        }

        fn name(&mut self, text: &str) -> u32 {
            let id = self.names.len() / name_pool::STRIDE;
            let header = u16::try_from(text.len() << 6).unwrap();
            self.names.extend(header.to_le_bytes());
            self.names.extend(text.as_bytes());
            self.names.resize(self.names.len().next_multiple_of(2), 0);
            u32::try_from(id).unwrap()
        }

        /// Cria um objeto e devolve o endereço. `super_struct` só importa para classes.
        fn object(
            &mut self,
            name: u32,
            class: usize,
            super_struct: usize,
            object_flags: i32,
            item_flags: i32,
        ) -> usize {
            let mut words = vec![0u64; 16];
            let ptr = words.as_mut_ptr() as usize;
            let header = UObjectBase {
                vtable: core::ptr::null(),
                object_flags,
                internal_index: i32::try_from(self.items.len()).unwrap(),
                class_private: class as *mut UObjectBase,
                name_private: FName {
                    comparison_index: name,
                    number: 0,
                },
                outer_private: core::ptr::null_mut(),
            };
            // SAFETY: `words` tem 0x80 bytes: cabem o cabeçalho e o `SuperStruct` (0x40).
            unsafe {
                memory::write(ptr, header);
                memory::write(ptr + reflection::USTRUCT_SUPER, super_struct);
            }
            self.objects.push(words);
            self.items.push(FUObjectItem {
                object: ptr as *mut UObjectBase,
                flags: item_flags,
                cluster_root_index: 0,
                serial_number: 0,
                _pad: 0,
            });
            ptr
        }

        /// Publica nomes e objetos nas estruturas globais.
        fn publish(&mut self) {
            self.pool[name_pool::BLOCKS_OFFSET / 8] = self.names.as_ptr() as usize;
            self.chunks[0] = self.items.as_mut_ptr();
            self.array.objects = self.chunks.as_mut_ptr();
            self.array.num_elements = i32::try_from(self.items.len()).unwrap();
        }

        fn engine(&self) -> Engine {
            Engine {
                image: ModuleImage { base: 0, size: 0 },
                names: Names {
                    pool: &raw const *self.pool as usize,
                },
                objects: Objects {
                    array: &raw const *self.array as usize,
                },
                process_event: 0,
                address_source: "teste",
                process_event_index: 0,
                actor_process_event: OnceLock::new(),
                cache: Mutex::new(HashMap::new()),
                frames: Mutex::new(HashMap::new()),
            }
        }
    }

    #[test]
    fn validation_tolerates_an_engine_still_loading() {
        let mut fake = Fake::new();
        let engine = fake.engine();
        assert!(engine.validate().is_err(), "GObjects vazio");

        // Contagem publicada antes dos chunks.
        fake.array.num_elements = 5_000;
        assert!(engine.validate().is_err(), "sem chunks");
        fake.array.objects = fake.chunks.as_mut_ptr();
        assert!(engine.validate().is_err(), "chunk nulo");

        let name = fake.name("/Script/CoreUObject");
        let first = fake.object(name, 0, 0, 0, 0);
        for _ in 0..1_000 {
            fake.object(name, 0, 0, 0, 0);
        }
        fake.publish();
        let block = std::mem::take(&mut fake.pool[name_pool::BLOCKS_OFFSET / 8]);
        assert!(engine.validate().is_err(), "pool de nomes não construído");
        fake.pool[name_pool::BLOCKS_OFFSET / 8] = 0x10;
        assert!(engine.validate().is_err(), "bloco de nomes ilegível");
        fake.pool[name_pool::BLOCKS_OFFSET / 8] = block;
        assert_eq!(engine.validate().unwrap(), first);
    }

    #[test]
    fn finds_live_instances_by_class_or_ancestor_name() {
        let mut fake = Fake::new();
        let [base, derived, other, thing] =
            ["Biped_Player", "BP_Biped_Player_C", "Other", "Thing"].map(|n| fake.name(n));
        let base = fake.object(base, 0, 0, 0, 0);
        let derived = fake.object(derived, 0, base, 0, 0);
        let other = fake.object(other, 0, 0, 0, 0);
        let a = fake.object(thing, base, 0, 0, 0);
        let b = fake.object(thing, derived, 0, 0, 0);
        fake.object(thing, other, 0, 0, 0);
        fake.object(thing, derived, 0, RF_CLASS_DEFAULT_OBJECT, 0);
        fake.object(thing, derived, 0, RF_ARCHETYPE_OBJECT, 0);
        fake.object(thing, derived, 0, 0, INTERNAL_PENDING_KILL);
        fake.publish();
        let engine = fake.engine();
        assert_eq!(engine.find_objects_by_class_short("Biped_Player"), [a, b]);
        assert_eq!(engine.find_objects_by_class_short("BP_Biped_Player_C"), [b]);
        assert!(engine.find_objects_by_class_short("Nada").is_empty());
    }
}
