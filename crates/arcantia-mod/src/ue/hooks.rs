//! Hook de `UObject::ProcessEvent`, fila de tarefas da *game thread* e observadores de funções.
//!
//! A engine **não** é thread-safe: spawnar atores, mover componentes e chamar funções
//! refletidas precisa acontecer na game thread. `ProcessEvent` é chamado constantemente
//! pela game thread, então o usamos como "relógio": a cada chamada, drenamos a fila de
//! tarefas agendadas por [`run_on_game_thread`]. Outras threads (carregamento, animação)
//! também chamam `ProcessEvent`, por isso a thread é conferida antes ([`is_game_thread`]).
//!
//! Observadores ([`watch`]): um `fn(this, params)` chamado quando o jogo executa uma
//! `UFunction` específica via ProcessEvent — antes (`Phase::Pre`, para ler parâmetros, ex.:
//! `SpellTool.OnCastSpell`) ou depois (`Phase::Post`, ex.: desenhar por cima do HUD depois de
//! `HUD.ReceiveDrawHUD`). Quando um Blueprint sobrescreve o evento, o jogo passa a `UFunction`
//! **do Blueprint**: ela tem o mesmo nome e deriva (`SuperStruct`) da função observada, e
//! também conta.
//!
//! Atores usam o override `AActor::ProcessEvent`, que descarta a chamada enquanto o mundo não
//! inicializou e, fora isso, repassa para `UObject::ProcessEvent`. Com [`install_actor`], os
//! observadores também veem as chamadas descartadas; as repassadas disparam uma vez só.

use core::ffi::c_void;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use arcantia_sdk::ue::{UObjectBase, reflection};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use super::input;
use super::memory::{read, read_checked};

type Task = Box<dyn FnOnce() + Send>;
type ProcessEventFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

/// Observador: recebe o objeto (`this`) e o bloco de parâmetros. Roda na game thread, dentro
/// do ProcessEvent do jogo: precisa ser rápido e não pode bloquear.
pub type Handler = fn(this: usize, params: usize);

/// Quando o observador roda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Pre,
    Post,
}

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// Trampolim de `AActor::ProcessEvent` (0 = override não interceptado).
static ACTOR_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static HAS_WORK: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<Task>> = Mutex::new(Vec::new());
/// Chamadas do detour (diagnóstico: prova que o índice da vtable está certo).
static CALLS: AtomicU64 = AtomicU64::new(0);

/// Endereço de `GGameThreadId` (0 = não localizado).
static GAME_THREAD_ID: AtomicUsize = AtomicUsize::new(0);
/// Thread da janela do jogo: usada sem `GGameThreadId` e para conferi-lo (0 = sem janela ainda).
static WINDOW_THREAD: AtomicU32 = AtomicU32::new(0);
/// Última procura pela janela.
static WINDOW_SEARCH: Mutex<Option<Instant>> = Mutex::new(None);
const WINDOW_SEARCH_INTERVAL: Duration = Duration::from_secs(1);
/// Já avisou que nenhuma fonte identifica a game thread.
static WARNED_ANY_THREAD: AtomicBool = AtomicBool::new(false);

const WATCH_SLOTS: usize = 8;
/// Limite da cadeia de `SuperStruct` de uma `UFunction` (uma por nível de Blueprint).
const MAX_SUPER_DEPTH: usize = 32;

struct Watch {
    /// `UFunction*` observada. Gravada por último: 0 = slot ainda não pronto.
    function: AtomicUsize,
    /// `FName::ComparisonIndex` da função (o mesmo nos overrides em Blueprint).
    name: AtomicU32,
    handler: AtomicUsize,
}

impl Watch {
    const fn new() -> Self {
        Self {
            function: AtomicUsize::new(0),
            name: AtomicU32::new(0),
            handler: AtomicUsize::new(0),
        }
    }
}

