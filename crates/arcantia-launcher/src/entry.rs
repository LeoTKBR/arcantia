//! Regras puras da entrada no jogo, usadas pela interface e pela linha de comando: quando entrar
//! sozinho, o que impede de jogar e em que passo o mod está.

use std::time::{Duration, Instant};

use arcantia_protocol::handoff::ModStage;
use arcantia_protocol::{PROTOCOL_VERSION, ServerStatus};

/// Contagem visível antes de abrir o jogo sozinho.
pub const COUNTDOWN: Duration = Duration::from_secs(3);
/// Mod injetado e calado por este tempo: algo deu errado.
pub const MOD_SILENCE: Duration = Duration::from_secs(60);

/// Entrada automática: fica **armada** depois do login e, quando nada mais impede de jogar,
/// conta [`COUNTDOWN`] e libera o início uma única vez. Se algo falta (ex.: pasta do jogo),
/// continua armada e a contagem começa assim que o jogador resolver.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AutoEntry {
    armed: bool,
    counting_since: Option<Instant>,
}

impl AutoEntry {
    /// Arma se a opção está ligada e há personagem para entrar.
    pub fn arm(&mut self, enabled: bool, has_character: bool) {
        *self = Self {
            armed: enabled && has_character,
            counting_since: None,
        };
    }

    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// Avança. `ready` = nada impede de jogar agora. `true` = abrir o jogo (uma vez só).
    pub fn tick(&mut self, ready: bool, now: Instant) -> bool {
        if !self.armed || !ready {
            self.counting_since = None;
            return false;
        }
        let since = *self.counting_since.get_or_insert(now);
        if now.duration_since(since) < COUNTDOWN {
            return false;
        }
        self.cancel();
        true
    }

    /// Quanto falta para abrir o jogo, se a contagem está correndo.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.counting_since
            .map(|since| COUNTDOWN.saturating_sub(now.duration_since(since)))
    }
}

/// O que, no status do servidor, impede de entrar.
pub fn server_problem(status: &ServerStatus) -> Option<String> {
    if status.protocol_version != PROTOCOL_VERSION {
        let who = if status.protocol_version > PROTOCOL_VERSION {
            "atualize o seu launcher"
        } else {
            "peça ao dono para atualizar o servidor"
        };
        return Some(format!(
            "versão incompatível (servidor {}, launcher {PROTOCOL_VERSION}): {who}",
            status.protocol_version
        ));
    }
    (status.players_online >= status.max_players).then(|| {
        format!(
            "servidor lotado ({}/{}): aguarde uma vaga",
            status.players_online, status.max_players
        )
    })
}

/// Passos mostrados ao jogador depois do JOGAR, em ordem.
pub const STEPS: [&str; 5] = [
    "Jogo aberto",
    "Mod carregado",
    "Conectado ao servidor",
    "Mundo carregado",
    "Jogando no servidor",
];

/// Quantos [`STEPS`] já estão concluídos nesta etapa do mod (`None` = não muda o progresso).
pub fn steps_done(stage: ModStage) -> Option<usize> {
    match stage {
        ModStage::Loaded | ModStage::Connecting | ModStage::WaitingEngine => Some(2),
        ModStage::Connected | ModStage::EnteringWorld => Some(3),
        ModStage::CreatingCharacter => Some(4),
        ModStage::Running => Some(5),
        ModStage::Finished | ModStage::Error => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_entry_counts_down_and_fires_once() {
        let t0 = Instant::now();
        let mut auto = AutoEntry::default();
        assert!(!auto.tick(true, t0), "desarmada não faz nada");

        auto.arm(true, true);
        assert!(!auto.tick(true, t0));
        assert_eq!(auto.remaining(t0), Some(COUNTDOWN));
        assert!(!auto.tick(true, t0 + COUNTDOWN / 2));
        assert!(auto.tick(true, t0 + COUNTDOWN));
        assert!(!auto.is_armed());
        assert!(!auto.tick(true, t0 + COUNTDOWN * 2), "só uma vez");
    }

    #[test]
    fn auto_entry_waits_for_what_is_missing() {
        let t0 = Instant::now();
        let mut auto = AutoEntry::default();
        auto.arm(true, true);
        assert!(!auto.tick(false, t0 + COUNTDOWN * 5));
        assert_eq!(auto.remaining(t0), None);
        // Resolvido: a contagem começa do zero.
        let t1 = t0 + COUNTDOWN * 6;
        assert!(!auto.tick(true, t1));
        // Voltou a faltar algo no meio: recomeça.
        assert!(!auto.tick(false, t1 + COUNTDOWN));
        assert!(!auto.tick(true, t1 + COUNTDOWN));
        assert!(auto.tick(true, t1 + COUNTDOWN * 2));
    }

    #[test]
    fn auto_entry_respects_option_character_and_cancel() {
        let mut auto = AutoEntry::default();
        auto.arm(false, true);
        assert!(!auto.is_armed(), "opção desligada");
        auto.arm(true, false);
        assert!(!auto.is_armed(), "conta sem personagem");
        auto.arm(true, true);
        auto.cancel();
        assert!(!auto.tick(true, Instant::now()));
    }

    #[test]
    fn server_problems_say_what_to_do() {
        let mut s = ServerStatus {
            protocol_version: PROTOCOL_VERSION,
            server_name: "x".into(),
            motd: String::new(),
            players_online: 0,
            max_players: 1,
            game_port: 7777,
            registration_open: true,
            invite_required: false,
            rules: Default::default(),
        };
        assert_eq!(server_problem(&s), None);
        s.players_online = 1;
        assert!(server_problem(&s).unwrap().contains("lotado"));
        s.protocol_version = PROTOCOL_VERSION + 1;
        assert!(server_problem(&s).unwrap().contains("launcher"));
    }
}
