//! **Área de interesse**: quem cada jogador recebe a cada tick.
//!
//! Com 1000 jogadores, mandar a posição de todos para todos seria ~1 milhão de entradas por
//! tick. Aqui cada jogador recebe só os `cap` mais próximos dentro de `radius`, usando uma
//! grade espacial (células do tamanho do raio): custo ~O(n · vizinhos) em vez de O(n²).
//! Puro e testado; o mundo usa [`Visibility`] (jogadores) e usa [`Grid`] para criaturas/NPCs,
//! para a IA achar jogadores perto e para mandar eventos só a quem está por perto.

use std::collections::HashMap;

use arcantia_protocol::Vec3;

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

/// Folga da área de interesse das entidades: quem já é conhecido só sai depois do
/// `cap + sticky_margin(cap)`-ésimo mais perto.
pub fn sticky_margin(cap: usize) -> usize {
    (cap / 4).max(4)
}

/// Os até `cap` itens a mostrar, com margem para quem já é conhecido. `ranked` = os mais perto
/// dentro do raio, em ordem, até `cap + margin`. Quem já é conhecido fica enquanto estiver em
/// `ranked`; quem é novo só entra entre os `cap` mais perto, numa vaga livre ou no lugar do
/// conhecido mais longe que já passou dos `cap` e está pelo menos `margin` posições atrás dele.
/// Sem a margem, numa área lotada o "64º mais perto" muda a cada recálculo, e cada troca custa um
/// `EntitiesSpawned` e um `EntitiesDespawned`.
pub fn sticky_nearest<K: Copy>(
    ranked: &[K],
    known: impl Fn(K) -> bool,
    cap: usize,
    margin: usize,
) -> Vec<K> {
    // (posição em `ranked`, item)
    let mut out: Vec<(usize, K)> = ranked
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, k)| known(k))
        .take(cap)
        .collect();
    for (rank, k) in ranked.iter().copied().enumerate().take(cap) {
        if known(k) {
            continue;
        }
        if out.len() < cap {
            out.push((rank, k));
            continue;
        }
        // Sem vaga: sai o conhecido mais longe, se já passou dos `cap` e está bem atrás do novo.
        let farthest = out
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r >= cap && *r >= rank + margin)
            .max_by_key(|(_, (r, _))| *r)
            .map(|(i, _)| i);
        match farthest {
            Some(i) => out[i] = (rank, k),
            None => break,
        }
    }
    out.sort_unstable_by_key(|&(rank, _)| rank);
    out.into_iter().map(|(_, k)| k).collect()
}

/// Para cada observador (índice em `positions`), os índices dos outros que ele deve receber,
/// do mais próximo para o mais distante. `None` = posição ainda desconhecida (carregando):
/// esse observador recebe até `cap` jogadores quaisquer e não aparece para ninguém.
///
/// Feito para rodar a cada tick sem alocar: os vetores são reaproveitados entre chamadas, a grade
/// é uma lista ordenada por célula, com a posição junto (as 3 células vizinhas de uma coluna ficam
/// contíguas: 6 buscas binárias por observador), e, com mais vizinhos que `cap`, só os `cap` mais
/// perto são ordenados (`select_nth_unstable` sobre a chave `distância² << 32 | índice`).
#[derive(Debug, Default)]
pub struct Visibility {
    /// (célula, índice, posição), em ordem de célula.
    sorted: Vec<(Cell, u32, [f32; 3])>,
    /// Candidatos do observador atual: `bits(distância²) << 32 | índice`. Como a distância² é
    /// finita e não negativa, a ordem dos bits é a ordem dos valores (e o índice desempata).
    near: Vec<u64>,
    /// `items[offsets[i]..offsets[i + 1]]` = quem o observador `i` vê.
    offsets: Vec<u32>,
    items: Vec<u32>,
    /// O inverso: `watchers[watcher_offsets[j]..watcher_offsets[j + 1]]` = quem vê `j` (os
    /// destinatários dos eventos de `j`, ver [`Visibility::watchers`]).
    watcher_offsets: Vec<u32>,
    watchers: Vec<u32>,
    /// Próxima vaga de cada `j` em `watchers` durante o preenchimento.
    cursor: Vec<u32>,
}

impl Visibility {
    /// Recalcula para `positions` (raio e teto da área de interesse).
    pub fn compute(&mut self, positions: &[Option<Vec3>], radius: f32, cap: usize) {
        let radius = radius.max(1.0);
        let r2 = radius * radius;
        self.sorted.clear();
        self.sorted
            .extend(positions.iter().enumerate().filter_map(|(i, p)| {
                p.filter(|p| p.is_finite())
                    .map(|p| (cell_of(p, radius), i as u32, [p.x, p.y, p.z]))
            }));
        self.sorted.sort_unstable_by_key(|&(cell, i, _)| (cell, i));
        self.offsets.clear();
        self.items.clear();
        self.offsets.push(0);
        for (i, p) in positions.iter().enumerate() {
            let me = i as u32;
            match p.filter(|p| p.is_finite()) {
                None => {
                    let known = self.sorted.iter().map(|&(_, j, _)| j).filter(|&j| j != me);
                    self.items.extend(known.take(cap));
                }
                Some(p) => {
                    self.near.clear();
                    let (cx, cy) = cell_of(p, radius);
                    let mut last_x = None;
                    for x in [cx.saturating_sub(1), cx, cx.saturating_add(1)] {
                        // Na borda da grade (coordenada absurda) a coluna se repetiria.
                        if last_x.replace(x) == Some(x) {
                            continue;
                        }
                        let (lo, hi) = ((x, cy.saturating_sub(1)), (x, cy.saturating_add(1)));
                        let from = self.sorted.partition_point(|(c, _, _)| *c < lo);
                        let to = self.sorted.partition_point(|(c, _, _)| *c <= hi);
                        for &(_, j, [qx, qy, qz]) in &self.sorted[from..to] {
                            let d2 = (qx - p.x).powi(2) + (qy - p.y).powi(2) + (qz - p.z).powi(2);
                            if d2 <= r2 && j != me {
                                self.near
                                    .push((u64::from(d2.to_bits()) << 32) | u64::from(j));
                            }
                        }
                    }
                    if self.near.len() > cap {
                        if cap == 0 {
                            self.near.clear();
                        } else {
                            self.near.select_nth_unstable(cap - 1);
                            self.near.truncate(cap);
                        }
                    }
                    self.near.sort_unstable();
                    // Os 32 bits de baixo são o índice.
                    self.items.extend(self.near.iter().map(|&key| key as u32));
                }
            }
            self.offsets.push(self.items.len() as u32);
        }
        self.invert(positions.len());
    }

