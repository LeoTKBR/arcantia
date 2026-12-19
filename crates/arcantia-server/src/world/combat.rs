//! Combate — regras puras: vida máxima por nível, cálculo de dano, recargas, alcance, morte,
//! reaparecimento e proteção. O mundo (`world/mod.rs`) só aplica o resultado e avisa os
//! clientes. Tempos em segundos desde o início do mundo (`f64`).

use std::collections::HashMap;

use arcantia_protocol::{PvpMode, Vec3, Vitals};

use crate::config::GameplayConfig;

/// Segundos sem dar nem receber dano para contar como "fora de combate" (regeneração).
pub const COMBAT_TIMEOUT_SECS: f64 = 5.0;
/// Folga no alcance: a posição que o servidor conhece chega com atraso de rede.
pub const RANGE_TOLERANCE: f32 = 1.15;
/// Folga fixa (cm) somada ao alcance (tamanho dos corpos, arredondamentos).
pub const RANGE_SLACK_CM: f32 = 150.0;

/// Vida máxima do personagem em `level`.
pub fn max_health(g: &GameplayConfig, level: u32) -> f32 {
    g.player_base_health + g.player_health_per_level * level.saturating_sub(1) as f32
}

/// Ajuste pela diferença de nível: +5% por nível acima do alvo, -5% por nível abaixo,
/// entre 50% e 150%.
pub fn level_factor(attacker_level: u32, defender_level: u32) -> f32 {
    let diff = attacker_level as f32 - defender_level as f32;
    (1.0 + 0.05 * diff).clamp(0.5, 1.5)
}

/// Dano final: base × (1 − resistência) × diferença de nível. Nunca negativo.
pub fn damage(base: f32, resistance: f32, attacker_level: u32, defender_level: u32) -> f32 {
    let resistance = if resistance.is_finite() {
        resistance.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (base.max(0.0) * (1.0 - resistance) * level_factor(attacker_level, defender_level)).max(0.0)
}

/// `to` está dentro do alcance de `from` (com a folga de rede)?
pub fn in_range(from: Vec3, to: Vec3, range: f32) -> bool {
    from.distance(to) <= range * RANGE_TOLERANCE + RANGE_SLACK_CM
}

/// Recargas por id (feitiço ou habilidade).
#[derive(Debug, Clone, Default)]
pub struct Cooldowns {
    ready_at: HashMap<String, f64>,
}

impl Cooldowns {
    /// Segundos até poder usar de novo (0 = pronto).
    pub fn remaining(&self, id: &str, now: f64) -> f64 {
        self.ready_at
            .get(id)
            .map(|&t| (t - now).max(0.0))
            .unwrap_or(0.0)
    }

    pub fn ready(&self, id: &str, now: f64) -> bool {
        self.remaining(id, now) <= 0.0
    }

    pub fn start(&mut self, id: &str, now: f64, secs: f32) {
        if secs > 0.0 {
            self.ready_at.insert(id.to_owned(), now + f64::from(secs));
        } else {
            self.ready_at.remove(id);
        }
    }

    pub fn clear(&mut self) {
        self.ready_at.clear();
    }
}

/// Vida, morte e proteção de um jogador.
#[derive(Debug, Clone)]
pub struct Life {
    pub vitals: Vitals,
    /// Quando foi derrotado (`None` = vivo).
    pub died_at: Option<f64>,
    /// Imune a dano até este instante (proteção ao reaparecer).
    pub protected_until: f64,
    /// Último dano dado ou recebido.
    pub last_combat_at: f64,
    /// Pediu para reaparecer antes da hora: reaparece assim que puder.
    pub respawn_requested: bool,
}

/// Resultado de um golpe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Dano de fato aplicado (limitado pela vida restante).
    pub applied: f32,
    pub died: bool,
}

