//! Conversão de nomes do Unreal para identificadores Rust.

const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// `K2_GetActorLocation` → `k2_get_actor_location`; `HTTPServer` → `http_server`.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() && i > 0 {
                let prev = chars[i - 1];
                let next = chars.get(i + 1).copied();
                let boundary = prev.is_ascii_lowercase()
                    || prev.is_ascii_digit()
                    || (prev.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()));
                if boundary && !out.ends_with('_') {
                    out.push('_');
                }
            }
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let mut out = out.trim_end_matches('_').to_owned();
    if out.is_empty() {
        out.push('_');
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    if KEYWORDS.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

/// Nome de constante: `RootComponent` → `ROOT_COMPONENT`.
pub fn const_case(name: &str) -> String {
    let s = snake_case(name).to_ascii_uppercase();
    // `SELF_`, `TYPE_` etc. não são palavras reservadas em maiúsculas; remove o sufixo extra.
    match s.strip_suffix('_') {
        Some(base) if KEYWORDS.contains(&base.to_ascii_lowercase().as_str()) => base.to_owned(),
        _ => s,
    }
}

/// Nome de tipo Rust a partir do nome C++ (`FVector` permanece `FVector`; `-` vira `_`).
pub fn type_name(cpp: &str) -> String {
    let mut s: String = cpp
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

/// Garante nomes únicos em um escopo acrescentando `_2`, `_3`...
#[derive(Debug, Default)]
pub struct Unique(std::collections::HashSet<String>);

impl Unique {
    pub fn get(&mut self, base: String) -> String {
        if self.0.insert(base.clone()) {
            return base;
        }
        (2..)
            .map(|n| format!("{base}_{n}"))
            .find(|candidate| self.0.insert(candidate.clone()))
            .expect("sequência infinita")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake() {
        assert_eq!(snake_case("K2_GetActorLocation"), "k2_get_actor_location");
        assert_eq!(snake_case("Biped_Player"), "biped_player");
        assert_eq!(snake_case("HTTPServer"), "http_server");
        assert_eq!(snake_case("bIsWide"), "b_is_wide");
        assert_eq!(snake_case("Pitt-Upon_Ford"), "pitt_upon_ford");
        assert_eq!(snake_case("Type"), "type_");
        assert_eq!(snake_case("3DWidget"), "_3_d_widget");
    }

    #[test]
    fn consts() {
        assert_eq!(const_case("RootComponent"), "ROOT_COMPONENT");
        assert_eq!(const_case("Type"), "TYPE");
    }

    #[test]
    fn unique() {
        let mut u = Unique::default();
        assert_eq!(u.get("A".into()), "A");
        assert_eq!(u.get("A".into()), "A_2");
        assert_eq!(u.get("A".into()), "A_3");
    }
}