static PRE: [Watch; WATCH_SLOTS] = [const { Watch::new() }; WATCH_SLOTS];
static POST: [Watch; WATCH_SLOTS] = [const { Watch::new() }; WATCH_SLOTS];

/// Uma chamada de ProcessEvent: objeto, função e parâmetros.
type Call = (usize, usize, usize);

thread_local! {
    /// Evita reentrância: tarefas podem chamar ProcessEvent, que chama o detour de novo.
    static DRAINING: Cell<bool> = const { Cell::new(false) };
    /// Evita que um observador dispare outro observador (ou a si mesmo).
    static IN_HANDLER: Cell<bool> = const { Cell::new(false) };
    /// Chamada que `AActor::ProcessEvent` está para repassar, já entregue aos observadores.
    static FORWARDING: Cell<Option<Call>> = const { Cell::new(None) };
}

/// Evento sem efeito por um tempo, e até quando (ms desde [`mute_clock`]; 0 = nenhum).
static MUTED: Watch = Watch::new();
static MUTED_UNTIL: AtomicU64 = AtomicU64::new(0);

fn mute_clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Descarta por `time` as chamadas do evento `function` (e dos overrides em Blueprint). Só serve
/// para eventos de interface, sem retorno.
pub fn mute(function: usize, time: Duration) {
    // SAFETY: leitura conferida do cabeçalho da UFunction, que o chamador tirou do GObjects.
    let Some(header) = super::memory::read_checked::<UObjectBase>(function) else {
        return;
    };
    MUTED
        .name
        .store(header.name_private.comparison_index, Ordering::Release);
    MUTED.function.store(function, Ordering::Release);
    let until = mute_clock() + time.as_millis() as u64;
    MUTED_UNTIL.store(until.max(1), Ordering::Release);
}

/// # Safety
/// `function` deve ser nula ou uma `UFunction` viva.
unsafe fn is_muted(function: usize) -> bool {
    let until = MUTED_UNTIL.load(Ordering::Acquire);
    if until == 0 || function == 0 {
        return false;
    }
    if mute_clock() > until {
        MUTED_UNTIL.store(0, Ordering::Release);
        return false;
    }
    // SAFETY: garantido pelo chamador.
    unsafe { is_watched(&MUTED, MUTED.function.load(Ordering::Acquire), function) }
}

/// Agenda `task` para rodar na game thread (na próxima chamada de ProcessEvent).
pub fn run_on_game_thread(task: impl FnOnce() + Send + 'static) {
    refresh_window_thread();
    if let Ok(mut q) = QUEUE.lock() {
        q.push(Box::new(task));
        HAS_WORK.store(true, Ordering::Release);
    }
}

/// Informa o endereço de `GGameThreadId`, achado por assinatura.
///
/// # Safety
/// `address` deve ser um `u32` global do executável (legível até o fim do processo).
pub unsafe fn set_game_thread_id_address(address: usize) {
    GAME_THREAD_ID.store(address, Ordering::Release);
}

/// `true` se a thread atual é a game thread: pelo `GGameThreadId` do jogo; sem ele, pela thread
/// dona da janela; sem nenhum dos dois, aceita qualquer thread (com um aviso).
fn is_game_thread() -> bool {
    // SAFETY: consulta sem efeitos colaterais.
    let current = unsafe { GetCurrentThreadId() };
    let address = GAME_THREAD_ID.load(Ordering::Acquire);
    if address != 0 {
        // Vale 0 até a engine inicializar; nenhuma thread tem id 0.
        // SAFETY: contrato de `set_game_thread_id_address`.
        return unsafe { read::<u32>(address) } == Some(current);
    }
    match WINDOW_THREAD.load(Ordering::Acquire) {
        0 => {
            if !WARNED_ANY_THREAD.swap(true, Ordering::Relaxed) {
                tracing::warn!(
                    thread = current,
                    "game thread não identificada (sem GGameThreadId e sem janela): aceitando a \
                     primeira thread que chamar ProcessEvent"
                );
            }
            true
        }
        window => window == current,
    }
}

