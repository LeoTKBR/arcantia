//! Mundo multiplayer sem a população do modo história: só ficam as entidades do servidor e os
//! NPCs úteis do jogo (vendedores), que não bloqueiam a passagem.
//!
//! O jogo enche o mapa sozinho com guardas, aldeões (`BP_Tier3_Character_C`), alunos agendados,
//! fantasmas, bichos do ambiente e inimigos dos encontros. Nada disso existe para o servidor
//! (não tem vida, posição nem saque dele) e ainda fecha passagens. Aqui:
//!
//! - ao entrar em cada mapa, desligamos os bichos do ambiente
//!   (`AmbientCreatureSpawnManager.SetSpawningEnabled(false)` + `CullAllCreatures`) e os
//!   figurantes sentados (`PopulationManager.EnableSeatFillers(false)`);
//! - a cada [`SWEEP_INTERVAL`] uma thread à parte lista os `Character` vivos, as estações de
//!   venda e os objetos do modo história que não são personagens (buscas caras no GObjects,
//!   nunca na game thread) e decide cada um com [`crate::game::native_action`] e
//!   [`crate::game::is_story_prop`]: vendedor = visível e atravessável; personagem do modo
//!   história = escondido (pelo gerenciador de visibilidade do próprio jogo, com a prioridade
//!   máxima), sem colisão, sem movimento e sem IA; barreira ou figurante = fora de cena
//!   (malha invisível e sem colisão, com os atores filhos: as alabardas das armaduras).
//!
//! **Regras do servidor** (`NativeRules`, mapa v6) vêm **antes** da regra padrão
//! ([`crate::game::native_decision`]): a varredura também lista os atores cuja classe (ou uma
//! ancestral) casa com alguma regra e resolve cada um com [`crate::sync::map::resolve_rule`].
//! `Keep` impede a regra padrão de esconder e **devolve** ao jogo o que já tinha sido escondido;
//! `Hide` esconde (personagem) ou tira de cena (outro ator); `Passable` deixa visível e sem
//! bloquear. Quando as regras mudam, os atores já tratados são reavaliados na varredura seguinte.
//! Atores criados pelo mod (bonecos e objetos do mapa, com os filhos) nunca são tocados.
//!
//! **Nada é destruído**: o jogo (agenda dos alunos, carregamento da viagem rápida) continua
//! achando os personagens dele. Um ator só é tratado se aparecer em **duas** varreduras
//! seguidas: um boneco recém-criado pelo mod já estará registrado na segunda.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::Result;
use arcantia_protocol::{NativeRule, Vec3};
use arcantia_sdk::types::FVector;
use arcantia_sdk::{engine, phoenix, utilitiesruntime};

use super::calls::{HIGHEST_VISIBILITY_PRIORITY, cdo, object_name};
use crate::game::{NativeAction, is_story_prop, native_action, native_decision};
use crate::sync::map::{any_rule_matches, resolve_rule};
use crate::ue::memory::read_checked;
use crate::ue::{Engine, ObjectPtr, RF_ARCHETYPE_OBJECT};

/// Intervalo entre varreduras.
pub(super) const SWEEP_INTERVAL: Duration = Duration::from_secs(2);
/// Atores tratados por tarefa na game thread.
pub(super) const MAX_PER_SWEEP: usize = 24;
/// Estação de venda do jogo (balcão onde o vendedor fica).
const VENDOR_STATION: &str = "BP_StationVendor_C";
/// `ECollisionChannel::ECC_Pawn` e `ECollisionResponse::ECR_Ignore`/`ECR_Block`.
const ECC_PAWN: u8 = 2;
const ECR_IGNORE: u8 = 0;
const ECR_BLOCK: u8 = 2;
/// Atores filhos tratados junto com uma barreira (as armas das armaduras).
const MAX_CHILDREN: usize = 8;

/// Ator nativo achado numa varredura, com a decisão (regra do servidor ou padrão).
#[derive(Debug, Clone, Copy)]
pub(super) struct Native {
    pub actor: ObjectPtr,
    pub action: NativeAction,
    /// É um `Character` (esconder = gerenciador de visibilidade; atravessar = cápsula).
    pub character: bool,
}

/// O que fazer com um ator nesta passada: desfazer o tratamento anterior (a regra mudou) e/ou
/// aplicar o novo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Step {
    pub actor: ObjectPtr,
    pub character: bool,
    pub undo: Option<NativeAction>,
    pub apply: NativeAction,
}

/// O que foi aplicado a um ator: ele (pelo nome do objeto) e a decisão.
pub(super) type Applied = (ObjectPtr, (u32, u32), NativeAction);

