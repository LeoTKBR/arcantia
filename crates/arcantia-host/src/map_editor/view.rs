//! Câmera do canvas 2D (vista de cima do plano X/Y do Unreal), grade e encaixe.
//!
//! Convenção da tela: **+X para a direita, +Y para baixo** (como a vista "Top" do editor do
//! Unreal). Com isso o giro (yaw) cresce no sentido horário na tela: yaw 0 aponta para a
//! direita, 90 para baixo. Mundo em cm; a interface mostra metros.

/// Menor zoom (px por cm): 1 px = 2 km.
pub const ZOOM_MIN: f32 = 1.0 / 200_000.0;
/// Maior zoom (px por cm): 1 px = 2 mm.
pub const ZOOM_MAX: f32 = 5.0;

/// Câmera: o ponto do mundo no centro do canvas e o zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Ponto do mundo (cm) no centro do canvas.
    pub center: [f32; 2],
    /// Pixels por cm.
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        // 1 px = 1 m: dá para ver uns 800 m de cara.
        Self {
            center: [0.0, 0.0],
            zoom: 0.01,
        }
    }
}

impl View {
    /// Mundo (cm) → tela (px), com `origin` = centro do canvas na tela.
    pub fn to_screen(self, origin: [f32; 2], world: [f32; 2]) -> [f32; 2] {
        [
            origin[0] + (world[0] - self.center[0]) * self.zoom,
            origin[1] + (world[1] - self.center[1]) * self.zoom,
        ]
    }

    /// Tela (px) → mundo (cm).
    pub fn to_world(self, origin: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
        [
            self.center[0] + (screen[0] - origin[0]) / self.zoom,
            self.center[1] + (screen[1] - origin[1]) / self.zoom,
        ]
    }

    /// Arrasta a vista `delta` pixels (o mundo acompanha o mouse).
    pub fn pan(&mut self, delta: [f32; 2]) {
        self.center[0] -= delta[0] / self.zoom;
        self.center[1] -= delta[1] / self.zoom;
    }

    /// Multiplica o zoom mantendo parado o ponto do mundo sob `cursor`.
    pub fn zoom_at(&mut self, origin: [f32; 2], cursor: [f32; 2], factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.to_world(origin, cursor);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let moved = self.to_world(origin, cursor);
        self.center[0] += anchor[0] - moved[0];
        self.center[1] += anchor[1] - moved[1];
    }

    /// Enquadra o retângulo do mundo `[min, max]` num canvas de `size` px (com folga).
    pub fn fit(&mut self, min: [f32; 2], max: [f32; 2], size: [f32; 2]) {
        self.center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
        let w = (max[0] - min[0]).max(1000.0);
        let h = (max[1] - min[1]).max(1000.0);
        let zoom = (size[0] / w).min(size[1] / h) * 0.8;
        if zoom.is_finite() && zoom > 0.0 {
            self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        }
    }

    /// Passo da grade (cm): 1, 2 ou 5 × 10ⁿ metros (ou centímetros), com pelo menos
    /// `min_px` pixels entre linhas.
    pub fn grid_step(&self, min_px: f32) -> f32 {
        let wanted = min_px / self.zoom;
        let mut step = 1.0_f32;
        loop {
            for m in [1.0, 2.0, 5.0] {
                if step * m >= wanted {
                    return step * m;
                }
            }
            step *= 10.0;
        }
    }
}

/// Encaixa `v` no múltiplo de `step` mais próximo (`step <= 0` = sem encaixe).
pub fn snap(v: f32, step: f32) -> f32 {
    if step > 0.0 && step.is_finite() {
        (v / step).round() * step
    } else {
        v
    }
}

/// Encaixa X e Y (a altura fica como está).
pub fn snap_point(p: [f32; 3], step: f32) -> [f32; 3] {
    [snap(p[0], step), snap(p[1], step), p[2]]
}

