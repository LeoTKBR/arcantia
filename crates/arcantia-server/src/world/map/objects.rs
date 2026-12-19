//! Objetos do mapa no mundo: ids estáveis, o que muda entre duas publicações e quem vê o quê.
//! Puro e testado.
//!
//! - **Ids estáveis** ([`ObjectIds`]): o mesmo `id` do TOML (por tipo de entrada) recebe sempre o
//!   mesmo [`MapObjectId`] enquanto o servidor estiver ligado, mesmo saindo do mapa e voltando.
//! - **Diferença** ([`diff`]): numa nova publicação, sai quem foi removido, entra quem é novo e quem
//!   mudou em qualquer campo sai e entra de novo (o estado dele — porta aberta, baú saqueado — volta
//!   ao do mapa). Quem não mudou nada continua como estava.
//! - **Área de interesse** ([`visible_set`]): um objeto entra quando fica a até `r_in` do jogador e só
//!   sai depois de `r_out` (histerese: não pisca na borda); no máximo `cap`, os mais perto primeiro.

use std::collections::{BTreeMap, HashMap};

use arcantia_protocol::{DoorState, MapObjectId, MapObjectInfo, MapObjectKind, Transform, Vec3};

use crate::map::{MapFile, ObjectDef, ObjectType, TeleportDef, WaypointDef, to_vec};
use crate::world::interest::Grid;

/// De onde veio um objeto (os ids do TOML são únicos por tipo de entrada).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    Object,
    Teleport,
    Waypoint,
}

/// Atribui ids estáveis. Nunca esquece um id: o mesmo objeto, removido e recolocado, volta com o
/// mesmo número.
#[derive(Debug, Clone, Default)]
pub struct ObjectIds {
    by_key: HashMap<(Source, String), MapObjectId>,
    next: MapObjectId,
}

impl ObjectIds {
    pub fn id(&mut self, source: Source, key: &str) -> MapObjectId {
        if let Some(&id) = self.by_key.get(&(source, key.to_owned())) {
            return id;
        }
        self.next = self.next.saturating_add(1);
        self.by_key.insert((source, key.to_owned()), self.next);
        self.next
    }
}

/// A entrada do mapa que gerou o objeto (regras que só o servidor conhece).
#[derive(Debug, Clone, PartialEq)]
pub enum Def {
    Object(ObjectDef),
    Teleport(TeleportDef),
    Waypoint(WaypointDef),
}

/// Um objeto colocado no mundo.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub id: MapObjectId,
    /// `id` do TOML.
    pub key: String,
    pub def: Def,
    /// Como o objeto vai para o cliente, com o estado inicial (porta como no mapa, baú cheio).
    pub info: MapObjectInfo,
}

impl Placed {
    pub fn position(&self) -> Vec3 {
        self.info.transform.position
    }

    /// Nome curto do tipo, para mods e logs.
    pub fn type_name(&self) -> &'static str {
        match &self.info.kind {
            MapObjectKind::Prop { .. } => "prop",
            MapObjectKind::Door { .. } => "door",
            MapObjectKind::Chest { .. } => "chest",
            MapObjectKind::Teleport { .. } => "teleport",
            MapObjectKind::Waypoint { .. } => "waypoint",
            MapObjectKind::Label { .. } => "label",
        }
    }
}

/// Estado inicial de uma porta, como o mapa diz.
pub fn initial_door_state(def: &ObjectDef) -> DoorState {
    match (def.door.open, def.door.locked) {
        (true, _) => DoorState::Open,
        (false, true) => DoorState::Locked,
        (false, false) => DoorState::Closed,
    }
}

fn object_info(id: MapObjectId, o: &ObjectDef) -> MapObjectInfo {
    let kind = match o.kind {
        ObjectType::Prop => MapObjectKind::Prop {
            archetype: o.archetype.clone(),
            collision: o.collision,
        },
        ObjectType::Door => MapObjectKind::Door {
            archetype: o.archetype.clone(),
            state: initial_door_state(o),
        },
        ObjectType::Chest => MapObjectKind::Chest {
            archetype: o.archetype.clone(),
            opened: false,
        },
        ObjectType::Label => MapObjectKind::Label {
            text: o.label.text.clone(),
            color: o.label.color,
        },
    };
    MapObjectInfo {
        id,
        name: o.name.clone(),
        interactive: matches!(o.kind, ObjectType::Door | ObjectType::Chest),
        kind,
        transform: o.transform(),
    }
}

