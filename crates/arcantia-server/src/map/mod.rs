//! **Mapa do servidor**: a fonte de verdade do que existe no mundo além do terreno do jogo.
//!
//! Arquivos TOML na pasta `map_dir` (na raiz do `server.toml`; padrão `mapa/`, ao lado de `content/`),
//! lidos em ordem alfabética e somados ([`MapPack`]). O editor do painel (`arcantia-host`) grava só o
//! arquivo [`EDITOR_FILE`]; os outros arquivos são camadas que o dono escreve à mão (o editor os
//! mostra, mas não altera).
//!
//! O que um mapa tem ([`model`]): objetos (cenário, portas, baús, textos), teleportes, pontos de
//! viagem rápida, zonas, spawns de criaturas/NPCs, regras sobre o que é nativo do jogo e pontos
//! de nascimento. O mundo (`crate::world`) aplica o mapa e o mod materializa no jogo
//! (`arcantia_protocol::world_map`). Formato documentado em `docs/map.md`.

pub mod model;

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use arcantia_protocol::validate;

use crate::content::ContentPack;
pub use model::{
    ChestDef, DoorDef, LabelDef, MapFile, NativeRuleDef, ObjectDef, ObjectType, PlayerSpawnDef,
    TeleportDef, WaypointDef, ZoneDef, ZoneShape, to_array, to_vec,
};

/// Arquivo do mapa que o editor do painel grava (dentro de `map_dir`).
pub const EDITOR_FILE: &str = "mundo.toml";
/// Limite de entradas somando todos os arquivos (o mundo precisa caber na memória e no editor).
pub const MAP_ENTRIES_MAX: usize = 100_000;
/// Coordenada máxima aceita (cm): bem além do maior mapa do jogo.
pub const COORD_MAX: f32 = 10_000_000.0;
/// Criaturas/NPCs que os `[[spawn]]` do mapa colocam no mundo, somados (`count`).
pub const MAP_SPAWNED_MAX: u32 = 5_000;

/// Um arquivo lido.
#[derive(Debug, Clone, PartialEq)]
pub struct MapSource {
    pub path: PathBuf,
    pub map: MapFile,
}

/// Mapa carregado: todos os arquivos da pasta, na ordem em que foram somados.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapPack {
    pub dir: PathBuf,
    pub sources: Vec<MapSource>,
}

#[derive(Debug, thiserror::Error)]
pub enum MapError {
    #[error("não foi possível ler {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: TOML inválido: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("não foi possível gravar {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("mapa inválido:\n  - {}", .0.join("\n  - "))]
    Invalid(Vec<String>),
}

impl MapPack {
    /// Lê todos os `.toml` de `dir` (recursivo, em ordem alfabética), sem validar. Pasta ausente =
    /// mapa vazio.
    pub fn read(dir: &Path) -> Result<Self, MapError> {
        let mut pack = Self {
            dir: dir.to_path_buf(),
            sources: Vec::new(),
        };
        if !dir.exists() {
            return Ok(pack);
        }
        let mut paths = Vec::new();
        collect_toml(dir, &mut paths)?;
        paths.sort();
        for path in paths {
            let text = std::fs::read_to_string(&path).map_err(|source| MapError::Io {
                path: path.clone(),
                source,
            })?;
            let map = parse(&path, &text)?;
            pack.sources.push(MapSource { path, map });
        }
        Ok(pack)
    }

    /// Lê e valida contra o conteúdo (spawns, itens do saque, chaves).
    pub fn load(dir: &Path, content: &ContentPack) -> Result<Self, MapError> {
        let pack = Self::read(dir)?;
        let errors = validate_map(&pack.merged(), Some(content));
        if errors.is_empty() {
            Ok(pack)
        } else {
            Err(MapError::Invalid(errors))
        }
    }

    /// Todos os arquivos somados: o mapa que vale no mundo.
    pub fn merged(&self) -> MapFile {
        let mut all = MapFile::default();
        for source in &self.sources {
            all.extend(source.map.clone());
        }
        all
    }

    /// Caminho do arquivo do editor ([`EDITOR_FILE`]).
    pub fn editor_path(&self) -> PathBuf {
        self.dir.join(EDITOR_FILE)
    }