/// Procura a janela do jogo (no máximo uma vez por segundo, até achar) e confere o
/// `GGameThreadId`: se ele não for a thread da janela, a assinatura casou com outra coisa e as
/// tarefas nunca rodariam.
fn refresh_window_thread() {
    if WINDOW_THREAD.load(Ordering::Acquire) != 0 {
        return;
    }
    let Ok(mut last) = WINDOW_SEARCH.try_lock() else {
        return;
    };
    if last.is_some_and(|t| t.elapsed() < WINDOW_SEARCH_INTERVAL) {
        return;
    }
    *last = Some(Instant::now());
    let Some(window) = input::game_window_thread() else {
        return;
    };
    WINDOW_THREAD.store(window, Ordering::Release);
    let address = GAME_THREAD_ID.load(Ordering::Acquire);
    if address != 0 {
        let id = read_checked::<u32>(address);
        if id != Some(window) {
            tracing::warn!(
                ?id,
                window,
                "GGameThreadId não é a thread da janela do jogo: usando a da janela"
            );
            GAME_THREAD_ID.store(0, Ordering::Release);
        }
    }
}

/// `true` se o hook está instalado (tarefas agendadas serão executadas).
pub fn is_installed() -> bool {
    ORIGINAL.load(Ordering::Acquire) != 0
}

/// Quantas vezes o detour foi chamado desde a instalação.
pub fn call_count() -> u64 {
    CALLS.load(Ordering::Relaxed)
}

/// Endereço do ProcessEvent original (trampolim) se o hook estiver ativo; senão `fallback`.
pub fn original_or(fallback: usize) -> usize {
    match ORIGINAL.load(Ordering::Acquire) {
        0 => fallback,
        original => original,
    }
}

/// Registra `handler` para a `UFunction*` `function` e seus overrides em Blueprint. Reaproveita
/// o slot se a função já estiver registrada nesta fase.
pub fn watch(function: usize, handler: Handler, phase: Phase) -> Result<()> {
    if function == 0 {
        bail!("função nula");
    }
    let name = read_checked::<UObjectBase>(function)
        .context("UFunction ilegível")?
        .name_private
        .comparison_index;
    let slots = match phase {
        Phase::Pre => &PRE,
        Phase::Post => &POST,
    };
    // Grava a função por último: o detour ignora o slot até ela aparecer.
    for slot in slots.iter() {
        if slot.function.load(Ordering::Acquire) == function {
            slot.handler.store(handler as usize, Ordering::Release);
            return Ok(());
        }
        // Função de Blueprint recarregada com o mapa: mesmo observador, endereço novo.
        if slot.handler.load(Ordering::Acquire) == handler as usize {
            slot.function.store(0, Ordering::Release);
            slot.name.store(name, Ordering::Release);
            slot.function.store(function, Ordering::Release);
            return Ok(());
        }
    }
    for slot in slots.iter() {
        if slot
            .handler
            .compare_exchange(0, handler as usize, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            slot.name.store(name, Ordering::Release);
            slot.function.store(function, Ordering::Release);
            return Ok(());
        }
    }
    Err(anyhow!("sem slots livres para observar funções"))
}

/// Instala o detour em `process_event`.
///
/// # Safety
/// `process_event` deve ser o endereço real de `UObject::ProcessEvent`.
pub unsafe fn install(process_event: usize) -> Result<()> {
    if is_installed() {
        return Ok(());
    }
    // SAFETY: endereço validado pelo chamador; o detour tem a mesma assinatura.
    unsafe { create_hook(process_event, detour, &ORIGINAL) }
}

/// `true` se o override `AActor::ProcessEvent` está interceptado.
pub fn is_actor_installed() -> bool {
    ACTOR_ORIGINAL.load(Ordering::Acquire) != 0
}

