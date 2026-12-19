//! Experiência, nível e recompensa de PvP — regras puras (o servidor é a fonte de verdade).
//!
//! **Curva:** cada nível tem a própria barra, que começa em zero e vai até `base × nível²`
//! (`base` = `[gameplay] level_xp_base`, padrão 100): nível 1 = 0 a 100, nível 2 = 0 a 400,
//! nível 3 = 0 a 900... O banco guarda a experiência **total**, isto é, a soma de todas as
//! barras já completas mais a parte da barra atual.
//!
//! **Abate em PvP Enforced** ([`pvp_kill_xp`]): só rende se a vítima tiver mais experiência total
//! que o matador (mesmo nível com mais experiência, ou nível maior) e estiver no máximo
//! `pvp_max_level_diff` níveis acima (0 = sem limite). O ganho é a diferença entre os dois totais,
//! multiplicada por `[rates] exp`.

use crate::config::{GameplayConfig, RatesConfig};

/// Teto de um ganho depois do multiplicador. Cabe em BIGINT, é exato em f64 e fica acima da maior
/// curva configurável (1000 níveis com `level_xp_base` = 1.000.000 ⇒ ~3,3 × 10¹⁴).
pub const MAX_EXPERIENCE: u64 = 1_000_000_000_000_000;

/// Curva de níveis do servidor (`[gameplay] level_xp_base` e `max_level`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelCurve {
    pub base: u32,
    pub max_level: u32,
}

impl LevelCurve {
    /// Tamanho da barra do nível (experiência para passar dele): `base × nível²`.
    pub fn bar(&self, level: u32) -> u64 {
        let l = u64::from(level);
        u64::from(self.base) * l * l
    }

    /// Experiência total para **chegar** a `level`: soma das barras dos níveis anteriores.
    pub fn total_for(&self, level: u32) -> u64 {
        // 1² + 2² + ... + n² = n(n+1)(2n+1)/6, com n = nível - 1.
        let n = u64::from(level.max(1)) - 1;
        u64::from(self.base) * (n * (n + 1) * (2 * n + 1) / 6)
    }

    /// Experiência total máxima: a barra do nível máximo cheia. Sem isto, quem já está no nível
    /// máximo acumularia sem fim e distorceria a diferença paga num abate.
    pub fn cap(&self) -> u64 {
        self.total_for(self.max_level.saturating_add(1))
    }

    /// Nível de quem tem `xp` no total, limitado a `max_level`.
    pub fn level_for(&self, xp: u64) -> u32 {
        let mut level = 1;
        let mut left = xp;
        while level < self.max_level && left >= self.bar(level) {
            left -= self.bar(level);
            level += 1;
        }
        level
    }
}

/// Aplica um multiplicador: arredonda e nunca zera um ganho que existia (só `rate = 0` zera).
pub fn scale(amount: u64, rate: f64) -> u64 {
    if amount == 0 || rate <= 0.0 || !rate.is_finite() {
        return 0;
    }
    (amount as f64 * rate)
        .round()
        .clamp(1.0, MAX_EXPERIENCE as f64) as u64
}

/// Por que um abate rendeu (ou não) experiência.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillReward {
    /// Experiência já multiplicada pelo rate.
    Xp(u64),
    /// O modo não é PvP Enforced.
    ModeWithoutReward,
    /// A vítima não tem mais experiência que o matador.
    VictimNotAhead,
    /// A vítima está mais níveis acima do que `pvp_max_level_diff` permite.
    LevelGapTooLarge,
}

impl KillReward {
    pub fn xp(self) -> u64 {
        match self {
            Self::Xp(xp) => xp,
            _ => 0,
        }
    }

    /// Para o log.
    pub fn label(self) -> &'static str {
        match self {
            Self::Xp(0) => "rate de exp em zero",
            Self::Xp(_) => "diferença de experiência",
            Self::ModeWithoutReward => "modo sem recompensa",
            Self::VictimNotAhead => "vítima não tem mais experiência",
            Self::LevelGapTooLarge => "diferença de nível acima do limite",
        }
    }
}

/// Recompensa do matador por derrotar a vítima (ver a doc do módulo).
pub fn pvp_kill_xp(
    gameplay: &GameplayConfig,
    rates: &RatesConfig,
    killer: &Progress,
    victim: &Progress,
) -> KillReward {
    if !gameplay.pvp_mode.rewards_kills() {
        return KillReward::ModeWithoutReward;
    }
    // Quem foi gravado com uma curva maior pode estar acima do teto atual: o excesso não conta.
    let cap = gameplay.curve().cap();
    let difference = victim.experience.min(cap).saturating_sub(killer.experience);
    if difference == 0 {
        return KillReward::VictimNotAhead;
    }
    let limit = gameplay.pvp_max_level_diff;
    if limit > 0 && victim.level.saturating_sub(killer.level) > limit {
        return KillReward::LevelGapTooLarge;
    }
    KillReward::Xp(scale(difference, rates.exp))
}

