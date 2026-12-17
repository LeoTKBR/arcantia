//! Do "jogo abriu" até "jogando no servidor", sem o jogador passar pelo menu.
//!
//! Máquina de estados **pura** (sem engine, sem rede): recebe a fase do jogo e os eventos do
//! servidor e devolve [`Action`]s que o runtime executa via `GameBridge`/`NetClient`.
//!
//! ```text
//!                     Welcome (personagem do servidor)
//!                                  │
//!          look = Some ────────────┴──────────── look = None (conta nova)
//!               │                                      │
//!        Entering: menu → StartWorld{false}     Creating: menu → StartWorld{true}
//!               │  (mundo carregado)                   │  (criador do jogo; jogador cria)
//!        ApplyCharacter (visual + posição)      no mundo → CaptureLook → SubmitLook
//!               │                                      │  LookSaved do servidor
//!               └──────────────► Playing ◄─────────────┘  ApplyCharacter
//! ```
//!
//! O servidor é a fonte de verdade: o visual capturado só vale depois do `LookSaved`, e o que
//! é aplicado na engine é sempre o [`Character`] que veio do servidor.

use std::time::{Duration, Instant};

use hlmp_protocol::handoff::ModStage;
use hlmp_protocol::{Character, CharacterLook, validate};

/// Intervalo entre tentativas de ler o visual depois do criador.
pub const CAPTURE_RETRY: Duration = Duration::from_secs(5);
/// Espera após o servidor recusar um visual.
pub const REJECT_BACKOFF: Duration = Duration::from_secs(30);

/// Onde o jogo está, do ponto de vista do mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldPhase {
    /// Engine ainda não localizada / sem `GameInstance`.
    NotReady,
    /// Menu inicial (ou telas antes dele): dá para mandar carregar o mundo.
    FrontEnd,
    /// Personagem local existe no mundo.
    InWorld,
}

/// O que o runtime deve fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Carregar o mundo. `new_character` = abrir o criador de personagem do jogo.
    StartWorld { new_character: bool },
    /// Aplicar na engine o personagem do servidor.
    ApplyCharacter(Character),
    /// Ler o visual atual do personagem local e devolver em [`Bootstrap::on_captured`].
    CaptureLook,
    /// Enviar o visual ao servidor.
    SubmitLook(CharacterLook),
    /// Atualizar o status exibido no launcher.
    Status(ModStage, String),
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    WaitingWelcome,
    Entering {
        requested: bool,
    },
    Creating {
        requested: bool,
        next_capture: Option<Instant>,
    },
    AwaitingLook,
    Playing,
}

#[derive(Debug)]
pub struct Bootstrap {
    state: State,
    character: Option<Character>,
    /// Se `false`, não pede para carregar o mundo (o jogador usa o menu).
    auto_enter: bool,
}