/// Intercepta também `AActor::ProcessEvent` (ver a documentação do módulo).
///
/// # Safety
/// `actor_process_event` deve ser o endereço real do override de `AActor`, diferente do
/// `UObject::ProcessEvent` passado a [`install`].
pub unsafe fn install_actor(actor_process_event: usize) -> Result<()> {
    if is_actor_installed() {
        return Ok(());
    }
    // SAFETY: endereço validado pelo chamador; o detour tem a mesma assinatura.
    unsafe { create_hook(actor_process_event, actor_detour, &ACTOR_ORIGINAL) }
}

/// Cria e ativa um hook, guardando o trampolim em `original` antes de ativar.
///
/// # Safety
/// `target` deve ser uma função do jogo com a assinatura [`ProcessEventFn`].
unsafe fn create_hook(target: usize, detour: ProcessEventFn, original: &AtomicUsize) -> Result<()> {
    // SAFETY: garantido pelo chamador; o trampolim é gravado antes de o detour poder rodar.
    unsafe {
        let trampoline =
            minhook::MinHook::create_hook(target as *mut c_void, detour as *mut c_void)
                .map_err(|s| anyhow!("MH_CreateHook: {s:?}"))?;
        original.store(trampoline as usize, Ordering::Release);
        minhook::MinHook::enable_hook(target as *mut c_void).map_err(|s| {
            original.store(0, Ordering::Release);
            anyhow!("MH_EnableHook: {s:?}")
        })
    }
}

/// `true` se `function` é a função observada em `slot` ou um override dela em Blueprint.
///
/// # Safety
/// `function` deve ser uma `UFunction` viva (a engine está para executá-la).
unsafe fn is_watched(slot: &Watch, watched: usize, function: usize) -> bool {
    if watched == function {
        return true;
    }
    // SAFETY: `function` e suas superfunções são mantidas vivas pela engine durante a chamada.
    unsafe {
        let name_at = function + core::mem::offset_of!(UObjectBase, name_private);
        if read::<u32>(name_at) != Some(slot.name.load(Ordering::Acquire)) {
            return false;
        }
        // Mesmo nome: confirma que deriva da observada (outra classe pode ter um evento igual).
        let mut current = function;
        for _ in 0..MAX_SUPER_DEPTH {
            match read::<usize>(current + reflection::USTRUCT_SUPER) {
                Some(next) if next == watched => return true,
                Some(next) if next != 0 => current = next,
                _ => return false,
            }
        }
    }
    false
}

/// Chama os observadores de `slots` para a chamada.
///
/// # Safety
/// `function` deve ser nula ou uma `UFunction` viva.
unsafe fn dispatch(slots: &[Watch; WATCH_SLOTS], (this, function, params): Call) {
    if function == 0 || IN_HANDLER.get() {
        return;
    }
    for slot in slots {
        let watched = slot.function.load(Ordering::Acquire);
        if watched == 0 {
            // Os slots são preenchidos em ordem e nunca liberados.
            break;
        }
        // SAFETY: garantido pelo chamador.
        if !unsafe { is_watched(slot, watched, function) } {
            continue;
        }
        let raw = slot.handler.load(Ordering::Acquire);
        // SAFETY: `raw` só recebe valores de `handler as usize` em `watch`, com o tipo `Handler`,
        // e é gravado antes de `function` (que já não é nula).
        let handler: Handler = unsafe { core::mem::transmute::<usize, Handler>(raw) };
        IN_HANDLER.set(true);
        // Pânico aqui atravessaria a fronteira FFI (aborto do jogo).
        if std::panic::catch_unwind(|| handler(this, params)).is_err() {
            tracing::error!("observador de função entrou em pânico");
        }
        IN_HANDLER.set(false);
    }
}