/// Encaixa um giro em passos de `step` graus.
pub fn snap_angle(deg: f32, step: f32) -> f32 {
    snap(deg, step)
}

/// Distância no plano (cm).
pub fn distance2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Giro (graus) da direção de `from` para `to` no plano.
pub fn yaw_towards(from: [f32; 2], to: [f32; 2]) -> f32 {
    (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees()
}

/// Ponto a `length` de `from` na direção `yaw` (graus).
pub fn along(from: [f32; 2], yaw: f32, length: f32) -> [f32; 2] {
    let r = yaw.to_radians();
    [from[0] + r.cos() * length, from[1] + r.sin() * length]
}

/// Texto curto de uma distância em cm ("850 m", "3,2 km", "45 cm").
pub fn format_distance(cm: f32) -> String {
    let m = cm / 100.0;
    if m.abs() >= 1000.0 {
        format!("{:.2} km", m / 1000.0).replace('.', ",")
    } else if m.abs() >= 1.0 {
        format!("{m:.1} m").replace('.', ",")
    } else {
        format!("{cm:.0} cm")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05
    }

    #[test]
    fn screen_and_world_roundtrip_with_zoom_and_pan() {
        let origin = [400.0, 300.0];
        let mut view = View {
            center: [12_345.0, -6_789.0],
            zoom: 0.02,
        };
        let world = [15_000.0, -5_000.0];
        let screen = view.to_screen(origin, world);
        assert!(close(view.to_world(origin, screen), world));
        // +X para a direita, +Y para baixo.
        assert!(screen[0] > origin[0] && screen[1] > origin[1]);

        // O ponto sob o cursor fica parado ao dar zoom.
        let cursor = [620.0, 110.0];
        let under = view.to_world(origin, cursor);
        view.zoom_at(origin, cursor, 3.0);
        assert!((view.zoom - 0.06).abs() < 1e-6);
        assert!(close(view.to_world(origin, cursor), under));
        view.zoom_at(origin, cursor, 0.25);
        assert!(close(view.to_world(origin, cursor), under));

        // Arrastar 100 px move o mundo junto com o mouse.
        let before = view.to_screen(origin, world);
        view.pan([100.0, -40.0]);
        let after = view.to_screen(origin, world);
        assert!(close(
            [after[0] - before[0], after[1] - before[1]],
            [100.0, -40.0]
        ));

        // Zoom fica dentro dos limites.
        view.zoom_at(origin, cursor, 1e12);
        assert_eq!(view.zoom, ZOOM_MAX);
    }

    #[test]
    fn snapping_and_grid() {
        assert_eq!(snap(149.0, 100.0), 100.0);
        assert_eq!(snap(151.0, 100.0), 200.0);
        assert_eq!(snap(-151.0, 100.0), -200.0);
        assert_eq!(snap(123.4, 0.0), 123.4);
        assert_eq!(snap_point([260.0, -40.0, 77.0], 50.0), [250.0, -50.0, 77.0]);
        assert_eq!(snap_angle(52.0, 15.0), 45.0);

        let view = View {
            center: [0.0; 2],
            zoom: 0.01,
        };
        // 40 px a 0,01 px/cm = 4000 cm → 5000 cm (50 m).
        assert_eq!(view.grid_step(40.0), 5000.0);
        let near = View { zoom: 1.0, ..view };
        assert_eq!(near.grid_step(40.0), 50.0);
    }

    #[test]
    fn angles_and_distances() {
        assert!((yaw_towards([0.0, 0.0], [0.0, 10.0]) - 90.0).abs() < 1e-4);
        let p = along([0.0, 0.0], 90.0, 10.0);
        assert!(close(p, [0.0, 10.0]));
        assert_eq!(distance2([0.0, 0.0], [300.0, 400.0]), 500.0);
        assert_eq!(format_distance(85_000.0), "850,0 m");
        assert_eq!(format_distance(320_000.0), "3,20 km");
        assert_eq!(format_distance(45.0), "45 cm");
    }
}
