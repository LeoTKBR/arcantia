//! Seleção: clicar (com tolerância em pixels), caixa e as combinações com Shift/Ctrl.

use std::collections::BTreeSet;

use arcantia_server::map::{MapFile, ZoneShape};

use super::doc::{self, Category, Kind, Ref};
use super::view;

/// Como um clique ou caixa combina com a seleção atual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Troca a seleção.
    Replace,
    /// Shift: soma.
    Add,
    /// Ctrl: liga/desliga cada um.
    Toggle,
}

impl Mode {
    pub fn from_modifiers(shift: bool, ctrl: bool) -> Self {
        if ctrl {
            Mode::Toggle
        } else if shift {
            Mode::Add
        } else {
            Mode::Replace
        }
    }
}

/// Aplica `hits` à seleção.
pub fn combine(selection: &mut BTreeSet<Ref>, hits: impl IntoIterator<Item = Ref>, mode: Mode) {
    if mode == Mode::Replace {
        selection.clear();
    }
    for r in hits {
        if mode == Mode::Toggle && selection.contains(&r) {
            selection.remove(&r);
        } else {
            selection.insert(r);
        }
    }
}

/// Entradas cujo ponto (posição/centro) cai no retângulo do mundo `[a, b]` (cantos em qualquer
/// ordem). Só as categorias visíveis contam.
pub fn in_rect(
    map: &MapFile,
    a: [f32; 2],
    b: [f32; 2],
    visible: impl Fn(Category) -> bool,
) -> Vec<Ref> {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    doc::all_refs(map)
        .filter(|&r| Category::of(map, r).is_some_and(&visible))
        .filter(|&r| {
            doc::position(map, r)
                .is_some_and(|p| (x0..=x1).contains(&p[0]) && (y0..=y1).contains(&p[1]))
        })
        .collect()
}

/// Entrada sob o ponto `at` (mundo). Primeiro o marcador mais próximo dentro de `tolerance`
/// (cm); se nenhum, a menor área (zona, teleporte, regra nativa) que contém o ponto.
pub fn pick(
    map: &MapFile,
    at: [f32; 2],
    tolerance: f32,
    visible: impl Fn(Category) -> bool,
) -> Option<Ref> {
    let mut best: Option<(f32, Ref)> = None;
    for r in doc::all_refs(map) {
        if !Category::of(map, r).is_some_and(&visible) {
            continue;
        }
        let Some(p) = doc::position(map, r) else {
            continue;
        };
        let d = view::distance2(at, [p[0], p[1]]);
        if d <= tolerance && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, r));
        }
    }
    if let Some((_, r)) = best {
        return Some(r);
    }
    let mut area: Option<(f32, Ref)> = None;
    for r in doc::all_refs(map) {
        if !Category::of(map, r).is_some_and(&visible) {
            continue;
        }
        if let Some(a) = area_containing(map, r, at)
            && area.is_none_or(|(ba, _)| a < ba)
        {
            area = Some((a, r));
        }
    }
    area.map(|(_, r)| r)
}

/// Área (cm²) da entrada se ela tem uma e contém `at`.
fn area_containing(map: &MapFile, r: Ref, at: [f32; 2]) -> Option<f32> {
    let circle = |c: [f32; 3], radius: f32| {
        (radius > 0.0 && view::distance2(at, [c[0], c[1]]) <= radius)
            .then_some(std::f32::consts::PI * radius * radius)
    };
    match r.kind {
        Kind::Zone => {
            let z = map.zone.get(r.index)?;
            match z.shape {
                ZoneShape::Circle => circle(z.center, z.radius),
                ZoneShape::Box => {
                    let local = to_local([z.center[0], z.center[1]], z.yaw, at);
                    (local[0].abs() <= z.size[0] / 2.0 && local[1].abs() <= z.size[1] / 2.0)
                        .then(|| z.size[0] * z.size[1])
                }
            }
        }
        Kind::Teleport => map
            .teleport
            .get(r.index)
            .and_then(|t| circle(t.position, t.radius)),
        Kind::Native => map
            .native
            .get(r.index)
            .and_then(|n| circle(n.center, n.radius)),
        _ => None,
    }
}

