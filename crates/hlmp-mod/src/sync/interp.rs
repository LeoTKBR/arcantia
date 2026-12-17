//! Buffer de interpolação de estados remotos (jogadores e entidades).
//!
//! Genérico sobre [`Interpolate`]: o mesmo buffer serve ao `PlayerState` (datagrama
//! `Snapshot`) e ao `EntityState` (datagrama `Entities`).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use hlmp_protocol::{EntityAction, EntityState, PlayerState, Rot3};

/// Quantos estados manter (a 20–30 Hz, ~1 s de histórico).
const CAPACITY: usize = 32;
/// Por quanto tempo extrapolar além do último estado antes de "congelar".
pub const MAX_EXTRAPOLATION: Duration = Duration::from_millis(250);

/// Estado que pode ser interpolado entre duas amostras.
pub trait Interpolate: Copy {
    /// Estado entre `self` (alpha = 0) e `next` (alpha = 1).
    fn interpolate(&self, next: &Self, alpha: f32) -> Self;

    /// Estado `secs` segundos depois de `self` (padrão: parado).
    fn extrapolate(&self, _secs: f32) -> Self {
        *self
    }
}

impl Interpolate for PlayerState {
    fn interpolate(&self, next: &Self, alpha: f32) -> Self {
        PlayerState {
            position: self.position.lerp(next.position, alpha),
            rotation: self.rotation.lerp(next.rotation, alpha),
            velocity: self.velocity.lerp(next.velocity, alpha),
            // Estados discretos: troca na metade do intervalo.
            movement: if alpha < 0.5 {
                self.movement
            } else {
                next.movement
            },
            flags: if alpha < 0.5 { self.flags } else { next.flags },
            seq: next.seq,
        }
    }

    fn extrapolate(&self, secs: f32) -> Self {
        let mut out = *self;
        out.position.x += self.velocity.x * secs;
        out.position.y += self.velocity.y * secs;
        out.position.z += self.velocity.z * secs;
        out
    }
}

impl Interpolate for EntityState {
    fn interpolate(&self, next: &Self, alpha: f32) -> Self {
        let yaw = Rot3::new(0.0, self.yaw, 0.0)
            .lerp(Rot3::new(0.0, next.yaw, 0.0), alpha)
            .yaw;
        EntityState {
            entity: next.entity,
            position: self.position.lerp(next.position, alpha),
            yaw,
            action: if alpha < 0.5 && next.action != EntityAction::Dead {
                self.action
            } else {
                next.action
            },
        }
    }
}

/// Estados recebidos com o instante de chegada e um número de ordem (seq do cliente ou
/// tick do servidor). Estados fora de ordem são descartados.
#[derive(Debug)]
pub struct InterpBuffer<T> {
    states: VecDeque<(Instant, u64, T)>,
}

impl<T> Default for InterpBuffer<T> {
    fn default() -> Self {
        Self {
            states: VecDeque::new(),
        }
    }
}

impl<T: Interpolate> InterpBuffer<T> {
    /// Adiciona um estado recebido em `at`. Estados com ordem antiga (≤ última) são descartados.
    pub fn push(&mut self, at: Instant, order: u64, state: T) {
        if self
            .states
            .back()
            .is_some_and(|(_, last, _)| *last >= order)
        {
            return;
        }
        if self.states.len() == CAPACITY {
            self.states.pop_front();
        }
        self.states.push_back((at, order, state));
    }

