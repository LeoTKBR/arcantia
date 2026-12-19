//! Diagnóstico e verificação no jogo real. Lógica **pura**:
//!
//! - [`VerificationReport`]: resultado do autoteste da inicialização (assinaturas, índice do
//!   ProcessEvent na vtable, hook na game thread, testes de leitura). O mod grava em
//!   `%LOCALAPPDATA%\arcantia\data\logs\verificacao.toml` quando `diagnostics = true` no `mod.toml`;
//!   se tudo passar, o relatório traz o texto sugerido para `verified_on`;
//! - [`Calibration`]: estatísticas de velocidade por modo de movimento, para calibrar
//!   `jog_speed`/`sprint_speed` (`calibration_log = true`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use arcantia_protocol::MovementMode;
use serde::Serialize;

/// Nome do arquivo do relatório de verificação (em `logs/`).
pub const REPORT_FILE_NAME: &str = "verificacao.toml";

/// Uma assinatura procurada no executável.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SignatureCheck {
    pub name: String,
    pub pattern: String,
    /// Quantas vezes o padrão casou (várias é normal: o global é usado em muitos lugares).
    pub matches: usize,
    /// Para quantos alvos **diferentes** as ocorrências apontam (o certo é 1).
    pub targets: usize,
    /// RVA resolvido (o alvo com mais ocorrências).
    pub rva: Option<u64>,
    /// `verified_on` gravado no código.
    pub verified_on: Option<String>,
}

/// Conferência do índice do `ProcessEvent` na vtable.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VtableCheck {
    pub index: usize,
    /// RVA da entrada `vtable[index]` do primeiro objeto.
    pub rva: Option<u64>,
    /// RVA do override legítimo `AActor::ProcessEvent` (mesma posição da vtable), se houver.
    pub actor_override_rva: Option<u64>,
    pub in_image: bool,
    /// Objetos de classes diferentes amostrados.
    pub sampled: usize,
    /// Quantos deles têm a mesma entrada ou o override de `AActor`.
    pub agreeing: usize,
}

/// Um teste rápido feito no jogo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SelfTest {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

/// Relatório completo do autoteste.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VerificationReport {
    pub mod_version: String,
    /// Identificação do executável (data de compilação do PE + tamanho da imagem).
    pub game_build: String,
    /// `assinatura` ou `mod.toml` (endereços informados pelo jogador).
    pub address_source: String,
    pub signatures: Vec<SignatureCheck>,
    pub object_count: usize,
    pub first_object: Option<String>,
    pub process_event: VtableCheck,
    /// Chamadas do detour de ProcessEvent observadas durante o teste.
    pub detour_calls: u64,
    /// Ida e volta de uma tarefa na game thread (ms).
    pub game_thread_ms: Option<u64>,
    pub tests: Vec<SelfTest>,
    /// Problemas encontrados (vazio = tudo certo).
    pub problems: Vec<String>,
    /// Texto sugerido para `verified_on` em `ue/signatures.rs` (só se não houver problemas).
    pub suggested_verified_on: Option<String>,
}

impl VerificationReport {
    /// Preenche `problems` e `suggested_verified_on` a partir dos dados coletados.
    pub fn finish(mut self) -> Self {
        let mut problems = Vec::new();
        problems.extend(self.signature_problems());
        if !(1_000..50_000_000).contains(&self.object_count) {
            problems.push(format!("GObjects com {} objetos", self.object_count));
        }
        if self.first_object.as_deref() != Some("/Script/CoreUObject") {
            problems.push(format!(
                "GObjects[0] = {:?} (esperado /Script/CoreUObject)",
                self.first_object
            ));
        }
        let pe = &self.process_event;
        if !pe.in_image {
            problems.push(format!("vtable[0x{:x}] fora do executável", pe.index));
        }
        if pe.sampled > 0 && pe.agreeing * 10 < pe.sampled * 8 {
            problems.push(format!(
                "vtable[0x{:x}] difere entre classes ({} de {}): índice provavelmente errado",
                pe.index, pe.agreeing, pe.sampled
            ));
        }
        if self.detour_calls == 0 {
            problems.push("detour de ProcessEvent nunca foi chamado".into());
        }
        if self.game_thread_ms.is_none() {
            problems.push("tarefa na game thread não respondeu".into());
        }
        for t in self.tests.iter().filter(|t| !t.ok) {
            problems.push(format!("teste {} falhou: {}", t.name, t.detail));
        }
        self.suggested_verified_on = problems.is_empty().then(|| self.game_build.clone());
        self.problems = problems;
        self
    }