/// Estado da limpeza no mapa atual.
#[derive(Debug, Default)]
pub(super) struct Population {
    /// Bichos do ambiente já desligados neste mapa.
    pub systems_off: bool,
    last_sweep: Option<Instant>,
    scan: Option<mpsc::Receiver<Vec<Native>>>,
    /// Candidatos da varredura anterior.
    previous: HashSet<ObjectPtr>,
    /// Já tratados: nome do objeto (a memória pode ser reusada por outro ator) e a decisão.
    done: HashMap<ObjectPtr, ((u32, u32), NativeAction)>,
    /// Regras do servidor (valem a partir da próxima varredura).
    rules: Arc<Vec<NativeRule>>,
}

impl Population {
    /// Mapa novo: tudo recomeça (as regras do servidor continuam).
    pub fn world_unloaded(&mut self) {
        *self = Self {
            rules: Arc::clone(&self.rules),
            ..Self::default()
        };
    }

    /// Regras novas do servidor: a próxima varredura começa já, sem esperar o intervalo.
    pub fn set_rules(&mut self, rules: &[NativeRule]) {
        self.rules = Arc::new(rules.to_vec());
        self.last_sweep = None;
    }

    /// Começa uma varredura se já passou o intervalo e nenhuma está em andamento.
    pub fn start_scan(&mut self, engine: &Arc<Engine>) {
        if self.scan.is_some()
            || self
                .last_sweep
                .is_some_and(|t| t.elapsed() < SWEEP_INTERVAL)
        {
            return;
        }
        self.last_sweep = Some(Instant::now());
        let engine = Arc::clone(engine);
        let rules = Arc::clone(&self.rules);
        // Os já tratados são reavaliados: uma regra nova pode devolvê-los ao jogo.
        let revisit: Vec<ObjectPtr> = self.done.keys().copied().collect();
        let (tx, rx) = mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new()
            .name("arcantia-populacao".into())
            .spawn(move || {
                let _ = tx.send(scan(&engine, &rules, &revisit));
            });
        if spawned.is_ok() {
            self.scan = Some(rx);
        }
    }

