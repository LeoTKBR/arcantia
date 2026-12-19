//! Ponte entre a lógica de sincronização e o jogo.
//!
//! [`GameBridge`] isola **todo** acesso ao jogo atrás de um trait. Assim:
//! - `runtime`/`sync`/`hud` são testáveis com uma implementação falsa ([`LogOnlyBridge`]);
//! - a implementação real (`ue_bridge`, só Windows) concentra o código `unsafe`.

#[cfg(windows)]
pub mod ue_bridge;

use arcantia_protocol::{
    Actor, Character, EntityId, EntityInfo, EntityState, MapObjectKind, NativeRule,
    NativeRuleAction, PlayerId, PlayerInfo, PlayerState, Target, Vec3, Vitals, Weather,
};
use tracing::info;

pub use crate::diagnostics::MovementThresholds;
use crate::diagnostics::VerificationReport;
use crate::hud::InputEvent;
use crate::hud::draw::HudFrame;
pub use crate::runtime::bootstrap::{CreatedCharacter, WorldPhase};
pub use crate::sync::loadout::{GameLock, Loadout};
pub use crate::sync::map::{MapActor, MapSpawnRequest, MapSpawnResult, NativeCandidate};
pub use crate::sync::spells::{CastTarget, LocalCast};

/// Efeito visual de um feitiço lançado por outro jogador ou entidade.
#[derive(Debug, Clone, PartialEq)]
pub struct SpellVisual {
    pub caster: Actor,
    /// Nome do feitiço no jogo (`SpellInfo.effect`).
    pub effect: String,
    pub target: Target,
    /// Ponto do alvo, quando conhecido (jogador/entidade/ponto).
    pub target_position: Option<Vec3>,
}

/// Leitura bruta do movimento local para calibração.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementSample {
    /// `EMovementMode` da engine (valor cru).
    pub engine_mode: u8,
    pub velocity: Vec3,
}

/// Acesso ao jogo. Tudo que é novo tem implementação padrão "sem efeito" para as pontes
/// de teste; a ponte real (`ue_bridge`) sobrescreve.
pub trait GameBridge {
    /// Em que fase o jogo está (menu, mundo...).
    fn world_phase(&mut self) -> WorldPhase {
        WorldPhase::InWorld
    }

    /// Pede à engine para carregar o mundo sem passar pelo menu nem pela introdução.
    fn start_world(&mut self) -> anyhow::Result<()> {
        info!("start_world (sem efeito nesta ponte)");
        Ok(())
    }

    /// Abre o criador de personagem do jogo (conta nova).
    fn open_creator(&mut self) -> anyhow::Result<()> {
        info!("open_creator (sem efeito nesta ponte)");
        Ok(())
    }

    /// `true` uma vez, quando o jogador confirma o personagem no criador do jogo.
    fn creator_finished(&mut self) -> bool {
        false
    }

    /// Aplica o personagem vindo do servidor: visual, casa e posição salva.
    fn apply_character(&mut self, character: &Character) -> anyhow::Result<()> {
        info!(name = %character.name, "apply_character (sem efeito nesta ponte)");
        Ok(())
    }

    /// Lê o corpo e o visual do personagem local (depois do criador do jogo).
    fn capture_look(&mut self) -> Option<CreatedCharacter> {
        None
    }

    /// Estado do personagem local, ou `None` se o jogador não estiver no mundo (menu,
    /// tela de carregamento, cutscene...). O campo `seq` é preenchido pelo runtime.
    fn local_state(&mut self) -> Option<PlayerState>;

    /// Um jogador remoto entrou ou mudou (visual): criar/atualizar o boneco que o representa.
    fn on_player_joined(&mut self, info: &PlayerInfo);

    /// Um jogador remoto saiu: destruir o boneco.
    fn on_player_left(&mut self, player_id: PlayerId);

    /// Posiciona/anima o boneco de `player_id` com o estado interpolado.
    fn apply_remote(&mut self, player_id: PlayerId, state: &PlayerState);