    /// Cada estrutura (`Estrutura/variante`) tem assinaturas alternativas: basta uma casar, mas
    /// todas as que casam precisam apontar para o mesmo alvo.
    fn signature_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut structures: BTreeMap<&str, Vec<&SignatureCheck>> = BTreeMap::new();
        for s in &self.signatures {
            let structure = s.name.split('/').next().unwrap_or(&s.name);
            structures.entry(structure).or_default().push(s);
            if s.targets > 1 {
                problems.push(format!(
                    "assinatura {} ambígua ({} alvos diferentes em {} ocorrências): confirme o \
                     RVA no UE4SS",
                    s.name, s.targets, s.matches
                ));
            }
        }
        for (structure, checks) in structures {
            if checks.iter().all(|s| s.matches == 0) {
                if self.address_source == "assinatura" {
                    problems.push(format!("nenhuma assinatura de {structure} encontrada"));
                }
                continue;
            }
            let rvas: BTreeSet<u64> = checks
                .iter()
                .filter(|s| s.targets == 1)
                .filter_map(|s| s.rva)
                .collect();
            if rvas.len() > 1 {
                problems.push(format!(
                    "assinaturas de {structure} apontam para alvos diferentes: {rvas:x?}"
                ));
            }
        }
        problems
    }

    pub fn is_ok(&self) -> bool {
        self.problems.is_empty()
    }

    /// Texto TOML com comentário de cabeçalho em pt-BR.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        let body = toml::to_string_pretty(self)?;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "# Relatório de verificação do arcantia-mod (gerado com diagnostics = true no mod.toml)."
        );
        let _ = writeln!(
            out,
            "# Se `problems` estiver vazio, copie `suggested_verified_on` para `verified_on` em"
        );
        let _ = writeln!(
            out,
            "# crates/arcantia-mod/src/ue/signatures.rs e registre em docs/mod-runtime.md.\n"
        );
        out.push_str(&body);
        Ok(out)
    }
}

/// Identificação de um build do jogo a partir do cabeçalho PE.
pub fn game_build_id(time_date_stamp: u32, size_of_image: u32) -> String {
    format!("pe-{time_date_stamp:08x}-{size_of_image:x}")
}

// ---------------------------------------------------------------------------
// Calibração de velocidades
// ---------------------------------------------------------------------------

/// Velocidades (cm/s) a partir das quais o jogador está andando/correndo/em sprint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementThresholds {
    pub idle: f32,
    pub jog: f32,
    pub sprint: f32,
}

impl Default for MovementThresholds {
    fn default() -> Self {
        // Provisórios: calibrar no jogo (`calibration_log = true`).
        Self {
            idle: 10.0,
            jog: 250.0,
            sprint: 550.0,
        }
    }
}

