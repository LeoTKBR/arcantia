//! Regras do servidor que o cliente precisa conhecer (exibidas no launcher e aplicadas pelo
//! mod). Quem **decide** é sempre o servidor; o cliente só mostra e obedece.

use serde::{Deserialize, Serialize};

/// Modo de combate entre jogadores, escolhido pelo dono do servidor (`[gameplay] pvp_mode`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PvpMode {
    /// Jogadores não causam dano uns aos outros.
    #[default]
    NoPvp,
    /// Combate entre jogadores permitido, sem recompensa por abate.
    Pvp,
    /// Combate permitido e **derrotar um jogador concede experiência**.
    PvpEnforced,
}

impl PvpMode {
    pub const ALL: [PvpMode; 3] = [PvpMode::NoPvp, PvpMode::Pvp, PvpMode::PvpEnforced];

    /// Jogadores podem se ferir?
    pub fn allows_player_damage(self) -> bool {
        !matches!(self, PvpMode::NoPvp)
    }

    /// Abater um jogador rende experiência?
    pub fn rewards_kills(self) -> bool {
        matches!(self, PvpMode::PvpEnforced)
    }

    /// Nome curto para listas (pt-BR).
    pub fn label(self) -> &'static str {
        match self {
            PvpMode::NoPvp => "Sem PvP",
            PvpMode::Pvp => "PvP",
            PvpMode::PvpEnforced => "PvP Enforced",
        }
    }

    /// Explicação para o jogador.
    pub fn description(self) -> &'static str {
        match self {
            PvpMode::NoPvp => "Jogadores não podem atacar uns aos outros.",
            PvpMode::Pvp => "Jogadores podem duelar livremente, sem recompensa por abate.",
            PvpMode::PvpEnforced => {
                "Combate livre entre jogadores: derrotar outro bruxo concede experiência."
            }
        }
    }
}

/// Regras públicas do servidor (enviadas no status e no `Welcome`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ServerRules {
    pub pvp: PvpMode,
    /// Em [`PvpMode::PvpEnforced`], quantos níveis acima do matador a vítima pode estar para o
    /// abate render experiência. `0` = sem limite.
    pub pvp_max_level_diff: u32,
    /// Multiplicadores do servidor (`1.0` = normal).
    pub exp_rate: f64,
    pub loot_rate: f64,
    pub spawn_rate: f64,
}

impl Default for ServerRules {
    fn default() -> Self {
        Self {
            pvp: PvpMode::default(),
            pvp_max_level_diff: 5,
            exp_rate: 1.0,
            loot_rate: 1.0,
            spawn_rate: 1.0,
        }
    }
}

impl ServerRules {
    /// Resumo dos multiplicadores (pt-BR): `"EXP 2x · Saque 1x · Spawn 1.5x"`.
    pub fn rates_label(&self) -> String {
        format!(
            "EXP {}x · Saque {}x · Spawn {}x",
            self.exp_rate, self.loot_rate, self.spawn_rate
        )
    }

    /// Como a experiência por abate funciona (pt-BR). Só faz sentido em
    /// [`PvpMode::PvpEnforced`].
    pub fn kill_xp_label(&self) -> String {
        let limit = match self.pvp_max_level_diff {
            0 => "sem limite de diferença de nível".to_owned(),
            1 => "até 1 nível acima do seu".to_owned(),
            n => format!("até {n} níveis acima do seu"),
        };
        format!(
            "Derrotar quem tem mais experiência que você rende a diferença entre os dois ({limit})."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        assert!(!PvpMode::NoPvp.allows_player_damage());
        assert!(PvpMode::Pvp.allows_player_damage() && !PvpMode::Pvp.rewards_kills());
        assert!(
            PvpMode::PvpEnforced.allows_player_damage() && PvpMode::PvpEnforced.rewards_kills()
        );
        let parsed: PvpMode = serde_json::from_str("\"pvp_enforced\"").unwrap();
        assert_eq!(parsed, PvpMode::PvpEnforced);
    }

    #[test]
    fn labels() {
        let mut r = ServerRules::default();
        assert_eq!(r.rates_label(), "EXP 1x · Saque 1x · Spawn 1x");
        r.exp_rate = 2.5;
        assert!(r.rates_label().starts_with("EXP 2.5x"));
        assert!(r.kill_xp_label().contains("até 5 níveis"));
        r.pvp_max_level_diff = 0;
        assert!(r.kill_xp_label().contains("sem limite"));
    }
}