    /// Mostra uma mensagem ao jogador (log; o HUD tem o próprio modelo).
    fn show_message(&mut self, text: &str);

    // ----- v3: bonecos, entidades e mundo -----

    /// Fim do tick do runtime: a ponte pode enviar à game thread o que acumulou.
    fn end_tick(&mut self) {}

    /// O mundo foi descarregado (troca de mapa / tela de carregamento): os ponteiros dos
    /// bonecos ficaram inválidos. A ponte esquece os atores sem destruí-los e os recria
    /// quando o mundo voltar.
    fn on_world_unloaded(&mut self) {}

    /// Sessão encerrada: destruir todos os bonecos e entidades.
    fn clear_remotes(&mut self) {}

    /// Uma criatura/NPC do servidor entrou na área de interesse.
    fn on_entity_spawned(&mut self, info: &EntityInfo) {
        let _ = info;
    }

    /// A entidade saiu da área de interesse ou sumiu do mundo.
    fn on_entity_despawned(&mut self, entity: EntityId) {
        let _ = entity;
    }

    /// Posiciona/anima o boneco da entidade com o estado interpolado.
    fn apply_entity(&mut self, entity: EntityId, state: &EntityState) {
        let _ = (entity, state);
    }

    /// Teleporta o personagem local (reaparecimento decidido pelo servidor, #21).
    fn teleport_local(&mut self, position: Vec3, yaw: f32) -> anyhow::Result<()> {
        info!(?position, yaw, "teleport_local (sem efeito nesta ponte)");
        Ok(())
    }

    /// Vida decidida pelo servidor para um boneco. Zero = derrotado (cai no jogo); acima de zero
    /// depois disso = reapareceu.
    fn set_vitals(&mut self, actor: Actor, vitals: Vitals) {
        let _ = (actor, vitals);
    }

    /// O boneco atacou ou lançou um feitiço: tocar o golpe.
    fn on_attack(&mut self, actor: Actor) {
        let _ = actor;
    }

    /// Vida do jogador local na barra do próprio jogo. O dano do jogo não vale: só o do servidor.
    fn set_local_vitals(&mut self, vitals: Vitals) {
        let _ = vitals;
    }

    /// Ponto logo acima da cabeça do boneco, para o nome.
    fn head_position(&self, actor: Actor) -> Option<Vec3> {
        let _ = actor;
        None
    }

    /// Travas que o jogo carregou, para expandir os padrões do servidor (`FT_OL_*`). Vazia se
    /// não deu para ler.
    fn game_locks(&mut self) -> Vec<GameLock> {
        Vec::new()
    }

    /// Abre as travas do jogo e equipa os feitiços que o servidor liberou.
    fn apply_loadout(&mut self, loadout: &Loadout) -> anyhow::Result<()> {
        info!(?loadout, "apply_loadout (sem efeito nesta ponte)");
        Ok(())
    }

    /// Feitiços lançados pelo jogador local desde a última chamada (#19).
    fn poll_local_casts(&mut self) -> Vec<LocalCast> {
        Vec::new()
    }

    /// Reproduz o efeito visual de um feitiço remoto (sem dano: o servidor decide).
    fn play_spell_effect(&mut self, visual: &SpellVisual) {
        let _ = visual;
    }

    /// Hora do jogo (0–24), se disponível (#27).
    fn game_hour(&mut self) -> Option<f32> {
        None
    }

    /// Ajusta a hora do jogo. `frozen` = relógio parado no servidor.
    fn set_game_time(&mut self, hour: f32, frozen: bool) -> anyhow::Result<()> {
        let _ = (hour, frozen);
        Ok(())
    }

    /// Aplica o clima do servidor.
    fn set_weather(&mut self, weather: Weather) -> anyhow::Result<()> {
        let _ = weather;
        Ok(())
    }

    /// Impede que o jogo grave o save local enquanto conectado. Devolve se o bloqueio
    /// está ativo.
    fn protect_local_save(&mut self) -> anyhow::Result<bool> {
        Ok(false)
    }

    // ----- v6: mapa do servidor -----

