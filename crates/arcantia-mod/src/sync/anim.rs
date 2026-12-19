//! Locomoção dos bonecos: qual animação tocar e em que ritmo.
//!
//! Os NPCs do jogo não se animam pela velocidade (conferido no jogo: sem a IA dona deles, ficam
//! em pose fixa). Para bonecos humanos tocamos a animação direto na malha ([`Clip`]). Para os
//! demais (criaturas) escrevemos velocidade e modo no `CharacterMovementComponent`, que alguns
//! Animation Blueprints leem. Tudo aqui é puro; a escrita fica em `game::ue_bridge`.

use std::time::Instant;

use arcantia_protocol::{EntityAction, MovementMode, PlayerState, Vec3};

/// Valores de `EMovementMode` (Engine, conferidos no dump: `Enum Engine.EMovementMode`).
pub mod movement_mode {
    pub const NONE: u8 = 0;
    pub const WALKING: u8 = 1;
    pub const FALLING: u8 = 3;
    pub const SWIMMING: u8 = 4;
    pub const FLYING: u8 = 5;
}

/// Animação de corpo inteiro de um boneco humano.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clip {
    Idle,
    Walk,
    Jog,
    Sprint,
    Fall,
    Swim,
    Cast,
}

impl Clip {
    pub const ALL: [Self; 7] = [
        Self::Idle,
        Self::Walk,
        Self::Jog,
        Self::Sprint,
        Self::Fall,
        Self::Swim,
        Self::Cast,
    ];

    /// Nome do asset (conferido no jogo: estas animações do personagem do jogador ficam sempre
    /// carregadas).
    pub fn asset(self) -> &'static str {
        match self {
            Self::Idle => "Hu_BM_RF_Idle_anm",
            Self::Walk => "Hu_BM_Walk_Loop_Fwd_anm",
            Self::Jog => "Hu_BM_Jog_Loop_Fwd_anm",
            Self::Sprint => "Hu_BM_Sprint_Loop_Fwd_anm",
            Self::Fall => "Hu_BM_Jump_Fall_anm",
            Self::Swim => "Hu_Swim_Idle_anm",
            Self::Cast => "Hu_Cmbt_Atk_Cast_Fwd_Lht_03_anm",
        }
    }
}

/// O que aplicar no boneco neste quadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PuppetMotion {
    /// Velocidade (cm/s) escrita em `MovementComponent.Velocity`.
    pub velocity: Vec3,
    /// Valor de `EMovementMode` escrito em `CharacterMovementComponent.MovementMode`.
    pub movement_mode: u8,
    /// Animação (bonecos humanos) e ritmo dela (1 = normal).
    pub clip: Clip,
    pub rate: f32,
}

impl PuppetMotion {
    /// De pé, parado.
    pub const STILL: Self = Self {
        velocity: Vec3::ZERO,
        movement_mode: movement_mode::WALKING,
        clip: Clip::Idle,
        rate: 1.0,
    };
}

/// Ritmo da animação para os pés acompanharem a velocidade real.
fn rate_for(speed: f32, nominal: f32) -> f32 {
    if speed < 1.0 {
        1.0
    } else {
        (speed / nominal).clamp(0.6, 1.6)
    }
}

/// Velocidades nominais (cm/s) quando o estado não traz velocidade (ex.: entidades).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NominalSpeeds {
    pub walk: f32,
    pub jog: f32,
    pub sprint: f32,
}

impl Default for NominalSpeeds {
    fn default() -> Self {
        Self {
            walk: 150.0,
            jog: 400.0,
            sprint: 650.0,
        }
    }
}

fn mode_for(movement: MovementMode) -> u8 {
    use movement_mode as m;
    match movement {
        MovementMode::Idle | MovementMode::Walk | MovementMode::Jog | MovementMode::Sprint => {
            m::WALKING
        }
        MovementMode::Jump | MovementMode::Fall => m::FALLING,
        MovementMode::Swim => m::SWIMMING,
        MovementMode::Fly | MovementMode::Mounted => m::FLYING,
    }
}

