//! Entradas do mapa vistas de forma uniforme pelo editor: tipo, referência, posição, giro e ids.
//!
//! O [`MapFile`] guarda um vetor por tipo; o editor trata tudo como [`Entry`] apontada por um
//! [`Ref`] (tipo + índice no vetor). As regras nativas não têm id: são apontadas só pelo índice.

use std::collections::{BTreeSet, HashMap, HashSet};

use arcantia_server::content::{ContentPack, SpawnDef};
use arcantia_server::map::{
    MapFile, NativeRuleDef, ObjectDef, ObjectType, PlayerSpawnDef, TeleportDef, WaypointDef,
    ZoneDef, ZoneShape,
};

use super::archetypes;

/// Tamanho máximo de um id (regra de `arcantia_protocol::validate::content_id`).
pub const ID_MAX: usize = 64;

/// Vetor do [`MapFile`] onde a entrada mora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Object,
    Teleport,
    Waypoint,
    Zone,
    Spawn,
    Native,
    PlayerSpawn,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Object,
        Kind::Teleport,
        Kind::Waypoint,
        Kind::Zone,
        Kind::Spawn,
        Kind::Native,
        Kind::PlayerSpawn,
    ];

    /// Quantas entradas deste tipo o mapa tem.
    pub fn len(self, map: &MapFile) -> usize {
        match self {
            Kind::Object => map.object.len(),
            Kind::Teleport => map.teleport.len(),
            Kind::Waypoint => map.waypoint.len(),
            Kind::Zone => map.zone.len(),
            Kind::Spawn => map.spawn.len(),
            Kind::Native => map.native.len(),
            Kind::PlayerSpawn => map.player_spawn.len(),
        }
    }

    /// Como `validate_map` chama o tipo nas mensagens (`objeto "x": ...`).
    pub fn validation_label(self) -> &'static str {
        match self {
            Kind::Object => "objeto",
            Kind::Teleport => "teleporte",
            Kind::Waypoint => "ponto de viagem",
            Kind::Zone => "zona",
            Kind::Spawn => "spawn",
            Kind::Native => "regra nativa",
            Kind::PlayerSpawn => "nascimento",
        }
    }
}

/// Uma entrada do mapa: tipo e posição no vetor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref {
    pub kind: Kind,
    pub index: usize,
}

impl Ref {
    pub const fn new(kind: Kind, index: usize) -> Self {
        Self { kind, index }
    }
}

/// Todas as referências de um mapa, na ordem dos vetores.
pub fn all_refs(map: &MapFile) -> impl Iterator<Item = Ref> + '_ {
    Kind::ALL
        .into_iter()
        .flat_map(move |kind| (0..kind.len(map)).map(move |index| Ref { kind, index }))
}

