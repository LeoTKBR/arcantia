//! Assinaturas (padrões de bytes) para localizar estruturas globais da engine.
//!
//! Cada estrutura tem uma lista, da mais confiável para a menos: vale a primeira cujas
//! ocorrências apontam todas para o **mesmo** alvo. `verified_on` diz em qual build do jogo
//! (`diagnostics::game_build_id`) o padrão foi conferido no executável; `None` = não
//! conferido. Se todas falharem depois de um patch, o usuário pode informar os RVAs em
//! `mod.toml`.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use anyhow::{Result, bail};
use arcantia_sdk::ue::FUOBJECTARRAY_OBJOBJECTS_OFFSET;
use tracing::{debug, info, warn};

use super::memory::ModuleImage;
use crate::scan::{Pattern, Targets, rip_target};

/// Build em que as assinaturas foram conferidas por análise estática do executável (UE 4.27.2).
const BUILD_6914BCFE: Option<&str> = Some("pe-6914bcfe-1bcc2000");

/// O que o endereço procurado é em relação ao padrão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// Operando RIP-relativo de uma instrução do padrão.
    RipRelative,
    /// O próprio início do padrão (o padrão é o prólogo da função).
    MatchStart,
}

/// Como transformar a posição encontrada no endereço desejado.
#[derive(Debug, Clone, Copy)]
pub struct Signature {
    /// `Estrutura/variante`.
    pub name: &'static str,
    pub pattern: &'static str,
    pub kind: TargetKind,
    /// Offset, a partir do início do padrão, da instrução com operando RIP-relativo.
    pub instruction_offset: usize,
    /// Offset do deslocamento `i32` dentro da instrução.
    pub displacement_offset: usize,
    /// Tamanho total da instrução.
    pub instruction_len: usize,
    /// Somado ao alvo da instrução (ex.: base do `GUObjectArray` → `ObjObjects`).
    pub target_addend: usize,
    /// Build do jogo em que foi verificada (`None` = não verificada).
    pub verified_on: Option<&'static str>,
}

impl Signature {
    /// Assinatura com operando RIP-relativo em `(instrução, deslocamento, tamanho)`.
    const fn rip(
        name: &'static str,
        pattern: &'static str,
        (instruction_offset, displacement_offset, instruction_len): (usize, usize, usize),
        verified_on: Option<&'static str>,
    ) -> Self {
        Self {
            name,
            pattern,
            kind: TargetKind::RipRelative,
            instruction_offset,
            displacement_offset,
            instruction_len,
            target_addend: 0,
            verified_on,
        }
    }
}

/// `GUObjectArray.ObjObjects` (`FChunkedFixedUObjectArray`). As três primeiras carregam
/// `ObjObjects.Objects`; a última, a base do `GUObjectArray` (daí o `target_addend`).
pub const GOBJECTS: &[Signature] = &[
    Signature::rip(
        "GObjects/mov-rax",
        "48 8B 05 ?? ?? ?? ?? 48 8B 0C C8 48 8D 04 D1",
        (0, 3, 7),
        BUILD_6914BCFE,
    ),
    Signature::rip(
        "GObjects/mov-rax-r8",
        "48 8B 05 ?? ?? ?? ?? 48 8B 0C C8 4C 8D 04 D1",
        (0, 3, 7),
        BUILD_6914BCFE,
    ),
    Signature::rip(
        "GObjects/chunk-index",
        "C1 F9 10 48 63 C9 48 8D 14 40 48 8B 05 ?? ?? ?? ?? 48 8B 0C C8",
        (10, 3, 7),
        BUILD_6914BCFE,
    ),
    Signature {
        target_addend: FUOBJECTARRAY_OBJOBJECTS_OFFSET,
        ..Signature::rip(
            "GObjects/array-base",
            "74 ?? 48 8D 0D ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 E8 ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01",
            (2, 3, 7),
            BUILD_6914BCFE,
        )
    },
];

/// `FNamePool`: `lea` do pool em volta da construção na primeira utilização.
pub const GNAMES: &[Signature] = &[
    Signature::rip(
        "FNamePool/lea-rcx",
        "48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 0F 10",
        (0, 3, 7),
        BUILD_6914BCFE,
    ),
    Signature::rip(
        "FNamePool/lea-r8",
        "74 09 4C 8D 05 ?? ?? ?? ?? EB 16 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B C0 C6 05 ?? ?? ?? ?? 01",
        (2, 3, 7),
        BUILD_6914BCFE,
    ),
    Signature::rip(
        "FNamePool/lea-rdx",
        "74 09 48 8D 15 ?? ?? ?? ?? EB 16 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B D0 C6 05 ?? ?? ?? ?? 01",
        (2, 3, 7),
        BUILD_6914BCFE,
    ),
];

/// Prólogo de `UObject::ProcessEvent`. Usado para descobrir o índice na vtable.
pub const PROCESS_EVENT: &[Signature] = &[Signature {
    kind: TargetKind::MatchStart,
    ..Signature::rip(
        "ProcessEvent/prologo",
        "40 55 56 57 41 54 41 55 41 56 41 57 48 81 EC ?? ?? ?? ?? 48 8D 6C 24 ?? 48 89 9D ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 33 C5 48 89 85 ?? ?? ?? ?? ?? ?? ?? 45 33",
        (0, 0, 0),
        BUILD_6914BCFE,
    )
}];

/// `GGameThreadId`: `IsInGameThread()` embutida (`GetCurrentThreadId() == GGameThreadId`).
pub const GAME_THREAD_ID: &[Signature] = &[Signature::rip(
    "GGameThreadId/cmp-eax",
    "FF 15 ?? ?? ?? ?? 3B 05 ?? ?? ?? ?? 0F 94 C0 84 C0 74",
    (6, 2, 6),
    None,
)];

