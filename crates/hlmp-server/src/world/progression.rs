//! Experiência, nível e recompensa de PvP — regras puras (o servidor é a fonte de verdade).

use hlmp_protocol::PvpMode;

use crate::config::GameplayConfig;

/// Experiência total necessária para alcançar `level` (nível 1 = 0; 2 = 100; 3 = 300; 4 = 600...).
pub fn xp_for_level(level: u32) -> u64 {
    let l = u64::from(level.max(1));
    100 * (l - 1) * l / 2
}

/// Nível correspondente a `xp`, limitado a `max_level`.
pub fn level_for_xp(xp: u64, max_level: u32) -> u32 {
    let mut level = 1;
    while level < max_level && xp >= xp_for_level(level + 1) {
        level += 1;
    }
    level
}

/// Experiência por derrotar `victim_level` sendo `killer_level`. Zero fora do PvP Enforced.
pub fn pvp_kill_xp(config: &GameplayConfig, killer_level: u32, victim_level: u32) -> u32 {
    if config.pvp_mode != PvpMode::PvpEnforced {
        return 0;
    }
    let base = config.pvp_kill_xp as f32;
    if !config.pvp_level_scaling {
        return config.pvp_kill_xp;
    }
    let diff = victim_level as f32 - killer_level as f32;
    let factor = (1.0 + 0.1 * diff).clamp(0.25, 3.0);
    (base * factor).round() as u32
}

/// Progresso de um personagem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub experience: u64,
    pub level: u32,
    pub pvp_kills: u32,
    pub pvp_deaths: u32,
}

impl Progress {
    /// Soma `xp` e recalcula o nível.
    pub fn gain(&mut self, xp: u32, max_level: u32) {
        self.experience = self.experience.saturating_add(u64::from(xp));
        self.level = level_for_xp(self.experience, max_level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 100);
        assert_eq!(xp_for_level(3), 300);
        assert_eq!(level_for_xp(0, 40), 1);
        assert_eq!(level_for_xp(99, 40), 1);
        assert_eq!(level_for_xp(100, 40), 2);
        assert_eq!(level_for_xp(u64::MAX, 40), 40);
    }

    #[test]
    fn pvp_rewards_only_when_enforced() {
        let mut c = GameplayConfig::default();
        for mode in [PvpMode::NoPvp, PvpMode::Pvp] {
            c.pvp_mode = mode;
            assert_eq!(pvp_kill_xp(&c, 5, 5), 0, "{mode:?}");
        }
        c.pvp_mode = PvpMode::PvpEnforced;
        assert_eq!(pvp_kill_xp(&c, 5, 5), 100);
        assert_eq!(pvp_kill_xp(&c, 5, 10), 150, "vítima mais forte rende mais");
        assert_eq!(pvp_kill_xp(&c, 30, 1), 25, "piso de 25%");
        c.pvp_level_scaling = false;
        assert_eq!(pvp_kill_xp(&c, 30, 1), 100);
    }

    #[test]
    fn gain_updates_level() {
        let mut p = Progress {
            level: 1,
            ..Default::default()
        };
        p.gain(350, 40);
        assert_eq!((p.experience, p.level), (350, 3));
    }
}