    /// O arquivo do editor (vazio se ainda não existe).
    pub fn editor_map(&self) -> MapFile {
        let path = self.editor_path();
        self.sources
            .iter()
            .find(|s| s.path == path)
            .map(|s| s.map.clone())
            .unwrap_or_default()
    }

    /// As outras camadas somadas (o que o editor mostra sem alterar).
    pub fn other_layers(&self) -> MapFile {
        let path = self.editor_path();
        let mut all = MapFile::default();
        for source in self.sources.iter().filter(|s| s.path != path) {
            all.extend(source.map.clone());
        }
        all
    }

    /// O mapa que valeria com `editor` no lugar do arquivo do editor.
    pub fn with_editor(&self, editor: &MapFile) -> MapFile {
        let mut all = self.other_layers();
        all.extend(editor.clone());
        all
    }
}

/// Lê um arquivo do mapa.
pub fn parse(path: &Path, text: &str) -> Result<MapFile, MapError> {
    toml::from_str(text).map_err(|e| MapError::Parse {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// Grava um arquivo do mapa (num temporário e depois troca, para nunca deixar um arquivo pela
/// metade). Cria a pasta se preciso.
pub fn save(path: &Path, map: &MapFile) -> Result<(), MapError> {
    let write_err = |source| MapError::Write {
        path: path.to_path_buf(),
        source,
    };
    let body =
        toml::to_string_pretty(map).map_err(|e| write_err(std::io::Error::other(e.to_string())))?;
    let text = format!(
        "# Mapa do servidor gravado pelo editor do painel (arcantia-host).\n\
         # Pode ser editado à mão com o servidor desligado; formato em docs/map.md.\n\n{body}"
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(write_err)?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(write_err)?;
    std::fs::rename(&tmp, path).map_err(write_err)
}

/// Problemas do mapa (vazio = válido). Com `content`, confere também spawns, itens do saque e
/// chaves das portas.
pub fn validate_map(map: &MapFile, content: Option<&ContentPack>) -> Vec<String> {
    let mut errors = Vec::new();
    if map.len() > MAP_ENTRIES_MAX {
        errors.push(format!(
            "o mapa tem {} entradas (máximo {MAP_ENTRIES_MAX})",
            map.len()
        ));
    }
    let mut ids = Ids::default();

    for o in &map.object {
        let at = format!("objeto \"{}\"", o.id);
        ids.check("objeto", &o.id, &mut errors);
        text(&at, "name", &o.name, &mut errors);
        position(&at, "position", o.position, &mut errors);
        finite(&at, "rotation", &o.rotation, &mut errors);
        if !o
            .scale
            .iter()
            .all(|s| s.is_finite() && *s > 0.0 && *s <= 100.0)
        {
            errors.push(format!("{at}: scale precisa ficar entre 0 e 100"));
        }
        if o.kind.needs_archetype() || !o.archetype.is_empty() {
            archetype(&at, &o.archetype, &mut errors);
        }
        match o.kind {
            ObjectType::Door => {
                if let Some(key) = &o.door.key_item {
                    item(&at, key, content, &mut errors);
                }
            }
            ObjectType::Chest => {
                if o.chest.gold.min > o.chest.gold.max {
                    errors.push(format!("{at}: chest.gold.min maior que max"));
                }
                for loot in &o.chest.loot {
                    item(&at, &loot.item, content, &mut errors);
                    if !(0.0..=1.0).contains(&loot.chance) || loot.min > loot.max {
                        errors.push(format!(
                            "{at}: saque \"{}\" com chance fora de 0..1 ou min > max",
                            loot.item
                        ));
                    }
                }
            }
            ObjectType::Label => {
                if o.label.text.trim().is_empty() {
                    errors.push(format!("{at}: label.text vazio"));
                }
                text(&at, "label.text", &o.label.text, &mut errors);
            }
            ObjectType::Prop => {}
        }
    }

    for t in &map.teleport {
        let at = format!("teleporte \"{}\"", t.id);
        ids.check("teleporte", &t.id, &mut errors);
        text(&at, "name", &t.name, &mut errors);
        position(&at, "position", t.position, &mut errors);
        radius(&at, "radius", t.radius, &mut errors);
        destination(&at, "destination", t.destination, &mut errors);
        finite(&at, "destination_yaw", &[t.destination_yaw], &mut errors);
        let gap = to_vec(t.position).distance(to_vec(t.destination));
        if gap.is_finite() && t.radius.is_finite() && gap <= t.radius {
            errors.push(format!(
                "{at}: destination fica dentro do próprio raio de entrada ({:.1} m da origem, \
                 raio {:.1} m): o jogador chegaria em cima do teleporte. Afaste o destino ou \
                 diminua o radius",
                gap / 100.0,
                t.radius / 100.0
            ));
        }
        if let Some(a) = &t.archetype {
            archetype(&at, a, &mut errors);
        }
    }

    for w in &map.waypoint {
        let at = format!("ponto de viagem \"{}\"", w.id);
        ids.check("ponto de viagem", &w.id, &mut errors);
        text(&at, "name", &w.name, &mut errors);
        if w.name.trim().is_empty() {
            errors.push(format!("{at}: name vazio"));
        }
        position(&at, "position", w.position, &mut errors);
        reachable(&at, "position", w.position, &mut errors);
        radius(&at, "discover_radius", w.discover_radius, &mut errors);
        finite(&at, "yaw", &[w.yaw], &mut errors);
        if let Some(a) = w.arrival {
            destination(&at, "arrival", a, &mut errors);
        }
        if let Some(yaw) = w.arrival_yaw {
            finite(&at, "arrival_yaw", &[yaw], &mut errors);
        }
        if let Some(a) = &w.archetype {
            archetype(&at, a, &mut errors);
        }
    }
    if map.waypoint.len() > arcantia_protocol::world_map::WAYPOINTS_MAX {
        errors.push(format!(
            "pontos de viagem demais: {} (máximo {})",
            map.waypoint.len(),
            arcantia_protocol::world_map::WAYPOINTS_MAX
        ));
    }

    for z in &map.zone {
        let at = format!("zona \"{}\"", z.id);
        ids.check("zona", &z.id, &mut errors);
        text(&at, "name", &z.name, &mut errors);
        position(&at, "center", z.center, &mut errors);
        match z.shape {
            ZoneShape::Circle => radius(&at, "radius", z.radius, &mut errors),
            ZoneShape::Box => {
                radius(&at, "size[0]", z.size[0], &mut errors);
                radius(&at, "size[1]", z.size[1], &mut errors);
            }
        }
        if let Some(r) = z.respawn {
            destination(&at, "respawn", r, &mut errors);
        }
    }

    let entities: BTreeSet<&str> = content
        .map(|c| {
            c.creatures
                .keys()
                .chain(c.npcs.keys())
                .map(String::as_str)
                .collect()
        })
        .unwrap_or_default();
    for s in &map.spawn {
        let at = format!("spawn \"{}\"", s.id);
        ids.check("spawn", &s.id, &mut errors);
        if content.is_some_and(|c| c.spawns.contains_key(&s.id)) {
            errors.push(format!("{at}: id já usado em content/"));
        }
        if content.is_some() && !entities.contains(s.entity.as_str()) {
            errors.push(format!(
                "{at}: entity \"{}\" não é criatura nem NPC do conteúdo",
                s.entity
            ));
        }
        position(&at, "position", s.position, &mut errors);
        if s.count == 0 || s.count > 100 {
            errors.push(format!("{at}: count precisa ficar entre 1 e 100"));
        }
    }
    let spawned: u64 = map
        .spawn
        .iter()
        .filter(|s| s.enabled)
        .map(|s| u64::from(s.count))
        .sum();
    if spawned > u64::from(MAP_SPAWNED_MAX) {
        errors.push(format!(
            "os spawns do mapa somam {spawned} criaturas/NPCs (máximo {MAP_SPAWNED_MAX})"
        ));
    }

    for (i, n) in map.native.iter().enumerate() {
        let at = format!("regra nativa #{} (\"{}\")", i + 1, n.class);
        if !validate::class_pattern(&n.class) {
            errors.push(format!(
                "{at}: class precisa ser nome de classe (letras, números, _) com * opcional"
            ));
        }
        position(&at, "center", n.center, &mut errors);
        if !n.radius.is_finite() || n.radius < 0.0 {
            errors.push(format!("{at}: radius inválido"));
        }
    }
    if map.native.len() > arcantia_protocol::world_map::NATIVE_RULES_MAX {
        errors.push(format!(
            "regras nativas demais: {} (máximo {})",
            map.native.len(),
            arcantia_protocol::world_map::NATIVE_RULES_MAX
        ));
    }

    for p in &map.player_spawn {
        let at = format!("nascimento \"{}\"", p.id);
        ids.check("nascimento", &p.id, &mut errors);
        text(&at, "name", &p.name, &mut errors);
        position(&at, "position", p.position, &mut errors);
        reachable(&at, "position", p.position, &mut errors);
        finite(&at, "yaw", &[p.yaw], &mut errors);
    }
    errors
}

/// Ids únicos por tipo de entrada.
#[derive(Default)]
struct Ids(HashSet<(&'static str, String)>);

impl Ids {
    fn check(&mut self, kind: &'static str, id: &str, errors: &mut Vec<String>) {
        if !validate::content_id(id) {
            errors.push(format!(
                "{kind} \"{id}\": id precisa ter de 1 a 64 caracteres a-z, 0-9 ou _"
            ));
        }
        if !self.0.insert((kind, id.to_owned())) {
            errors.push(format!("{kind} \"{id}\": id repetido"));
        }
    }
}

fn text(at: &str, field: &str, value: &str, errors: &mut Vec<String>) {
    if !validate::map_text(value) {
        errors.push(format!(
            "{at}: {field} longo demais ou com caracteres de controle"
        ));
    }
}

fn finite(at: &str, field: &str, values: &[f32], errors: &mut Vec<String>) {
    if !values.iter().all(|v| v.is_finite()) {
        errors.push(format!("{at}: {field} com número inválido"));
    }
}

fn position(at: &str, field: &str, p: [f32; 3], errors: &mut Vec<String>) {
    if !p.iter().all(|v| v.is_finite() && v.abs() <= COORD_MAX) {
        errors.push(format!("{at}: {field} fora do mundo"));
    }
}

/// Lugar onde o **jogador** vai parar (destino de teleporte, ponto de viagem, renascimento,
/// nascimento): precisa caber nos limites que o servidor aceita para a posição de um jogador
/// ([`validate::WORLD_BOUND`]), senão o teleporte seria recusado na hora de acontecer.
fn reachable(at: &str, field: &str, p: [f32; 3], errors: &mut Vec<String>) {
    let inside = p
        .iter()
        .all(|v| !v.is_finite() || v.abs() <= validate::WORLD_BOUND);
    if !inside {
        errors.push(format!(
            "{at}: {field} fora da área onde um jogador pode estar (até {} cm em cada eixo)",
            validate::WORLD_BOUND
        ));
    }
}

/// **Destino** de um sistema de navegação (teleporte, chegada da viagem rápida, renascer da zona):
/// dentro do mundo, onde um jogador pode estar, e não esquecido em `[0, 0, 0]` (o valor que um
/// campo em branco teria; nada do mapa do jogo fica exatamente na origem).
fn destination(at: &str, field: &str, p: [f32; 3], errors: &mut Vec<String>) {
    position(at, field, p, errors);
    reachable(at, field, p, errors);
    if p == [0.0; 3] {
        errors.push(format!(
            "{at}: {field} ficou em [0, 0, 0], provavelmente esquecido. Use a posição real do \
             destino (no editor: \"destino = posição do jogador\")"
        ));
    }
}

fn radius(at: &str, field: &str, value: f32, errors: &mut Vec<String>) {
    if !value.is_finite() || value <= 0.0 || value > COORD_MAX {
        errors.push(format!("{at}: {field} precisa ser maior que 0"));
    }
}

fn archetype(at: &str, value: &str, errors: &mut Vec<String>) {
    if !validate::class_name(value) {
        errors.push(format!(
            "{at}: archetype precisa ser o nome de uma classe do jogo (letras, números e _)"
        ));
    }
}

fn item(at: &str, id: &str, content: Option<&ContentPack>, errors: &mut Vec<String>) {
    if content.is_some_and(|c| !c.items.contains_key(id)) {
        errors.push(format!("{at}: item \"{id}\" não existe no conteúdo"));
    }
}

fn collect_toml(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), MapError> {
    let entries = std::fs::read_dir(dir).map_err(|source| MapError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_toml(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{NativeRuleAction, Vec3};

    fn sample() -> MapFile {
        let mut door = ObjectDef::new("porta_torre", ObjectType::Door, Vec3::new(1.0, 2.0, 3.0));
        door.archetype = "BP_Door_Template_C".into();
        door.door.locked = true;
        MapFile {
            object: vec![door],
            teleport: vec![TeleportDef {
                id: "torre_para_vila".into(),
                name: "Para a vila".into(),
                position: [0.0; 3],
                radius: 150.0,
                destination: [1_000.0, 0.0, 0.0],
                destination_yaw: 90.0,
                level_required: 0,
                archetype: None,
                cooldown_secs: 3,
                enabled: true,
            }],
            waypoint: vec![{
                let mut w = WaypointDef::new("vila", "Vila", [5_000.0, 0.0, 0.0]);
                w.arrival = Some([5_300.0, 0.0, 10.0]);
                w.arrival_yaw = Some(45.0);
                w
            }],
            native: vec![NativeRuleDef {
                class: "BP_HW_RavenclawArmor_C".into(),
                center: [0.0; 3],
                radius: 0.0,
                action: NativeRuleAction::Keep,
                note: String::new(),
            }],
            ..MapFile::default()
        }
    }

    #[test]
    fn toml_roundtrip_and_valid() {
        let map = sample();
        assert!(validate_map(&map, None).is_empty());
        let text = toml::to_string_pretty(&map).unwrap();
        let back = parse(Path::new("x.toml"), &text).unwrap();
        assert_eq!(back, map);
    }

    #[test]
    fn problems_are_reported() {
        let mut map = sample();
        map.object.push(map.object[0].clone());
        map.object[1].archetype = "classe errada".into();
        map.teleport[0].radius = 0.0;
        map.native[0].class = "**".into();
        // Dentro de COORD_MAX, mas além de onde um jogador pode estar.
        map.teleport[0].destination = [5_000_000.0, 0.0, 0.0];
        let errors = validate_map(&map, Some(&ContentPack::default())).join("\n");
        assert!(
            errors.contains("destination fora da área onde um jogador pode estar"),
            "{errors}"
        );
        assert!(errors.contains("id repetido"), "{errors}");
        assert!(errors.contains("archetype"), "{errors}");
        assert!(errors.contains("radius"), "{errors}");
        assert!(errors.contains("regra nativa"), "{errors}");
    }

    /// Mapas antigos (sem `arrival`) continuam válidos: a chegada é o próprio marcador.
    #[test]
    fn waypoint_without_arrival_lands_on_the_marker() {
        let text = r#"
[[waypoint]]
id = "praca"
name = "Praça"
position = [100.0, 200.0, 300.0]
yaw = 90.0
"#;
        let map = parse(Path::new("antigo.toml"), text).unwrap();
        let w = &map.waypoint[0];
        assert_eq!((w.arrival, w.arrival_yaw), (None, None));
        assert_eq!(w.arrival_point(), ([100.0, 200.0, 300.0], 90.0));
        assert!(validate_map(&map, None).is_empty());
        // Gravado de novo, continua sem os campos novos.
        let again = toml::to_string_pretty(&map).unwrap();
        assert!(!again.contains("arrival"), "{again}");

        let mut only_yaw = w.clone();
        only_yaw.arrival_yaw = Some(-30.0);
        assert_eq!(only_yaw.arrival_point(), ([100.0, 200.0, 300.0], -30.0));
        let sample = sample();
        assert_eq!(
            sample.waypoint[0].arrival_point(),
            ([5_300.0, 0.0, 10.0], 45.0)
        );
    }

    fn errors_of(map: &MapFile) -> String {
        validate_map(map, None).join("\n")
    }

    #[test]
    fn teleport_landing_inside_its_own_radius_is_refused() {
        let mut map = sample();
        map.teleport[0].destination = [120.0, 0.0, 0.0];
        let errors = errors_of(&map);
        assert!(
            errors
                .contains("teleporte \"torre_para_vila\": destination fica dentro do próprio raio"),
            "{errors}"
        );
        // Na borda conta como dentro (a área inclui o raio); um pouco além, vale.
        map.teleport[0].destination = [150.0, 0.0, 0.0];
        assert!(errors_of(&map).contains("dentro do próprio raio"));
        map.teleport[0].destination = [151.0, 0.0, 0.0];
        assert!(errors_of(&map).is_empty(), "{}", errors_of(&map));
        // A área é uma esfera: logo acima da origem também é dentro.
        map.teleport[0].destination = [0.0, 0.0, 100.0];
        assert!(errors_of(&map).contains("dentro do próprio raio"));
    }

    #[test]
    fn destinations_forgotten_at_the_origin_are_refused() {
        let mut map = sample();
        map.teleport[0].position = [10_000.0, 0.0, 0.0];
        map.teleport[0].destination = [0.0; 3];
        map.waypoint[0].arrival = Some([0.0; 3]);
        map.zone.push(ZoneDef {
            id: "arena".into(),
            name: "Arena".into(),
            shape: ZoneShape::Circle,
            center: [1.0, 2.0, 3.0],
            radius: 500.0,
            size: [0.0; 2],
            yaw: 0.0,
            pvp: None,
            safe: false,
            announce: true,
            respawn: Some([0.0; 3]),
            priority: 0,
            enabled: true,
        });
        let errors = errors_of(&map);
        for expected in [
            "teleporte \"torre_para_vila\": destination ficou em [0, 0, 0]",
            "ponto de viagem \"vila\": arrival ficou em [0, 0, 0]",
            "zona \"arena\": respawn ficou em [0, 0, 0]",
        ] {
            assert!(
                errors.contains(expected),
                "falta {expected:?} em:\n{errors}"
            );
        }
        // A origem de um teleporte pode ficar em [0, 0, 0]: só o destino é conferido.
        let mut ok = sample();
        ok.teleport[0].position = [0.0; 3];
        assert!(errors_of(&ok).is_empty(), "{}", errors_of(&ok));
    }

    #[test]
    fn waypoint_arrival_must_be_where_a_player_can_be() {
        let mut map = sample();
        map.waypoint[0].arrival = Some([0.0, 3_000_000.0, 0.0]);
        map.waypoint[0].arrival_yaw = Some(f32::NAN);
        let errors = errors_of(&map);
        assert!(
            errors.contains(
                "ponto de viagem \"vila\": arrival fora da área onde um jogador pode estar"
            ),
            "{errors}"
        );
        assert!(
            errors.contains("arrival_yaw com número inválido"),
            "{errors}"
        );
    }

    #[test]
    fn player_spawn_yaw_must_be_a_number() {
        let mut map = sample();
        map.player_spawn.push(PlayerSpawnDef {
            id: "entrada".into(),
            name: "Entrada".into(),
            position: [100.0, 200.0, 300.0],
            yaw: f32::INFINITY,
            default: true,
        });
        let errors = errors_of(&map);
        assert!(errors.contains("yaw com número inválido"), "{errors}");
    }

    #[test]
    fn layers_merge_and_editor_file_is_replaced() {
        let dir = std::env::temp_dir().join(format!("arcantia-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let base = MapFile {
            native: sample().native,
            ..MapFile::default()
        };
        save(&dir.join("base.toml"), &base).unwrap();
        save(&dir.join(EDITOR_FILE), &sample()).unwrap();
        let pack = MapPack::load(&dir, &ContentPack::default()).unwrap();
        assert_eq!(pack.merged().native.len(), 2);
        assert_eq!(pack.editor_map(), sample());
        assert_eq!(pack.other_layers().native.len(), 1);
        let replaced = pack.with_editor(&MapFile::default());
        assert_eq!(replaced.native.len(), 1);
        assert!(replaced.object.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shipped_example_is_valid_against_the_example_content() {
        let config = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config");
        let content = ContentPack::load(&config.join("content")).unwrap();
        let map = MapPack::load(&config.join("mapa"), &content)
            .unwrap()
            .merged();
        // Optional examples (including waypoints) may be commented out in the shipped layer.
        assert!(!map.object.is_empty() && !map.zone.is_empty());
        assert!(map.teleport.len() >= 2 && !map.spawn.is_empty());
        // O exemplo não muda onde os personagens nascem.
        assert!(map.player_spawn.is_empty());
    }
}