impl Life {
    pub fn new(max_health: f32) -> Self {
        Self {
            vitals: Vitals::full(max_health),
            died_at: None,
            protected_until: 0.0,
            last_combat_at: f64::NEG_INFINITY,
            respawn_requested: false,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.died_at.is_some()
    }

    pub fn is_protected(&self, now: f64) -> bool {
        now < self.protected_until
    }

    /// Pode receber dano agora?
    pub fn damageable(&self, now: f64) -> bool {
        !self.is_dead() && !self.is_protected(now)
    }

    pub fn take_damage(&mut self, amount: f32, now: f64) -> Hit {
        if !self.damageable(now) || !amount.is_finite() || amount <= 0.0 {
            return Hit {
                applied: 0.0,
                died: false,
            };
        }
        let applied = amount.min(self.vitals.health);
        self.vitals.health = (self.vitals.health - applied).max(0.0);
        self.last_combat_at = now;
        let died = self.vitals.health <= 0.0;
        if died {
            self.died_at = Some(now);
            self.respawn_requested = false;
        }
        Hit { applied, died }
    }

    /// Cura (só vivo). Retorna quanto curou.
    pub fn heal(&mut self, amount: f32) -> f32 {
        if self.is_dead() || !amount.is_finite() || amount <= 0.0 {
            return 0.0;
        }
        let before = self.vitals.health;
        self.vitals.health = (before + amount).min(self.vitals.max_health);
        self.vitals.health - before
    }

    /// Regeneração fora de combate por `dt` segundos. Retorna `true` se a vida mudou.
    pub fn regen(&mut self, now: f64, per_sec: f32, dt: f32) -> bool {
        if self.is_dead() || now - self.last_combat_at < COMBAT_TIMEOUT_SECS {
            return false;
        }
        self.heal(per_sec * dt) > 0.0
    }

    /// Já pode reaparecer (`respawn_secs` depois de cair)?
    pub fn can_respawn(&self, now: f64, respawn_secs: u32) -> bool {
        self.died_at
            .is_some_and(|t| now >= t + f64::from(respawn_secs))
    }

    /// Volta com a vida cheia e protegido por `protection_secs`.
    pub fn respawn(&mut self, now: f64, protection_secs: u32) {
        self.vitals.health = self.vitals.max_health;
        self.died_at = None;
        self.respawn_requested = false;
        self.protected_until = now + f64::from(protection_secs);
    }

    /// Nova vida máxima (subiu de nível): a vida atual sobe junto.
    pub fn set_max_health(&mut self, max: f32) {
        let delta = max - self.vitals.max_health;
        self.vitals.max_health = max;
        if !self.is_dead() {
            self.vitals.health = (self.vitals.health + delta.max(0.0)).clamp(0.0, max);
        }
    }
}

/// Por que um feitiço foi recusado (mensagem ao jogador em pt-BR).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CastError {
    #[error("feitiço desconhecido neste servidor")]
    UnknownSpell,
    #[error("você está derrotado")]
    CasterDead,
    #[error("sua posição ainda não chegou ao servidor")]
    NoPosition,
    #[error("feitiço em recarga ({remaining_secs:.1} s)")]
    Cooldown { remaining_secs: f32 },
    #[error("exige nível {required}")]
    Level { required: u32 },
    #[error("alvo fora de alcance")]
    OutOfRange,
    #[error("alvo inválido para este feitiço")]
    InvalidTarget,
    #[error("o alvo não está mais aqui")]
    TargetGone,
    #[error("o alvo já foi derrotado")]
    TargetDead,
    #[error("este servidor não permite combate entre jogadores")]
    PvpDisabled,
    #[error("o alvo está protegido")]
    TargetProtected,
    #[error("este alvo não pode ser atacado")]
    NotAttackable,
    #[error("o alvo está numa área segura")]
    SafeZone,
}

