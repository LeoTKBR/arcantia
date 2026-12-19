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
//!        Entering: StartWorld assim que       Creating: OpenCreator na tela de título
//!        o mapa de abertura existir             │ (o jogador cria e confirma)
//!        (antes dos logos e do menu)          CaptureLook → SubmitLook
//!               │                                      │ LookSaved do servidor
//!               │◄─────────────────────────────────────┘
//!        no mundo → ApplyCharacter → Playing
//!               ▲                      │ o jogador voltou ao menu do jogo
//!               └──────────────────────┘
//! ```
//!
//! O servidor é a fonte de verdade: o visual capturado só vale depois do `LookSaved`, e o que
//! é aplicado na engine é sempre o [`Character`] que veio do servidor.
//!
//! Nenhum pedido ao jogo é feito "uma vez só": a engine pode ignorar uma viagem (carga em
//! andamento, máquina lenta), então o pedido é repetido enquanto a fase não mudar.

use std::time::{Duration, Instant};

use arcantia_protocol::handoff::ModStage;
use arcantia_protocol::{Character, CharacterLook, Gender, SavedTransform, validate};

/// Intervalo entre tentativas de ler o visual depois do criador.
pub const CAPTURE_RETRY: Duration = Duration::from_secs(1);
/// Espera após o servidor recusar um visual.
pub const REJECT_BACKOFF: Duration = Duration::from_secs(30);
/// Quanto esperar o jogo reagir à abertura do criador antes de pedir de novo.
pub const REQUEST_RETRY: Duration = Duration::from_secs(30);
/// Idem para a viagem ao mundo. Na tela de título, depois de o jogador sair para o menu, o jogo
/// ignora alguns pedidos seguidos; repetir é seguro porque a viagem tira o jogo da tela de
/// abertura em poucos segundos.
pub const TRAVEL_RETRY: Duration = Duration::from_secs(8);
/// Nova tentativa quando o próprio pedido falhou (ex.: mapa de abertura ainda incompleto).
pub const FAILED_RETRY: Duration = Duration::from_secs(2);

/// Onde o jogo está, do ponto de vista do mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldPhase {
    /// Engine ainda não localizada, ou mapa carregando.
    NotReady,
    /// Mapa de abertura pronto (logos, avisos): já dá para viajar para o mundo.
    FrontEnd,
    /// Tela de título ou menu: dá também para abrir o criador de personagem.
    Title,
    /// Criador de personagem do jogo aberto.
    Creator,
    /// Personagem local no mundo, com o carregamento terminado.
    InWorld,
}

impl WorldPhase {
    /// Mapa de abertura do jogo (tudo que não é mundo nem carregamento).
    pub fn is_front_end(self) -> bool {
        matches!(self, Self::FrontEnd | Self::Title | Self::Creator)
    }
}

/// Personagem lido do jogo depois do criador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedCharacter {
    pub gender: Gender,
    pub look: CharacterLook,
}

/// O que o runtime deve fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Carregar o mundo, sem menu nem introdução.
    StartWorld,
    /// Abrir o criador de personagem do jogo.
    OpenCreator,
    /// Aplicar na engine o personagem do servidor.
    ApplyCharacter(Character),
    /// Ler o visual atual do personagem local e devolver em [`Bootstrap::on_captured`].
    CaptureLook,
    /// Enviar corpo e visual ao servidor.
    SubmitLook(CreatedCharacter),
    /// Atualizar o status exibido no launcher.
    Status(ModStage, String),
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    WaitingWelcome,
    Entering,
    Creating {
        /// O jogador confirmou o personagem no criador.
        finished: bool,
        next_capture: Option<Instant>,
    },
    AwaitingLook,
    Playing,
}

#[derive(Debug)]
pub struct Bootstrap {
    state: State,
    character: Option<Character>,
    /// Quando o próximo pedido ao jogo pode ser feito (`None` = já).
    next_request: Option<Instant>,
    /// Se `false`, não pede para carregar o mundo (o jogador usa o menu).
    auto_enter: bool,
}

