//! Validação ao vivo: roda `validate_map` sobre o mapa que valeria (outras camadas + editor) e
//! liga cada mensagem à entrada que a causou, para o painel de problemas poder selecioná-la.

use arcantia_server::content::ContentPack;
use arcantia_server::map::{MapFile, validate_map};

use super::doc::{self, Kind, Ref};

/// Onde está a entrada de um problema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// No arquivo do editor (dá para selecionar e corrigir).
    Editor(Ref),
    /// Numa camada só de leitura (corrigir no arquivo à mão).
    Other(Ref),
}

/// Um problema do mapa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub text: String,
    pub target: Option<Target>,
}

/// Problemas do mapa inteiro com `editor` no lugar do arquivo do editor.
pub fn problems(other: &MapFile, editor: &MapFile, content: Option<&ContentPack>) -> Vec<Problem> {
    let mut merged = other.clone();
    merged.extend(editor.clone());
    validate_map(&merged, content)
        .into_iter()
        .map(|text| Problem {
            target: locate(&text, other, editor),
            text,
        })
        .collect()
}

/// Acha a entrada citada no começo da mensagem (`objeto "x": ...`, `regra nativa #3 (...)`).
fn locate(text: &str, other: &MapFile, editor: &MapFile) -> Option<Target> {
    if let Some(rest) = text.strip_prefix("regra nativa #") {
        let n: usize = rest
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()?;
        let index = n.checked_sub(1)?;
        let base = other.native.len();
        return Some(if index >= base {
            Target::Editor(Ref::new(Kind::Native, index - base))
        } else {
            Target::Other(Ref::new(Kind::Native, index))
        });
    }
    // Os rótulos mais longos primeiro ("ponto de viagem" antes de outros prefixos).
    for kind in Kind::ALL {
        let label = kind.validation_label();
        let Some(rest) = text.strip_prefix(label) else {
            continue;
        };
        let Some(rest) = rest.strip_prefix(" \"") else {
            continue;
        };
        let id = rest.split('"').next()?;
        let find = |map: &MapFile| {
            (0..kind.len(map))
                .map(|i| Ref::new(kind, i))
                .find(|&r| doc::id(map, r) == Some(id))
        };
        // Id repetido entre camadas: aponta para a cópia do editor, que dá para corrigir.
        return find(editor)
            .map(Target::Editor)
            .or_else(|| find(other).map(Target::Other));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::Vec3;
    use arcantia_server::map::{NativeRuleDef, ObjectDef, ObjectType};

    #[test]
    fn problems_point_at_the_right_entry() {
        let rule = |class: &str| NativeRuleDef {
            class: class.into(),
            center: [0.0; 3],
            radius: 0.0,
            action: arcantia_protocol::NativeRuleAction::Hide,
            note: String::new(),
        };
        let other = MapFile {
            native: vec![rule("BP_A_C"), rule("**")],
            object: vec![{
                let mut o = ObjectDef::new("porta_1", ObjectType::Door, Vec3::ZERO);
                o.archetype = "BP_Door_Template_C".into();
                o
            }],
            ..MapFile::default()
        };
        let mut editor = MapFile {
            native: vec![rule("BP_B_C"), rule("")],
            ..MapFile::default()
        };
        editor.object.push(other.object[0].clone());
        editor
            .object
            .push(ObjectDef::new("cenario_1", ObjectType::Prop, Vec3::ZERO));

        let found = problems(&other, &editor, None);
        let targets: Vec<_> = found.iter().map(|p| p.target).collect();
        assert!(targets.contains(&Some(Target::Other(Ref::new(Kind::Native, 1)))));
        assert!(targets.contains(&Some(Target::Editor(Ref::new(Kind::Native, 1)))));
        assert!(targets.contains(&Some(Target::Editor(Ref::new(Kind::Object, 0)))));
        assert!(targets.contains(&Some(Target::Editor(Ref::new(Kind::Object, 1)))));
        assert!(found.iter().all(|p| p.target.is_some()), "{found:?}");
    }
}
