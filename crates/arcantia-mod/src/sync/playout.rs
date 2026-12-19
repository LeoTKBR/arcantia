//! Relógio de reprodução: que instante do servidor mostrar agora.
//!
//! Cada datagrama traz o tick do servidor. `chegada local − tempo do tick` = atraso da rede +
//! uma constante (os relógios não são os mesmos). O menor valor numa janela recente é o caminho
//! mais rápido ([`Playout::base`]); o quanto os outros chegam depois dele é o jitter. Mostramos
//! `agora − base − atraso`, com o atraso = 1 tick (aguenta um datagrama perdido) + jitter p95 +
//! folga, adaptado à rede de cada um entre [`MIN_DELAY`] e [`MAX_DELAY`].
//!
//! O instante mostrado anda sempre para a frente e no ritmo do relógio: correções de atraso
//! viram ±[`MAX_RATE_CHANGE`] de velocidade (ninguém percebe), e só um erro maior que
//! [`RESYNC`] (servidor reiniciado, computador travado) faz o relógio pular.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Janela das medições (s).
const WINDOW_SECS: f64 = 3.0;
/// Medições guardadas no máximo (≈ 3 s de jogadores + entidades a 20 Hz, com folga).
const WINDOW_MAX: usize = 512;
/// Medições antes de confiar no jitter medido (até lá vale o atraso inicial).
const MIN_SAMPLES: usize = 10;
/// Percentil do jitter coberto pelo atraso.
const JITTER_PERCENTILE: f64 = 0.95;
/// Folga somada ao atraso (s).
const MARGIN: f64 = 0.010;
/// Limites do atraso adaptativo (s).
pub const MIN_DELAY: f64 = 0.040;
pub const MAX_DELAY: f64 = 0.400;
/// Quanto o relógio mostrado pode acelerar/frear para acompanhar o alvo.
pub const MAX_RATE_CHANGE: f64 = 0.10;
/// Erro (s) acima do qual o relógio pula em vez de ajustar o ritmo.
pub const RESYNC: f64 = 0.250;
/// Uma medição tão fora da base indica outro servidor/tick zerado: recomeça.
const RESET: f64 = 2.0;
/// Tick do servidor até o `Welcome` dizer outro (padrão do `server.toml`).
pub const DEFAULT_TICK_RATE: u16 = 20;

/// Estado medido da rede (para registro e HUD).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayoutStats {
    /// Atraso atual (s).
    pub delay: f64,
    /// Jitter p95 (s).
    pub jitter: f64,
    pub samples: usize,
}

#[derive(Debug, Clone)]
pub struct Playout {
    tick_secs: f64,
    initial_delay: f64,
    origin: Option<Instant>,
    /// (instante local, chegada − tempo do servidor), em s.
    window: VecDeque<(f64, f64)>,
    base: f64,
    delay: f64,
    jitter: f64,
    /// A janela mudou desde o último cálculo do atraso.
    stale: bool,
    /// Último instante local amostrado e o instante do servidor mostrado nele.
    render: Option<(f64, f64)>,
}

impl Playout {
    /// `initial_delay`: atraso até haver medições suficientes (o `interpolation_delay_ms`).
    pub fn new(initial_delay: Duration) -> Self {
        let initial = initial_delay.as_secs_f64().clamp(MIN_DELAY, MAX_DELAY);
        Self {
            tick_secs: 1.0 / f64::from(DEFAULT_TICK_RATE),
            initial_delay: initial,
            origin: None,
            window: VecDeque::new(),
            base: 0.0,
            delay: initial,
            jitter: 0.0,
            stale: false,
            render: None,
        }
    }

    /// Ticks por segundo do servidor (do `Welcome`). Recomeça as medições.
    pub fn set_tick_rate(&mut self, tick_rate: u16) {
        self.tick_secs = 1.0 / f64::from(tick_rate.max(1));
        self.reset();
    }

    pub fn tick_secs(&self) -> f64 {
        self.tick_secs
    }

    /// Tempo do servidor (s) de um tick.
    pub fn tick_time(&self, tick: u64) -> f64 {
        tick as f64 * self.tick_secs
    }

    /// Esquece medições e o instante mostrado.
    pub fn reset(&mut self) {
        self.window.clear();
        self.render = None;
        self.delay = self.initial_delay;
        self.jitter = 0.0;
        self.stale = false;
    }

    fn local(&mut self, now: Instant) -> f64 {
        let origin = *self.origin.get_or_insert(now);
        now.saturating_duration_since(origin).as_secs_f64()
    }

