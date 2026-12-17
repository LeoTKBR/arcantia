//! Detecção de troca de mapa (#13): o jogador sai do mundo (tela de carregamento, menu) e
//! volta. Os atores do mundo antigo deixam de existir, então os ponteiros dos bonecos ficam
//! inválidos. Lógica pura sobre a sequência de [`WorldPhase`].

use super::bootstrap::WorldPhase;

/// Ticks seguidos fora do mundo para considerar que o mundo foi descarregado (a detecção do
/// personagem tem intervalos; uma leitura isolada não basta).
pub const UNLOAD_DEBOUNCE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldTransition {
    /// O personagem local apareceu no mundo.
    Loaded,
    /// O mundo foi descarregado.
    Unloaded,
}

#[derive(Debug, Default)]
pub struct WorldTracker {
    in_world: bool,
    away: u32,
}

impl WorldTracker {
    pub fn update(&mut self, phase: WorldPhase) -> Option<WorldTransition> {
        if phase == WorldPhase::InWorld {
            self.away = 0;
            if !self.in_world {
                self.in_world = true;
                return Some(WorldTransition::Loaded);
            }
            return None;
        }
        if self.in_world {
            self.away += 1;
            if self.away >= UNLOAD_DEBOUNCE {
                self.in_world = false;
                self.away = 0;
                return Some(WorldTransition::Unloaded);
            }
        }
        None
    }

    pub fn in_world(&self) -> bool {
        self.in_world
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_with_debounce() {
        let mut w = WorldTracker::default();
        assert_eq!(w.update(WorldPhase::FrontEnd), None);
        assert_eq!(w.update(WorldPhase::InWorld), Some(WorldTransition::Loaded));
        assert_eq!(w.update(WorldPhase::InWorld), None);
        assert_eq!(w.update(WorldPhase::NotReady), None);
        assert_eq!(
            w.update(WorldPhase::InWorld),
            None,
            "oscilação isolada é ignorada"
        );
        for _ in 1..UNLOAD_DEBOUNCE {
            assert_eq!(w.update(WorldPhase::NotReady), None);
        }
        assert_eq!(
            w.update(WorldPhase::NotReady),
            Some(WorldTransition::Unloaded)
        );
        assert!(!w.in_world());
        assert_eq!(w.update(WorldPhase::NotReady), None);
        assert_eq!(w.update(WorldPhase::InWorld), Some(WorldTransition::Loaded));
    }
}