/// Executa as tarefas agendadas, se esta for a game thread.
fn drain_tasks() {
    if !HAS_WORK.load(Ordering::Acquire) || DRAINING.get() || !is_game_thread() {
        return;
    }
    DRAINING.set(true);
    let tasks = QUEUE
        .lock()
        .map(|mut q| {
            // Com a fila travada: uma tarefa agendada logo depois volta a ligar o aviso.
            HAS_WORK.store(false, Ordering::Release);
            std::mem::take(&mut *q)
        })
        .unwrap_or_default();
    for task in tasks {
        // Pânico aqui atravessaria a fronteira FFI (aborto do jogo): isolamos cada tarefa.
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)).is_err() {
            tracing::error!("tarefa da game thread entrou em pânico");
        }
    }
    DRAINING.set(false);
}

unsafe extern "C" fn detour(this: *mut c_void, function: *mut c_void, params: *mut c_void) {
    CALLS.fetch_add(1, Ordering::Relaxed);
    let call = (this as usize, function as usize, params as usize);
    // Lido antes das tarefas: elas podem passar por outros ProcessEvent.
    let forwarded = FORWARDING.get() == Some(call);
    if forwarded {
        // Consumido: se o script chamar a mesma função de novo, é outra chamada.
        FORWARDING.set(None);
    }
    #[cfg(feature = "dev-console")]
    super::console::trace(call.0, call.1);
    drain_tasks();
    // SAFETY: a engine garante que `function` está viva durante a chamada.
    if unsafe { is_muted(call.1) } {
        return;
    }
    // SAFETY: `original` é o trampolim criado pelo MinHook para a função real; a engine garante
    // que `function` está viva durante a chamada.
    unsafe {
        if !forwarded {
            dispatch(&PRE, call);
        }
        let f: ProcessEventFn = core::mem::transmute(ORIGINAL.load(Ordering::Acquire));
        f(this, function, params);
        if !forwarded {
            dispatch(&POST, call);
        }
    }
}