/// Todos os objetos ativos do mapa (`enabled = true`): `[[object]]`, os marcadores dos teleportes e
/// os dos pontos de viagem (com ou sem `archetype`: sem, o mod decide como mostrar).
pub fn place(map: &MapFile, ids: &mut ObjectIds) -> BTreeMap<MapObjectId, Placed> {
    let mut out = BTreeMap::new();
    for o in map.object.iter().filter(|o| o.enabled) {
        let id = ids.id(Source::Object, &o.id);
        out.insert(
            id,
            Placed {
                id,
                key: o.id.clone(),
                info: object_info(id, o),
                def: Def::Object(o.clone()),
            },
        );
    }
    for t in map.teleport.iter().filter(|t| t.enabled) {
        let id = ids.id(Source::Teleport, &t.id);
        let info = MapObjectInfo {
            id,
            name: t.name.clone(),
            kind: MapObjectKind::Teleport {
                radius: t.radius,
                archetype: t.archetype.clone(),
            },
            transform: Transform::at(to_vec(t.position), 0.0),
            interactive: false,
        };
        out.insert(
            id,
            Placed {
                id,
                key: t.id.clone(),
                info,
                def: Def::Teleport(t.clone()),
            },
        );
    }
    for w in map.waypoint.iter().filter(|w| w.enabled) {
        let id = ids.id(Source::Waypoint, &w.id);
        let info = MapObjectInfo {
            id,
            name: w.name.clone(),
            kind: MapObjectKind::Waypoint {
                waypoint: w.id.clone(),
                archetype: w.archetype.clone(),
            },
            transform: Transform::at(to_vec(w.position), w.yaw),
            interactive: true,
        };
        out.insert(
            id,
            Placed {
                id,
                key: w.id.clone(),
                info,
                def: Def::Waypoint(w.clone()),
            },
        );
    }
    out
}

/// O que mudou entre duas publicações.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    pub removed: Vec<MapObjectId>,
    /// Mudou alguma coisa: sai e entra de novo, com o estado do mapa.
    pub changed: Vec<MapObjectId>,
    pub added: Vec<MapObjectId>,
}

impl Diff {
    /// Quem os clientes precisam esquecer (sai antes de, talvez, entrar de novo).
    pub fn gone(&self) -> impl Iterator<Item = MapObjectId> + '_ {
        self.removed.iter().chain(&self.changed).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.changed.is_empty() && self.added.is_empty()
    }
}

pub fn diff(old: &BTreeMap<MapObjectId, Placed>, new: &BTreeMap<MapObjectId, Placed>) -> Diff {
    let mut d = Diff::default();
    for (id, o) in old {
        match new.get(id) {
            None => d.removed.push(*id),
            Some(n) if n != o => d.changed.push(*id),
            Some(_) => {}
        }
    }
    d.added = new
        .keys()
        .filter(|id| !old.contains_key(id))
        .copied()
        .collect();
    d
}

/// Grade dos objetos (eles não andam: montada a cada publicação). A célula é metade da distância
/// de visão: a consulta de cada jogador olha menos objetos fora do círculo do que com a célula do
/// tamanho do raio.
pub fn grid(objects: &BTreeMap<MapObjectId, Placed>, view_distance: f32) -> Grid<MapObjectId> {
    let cell = (view_distance / 2.0).max(1_000.0);
    Grid::build(objects.values().map(|o| (o.id, o.position())), cell)
}

/// Resultado de [`visible_set`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visibility {
    /// Novos, do mais perto ao mais longe.
    pub add: Vec<MapObjectId>,
    /// Em ordem crescente.
    pub remove: Vec<MapObjectId>,
}