/// Categoria visível (camadas, ferramentas, cores e legenda): os objetos se dividem pelo tipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Prop,
    Door,
    Chest,
    Label,
    Teleport,
    Waypoint,
    Zone,
    Spawn,
    Native,
    PlayerSpawn,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Prop,
        Category::Door,
        Category::Chest,
        Category::Label,
        Category::Teleport,
        Category::Waypoint,
        Category::Zone,
        Category::Spawn,
        Category::Native,
        Category::PlayerSpawn,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Prop => "Cenário",
            Category::Door => "Porta",
            Category::Chest => "Baú",
            Category::Label => "Texto",
            Category::Teleport => "Teleporte",
            Category::Waypoint => "Viagem rápida",
            Category::Zone => "Zona",
            Category::Spawn => "Criaturas/NPCs",
            Category::Native => "Regra nativa",
            Category::PlayerSpawn => "Nascimento",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Category::Prop | Category::Door | Category::Chest | Category::Label => Kind::Object,
            Category::Teleport => Kind::Teleport,
            Category::Waypoint => Kind::Waypoint,
            Category::Zone => Kind::Zone,
            Category::Spawn => Kind::Spawn,
            Category::Native => Kind::Native,
            Category::PlayerSpawn => Kind::PlayerSpawn,
        }
    }

    /// Começo dos ids gerados (`porta_1`, `porta_2`...).
    pub fn id_base(self) -> &'static str {
        match self {
            Category::Prop => "cenario",
            Category::Door => "porta",
            Category::Chest => "bau",
            Category::Label => "texto",
            Category::Teleport => "teleporte",
            Category::Waypoint => "viagem",
            Category::Zone => "zona",
            Category::Spawn => "spawn",
            Category::Native => "regra",
            Category::PlayerSpawn => "nascimento",
        }
    }

    fn of_object(kind: ObjectType) -> Self {
        match kind {
            ObjectType::Prop => Category::Prop,
            ObjectType::Door => Category::Door,
            ObjectType::Chest => Category::Chest,
            ObjectType::Label => Category::Label,
        }
    }

    /// Categoria da entrada `r` (`None` se não existe).
    pub fn of(map: &MapFile, r: Ref) -> Option<Self> {
        if r.index >= r.kind.len(map) {
            return None;
        }
        Some(match r.kind {
            Kind::Object => Self::of_object(map.object.get(r.index)?.kind),
            Kind::Teleport => Category::Teleport,
            Kind::Waypoint => Category::Waypoint,
            Kind::Zone => Category::Zone,
            Kind::Spawn => Category::Spawn,
            Kind::Native => Category::Native,
            Kind::PlayerSpawn => Category::PlayerSpawn,
        })
    }
}

/// Uma entrada do mapa, de qualquer tipo (copiar/colar, criar, converter).
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Object(ObjectDef),
    Teleport(TeleportDef),
    Waypoint(WaypointDef),
    Zone(ZoneDef),
    Spawn(SpawnDef),
    Native(NativeRuleDef),
    PlayerSpawn(PlayerSpawnDef),
}

impl Entry {
    pub fn kind(&self) -> Kind {
        match self {
            Entry::Object(_) => Kind::Object,
            Entry::Teleport(_) => Kind::Teleport,
            Entry::Waypoint(_) => Kind::Waypoint,
            Entry::Zone(_) => Kind::Zone,
            Entry::Spawn(_) => Kind::Spawn,
            Entry::Native(_) => Kind::Native,
            Entry::PlayerSpawn(_) => Kind::PlayerSpawn,
        }
    }

    pub fn category(&self) -> Category {
        match self {
            Entry::Object(o) => Category::of_object(o.kind),
            Entry::Teleport(_) => Category::Teleport,
            Entry::Waypoint(_) => Category::Waypoint,
            Entry::Zone(_) => Category::Zone,
            Entry::Spawn(_) => Category::Spawn,
            Entry::Native(_) => Category::Native,
            Entry::PlayerSpawn(_) => Category::PlayerSpawn,
        }
    }

    pub fn id(&self) -> Option<&str> {
        match self {
            Entry::Object(o) => Some(&o.id),
            Entry::Teleport(t) => Some(&t.id),
            Entry::Waypoint(w) => Some(&w.id),
            Entry::Zone(z) => Some(&z.id),
            Entry::Spawn(s) => Some(&s.id),
            Entry::Native(_) => None,
            Entry::PlayerSpawn(p) => Some(&p.id),
        }
    }

    pub fn set_id(&mut self, id: String) {
        match self {
            Entry::Object(o) => o.id = id,
            Entry::Teleport(t) => t.id = id,
            Entry::Waypoint(w) => w.id = id,
            Entry::Zone(z) => z.id = id,
            Entry::Spawn(s) => s.id = id,
            Entry::Native(_) => {}
            Entry::PlayerSpawn(p) => p.id = id,
        }
    }

    pub fn position(&self) -> [f32; 3] {
        match self {
            Entry::Object(o) => o.position,
            Entry::Teleport(t) => t.position,
            Entry::Waypoint(w) => w.position,
            Entry::Zone(z) => z.center,
            Entry::Spawn(s) => s.position,
            Entry::Native(n) => n.center,
            Entry::PlayerSpawn(p) => p.position,
        }
    }

