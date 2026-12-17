//! **Área de interesse**: quem cada jogador recebe a cada tick.
//!
//! Com 1000 jogadores, mandar a posição de todos para todos seria ~1 milhão de entradas por
//! tick. Aqui cada jogador recebe só os `cap` mais próximos dentro de `radius`, usando uma
//! grade espacial (células do tamanho do raio): custo ~O(n · vizinhos) em vez de O(n²).
//! Puro e testado; o mundo chama [`visible`] (jogadores) e usa [`Grid`] para criaturas/NPCs,
//! para a IA achar jogadores perto e para mandar eventos só a quem está por perto.

use std::collections::HashMap;

use hlmp_protocol::Vec3;

type Cell = (i32, i32);

fn cell_of(p: Vec3, size: f32) -> Cell {
    ((p.x / size).floor() as i32, (p.y / size).floor() as i32)
}

/// Grade espacial genérica (plano XY) para consultas por raio.
#[derive(Debug, Clone)]
pub struct Grid<K> {
    size: f32,
    cells: HashMap<Cell, Vec<(K, Vec3)>>,
}

impl<K: Copy + Ord> Grid<K> {
    /// `cell_size` em cm (use algo perto do raio típico das consultas).
    pub fn new(cell_size: f32) -> Self {
        Self {
            size: cell_size.max(1.0),
            cells: HashMap::new(),
        }
    }

    pub fn build(items: impl IntoIterator<Item = (K, Vec3)>, cell_size: f32) -> Self {
        let mut grid = Self::new(cell_size);
        for (k, p) in items {
            grid.insert(k, p);
        }
        grid
    }

    pub fn insert(&mut self, key: K, p: Vec3) {
        if p.is_finite() {
            self.cells
                .entry(cell_of(p, self.size))
                .or_default()
                .push((key, p));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Chama `f(chave, posição, distância²)` para cada item a até `radius` de `center`.
    pub fn for_each_within(&self, center: Vec3, radius: f32, mut f: impl FnMut(K, Vec3, f32)) {
        if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
            return;
        }
        let r2 = radius * radius;
        let mut visit = |bucket: &Vec<(K, Vec3)>| {
            for &(k, q) in bucket {
                let d2 =
                    (q.x - center.x).powi(2) + (q.y - center.y).powi(2) + (q.z - center.z).powi(2);
                if d2 <= r2 {
                    f(k, q, d2);
                }
            }
        };
        let (x0, y0) = cell_of(
            Vec3::new(center.x - radius, center.y - radius, 0.0),
            self.size,
        );
        let (x1, y1) = cell_of(
            Vec3::new(center.x + radius, center.y + radius, 0.0),
            self.size,
        );
        let span = (i64::from(x1) - i64::from(x0) + 1) * (i64::from(y1) - i64::from(y0) + 1);
        if span > self.cells.len() as i64 {
            // Raio enorme perto do número de células ocupadas: mais barato varrer tudo.
            self.cells.values().for_each(visit);
            return;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                if let Some(bucket) = self.cells.get(&(cx, cy)) {
                    visit(bucket);
                }
            }
        }
    }

    /// Itens a até `radius`, do mais perto ao mais longe, no máximo `cap`.
    pub fn nearest_within(&self, center: Vec3, radius: f32, cap: usize) -> Vec<(K, Vec3)> {
        let mut found: Vec<(f32, K, Vec3)> = Vec::new();
        self.for_each_within(center, radius, |k, p, d2| found.push((d2, k, p)));
        // Empate de distância: desempata pela chave, para o resultado não depender da ordem
        // do `HashMap` interno.
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found.truncate(cap);
        found.into_iter().map(|(_, k, p)| (k, p)).collect()
    }

    /// O item mais perto a até `radius` que passa em `accept`.
    pub fn nearest(
        &self,
        center: Vec3,
        radius: f32,
        mut accept: impl FnMut(K) -> bool,
    ) -> Option<(K, Vec3)> {
        let mut best: Option<(f32, K, Vec3)> = None;
        self.for_each_within(center, radius, |k, p, d2| {
            if best.is_none_or(|(b, bk, _)| d2 < b || (d2 == b && k < bk)) && accept(k) {
                best = Some((d2, k, p));
            }
        });
        best.map(|(_, k, p)| (k, p))
    }
}

