//! Chat global — regras puras: memória das últimas mensagens (entregue a quem entra) e limite de
//! envio por jogador. Quem distribui, registra no log e manda gravar é o mundo
//! (`World::chat`); a gravação no banco fica numa task própria (`lib.rs`), com fila separada da
//! fila dos saves.

use std::collections::VecDeque;

use arcantia_protocol::ChatEntry;

use crate::config::ChatConfig;
use crate::db::AccountId;

/// Mensagem aceita, a gravar no banco (`chat_messages`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord {
    pub account_id: AccountId,
    pub nickname: String,
    pub text: String,
    /// Segundos UNIX.
    pub sent_at: u64,
}

/// Últimas mensagens, da mais antiga para a mais nova.
#[derive(Debug, Default)]
pub struct ChatHistory {
    entries: VecDeque<ChatEntry>,
    max: usize,
}

impl ChatHistory {
    /// `recent` vem do banco (da mais antiga para a mais nova): a conversa continua depois de
    /// reiniciar o servidor. Só as últimas `max` ficam.
    pub fn new(max: usize, recent: Vec<ChatEntry>) -> Self {
        let mut history = Self {
            entries: VecDeque::with_capacity(max),
            max,
        };
        for entry in recent {
            history.push(entry);
        }
        history
    }

    pub fn push(&mut self, entry: ChatEntry) {
        if self.max == 0 {
            return;
        }
        if self.entries.len() == self.max {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    /// Mensagens enviadas a partir de `since` (segundos UNIX; `0` = todas): o que já passou da
    /// retenção não é entregue a quem entra.
    pub fn since(&self, since: u64) -> Vec<ChatEntry> {
        self.entries
            .iter()
            .filter(|e| e.sent_at >= since)
            .cloned()
            .collect()
    }
}

/// Resposta do limite de envio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Flood {
    Allowed,
    /// Recusada. `warn` só na primeira recusa seguida: avisar a cada tentativa encheria a fila de
    /// saída de quem insiste.
    Refused {
        wait_secs: u64,
        warn: bool,
    },
}

/// Limite por conta (o mundo guarda um por conta: sair e entrar não zera): no máximo `flood_max_messages` a cada `flood_window_secs` (janela
/// deslizante). Tentativas recusadas não contam, então quem espera volta a falar.
#[derive(Debug, Default)]
pub struct FloodGuard {
    sent: VecDeque<f64>,
    warned: bool,
}

impl FloodGuard {
    /// Nenhum envio dentro da janela: pode ser esquecido.
    pub fn idle(&self, now: f64, config: &ChatConfig) -> bool {
        self.sent
            .back()
            .is_none_or(|&t| now - t >= f64::from(config.flood_window_secs))
    }

    pub fn check(&mut self, now: f64, config: &ChatConfig) -> Flood {
        let window = f64::from(config.flood_window_secs);
        while self.sent.front().is_some_and(|&t| now - t >= window) {
            self.sent.pop_front();
        }
        if self.sent.len() < config.flood_max_messages as usize {
            self.sent.push_back(now);
            self.warned = false;
            return Flood::Allowed;
        }
        let oldest = self.sent.front().copied().unwrap_or(now);
        Flood::Refused {
            wait_secs: (window - (now - oldest)).ceil().max(1.0) as u64,
            warn: !std::mem::replace(&mut self.warned, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: u64) -> ChatEntry {
        ChatEntry {
            nickname: "Luna".into(),
            text: format!("m{n}"),
            sent_at: n,
        }
    }

    #[test]
    fn history_keeps_the_newest_in_order() {
        let mut h = ChatHistory::new(3, (1..=5).map(entry).collect());
        assert_eq!(h.since(0), [entry(3), entry(4), entry(5)]);
        h.push(entry(6));
        assert_eq!(h.since(0), [entry(4), entry(5), entry(6)]);
        assert_eq!(h.since(6), [entry(6)], "vencidas não saem");

        let mut off = ChatHistory::new(0, vec![entry(1)]);
        off.push(entry(2));
        assert!(off.since(0).is_empty(), "0 = sem histórico");
    }

    #[test]
    fn flood_window_slides_and_warns_once() {
        let config = ChatConfig {
            flood_max_messages: 2,
            flood_window_secs: 10,
            ..ChatConfig::default()
        };
        let mut g = FloodGuard::default();
        assert_eq!(g.check(0.0, &config), Flood::Allowed);
        assert_eq!(g.check(4.0, &config), Flood::Allowed);
        assert_eq!(
            g.check(5.0, &config),
            Flood::Refused {
                wait_secs: 5,
                warn: true
            }
        );
        assert_eq!(
            g.check(9.9, &config),
            Flood::Refused {
                wait_secs: 1,
                warn: false
            },
            "avisa uma vez só"
        );
        // A primeira saiu da janela; a recusa não contou.
        assert_eq!(g.check(10.0, &config), Flood::Allowed);
        assert!(matches!(
            g.check(10.1, &config),
            Flood::Refused { warn: true, .. }
        ));
        assert_eq!(g.check(14.0, &config), Flood::Allowed);
        assert!(!g.idle(23.9, &config) && g.idle(24.0, &config));
    }
}
