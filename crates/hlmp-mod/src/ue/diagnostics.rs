//! Autoteste no jogo real (#1, #2): coleta os dados do [`VerificationReport`].
//!
//! - assinaturas: quantas vezes cada padrão casa no executável (o ideal é exatamente 1) e o
//!   RVA resolvido;
//! - ProcessEvent: a entrada `vtable[índice]` de objetos de classes diferentes deve ser a
//!   mesma função (UObject::ProcessEvent quase nunca é sobrescrito) e o detour precisa ser
//!   chamado;
//! - game thread: ida e volta de uma tarefa pela fila de `run_on_game_thread`;
//! - funções do jogo usadas pelo mod existem no GObjects;
//! - com o personagem no mundo: `K2_GetActorLocation` (ProcessEvent) bate com a posição lida
//!   da memória.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use hlmp_sdk::FunctionRef;
use hlmp_sdk::types::FVector;

use super::memory::{read, read_checked};
use super::signatures::{GNAMES, GOBJECTS};
use super::{Engine, ObjectPtr, hooks};
use crate::diagnostics::{
    SelfTest, SignatureCheck, VerificationReport, VtableCheck, game_build_id,
};
use crate::scan::{Pattern, rip_target};

/// Quantos objetos de classes distintas amostrar na conferência da vtable.
const VTABLE_SAMPLES: usize = 16;

/// Executa o autoteste. Bloqueia por alguns segundos (espera chamadas do detour e a game
/// thread): chame fora da game thread.
pub fn verify(
    engine: &Arc<Engine>,
    local_actor: Option<ObjectPtr>,
    functions: &[&FunctionRef],
) -> VerificationReport {
    let image = engine.image;
    let game_build = game_build_id(
        image.time_date_stamp().unwrap_or(0),
        u32::try_from(image.size).unwrap_or(u32::MAX),
    );

    // SAFETY: a imagem do executável fica mapeada durante toda a vida do processo.
    let bytes = unsafe { image.bytes() };
    let signatures = GOBJECTS
        .iter()
        .chain(GNAMES)
        .map(|sig| {
            let positions = Pattern::parse(sig.pattern)
                .map(|p| p.find_all(bytes, 8))
                .unwrap_or_default();
            let rva = positions.first().and_then(|pos| {
                let instr = image.base + pos + sig.instruction_offset;
                let disp: i32 = read_checked(instr + sig.displacement_offset)?;
                let target = rip_target(instr, sig.instruction_len, disp);
                Some(target.wrapping_sub(image.base) as u64)
            });
            SignatureCheck {
                name: sig.name.to_owned(),
                pattern: sig.pattern.to_owned(),
                matches: positions.len(),
                rva,
                verified_on: sig.verified_on.map(str::to_owned),
            }
        })
        .collect();

    let object_count = engine.objects.len();
    // SAFETY: leituras do GObjects protegidas pelos limites de `get`.
    let first_object = unsafe { engine.objects.get(0).and_then(|o| engine.name_of(o)) };

    let process_event = vtable_check(engine);

    let calls_before = hooks::call_count();
    let game_thread_ms = roundtrip(Duration::from_secs(5));
    std::thread::sleep(Duration::from_secs(1));
    let detour_calls = hooks::call_count().saturating_sub(calls_before);

    let mut tests = Vec::new();
    let missing: Vec<&str> = functions
        .iter()
        .filter(|f| engine.find_function(f).is_none())
        .map(|f| f.full_name)
        .collect();
    tests.push(SelfTest {
        name: "funções do jogo".into(),
        ok: missing.is_empty(),
        detail: if missing.is_empty() {
            format!("{} funções encontradas", functions.len())
        } else {
            format!("faltando: {}", missing.join(", "))
        },
    });
    match local_actor {
        Some(actor) => tests.push(location_test(engine, actor)),
        None => tests.push(SelfTest {
            name: "K2_GetActorLocation".into(),
            ok: true,
            detail: "pulado: personagem local ainda não está no mundo".into(),
        }),
    }

    VerificationReport {
        mod_version: env!("CARGO_PKG_VERSION").into(),
        game_build,
        address_source: engine.address_source.into(),
        signatures,
        object_count,
        first_object,
        process_event,
        detour_calls,
        game_thread_ms,
        tests,
        problems: Vec::new(),
        suggested_verified_on: None,
    }
    .finish()
}

