//! Portas do mapa: estado e regras de quem abre. Puro e testado.
//!
//! Uma porta tem duas coisas separadas: **aberta/fechada** e **tranca**.
//!
//! - Porta sem tranca: abre e fecha com a tecla de interagir; `level_required` limita quem **abre**.
//! - Porta trancada (`locked = true`): só abre para quem tem a chave (`key_item`, que fica no
//!   inventário) e o nível pedido. Sem `key_item`, basta o nível; sem nenhum dos dois, só um mod ou
//!   o painel abrem.
//! - **Abrir com a chave não destranca**: ao fechar de novo (por alguém ou por `auto_close_secs`), a
//!   porta volta a ficar trancada. Quem tira a tranca é um mod/o painel (`setDoor("closed")`) ou uma
//!   nova publicação do mapa.
//! - Qualquer um perto fecha uma porta aberta.

use arcantia_protocol::DoorState;

use crate::map::DoorDef;

/// Estado de uma porta no mundo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub open: bool,
    pub locked: bool,
    /// Quando abriu (para `auto_close_secs`).
    pub opened_at: Option<f64>,
}

/// Por que o jogador não conseguiu abrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoorDenied {
    /// Falta nível (`locked` diz se a porta está trancada, só para a mensagem).
    Level { required: u32, locked: bool },
    /// Falta a chave (id do item).
    Key(String),
    /// Trancada e sem como abrir pelo jogo.
    Locked,
}

impl DoorDenied {
    /// Aviso ao jogador (`item_name` traduz o id da chave para o nome exibido).
    pub fn notice(&self, item_name: impl Fn(&str) -> String) -> String {
        match self {
            Self::Level {
                required,
                locked: true,
            } => format!("Trancada: precisa do nível {required}."),
            Self::Level { required, .. } => format!("Esta porta exige o nível {required}."),
            Self::Key(item) => format!("Trancada: precisa de {}.", item_name(item)),
            Self::Locked => "Trancada.".into(),
        }
    }
}

impl Door {
    pub fn new(def: &DoorDef, now: f64) -> Self {
        Self {
            open: def.open,
            locked: def.locked,
            opened_at: def.open.then_some(now),
        }
    }

    pub fn state(&self) -> DoorState {
        match (self.open, self.locked) {
            (true, _) => DoorState::Open,
            (false, true) => DoorState::Locked,
            (false, false) => DoorState::Closed,
        }
    }

    /// O jogador usou a porta: fecha se está aberta; senão confere nível e chave e abre.
    pub fn toggle(
        &mut self,
        def: &DoorDef,
        level: u32,
        has_key: bool,
        now: f64,
    ) -> Result<DoorState, DoorDenied> {
        if self.open {
            self.open = false;
            self.opened_at = None;
            return Ok(self.state());
        }
        if self.locked {
            match &def.key_item {
                Some(key) if !has_key => return Err(DoorDenied::Key(key.clone())),
                None if def.level_required == 0 => return Err(DoorDenied::Locked),
                _ => {}
            }
        }
        if level < def.level_required {
            return Err(DoorDenied::Level {
                required: def.level_required,
                locked: self.locked,
            });
        }
        self.open = true;
        self.opened_at = Some(now);
        Ok(self.state())
    }

    /// Ordem de um mod ou do painel: vale sem conferir nada. `Closed` tira a tranca, `Locked` põe.
    pub fn set(&mut self, state: DoorState, now: f64) {
        match state {
            DoorState::Open => {
                if !self.open {
                    self.opened_at = Some(now);
                }
                self.open = true;
            }
            DoorState::Closed => {
                self.open = false;
                self.locked = false;
                self.opened_at = None;
            }
            DoorState::Locked => {
                self.open = false;
                self.locked = true;
                self.opened_at = None;
            }
        }
    }

    /// Fecha sozinha depois de `auto_close_secs` aberta (0 = nunca). Retorna se fechou.
    pub fn auto_close(&mut self, def: &DoorDef, now: f64) -> bool {
        let due = self
            .opened_at
            .is_some_and(|t| def.auto_close_secs > 0 && now >= t + f64::from(def.auto_close_secs));
        if self.open && due {
            self.open = false;
            self.opened_at = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locked(key: Option<&str>, level: u32) -> DoorDef {
        DoorDef {
            locked: true,
            key_item: key.map(str::to_owned),
            level_required: level,
            auto_close_secs: 10,
            ..DoorDef::default()
        }
    }

    #[test]
    fn opening_with_the_key_does_not_unlock() {
        let def = locked(Some("chave"), 0);
        let mut door = Door::new(&def, 0.0);
        assert_eq!(door.state(), DoorState::Locked);
        assert_eq!(
            door.toggle(&def, 50, false, 1.0),
            Err(DoorDenied::Key("chave".into()))
        );
        assert_eq!(door.toggle(&def, 1, true, 1.0), Ok(DoorState::Open));
        assert_eq!(
            door.toggle(&def, 1, false, 2.0),
            Ok(DoorState::Locked),
            "qualquer um fecha, e ela volta trancada"
        );
        assert_eq!(door.toggle(&def, 1, true, 3.0), Ok(DoorState::Open));
        assert!(!door.auto_close(&def, 12.9));
        assert!(door.auto_close(&def, 13.0));
        assert_eq!(door.state(), DoorState::Locked);
    }

    #[test]
    fn level_and_lock_without_key() {
        let by_level = locked(None, 10);
        let mut door = Door::new(&by_level, 0.0);
        let denied = door.toggle(&by_level, 9, false, 0.0).unwrap_err();
        assert_eq!(
            denied.notice(str::to_owned),
            "Trancada: precisa do nível 10."
        );
        assert_eq!(door.toggle(&by_level, 10, false, 0.0), Ok(DoorState::Open));

        let sealed = locked(None, 0);
        let mut door = Door::new(&sealed, 0.0);
        assert_eq!(door.toggle(&sealed, 99, true, 0.0), Err(DoorDenied::Locked));
        door.set(DoorState::Closed, 0.0);
        assert_eq!(
            door.toggle(&sealed, 1, false, 0.0),
            Ok(DoorState::Open),
            "o mod tirou a tranca"
        );

        let free = DoorDef {
            level_required: 3,
            ..DoorDef::default()
        };
        let mut door = Door::new(&free, 0.0);
        let denied = door.toggle(&free, 1, false, 0.0).unwrap_err();
        assert_eq!(denied.notice(str::to_owned), "Esta porta exige o nível 3.");
        assert!(
            !door.auto_close(&free, 1e9),
            "auto_close_secs = 0: nunca fecha"
        );
    }
}