fn nearest_first(a: &(f32, MapObjectId), b: &(f32, MapObjectId)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

/// O que um jogador em `center` deve passar a ver e deixar de ver, sabendo o que já vê (`known`,
/// **em ordem crescente**). Sem tabelas de hash: com 1.000 objetos por jogador e centenas de
/// jogadores, busca binária num `Vec` ordenado custa menos.
pub fn visible_set(
    grid: &Grid<MapObjectId>,
    center: Vec3,
    r_in: f32,
    r_out: f32,
    cap: usize,
    known: &[MapObjectId],
) -> Visibility {
    let r_in2 = r_in * r_in;
    let mut wanted: Vec<(f32, MapObjectId)> = Vec::with_capacity(known.len() + 64);
    grid.for_each_within(center, r_out.max(r_in), |id, _, d2| {
        if d2 <= r_in2 || known.binary_search(&id).is_ok() {
            wanted.push((d2, id));
        }
    });
    if wanted.len() > cap {
        if cap == 0 {
            wanted.clear();
        } else {
            // Os `cap` mais perto, sem ordenar a lista toda.
            wanted.select_nth_unstable_by(cap - 1, nearest_first);
            wanted.truncate(cap);
        }
    }
    let mut keep: Vec<MapObjectId> = wanted.iter().map(|&(_, id)| id).collect();
    keep.sort_unstable();
    let remove: Vec<MapObjectId> = known
        .iter()
        .copied()
        .filter(|id| keep.binary_search(id).is_err())
        .collect();
    let mut add: Vec<(f32, MapObjectId)> = wanted
        .into_iter()
        .filter(|(_, id)| known.binary_search(id).is_err())
        .collect();
    add.sort_by(nearest_first);
    Visibility {
        add: add.into_iter().map(|(_, id)| id).collect(),
        remove,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(id: &str, x: f32) -> ObjectDef {
        let mut o = ObjectDef::new(id, ObjectType::Prop, Vec3::new(x, 0.0, 0.0));
        o.archetype = "BP_Crate_C".into();
        o
    }

    #[test]
    fn ids_are_stable_across_publications_and_types() {
        let mut ids = ObjectIds::default();
        let a = ids.id(Source::Object, "porta");
        let b = ids.id(Source::Teleport, "porta");
        assert_ne!(a, b, "mesmo id do TOML em tipos diferentes");
        assert_eq!(ids.id(Source::Object, "porta"), a);
        let first = place(
            &MapFile {
                object: vec![prop("x", 0.0), prop("y", 0.0)],
                ..MapFile::default()
            },
            &mut ids,
        );
        // Removido e recolocado depois: mesmo número.
        let without = place(
            &MapFile {
                object: vec![prop("y", 0.0)],
                ..MapFile::default()
            },
            &mut ids,
        );
        let back = place(
            &MapFile {
                object: vec![prop("y", 0.0), prop("x", 0.0)],
                ..MapFile::default()
            },
            &mut ids,
        );
        assert_eq!(without.len(), 1);
        assert_eq!(
            first.keys().collect::<Vec<_>>(),
            back.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn diff_of_a_republish() {
        let mut ids = ObjectIds::default();
        let mut off = prop("desligado", 0.0);
        off.enabled = false;
        let before = place(
            &MapFile {
                object: vec![prop("fica", 0.0), prop("sai", 0.0), prop("muda", 0.0), off],
                ..MapFile::default()
            },
            &mut ids,
        );
        assert_eq!(before.len(), 3, "desligado não entra no mundo");
        let after = place(
            &MapFile {
                object: vec![prop("fica", 0.0), prop("muda", 5.0), prop("novo", 0.0)],
                ..MapFile::default()
            },
            &mut ids,
        );
        let d = diff(&before, &after);
        let id = |k: &str| ids.by_key[&(Source::Object, k.to_owned())];
        assert_eq!(d.removed, [id("sai")]);
        assert_eq!(d.changed, [id("muda")]);
        assert_eq!(d.added, [id("novo")]);
        assert_eq!(d.gone().collect::<Vec<_>>(), [id("sai"), id("muda")]);
        assert!(diff(&after, &after).is_empty());
    }

    #[test]
    fn hysteresis_and_cap() {
        let mut ids = ObjectIds::default();
        let objects = place(
            &MapFile {
                object: (0..10)
                    .map(|i| prop(&format!("o{i}"), i as f32 * 100.0))
                    .collect(),
                ..MapFile::default()
            },
            &mut ids,
        );
        let g = grid(&objects, 2000.0);
        let id = |i: usize| ids.by_key[&(Source::Object, format!("o{i}"))];
        // Raio 450: vê o0..o4.
        let first = visible_set(&g, Vec3::ZERO, 450.0, 550.0, 100, &[]);
        assert_eq!(first.add, (0..5).map(id).collect::<Vec<_>>());
        let mut known = first.add.clone();
        known.sort_unstable();
        // Andou 80 cm para trás: o4 está a 480 (fora de r_in, dentro de r_out) e fica.
        let moved = visible_set(&g, Vec3::new(-80.0, 0.0, 0.0), 450.0, 550.0, 100, &known);
        assert_eq!(moved, Visibility::default());
        // Mais longe: o4 (a 600) sai.
        let far = visible_set(&g, Vec3::new(-200.0, 0.0, 0.0), 450.0, 550.0, 100, &known);
        assert_eq!(far.remove, [id(4)]);
        assert!(far.add.is_empty());
        // Teto: só os 3 mais perto.
        let capped = visible_set(&g, Vec3::ZERO, 450.0, 550.0, 3, &known);
        assert_eq!(capped.remove, [id(3), id(4)]);
    }
}