/// Ponto do mundo no referencial de uma caixa centrada em `center` e girada `yaw` graus.
pub fn to_local(center: [f32; 2], yaw: f32, p: [f32; 2]) -> [f32; 2] {
    let (s, c) = (-yaw).to_radians().sin_cos();
    let d = [p[0] - center[0], p[1] - center[1]];
    [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
}

/// Inverso de [`to_local`].
pub fn from_local(center: [f32; 2], yaw: f32, local: [f32; 2]) -> [f32; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [
        center[0] + local[0] * c - local[1] * s,
        center[1] + local[0] * s + local[1] * c,
    ]
}

/// Centro (média das posições) das entradas.
pub fn centroid(map: &MapFile, refs: &BTreeSet<Ref>) -> Option<[f32; 3]> {
    let mut sum = [0.0_f64; 3];
    let mut n = 0.0_f64;
    for p in refs.iter().filter_map(|&r| doc::position(map, r)) {
        for i in 0..3 {
            sum[i] += f64::from(p[i]);
        }
        n += 1.0;
    }
    (n > 0.0).then(|| sum.map(|s| (s / n) as f32))
}

/// Retângulo do mundo que contém as entradas (`None` se não há nenhuma).
pub fn bounds(map: &MapFile, refs: impl Iterator<Item = Ref>) -> Option<([f32; 2], [f32; 2])> {
    let mut out: Option<([f32; 2], [f32; 2])> = None;
    for p in refs.filter_map(|r| doc::position(map, r)) {
        let (min, max) = out.get_or_insert(([p[0], p[1]], [p[0], p[1]]));
        min[0] = min[0].min(p[0]);
        min[1] = min[1].min(p[1]);
        max[0] = max[0].max(p[0]);
        max[1] = max[1].max(p[1]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::Vec3;
    use arcantia_server::map::{ObjectDef, ObjectType, ZoneDef};

    fn map() -> MapFile {
        let at = |id: &str, kind, x, y| ObjectDef::new(id, kind, Vec3::new(x, y, 0.0));
        MapFile {
            object: vec![
                at("a", ObjectType::Prop, 0.0, 0.0),
                at("b", ObjectType::Door, 500.0, 500.0),
                at("c", ObjectType::Chest, -500.0, 200.0),
                at("d", ObjectType::Label, 2000.0, 2000.0),
            ],
            zone: vec![ZoneDef {
                id: "z".into(),
                name: "Z".into(),
                shape: ZoneShape::Box,
                center: [5000.0, 0.0, 0.0],
                radius: 0.0,
                size: [2000.0, 400.0],
                yaw: 90.0,
                pvp: None,
                safe: true,
                announce: true,
                respawn: None,
                priority: 0,
                enabled: true,
            }],
            ..MapFile::default()
        }
    }

    #[test]
    fn box_selection_with_modifiers() {
        let map = map();
        let all = |_| true;
        let hits = in_rect(&map, [600.0, 600.0], [-600.0, -100.0], all);
        let refs: Vec<_> = hits.iter().map(|r| r.index).collect();
        assert_eq!(refs, [0, 1, 2]);
        // Camada escondida não entra na caixa.
        let no_doors = in_rect(&map, [600.0, 600.0], [-600.0, -100.0], |c| {
            c != Category::Door
        });
        assert_eq!(no_doors.len(), 2);

        let mut selection = BTreeSet::new();
        combine(&mut selection, hits.clone(), Mode::Replace);
        assert_eq!(selection.len(), 3);
        let d = Ref::new(Kind::Object, 3);
        combine(&mut selection, [d], Mode::Add);
        assert_eq!(selection.len(), 4);
        // Ctrl tira quem já estava e põe quem não estava.
        let a = Ref::new(Kind::Object, 0);
        combine(&mut selection, [d, a], Mode::Toggle);
        assert_eq!(selection.len(), 2);
        assert!(!selection.contains(&d) && !selection.contains(&a));
        combine(&mut selection, [a], Mode::Toggle);
        assert_eq!(selection.len(), 3);
        assert!(selection.contains(&a));
        combine(&mut selection, [d], Mode::Replace);
        assert_eq!(selection.into_iter().collect::<Vec<_>>(), [d]);
        assert_eq!(Mode::from_modifiers(true, true), Mode::Toggle);
    }

    #[test]
    fn click_prefers_markers_then_the_smallest_area() {
        let map = map();
        let all = |_| true;
        assert_eq!(
            pick(&map, [480.0, 520.0], 50.0, all),
            Some(Ref::new(Kind::Object, 1))
        );
        // Caixa girada 90°: 2000 de largura vira vertical.
        let zone = Some(Ref::new(Kind::Zone, 0));
        assert_eq!(pick(&map, [5000.0, 900.0], 50.0, all), zone);
        assert_eq!(pick(&map, [5900.0, 0.0], 50.0, all), None);
        assert_eq!(
            pick(&map, [5000.0, 900.0], 50.0, |c| c != Category::Zone),
            None
        );

        let local = to_local([10.0, 20.0], 33.0, [140.0, -70.0]);
        let back = from_local([10.0, 20.0], 33.0, local);
        assert!((back[0] - 140.0).abs() < 1e-3 && (back[1] + 70.0).abs() < 1e-3);
    }
}
