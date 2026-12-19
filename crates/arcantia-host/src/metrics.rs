//! Histórico curto das métricas do servidor para a aba **Desempenho**.
//!
//! Tudo fica na memória do painel: nada é gravado nem enviado para fora da máquina (sem
//! telemetria). As contagens de envio do mundo são "desde a última consulta"; aqui viram taxas
//! por segundo usando o intervalo real entre as amostras.

use std::collections::VecDeque;

use arcantia_server::world::WorldMetrics;

/// Amostras guardadas (com atualização a cada 2 s: 10 minutos).
pub const CAPACITY: usize = 300;

/// Uma amostra: métricas do mundo + quanto tempo passou desde a anterior.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub metrics: WorldMetrics,
    pub interval_secs: f32,
}

impl Sample {
    pub fn datagrams_per_sec(&self) -> f32 {
        per_sec(self.metrics.datagrams_sent, self.interval_secs)
    }

    pub fn messages_per_sec(&self) -> f32 {
        per_sec(self.metrics.messages_sent, self.interval_secs)
    }
}

fn per_sec(count: u64, secs: f32) -> f32 {
    if secs > 0.0 { count as f32 / secs } else { 0.0 }
}

/// Janela deslizante de amostras (a mais antiga sai quando enche).
#[derive(Debug, Default)]
pub struct History {
    samples: VecDeque<Sample>,
}

impl History {
    pub fn push(&mut self, sample: Sample) {
        if self.samples.len() == CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.back()
    }

    /// Série de valores (da mais antiga para a mais recente).
    pub fn series(&self, f: impl Fn(&Sample) -> f32) -> Vec<f32> {
        self.samples.iter().map(f).collect()
    }

    /// Intervalo médio entre amostras (para o eixo de tempo dos gráficos).
    pub fn step_secs(&self) -> f32 {
        let n = self.samples.len();
        if n == 0 {
            return 2.0;
        }
        let total: f32 = self.samples.iter().map(|s| s.interval_secs).sum();
        total / n as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(players: usize, datagrams: u64, secs: f32) -> Sample {
        Sample {
            metrics: WorldMetrics {
                players,
                datagrams_sent: datagrams,
                messages_sent: datagrams / 2,
                ..WorldMetrics::default()
            },
            interval_secs: secs,
        }
    }

    #[test]
    fn keeps_only_the_most_recent_samples() {
        let mut h = History::default();
        for i in 0..CAPACITY + 10 {
            h.push(sample(i, 0, 2.0));
        }
        assert_eq!(h.samples.len(), CAPACITY);
        let players = h.series(|s| s.metrics.players as f32);
        assert_eq!(players.first().copied(), Some(10.0));
        assert_eq!(h.latest().map(|s| s.metrics.players), Some(CAPACITY + 9));
        h.clear();
        assert!(h.latest().is_none());
    }

    #[test]
    fn counts_become_rates() {
        let s = sample(1, 600, 2.0);
        assert_eq!(s.datagrams_per_sec(), 300.0);
        assert_eq!(s.messages_per_sec(), 150.0);
        assert_eq!(sample(1, 600, 0.0).datagrams_per_sec(), 0.0);
        let mut h = History::default();
        h.push(sample(1, 0, 1.0));
        h.push(sample(1, 0, 3.0));
        assert_eq!(h.step_secs(), 2.0);
    }
}