/// Locomoção de um jogador remoto a partir do estado interpolado.
pub fn player_motion(state: &PlayerState, speeds: &NominalSpeeds) -> PuppetMotion {
    let mut velocity = state.velocity;
    if state.movement == MovementMode::Idle {
        velocity = Vec3::new(0.0, 0.0, 0.0);
    } else if velocity.distance(Vec3::ZERO) < 1.0 {
        // Estado sem velocidade (cliente antigo): usa a velocidade nominal na direção do yaw.
        let nominal = match state.movement {
            MovementMode::Walk => speeds.walk,
            MovementMode::Jog => speeds.jog,
            MovementMode::Sprint => speeds.sprint,
            _ => 0.0,
        };
        let yaw = state.rotation.yaw.to_radians();
        velocity = Vec3::new(yaw.cos() * nominal, yaw.sin() * nominal, 0.0);
    }
    let speed = velocity.x.hypot(velocity.y);
    let (clip, nominal) = match state.movement {
        MovementMode::Walk => (Clip::Walk, speeds.walk),
        MovementMode::Jog => (Clip::Jog, speeds.jog),
        MovementMode::Sprint => (Clip::Sprint, speeds.sprint),
        MovementMode::Jump | MovementMode::Fall => (Clip::Fall, speed),
        MovementMode::Swim => (Clip::Swim, speed),
        MovementMode::Idle | MovementMode::Fly | MovementMode::Mounted => (Clip::Idle, speed),
    };
    PuppetMotion {
        velocity,
        movement_mode: mode_for(state.movement),
        clip,
        rate: rate_for(speed, nominal),
    }
}

/// Estima a velocidade de algo que só tem posições (entidades) a partir de amostras
/// sucessivas, com suavização exponencial.
#[derive(Debug, Default, Clone)]
pub struct VelocityEstimator {
    last: Option<(Instant, Vec3)>,
    velocity: Vec3,
}

impl VelocityEstimator {
    /// Fator de suavização (0 = ignora a amostra nova, 1 = sem suavização).
    const SMOOTHING: f32 = 0.35;

    pub fn update(&mut self, at: Instant, position: Vec3) -> Vec3 {
        if let Some((t0, p0)) = self.last {
            let dt = at.saturating_duration_since(t0).as_secs_f32();
            if dt > 0.0001 {
                let raw = Vec3::new(
                    (position.x - p0.x) / dt,
                    (position.y - p0.y) / dt,
                    (position.z - p0.z) / dt,
                );
                // Teleporte (reaparecimento, correção do servidor): não vira velocidade.
                if raw.distance(Vec3::ZERO) > 3_000.0 {
                    self.velocity = Vec3::ZERO;
                } else {
                    self.velocity = self.velocity.lerp(raw, Self::SMOOTHING);
                }
            }
        }
        self.last = Some((at, position));
        self.velocity
    }
}

/// Locomoção de uma entidade (criatura/NPC).
pub fn entity_motion(action: EntityAction, estimated_velocity: Vec3) -> PuppetMotion {
    match action {
        EntityAction::Move | EntityAction::Return => {
            let speeds = NominalSpeeds::default();
            let speed = estimated_velocity.x.hypot(estimated_velocity.y);
            let (clip, nominal) = if speed > (speeds.walk + speeds.jog) / 2.0 {
                (Clip::Jog, speeds.jog)
            } else {
                (Clip::Walk, speeds.walk)
            };
            PuppetMotion {
                velocity: estimated_velocity,
                movement_mode: movement_mode::WALKING,
                clip,
                rate: rate_for(speed, nominal),
            }
        }
        EntityAction::Idle => PuppetMotion::STILL,
        EntityAction::Attack => PuppetMotion {
            clip: Clip::Cast,
            ..PuppetMotion::STILL
        },
        // Parado no lugar (a animação congela) até o servidor retirar o corpo.
        EntityAction::Dead => PuppetMotion {
            movement_mode: movement_mode::NONE,
            rate: 0.0,
            ..PuppetMotion::STILL
        },
    }
}

/// Yaw (graus, convenção do UE: 0 = +X, 90 = +Y) de `from` olhando para `to`. Sem
/// distância horizontal, devolve `fallback`.
pub fn yaw_towards(from: Vec3, to: Vec3, fallback: f32) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    if dx.abs() < 0.01 && dy.abs() < 0.01 {
        return fallback;
    }
    dy.atan2(dx).to_degrees()
}