    /// Pede a criação dos atores de objetos do mapa (classe `archetype`, transformação completa).
    /// As respostas chegam por [`GameBridge::poll_map_spawns`], com o mesmo `ticket`.
    fn spawn_map_objects(&mut self, requests: &[MapSpawnRequest]) {
        let _ = requests;
    }

    /// Criações de atores do mapa concluídas desde a última chamada (`actor = None`: a classe
    /// não existe; o HUD mostra um marcador de reserva).
    fn poll_map_spawns(&mut self) -> Vec<MapSpawnResult> {
        Vec::new()
    }

    /// Destrói um ator criado por [`GameBridge::spawn_map_objects`]. Nunca destrói um ator nativo.
    fn destroy_map_actor(&mut self, actor: MapActor) {
        let _ = actor;
    }

    /// Aplica o estado do objeto (porta aberta/fechada/trancada, baú) ao ator já criado.
    fn apply_map_state(&mut self, actor: MapActor, kind: &MapObjectKind) {
        let _ = (actor, kind);
    }

    /// Regras do servidor sobre o que é nativo do jogo (lista completa; substitui a anterior).
    fn set_native_rules(&mut self, rules: &[NativeRule]) {
        let _ = rules;
    }

    /// Começa a varredura dos atores nativos a até `radius` cm do jogador (exportação para o
    /// editor). `false` = esta ponte não sabe varrer (a exportação responde vazia).
    fn begin_native_scan(&mut self, radius: f32) -> bool {
        let _ = radius;
        false
    }

    /// Resultado da varredura, quando terminar.
    fn poll_native_scan(&mut self) -> Option<Vec<NativeCandidate>> {
        None
    }

    // ----- HUD e teclado -----

    /// Entrega o quadro do HUD para a camada gráfica.
    fn render_hud(&mut self, frame: &HudFrame) {
        let _ = frame;
    }

    /// Teclas desde a última chamada.
    fn poll_input(&mut self) -> Vec<InputEvent> {
        Vec::new()
    }

    /// Liga/desliga a captura de texto (o jogo para de receber o teclado).
    fn set_text_capture(&mut self, capture: bool) {
        let _ = capture;
    }

    // ----- diagnóstico -----

    /// Autoteste da inicialização (assinaturas, vtable, game thread).
    fn run_diagnostics(&mut self) -> Option<VerificationReport> {
        None
    }

    /// Leitura crua do movimento local, para calibração.
    fn movement_sample(&mut self) -> Option<MovementSample> {
        None
    }
}

/// `Phoenix.HouseIds` do jogo para a casa do servidor (conferido no dump:
/// `HOUSE_GRYFFINDOR = 0` … `HOUSE_SLYTHERIN = 3`). `None` = sem casa (não força nada).
pub fn game_house_id(house: arcantia_protocol::House) -> Option<u8> {
    use arcantia_protocol::House;
    use arcantia_sdk::types::HouseIds;
    match house {
        House::Gryffindor => Some(HouseIds::HOUSE_GRYFFINDOR.0),
        House::Hufflepuff => Some(HouseIds::HOUSE_HUFFLEPUFF.0),
        House::Ravenclaw => Some(HouseIds::HOUSE_RAVENCLAW.0),
        House::Slytherin => Some(HouseIds::HOUSE_SLYTHERIN.0),
        House::Unknown => None,
    }
}

/// `EGenderEnum` do jogo: MALE = 0, FEMALE = 1.
pub fn game_gender(gender: arcantia_protocol::Gender) -> Option<u8> {
    match gender {
        arcantia_protocol::Gender::Male => Some(0),
        arcantia_protocol::Gender::Female => Some(1),
        arcantia_protocol::Gender::Unknown => None,
    }
}

/// Inverso de [`game_gender`].
pub fn server_gender(gender: u8) -> arcantia_protocol::Gender {
    match gender {
        0 => arcantia_protocol::Gender::Male,
        1 => arcantia_protocol::Gender::Female,
        _ => arcantia_protocol::Gender::Unknown,
    }
}