    /// Monta o índice inverso (quem vê cada um) a partir de `offsets`/`items`: O(n + itens).
    fn invert(&mut self, n: usize) {
        self.watcher_offsets.clear();
        self.watcher_offsets.resize(n + 1, 0);
        for &j in &self.items {
            self.watcher_offsets[j as usize + 1] += 1;
        }
        for k in 1..self.watcher_offsets.len() {
            self.watcher_offsets[k] += self.watcher_offsets[k - 1];
        }
        self.cursor.clear();
        self.cursor.extend_from_slice(&self.watcher_offsets[..n]);
        self.watchers.clear();
        self.watchers.resize(self.items.len(), 0);
        for observer in 0..n {
            let (from, to) = (self.offsets[observer], self.offsets[observer + 1]);
            for &j in &self.items[from as usize..to as usize] {
                let slot = &mut self.cursor[j as usize];
                self.watchers[*slot as usize] = observer as u32;
                *slot += 1;
            }
        }
    }

    /// Quem o observador `i` vê (índices em `positions`), do mais perto ao mais longe.
    pub fn of(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (from, to) = match (self.offsets.get(i), self.offsets.get(i + 1)) {
            (Some(&a), Some(&b)) => (a as usize, b as usize),
            _ => (0, 0),
        };
        self.items[from..to].iter().map(|&j| j as usize)
    }

    /// Quem vê `j` (índices em `positions`, em ordem crescente): `i` está aqui se e só se `j` está
    /// em [`Visibility::of`]`(i)`. São os jogadores que recebem os estados de `j` e, por isso, os
    /// que recebem os eventos dele (dano, feitiço, cura).
    pub fn watchers(&self, j: usize) -> impl Iterator<Item = usize> + '_ {
        let (from, to) = match (self.watcher_offsets.get(j), self.watcher_offsets.get(j + 1)) {
            (Some(&a), Some(&b)) => (a as usize, b as usize),
            _ => (0, 0),
        };
        self.watchers[from..to].iter().map(|&i| i as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible(positions: &[Option<Vec3>], radius: f32, cap: usize) -> Vec<Vec<usize>> {
        let mut v = Visibility::default();
        v.compute(positions, radius, cap);
        (0..positions.len()).map(|i| v.of(i).collect()).collect()
    }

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
    fn crowded_entities_do_not_churn_at_the_edge() {
        // Conhecidos: 1..=4 (cap 4, margem 2). O 4 caiu para 5º mais perto e o 9 entrou em 4º:
        // o 4 fica e o 9 espera (sem a margem, os dois trocariam de lugar a cada recálculo).
        let known = [1, 2, 3, 4];
        let is_known = |k: u32| known.contains(&k);
        assert_eq!(
            sticky_nearest(&[1, 2, 3, 9, 4, 8], is_known, 4, 2),
            [1, 2, 3, 4]
        );
        // O 4 saiu da margem (não está mais em `ranked`): o 9 entra na vaga.
        assert_eq!(
            sticky_nearest(&[1, 2, 3, 9, 7, 8], is_known, 4, 2),
            [1, 2, 3, 9]
        );
        // O 9 ficou bem mais perto que o 4: troca com ele.
        assert_eq!(
            sticky_nearest(&[9, 1, 2, 3, 8, 4], is_known, 4, 2),
            [9, 1, 2, 3]
        );
        // Começando do zero: os `cap` mais perto.
        assert_eq!(
            sticky_nearest(&[5, 6, 7, 8, 9, 10], |_| false, 4, 2),
            [5, 6, 7, 8]
        );
    }

    #[test]
    fn watchers_are_the_inverse_of_visibility() {
        // Multidão com teto: a relação não é simétrica (o do meio é visto por mais gente).
        let pos: Vec<Option<Vec3>> = (0..300)
            .map(|i| {
                let (a, r) = (i as f32 * 2.399, (i as f32).sqrt() * 150.0);
                at(a.cos() * r, a.sin() * r)
            })
            .chain([None])
            .collect();
        let mut v = Visibility::default();
        v.compute(&pos, 20_000.0, 16);
        let mut pairs = 0;
        for j in 0..pos.len() {
            let watchers: Vec<usize> = v.watchers(j).collect();
            assert!(watchers.windows(2).all(|w| w[0] < w[1]), "ordem crescente");
            for &i in &watchers {
                assert!(v.of(i).any(|k| k == j), "{i} vê {j}");
            }
            pairs += watchers.len();
        }
        let total: usize = (0..pos.len()).map(|i| v.of(i).count()).sum();
        assert_eq!(
            pairs, total,
            "todo par (observador, visto) aparece no inverso"
        );
        assert_eq!(
            v.watchers(pos.len() - 1).count(),
            0,
            "quem carrega não é visto"
        );
        assert_eq!(v.watchers(pos.len() + 5).count(), 0, "fora da lista");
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