/// Detour de `AActor::ProcessEvent`: entrega a chamada aos observadores mesmo que o original a
/// descarte, e marca a chamada para o [`detour`] não entregá-la de novo se for repassada.
unsafe extern "C" fn actor_detour(this: *mut c_void, function: *mut c_void, params: *mut c_void) {
    let call = (this as usize, function as usize, params as usize);
    // SAFETY: como em `detour`.
    unsafe {
        dispatch(&PRE, call);
        let outer = FORWARDING.replace(Some(call));
        let f: ProcessEventFn = core::mem::transmute(ACTOR_ORIGINAL.load(Ordering::Acquire));
        f(this, function, params);
        // Se a chamada foi descartada, a marca não pode sobrar para uma chamada futura.
        FORWARDING.set(outer);
        dispatch(&POST, call);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `UFunction` falsa: só o nome e o `SuperStruct`.
    #[repr(align(8))]
    struct FakeFunction([u8; 0xE0]);

    impl FakeFunction {
        fn new(name: u32, super_function: usize) -> Box<Self> {
            let mut f = Box::new(Self([0; 0xE0]));
            let name_at = core::mem::offset_of!(UObjectBase, name_private);
            f.0[name_at..name_at + 4].copy_from_slice(&name.to_ne_bytes());
            let super_at = reflection::USTRUCT_SUPER;
            f.0[super_at..super_at + 8].copy_from_slice(&super_function.to_ne_bytes());
            f
        }

        fn ptr(&self) -> usize {
            &raw const *self as usize
        }
    }

    static PRE_CALLS: AtomicUsize = AtomicUsize::new(0);
    static POST_CALLS: AtomicUsize = AtomicUsize::new(0);
    static OBJECT_CALLS: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn fake_object(_: *mut c_void, _: *mut c_void, _: *mut c_void) {
        OBJECT_CALLS.fetch_add(1, Ordering::SeqCst);
    }

    /// Como o `AActor::ProcessEvent`: descarta (aqui, com `this` = 1) ou repassa.
    unsafe extern "C" fn fake_actor(this: *mut c_void, f: *mut c_void, params: *mut c_void) {
        if this as usize != 1 {
            // SAFETY: funções falsas do teste.
            unsafe { detour(this, f, params) };
        }
    }

    /// (pré, pós, chamadas do UObject::ProcessEvent) desde a última leitura.
    fn counts() -> (usize, usize, usize) {
        (
            PRE_CALLS.swap(0, Ordering::SeqCst),
            POST_CALLS.swap(0, Ordering::SeqCst),
            OBJECT_CALLS.swap(0, Ordering::SeqCst),
        )
    }

    /// Um teste só: o estado do hook é global ao processo.
    #[test]
    fn detours_dispatch_once_and_drain_only_on_the_game_thread() {
        ORIGINAL.store(fake_object as *const () as usize, Ordering::SeqCst);
        ACTOR_ORIGINAL.store(fake_actor as *const () as usize, Ordering::SeqCst);

        let native = FakeFunction::new(7, 0);
        let blueprint = FakeFunction::new(7, native.ptr());
        let grandchild = FakeFunction::new(7, blueprint.ptr());
        let homonym = FakeFunction::new(7, 0);
        let other_name = FakeFunction::new(8, native.ptr());
        watch(
            native.ptr(),
            |_, _| {
                PRE_CALLS.fetch_add(1, Ordering::SeqCst);
            },
            Phase::Pre,
        )
        .unwrap();
        watch(
            native.ptr(),
            |_, _| {
                POST_CALLS.fetch_add(1, Ordering::SeqCst);
                panic!("pânico do observador não pode vazar");
            },
            Phase::Post,
        )
        .unwrap();

        let call = |f: ProcessEventFn, this: usize, function: &FakeFunction| {
            // SAFETY: detours com trampolins e funções falsas do teste.
            unsafe { f(this as _, function.ptr() as _, core::ptr::null_mut()) };
            counts()
        };
        assert_eq!(call(detour, 2, &native), (1, 1, 1));
        assert_eq!(call(detour, 2, &blueprint), (1, 1, 1));
        assert_eq!(call(detour, 2, &grandchild), (1, 1, 1));
        assert_eq!(call(detour, 2, &homonym), (0, 0, 1));
        assert_eq!(call(detour, 2, &other_name), (0, 0, 1));
        assert_eq!(call(actor_detour, 2, &blueprint), (1, 1, 1), "repassada");
        assert_eq!(call(actor_detour, 1, &blueprint), (1, 1, 0), "descartada");
        assert_eq!(call(detour, 1, &blueprint), (1, 1, 1), "sem marca sobrando");

        // Fila: só a game thread drena.
        let game_thread_id = Box::leak(Box::new(0u32));
        let address = &raw mut *game_thread_id as usize;
        // SAFETY: memória do teste, nunca liberada.
        unsafe { set_game_thread_id_address(address) };
        static RAN: AtomicUsize = AtomicUsize::new(0);
        run_on_game_thread(|| panic!("pânico da tarefa não pode vazar"));
        run_on_game_thread(|| {
            RAN.fetch_add(1, Ordering::SeqCst);
        });
        call(detour, 2, &homonym);
        assert_eq!(
            RAN.load(Ordering::SeqCst),
            0,
            "engine ainda sem game thread"
        );
        // SAFETY: `address` é o `u32` do teste; a consulta da thread não tem efeitos.
        unsafe { super::super::memory::write(address, GetCurrentThreadId()) };
        let function = homonym.ptr();
        std::thread::spawn(move || {
            // SAFETY: como em `call`.
            unsafe { detour(2 as _, function as _, core::ptr::null_mut()) };
        })
        .join()
        .unwrap();
        assert_eq!(RAN.load(Ordering::SeqCst), 0, "outra thread não drena");
        call(detour, 2, &homonym);
        assert_eq!(RAN.load(Ordering::SeqCst), 1);

        GAME_THREAD_ID.store(0, Ordering::SeqCst);
        ORIGINAL.store(0, Ordering::SeqCst);
        ACTOR_ORIGINAL.store(0, Ordering::SeqCst);
    }
}