/// Personagens do próprio jogo que ficam como estão: não são gente nem bicho, só usam a classe
/// `Character` (placas de viagem rápida, quadros que se mexem), servem o jogador (montarias e
/// vassoura) ou são prévias da interface.
pub fn keeps_native_character(class_name: &str) -> bool {
    const KEEP: [&str; 7] = [
        "FastTravel",
        "PillarPlaque",
        "Portrait",
        "Mount",
        "Broom",
        "Player",
        "Preview",
    ];
    KEEP.iter().any(|k| class_name.contains(k))
}

/// Até esta distância (cm, no plano) de uma estação de venda o NPC é o vendedor dela.
pub const VENDOR_RADIUS: f32 = 300.0;

/// O que fazer com um personagem do próprio jogo no mundo multiplayer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeAction {
    /// Peça do cenário ou do jogador: não mexer.
    Keep,
    /// Útil (vendedor): fica visível, mas não bloqueia a passagem.
    Passable,
    /// População do modo história (guardas, aldeões, alunos, fantasmas, inimigos e bichos dos
    /// encontros): escondido, sem colisão, sem movimento e sem IA. O mundo do servidor só tem as
    /// entidades dele.
    Hide,
    /// Objeto do modo história que não é personagem: barreira de passagem (armaduras que cruzam
    /// as armas na escada, bloqueios de progresso) ou figurante leve de multidão (alunos
    /// sentados). Sai de cena: invisível e sem colisão, junto com os atores filhos (as armas).
    Clear,
}

/// Objetos do modo história que não são personagens e saem de cena no multiplayer, pelo nome da
/// classe (ou de uma ancestral): conferidos no dump do build 1613387.
pub fn is_story_prop(class_name: &str) -> bool {
    /// Classes exatas: figurante de multidão (`Phoenix.Tier4_Actor`, os alunos sentados), as
    /// armaduras que cruzam as alabardas na escada do dormitório e o campo de força de bloqueio.
    const EXACT: [&str; 3] = [
        "Tier4_Actor",
        "BP_HW_RavenclawArmor_C",
        "BP_ForcefieldBlocker_C",
    ];
    /// Famílias: bloqueios de progresso da história (`BP_ProgressBlocker_C`, `_A2_C`, ...).
    const PREFIXES: [&str; 1] = ["BP_ProgressBlocker"];
    EXACT.iter().any(|e| class_name.eq_ignore_ascii_case(e))
        || PREFIXES.iter().any(|p| class_name.starts_with(p))
}

/// Decide pelo nome da classe e pela distância até as estações de venda do mapa.
pub fn native_action(class_name: &str, position: Vec3, vendor_stations: &[Vec3]) -> NativeAction {
    if keeps_native_character(class_name) {
        return NativeAction::Keep;
    }
    let at_station = vendor_stations.iter().any(|s| {
        let (dx, dy) = (s.x - position.x, s.y - position.y);
        (dx * dx + dy * dy).sqrt() <= VENDOR_RADIUS && (s.z - position.z).abs() <= VENDOR_RADIUS
    });
    if at_station {
        NativeAction::Passable
    } else {
        NativeAction::Hide
    }
}

/// Decisão final para um ator nativo: a regra do servidor, se houver, vem **antes** da regra
/// padrão do mod. `Keep` impede a regra padrão de esconder; `Hide` esconde um personagem como a
/// população do modo história ([`NativeAction::Hide`]) e tira de cena qualquer outro ator, com os
/// filhos ([`NativeAction::Clear`]); `Passable` deixa visível e sem bloquear a passagem.
pub fn native_decision(
    rule: Option<NativeRuleAction>,
    default: NativeAction,
    is_character: bool,
) -> NativeAction {
    match rule {
        None => default,
        Some(NativeRuleAction::Keep) => NativeAction::Keep,
        Some(NativeRuleAction::Passable) => NativeAction::Passable,
        Some(NativeRuleAction::Hide) if is_character => NativeAction::Hide,
        Some(NativeRuleAction::Hide) => NativeAction::Clear,
    }
}