/// Compara `vtable[índice]` entre objetos de classes diferentes.
fn vtable_check(engine: &Engine) -> VtableCheck {
    let index = engine.process_event_index;
    let total = engine.objects.len();
    let mut seen = HashSet::new();
    let (mut sampled, mut agreeing) = (0, 0);
    let step = (total / 4096).max(1);
    let mut i = 0;
    while i < total && sampled < VTABLE_SAMPLES {
        // SAFETY: índice dentro de `len`; leituras de cabeçalho/vtable conferidas.
        let entry = unsafe {
            engine.objects.get(i).and_then(|obj| {
                let class = engine.header(obj)?.class_private as usize;
                if !seen.insert(class) {
                    return None;
                }
                let vtable: usize = read(obj)?;
                read_checked::<usize>(vtable + index * 8)
            })
        };
        if let Some(entry) = entry {
            sampled += 1;
            if entry == engine.process_event {
                agreeing += 1;
            }
        }
        i += step;
    }
    VtableCheck {
        index,
        rva: Some(engine.process_event.wrapping_sub(engine.image.base) as u64),
        in_image: engine.image.contains(engine.process_event),
        sampled,
        agreeing,
    }
}

/// Tempo de ida e volta de uma tarefa vazia na game thread.
fn roundtrip(timeout: Duration) -> Option<u64> {
    if !hooks::is_installed() {
        return None;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let start = Instant::now();
    hooks::run_on_game_thread(move || {
        let _ = tx.send(());
    });
    rx.recv_timeout(timeout).ok()?;
    Some(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
}

/// `K2_GetActorLocation` (ProcessEvent na game thread) × posição lida da memória.
fn location_test(engine: &Arc<Engine>, actor: ObjectPtr) -> SelfTest {
    use hlmp_sdk::engine::{actor as actor_mod, scene_component};

    let name = "K2_GetActorLocation".to_owned();
    let memory =
        read_checked::<usize>(actor + actor_mod::offsets::ROOT_COMPONENT).and_then(|root| {
            read_checked::<FVector>(root + scene_component::offsets::RELATIVE_LOCATION)
        });
    let engine2 = Arc::clone(engine);
    let (tx, rx) = mpsc::sync_channel(1);
    hooks::run_on_game_thread(move || {
        let result = (|| -> anyhow::Result<FVector> {
            let mut frame = engine2.frame(&actor_mod::functions::K2_GET_ACTOR_LOCATION)?;
            // SAFETY: game thread; ator vivo (conferido por quem chamou há pouco).
            unsafe { engine2.invoke(actor, &mut frame) };
            frame.get::<FVector>("ReturnValue")
        })();
        let _ = tx.send(result);
    });
    let called = match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            return SelfTest {
                name,
                ok: false,
                detail: format!("{e:#}"),
            };
        }
        Err(_) => {
            return SelfTest {
                name,
                ok: false,
                detail: "a game thread não respondeu".into(),
            };
        }
    };
    let Some(mem) = memory else {
        return SelfTest {
            name,
            ok: false,
            detail: "RootComponent ilegível".into(),
        };
    };
    let d = ((called.x - mem.x).powi(2) + (called.y - mem.y).powi(2) + (called.z - mem.z).powi(2))
        .sqrt();
    SelfTest {
        name,
        ok: d < 100.0,
        detail: format!(
            "ProcessEvent ({:.0}, {:.0}, {:.0}) × memória ({:.0}, {:.0}, {:.0}), diferença {d:.1} cm",
            called.x, called.y, called.z, mem.x, mem.y, mem.z
        ),
    }
}