    pub fn set_position(&mut self, p: [f32; 3]) {
        match self {
            Entry::Object(o) => o.position = p,
            Entry::Teleport(t) => t.position = p,
            Entry::Waypoint(w) => w.position = p,
            Entry::Zone(z) => z.center = p,
            Entry::Spawn(s) => s.position = p,
            Entry::Native(n) => n.center = p,
            Entry::PlayerSpawn(pl) => pl.position = p,
        }
    }

    /// Insere no fim do vetor do tipo; devolve onde ficou.
    pub fn push_into(self, map: &mut MapFile) -> Ref {
        let kind = self.kind();
        let index = kind.len(map);
        match self {
            Entry::Object(o) => map.object.push(o),
            Entry::Teleport(t) => map.teleport.push(t),
            Entry::Waypoint(w) => map.waypoint.push(w),
            Entry::Zone(z) => map.zone.push(z),
            Entry::Spawn(s) => map.spawn.push(s),
            Entry::Native(n) => map.native.push(n),
            Entry::PlayerSpawn(p) => map.player_spawn.push(p),
        }
        Ref { kind, index }
    }
}

/// Cópia da entrada `r`.
pub fn get(map: &MapFile, r: Ref) -> Option<Entry> {
    let i = r.index;
    Some(match r.kind {
        Kind::Object => Entry::Object(map.object.get(i)?.clone()),
        Kind::Teleport => Entry::Teleport(map.teleport.get(i)?.clone()),
        Kind::Waypoint => Entry::Waypoint(map.waypoint.get(i)?.clone()),
        Kind::Zone => Entry::Zone(map.zone.get(i)?.clone()),
        Kind::Spawn => Entry::Spawn(map.spawn.get(i)?.clone()),
        Kind::Native => Entry::Native(map.native.get(i)?.clone()),
        Kind::PlayerSpawn => Entry::PlayerSpawn(map.player_spawn.get(i)?.clone()),
    })
}

/// Apaga as entradas (índices inválidos são ignorados).
pub fn remove(map: &mut MapFile, refs: &BTreeSet<Ref>) {
    // De trás para frente: apagar um índice não mexe nos menores.
    for r in refs.iter().rev() {
        let i = r.index;
        if i >= r.kind.len(map) {
            continue;
        }
        match r.kind {
            Kind::Object => drop(map.object.remove(i)),
            Kind::Teleport => drop(map.teleport.remove(i)),
            Kind::Waypoint => drop(map.waypoint.remove(i)),
            Kind::Zone => drop(map.zone.remove(i)),
            Kind::Spawn => drop(map.spawn.remove(i)),
            Kind::Native => drop(map.native.remove(i)),
            Kind::PlayerSpawn => drop(map.player_spawn.remove(i)),
        }
    }
}

/// Posição da entrada (centro, no caso de zonas e regras nativas).
pub fn position(map: &MapFile, r: Ref) -> Option<[f32; 3]> {
    let i = r.index;
    Some(match r.kind {
        Kind::Object => map.object.get(i)?.position,
        Kind::Teleport => map.teleport.get(i)?.position,
        Kind::Waypoint => map.waypoint.get(i)?.position,
        Kind::Zone => map.zone.get(i)?.center,
        Kind::Spawn => map.spawn.get(i)?.position,
        Kind::Native => map.native.get(i)?.center,
        Kind::PlayerSpawn => map.player_spawn.get(i)?.position,
    })
}

pub fn set_position(map: &mut MapFile, r: Ref, p: [f32; 3]) {
    let i = r.index;
    let slot = match r.kind {
        Kind::Object => map.object.get_mut(i).map(|o| &mut o.position),
        Kind::Teleport => map.teleport.get_mut(i).map(|t| &mut t.position),
        Kind::Waypoint => map.waypoint.get_mut(i).map(|w| &mut w.position),
        Kind::Zone => map.zone.get_mut(i).map(|z| &mut z.center),
        Kind::Spawn => map.spawn.get_mut(i).map(|s| &mut s.position),
        Kind::Native => map.native.get_mut(i).map(|n| &mut n.center),
        Kind::PlayerSpawn => map.player_spawn.get_mut(i).map(|p| &mut p.position),
    };
    if let Some(slot) = slot {
        *slot = p;
    }
}