    /// Resultado da varredura, se terminou: os atores vistos também na anterior, ainda não
    /// tratados (ou com decisão nova) e que `protect` não protege (jogador, bonecos e objetos do
    /// mapa do mod), no máximo [`MAX_PER_SWEEP`].
    pub fn take_pending(&mut self, protect: impl Fn(ObjectPtr) -> bool) -> Vec<Step> {
        let Some(rx) = &self.scan else {
            return Vec::new();
        };
        let found = match rx.try_recv() {
            Ok(found) => found,
            Err(mpsc::TryRecvError::Empty) => return Vec::new(),
            Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.scan = None;
        let found: Vec<Native> = found.into_iter().filter(|n| !protect(n.actor)).collect();
        let current: HashSet<ObjectPtr> = found.iter().map(|n| n.actor).collect();
        let pending = found
            .into_iter()
            .filter(|n| self.previous.contains(&n.actor))
            .filter_map(|n| {
                // Decisão anterior, se a memória ainda é do mesmo ator.
                let before = self
                    .done
                    .get(&n.actor)
                    .filter(|(name, _)| Some(*name) == object_name(n.actor))
                    .map(|(_, action)| *action);
                let undo = before.filter(|b| *b != n.action && *b != NativeAction::Keep);
                let unchanged = before == Some(n.action)
                    // O jogo recicla os aldeões e os figurantes: mostra de novo e religa a
                    // colisão.
                    && still_applied(n.actor, n.action);
                if unchanged || (n.action == NativeAction::Keep && undo.is_none()) {
                    return None;
                }
                Some(Step {
                    actor: n.actor,
                    character: n.character,
                    undo,
                    apply: n.action,
                })
            })
            .take(MAX_PER_SWEEP)
            .collect();
        self.previous = current;
        pending
    }

    /// Anota o que foi aplicado (`Keep` = devolvido ao jogo: sai da lista).
    pub fn mark_done(&mut self, applied: &[Applied]) {
        for (actor, name, action) in applied {
            if *action == NativeAction::Keep {
                self.done.remove(actor);
            } else {
                self.done.insert(*actor, (*name, *action));
            }
        }
        // Ponteiros de atores que sumiram não interessam mais.
        if self.done.len() > 4096 {
            let previous = &self.previous;
            self.done.retain(|a, _| previous.contains(a));
        }
    }
}

/// A decisão ainda vale: escondido = `bHidden` ligado; fora de cena = malha raiz invisível; nos
/// dois, `bActorEnableCollision` desligado (leitura de bits, sem `bool` Rust).
fn still_applied(actor: ObjectPtr, action: NativeAction) -> bool {
    let bit = |base: usize, field: arcantia_sdk::BitField| {
        read_checked::<u8>(base + field.offset).map(|b| b & field.mask() != 0)
    };
    let no_collision = bit(actor, engine::actor::offsets::B_ACTOR_ENABLE_COLLISION) == Some(false);
    match action {
        NativeAction::Hide => {
            bit(actor, engine::actor::offsets::B_HIDDEN) == Some(true) && no_collision
        }
        NativeAction::Clear => {
            let root = read_checked::<usize>(actor + engine::actor::offsets::ROOT_COMPONENT)
                .filter(|r| *r != 0);
            root.is_none_or(|r| bit(r, engine::scene_component::offsets::B_VISIBLE) == Some(false))
                && no_collision
        }
        NativeAction::Keep | NativeAction::Passable => true,
    }
}

fn actor_location(actor: ObjectPtr) -> Option<Vec3> {
    let root: usize = read_checked(actor + engine::actor::offsets::ROOT_COMPONENT)?;
    let v: FVector = read_checked(root + engine::scene_component::offsets::RELATIVE_LOCATION)?;
    Some(Vec3::new(v.x, v.y, v.z))
}

/// Atores nativos e o que fazer com cada um: os personagens vivos, os objetos do modo história
/// que não são personagens, os atores cujas classes casam com alguma regra do servidor e os já
/// tratados (`revisit`). Varre o GObjects: chame fora da game thread.
fn scan(engine: &Engine, rules: &[NativeRule], revisit: &[ObjectPtr]) -> Vec<Native> {
    let (Some(character), Some(actor_class)) = (
        engine.find_class(engine::character::FULL_NAME),
        engine.find_class(engine::actor::FULL_NAME),
    ) else {
        return Vec::new();
    };
    let stations: Vec<Vec3> = engine
        .find_objects_by_class_short(VENDOR_STATION)
        .into_iter()
        .filter_map(actor_location)
        .collect();
    // Cadeia de nomes por classe (são poucas classes para muitos atores).
    let mut chains: HashMap<ObjectPtr, Vec<String>> = HashMap::new();
    let mut seen: HashSet<ObjectPtr> = HashSet::new();
    let mut out = Vec::new();
    let mut decide = |actor: ObjectPtr, out: &mut Vec<Native>| {
        if !seen.insert(actor) || !engine.is_live(actor) {
            return;
        }
        // SAFETY: leituras conferidas do cabeçalho do objeto.
        let Some(header) = (unsafe { engine.header(actor) }) else {
            return;
        };
        if header.object_flags & RF_ARCHETYPE_OBJECT != 0 {
            return; // modelo de Blueprint, não um ator no mapa
        }
        let class = header.class_private as ObjectPtr;
        if !engine.class_is_child_of(class, actor_class) {
            return; // componente ou outro objeto que casou com o padrão
        }
        let chain = chains
            .entry(class)
            .or_insert_with(|| engine.class_chain_names(class));
        let Some(position) = actor_location(actor) else {
            return;
        };
        let is_character = engine.class_is_child_of(class, character);
        let default = if is_character {
            chain.first().map_or(NativeAction::Keep, |c| {
                native_action(c, position, &stations)
            })
        } else if chain.iter().any(|c| is_story_prop(c)) {
            NativeAction::Clear
        } else {
            NativeAction::Keep
        };
        let rule = resolve_rule(rules, chain, position);
        out.push(Native {
            actor,
            action: native_decision(rule, default, is_character),
            character: is_character,
        });
    };
    for actor in engine.instances_of(character) {
        decide(actor, &mut out);
    }
    for actor in engine
        .find_objects_by_class_rule(|name| is_story_prop(name) || any_rule_matches(rules, name))
    {
        decide(actor, &mut out);
    }
    for actor in revisit {
        decide(*actor, &mut out);
    }
    out
}

/// Desliga os bichos do ambiente e os figurantes sentados do modo história. Game thread.
pub(super) fn systems_off_now(engine: &Engine) -> Result<()> {
    use phoenix::ambient_creature_spawn_manager as ambient;
    use phoenix::population_manager as population;

    let mut get = engine.frame(&population::functions::GET)?;
    // SAFETY: game thread; função estática chamada no objeto padrão da classe.
    unsafe { engine.invoke(cdo(engine, population::FULL_NAME)?, &mut get) };
    let manager: ObjectPtr = get.get("ReturnValue")?;
    if manager != 0 && engine.is_live(manager) {
        let mut seats = engine.frame(&population::functions::ENABLE_SEAT_FILLERS)?;
        seats.set_bool("inActivate", false)?;
        // SAFETY: game thread; gerenciador vivo.
        unsafe { engine.invoke(manager, &mut seats) };
    }

    let mut get = engine.frame(&ambient::functions::GET)?;
    // SAFETY: game thread; função estática chamada no objeto padrão da classe.
    unsafe { engine.invoke(cdo(engine, ambient::FULL_NAME)?, &mut get) };
    let manager: ObjectPtr = get.get("ReturnValue")?;
    if manager != 0 && engine.is_live(manager) {
        let mut off = engine.frame(&ambient::functions::SET_SPAWNING_ENABLED)?;
        off.set_bool("bEnabled", false)?;
        // SAFETY: game thread; gerenciador vivo.
        unsafe { engine.invoke(manager, &mut off) };
        let mut cull = engine.frame(&ambient::functions::CULL_ALL_CREATURES)?;
        cull.set_bool("bFadeOut", false)?;
        // SAFETY: game thread; gerenciador vivo.
        unsafe { engine.invoke(manager, &mut cull) };
    }
    Ok(())
}

/// Desfaz o tratamento anterior e aplica o novo a cada ator ainda vivo. Game thread.
pub(super) fn apply_now(engine: &Engine, steps: &[Step]) -> Result<Vec<Applied>> {
    let mut applied = Vec::new();
    for step in steps.iter().filter(|s| engine.is_live(s.actor)) {
        let Some(name) = object_name(step.actor) else {
            continue;
        };
        let (actor, character) = (step.actor, step.character);
        match step.undo {
            Some(NativeAction::Passable) => pass_through_now(engine, actor, character, false)?,
            Some(NativeAction::Hide) => unhide_now(engine, actor)?,
            Some(NativeAction::Clear) => clear_now(engine, actor, false)?,
            Some(NativeAction::Keep) | None => {}
        }
        match step.apply {
            NativeAction::Keep => {}
            NativeAction::Passable => pass_through_now(engine, actor, character, true)?,
            NativeAction::Hide => hide_now(engine, actor)?,
            NativeAction::Clear => clear_now(engine, actor, true)?,
        }
        applied.push((actor, name, step.apply));
    }
    Ok(applied)
}

/// Deixa (ou deixa de deixar) o ator atravessável. Personagem: só a cápsula deixa de bloquear
/// pessoas (o chão continua o segurando). Outro ator: sem colisão nenhuma.
fn pass_through_now(
    engine: &Engine,
    actor: ObjectPtr,
    character: bool,
    passable: bool,
) -> Result<()> {
    if !character {
        return set_actor_collision_now(engine, actor, !passable);
    }
    let Some(capsule) =
        read_checked::<usize>(actor + engine::character::offsets::CAPSULE_COMPONENT)
            .filter(|c| *c != 0 && engine.is_live(*c))
    else {
        return Ok(());
    };
    let mut frame =
        engine.frame(&engine::primitive_component::functions::SET_COLLISION_RESPONSE_TO_CHANNEL)?;
    frame.set::<u8>("Channel", ECC_PAWN)?;
    frame.set::<u8>("NewResponse", if passable { ECR_IGNORE } else { ECR_BLOCK })?;
    frame.set_bool("bUpdateOverlaps", false)?;
    // SAFETY: game thread; componente vivo do ator vivo.
    unsafe { engine.invoke(capsule, &mut frame) };
    Ok(())
}

fn set_actor_collision_now(engine: &Engine, actor: ObjectPtr, enabled: bool) -> Result<()> {
    let mut collision = engine.frame(&engine::actor::functions::SET_ACTOR_ENABLE_COLLISION)?;
    collision.set_bool("bNewActorEnableCollision", enabled)?;
    // SAFETY: game thread; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(actor, &mut collision) };
    Ok(())
}

/// Devolve ao jogo um personagem escondido por [`hide_now`]: retira o nosso pedido de
/// visibilidade (o gerenciador do jogo volta a decidir, como antes) e religa colisão e
/// movimento. O controle da IA, solto ao esconder, não volta (o jogo o recria quando
/// reaproveita o NPC).
fn unhide_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    use utilitiesruntime::managed_state_component as managed;