/// Para cada observador (índice em `positions`), os índices dos outros que ele deve receber,
/// do mais próximo para o mais distante. `None` = posição ainda desconhecida (carregando):
/// esse observador recebe até `cap` jogadores quaisquer e não aparece para ninguém.
pub fn visible(positions: &[Option<Vec3>], radius: f32, cap: usize) -> Vec<Vec<usize>> {
    let radius = radius.max(1.0);
    let r2 = radius * radius;
    let mut grid: HashMap<Cell, Vec<usize>> = HashMap::new();
    for (i, p) in positions.iter().enumerate() {
        if let Some(p) = p {
            grid.entry(cell_of(*p, radius)).or_default().push(i);
        }
    }
    let known: Vec<usize> = (0..positions.len())
        .filter(|&i| positions[i].is_some())
        .collect();

    positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let Some(p) = p else {
                return known
                    .iter()
                    .copied()
                    .filter(|&j| j != i)
                    .take(cap)
                    .collect();
            };
            let (cx, cy) = cell_of(*p, radius);
            let mut near: Vec<(f32, usize)> = Vec::new();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let Some(bucket) = grid.get(&(cx + dx, cy + dy)) else {
                        continue;
                    };
                    for &j in bucket {
                        if j == i {
                            continue;
                        }
                        if let Some(q) = positions[j] {
                            let d2 =
                                (q.x - p.x).powi(2) + (q.y - p.y).powi(2) + (q.z - p.z).powi(2);
                            if d2 <= r2 {
                                near.push((d2, j));
                            }
                        }
                    }
                }
            }
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(cap);
            near.into_iter().map(|(_, j)| j).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Option<Vec3> {
        Some(Vec3::new(x, y, 0.0))
    }

    #[test]
    fn only_nearby_and_nearest_first() {
        let pos = [
            at(0.0, 0.0),
            at(500.0, 0.0),
            at(100.0, 0.0),
            at(50_000.0, 0.0),
        ];
        let v = visible(&pos, 1000.0, 10);
        assert_eq!(v[0], [2, 1]);
        assert_eq!(v[3], Vec::<usize>::new(), "longe de todos");
        assert!(!v[1].contains(&3));
    }

    #[test]
    fn crosses_cell_borders_and_respects_cap() {
        // Vizinhos em células diferentes (borda em x = 1000).
        let pos = [
            at(999.0, 0.0),
            at(1001.0, 0.0),
            at(1002.0, 1.0),
            at(998.0, -1.0),
        ];
        let v = visible(&pos, 1000.0, 2);
        assert_eq!(v[0].len(), 2);
        assert_eq!(v[0], [3, 1]);
    }

    #[test]
    fn loading_players_get_some_and_are_hidden() {
        let pos = [None, at(0.0, 0.0), at(10.0, 0.0)];
        let v = visible(&pos, 1000.0, 1);
        assert_eq!(v[0], [1]);
        assert_eq!(v[1], [2], "quem carrega não aparece");
    }

    #[test]
    fn grid_queries() {
        let grid = Grid::build(
            [
                (1u32, Vec3::new(0.0, 0.0, 0.0)),
                (2, Vec3::new(900.0, 0.0, 0.0)),
                (3, Vec3::new(1100.0, 0.0, 0.0)),
                (4, Vec3::new(-50_000.0, 0.0, 0.0)),
            ],
            1000.0,
        );
        let near = grid.nearest_within(Vec3::new(1000.0, 0.0, 0.0), 200.0, 10);
        let ids: Vec<u32> = near.iter().map(|(k, _)| *k).collect();
        assert_eq!(ids, [2, 3]);
        assert_eq!(
            grid.nearest(Vec3::ZERO, 2000.0, |k| k != 1).map(|(k, _)| k),
            Some(2)
        );
        assert_eq!(grid.nearest(Vec3::ZERO, 10.0, |k| k != 1), None);
        let mut all = Vec::new();
        grid.for_each_within(Vec3::ZERO, 1e9, |k, _, _| all.push(k));
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4], "raio gigante varre tudo");
        assert_eq!(grid.nearest_within(Vec3::ZERO, 2000.0, 1).len(), 1);
        let mut none = 0;
        grid.for_each_within(Vec3::new(f32::NAN, 0.0, 0.0), 10.0, |_, _, _| none += 1);
        assert_eq!(none, 0);
    }

    #[test]
    fn thousand_players_scale() {
        // 1000 jogadores espalhados num quadrado de 100 km: cada um vê poucos.
        let pos: Vec<Option<Vec3>> = (0..1000)
            .map(|i| at((i % 32) as f32 * 3000.0, (i / 32) as f32 * 3000.0))
            .collect();
        let v = visible(&pos, 20_000.0, 64);
        assert!(v.iter().all(|s| s.len() <= 64));
        assert!(v.iter().any(|s| s.len() == 64));
    }
}
