//! Hook de `UObject::ProcessEvent` e fila de tarefas da *game thread*.
//!
//! A engine **não** é thread-safe: spawnar atores, mover componentes e chamar funções
//! refletidas precisa acontecer na game thread. `ProcessEvent` é chamado constantemente
//! pela game thread, então o usamos como "relógio": a cada chamada, drenamos a fila de
//! tarefas agendadas por [`run_on_game_thread`].

use core::ffi::c_void;
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use anyhow::{Result, anyhow};

type Task = Box<dyn FnOnce() + Send>;
type ProcessEventFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static HAS_WORK: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<Task>> = Mutex::new(Vec::new());

thread_local! {
    /// Evita reentrância: tarefas podem chamar ProcessEvent, que chama o detour de novo.
    static DRAINING: Cell<bool> = const { Cell::new(false) };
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

/// Endereço do ProcessEvent original (trampolim) se o hook estiver ativo; senão `fallback`.
pub fn original_or(fallback: usize) -> usize {
    match ORIGINAL.load(Ordering::Acquire) {
        0 => fallback,
        original => original,
    }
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

unsafe extern "C" fn detour(this: *mut c_void, function: *mut c_void, params: *mut c_void) {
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
    let original = ORIGINAL.load(Ordering::Acquire);
    // SAFETY: `original` é o trampolim criado pelo MinHook para a função real.
    unsafe {
        let f: ProcessEventFn = core::mem::transmute(original);
        f(this, function, params);
    }
}