    let mut show = engine.frame(&managed::functions::BP_FINISH_SETTING_HIDDEN_PRIORITIZED)?;
    show.set("Actor", actor)?;
    show.set::<u8>("Priority", HIGHEST_VISIBILITY_PRIORITY)?;
    show.set("Provider", actor)?;
    // SAFETY: game thread; função estática no CDO; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(cdo(engine, managed::FULL_NAME)?, &mut show) };
    set_actor_collision_now(engine, actor, true)?;
    if let Some(cmc) = read_checked::<usize>(actor + engine::character::offsets::CHARACTER_MOVEMENT)
        .filter(|c| *c != 0 && engine.is_live(*c))
    {
        let mut tick =
            engine.frame(&engine::actor_component::functions::SET_COMPONENT_TICK_ENABLED)?;
        tick.set_bool("bEnabled", true)?;
        // SAFETY: game thread; componente vivo.
        unsafe { engine.invoke(cmc, &mut tick) };
    }
    Ok(())
}

/// Some da tela (pedido de maior prioridade no gerenciador de visibilidade do jogo, que manda
/// no `SetActorHiddenInGame`), perde a colisão, o movimento (sem colisão ele cairia pelo chão) e
/// o controle da IA.
fn hide_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    use utilitiesruntime::managed_state_component as managed;

    let mut hide = engine.frame(&managed::functions::BP_START_SETTING_HIDDEN_PRIORITIZED)?;
    hide.set("Actor", actor)?;
    hide.set_bool("IsHidden", true)?;
    hide.set::<u8>("Priority", HIGHEST_VISIBILITY_PRIORITY)?;
    hide.set("Provider", actor)?;
    // SAFETY: game thread; função estática no CDO; ator vivo (conferido pelo chamador).
    unsafe { engine.invoke(cdo(engine, managed::FULL_NAME)?, &mut hide) };

    if let Some(cmc) = read_checked::<usize>(actor + engine::character::offsets::CHARACTER_MOVEMENT)
        .filter(|c| *c != 0 && engine.is_live(*c))
    {
        let mut tick =
            engine.frame(&engine::actor_component::functions::SET_COMPONENT_TICK_ENABLED)?;
        tick.set_bool("bEnabled", false)?;
        // SAFETY: game thread; componente vivo.
        unsafe { engine.invoke(cmc, &mut tick) };
    }

    let mut collision = engine.frame(&engine::actor::functions::SET_ACTOR_ENABLE_COLLISION)?;
    collision.set_bool("bNewActorEnableCollision", false)?;
    // SAFETY: game thread; ator vivo.
    unsafe { engine.invoke(actor, &mut collision) };

    let mut detach =
        engine.frame(&engine::pawn::functions::DETACH_FROM_CONTROLLER_PENDING_DESTROY)?;
    // SAFETY: game thread; ator vivo (é um `Character`, logo um `Pawn`).
    unsafe { engine.invoke(actor, &mut detach) };
    Ok(())
}

