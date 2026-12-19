//! Calibração da imagem de fundo por dois pontos.
//!
//! O dono clica em dois lugares da imagem e diz a coordenada do mundo de cada um. Isso define uma
//! semelhança (escala, giro e deslocamento; espelhada se a imagem estiver invertida) entre os
//! pixels da imagem e o plano X/Y do mundo, em números complexos: `mundo = a · img + b`.

use serde::{Deserialize, Serialize};

/// Os dois pares de pontos (pixels da imagem original ↔ mundo em cm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    pub image: [[f32; 2]; 2],
    pub world: [[f32; 2]; 2],
    /// A imagem está espelhada em relação ao mundo (ex.: Y para cima).
    #[serde(default)]
    pub mirror: bool,
}

impl Calibration {
    /// Sem calibração: 1 px da imagem = 1 m, canto superior esquerdo na origem.
    pub fn identity_meters() -> Self {
        Self {
            image: [[0.0, 0.0], [1.0, 0.0]],
            world: [[0.0, 0.0], [100.0, 0.0]],
            mirror: false,
        }
    }

    /// A transformação, se os dois pontos forem diferentes nos dois lados.
    pub fn transform(&self) -> Option<Similarity> {
        let z1 = self.img(0);
        let z2 = self.img(1);
        let w1 = c(self.world[0]);
        let w2 = c(self.world[1]);
        let dz = sub(z2, z1);
        let dw = sub(w2, w1);
        if norm(dz) < 1e-9 || norm(dw) < 1e-9 {
            return None;
        }
        let a = div(dw, dz);
        let b = sub(w1, mul(a, z1));
        let all_finite = [a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite());
        all_finite.then_some(Similarity {
            a,
            b,
            mirror: self.mirror,
        })
    }

    fn img(&self, i: usize) -> (f64, f64) {
        let p = c(self.image[i]);
        if self.mirror { (p.0, -p.1) } else { p }
    }
}

/// `mundo = a · img + b` (complexos, em f64), com `img` espelhada se `mirror`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    a: (f64, f64),
    b: (f64, f64),
    mirror: bool,
}

impl Similarity {
    pub fn to_world(self, image: [f32; 2]) -> [f32; 2] {
        let mut z = c(image);
        if self.mirror {
            z.1 = -z.1;
        }
        let w = add(mul(self.a, z), self.b);
        [w.0 as f32, w.1 as f32]
    }

    pub fn to_image(self, world: [f32; 2]) -> [f32; 2] {
        let mut z = div(sub(c(world), self.b), self.a);
        if self.mirror {
            z.1 = -z.1;
        }
        [z.0 as f32, z.1 as f32]
    }

    /// Centímetros do mundo por pixel da imagem.
    pub fn cm_per_pixel(&self) -> f32 {
        norm(self.a) as f32
    }
}

fn c(p: [f32; 2]) -> (f64, f64) {
    (f64::from(p[0]), f64::from(p[1]))
}
fn add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}
fn mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}
fn norm(a: (f64, f64)) -> f64 {
    a.0.hypot(a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5
    }

    #[test]
    fn two_points_define_scale_rotation_and_offset() {
        // Imagem 4096 px girada 90° em relação ao mundo, 50 cm por pixel.
        let cal = Calibration {
            image: [[100.0, 200.0], [1100.0, 200.0]],
            world: [[-30_000.0, 10_000.0], [-30_000.0, 60_000.0]],
            mirror: false,
        };
        let t = cal.transform().unwrap();
        assert!(close(t.to_world([100.0, 200.0]), [-30_000.0, 10_000.0]));
        assert!(close(t.to_world([1100.0, 200.0]), [-30_000.0, 60_000.0]));
        assert!((t.cm_per_pixel() - 50.0).abs() < 1e-3);
        // Um terceiro ponto segue a mesma regra, e a volta dá o pixel de novo.
        let w = t.to_world([100.0, 1200.0]);
        assert!(close(w, [-80_000.0, 10_000.0]), "{w:?}");
        assert!(close(t.to_image(w), [100.0, 1200.0]));

        // Espelhada: o terceiro ponto cai do outro lado.
        let m = Calibration {
            mirror: true,
            ..cal
        }
        .transform()
        .unwrap();
        assert!(close(m.to_world([100.0, 200.0]), [-30_000.0, 10_000.0]));
        assert!(close(m.to_world([1100.0, 200.0]), [-30_000.0, 60_000.0]));
        assert!(close(m.to_world([100.0, 1200.0]), [20_000.0, 10_000.0]));
        assert!(close(m.to_image([20_000.0, 10_000.0]), [100.0, 1200.0]));

        // Pontos repetidos não calibram.
        let bad = Calibration {
            image: [[5.0, 5.0], [5.0, 5.0]],
            ..cal
        };
        assert!(bad.transform().is_none());
        let id = Calibration::identity_meters().transform().unwrap();
        assert!(close(id.to_world([3.0, 4.0]), [300.0, 400.0]));
    }
}