/// Giro (graus) das entradas que têm um: objetos, pontos de viagem, zonas retangulares, spawns e
/// nascimentos. Teleportes giram só no destino (`destination_yaw`).
pub fn yaw(map: &MapFile, r: Ref) -> Option<f32> {
    let i = r.index;
    match r.kind {
        Kind::Object => map.object.get(i).map(|o| o.rotation[1]),
        Kind::Waypoint => map.waypoint.get(i).map(|w| w.yaw),
        Kind::Zone => map
            .zone
            .get(i)
            .filter(|z| z.shape == ZoneShape::Box)
            .map(|z| z.yaw),
        Kind::Spawn => map.spawn.get(i).map(|s| s.yaw),
        Kind::PlayerSpawn => map.player_spawn.get(i).map(|p| p.yaw),
        Kind::Teleport | Kind::Native => None,
    }
}

pub fn set_yaw(map: &mut MapFile, r: Ref, yaw: f32) {
    let i = r.index;
    let slot = match r.kind {
        Kind::Object => map.object.get_mut(i).map(|o| &mut o.rotation[1]),
        Kind::Waypoint => map.waypoint.get_mut(i).map(|w| &mut w.yaw),
        Kind::Zone => map.zone.get_mut(i).map(|z| &mut z.yaw),
        Kind::Spawn => map.spawn.get_mut(i).map(|s| &mut s.yaw),
        Kind::PlayerSpawn => map.player_spawn.get_mut(i).map(|p| &mut p.yaw),
        Kind::Teleport | Kind::Native => None,
    };
    if let Some(slot) = slot {
        *slot = normalize_yaw(yaw);
    }
}

/// **Destino** da entrada nos sistemas de navegação (origem → alcance → destino) e o giro na
/// chegada: o destino do teleporte, a chegada da viagem rápida (o próprio marcador, se ela não tem
/// uma) e o ponto de renascer da zona (sem giro; `None` se a zona não tem). Outros tipos: `None`.
pub fn destination(map: &MapFile, r: Ref) -> Option<([f32; 3], Option<f32>)> {
    let i = r.index;
    match r.kind {
        Kind::Teleport => map
            .teleport
            .get(i)
            .map(|t| (t.destination, Some(t.destination_yaw))),
        Kind::Waypoint => map.waypoint.get(i).map(|w| {
            let (p, yaw) = w.arrival_point();
            (p, Some(yaw))
        }),
        Kind::Zone => map.zone.get(i).and_then(|z| z.respawn).map(|p| (p, None)),
        _ => None,
    }
}

/// O tipo tem um destino que dá para escolher (teleporte, viagem rápida, renascer da zona).
pub fn has_destination(kind: Kind) -> bool {
    matches!(kind, Kind::Teleport | Kind::Waypoint | Kind::Zone)
}

/// Põe o **destino** da entrada em `p` (e o giro na chegada, se vier e o tipo tiver um). Na viagem
/// rápida, cria o destino próprio (`arrival`); na zona, liga o renascer. `false` se a entrada não
/// tem destino.
pub fn set_destination(map: &mut MapFile, r: Ref, p: [f32; 3], yaw: Option<f32>) -> bool {
    let i = r.index;
    match r.kind {
        Kind::Teleport => {
            let Some(t) = map.teleport.get_mut(i) else {
                return false;
            };
            t.destination = p;
            if let Some(yaw) = yaw {
                t.destination_yaw = normalize_yaw(yaw);
            }
        }
        Kind::Waypoint => {
            let Some(w) = map.waypoint.get_mut(i) else {
                return false;
            };
            w.arrival = Some(p);
            if let Some(yaw) = yaw {
                w.arrival_yaw = Some(normalize_yaw(yaw));
            }
        }
        Kind::Zone => {
            let Some(z) = map.zone.get_mut(i) else {
                return false;
            };
            z.respawn = Some(p);
        }
        _ => return false,
    }
    true
}

