//! Hook de `UObject::ProcessEvent`, fila de tarefas da *game thread* e observadores de funções.
//!
//! A engine **não** é thread-safe: spawnar atores, mover componentes e chamar funções
//! refletidas precisa acontecer na game thread. `ProcessEvent` é chamado constantemente
//! pela game thread, então o usamos como "relógio": a cada chamada, drenamos a fila de
//! tarefas agendadas por [`run_on_game_thread`].
//!
//! Observadores ([`watch`]): um `fn(this, params)` chamado quando o jogo executa uma
//! `UFunction` específica via ProcessEvent — antes (`Phase::Pre`, para ler parâmetros, ex.:
//! `SpellTool.OnCastSpell`) ou depois (`Phase::Post`, ex.: desenhar por cima do HUD depois de
//! `HUD.ReceiveDrawHUD`). A comparação é um `load` atômico por slot: barata o bastante para
//! rodar em toda chamada.

use core::ffi::c_void;
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use anyhow::{Result, anyhow, bail};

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
static HAS_WORK: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<Task>> = Mutex::new(Vec::new());
/// Chamadas do detour (diagnóstico: prova que o índice da vtable está certo).
static CALLS: AtomicU64 = AtomicU64::new(0);

const WATCH_SLOTS: usize = 4;

struct Watch {
    function: AtomicUsize,
    handler: AtomicUsize,
}

impl Watch {
    const fn new() -> Self {
        Self {
            function: AtomicUsize::new(0),
            handler: AtomicUsize::new(0),
        }
    }
}

static PRE: [Watch; WATCH_SLOTS] = [const { Watch::new() }; WATCH_SLOTS];
static POST: [Watch; WATCH_SLOTS] = [const { Watch::new() }; WATCH_SLOTS];

thread_local! {
    /// Evita reentrância: tarefas podem chamar ProcessEvent, que chama o detour de novo.
    static DRAINING: Cell<bool> = const { Cell::new(false) };
    /// Evita que um observador dispare outro observador (ou a si mesmo).
    static IN_HANDLER: Cell<bool> = const { Cell::new(false) };
}

/// Agenda `task` para rodar na game thread (na próxima chamada de ProcessEvent).
pub fn run_on_game_thread(task: impl FnOnce() + Send + 'static) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(Box::new(task));
        HAS_WORK.store(true, Ordering::Release);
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

/// Registra `handler` para a `UFunction*` `function`. Reaproveita o slot se a função já
/// estiver registrada nesta fase.
pub fn watch(function: usize, handler: Handler, phase: Phase) -> Result<()> {
    if function == 0 {
        bail!("função nula");
    }
    let slots = match phase {
        Phase::Pre => &PRE,
        Phase::Post => &POST,
    };
    // Grava o handler antes da função: o detour só chama quando os dois estão prontos.
    for slot in slots.iter() {
        if slot.function.load(Ordering::Acquire) == function {
            slot.handler.store(handler as usize, Ordering::Release);
            return Ok(());
        }
    }
    for slot in slots.iter() {
        if slot
            .handler
            .compare_exchange(0, handler as usize, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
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
    unsafe {
        let original =
            minhook::MinHook::create_hook(process_event as *mut c_void, detour as *mut c_void)
                .map_err(|s| anyhow!("MH_CreateHook: {s:?}"))?;
        ORIGINAL.store(original as usize, Ordering::Release);
        minhook::MinHook::enable_hook(process_event as *mut c_void)
            .map_err(|s| anyhow!("MH_EnableHook: {s:?}"))?;
    }
    Ok(())
}

/// Chama os observadores de `slots` para `function`.
fn dispatch(slots: &[Watch; WATCH_SLOTS], this: usize, function: usize, params: usize) {
    if function == 0 || IN_HANDLER.get() {
        return;
    }
    for slot in slots {
        if slot.function.load(Ordering::Acquire) != function {
            continue;
        }
        let raw = slot.handler.load(Ordering::Acquire);
        if raw == 0 {
            continue;
        }
        // SAFETY: `raw` só recebe valores de `handler as usize` em `watch`, com o tipo `Handler`.
        let handler: Handler = unsafe { core::mem::transmute::<usize, Handler>(raw) };
        IN_HANDLER.set(true);
        // Pânico aqui atravessaria a fronteira FFI (aborto do jogo).
        if std::panic::catch_unwind(|| handler(this, params)).is_err() {
            tracing::error!("observador de função entrou em pânico");
        }
        IN_HANDLER.set(false);
    }
}

unsafe extern "C" fn detour(this: *mut c_void, function: *mut c_void, params: *mut c_void) {
    CALLS.fetch_add(1, Ordering::Relaxed);
    if HAS_WORK.load(Ordering::Acquire) && !DRAINING.get() {
        DRAINING.set(true);
        let tasks = QUEUE
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default();
        HAS_WORK.store(false, Ordering::Release);
        for task in tasks {
            // Pânico aqui atravessaria a fronteira FFI (aborto do jogo): isolamos cada tarefa.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)).is_err() {
                tracing::error!("tarefa da game thread entrou em pânico");
            }
        }
        DRAINING.set(false);
    }
    let (this_u, function_u, params_u) = (this as usize, function as usize, params as usize);
    #[cfg(feature = "dev-console")]
    super::console::trace(this_u, function_u);
    dispatch(&PRE, this_u, function_u, params_u);
    let original = ORIGINAL.load(Ordering::Acquire);
    // SAFETY: `original` é o trampolim criado pelo MinHook para a função real.
    unsafe {
        let f: ProcessEventFn = core::mem::transmute(original);
        f(this, function, params);
    }
    dispatch(&POST, this_u, function_u, params_u);
}