impl Bootstrap {
    pub fn new(auto_enter: bool) -> Self {
        Self {
            state: State::WaitingWelcome,
            character: None,
            auto_enter,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.state == State::Playing
    }

    pub fn character(&self) -> Option<&Character> {
        self.character.as_ref()
    }

    /// O servidor aceitou a entrada e mandou o personagem. Também é chamado depois de uma
    /// reconexão (#28): quem já está jogando continua jogando (o mundo já está carregado com
    /// o personagem do servidor), e um pedido de carregar o mundo nunca é repetido.
    pub fn on_welcome(&mut self, character: Character) {
        let requested = match &self.state {
            State::WaitingWelcome => false,
            State::Playing => {
                self.character = Some(character);
                return;
            }
            State::Entering { requested } | State::Creating { requested, .. } => *requested,
            State::AwaitingLook => true,
        };
        self.state = if character.look.is_some() {
            State::Entering { requested }
        } else {
            State::Creating {
                requested,
                next_capture: None,
            }
        };
        self.character = Some(character);
    }

    /// Chamado a cada tick do runtime.
    pub fn step(&mut self, phase: WorldPhase, now: Instant) -> Vec<Action> {
        let Some(character) = self.character.clone() else {
            return Vec::new();
        };
        match &mut self.state {
            State::WaitingWelcome | State::AwaitingLook | State::Playing => Vec::new(),
            State::Entering { requested } => match phase {
                WorldPhase::InWorld => {
                    self.state = State::Playing;
                    vec![
                        Action::ApplyCharacter(character),
                        Action::Status(ModStage::Running, "No servidor".into()),
                    ]
                }
                WorldPhase::FrontEnd if !*requested && self.auto_enter => {
                    *requested = true;
                    vec![
                        Action::StartWorld {
                            new_character: false,
                        },
                        Action::Status(ModStage::EnteringWorld, "Carregando o mundo...".into()),
                    ]
                }
                _ => Vec::new(),
            },
            State::Creating {
                requested,
                next_capture,
            } => match phase {
                WorldPhase::InWorld => {
                    if next_capture.is_some_and(|t| now < t) {
                        return Vec::new();
                    }
                    *next_capture = Some(now + CAPTURE_RETRY);
                    vec![Action::CaptureLook]
                }
                WorldPhase::FrontEnd if !*requested && self.auto_enter => {
                    *requested = true;
                    vec![
                        Action::StartWorld {
                            new_character: true,
                        },
                        Action::Status(
                            ModStage::CreatingCharacter,
                            "Crie seu personagem no criador do jogo".into(),
                        ),
                    ]
                }
                _ => Vec::new(),
            },
        }
    }

    /// Resultado de [`Action::CaptureLook`].
    pub fn on_captured(&mut self, look: Option<CharacterLook>, now: Instant) -> Vec<Action> {
        if !matches!(self.state, State::Creating { .. }) {
            return Vec::new();
        }
        let Some(look) = look else {
            return Vec::new(); // tenta de novo no próximo intervalo
        };
        match validate::character_look(&look) {
            Ok(()) => {
                self.state = State::AwaitingLook;
                vec![
                    Action::SubmitLook(look),
                    Action::Status(ModStage::CreatingCharacter, "Salvando personagem...".into()),
                ]
            }
            Err(why) => {
                self.state = State::Creating {
                    requested: true,
                    next_capture: Some(now + REJECT_BACKOFF),
                };
                vec![Action::Status(
                    ModStage::Error,
                    format!("visual lido do jogo é inválido: {why}"),
                )]
            }
        }
    }

    /// O servidor gravou o visual.
    pub fn on_look_saved(&mut self, look: CharacterLook) -> Vec<Action> {
        let Some(character) = &mut self.character else {
            return Vec::new();
        };
        character.look = Some(look);
        let character = character.clone();
        self.state = State::Playing;
        vec![
            Action::ApplyCharacter(character),
            Action::Status(ModStage::Running, "Personagem salvo no servidor".into()),
        ]
    }

    /// O servidor recusou o visual.
    pub fn on_look_rejected(&mut self, reason: &str, now: Instant) -> Vec<Action> {
        if self.state != State::AwaitingLook {
            return Vec::new();
        }
        self.state = State::Creating {
            requested: true,
            next_capture: Some(now + REJECT_BACKOFF),
        };
        vec![Action::Status(
            ModStage::Error,
            format!("servidor recusou o visual: {reason}"),
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlmp_protocol::{Appearance, AvatarPreset, AvatarSlot};

    fn look() -> CharacterLook {
        CharacterLook {
            presets: vec![
                AvatarPreset {
                    slot: AvatarSlot::HeadStyle,
                    name: "Head_01".into(),
                },
                AvatarPreset {
                    slot: AvatarSlot::SkinColor,
                    name: "Skin_02".into(),
                },
            ],
        }
    }

    fn character(look: Option<CharacterLook>) -> Character {
        Character {
            name: "Alice".into(),
            appearance: Appearance::default(),
            look,
            spawn: None,
        }
    }

    fn has_start(actions: &[Action], new: bool) -> bool {
        actions.contains(&Action::StartWorld { new_character: new })
    }

    #[test]
    fn existing_character_enters_world_without_menu() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "sem Welcome não faz nada"
        );
        b.on_welcome(character(Some(look())));
        assert!(b.step(WorldPhase::NotReady, now).is_empty());
        assert!(has_start(&b.step(WorldPhase::FrontEnd, now), false));
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "pede uma vez só"
        );
        let actions = b.step(WorldPhase::InWorld, now);
        assert!(matches!(actions[0], Action::ApplyCharacter(_)));
        assert!(b.is_playing());
    }

    #[test]
    fn new_account_goes_through_creator_and_server() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        assert!(has_start(&b.step(WorldPhase::FrontEnd, now), true));
        assert_eq!(b.step(WorldPhase::InWorld, now), vec![Action::CaptureLook]);
        assert!(
            b.step(WorldPhase::InWorld, now).is_empty(),
            "respeita o intervalo"
        );
        assert!(
            b.on_captured(None, now).is_empty(),
            "visual ainda não disponível"
        );
        let later = now + CAPTURE_RETRY;
        assert_eq!(
            b.step(WorldPhase::InWorld, later),
            vec![Action::CaptureLook]
        );
        let actions = b.on_captured(Some(look()), later);
        assert!(matches!(actions[0], Action::SubmitLook(_)));
        assert!(!b.is_playing(), "só joga depois do servidor confirmar");

        let actions = b.on_look_saved(look());
        match &actions[0] {
            Action::ApplyCharacter(c) => assert_eq!(c.look, Some(look())),
            other => panic!("{other:?}"),
        }
        assert!(b.is_playing());
    }

