//! Implementação real de [`GameBridge`] sobre a memória do Hogwarts Legacy.
//!
//! Estado atual (ver `docs/roadmap.md`):
//! - ✅ leitura do personagem local (`Phoenix.Biped_Player`): posição, rotação, velocidade, modo;
//! - ⏳ puppets remotos (spawn/movimento/animação): **fase 2** — hoje apenas registra em log.
//!
//! Leituras de memória acontecem fora da game thread (valores podem estar "no meio" de uma
//! atualização; aceitável para posição). **Escritas e chamadas de função** devem ir para a
//! game thread via `ue::hooks::run_on_game_thread`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use hlmp_protocol::{PlayerId, PlayerInfo, PlayerState, Rot3, Vec3};
use hlmp_sdk::types::{EMovementMode, FRotator, FVector};
use hlmp_sdk::{engine, phoenix};
use tracing::{debug, info, warn};

use super::{GameBridge, classify_movement};
use crate::ue::memory::read_checked;
use crate::ue::{Engine, ObjectPtr};

/// Intervalo mínimo entre buscas do personagem local no GObjects (busca é cara).
const LOOKUP_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub struct UeBridge {
    engine: Arc<Engine>,
    player_class: Option<ObjectPtr>,
    local_player: Option<ObjectPtr>,
    last_lookup: Option<Instant>,
}

impl UeBridge {
    pub fn new(engine: Arc<Engine>) -> Self {
        Self {
            engine,
            player_class: None,
            local_player: None,
            last_lookup: None,
        }
    }

    fn find_local_player(&mut self) -> Option<ObjectPtr> {
        let class = match self.player_class {
            Some(c) => c,
            None => {
                let c = self.engine.find_class(phoenix::biped_player::FULL_NAME)?;
                self.player_class = Some(c);
                c
            }
        };
        if let Some(player) = self.local_player {
            // SAFETY: `player` e `class` vieram do GObjects; `is_a` só lê a cadeia de classes.
            if unsafe { self.engine.is_a(player, class) } {
                return Some(player);
            }
            info!("personagem local mudou (carregamento de mapa?)");
            self.local_player = None;
        }
        if self
            .last_lookup
            .is_some_and(|t| t.elapsed() < LOOKUP_INTERVAL)
        {
            return None;
        }
        self.last_lookup = Some(Instant::now());
        let found = self.engine.instances_of(class).into_iter().next();
        if let Some(p) = found {
            info!(ptr = format_args!("0x{p:x}"), "personagem local encontrado");
        }
        self.local_player = found;
        found
    }
}

fn vec3(v: FVector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn rot3(r: FRotator) -> Rot3 {
    Rot3::new(r.pitch, r.yaw, r.roll)
}

impl GameBridge for UeBridge {
    fn local_state(&mut self) -> Option<PlayerState> {
        let actor = self.find_local_player()?;
        let root: usize = read_checked(actor + engine::actor::offsets::ROOT_COMPONENT)?;
        let position: FVector =
            read_checked(root + engine::scene_component::offsets::RELATIVE_LOCATION)?;
        let rotation: FRotator =
            read_checked(root + engine::scene_component::offsets::RELATIVE_ROTATION)?;

        let movement_component: usize =
            read_checked(actor + engine::character::offsets::CHARACTER_MOVEMENT)?;
        let velocity: FVector =
            read_checked(movement_component + engine::movement_component::offsets::VELOCITY)
                .unwrap_or_default();
        let mode = EMovementMode(
            read_checked::<u8>(
                movement_component + engine::character_movement_component::offsets::MOVEMENT_MODE,
            )
            .unwrap_or(0),
        );

        let velocity = vec3(velocity);
        Some(PlayerState {
            seq: 0,
            position: vec3(position),
            rotation: rot3(rotation),
            velocity,
            movement: classify_movement(mode, velocity),
            flags: 0,
        })
    }

    fn on_player_joined(&mut self, info: &PlayerInfo) {
        // Fase 2: spawnar um ator (ex.: NPC estudante) via GameplayStatics na game thread.
        info!(player_id = info.player_id, nickname = %info.nickname, "jogador remoto entrou (puppet: fase 2)");
    }

    fn on_player_left(&mut self, player_id: PlayerId) {
        info!(player_id, "jogador remoto saiu");
    }

    fn apply_remote(&mut self, player_id: PlayerId, state: &PlayerState) {
        // Fase 2: K2_SetActorLocationAndRotation no puppet, via run_on_game_thread.
        debug!(player_id, pos = ?state.position, "estado remoto (puppet: fase 2)");
    }

    fn show_message(&mut self, text: &str) {
        // Fase 3: exibir na HUD/overlay.
        if text.is_empty() {
            warn!("mensagem vazia");
        }
        info!("[mensagem] {text}");
    }
}