/// Traduz o `EMovementMode` da engine + velocidade para o modo simplificado do protocolo,
/// com os limiares padrão.
pub fn classify_movement(
    mode: arcantia_sdk::types::EMovementMode,
    velocity: arcantia_protocol::Vec3,
) -> arcantia_protocol::MovementMode {
    classify_movement_with(mode, velocity, &MovementThresholds::default())
}

/// Como [`classify_movement`], com limiares configuráveis (`mod.toml`).
pub fn classify_movement_with(
    mode: arcantia_sdk::types::EMovementMode,
    velocity: arcantia_protocol::Vec3,
    t: &MovementThresholds,
) -> arcantia_protocol::MovementMode {
    use arcantia_protocol::MovementMode as M;
    use arcantia_sdk::types::EMovementMode as E;

    let horizontal = (velocity.x * velocity.x + velocity.y * velocity.y).sqrt();
    match mode {
        E::MOVE_Falling if velocity.z > 0.0 => M::Jump,
        E::MOVE_Falling => M::Fall,
        E::MOVE_Swimming => M::Swim,
        E::MOVE_Flying => M::Fly,
        E::MOVE_Walking | E::MOVE_NavWalking => match horizontal {
            s if s < t.idle => M::Idle,
            s if s < t.jog => M::Walk,
            s if s < t.sprint => M::Jog,
            _ => M::Sprint,
        },
        _ => M::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{MovementMode, Vec3};
    use arcantia_sdk::types::EMovementMode;

    #[test]
    fn movement_classification() {
        let walk = EMovementMode::MOVE_Walking;
        assert_eq!(classify_movement(walk, Vec3::ZERO), MovementMode::Idle);
        assert_eq!(
            classify_movement(walk, Vec3::new(100.0, 0.0, 0.0)),
            MovementMode::Walk
        );
        assert_eq!(
            classify_movement(walk, Vec3::new(400.0, 0.0, 0.0)),
            MovementMode::Jog
        );
        assert_eq!(
            classify_movement(walk, Vec3::new(0.0, 700.0, 0.0)),
            MovementMode::Sprint
        );
        let fall = EMovementMode::MOVE_Falling;
        assert_eq!(
            classify_movement(fall, Vec3::new(0.0, 0.0, 300.0)),
            MovementMode::Jump
        );
        assert_eq!(
            classify_movement(fall, Vec3::new(0.0, 0.0, -300.0)),
            MovementMode::Fall
        );
        assert_eq!(
            classify_movement(EMovementMode(200), Vec3::ZERO),
            MovementMode::Idle
        );
    }

    #[test]
    fn story_props_leave_and_decor_stays() {
        for class in [
            "Tier4_Actor",
            "BP_HW_RavenclawArmor_C",
            "BP_ProgressBlocker_Generic_C",
            "BP_ProgressBlocker_A2_C",
            "BP_ForcefieldBlocker_C",
        ] {
            assert!(is_story_prop(class), "{class}");
        }
        // Armaduras de enfeite nas paredes, a viagem rápida e os bancos ficam.
        for class in [
            "BP_HW_Armor_Kit_C",
            "BP_FastTravel_C",
            "BP_Couch2p_C",
            "BP_Tier3_Character_C",
            "BP_SimpleDungeonBlocker_C",
        ] {
            assert!(!is_story_prop(class), "{class}");
        }
    }

    #[test]
    fn vendors_stay_passable_and_the_rest_hides() {
        let stations = [Vec3::new(1000.0, 0.0, 0.0)];
        let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        assert_eq!(
            native_action("BP_Tier3_Character_C", at(1200.0, 50.0), &stations),
            NativeAction::Passable,
            "aldeão atrás do balcão = vendedor"
        );
        assert_eq!(
            native_action("BP_Tier3_Character_C", at(1400.0, 0.0), &stations),
            NativeAction::Hide
        );
        assert_eq!(
            native_action("BP_Tier3_Character_C", at(1000.0, 600.0), &stations),
            NativeAction::Hide,
            "andar de cima não é a mesma loja"
        );
        assert_eq!(
            native_action("BP_FastTravel_PillarPlaque_C", at(9e5, 0.0), &[]),
            NativeAction::Keep
        );
    }

    #[test]
    fn story_population_goes_and_world_props_stay() {
        for gone in [
            "BP_Tier3_Character_C",
            "BP_Student_C",
            "BP_Ghost_C",
            "BP_Sheep_Creature_C",
            "BP_Goblin_Warrior_C",
        ] {
            assert!(!keeps_native_character(gone), "{gone}");
        }
        for kept in [
            "BP_FastTravel_PillarPlaque_C",
            "BP_PortraitCharacter_C",
            "BP_Biped_Player_C",
            "BP_Graphorn_Mount_C",
        ] {
            assert!(keeps_native_character(kept), "{kept}");
        }
    }

    #[test]
    fn server_rules_come_before_the_default() {
        use NativeRuleAction as R;
        assert_eq!(
            native_decision(Some(R::Keep), NativeAction::Hide, true),
            NativeAction::Keep,
            "Keep impede a regra padrão"
        );
        assert_eq!(
            native_decision(Some(R::Keep), NativeAction::Clear, false),
            NativeAction::Keep
        );
        assert_eq!(
            native_decision(Some(R::Hide), NativeAction::Keep, true),
            NativeAction::Hide
        );
        assert_eq!(
            native_decision(Some(R::Hide), NativeAction::Keep, false),
            NativeAction::Clear
        );
        assert_eq!(
            native_decision(Some(R::Passable), NativeAction::Hide, true),
            NativeAction::Passable
        );
        assert_eq!(
            native_decision(None, NativeAction::Clear, false),
            NativeAction::Clear
        );
    }

    #[test]
    fn house_and_gender_mapping() {
        use arcantia_protocol::{Gender, House};
        assert_eq!(game_house_id(House::Gryffindor), Some(0));
        assert_eq!(game_house_id(House::Slytherin), Some(3));
        assert_eq!(game_house_id(House::Unknown), None);
        assert_eq!(game_gender(Gender::Female), Some(1));
        assert_eq!(game_gender(Gender::Unknown), None);
        for g in [Gender::Male, Gender::Female] {
            assert_eq!(server_gender(game_gender(g).unwrap()), g);
        }
        assert_eq!(server_gender(7), Gender::Unknown);
    }

    #[test]
    fn custom_thresholds() {
        let t = MovementThresholds {
            idle: 5.0,
            jog: 500.0,
            sprint: 800.0,
        };
        let walk = EMovementMode::MOVE_Walking;
        assert_eq!(
            classify_movement_with(walk, Vec3::new(400.0, 0.0, 0.0), &t),
            MovementMode::Walk
        );
        assert_eq!(
            classify_movement_with(walk, Vec3::new(700.0, 0.0, 0.0), &t),
            MovementMode::Jog
        );
    }
}

/// Implementação que só registra em log. Usada antes da engine estar pronta, em testes
/// e como modo de diagnóstico.
#[derive(Debug, Default)]
pub struct LogOnlyBridge;

impl GameBridge for LogOnlyBridge {
    fn local_state(&mut self) -> Option<PlayerState> {
        None
    }
    fn on_player_joined(&mut self, info: &PlayerInfo) {
        info!(player_id = info.player_id, nickname = %info.nickname, "jogador remoto entrou");
    }
    fn on_player_left(&mut self, player_id: PlayerId) {
        info!(player_id, "jogador remoto saiu");
    }
    fn apply_remote(&mut self, _player_id: PlayerId, _state: &PlayerState) {}
    fn show_message(&mut self, text: &str) {
        info!("[mensagem] {text}");
    }
    fn on_entity_spawned(&mut self, info: &EntityInfo) {
        info!(entity = info.entity, name = %info.name, archetype = %info.archetype, "entidade entrou");
    }
    fn on_entity_despawned(&mut self, entity: EntityId) {
        info!(entity, "entidade saiu");
    }
}
