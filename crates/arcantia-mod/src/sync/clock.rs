//! Hora do dia e clima do servidor (#27).
//!
//! O servidor manda [`WorldTime`] no `Welcome`, a cada minuto e quando o clima muda. Entre
//! as mensagens, o relógio avança sozinho (`day_length_secs`). O mod compara com a hora do
//! jogo (`GameScheduler.Scheduler`) e só corrige quando a diferença passa da tolerância,
//! para não ficar "pulando" o céu. Tudo aqui é puro.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use arcantia_protocol::{Weather, WorldTime};

/// Diferença (horas) a partir da qual a hora do jogo é corrigida.
pub const TOLERANCE_HOURS: f32 = 0.25;
/// Intervalo mínimo entre verificações da hora do jogo (cada uma é uma chamada na game thread).
pub const CHECK_INTERVAL: Duration = Duration::from_secs(30);

/// Relógio do servidor, avançado localmente.
#[derive(Debug, Default, Clone)]
pub struct WorldClock {
    base: Option<(WorldTime, Instant)>,
}

impl WorldClock {
    pub fn update(&mut self, time: WorldTime, now: Instant) {
        let hour = if time.hour.is_finite() {
            time.hour.rem_euclid(24.0)
        } else {
            0.0
        };
        self.base = Some((WorldTime { hour, ..time }, now));
    }

    pub fn clear(&mut self) {
        self.base = None;
    }

    pub fn weather(&self) -> Option<Weather> {
        self.base.map(|(t, _)| t.weather)
    }

    /// `true` se o servidor parou o relógio (`day_length_secs == 0`).
    pub fn frozen(&self) -> bool {
        self.base.is_some_and(|(t, _)| t.day_length_secs == 0)
    }

    /// Hora do servidor em `now` (0 ≤ h < 24).
    pub fn hour_at(&self, now: Instant) -> Option<f32> {
        let (t, at) = self.base?;
        if t.day_length_secs == 0 {
            return Some(t.hour);
        }
        let elapsed = now.saturating_duration_since(at).as_secs_f32();
        let hours = elapsed * 24.0 / t.day_length_secs as f32;
        Some((t.hour + hours).rem_euclid(24.0))
    }
}

/// Diferença circular `a - b` em horas, no intervalo [-12, 12).
pub fn hour_delta(a: f32, b: f32) -> f32 {
    (a - b + 12.0).rem_euclid(24.0) - 12.0
}

/// Hora para a qual o jogo deve ser ajustado, se a diferença passar da tolerância.
pub fn correction(server_hour: f32, game_hour: f32) -> Option<f32> {
    (hour_delta(server_hour, game_hour).abs() > TOLERANCE_HOURS).then_some(server_hour)
}

/// Hora decimal → (horas, minutos).
pub fn hours_minutes(hour: f32) -> (i32, i32) {
    let total = (hour.rem_euclid(24.0) * 60.0).round() as i32 % (24 * 60);
    (total / 60, total % 60)
}

/// Palavras-chave (minúsculas) procuradas nos presets de clima do jogo, por clima.
fn keywords(weather: Weather) -> &'static [&'static str] {
    match weather {
        Weather::Clear => &["clear", "sunny", "sun", "fair"],
        Weather::Cloudy => &["overcast", "cloudy", "cloud"],
        Weather::Rain => &["rain", "drizzle", "shower"],
        Weather::Storm => &["storm", "thunder", "lightning"],
        Weather::Fog => &["fog", "mist", "haze"],
        Weather::Snow => &["snow", "blizzard"],
    }
}

/// Chave de configuração de um clima (`[weather_presets]` no `mod.toml`).
pub fn weather_config_key(weather: Weather) -> &'static str {
    match weather {
        Weather::Clear => "clear",
        Weather::Cloudy => "cloudy",
        Weather::Rain => "rain",
        Weather::Storm => "storm",
        Weather::Fog => "fog",
        Weather::Snow => "snow",
    }
}

/// Escolhe o preset de clima do jogo para `weather`: primeiro o configurado pelo jogador
/// (se existir entre os válidos), depois o primeiro preset cujo nome contém uma
/// palavra-chave. Os nomes válidos vêm do próprio jogo (`GetValidWeatherPresets`).
pub fn pick_weather_preset(
    weather: Weather,
    valid: &[String],
    overrides: &BTreeMap<String, String>,
) -> Option<String> {
    if let Some(name) = overrides.get(weather_config_key(weather))
        && (valid.is_empty() || valid.iter().any(|v| v.eq_ignore_ascii_case(name)))
    {
        return Some(name.clone());
    }
    let words = keywords(weather);
    // Prefere a palavra-chave mais "forte" (ordem da lista).
    for word in words {
        if let Some(v) = valid.iter().find(|v| v.to_ascii_lowercase().contains(word)) {
            return Some(v.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wt(hour: f32, day: u32) -> WorldTime {
        WorldTime {
            hour,
            day_length_secs: day,
            weather: Weather::Rain,
        }
    }

    #[test]
    fn clock_advances_and_wraps() {
        let t0 = Instant::now();
        let mut c = WorldClock::default();
        assert!(c.hour_at(t0).is_none());
        c.update(wt(23.0, 2400), t0); // 1 hora do jogo = 100 s reais
        let h = c.hour_at(t0 + Duration::from_secs(150)).unwrap();
        assert!((h - 0.5).abs() < 0.001, "{h}");
        assert_eq!(c.weather(), Some(Weather::Rain));
        c.update(wt(8.0, 0), t0);
        assert!(c.frozen());
        assert_eq!(c.hour_at(t0 + Duration::from_secs(9999)), Some(8.0));
        c.update(wt(f32::NAN, 0), t0);
        assert_eq!(c.hour_at(t0), Some(0.0));
    }

    #[test]
    fn circular_delta_and_correction() {
        assert!((hour_delta(0.5, 23.5) - 1.0).abs() < 1e-4);
        assert!((hour_delta(23.5, 0.5) + 1.0).abs() < 1e-4);
        assert_eq!(correction(10.0, 10.1), None);
        assert_eq!(correction(10.0, 12.0), Some(10.0));
        assert_eq!(correction(0.05, 23.95), None);
    }

    #[test]
    fn hours_and_minutes() {
        assert_eq!(hours_minutes(13.5), (13, 30));
        assert_eq!(hours_minutes(23.999), (0, 0));
        assert_eq!(hours_minutes(-1.0), (23, 0));
    }

    #[test]
    fn weather_presets() {
        let valid: Vec<String> = ["Default_Clear", "Overcast_Light", "Rain_Heavy", "Snow_01"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let none = BTreeMap::new();
        assert_eq!(
            pick_weather_preset(Weather::Rain, &valid, &none).as_deref(),
            Some("Rain_Heavy")
        );
        assert_eq!(
            pick_weather_preset(Weather::Cloudy, &valid, &none).as_deref(),
            Some("Overcast_Light")
        );
        assert_eq!(pick_weather_preset(Weather::Fog, &valid, &none), None);

        let mut cfg = BTreeMap::new();
        cfg.insert("fog".to_owned(), "Snow_01".to_owned());
        assert_eq!(
            pick_weather_preset(Weather::Fog, &valid, &cfg).as_deref(),
            Some("Snow_01")
        );
        cfg.insert("rain".to_owned(), "Inexistente".to_owned());
        assert_eq!(
            pick_weather_preset(Weather::Rain, &valid, &cfg).as_deref(),
            Some("Rain_Heavy"),
            "override inválido cai na busca por palavra-chave"
        );
    }
}
