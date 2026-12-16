//! Ponte entre a lógica de sincronização e o jogo.
//!
//! [`GameBridge`] isola **todo** acesso ao jogo atrás de um trait. Assim:
//! - `runtime`/`sync` são testáveis com uma implementação falsa ([`LogOnlyBridge`]);
//! - a implementação real (`ue_bridge`, só Windows) concentra o código `unsafe`.

#[cfg(windows)]
pub mod ue_bridge;

use hlmp_protocol::{PlayerId, PlayerInfo, PlayerState};
use tracing::info;

pub trait GameBridge {
    /// Estado do personagem local, ou `None` se o jogador não estiver no mundo (menu,
    /// tela de carregamento, cutscene...). O campo `seq` é preenchido pelo runtime.
    fn local_state(&mut self) -> Option<PlayerState>;

    /// Um jogador remoto entrou: criar o "boneco" (puppet) que o representa.
    fn on_player_joined(&mut self, info: &PlayerInfo);

    /// Um jogador remoto saiu: destruir o puppet.
    fn on_player_left(&mut self, player_id: PlayerId);

    /// Posiciona/anima o puppet de `player_id` com o estado interpolado.
    fn apply_remote(&mut self, player_id: PlayerId, state: &PlayerState);

    /// Mostra uma mensagem ao jogador (chat, avisos). Inicialmente só log.
    fn show_message(&mut self, text: &str);
}

/// Velocidade horizontal (cm/s) a partir da qual o jogador está correndo / em sprint.
/// Valores provisórios: calibrar com as curvas `JogModeSpeedCurve`/`SprintModeSpeedCurve`.
pub const JOG_SPEED: f32 = 250.0;
pub const SPRINT_SPEED: f32 = 550.0;

/// Traduz o `EMovementMode` da engine + velocidade para o modo simplificado do protocolo.
pub fn classify_movement(
    mode: hlmp_sdk::types::EMovementMode,
    velocity: hlmp_protocol::Vec3,
) -> hlmp_protocol::MovementMode {
    use hlmp_protocol::MovementMode as M;
    use hlmp_sdk::types::EMovementMode as E;

    let horizontal = (velocity.x * velocity.x + velocity.y * velocity.y).sqrt();
    match mode {
        E::MOVE_Falling if velocity.z > 0.0 => M::Jump,
        E::MOVE_Falling => M::Fall,
        E::MOVE_Swimming => M::Swim,
        E::MOVE_Flying => M::Fly,
        E::MOVE_Walking | E::MOVE_NavWalking => match horizontal {
            s if s < 10.0 => M::Idle,
            s if s < JOG_SPEED => M::Walk,
            s if s < SPRINT_SPEED => M::Jog,
            _ => M::Sprint,
        },
        _ => M::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlmp_protocol::{MovementMode, Vec3};
    use hlmp_sdk::types::EMovementMode;

    #[test]
    fn movement_classification() {
        let walk = EMovementMode::MOVE_Walking;
        assert_eq!(classify_movement(walk, Vec3::ZERO), MovementMode::Idle);
        assert_eq!(
            classify_movement(walk, Vec3::new(100.0, 0.0, 0.0)),
            MovementMode::Walk
        );
        assert_eq!(
            classify_movement(walk, Vec3::new(400.0, 0.0, 0.0)),
            MovementMode::Jog
        );
        assert_eq!(
            classify_movement(walk, Vec3::new(0.0, 700.0, 0.0)),
            MovementMode::Sprint
        );
        let fall = EMovementMode::MOVE_Falling;
        assert_eq!(
            classify_movement(fall, Vec3::new(0.0, 0.0, 300.0)),
            MovementMode::Jump
        );
        assert_eq!(
            classify_movement(fall, Vec3::new(0.0, 0.0, -300.0)),
            MovementMode::Fall
        );
        assert_eq!(
            classify_movement(EMovementMode(200), Vec3::ZERO),
            MovementMode::Idle
        );
    }
}

/// Implementação que só registra em log. Usada antes da engine estar pronta, em testes
/// e como modo de diagnóstico.
#[derive(Debug, Default)]
pub struct LogOnlyBridge;

impl GameBridge for LogOnlyBridge {
    fn local_state(&mut self) -> Option<PlayerState> {
        None
    }
    fn on_player_joined(&mut self, info: &PlayerInfo) {
        info!(player_id = info.player_id, nickname = %info.nickname, "jogador remoto entrou");
    }
    fn on_player_left(&mut self, player_id: PlayerId) {
        info!(player_id, "jogador remoto saiu");
    }
    fn apply_remote(&mut self, _player_id: PlayerId, _state: &PlayerState) {}
    fn show_message(&mut self, text: &str) {
        info!("[mensagem] {text}");
    }
}