    #[test]
    fn rejected_look_backs_off() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        b.step(WorldPhase::InWorld, now);
        b.on_captured(Some(look()), now);
        let actions = b.on_look_rejected("não", now);
        assert!(matches!(actions[0], Action::Status(ModStage::Error, _)));
        assert!(b.step(WorldPhase::InWorld, now + CAPTURE_RETRY).is_empty());
        assert_eq!(
            b.step(WorldPhase::InWorld, now + REJECT_BACKOFF),
            vec![Action::CaptureLook]
        );
    }

    #[test]
    fn invalid_captured_look_is_not_sent() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        b.step(WorldPhase::InWorld, now);
        let actions = b.on_captured(Some(CharacterLook::default()), now);
        assert!(!actions.iter().any(|a| matches!(a, Action::SubmitLook(_))));
    }

    #[test]
    fn reconnect_while_playing_keeps_playing() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
        b.step(WorldPhase::FrontEnd, now);
        b.step(WorldPhase::InWorld, now);
        assert!(b.is_playing());
        b.on_welcome(character(Some(look())));
        assert!(b.is_playing());
        assert!(
            b.step(WorldPhase::InWorld, now).is_empty(),
            "não reaplica nem recarrega"
        );
    }

    #[test]
    fn reconnect_before_world_does_not_request_twice() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
        assert!(has_start(&b.step(WorldPhase::FrontEnd, now), false));
        b.on_welcome(character(Some(look())));
        assert!(b.step(WorldPhase::FrontEnd, now).is_empty());
        assert!(matches!(
            b.step(WorldPhase::InWorld, now)[0],
            Action::ApplyCharacter(_)
        ));
    }

    #[test]
    fn reconnect_while_awaiting_look() {
        let now = Instant::now();
        // O servidor gravou o visual antes de a conexão cair: entra aplicando-o.
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        b.step(WorldPhase::InWorld, now);
        b.on_captured(Some(look()), now);
        b.on_welcome(character(Some(look())));
        assert!(matches!(
            b.step(WorldPhase::InWorld, now)[0],
            Action::ApplyCharacter(_)
        ));
        // Não gravou: captura e envia de novo.
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        b.step(WorldPhase::InWorld, now);
        b.on_captured(Some(look()), now);
        b.on_welcome(character(None));
        assert_eq!(b.step(WorldPhase::InWorld, now), vec![Action::CaptureLook]);
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "não reabre o criador"
        );
    }

    #[test]
    fn manual_mode_waits_for_player() {
        let now = Instant::now();
        let mut b = Bootstrap::new(false);
        b.on_welcome(character(Some(look())));
        assert!(b.step(WorldPhase::FrontEnd, now).is_empty());
        assert!(matches!(
            b.step(WorldPhase::InWorld, now)[0],
            Action::ApplyCharacter(_)
        ));
    }
}
