//! Buffer de interpolação de estados de um jogador remoto.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use hlmp_protocol::PlayerState;

/// Quantos estados manter (a 20–30 Hz, ~1 s de histórico).
const CAPACITY: usize = 32;
/// Por quanto tempo extrapolar além do último estado antes de "congelar".
const MAX_EXTRAPOLATION: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub struct InterpBuffer {
    states: VecDeque<(Instant, PlayerState)>,
}

impl InterpBuffer {
    /// Adiciona um estado recebido em `at`. Estados com `seq` antigo são descartados.
    pub fn push(&mut self, at: Instant, state: PlayerState) {
        if self
            .states
            .back()
            .is_some_and(|(_, last)| last.seq >= state.seq)
        {
            return;
        }
        if self.states.len() == CAPACITY {
            self.states.pop_front();
        }
        self.states.push_back((at, state));
    }

    pub fn latest(&self) -> Option<&PlayerState> {
        self.states.back().map(|(_, s)| s)
    }

    /// Estado em `t`: interpolado entre os dois estados vizinhos; antes do primeiro, o
    /// primeiro; depois do último, extrapolado pela velocidade por até [`MAX_EXTRAPOLATION`].
    pub fn sample(&self, t: Instant) -> Option<PlayerState> {
        let (first_t, first) = self.states.front()?;
        if t <= *first_t {
            return Some(*first);
        }
        for pair in self.states.iter().collect::<Vec<_>>().windows(2) {
            let (t0, s0) = pair[0];
            let (t1, s1) = pair[1];
            if t <= *t1 {
                let span = t1.duration_since(*t0).as_secs_f32();
                let alpha = if span > 0.0 {
                    t.duration_since(*t0).as_secs_f32() / span
                } else {
                    1.0
                };
                return Some(PlayerState {
                    position: s0.position.lerp(s1.position, alpha),
                    rotation: s0.rotation.lerp(s1.rotation, alpha),
                    velocity: s0.velocity.lerp(s1.velocity, alpha),
                    // Estados discretos: troca na metade do intervalo.
                    movement: if alpha < 0.5 {
                        s0.movement
                    } else {
                        s1.movement
                    },
                    flags: if alpha < 0.5 { s0.flags } else { s1.flags },
                    seq: s1.seq,
                });
            }
        }
        let (last_t, last) = self.states.back()?;
        let ahead = t
            .duration_since(*last_t)
            .min(MAX_EXTRAPOLATION)
            .as_secs_f32();
        let mut out = *last;
        out.position.x += last.velocity.x * ahead;
        out.position.y += last.velocity.y * ahead;
        out.position.z += last.velocity.z * ahead;
        Some(out)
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

    #[test]
    fn interpolates_between_states() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        b.push(t0, state(1, 0.0, 0.0));
        b.push(t0 + Duration::from_millis(100), state(2, 100.0, 0.0));
        let mid = b.sample(t0 + Duration::from_millis(50)).unwrap();
        assert!((mid.position.x - 50.0).abs() < 0.01);
    }

    #[test]
    fn ignores_out_of_order() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        b.push(t0, state(5, 0.0, 0.0));
        b.push(t0, state(4, 999.0, 0.0));
        assert_eq!(b.latest().unwrap().seq, 5);
    }

    #[test]
    fn extrapolation_is_capped() {
        let t0 = Instant::now();
        let mut b = InterpBuffer::default();
        b.push(t0, state(1, 0.0, 100.0)); // 100 cm/s
        let far = b.sample(t0 + Duration::from_secs(10)).unwrap();
        assert!(
            (far.position.x - 25.0).abs() < 0.01,
            "x = {}",
            far.position.x
        );
    }

    #[test]
    fn empty_buffer_has_no_sample() {
        assert!(InterpBuffer::default().sample(Instant::now()).is_none());
    }
}