impl Bootstrap {
    pub fn new(auto_enter: bool) -> Self {
        Self {
            state: State::WaitingWelcome,
            character: None,
            next_request: None,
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
    /// o personagem do servidor).
    pub fn on_welcome(&mut self, character: Character) {
        self.state = match (&self.state, character.look.is_some()) {
            (State::Playing, _) => State::Playing,
            (_, true) => State::Entering,
            // A conexão caiu com o personagem já confirmado: capturar e enviar de novo.
            (State::AwaitingLook | State::Creating { finished: true, .. }, false) => {
                State::Creating {
                    finished: true,
                    next_capture: None,
                }
            }
            (_, false) => State::Creating {
                finished: false,
                next_capture: None,
            },
        };
        self.character = Some(character);
    }

    /// Última posição conhecida: para onde voltar se o jogador sair para o menu do jogo.
    pub fn set_position(&mut self, transform: SavedTransform) {
        if let Some(c) = &mut self.character {
            c.spawn = Some(transform);
        }
    }

    /// O jogador confirmou o personagem no criador do jogo.
    pub fn on_creator_finished(&mut self) {
        if let State::Creating { finished, .. } = &mut self.state {
            *finished = true;
        }
    }

    /// O jogo não aceitou o pedido ([`Action::StartWorld`]/[`Action::OpenCreator`]).
    pub fn on_request_failed(&mut self, now: Instant) {
        self.next_request = Some(now + FAILED_RETRY);
    }

    /// `true` se um pedido ao jogo pode sair agora (e marca o próximo).
    fn request(&mut self, now: Instant, wait: Duration) -> bool {
        if !self.auto_enter || self.next_request.is_some_and(|t| now < t) {
            return false;
        }
        self.next_request = Some(now + wait);
        true
    }

    /// Chamado a cada tick do runtime.
    pub fn step(&mut self, phase: WorldPhase, now: Instant) -> Vec<Action> {
        let Some(character) = self.character.clone() else {
            return Vec::new();
        };
        match self.state.clone() {
            State::WaitingWelcome | State::AwaitingLook => Vec::new(),
            State::Playing => {
                if phase.is_front_end() {
                    // Voltou ao menu do jogo: o mundo do servidor é o único destino.
                    self.state = State::Entering;
                    self.next_request = None;
                    return self.step(phase, now);
                }
                Vec::new()
            }
            State::Entering if phase == WorldPhase::InWorld => {
                self.state = State::Playing;
                self.next_request = None;
                vec![
                    Action::ApplyCharacter(character),
                    Action::Status(ModStage::Running, "No servidor".into()),
                ]
            }
            State::Entering if phase.is_front_end() && self.request(now, TRAVEL_RETRY) => vec![
                Action::Status(ModStage::EnteringWorld, "Carregando o mundo...".into()),
                Action::StartWorld,
            ],
            State::Creating {
                finished,
                next_capture,
            } if finished || phase == WorldPhase::InWorld => {
                if next_capture.is_some_and(|t| now < t) {
                    return Vec::new();
                }
                self.state = State::Creating {
                    finished,
                    next_capture: Some(now + CAPTURE_RETRY),
                };
                vec![Action::CaptureLook]
            }
            State::Creating { .. }
                if phase == WorldPhase::Title && self.request(now, REQUEST_RETRY) =>
            {
                vec![
                    Action::Status(
                        ModStage::CreatingCharacter,
                        "Crie seu personagem no jogo".into(),
                    ),
                    Action::OpenCreator,
                ]
            }
            State::Entering | State::Creating { .. } => Vec::new(),
        }
    }

    /// Resultado de [`Action::CaptureLook`].
    pub fn on_captured(&mut self, created: Option<CreatedCharacter>, now: Instant) -> Vec<Action> {
        if !matches!(self.state, State::Creating { .. }) {
            return Vec::new();
        }
        let Some(created) = created else {
            return Vec::new(); // tenta de novo no próximo intervalo
        };
        match validate::created_character(created.gender, &created.look) {
            Ok(()) => {
                self.state = State::AwaitingLook;
                vec![
                    Action::SubmitLook(created),
                    Action::Status(ModStage::CreatingCharacter, "Salvando personagem...".into()),
                ]
            }
            Err(why) => self.recapture(format!("visual lido do jogo é inválido: {why}"), now),
        }
    }

    /// O servidor gravou o visual: agora é entrar no mundo com ele.
    pub fn on_look_saved(&mut self, gender: Gender, look: CharacterLook) -> Vec<Action> {
        let Some(character) = &mut self.character else {
            return Vec::new();
        };
        character.appearance.gender = gender;
        character.look = Some(look);
        self.state = State::Entering;
        self.next_request = None;
        vec![Action::Status(
            ModStage::EnteringWorld,
            "Personagem salvo no servidor".into(),
        )]
    }

    /// O servidor recusou o visual.
    pub fn on_look_rejected(&mut self, reason: &str, now: Instant) -> Vec<Action> {
        if self.state != State::AwaitingLook {
            return Vec::new();
        }
        self.recapture(format!("servidor recusou o visual: {reason}"), now)
    }

    fn recapture(&mut self, message: String, now: Instant) -> Vec<Action> {
        self.state = State::Creating {
            finished: true,
            next_capture: Some(now + REJECT_BACKOFF),
        };
        vec![Action::Status(ModStage::Error, message)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{Appearance, AvatarPreset, AvatarSlot, Vec3};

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

    fn created() -> CreatedCharacter {
        CreatedCharacter {
            gender: Gender::Female,
            look: look(),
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

    fn starts(actions: &[Action]) -> bool {
        actions.contains(&Action::StartWorld)
    }

    fn opens(actions: &[Action]) -> bool {
        actions.contains(&Action::OpenCreator)
    }

    #[test]
    fn existing_character_enters_world_before_the_menu() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "sem Welcome não faz nada"
        );
        b.on_welcome(character(Some(look())));
        assert!(b.step(WorldPhase::NotReady, now).is_empty());
        assert!(
            starts(&b.step(WorldPhase::FrontEnd, now)),
            "não espera a tela de título"
        );
        assert!(b.step(WorldPhase::FrontEnd, now).is_empty());
        let actions = b.step(WorldPhase::InWorld, now);
        assert!(matches!(actions[0], Action::ApplyCharacter(_)));
        assert!(b.is_playing());
    }

    #[test]
    fn requests_are_repeated_until_the_game_reacts() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
        assert!(starts(&b.step(WorldPhase::FrontEnd, now)));
        assert!(
            starts(&b.step(WorldPhase::FrontEnd, now + TRAVEL_RETRY)),
            "a engine ignorou a viagem: pede de novo"
        );
        let later = now + TRAVEL_RETRY;
        b.on_request_failed(later);
        assert!(b.step(WorldPhase::FrontEnd, later).is_empty());
        assert!(starts(&b.step(WorldPhase::FrontEnd, later + FAILED_RETRY)));
    }

    #[test]
    fn new_account_goes_through_creator_and_server() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "abrir o criador antes do título trava o jogo"
        );
        assert!(opens(&b.step(WorldPhase::Title, now)));
        assert!(b.step(WorldPhase::Creator, now).is_empty());
        b.on_creator_finished();
        assert_eq!(b.step(WorldPhase::FrontEnd, now), vec![Action::CaptureLook]);
        assert!(
            b.step(WorldPhase::FrontEnd, now).is_empty(),
            "respeita o intervalo"
        );
        assert!(
            b.on_captured(None, now).is_empty(),
            "visual ainda não disponível"
        );
        let later = now + CAPTURE_RETRY;
        assert_eq!(
            b.step(WorldPhase::FrontEnd, later),
            vec![Action::CaptureLook]
        );
        let actions = b.on_captured(Some(created()), later);
        assert!(matches!(actions[0], Action::SubmitLook(_)));
        assert!(b.step(WorldPhase::FrontEnd, later).is_empty());

        b.on_look_saved(Gender::Female, look());
        assert!(!b.is_playing(), "só joga depois de entrar no mundo");
        assert!(
            starts(&b.step(WorldPhase::FrontEnd, later)),
            "entra sem esperar o intervalo do criador"
        );
        match &b.step(WorldPhase::InWorld, later)[0] {
            Action::ApplyCharacter(c) => {
                assert_eq!(c.look, Some(look()));
                assert_eq!(c.appearance.gender, Gender::Female);
            }
            other => panic!("{other:?}"),
        }
        assert!(b.is_playing());
    }

    #[test]
    fn rejected_look_backs_off() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(None));
        b.on_creator_finished();
        b.step(WorldPhase::FrontEnd, now);
        b.on_captured(Some(created()), now);
        let actions = b.on_look_rejected("não", now);
        assert!(matches!(actions[0], Action::Status(ModStage::Error, _)));
        assert!(b.step(WorldPhase::FrontEnd, now + CAPTURE_RETRY).is_empty());
        assert_eq!(
            b.step(WorldPhase::FrontEnd, now + REJECT_BACKOFF),
            vec![Action::CaptureLook]
        );
    }

    #[test]
    fn invalid_captured_look_is_not_sent() {
        let now = Instant::now();
        for bad in [
            CreatedCharacter {
                look: CharacterLook::default(),
                ..created()
            },
            CreatedCharacter {
                gender: Gender::Unknown,
                ..created()
            },
        ] {
            let mut b = Bootstrap::new(true);
            b.on_welcome(character(None));
            b.on_creator_finished();
            b.step(WorldPhase::FrontEnd, now);
            let actions = b.on_captured(Some(bad), now);
            assert!(!actions.iter().any(|a| matches!(a, Action::SubmitLook(_))));
        }
    }

    #[test]
    fn reconnect_while_playing_keeps_playing() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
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
    fn leaving_to_the_game_menu_returns_to_the_server_world() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
        b.step(WorldPhase::InWorld, now);
        let last = SavedTransform {
            position: Vec3::new(1.0, 2.0, 3.0),
            yaw: 90.0,
        };
        b.set_position(last);
        assert!(
            b.step(WorldPhase::NotReady, now).is_empty() && b.is_playing(),
            "trocar de mapa não é sair do mundo"
        );
        assert!(starts(&b.step(WorldPhase::Title, now)));
        assert!(!b.is_playing());
        match &b.step(WorldPhase::InWorld, now)[0] {
            Action::ApplyCharacter(c) => assert_eq!(c.spawn, Some(last)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn reconnect_before_world_does_not_request_twice() {
        let now = Instant::now();
        let mut b = Bootstrap::new(true);
        b.on_welcome(character(Some(look())));
        assert!(starts(&b.step(WorldPhase::FrontEnd, now)));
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
        let awaiting = || {
            let mut b = Bootstrap::new(true);
            b.on_welcome(character(None));
            b.on_creator_finished();
            b.step(WorldPhase::FrontEnd, now);
            b.on_captured(Some(created()), now);
            b
        };
        // O servidor gravou o visual antes de a conexão cair: entra com ele.
        let mut b = awaiting();
        b.on_welcome(character(Some(look())));
        assert!(starts(&b.step(WorldPhase::FrontEnd, now)));
        // Não gravou: captura e envia de novo, sem reabrir o criador.
        let mut b = awaiting();
        b.on_welcome(character(None));
        assert_eq!(b.step(WorldPhase::Title, now), vec![Action::CaptureLook]);
    }

    #[test]
    fn manual_mode_waits_for_player() {
        let now = Instant::now();
        let mut b = Bootstrap::new(false);
        b.on_welcome(character(Some(look())));
        assert!(b.step(WorldPhase::Title, now).is_empty());
        assert!(matches!(
            b.step(WorldPhase::InWorld, now)[0],
            Action::ApplyCharacter(_)
        ));
        // Conta nova que entrou pelo menu: o visual é lido no mundo.
        let mut b = Bootstrap::new(false);
        b.on_welcome(character(None));
        assert!(b.step(WorldPhase::Title, now).is_empty());
        assert_eq!(b.step(WorldPhase::InWorld, now), vec![Action::CaptureLook]);
    }
}