/// Limite de ocorrências por padrão (os globais da engine aparecem em milhares de lugares).
const MAX_HITS: usize = 16 * 1024;

/// RVAs já resolvidos, por nome de assinatura. A varredura lê ~110 MB de código e
/// `Engine::init` é repetido a cada poucos segundos enquanto o jogo carrega.
static SCANS: Mutex<Option<HashMap<&'static str, Targets>>> = Mutex::new(None);

/// Alvos (RVAs) de uma assinatura no código do jogo. Varre só na primeira vez; depois disso o
/// resultado vem do cache, inclusive se nada casou. Guardar é mais que desempenho: depois do
/// hook, o prólogo do `ProcessEvent` já não é o original e não casaria mais.
pub fn resolve(image: &ModuleImage, sig: &Signature) -> Result<Targets> {
    let mut scans = SCANS.lock().unwrap_or_else(PoisonError::into_inner);
    let scans = scans.get_or_insert_default();
    if let Some(known) = scans.get(sig.name) {
        return Ok(known.clone());
    }
    let pattern = Pattern::parse(sig.pattern)?;
    let start = Instant::now();
    let mut targets = Targets::default();
    for code in image.readable_code() {
        for at in pattern.find_all(code, MAX_HITS) {
            if let Some(target) = target_of(sig, code, at).filter(|t| image.contains(*t)) {
                targets.add(target - image.base);
            }
        }
    }
    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (signature, hits, distinct) = (sig.name, targets.hits(), targets.distinct());
    match targets.unique() {
        Some(rva) => info!(
            signature,
            hits,
            elapsed_ms,
            verified = sig.verified_on.unwrap_or("não"),
            rva = format_args!("0x{rva:x}"),
            "assinatura encontrada"
        ),
        None if hits == 0 => debug!(signature, elapsed_ms, "assinatura não encontrada"),
        None => warn!(signature, hits, distinct, elapsed_ms, "assinatura ambígua"),
    }
    scans.insert(sig.name, targets.clone());
    Ok(targets)
}

/// Endereço apontado pela ocorrência de `sig` na posição `at` de `code`.
fn target_of(sig: &Signature, code: &[u8], at: usize) -> Option<usize> {
    let start = code.as_ptr() as usize + at;
    match sig.kind {
        TargetKind::MatchStart => Some(start),
        TargetKind::RipRelative => {
            let displacement = at + sig.instruction_offset + sig.displacement_offset;
            let bytes = code.get(displacement..displacement + 4)?;
            let displacement = i32::from_le_bytes(bytes.try_into().ok()?);
            let instruction = start + sig.instruction_offset;
            Some(
                rip_target(instruction, sig.instruction_len, displacement)
                    .wrapping_add(sig.target_addend),
            )
        }
    }
}

/// RVA de uma estrutura: a primeira assinatura com um único alvo; se todas forem ambíguas, o
/// alvo mais votado. Sem resultado, esquece as tentativas para varrer de novo na próxima
/// chamada (o código do jogo pode ainda não estar pronto logo que o processo nasce).
pub fn locate(image: &ModuleImage, sigs: &[Signature]) -> Result<usize> {
    let mut votes = Targets::default();
    for sig in sigs {
        let targets = resolve(image, sig)?;
        if let Some(rva) = targets.unique() {
            return Ok(rva);
        }
        votes.merge(&targets);
    }
    if let Some(rva) = votes.most_voted() {
        return Ok(rva);
    }
    if let Some(scans) = SCANS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
    {
        scans.retain(|name, _| !sigs.iter().any(|s| s.name == *name));
    }
    bail!("nenhuma assinatura casou com um alvo único")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O deslocamento precisa cair exatamente sobre quatro curingas do próprio padrão.
    #[test]
    fn displacements_point_at_wildcards() {
        for sig in [GOBJECTS, GNAMES, PROCESS_EVENT, GAME_THREAD_ID].concat() {
            Pattern::parse(sig.pattern).unwrap();
            if sig.kind == TargetKind::MatchStart {
                continue;
            }
            let tokens: Vec<&str> = sig.pattern.split_whitespace().collect();
            let at = sig.instruction_offset + sig.displacement_offset;
            assert_eq!(tokens[at..at + 4], ["??"; 4], "{}", sig.name);
            assert_ne!(tokens[at - 1], "??", "{}", sig.name);
            assert_eq!(sig.displacement_offset + 4, sig.instruction_len);
        }
    }

    #[test]
    fn resolves_targets_from_code_bytes() {
        // 74 xx | lea rcx,[rip+0x20] | mov byte [rip+..],1 | call | mov byte [rip+..],1
        let sig = GOBJECTS.last().unwrap();
        let mut code = vec![0x90u8; 4];
        code.extend([0x74, 0x09, 0x48, 0x8D, 0x0D, 0x20, 0, 0, 0]);
        code.extend([0xC6, 0x05, 1, 2, 3, 4, 1, 0xE8, 1, 2, 3, 4]);
        code.extend([0xC6, 0x05, 1, 2, 3, 4, 1]);
        let at = Pattern::parse(sig.pattern).unwrap().find(&code).unwrap();
        let base = code.as_ptr() as usize;
        // Fim da instrução (4 + 2 + 7) + deslocamento + `ObjObjects`.
        assert_eq!(target_of(sig, &code, at), Some(base + 13 + 0x20 + 0x10));
        assert_eq!(
            target_of(&PROCESS_EVENT[0], &code, at),
            Some(base + 4),
            "o alvo é o próprio início"
        );
        assert_eq!(target_of(sig, &code[..at + 8], at), None, "truncado");
    }
}
