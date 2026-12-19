//! **Quando** o estado do jogador é salvo — política pura, sem IO.
//!
//! | Momento | Motivo | Chave em `[persistence]` |
//! |---|---|---|
//! | primeira posição válida após entrar | `login` | `save_on_login` |
//! | saída (desconexão, expulsão, conta em outro lugar) | `logout` | `save_on_logout` |
//! | a cada intervalo | `autosave` | `autosave_interval_secs` (padrão 3600 = 1 h) |
//! | desligamento do servidor | `shutdown` | `save_on_shutdown` |
//! | botão "Salvar agora" do painel | `manual` | sempre |
//!
//! A gravação em si é da task de persistência (`lib.rs`), que recebe [`super::PersistCmd`].

use std::time::Duration;

use crate::config::PersistenceConfig;
use crate::db::SaveReason;

#[derive(Debug, Clone)]
pub struct SavePolicy {
    config: PersistenceConfig,
}

impl SavePolicy {
    pub fn new(config: PersistenceConfig) -> Self {
        Self { config }
    }

    /// Intervalo do salvamento periódico.
    pub fn autosave_period(&self) -> Duration {
        Duration::from_secs(self.config.autosave_interval_secs)
    }

    /// Se um save com este motivo deve acontecer.
    pub fn enabled(&self, reason: SaveReason) -> bool {
        match reason {
            SaveReason::Login => self.config.save_on_login,
            SaveReason::Logout => self.config.save_on_logout,
            SaveReason::Autosave | SaveReason::Manual => true,
            SaveReason::Shutdown => self.config.save_on_shutdown,
        }
    }

    /// Retenção do histórico de saves.
    pub fn history_retention_secs(&self) -> u64 {
        u64::from(self.config.history_retention_days) * 24 * 60 * 60
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_save_everywhere_hourly() {
        let policy = SavePolicy::new(PersistenceConfig::default());
        assert_eq!(policy.autosave_period(), Duration::from_secs(3600));
        for reason in [
            SaveReason::Login,
            SaveReason::Logout,
            SaveReason::Autosave,
            SaveReason::Shutdown,
        ] {
            assert!(policy.enabled(reason), "{reason:?}");
        }
        assert_eq!(policy.history_retention_secs(), 30 * 24 * 3600);
    }

    #[test]
    fn switches_are_respected() {
        let policy = SavePolicy::new(PersistenceConfig {
            save_on_login: false,
            save_on_shutdown: false,
            ..Default::default()
        });
        assert!(!policy.enabled(SaveReason::Login));
        assert!(policy.enabled(SaveReason::Logout));
        assert!(!policy.enabled(SaveReason::Shutdown));
    }
}
