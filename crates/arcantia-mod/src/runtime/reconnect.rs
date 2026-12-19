//! Reconexão automática (#28): quando a conexão cai, tenta de novo com o mesmo token de
//! sessão do ticket, com espera exponencial. Lógica pura (sem rede, sem relógio global).
//!
//! O token vale até expirar no servidor; ao reconectar, o servidor derruba a sessão antiga
//! da mesma conta. Não reconectamos quando a queda foi uma **decisão** (expulsão, banimento,
//! sessão inválida, versão incompatível) ou quando o próprio jogador saiu.

use std::time::Duration;

use arcantia_protocol::RejectReason;

/// Por que a sessão terminou (visto pela thread de rede).
#[derive(Debug, Clone, PartialEq)]
pub enum DisconnectCause {
    /// O mod pediu para sair (`Leave`).
    Left,
    /// O servidor mandou `Kicked` antes de fechar.
    Kicked(String),
    /// O servidor recusou o `Hello`.
    Rejected(RejectReason),
    /// Rede/QUIC/timeout: a conexão caiu sem decisão do servidor.
    Network(String),
}

impl DisconnectCause {
    /// Texto para o jogador.
    pub fn describe(&self) -> String {
        match self {
            Self::Left => "saída solicitada".into(),
            Self::Kicked(reason) => format!("removido do servidor: {reason}"),
            Self::Rejected(reason) => format!("entrada recusada: {reason}"),
            Self::Network(why) => why.clone(),
        }
    }

    /// Vale a pena tentar de novo?
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Left | Self::Kicked(_) => false,
            Self::Rejected(reason) => matches!(reason, RejectReason::ServerFull { .. }),
            Self::Network(_) => true,
        }
    }
}

/// Espera exponencial: `base`, `2·base`, `4·base`... até `max`, por até `max_attempts`
/// tentativas seguidas (0 = sem limite).
#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    max: Duration,
    max_attempts: u32,
    attempt: u32,
}

impl Backoff {
    pub fn new(base: Duration, max: Duration, max_attempts: u32) -> Self {
        Self {
            base,
            max: max.max(base),
            max_attempts,
            attempt: 0,
        }
    }

    /// Tentativas já feitas desde a última conexão bem-sucedida.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Próxima espera, ou `None` se as tentativas acabaram.
    pub fn next_delay(&mut self) -> Option<Duration> {
        if self.max_attempts != 0 && self.attempt >= self.max_attempts {
            return None;
        }
        let factor = 1u32.checked_shl(self.attempt.min(16)).unwrap_or(u32::MAX);
        self.attempt += 1;
        Some(self.base.saturating_mul(factor).min(self.max))
    }

    /// Conectou: zera a contagem.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(Duration::from_secs(1), Duration::from_secs(30), 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_grow_and_cap() {
        let mut b = Backoff::new(Duration::from_secs(1), Duration::from_secs(10), 6);
        let delays: Vec<u64> = std::iter::from_fn(|| b.next_delay())
            .map(|d| d.as_secs())
            .collect();
        assert_eq!(delays, vec![1, 2, 4, 8, 10, 10]);
        assert_eq!(b.next_delay(), None);
        b.reset();
        assert_eq!(b.next_delay(), Some(Duration::from_secs(1)));
    }

    #[test]
    fn unlimited_attempts_do_not_overflow() {
        let mut b = Backoff::new(Duration::from_secs(1), Duration::from_secs(30), 0);
        for _ in 0..1000 {
            assert!(b.next_delay().unwrap() <= Duration::from_secs(30));
        }
    }

    #[test]
    fn only_network_failures_and_full_server_are_retried() {
        assert!(DisconnectCause::Network("timeout".into()).is_retryable());
        assert!(
            DisconnectCause::Rejected(RejectReason::ServerFull { max_players: 10 }).is_retryable()
        );
        assert!(!DisconnectCause::Left.is_retryable());
        assert!(!DisconnectCause::Kicked("spam".into()).is_retryable());
        for r in [
            RejectReason::InvalidSession,
            RejectReason::Banned,
            RejectReason::NoCharacter,
            RejectReason::VersionMismatch {
                server: 3,
                client: 2,
            },
            RejectReason::ProtocolViolation("x".into()),
        ] {
            assert!(!DisconnectCause::Rejected(r).is_retryable());
        }
        assert!(DisconnectCause::Kicked("x".into()).describe().contains("x"));
    }
}