/// Tira de cena (`gone = true`) um objeto que não é personagem, e os atores filhos dele (as
/// alabardas que as armaduras seguram): `SetActorHiddenInGame` (atores comuns), a malha raiz
/// invisível com os componentes presos a ela (figurantes, cuja visibilidade de ator é do sistema
/// de multidão e ignora `SetActorHiddenInGame`) e sem colisão. `gone = false` desfaz tudo.
fn clear_now(engine: &Engine, actor: ObjectPtr, gone: bool) -> Result<()> {
    let children: Vec<ObjectPtr> = read_checked::<usize>(actor + engine::actor::offsets::CHILDREN)
        .zip(read_checked::<i32>(
            actor + engine::actor::offsets::CHILDREN + 8,
        ))
        .filter(|(data, n)| *data != 0 && *n > 0)
        .map(|(data, n)| {
            (0..(n as usize).min(MAX_CHILDREN))
                .filter_map(|i| read_checked::<usize>(data + i * 8))
                .filter(|c| *c != 0 && engine.is_live(*c))
                .collect()
        })
        .unwrap_or_default();
    for target in std::iter::once(actor).chain(children) {
        let mut hidden = engine.frame(&engine::actor::functions::SET_ACTOR_HIDDEN_IN_GAME)?;
        hidden.set_bool("bNewHidden", gone)?;
        // SAFETY: game thread; ator vivo (conferido aqui ou pelo chamador).
        unsafe { engine.invoke(target, &mut hidden) };

        if let Some(root) = read_checked::<usize>(target + engine::actor::offsets::ROOT_COMPONENT)
            .filter(|r| *r != 0 && engine.is_live(*r))
        {
            let mut visible = engine.frame(&engine::scene_component::functions::SET_VISIBILITY)?;
            visible.set_bool("bNewVisibility", !gone)?;
            visible.set_bool("bPropagateToChildren", true)?;
            // SAFETY: game thread; componente vivo do ator vivo.
            unsafe { engine.invoke(root, &mut visible) };
        }

        set_actor_collision_now(engine, target, !gone)?;
    }
    Ok(())
}