    /// Chegou um datagrama do tick `tick` em `now`. Devolve `true` se as medições recomeçaram
    /// (o servidor mudou: os buffers devem esquecer a ordem antiga).
    pub fn on_packet(&mut self, tick: u64, now: Instant) -> bool {
        let local = self.local(now);
        let offset = local - self.tick_time(tick);
        let mut reset = false;
        if !self.window.is_empty() && (offset < self.base - RESET || offset > self.base + RESET) {
            self.reset();
            reset = true;
        }
        while self
            .window
            .front()
            .is_some_and(|(t, _)| local - t > WINDOW_SECS)
            || self.window.len() >= WINDOW_MAX
        {
            self.window.pop_front();
        }
        self.window.push_back((local, offset));
        self.base = self
            .window
            .iter()
            .map(|(_, o)| *o)
            .fold(f64::INFINITY, f64::min);
        self.stale = true;
        reset
    }

    /// Atraso alvo (s) com as medições atuais.
    fn update_delay(&mut self) {
        if !std::mem::take(&mut self.stale) || self.window.len() < MIN_SAMPLES {
            return;
        }
        let mut deviations: Vec<f64> = self.window.iter().map(|(_, o)| o - self.base).collect();
        let k = ((deviations.len() - 1) as f64 * JITTER_PERCENTILE).round() as usize;
        let (_, p, _) = deviations.select_nth_unstable_by(k, f64::total_cmp);
        self.jitter = *p;
        self.delay = (self.tick_secs + self.jitter + MARGIN).clamp(MIN_DELAY, MAX_DELAY);
    }

    /// Instante do servidor (s) a mostrar em `now`; `None` antes do primeiro datagrama. Chame
    /// uma vez por quadro: o relógio mostrado avança aqui.
    pub fn render_time(&mut self, now: Instant) -> Option<f64> {
        if self.window.is_empty() {
            return None;
        }
        self.update_delay();
        let local = self.local(now);
        let target = local - self.base - self.delay;
        let shown = match self.render {
            Some((last_local, last_shown)) => {
                let dt = (local - last_local).max(0.0);
                let predicted = last_shown + dt;
                let error = target - predicted;
                if error.abs() > RESYNC {
                    target
                } else {
                    // Corrige o erro em ~0,5 s, sem passar de ±10% de velocidade.
                    let rate = 1.0 + (error * 2.0).clamp(-MAX_RATE_CHANGE, MAX_RATE_CHANGE);
                    last_shown + dt * rate
                }
            }
            None => target,
        };
        self.render = Some((local, shown));
        Some(shown)
    }

    /// Último instante mostrado (sem avançar o relógio).
    pub fn current(&self) -> Option<f64> {
        self.render.map(|(_, shown)| shown)
    }

    pub fn stats(&self) -> PlayoutStats {
        PlayoutStats {
            delay: self.delay,
            jitter: self.jitter,
            samples: self.window.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, secs: f64) -> Instant {
        t0 + Duration::from_secs_f64(secs)
    }

    #[test]
    fn delay_follows_the_measured_jitter() {
        let t0 = Instant::now();
        let mut p = Playout::new(Duration::from_millis(100));
        p.set_tick_rate(20);
        // Rede estável: 30 ms fixos.
        for tick in 0..60u64 {
            p.on_packet(tick, at(t0, tick as f64 * 0.05 + 0.03));
        }
        p.render_time(at(t0, 3.0));
        assert!((p.stats().delay - 0.06).abs() < 0.002, "{:?}", p.stats());
        // Rede ruim: até 80 ms a mais.
        for tick in 60..120u64 {
            let extra = (tick % 5) as f64 * 0.02;
            p.on_packet(tick, at(t0, tick as f64 * 0.05 + 0.03 + extra));
        }
        p.render_time(at(t0, 6.0));
        assert!(p.stats().delay > 0.13, "{:?}", p.stats());
    }

    #[test]
    fn shown_time_moves_smoothly_and_resyncs_on_big_jumps() {
        let t0 = Instant::now();
        let mut p = Playout::new(Duration::from_millis(100));
        assert_eq!(p.render_time(t0), None);
        for tick in 0..40u64 {
            p.on_packet(tick, at(t0, tick as f64 * 0.05));
        }
        let mut last = p.render_time(at(t0, 2.0)).unwrap();
        // A rede piora de uma vez: o relógio desacelera no máximo 10%, sem voltar.
        for tick in 40..80u64 {
            p.on_packet(tick, at(t0, tick as f64 * 0.05 + 0.1 * (tick % 2) as f64));
        }
        for i in 1..=60 {
            let now = at(t0, 2.0 + f64::from(i) / 30.0);
            let shown = p.render_time(now).unwrap();
            let step = shown - last;
            assert!(
                step > 0.0 && step <= (1.0 / 30.0) * 1.1 + 1e-9,
                "passo {step}"
            );
            last = shown;
        }
        // Servidor reiniciado (tick volta a zero): recomeça.
        assert!(p.on_packet(0, at(t0, 10.0)));
        assert_eq!(p.stats().samples, 1);
    }
}