/// Progresso de um personagem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Experiência total (soma de todos os níveis).
    pub experience: u64,
    pub level: u32,
    pub pvp_kills: u32,
    pub pvp_deaths: u32,
}

impl Progress {
    /// Soma `xp` (até [`LevelCurve::cap`]) e recalcula o nível. Retorna quanto de fato entrou.
    pub fn gain(&mut self, xp: u64, curve: &LevelCurve) -> u64 {
        let before = self.experience;
        self.experience = before.saturating_add(xp).min(curve.cap()).max(before);
        self.level = curve.level_for(self.experience);
        self.experience - before
    }

    /// Recalcula o nível a partir da experiência (a curva ou o nível máximo podem ter mudado desde
    /// a última gravação). Retorna se mudou.
    pub fn sync_level(&mut self, curve: &LevelCurve) -> bool {
        let level = curve.level_for(self.experience);
        std::mem::replace(&mut self.level, level) != level
    }
}

#[cfg(test)]
mod tests {
    use arcantia_protocol::PvpMode;

    use super::*;

    const CURVE: LevelCurve = LevelCurve {
        base: 100,
        max_level: 40,
    };

    fn enforced() -> GameplayConfig {
        GameplayConfig {
            pvp_mode: PvpMode::PvpEnforced,
            ..GameplayConfig::default()
        }
    }

    /// Progresso com `extra` de experiência dentro do nível.
    fn at(level: u32, extra: u64) -> Progress {
        let p = Progress {
            experience: CURVE.total_for(level) + extra,
            level,
            ..Progress::default()
        };
        assert_eq!(
            CURVE.level_for(p.experience),
            level,
            "cenário inconsistente"
        );
        p
    }

    fn rate(exp: f64) -> RatesConfig {
        RatesConfig {
            exp,
            ..RatesConfig::default()
        }
    }

    #[test]
    fn each_level_has_its_own_bar() {
        assert_eq!([1, 2, 3, 10].map(|l| CURVE.bar(l)), [100, 400, 900, 10_000]);
        assert_eq!(
            [1, 2, 3, 4, 5, 10, 11].map(|l| CURVE.total_for(l)),
            [0, 100, 500, 1_400, 3_000, 28_500, 38_500]
        );
        // A fórmula fechada é a soma das barras, e cada fronteira cai no nível certo.
        let mut sum = 0;
        for level in 1..CURVE.max_level {
            assert_eq!(CURVE.total_for(level), sum);
            assert_eq!(CURVE.level_for(sum), level);
            sum += CURVE.bar(level);
            assert_eq!(CURVE.level_for(sum - 1), level);
        }
        assert_eq!(CURVE.level_for(u64::MAX), 40, "para no nível máximo");
    }

    #[test]
    fn extreme_curve_does_not_overflow() {
        let c = LevelCurve {
            base: 1_000_000,
            max_level: 1000,
        };
        assert!(c.total_for(1000) < MAX_EXPERIENCE);
        assert_eq!(c.level_for(c.total_for(1000)), 1000);
        assert_eq!(c.level_for(c.total_for(1000) - 1), 999);
        assert_eq!(
            LevelCurve {
                base: 1,
                max_level: 1
            }
            .level_for(u64::MAX),
            1
        );
    }

    #[test]
    fn scaling_rounds_and_never_erases_a_gain() {
        assert_eq!(scale(25_500, 1.0), 25_500);
        assert_eq!(scale(100, 1.5), 150);
        assert_eq!(scale(100, 1.1), 110);
        assert_eq!(scale(1, 0.01), 1, "ganho pequeno não some");
        assert_eq!(scale(100, 0.0), 0);
        assert_eq!(scale(0, 10.0), 0);
        assert_eq!(scale(u64::MAX, 1000.0), MAX_EXPERIENCE);
        assert_eq!(scale(MAX_EXPERIENCE, 1.0), MAX_EXPERIENCE);
    }

