//! Copiar, colar e duplicar.
//!
//! O que se copia vira um pedaço de mapa ([`Clip`]) com um ponto de referência (o centro das
//! entradas). Colar desloca tudo para o ponto pedido (X/Y; a altura fica) e dá ids novos a quem
//! precisar. O pedaço também vai para a área de transferência como TOML, no mesmo formato do
//! `mundo.toml`: dá para colar entre dois painéis ou num arquivo escrito à mão.

use std::collections::BTreeSet;

use arcantia_server::map::MapFile;

use super::doc::{self, Entry, Kind, Ref, TakenIds};

/// Entradas copiadas.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub entries: Vec<Entry>,
    /// Centro das entradas (cm): colar no ponto P desloca tudo por `P - anchor`.
    pub anchor: [f32; 3],
}

impl Clip {
    pub fn copy(map: &MapFile, refs: &BTreeSet<Ref>) -> Option<Self> {
        let entries: Vec<Entry> = refs.iter().filter_map(|&r| doc::get(map, r)).collect();
        if entries.is_empty() {
            return None;
        }
        Some(Self {
            anchor: anchor_of(&entries),
            entries,
        })
    }

    /// Texto TOML (formato do arquivo do mapa).
    pub fn to_toml(&self) -> String {
        let mut map = MapFile::default();
        for e in &self.entries {
            e.clone().push_into(&mut map);
        }
        toml::to_string_pretty(&map).unwrap_or_default()
    }

    /// Lê um pedaço colado como texto (precisa ser um mapa TOML válido e não vazio).
    pub fn from_toml(text: &str) -> Option<Self> {
        let map: MapFile = toml::from_str(text).ok()?;
        let refs: BTreeSet<Ref> = doc::all_refs(&map).collect();
        Self::copy(&map, &refs)
    }

    /// Cola com o centro em `at` (X/Y; `None` = no mesmo lugar). Ids já usados são trocados
    /// por novos (`porta_3` → `porta_4`). Devolve as entradas novas.
    pub fn paste(&self, map: &mut MapFile, at: Option<[f32; 2]>, taken: &mut TakenIds) -> Vec<Ref> {
        let shift = at.map_or([0.0; 2], |p| [p[0] - self.anchor[0], p[1] - self.anchor[1]]);
        self.entries
            .iter()
            .cloned()
            .map(|mut entry| {
                let mut p = entry.position();
                p[0] += shift[0];
                p[1] += shift[1];
                entry.set_position(p);
                let kind = entry.kind();
                if kind != Kind::Native {
                    let id = entry.id().unwrap_or_default().to_owned();
                    if taken.contains(kind, &id) || id.is_empty() {
                        entry.set_id(taken.fresh(kind, &id));
                    } else {
                        taken.insert(kind, &id);
                    }
                }
                entry.push_into(map)
            })
            .collect()
    }
}

fn anchor_of(entries: &[Entry]) -> [f32; 3] {
    let n = entries.len().max(1) as f64;
    let mut sum = [0.0_f64; 3];
    for e in entries {
        let p = e.position();
        for i in 0..3 {
            sum[i] += f64::from(p[i]);
        }
    }
    sum.map(|s| (s / n) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::Vec3;
    use arcantia_server::content::LootDef;
    use arcantia_server::map::{NativeRuleDef, ObjectDef, ObjectType};

    fn chest() -> ObjectDef {
        let mut o = ObjectDef::new("bau_7", ObjectType::Chest, Vec3::new(100.0, 200.0, 50.0));
        o.archetype = "BP_OL_Chest_C".into();
        o.name = "Baú do porão".into();
        o.rotation = [0.0, 45.0, 0.0];
        o.scale = [2.0, 2.0, 1.0];
        o.chest.loot = vec![LootDef {
            item: "pocao".into(),
            chance: 0.5,
            min: 1,
            max: 3,
        }];
        o.chest.gold.max = 40;
        o.chest.shared = true;
        o.tags = vec!["porão".into()];
        o
    }

    #[test]
    fn copy_paste_keeps_fields_and_renames_taken_ids() {
        let mut map = MapFile {
            object: vec![chest()],
            native: vec![NativeRuleDef {
                class: "BP_Torch_C".into(),
                center: [300.0, 200.0, 0.0],
                radius: 50.0,
                action: arcantia_protocol::NativeRuleAction::Hide,
                note: "tocha".into(),
            }],
            ..MapFile::default()
        };
        let refs: BTreeSet<Ref> = doc::all_refs(&map).collect();
        let clip = Clip::copy(&map, &refs).unwrap();
        assert_eq!(clip.anchor, [200.0, 200.0, 25.0]);

        let mut taken = TakenIds::collect(&[&map], None);
        let new = clip.paste(&mut map, Some([1200.0, -800.0]), &mut taken);
        assert_eq!(new.len(), 2);
        let pasted = &map.object[1];
        assert_eq!(pasted.id, "bau_8");
        assert_eq!(pasted.position, [1100.0, -800.0, 50.0]);
        // Todo o resto igual ao original.
        let mut same = pasted.clone();
        same.id = "bau_7".into();
        same.position = chest().position;
        assert_eq!(same, chest());
        assert_eq!(map.native[1].center, [1300.0, -800.0, 0.0]);
        assert_eq!(map.native[1].note, "tocha");

        // Pela área de transferência (TOML) também.
        let back = Clip::from_toml(&clip.to_toml()).unwrap();
        assert_eq!(back, clip);
        let again = back.paste(&mut map, None, &mut taken);
        assert_eq!(map.object[again[0].index].id, "bau_9");
        assert_eq!(map.object[again[0].index].position, chest().position);
        assert!(Clip::from_toml("nada disso é mapa").is_none());
        assert!(arcantia_server::map::validate_map(&map, None).is_empty());
    }
}
