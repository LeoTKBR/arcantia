//! Sugestões de archetype (classes do jogo) para o inspetor: lista curada em
//! `archetypes.toml`, conferida no dump, mais as classes vistas na importação do jogo.

use std::sync::OnceLock;

use serde::Deserialize;

use super::doc::Category;

/// Grupo de uma sugestão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Door,
    Chest,
    Waypoint,
    Decor,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Door => "Portas",
            Group::Chest => "Baús",
            Group::Waypoint => "Viagem rápida",
            Group::Decor => "Cenário",
        }
    }

    /// Grupo mais útil para a categoria (vem primeiro na lista).
    pub fn preferred(category: Category) -> Option<Self> {
        match category {
            Category::Door => Some(Group::Door),
            Category::Chest => Some(Group::Chest),
            Category::Waypoint | Category::Teleport => Some(Group::Waypoint),
            Category::Prop => Some(Group::Decor),
            _ => None,
        }
    }
}

/// Uma classe sugerida.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    pub name: String,
    pub group: Group,
    /// Descrição em pt-BR.
    pub label: String,
    #[serde(default)]
    pub default: bool,
}

#[derive(Debug, Deserialize)]
struct File {
    class: Vec<Suggestion>,
}

const DATA: &str = include_str!("archetypes.toml");

fn parse(text: &str) -> Result<Vec<Suggestion>, toml::de::Error> {
    toml::from_str::<File>(text).map(|f| f.class)
}

/// Todas as sugestões (vazio se o arquivo embutido estiver quebrado; o teste garante que não).
pub fn all() -> &'static [Suggestion] {
    static LIST: OnceLock<Vec<Suggestion>> = OnceLock::new();
    LIST.get_or_init(|| parse(DATA).unwrap_or_default())
}

/// Sugestões na ordem para a categoria: o grupo preferido primeiro.
pub fn for_category(category: Category) -> Vec<&'static Suggestion> {
    let preferred = Group::preferred(category);
    let mut list: Vec<&Suggestion> = all().iter().collect();
    list.sort_by_key(|s| Some(s.group) != preferred);
    list
}

/// Classe inicial ao criar uma entrada da categoria.
pub fn default_for(category: Category) -> Option<&'static str> {
    let group = match category {
        Category::Door => Group::Door,
        Category::Chest => Group::Chest,
        _ => return None,
    };
    all()
        .iter()
        .find(|s| s.group == group && s.default)
        .map(|s| s.name.as_str())
}

/// Descrição de uma classe conhecida.
pub fn describe(name: &str) -> Option<&'static str> {
    all()
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.label.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_list_is_valid() {
        let list = parse(DATA).unwrap();
        assert!(list.len() >= 30);
        let mut names = std::collections::HashSet::new();
        for s in &list {
            assert!(
                arcantia_protocol::validate::class_name(&s.name),
                "{} não é nome de classe",
                s.name
            );
            assert!(s.name.ends_with("_C"), "{}", s.name);
            assert!(names.insert(&s.name), "{} repetido", s.name);
        }
        for g in [Group::Door, Group::Chest, Group::Waypoint] {
            assert_eq!(list.iter().filter(|s| s.group == g && s.default).count(), 1);
        }
        assert_eq!(default_for(Category::Door), Some("BP_Door_Template_C"));
        assert_eq!(for_category(Category::Chest)[0].group, Group::Chest);
    }
}
