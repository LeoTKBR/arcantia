//! Importação do mapa do jogo: os objetos nativos que o mod de um jogador encontrou em volta
//! dele, o filtro por classe e a conversão da seleção em entradas do mapa do servidor.

use std::collections::BTreeMap;

use arcantia_protocol::{NativeObject, NativeRuleAction};
use arcantia_server::map::{
    MapFile, NativeRuleDef, ObjectDef, ObjectType, TeleportDef, WaypointDef, to_array,
};

use super::doc::{Category, Entry, Kind, Ref, TakenIds};

/// Raio padrão de uma regra criada a partir de um objeto (cm): pega só aquele objeto.
pub const DEFAULT_RULE_RADIUS: f32 = 150.0;
/// Raio da regra "esconder o original" ao trocar um objeto do jogo por um do servidor (cm).
pub const HIDE_ORIGINAL_RADIUS: f32 = 100.0;

/// No que transformar os objetos nativos selecionados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertTo {
    Prop,
    Door,
    Chest,
    Waypoint,
    Teleport,
    /// Regra nativa com a classe exata, em volta do objeto.
    Rule(NativeRuleAction),
}

impl ConvertTo {
    pub fn label(self) -> &'static str {
        match self {
            ConvertTo::Prop => "Cenário (mesma classe)",
            ConvertTo::Door => "Porta",
            ConvertTo::Chest => "Baú",
            ConvertTo::Waypoint => "Ponto de viagem rápida",
            ConvertTo::Teleport => "Teleporte",
            ConvertTo::Rule(NativeRuleAction::Keep) => "Regra: manter",
            ConvertTo::Rule(NativeRuleAction::Hide) => "Regra: esconder",
            ConvertTo::Rule(NativeRuleAction::Passable) => "Regra: atravessável",
        }
    }

    /// Faz sentido esconder o original (o servidor passa a pôr o seu no lugar).
    pub fn replaces_native(self) -> bool {
        !matches!(self, ConvertTo::Rule(_))
    }
}

/// Opções da conversão.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvertOptions {
    /// Raio das regras nativas criadas (cm).
    pub rule_radius: f32,
    /// Também cria uma regra "esconder" para o objeto original (só para objetos/pontos).
    pub hide_original: bool,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            rule_radius: DEFAULT_RULE_RADIUS,
            hide_original: false,
        }
    }
}

/// Converte os objetos `picks` (índices em `natives`) e insere no mapa. Devolve as entradas novas.
pub fn convert(
    map: &mut MapFile,
    natives: &[NativeObject],
    picks: &[usize],
    to: ConvertTo,
    options: ConvertOptions,
    taken: &mut TakenIds,
) -> Vec<Ref> {
    let mut created = Vec::new();
    for native in picks.iter().filter_map(|&i| natives.get(i)) {
        let position = to_array(native.transform.position);
        let rotation = [
            native.transform.rotation.pitch,
            native.transform.rotation.yaw,
            native.transform.rotation.roll,
        ];
        let rule = |action, radius| NativeRuleDef {
            class: native.class.clone(),
            center: position,
            radius,
            action,
            note: native.name.clone(),
        };
        let object = |kind: ObjectType, category: Category, taken: &mut TakenIds| {
            let mut o = ObjectDef::new(
                taken.fresh(Kind::Object, category.id_base()),
                kind,
                native.transform.position,
            );
            o.archetype = native.class.clone();
            o.rotation = rotation;
            o.scale = to_array(native.transform.scale);
            o.tags = vec!["importado".into()];
            o
        };
        let entry = match to {
            ConvertTo::Prop => Entry::Object(object(ObjectType::Prop, Category::Prop, taken)),
            ConvertTo::Door => Entry::Object(object(ObjectType::Door, Category::Door, taken)),
            ConvertTo::Chest => Entry::Object(object(ObjectType::Chest, Category::Chest, taken)),
            ConvertTo::Waypoint => Entry::Waypoint(WaypointDef {
                yaw: rotation[1],
                archetype: Some(native.class.clone()),
                ..WaypointDef::new(
                    taken.fresh(Kind::Waypoint, Category::Waypoint.id_base()),
                    readable_name(&native.name),
                    position,
                )
            }),
            ConvertTo::Teleport => Entry::Teleport(TeleportDef {
                id: taken.fresh(Kind::Teleport, Category::Teleport.id_base()),
                name: readable_name(&native.name),
                position,
                radius: 150.0,
                destination: [position[0] + 1000.0, position[1], position[2]],
                destination_yaw: rotation[1],
                level_required: 0,
                archetype: Some(native.class.clone()),
                cooldown_secs: 3,
                enabled: true,
            }),
            ConvertTo::Rule(action) => Entry::Native(rule(action, options.rule_radius.max(0.0))),
        };
        created.push(entry.push_into(map));
        if options.hide_original && to.replaces_native() {
            created.push(
                Entry::Native(rule(NativeRuleAction::Hide, HIDE_ORIGINAL_RADIUS)).push_into(map),
            );
        }
    }
    created
}