    pub fn latest(&self) -> Option<&T> {
        self.states.back().map(|(_, _, s)| s)
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    /// Estado em `t`: interpolado entre os dois estados vizinhos; antes do primeiro, o
    /// primeiro; depois do último, extrapolado por até [`MAX_EXTRAPOLATION`].
    pub fn sample(&self, t: Instant) -> Option<T> {
        let (first_t, _, first) = self.states.front()?;
        if t <= *first_t {
            return Some(*first);
        }
        for i in 1..self.states.len() {
            let (t0, _, s0) = &self.states[i - 1];
            let (t1, _, s1) = &self.states[i];
            if t <= *t1 {
                let span = t1.duration_since(*t0).as_secs_f32();
                let alpha = if span > 0.0 {
                    t.duration_since(*t0).as_secs_f32() / span
                } else {
                    1.0
                };
                return Some(s0.interpolate(s1, alpha));
            }
        }
        let (last_t, _, last) = self.states.back()?;
        let ahead = t
            .duration_since(*last_t)
            .min(MAX_EXTRAPOLATION)
            .as_secs_f32();
        Some(last.extrapolate(ahead))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlmp_protocol::Vec3;

    fn state(seq: u32, x: f32, vx: f32) -> PlayerState {
        PlayerState {
            seq,
            position: Vec3::new(x, 0.0, 0.0),
            velocity: Vec3::new(vx, 0.0, 0.0),
            ..Default::default()
        }
    }

    fn push(b: &mut InterpBuffer<PlayerState>, at: Instant, s: PlayerState) {
        b.push(at, u64::from(s.seq), s);
    }

    #[test]
    fn interpolates_between_states() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        push(&mut b, t0, state(1, 0.0, 0.0));
        push(
            &mut b,
            t0 + Duration::from_millis(100),
            state(2, 100.0, 0.0),
        );
        let mid = b.sample(t0 + Duration::from_millis(50)).unwrap();
        assert!((mid.position.x - 50.0).abs() < 0.01);
    }

    #[test]
    fn ignores_out_of_order() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        push(&mut b, t0, state(5, 0.0, 0.0));
        push(&mut b, t0, state(4, 999.0, 0.0));
        assert_eq!(b.latest().unwrap().seq, 5);
        assert_eq!(b.len(), 1);
    }

    #[test]
    fn extrapolation_is_capped() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        push(&mut b, t0, state(1, 0.0, 100.0)); // 100 cm/s
        let far = b.sample(t0 + Duration::from_secs(10)).unwrap();
        assert!(
            (far.position.x - 25.0).abs() < 0.01,
            "x = {}",
            far.position.x
        );
    }

    #[test]
    fn empty_buffer_has_no_sample() {
        assert!(
            InterpBuffer::<PlayerState>::default()
                .sample(Instant::now())
                .is_none()
        );
    }

    #[test]
    fn capacity_is_bounded() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        for i in 0..100 {
            push(
                &mut b,
                t0 + Duration::from_millis(i),
                state(i as u32 + 1, 0.0, 0.0),
            );
        }
        assert_eq!(b.len(), CAPACITY);
    }

    #[test]
    fn entity_yaw_takes_shortest_arc_and_does_not_extrapolate() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        let e = |yaw: f32, x: f32| EntityState {
            entity: 7,
            position: Vec3::new(x, 0.0, 0.0),
            yaw,
            action: EntityAction::Move,
        };
        b.push(t0, 1, e(350.0, 0.0));
        b.push(t0 + Duration::from_millis(100), 2, e(10.0, 100.0));
        let mid = b.sample(t0 + Duration::from_millis(50)).unwrap();
        assert!(
            (mid.yaw - 360.0).abs() < 0.01 || mid.yaw.abs() < 0.01,
            "{}",
            mid.yaw
        );
        let after = b.sample(t0 + Duration::from_secs(5)).unwrap();
        assert!((after.position.x - 100.0).abs() < 0.01);
    }

    #[test]
    fn death_is_applied_immediately() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        let e = |action| EntityState {
            entity: 1,
            position: Vec3::ZERO,
            yaw: 0.0,
            action,
        };
        b.push(t0, 1, e(EntityAction::Attack));
        b.push(t0 + Duration::from_millis(100), 2, e(EntityAction::Dead));
        let s = b.sample(t0 + Duration::from_millis(10)).unwrap();
        assert_eq!(s.action, EntityAction::Dead);
    }
}