/// Quaternion `[x, y, z, w]` de uma rotação só em yaw (graus), como `FRotator::Quaternion`
/// do UE com pitch = roll = 0.
pub fn yaw_quat(yaw_degrees: f32) -> [f32; 4] {
    let half = yaw_degrees.to_radians() * 0.5;
    [0.0, 0.0, half.sin(), half.cos()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::Rot3;
    use std::time::Duration;

    #[test]
    fn idle_has_no_velocity_and_air_states_fall() {
        let s = PlayerState {
            velocity: Vec3::new(300.0, 0.0, 0.0),
            movement: MovementMode::Idle,
            ..Default::default()
        };
        let m = player_motion(&s, &NominalSpeeds::default());
        assert_eq!(m.velocity, Vec3::ZERO);
        assert_eq!(m.movement_mode, movement_mode::WALKING);

        let jump = PlayerState {
            velocity: Vec3::new(0.0, 0.0, 400.0),
            movement: MovementMode::Jump,
            ..Default::default()
        };
        assert_eq!(
            player_motion(&jump, &NominalSpeeds::default()).movement_mode,
            movement_mode::FALLING
        );
        let swim = PlayerState {
            movement: MovementMode::Swim,
            ..Default::default()
        };
        assert_eq!(
            player_motion(&swim, &NominalSpeeds::default()).movement_mode,
            movement_mode::SWIMMING
        );
        let broom = PlayerState {
            movement: MovementMode::Fly,
            ..Default::default()
        };
        assert_eq!(
            player_motion(&broom, &NominalSpeeds::default()).movement_mode,
            movement_mode::FLYING
        );
    }

    #[test]
    fn missing_velocity_uses_nominal_speed_along_yaw() {
        let s = PlayerState {
            rotation: Rot3::new(0.0, 90.0, 0.0),
            movement: MovementMode::Jog,
            ..Default::default()
        };
        let m = player_motion(&s, &NominalSpeeds::default());
        assert!(m.velocity.x.abs() < 0.01);
        assert!((m.velocity.y - 400.0).abs() < 0.01);
    }

    #[test]
    fn estimator_smooths_and_ignores_teleports() {
        let t0 = Instant::now();
        let mut e = VelocityEstimator::default();
        assert_eq!(e.update(t0, Vec3::ZERO), Vec3::ZERO);
        let mut v = Vec3::ZERO;
        for i in 1..=20 {
            v = e.update(
                t0 + Duration::from_millis(100 * i),
                Vec3::new(20.0 * i as f32, 0.0, 0.0),
            );
        }
        assert!((v.x - 200.0).abs() < 5.0, "{v:?}");
        let v = e.update(
            t0 + Duration::from_millis(2_100),
            Vec3::new(90_000.0, 0.0, 0.0),
        );
        assert_eq!(v, Vec3::ZERO);
    }

    #[test]
    fn dead_entities_stop() {
        let m = entity_motion(EntityAction::Dead, Vec3::new(100.0, 0.0, 0.0));
        assert_eq!(m.velocity, Vec3::ZERO);
        assert_eq!(m.movement_mode, movement_mode::NONE);
        let m = entity_motion(EntityAction::Move, Vec3::new(100.0, 0.0, 0.0));
        assert_eq!(m.velocity.x, 100.0);
    }

    #[test]
    fn yaw_helpers() {
        let o = Vec3::ZERO;
        assert!((yaw_towards(o, Vec3::new(10.0, 0.0, 0.0), 5.0)).abs() < 1e-3);
        assert!((yaw_towards(o, Vec3::new(0.0, 10.0, 0.0), 5.0) - 90.0).abs() < 1e-3);
        assert_eq!(yaw_towards(o, Vec3::new(0.0, 0.0, 50.0), 5.0), 5.0);
        let q = yaw_quat(180.0);
        assert!(q[2] > 0.999 && q[3].abs() < 1e-3);
        let q = yaw_quat(0.0);
        assert_eq!(q, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn clip_follows_movement_and_speed() {
        let state = |movement, speed| PlayerState {
            velocity: Vec3::new(speed, 0.0, 0.0),
            movement,
            ..Default::default()
        };
        let speeds = NominalSpeeds::default();
        let jog = player_motion(&state(MovementMode::Jog, speeds.jog), &speeds);
        assert_eq!((jog.clip, jog.rate), (Clip::Jog, 1.0));
        let slow = player_motion(&state(MovementMode::Walk, 10.0), &speeds);
        assert_eq!((slow.clip, slow.rate), (Clip::Walk, 0.6));
        let idle = player_motion(&state(MovementMode::Idle, 300.0), &speeds);
        assert_eq!((idle.clip, idle.rate), (Clip::Idle, 1.0));

        let chase = entity_motion(EntityAction::Move, Vec3::new(400.0, 0.0, 0.0));
        assert_eq!(chase.clip, Clip::Jog);
        assert_eq!(entity_motion(EntityAction::Dead, Vec3::ZERO).rate, 0.0);
    }
}
