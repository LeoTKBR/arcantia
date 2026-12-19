//! Índice de **áreas** (teleportes, pontos de viagem, zonas) para responder, a cada passada, "em
//! que áreas este ponto pode estar?" sem testar todas.
//!
//! Cada área entra pelo círculo que a envolve (no plano XY) em todas as células que ele toca. Áreas
//! enormes (mais de [`MAX_CELLS_PER_AREA`] células) ficam numa lista à parte, consultada sempre. O
//! teste exato (caixa girada, distância em 3D) é de quem consulta. Puro e testado.

use std::collections::HashMap;

use arcantia_protocol::Vec3;

/// Lado da célula (cm). Teleportes e pontos de viagem têm raios de metros; zonas, de dezenas.
pub const AREA_CELL_CM: f32 = 5_000.0;
/// Acima disso, a área vai para a lista das que são sempre consultadas.
pub const MAX_CELLS_PER_AREA: i64 = 64;

type Cell = (i32, i32);

fn cell_of(x: f32, y: f32, size: f32) -> Cell {
    ((x / size).floor() as i32, (y / size).floor() as i32)
}

/// Áreas indexadas por célula; `K` identifica a área para quem consulta (normalmente um índice).
#[derive(Debug, Clone)]
pub struct AreaIndex<K> {
    size: f32,
    cells: HashMap<Cell, Vec<usize>>,
    /// Áreas grandes demais para a grade.
    wide: Vec<usize>,
    areas: Vec<(K, Vec3, f32)>,
}

impl<K> Default for AreaIndex<K> {
    fn default() -> Self {
        Self {
            size: AREA_CELL_CM,
            cells: HashMap::new(),
            wide: Vec::new(),
            areas: Vec::new(),
        }
    }
}

impl<K: Copy> AreaIndex<K> {
    /// `areas`: (chave, centro, raio do círculo que envolve a área no plano).
    pub fn build(areas: impl IntoIterator<Item = (K, Vec3, f32)>, cell_size: f32) -> Self {
        let mut index = Self {
            size: cell_size.max(1.0),
            ..Self::default()
        };
        for (key, center, radius) in areas {
            if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
                continue;
            }
            let slot = index.areas.len();
            index.areas.push((key, center, radius));
            let (x0, y0) = cell_of(center.x - radius, center.y - radius, index.size);
            let (x1, y1) = cell_of(center.x + radius, center.y + radius, index.size);
            let span = (i64::from(x1) - i64::from(x0) + 1) * (i64::from(y1) - i64::from(y0) + 1);
            if span > MAX_CELLS_PER_AREA {
                index.wide.push(slot);
                continue;
            }
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    index.cells.entry((cx, cy)).or_default().push(slot);
                }
            }
        }
        index
    }

    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    pub fn len(&self) -> usize {
        self.areas.len()
    }

    /// Chama `f(chave)` para cada área cujo círculo envolvente (no plano) contém `p`: primeiro as da
    /// célula (na ordem em que foram indexadas), depois as enormes. Cada área aparece uma vez (uma
    /// área enorme não entra nas células). Não aloca: roda a ~10 Hz para cada jogador.
    pub fn candidates(&self, p: Vec3, mut f: impl FnMut(K)) {
        if self.areas.is_empty() || !p.is_finite() {
            return;
        }
        let cell = self.cells.get(&cell_of(p.x, p.y, self.size));
        for &slot in cell.into_iter().flatten().chain(self.wide.iter()) {
            let (key, center, radius) = self.areas[slot];
            let (dx, dy) = (p.x - center.x, p.y - center.y);
            if dx * dx + dy * dy <= radius * radius {
                f(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    #[test]
    fn finds_areas_across_cells_and_huge_ones() {
        let index = AreaIndex::build(
            [
                (1u32, at(0.0, 0.0), 100.0),
                // Atravessa a borda da célula em x = 1000.
                (2, at(990.0, 0.0), 50.0),
                // Enorme: vai para a lista de sempre.
                (3, at(0.0, 0.0), 1_000_000.0),
                (4, at(f32::NAN, 0.0), 10.0),
            ],
            1000.0,
        );
        assert_eq!(index.len(), 3, "área com centro inválido fica de fora");
        let found = |p| {
            let mut out = Vec::new();
            index.candidates(p, |k| out.push(k));
            out
        };
        assert_eq!(found(at(10.0, 10.0)), [1, 3]);
        assert_eq!(found(at(1020.0, 0.0)), [2, 3]);
        assert_eq!(found(at(500_000.0, 0.0)), [3]);
        assert!(found(at(f32::NAN, 0.0)).is_empty());
    }
}
