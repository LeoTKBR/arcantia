//! Relógio do mundo e clima — regras puras. O servidor é a autoridade (`[world]`); o cliente
//! recebe [`WorldTime`] no `Welcome`, a cada minuto e quando o clima muda, e avança a hora
//! sozinho entre as atualizações.

use arcantia_protocol::{Weather, WorldTime};

use super::rng::Rng;
use crate::config::{WeatherWeights, WorldConfig};

/// Hora do dia (`[0, 24)`) depois de `elapsed_secs` reais, começando em `start_hour`.
/// `day_length_secs = 0` = relógio parado.
pub fn hour_at(start_hour: f32, day_length_secs: u32, elapsed_secs: f64) -> f32 {
    let start = f64::from(start_hour).rem_euclid(24.0);
    if day_length_secs == 0 {
        return start as f32;
    }
    let hours = elapsed_secs.max(0.0) * 24.0 / f64::from(day_length_secs);
    let h = (start + hours).rem_euclid(24.0) as f32;
    // Arredondamento de f64 → f32 pode dar exatamente 24.0.
    if h >= 24.0 { 0.0 } else { h }
}

/// Sorteia um clima pelos pesos. Pesos todos zero ⇒ mantém `current`.
pub fn pick_weather(weights: &WeatherWeights, current: Weather, rng: &mut Rng) -> Weather {
    let total = weights.total();
    if total == 0 {
        return current;
    }
    let mut roll = rng.below(total);
    for w in Weather::ALL {
        let weight = u64::from(weights.weight(w));
        if roll < weight {
            return w;
        }
        roll -= weight;
    }
    current
}

/// Estado do relógio e do clima do mundo.
#[derive(Debug, Clone)]
pub struct Clock {
    config: WorldConfig,
    weather: Weather,
    /// Próximo sorteio de clima (segundos desde o início do mundo).
    next_weather_at: f64,
}

impl Clock {
    pub fn new(config: WorldConfig) -> Self {
        let next_weather_at = f64::from(config.weather_change_minutes) * 60.0;
        Self {
            weather: config.start_weather,
            config,
            next_weather_at,
        }
    }

    pub fn weather(&self) -> Weather {
        self.weather
    }

    /// Hora e clima em `elapsed_secs` desde o início do mundo.
    pub fn at(&self, elapsed_secs: f64) -> WorldTime {
        let day_length_secs = self.config.day_length_secs();
        WorldTime {
            hour: hour_at(self.config.start_hour, day_length_secs, elapsed_secs),
            day_length_secs,
            weather: self.weather,
        }
    }

    /// Acerta o relógio: passa a ser `hour` agora e o dia continua no mesmo ritmo.
    pub fn set_hour(&mut self, hour: f32, elapsed_secs: f64) {
        let moved = hour_at(0.0, self.config.day_length_secs(), elapsed_secs);
        self.config.start_hour = (hour - moved).rem_euclid(24.0);
    }

    /// Troca o clima. O próximo sorteio (se houver) recomeça a contar daqui.
    pub fn set_weather(&mut self, weather: Weather, elapsed_secs: f64) {
        self.weather = weather;
        self.next_weather_at =
            elapsed_secs + f64::from(self.config.weather_change_minutes.max(1)) * 60.0;
    }

    /// Avança até `elapsed_secs`. Retorna `true` se o clima **mudou** (o mundo avisa todos).
    pub fn update(&mut self, elapsed_secs: f64, rng: &mut Rng) -> bool {
        if !self.config.dynamic_weather || elapsed_secs < self.next_weather_at {
            return false;
        }
        let period = f64::from(self.config.weather_change_minutes.max(1)) * 60.0;
        while self.next_weather_at <= elapsed_secs {
            self.next_weather_at += period;
        }
        let next = pick_weather(&self.config.weather_weights, self.weather, rng);
        let changed = next != self.weather;
        self.weather = next;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_advance_and_wrap() {
        // Dia de 48 min (2880 s): 1 hora do jogo = 120 s reais.
        assert_eq!(hour_at(9.0, 2880, 0.0), 9.0);
        assert!((hour_at(9.0, 2880, 120.0) - 10.0).abs() < 1e-4);
        assert!(
            (hour_at(23.0, 2880, 240.0) - 1.0).abs() < 1e-4,
            "passa da meia-noite"
        );
        assert!(
            (hour_at(9.0, 2880, 2880.0 * 10.0) - 9.0).abs() < 1e-3,
            "10 dias depois"
        );
        assert_eq!(hour_at(15.5, 0, 99_999.0), 15.5, "relógio parado");
        for t in [0.0, 1.0, 1e6, 1e9] {
            let h = hour_at(12.0, 60, t);
            assert!((0.0..24.0).contains(&h), "{h}");
        }
    }

    #[test]
    fn weighted_weather() {
        let mut rng = Rng::new(3);
        let only_rain = WeatherWeights {
            clear: 0,
            cloudy: 0,
            rain: 1,
            storm: 0,
            fog: 0,
            snow: 0,
        };
        assert!(
            (0..50).all(|_| pick_weather(&only_rain, Weather::Clear, &mut rng) == Weather::Rain)
        );
        let none = WeatherWeights {
            rain: 0,
            ..only_rain
        };
        assert_eq!(pick_weather(&none, Weather::Fog, &mut rng), Weather::Fog);

        let w = WeatherWeights::default();
        let mut counts = std::collections::HashMap::new();
        for _ in 0..10_000 {
            *counts
                .entry(pick_weather(&w, Weather::Clear, &mut rng))
                .or_insert(0) += 1;
        }
        assert!(!counts.contains_key(&Weather::Snow), "peso zero nunca sai");
        assert!(counts[&Weather::Clear] > counts[&Weather::Rain]);
    }

    #[test]
    fn clock_changes_weather_on_schedule() {
        let config = WorldConfig {
            start_hour: 6.0,
            day_length_minutes: 24.0,
            weather_change_minutes: 10,
            start_weather: Weather::Fog,
            weather_weights: WeatherWeights {
                clear: 0,
                cloudy: 0,
                rain: 0,
                storm: 1,
                fog: 0,
                snow: 0,
            },
            ..WorldConfig::default()
        };
        let mut clock = Clock::new(config.clone());
        let mut rng = Rng::new(9);
        let t = clock.at(0.0);
        assert_eq!(
            (t.hour, t.day_length_secs, t.weather),
            (6.0, 1440, Weather::Fog)
        );
        assert!(!clock.update(599.0, &mut rng), "antes do intervalo");
        assert!(clock.update(600.0, &mut rng));
        assert_eq!(clock.weather(), Weather::Storm);
        assert!(!clock.update(1200.0, &mut rng), "sorteou o mesmo clima");

        let mut fixed = Clock::new(WorldConfig {
            dynamic_weather: false,
            ..config
        });
        assert!(!fixed.update(1e6, &mut rng));
        assert_eq!(fixed.weather(), Weather::Fog);
    }
}
