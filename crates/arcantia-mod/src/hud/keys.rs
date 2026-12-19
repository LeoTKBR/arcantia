//! Teclas do HUD: nomes configuráveis em `mod.toml` → códigos de tecla virtual do
//! Windows (`VK_*`). Puro: os números são os da API do Windows, mas nada aqui chama o sistema.

use serde::Deserialize;

/// Código de tecla virtual do Windows (`VK_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(pub u16);

impl Key {
    pub const BACKSPACE: Key = Key(0x08);
    pub const TAB: Key = Key(0x09);
    pub const ENTER: Key = Key(0x0D);
    pub const ESCAPE: Key = Key(0x1B);
    pub const F1: Key = Key(0x70);
    pub const UP: Key = Key(0x26);
    pub const DOWN: Key = Key(0x28);

    /// Tecla a partir do nome (`Enter`, `F2`, `G`, `5`, `Tab`...). Sem diferença de maiúsculas.
    pub fn parse(name: &str) -> Option<Key> {
        let upper = name.trim().to_ascii_uppercase();
        let key = match upper.as_str() {
            "ENTER" | "RETURN" => Self::ENTER,
            "ESC" | "ESCAPE" => Self::ESCAPE,
            "TAB" => Self::TAB,
            "BACKSPACE" => Self::BACKSPACE,
            "INSERT" | "INS" => Key(0x2D),
            "DELETE" | "DEL" => Key(0x2E),
            "HOME" => Key(0x24),
            "END" => Key(0x23),
            "PAGEUP" => Key(0x21),
            "PAGEDOWN" => Key(0x22),
            "UP" => Self::UP,
            "DOWN" => Self::DOWN,
            _ => {
                if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
                    if (1..=12).contains(&n) {
                        return Some(Key(Self::F1.0 + n - 1));
                    }
                    return None;
                }
                let mut chars = upper.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_ascii_uppercase() || c.is_ascii_digit() => {
                        Key(c as u16)
                    }
                    _ => return None,
                }
            }
        };
        Some(key)
    }

    /// Dígito 1–9 desta tecla (linha de números do teclado), se for um.
    pub fn digit(self) -> Option<usize> {
        (0x31..=0x39)
            .contains(&self.0)
            .then(|| usize::from(self.0 - 0x30))
    }

    /// Nome curto para exibir no HUD.
    pub fn label(self) -> String {
        match self {
            Self::ENTER => "Enter".into(),
            Self::ESCAPE => "Esc".into(),
            Self::TAB => "Tab".into(),
            Self::BACKSPACE => "Backspace".into(),
            Key(k) if (Self::F1.0..Self::F1.0 + 12).contains(&k) => {
                format!("F{}", k - Self::F1.0 + 1)
            }
            Key(k) => char::from_u32(u32::from(k))
                .filter(char::is_ascii_alphanumeric)
                .map(String::from)
                .unwrap_or_else(|| format!("0x{k:02X}")),
        }
    }
}

/// Teclas do HUD, como texto no `mod.toml` (`[keys]`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyConfig {
    /// Abre o chat (Enter envia, Esc cancela).
    pub chat: String,
    /// Mostra/esconde a lista de jogadores.
    pub players: String,
    /// Mostra/esconde o inventário.
    pub inventory: String,
    /// Fala com o NPC mais próximo.
    pub interact: String,
    /// Reaparece depois de derrotado.
    pub respawn: String,
    /// Abre o menu de viagem rápida do servidor.
    pub travel: String,
}

impl Default for KeyConfig {
    fn default() -> Self {
        // F-teclas e Enter: o jogo usa letras para feitiços e ações no teclado.
        Self {
            chat: "Enter".into(),
            players: "F2".into(),
            inventory: "F3".into(),
            interact: "F4".into(),
            respawn: "F6".into(),
            travel: "F8".into(),
        }
    }
}

/// Teclas já convertidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBindings {
    pub chat: Key,
    pub players: Key,
    pub inventory: Key,
    pub interact: Key,
    pub respawn: Key,
    pub travel: Key,
}

impl Default for KeyBindings {
    fn default() -> Self {
        // Os nomes padrão são válidos (há teste).
        KeyConfig::default().resolve().unwrap_or(Self {
            chat: Key::ENTER,
            players: Key(0x71),
            inventory: Key(0x72),
            interact: Key(0x73),
            respawn: Key(0x75),
            travel: Key(0x77),
        })
    }
}

impl KeyConfig {
    /// Converte os nomes; erro legível se algum for inválido ou repetido.
    pub fn resolve(&self) -> Result<KeyBindings, String> {
        let parse = |what: &str, name: &str| {
            Key::parse(name).ok_or_else(|| format!("tecla inválida em [keys].{what}: {name:?}"))
        };
        let b = KeyBindings {
            chat: parse("chat", &self.chat)?,
            players: parse("players", &self.players)?,
            inventory: parse("inventory", &self.inventory)?,
            interact: parse("interact", &self.interact)?,
            respawn: parse("respawn", &self.respawn)?,
            travel: parse("travel", &self.travel)?,
        };
        let all = [
            b.chat,
            b.players,
            b.inventory,
            b.interact,
            b.respawn,
            b.travel,
        ];
        for (i, k) in all.iter().enumerate() {
            if all[..i].contains(k) {
                return Err(format!("tecla {} usada duas vezes em [keys]", k.label()));
            }
            if *k == Key::ESCAPE {
                return Err("Esc é reservado para fechar o chat e as janelas".into());
            }
            if *k == Key::UP || *k == Key::DOWN {
                return Err("as setas são reservadas para navegar nos menus".into());
            }
        }
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names() {
        assert_eq!(Key::parse("enter"), Some(Key::ENTER));
        assert_eq!(Key::parse("F2"), Some(Key(0x71)));
        assert_eq!(Key::parse("f12"), Some(Key(0x7B)));
        assert_eq!(Key::parse("F13"), None);
        assert_eq!(Key::parse("g"), Some(Key(0x47)));
        assert_eq!(Key::parse("7"), Some(Key(0x37)));
        assert_eq!(Key::parse("ç"), None);
        assert_eq!(Key::parse("GG"), None);
        assert_eq!(Key::parse(""), None);
    }

    #[test]
    fn labels_and_digits() {
        assert_eq!(Key(0x71).label(), "F2");
        assert_eq!(Key(0x47).label(), "G");
        assert_eq!(Key::ENTER.label(), "Enter");
        assert_eq!(Key(0x31).digit(), Some(1));
        assert_eq!(Key(0x39).digit(), Some(9));
        assert_eq!(Key(0x30).digit(), None);
    }

    #[test]
    fn default_config_is_valid_and_duplicates_are_rejected() {
        let b = KeyConfig::default().resolve().unwrap();
        assert_eq!(b, KeyBindings::default());
        let dup = KeyConfig {
            players: "Enter".into(),
            ..Default::default()
        };
        assert!(dup.resolve().is_err());
        let esc = KeyConfig {
            chat: "Esc".into(),
            ..Default::default()
        };
        assert!(esc.resolve().is_err());
        let bad = KeyConfig {
            chat: "Banana".into(),
            ..Default::default()
        };
        assert!(bad.resolve().unwrap_err().contains("chat"));
    }
}
