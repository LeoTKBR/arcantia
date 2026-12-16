//! Tipos matemáticos de rede.
//!
//! Espelham `FVector`/`FRotator` do Unreal Engine 4 usado pelo Hogwarts Legacy
//! (componentes `f32`, unidades em centímetros e graus). São independentes do SDK para
//! que o servidor não precise conhecer o layout de memória do jogo.

use serde::{Deserialize, Serialize};

/// Vetor 3D em unidades do Unreal (1 unidade = 1 cm).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }

    pub fn distance(self, other: Self) -> f32 {
        let (dx, dy, dz) = (other.x - self.x, other.y - self.y, other.z - self.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// Rotação em graus (convenção do `FRotator`: pitch, yaw, roll).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Rot3 {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

impl Rot3 {
    pub const fn new(pitch: f32, yaw: f32, roll: f32) -> Self {
        Self { pitch, yaw, roll }
    }

    /// Interpola pelo menor arco em cada eixo (evita girar 350° em vez de -10°).
    pub fn lerp(self, other: Self, t: f32) -> Self {
        fn angle(a: f32, b: f32, t: f32) -> f32 {
            let delta = (b - a + 180.0).rem_euclid(360.0) - 180.0;
            a + delta * t
        }
        Self {
            pitch: angle(self.pitch, other.pitch, t),
            yaw: angle(self.yaw, other.yaw, t),
            roll: angle(self.roll, other.roll, t),
        }
    }

    pub fn is_finite(self) -> bool {
        self.pitch.is_finite() && self.yaw.is_finite() && self.roll.is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rot_lerp_takes_shortest_arc() {
        let a = Rot3::new(0.0, 170.0, 0.0);
        let b = Rot3::new(0.0, -170.0, 0.0);
        let mid = a.lerp(b, 0.5);
        assert!((mid.yaw - 180.0).abs() < 1e-3, "yaw = {}", mid.yaw);
    }

    #[test]
    fn vec_lerp_endpoints() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(10.0, -20.0, 30.0);
        assert_eq!(a.lerp(b, 0.0), a);
        assert_eq!(a.lerp(b, 1.0), b);
    }
}