    #[test]
    fn kill_is_worth_the_experience_difference() {
        let g = enforced();
        // O exemplo do dono: nível 5 derrota nível 10 ⇒ as barras dos níveis 5 a 9.
        let bars: u64 = (5..10).map(|l| CURVE.bar(l)).sum();
        assert_eq!(bars, 25_500);
        assert_eq!(
            pvp_kill_xp(&g, &rate(1.0), &at(5, 0), &at(10, 0)),
            KillReward::Xp(bars)
        );
        assert_eq!(
            pvp_kill_xp(&g, &rate(3.0), &at(5, 0), &at(10, 0)),
            KillReward::Xp(3 * bars),
            "multiplicado pelo rate"
        );
        // No 1x, o matador chega exatamente à experiência da vítima.
        let mut killer = at(5, 123);
        let victim = at(10, 456);
        let xp = pvp_kill_xp(&g, &rate(1.0), &killer, &victim).xp();
        assert_eq!(killer.gain(xp, &CURVE), xp);
        assert_eq!(
            (killer.experience, killer.level),
            (victim.experience, victim.level)
        );
    }

    #[test]
    fn only_victims_with_more_experience_pay() {
        let (g, r) = (enforced(), rate(1.0));
        // Mesmo nível: só quem tem mais experiência vale.
        assert_eq!(
            pvp_kill_xp(&g, &r, &at(5, 10), &at(5, 60)),
            KillReward::Xp(50)
        );
        for victim in [at(5, 10), at(5, 9), at(4, 0), at(1, 0)] {
            assert_eq!(
                pvp_kill_xp(&g, &r, &at(5, 10), &victim),
                KillReward::VictimNotAhead,
                "{victim:?}"
            );
        }
    }

    #[test]
    fn level_gap_limit() {
        let (mut g, r) = (enforced(), rate(1.0));
        assert_eq!(g.pvp_max_level_diff, 5, "padrão");
        assert!(matches!(
            pvp_kill_xp(&g, &r, &at(5, 0), &at(10, 9_999)),
            KillReward::Xp(_)
        ));
        assert_eq!(
            pvp_kill_xp(&g, &r, &at(5, 2_499), &at(11, 0)),
            KillReward::LevelGapTooLarge,
            "o que conta é o nível, não a experiência dentro dele"
        );
        g.pvp_max_level_diff = 1;
        assert!(pvp_kill_xp(&g, &r, &at(5, 0), &at(6, 0)).xp() > 0);
        assert_eq!(pvp_kill_xp(&g, &r, &at(5, 0), &at(7, 0)).xp(), 0);
        // 0 = sem limite.
        g.pvp_max_level_diff = 0;
        assert_eq!(
            pvp_kill_xp(&g, &r, &at(1, 0), &at(40, 0)),
            KillReward::Xp(CURVE.total_for(40))
        );
    }

    #[test]
    fn other_modes_and_zero_rate_give_nothing() {
        let mut g = enforced();
        assert_eq!(pvp_kill_xp(&g, &rate(0.0), &at(5, 0), &at(6, 0)).xp(), 0);
        for mode in [PvpMode::NoPvp, PvpMode::Pvp] {
            g.pvp_mode = mode;
            assert_eq!(
                pvp_kill_xp(&g, &rate(1.0), &at(5, 0), &at(6, 0)),
                KillReward::ModeWithoutReward
            );
        }
    }

    #[test]
    fn gain_caps_and_updates_level() {
        let mut p = Progress {
            level: 1,
            ..Default::default()
        };
        assert_eq!(p.gain(550, &CURVE), 550);
        assert_eq!((p.experience, p.level), (550, 3));
        let cap = CURVE.total_for(40) + CURVE.bar(40);
        assert_eq!(CURVE.cap(), cap);
        p.experience = cap - 10;
        assert_eq!(p.gain(100, &CURVE), 10, "só o que coube");
        assert_eq!((p.experience, p.level), (cap, 40));
        assert_eq!(p.gain(1, &CURVE), 0);
        // Acima do teto (curva antiga, nível máximo reduzido): não perde nem ganha.
        p.experience = cap + 5;
        assert_eq!(p.gain(1, &CURVE), 0);
        assert_eq!(p.experience, cap + 5);
        // ...e, como vítima, vale só até o teto.
        let mut g = enforced();
        g.pvp_max_level_diff = 0;
        assert_eq!(
            pvp_kill_xp(&g, &rate(1.0), &at(1, 0), &p),
            KillReward::Xp(cap)
        );
    }

    #[test]
    fn stored_level_follows_the_curve() {
        let mut p = Progress {
            experience: 300,
            level: 3,
            ..Default::default()
        };
        assert!(p.sync_level(&CURVE));
        assert_eq!(p.level, 2);
        assert!(!p.sync_level(&CURVE));
    }
}