impl MovementThresholds {
    pub fn validate(&self) -> Result<(), String> {
        let ok = self.idle.is_finite()
            && self.jog.is_finite()
            && self.sprint.is_finite()
            && 0.0 <= self.idle
            && self.idle < self.jog
            && self.jog < self.sprint
            && self.sprint < arcantia_protocol::validate::MAX_PLAUSIBLE_SPEED;
        if ok {
            Ok(())
        } else {
            Err(format!(
                "velocidades inválidas: precisa 0 ≤ idle_speed < jog_speed < sprint_speed < {} \
                 (recebido {} / {} / {})",
                arcantia_protocol::validate::MAX_PLAUSIBLE_SPEED,
                self.idle,
                self.jog,
                self.sprint
            ))
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeedStats {
    pub samples: u64,
    pub max: f32,
    pub sum: f64,
}

impl SpeedStats {
    fn record(&mut self, speed: f32) {
        self.samples += 1;
        self.max = self.max.max(speed);
        self.sum += f64::from(speed);
    }

    pub fn mean(&self) -> f32 {
        if self.samples == 0 {
            0.0
        } else {
            (self.sum / self.samples as f64) as f32
        }
    }
}

/// Acumula velocidades horizontais por modo de movimento da engine e por classificação.
#[derive(Debug, Default)]
pub struct Calibration {
    by_engine_mode: BTreeMap<u8, SpeedStats>,
    by_class: BTreeMap<String, SpeedStats>,
    vertical_max: f32,
    last_report: Option<Instant>,
}

impl Calibration {
    /// Intervalo entre relatórios no log.
    pub const REPORT_INTERVAL: Duration = Duration::from_secs(10);

    pub fn record(&mut self, engine_mode: u8, class: MovementMode, horizontal: f32, vertical: f32) {
        if !horizontal.is_finite() || !vertical.is_finite() {
            return;
        }
        self.by_engine_mode
            .entry(engine_mode)
            .or_default()
            .record(horizontal);
        self.by_class
            .entry(format!("{class:?}"))
            .or_default()
            .record(horizontal);
        self.vertical_max = self.vertical_max.max(vertical.abs());
    }

    /// `true` (e marca o instante) se já é hora de outro relatório.
    pub fn due(&mut self, now: Instant) -> bool {
        match self.last_report {
            Some(t) if now.saturating_duration_since(t) < Self::REPORT_INTERVAL => false,
            _ => {
                self.last_report = Some(now);
                true
            }
        }
    }

    /// Relatório legível (uma linha por modo).
    pub fn report(&self) -> String {
        let mut out = String::from("calibração de velocidade (cm/s, horizontal):");
        for (mode, s) in &self.by_engine_mode {
            let _ = write!(
                out,
                "\n  EMovementMode {mode}: {} amostras, média {:.0}, máx {:.0}",
                s.samples,
                s.mean(),
                s.max
            );
        }
        for (class, s) in &self.by_class {
            let _ = write!(
                out,
                "\n  classificado {class}: {} amostras, média {:.0}, máx {:.0}",
                s.samples,
                s.mean(),
                s.max
            );
        }
        let _ = write!(out, "\n  vertical máx {:.0}", self.vertical_max);
        out
    }

    pub fn stats_for_engine_mode(&self, mode: u8) -> Option<SpeedStats> {
        self.by_engine_mode.get(&mode).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_report() -> VerificationReport {
        VerificationReport {
            mod_version: "0.1.0".into(),
            game_build: game_build_id(0x6400_0000, 0x0abc_0000),
            address_source: "assinatura".into(),
            signatures: vec![SignatureCheck {
                name: "GObjects/mov-rax".into(),
                pattern: "48 8B 05".into(),
                matches: 1_346,
                targets: 1,
                rva: Some(0x1234),
                verified_on: None,
            }],
            object_count: 400_000,
            first_object: Some("/Script/CoreUObject".into()),
            process_event: VtableCheck {
                index: 0x44,
                rva: Some(0x100),
                actor_override_rva: Some(0x200),
                in_image: true,
                sampled: 10,
                agreeing: 10,
            },
            detour_calls: 5000,
            game_thread_ms: Some(3),
            tests: vec![SelfTest {
                name: "K2_GetActorLocation".into(),
                ok: true,
                detail: "ok".into(),
            }],
            problems: Vec::new(),
            suggested_verified_on: None,
        }
    }

    #[test]
    fn clean_report_suggests_verified_on() {
        let r = good_report().finish();
        assert!(r.is_ok(), "{:?}", r.problems);
        assert_eq!(
            r.suggested_verified_on.as_deref(),
            Some("pe-64000000-abc0000")
        );
        let text = r.to_toml().unwrap();
        assert!(text.starts_with("# Relatório"));
        assert!(text.contains("suggested_verified_on"));
    }

    #[test]
    fn problems_are_detected() {
        let mut r = good_report();
        r.signatures[0].targets = 3;
        r.process_event.agreeing = 2;
        r.detour_calls = 0;
        r.game_thread_ms = None;
        r.first_object = Some("Outro".into());
        r.tests[0].ok = false;
        let r = r.finish();
        assert_eq!(r.problems.len(), 6, "{:?}", r.problems);
        assert!(r.suggested_verified_on.is_none());
    }

    #[test]
    fn alternative_signatures_must_agree() {
        let mut r = good_report();
        let mut alternative = r.signatures[0].clone();
        alternative.name = "GObjects/outra".into();
        r.signatures.push(alternative);
        assert!(r.clone().finish().is_ok(), "mesmo alvo");

        r.signatures[1].rva = Some(0x9999);
        assert_eq!(r.clone().finish().problems.len(), 1, "alvos diferentes");

        r.signatures[1] = SignatureCheck {
            matches: 0,
            targets: 0,
            rva: None,
            ..r.signatures[1].clone()
        };
        assert!(r.finish().is_ok(), "basta uma alternativa casar");
    }

    #[test]
    fn missing_signature_is_fine_with_manual_rva() {
        let mut r = good_report();
        r.signatures[0].matches = 0;
        r.address_source = "mod.toml".into();
        assert!(r.clone().finish().is_ok());
        r.address_source = "assinatura".into();
        assert!(!r.finish().is_ok());
    }

    #[test]
    fn thresholds_validation() {
        assert!(MovementThresholds::default().validate().is_ok());
        let bad = MovementThresholds {
            idle: 10.0,
            jog: 600.0,
            sprint: 500.0,
        };
        assert!(bad.validate().is_err());
        let nan = MovementThresholds {
            jog: f32::NAN,
            ..Default::default()
        };
        assert!(nan.validate().is_err());
    }

    #[test]
    fn calibration_accumulates_and_reports() {
        let t0 = Instant::now();
        let mut c = Calibration::default();
        c.record(1, MovementMode::Jog, 300.0, 0.0);
        c.record(1, MovementMode::Sprint, 600.0, 0.0);
        c.record(3, MovementMode::Fall, 100.0, -900.0);
        c.record(1, MovementMode::Walk, f32::NAN, 0.0);
        let s = c.stats_for_engine_mode(1).unwrap();
        assert_eq!(s.samples, 2);
        assert_eq!(s.max, 600.0);
        assert!((s.mean() - 450.0).abs() < 0.01);
        assert!(c.due(t0));
        assert!(!c.due(t0 + Duration::from_secs(1)));
        assert!(c.due(t0 + Calibration::REPORT_INTERVAL));
        let text = c.report();
        assert!(text.contains("EMovementMode 1"));
        assert!(text.contains("vertical máx 900"));
    }
}