/// Giro em `(-180, 180]`.
pub fn normalize_yaw(yaw: f32) -> f32 {
    let mut y = yaw % 360.0;
    if y > 180.0 {
        y -= 360.0;
    } else if y <= -180.0 {
        y += 360.0;
    }
    y
}

/// Id da entrada (`None` para regras nativas).
pub fn id(map: &MapFile, r: Ref) -> Option<&str> {
    let i = r.index;
    match r.kind {
        Kind::Object => map.object.get(i).map(|o| o.id.as_str()),
        Kind::Teleport => map.teleport.get(i).map(|t| t.id.as_str()),
        Kind::Waypoint => map.waypoint.get(i).map(|w| w.id.as_str()),
        Kind::Zone => map.zone.get(i).map(|z| z.id.as_str()),
        Kind::Spawn => map.spawn.get(i).map(|s| s.id.as_str()),
        Kind::Native => None,
        Kind::PlayerSpawn => map.player_spawn.get(i).map(|p| p.id.as_str()),
    }
}

/// Nome legível da entrada para listas e problemas.
pub fn title(map: &MapFile, r: Ref) -> String {
    let i = r.index;
    let named = |id: &str, name: &str| {
        if name.trim().is_empty() {
            id.to_owned()
        } else {
            format!("{name} ({id})")
        }
    };
    match r.kind {
        Kind::Object => map.object.get(i).map(|o| match o.kind {
            ObjectType::Label if o.name.is_empty() => named(&o.id, &o.label.text),
            _ => named(&o.id, &o.name),
        }),
        Kind::Teleport => map.teleport.get(i).map(|t| named(&t.id, &t.name)),
        Kind::Waypoint => map.waypoint.get(i).map(|w| named(&w.id, &w.name)),
        Kind::Zone => map.zone.get(i).map(|z| named(&z.id, &z.name)),
        Kind::Spawn => map
            .spawn
            .get(i)
            .map(|s| format!("{} × {} ({})", s.count, s.entity, s.id)),
        Kind::Native => map.native.get(i).map(|n| {
            if n.note.trim().is_empty() {
                format!("#{} {}", i + 1, n.class)
            } else {
                format!("#{} {} — {}", i + 1, n.class, n.note)
            }
        }),
        Kind::PlayerSpawn => map.player_spawn.get(i).map(|p| named(&p.id, &p.name)),
    }
    .unwrap_or_default()
}

/// Ids já usados, por tipo: o arquivo do editor, as outras camadas e (para spawns) o `content/`.
#[derive(Debug, Default, Clone)]
pub struct TakenIds(HashMap<Kind, HashSet<String>>);

impl TakenIds {
    pub fn collect(maps: &[&MapFile], content: Option<&ContentPack>) -> Self {
        let mut taken = Self::default();
        for map in maps {
            for r in all_refs(map) {
                if let Some(id) = id(map, r) {
                    taken.insert(r.kind, id);
                }
            }
        }
        if let Some(content) = content {
            for id in content.spawns.keys() {
                taken.insert(Kind::Spawn, id);
            }
        }
        taken
    }

    pub fn contains(&self, kind: Kind, id: &str) -> bool {
        self.0.get(&kind).is_some_and(|s| s.contains(id))
    }

    pub fn insert(&mut self, kind: Kind, id: &str) {
        self.0.entry(kind).or_default().insert(id.to_owned());
    }

    /// Gera e reserva um id livre a partir de `base` (`porta` → `porta_1`, `porta_2`...; a
    /// partir de `porta_7`, tenta `porta_8` primeiro).
    pub fn fresh(&mut self, kind: Kind, base: &str) -> String {
        let start = trailing_number(base).map_or(1, |n| n.saturating_add(1));
        let base = id_base(base);
        let id = (start..)
            .map(|n| format!("{base}_{n}"))
            .find(|candidate| !self.contains(kind, candidate))
            .unwrap_or_else(|| base.clone());
        self.insert(kind, &id);
        id
    }
}