/// Regras para um jogador ferir outro.
pub fn check_player_damage(
    mode: PvpMode,
    caster: arcantia_protocol::PlayerId,
    victim: arcantia_protocol::PlayerId,
    victim_life: &Life,
    now: f64,
) -> Result<(), CastError> {
    if caster == victim {
        return Err(CastError::InvalidTarget);
    }
    if !mode.allows_player_damage() {
        return Err(CastError::PvpDisabled);
    }
    if victim_life.is_dead() {
        return Err(CastError::TargetDead);
    }
    if victim_life.is_protected(now) {
        return Err(CastError::TargetProtected);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_scales_with_level() {
        let g = GameplayConfig::default();
        assert_eq!(max_health(&g, 1), 500.0);
        assert_eq!(max_health(&g, 0), 500.0);
        assert_eq!(max_health(&g, 11), 750.0);
    }

    #[test]
    fn damage_formula() {
        assert_eq!(damage(100.0, 0.0, 5, 5), 100.0);
        assert_eq!(damage(100.0, 0.5, 5, 5), 50.0);
        assert_eq!(damage(100.0, 1.0, 5, 5), 0.0, "imune");
        assert_eq!(damage(100.0, 2.0, 5, 5), 0.0, "resistência limitada a 1");
        assert_eq!(damage(100.0, f32::NAN, 5, 5), 100.0);
        assert!((damage(100.0, 0.0, 10, 5) - 125.0).abs() < 1e-3);
        assert_eq!(damage(100.0, 0.0, 1, 40), 50.0, "piso de 50%");
        assert_eq!(damage(100.0, 0.0, 40, 1), 150.0, "teto de 150%");
        assert_eq!(damage(-5.0, 0.0, 1, 1), 0.0);
    }

    #[test]
    fn range_has_tolerance() {
        let o = Vec3::ZERO;
        assert!(in_range(o, Vec3::new(1000.0, 0.0, 0.0), 1000.0));
        assert!(in_range(o, Vec3::new(1300.0, 0.0, 0.0), 1000.0));
        assert!(!in_range(o, Vec3::new(1400.0, 0.0, 0.0), 1000.0));
    }

    #[test]
    fn cooldowns() {
        let mut c = Cooldowns::default();
        assert!(c.ready("raio", 0.0));
        c.start("raio", 10.0, 2.5);
        assert!(!c.ready("raio", 11.0));
        assert!((c.remaining("raio", 11.0) - 1.5).abs() < 1e-9);
        assert!(c.ready("raio", 12.5));
        assert!(c.ready("outro", 11.0));
        c.start("raio", 20.0, 0.0);
        assert!(c.ready("raio", 20.0));
    }

    #[test]
    fn death_respawn_and_protection() {
        let mut life = Life::new(100.0);
        assert_eq!(
            life.take_damage(30.0, 1.0),
            Hit {
                applied: 30.0,
                died: false
            }
        );
        assert!(!life.regen(3.0, 10.0, 1.0), "ainda em combate");
        assert!(life.regen(6.5, 10.0, 1.0));
        assert_eq!(life.vitals.health, 80.0);
        let hit = life.take_damage(500.0, 7.0);
        assert_eq!(
            hit,
            Hit {
                applied: 80.0,
                died: true
            }
        );
        assert!(life.is_dead() && life.vitals.is_dead());
        assert_eq!(life.take_damage(10.0, 7.5).applied, 0.0, "morto não apanha");
        assert_eq!(life.heal(50.0), 0.0, "morto não cura");
        assert!(!life.can_respawn(10.0, 10));
        assert!(life.can_respawn(17.0, 10));
        life.respawn(17.0, 5);
        assert_eq!(life.vitals.health, 100.0);
        assert!(life.is_protected(21.0) && !life.damageable(21.0));
        assert_eq!(life.take_damage(10.0, 21.0).applied, 0.0, "protegido");
        assert_eq!(life.take_damage(10.0, 22.0).applied, 10.0);
    }

    #[test]
    fn level_up_raises_current_health() {
        let mut life = Life::new(500.0);
        life.take_damage(100.0, 0.0);
        life.set_max_health(550.0);
        assert_eq!((life.vitals.health, life.vitals.max_health), (450.0, 550.0));
    }

    #[test]
    fn pvp_rules() {
        let life = Life::new(100.0);
        assert_eq!(
            check_player_damage(PvpMode::NoPvp, 1, 2, &life, 0.0),
            Err(CastError::PvpDisabled)
        );
        assert!(check_player_damage(PvpMode::Pvp, 1, 2, &life, 0.0).is_ok());
        assert!(check_player_damage(PvpMode::PvpEnforced, 1, 2, &life, 0.0).is_ok());
        assert_eq!(
            check_player_damage(PvpMode::Pvp, 1, 1, &life, 0.0),
            Err(CastError::InvalidTarget)
        );
        let mut protected = Life::new(100.0);
        protected.protected_until = 5.0;
        assert_eq!(
            check_player_damage(PvpMode::Pvp, 1, 2, &protected, 1.0),
            Err(CastError::TargetProtected)
        );
        assert_eq!(
            CastError::Cooldown {
                remaining_secs: 1.5
            }
            .to_string(),
            "feitiço em recarga (1.5 s)"
        );
    }
}