/// Nome do objeto no nível sem o sufixo numérico (`BP_FastTravel_Hogsmeade_2` →
/// `FastTravel Hogsmeade`), para nomes exibidos.
pub fn readable_name(level_name: &str) -> String {
    let trimmed = level_name.strip_prefix("BP_").unwrap_or(level_name);
    let parts: Vec<&str> = trimmed
        .split('_')
        .filter(|p| !p.is_empty() && !p.bytes().all(|b| b.is_ascii_digit()) && *p != "C")
        .collect();
    let name = parts.join(" ");
    let name: String = name
        .chars()
        .take(arcantia_protocol::world_map::MAP_TEXT_MAX)
        .collect();
    if name.is_empty() {
        "Ponto importado".into()
    } else {
        name
    }
}

/// Classes presentes e quantos objetos de cada (ordem alfabética).
pub fn class_counts(natives: &[NativeObject]) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for n in natives {
        *counts.entry(n.class.as_str()).or_insert(0) += 1;
    }
    counts
}

/// Índices dos objetos que passam no filtro: classe exata (`None` = todas) e texto livre no
/// nome ou na classe (sem diferenciar maiúsculas).
pub fn filter(natives: &[NativeObject], class: Option<&str>, text: &str) -> Vec<usize> {
    let text = text.trim().to_lowercase();
    natives
        .iter()
        .enumerate()
        .filter(|(_, n)| class.is_none_or(|c| n.class == c))
        .filter(|(_, n)| {
            text.is_empty()
                || n.name.to_lowercase().contains(&text)
                || n.class.to_lowercase().contains(&text)
        })
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{Rot3, Transform, Vec3};

    fn native(class: &str, name: &str, x: f32) -> NativeObject {
        NativeObject {
            class: class.into(),
            name: name.into(),
            transform: Transform {
                position: Vec3::new(x, 20.0, 30.0),
                rotation: Rot3::new(0.0, 45.0, 0.0),
                scale: Vec3::new(1.5, 1.5, 1.5),
            },
        }
    }

    #[test]
    fn natives_become_objects_rules_and_waypoints() {
        let natives = vec![
            native("BP_Door_Template_C", "BP_Door_Template_12", 100.0),
            native("BP_FastTravel_C", "BP_FastTravel_Hogsmeade_2", 900.0),
            native("BP_Torch_C", "BP_Torch_3", 50.0),
        ];
        let mut map = MapFile::default();
        let mut taken = TakenIds::default();

        let doors = convert(
            &mut map,
            &natives,
            &[0],
            ConvertTo::Door,
            ConvertOptions {
                hide_original: true,
                ..ConvertOptions::default()
            },
            &mut taken,
        );
        assert_eq!(doors.len(), 2, "porta + regra que esconde a original");
        let door = &map.object[0];
        assert_eq!(door.id, "porta_1");
        assert_eq!(door.kind, ObjectType::Door);
        assert_eq!(door.archetype, "BP_Door_Template_C");
        assert_eq!(door.position, [100.0, 20.0, 30.0]);
        assert_eq!(door.rotation, [0.0, 45.0, 0.0]);
        assert_eq!(door.scale, [1.5; 3]);
        assert_eq!(map.native[0].action, NativeRuleAction::Hide);
        assert_eq!(map.native[0].class, "BP_Door_Template_C");
        assert_eq!(map.native[0].radius, HIDE_ORIGINAL_RADIUS);

        convert(
            &mut map,
            &natives,
            &[2],
            ConvertTo::Rule(NativeRuleAction::Passable),
            ConvertOptions {
                rule_radius: 300.0,
                hide_original: true,
            },
            &mut taken,
        );
        let rule = &map.native[1];
        assert_eq!(map.native.len(), 2, "regra não esconde a si mesma");
        assert_eq!(
            (rule.class.as_str(), rule.radius, rule.action),
            ("BP_Torch_C", 300.0, NativeRuleAction::Passable)
        );
        assert_eq!(rule.center, [50.0, 20.0, 30.0]);
        assert_eq!(rule.note, "BP_Torch_3");

        convert(
            &mut map,
            &natives,
            &[1, 0],
            ConvertTo::Prop,
            ConvertOptions::default(),
            &mut taken,
        );
        convert(
            &mut map,
            &natives,
            &[1],
            ConvertTo::Waypoint,
            ConvertOptions::default(),
            &mut taken,
        );
        assert_eq!(map.object[1].archetype, "BP_FastTravel_C");
        assert_eq!(map.object[2].id, "cenario_2");
        assert_eq!(map.waypoint[0].name, "FastTravel Hogsmeade");
        assert_eq!(
            map.waypoint[0].archetype.as_deref(),
            Some("BP_FastTravel_C")
        );
        assert!(arcantia_server::map::validate_map(&map, None).is_empty());

        assert_eq!(filter(&natives, Some("BP_Torch_C"), ""), [2]);
        assert_eq!(filter(&natives, None, "hogs"), [1]);
        assert_eq!(class_counts(&natives).len(), 3);
    }
}
