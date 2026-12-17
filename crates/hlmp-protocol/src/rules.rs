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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRules {
    pub pvp: PvpMode,
    /// Experiência base por abate de jogador (só em [`PvpMode::PvpEnforced`]).
    pub pvp_kill_xp: u32,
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
}