/// Número no fim de um id (`porta_7` → 7).
fn trailing_number(id: &str) -> Option<u64> {
    let (_, tail) = id.rsplit_once(|c: char| !c.is_ascii_digit())?;
    tail.parse().ok()
}

/// Base de id válida: minúsculas, `a-z0-9_`, sem o sufixo numérico (`Porta Norte_3` →
/// `porta_norte`) e curta o bastante para caber o número.
pub fn id_base(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'a',
            'é' | 'ê' | 'É' | 'Ê' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'o',
            'ú' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    // Tira o "_N" final para não gerar "porta_1_1".
    while let Some(pos) = out.rfind('_') {
        let tail = &out[pos + 1..];
        if tail.is_empty() || tail.bytes().all(|b| b.is_ascii_digit()) {
            out.truncate(pos);
        } else {
            break;
        }
    }
    out.truncate(ID_MAX - 8);
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "item".to_owned()
    } else {
        out
    }
}

/// Entrada nova de uma categoria em `at`, com id livre e valores iniciais razoáveis.
pub fn new_entry(
    category: Category,
    at: [f32; 3],
    taken: &mut TakenIds,
    content: Option<&ContentPack>,
    map: &MapFile,
) -> Entry {
    let kind = category.kind();
    let id = if kind == Kind::Native {
        String::new()
    } else {
        taken.fresh(kind, category.id_base())
    };
    let object = |kind: ObjectType| {
        let mut o = ObjectDef::new(id.clone(), kind, arcantia_server::map::to_vec(at));
        o.archetype = archetypes::default_for(category)
            .unwrap_or_default()
            .to_owned();
        o
    };
    match category {
        Category::Prop => Entry::Object(object(ObjectType::Prop)),
        Category::Door => Entry::Object(object(ObjectType::Door)),
        Category::Chest => Entry::Object(object(ObjectType::Chest)),
        Category::Label => {
            let mut o = object(ObjectType::Label);
            o.label.text = "Texto".into();
            Entry::Object(o)
        }
        Category::Teleport => Entry::Teleport(TeleportDef {
            id,
            name: String::new(),
            position: at,
            radius: 150.0,
            destination: [at[0] + 1000.0, at[1], at[2]],
            destination_yaw: 0.0,
            level_required: 0,
            archetype: None,
            cooldown_secs: 3,
            enabled: true,
        }),
        Category::Waypoint => Entry::Waypoint(WaypointDef::new(
            id,
            format!("Ponto de viagem {}", map.waypoint.len() + 1),
            at,
        )),
        Category::Zone => Entry::Zone(ZoneDef {
            name: format!("Zona {}", map.zone.len() + 1),
            id,
            shape: ZoneShape::Circle,
            center: at,
            radius: 2000.0,
            size: [4000.0, 4000.0],
            yaw: 0.0,
            pvp: None,
            safe: false,
            announce: true,
            respawn: None,
            priority: 0,
            enabled: true,
        }),
        Category::Spawn => Entry::Spawn(SpawnDef {
            id,
            entity: content
                .and_then(|c| c.creatures.keys().chain(c.npcs.keys()).next().cloned())
                .unwrap_or_default(),
            position: at,
            yaw: 0.0,
            count: 1,
            radius: 0.0,
            respawn_secs: None,
            enabled: true,
        }),
        Category::Native => Entry::Native(NativeRuleDef {
            class: String::new(),
            center: at,
            radius: 1000.0,
            action: arcantia_protocol::NativeRuleAction::Hide,
            note: String::new(),
        }),
        Category::PlayerSpawn => Entry::PlayerSpawn(PlayerSpawnDef {
            id,
            name: String::new(),
            position: at,
            yaw: 0.0,
            default: !map.player_spawn.iter().any(|p| p.default),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_unique_valid_and_skip_taken_ones() {
        let mut map = MapFile::default();
        let mut taken = TakenIds::default();
        // Outra camada já usa porta_1; o content usa spawn_1.
        let other = MapFile {
            object: vec![ObjectDef::new(
                "porta_1",
                ObjectType::Door,
                arcantia_protocol::Vec3::ZERO,
            )],
            ..MapFile::default()
        };
        let mut content = ContentPack::default();
        content.spawns.insert(
            "spawn_1".into(),
            SpawnDef {
                id: "spawn_1".into(),
                entity: "x".into(),
                position: [0.0; 3],
                yaw: 0.0,
                count: 1,
                radius: 0.0,
                respawn_secs: None,
                enabled: true,
            },
        );
        let mut taken_all = TakenIds::collect(&[&other, &map], Some(&content));
        let a = new_entry(Category::Door, [0.0; 3], &mut taken_all, None, &map);
        let b = new_entry(Category::Door, [0.0; 3], &mut taken_all, None, &map);
        let s = new_entry(Category::Spawn, [0.0; 3], &mut taken_all, None, &map);
        assert_eq!(a.id(), Some("porta_2"));
        assert_eq!(b.id(), Some("porta_3"));
        assert_eq!(s.id(), Some("spawn_2"));
        a.push_into(&mut map);
        b.push_into(&mut map);
        s.push_into(&mut map);

        // Tipos diferentes podem repetir o id (validate_map confere por tipo).
        assert_eq!(taken.fresh(Kind::Zone, "porta"), "porta_1");
        assert_eq!(taken.fresh(Kind::Zone, "Porta Norte 7"), "porta_norte_8");
        assert_eq!(taken.fresh(Kind::Zone, "Ação!!"), "acao_1");
        assert_eq!(taken.fresh(Kind::Zone, "porta_1"), "porta_2");
        assert_eq!(taken.fresh(Kind::Zone, "***"), "item_1");
        let long = taken.fresh(Kind::Zone, &"x".repeat(200));
        assert!(arcantia_protocol::validate::content_id(&long), "{long}");

        let mut merged = other.clone();
        merged.extend(map.clone());
        let errors = arcantia_server::map::validate_map(&merged, None);
        assert!(
            !errors.iter().any(|e| e.contains("id")),
            "ids gerados válidos: {errors:?}"
        );
    }

    /// Destino de cada sistema: teleporte, viagem rápida (com e sem chegada própria) e zona.
    #[test]
    fn destination_of_each_navigation_system() {
        let mut map = MapFile::default();
        let mut taken = TakenIds::default();
        let at = [100.0, 200.0, 30.0];
        let t = new_entry(Category::Teleport, at, &mut taken, None, &map).push_into(&mut map);
        let w = new_entry(Category::Waypoint, at, &mut taken, None, &map).push_into(&mut map);
        let z = new_entry(Category::Zone, at, &mut taken, None, &map).push_into(&mut map);
        // Sem destino próprio, a viagem rápida chega no marcador; a zona não renasce em lugar
        // nenhum; o teleporte novo já nasce com o destino fora do raio.
        assert_eq!(destination(&map, w), Some((at, Some(0.0))));
        assert_eq!(destination(&map, z), None);
        assert_eq!(
            destination(&map, t),
            Some(([1100.0, 200.0, 30.0], Some(0.0)))
        );
        let errors = arcantia_server::map::validate_map(&map, None);
        assert!(errors.is_empty(), "{errors:?}");

        let o = new_entry(Category::Label, at, &mut taken, None, &map).push_into(&mut map);
        let there = [5_000.0, -10.0, 70.0];
        assert!(set_destination(&mut map, w, there, Some(270.0)));
        assert_eq!(map.waypoint[0].arrival, Some(there));
        assert_eq!(map.waypoint[0].arrival_yaw, Some(-90.0));
        assert_eq!(map.waypoint[0].position, at, "a origem não muda");
        assert!(set_destination(&mut map, z, there, Some(10.0)));
        assert_eq!(destination(&map, z), Some((there, None)));
        assert!(set_destination(&mut map, t, there, None));
        assert_eq!(destination(&map, t), Some((there, Some(0.0))));
        assert!(!set_destination(&mut map, o, there, None));
        assert!(!has_destination(Kind::Object) && has_destination(Kind::Waypoint));
    }
}
