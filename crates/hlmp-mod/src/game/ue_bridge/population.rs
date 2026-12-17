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
//! **Nada é destruído**: o jogo (agenda dos alunos, carregamento da viagem rápida) continua
//! achando os personagens dele. Um ator só é tratado se aparecer em **duas** varreduras
//! seguidas: um boneco recém-criado pelo mod já estará registrado na segunda.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::Result;
use hlmp_protocol::Vec3;
use hlmp_sdk::types::FVector;
use hlmp_sdk::{engine, phoenix, utilitiesruntime};

use super::calls::{HIGHEST_VISIBILITY_PRIORITY, cdo, object_name};
use crate::game::{NativeAction, is_story_prop, native_action};
use crate::ue::memory::read_checked;
use crate::ue::{Engine, ObjectPtr, RF_ARCHETYPE_OBJECT};

/// Intervalo entre varreduras.
pub(super) const SWEEP_INTERVAL: Duration = Duration::from_secs(2);
/// Atores tratados por tarefa na game thread.
pub(super) const MAX_PER_SWEEP: usize = 24;
/// Estação de venda do jogo (balcão onde o vendedor fica).
const VENDOR_STATION: &str = "BP_StationVendor_C";
/// `ECollisionChannel::ECC_Pawn` e `ECollisionResponse::ECR_Ignore`.
const ECC_PAWN: u8 = 2;
const ECR_IGNORE: u8 = 0;
/// Atores filhos tratados junto com uma barreira (as armas das armaduras).
const MAX_CHILDREN: usize = 8;

/// Personagem nativo achado numa varredura.
#[derive(Debug, Clone, Copy)]
pub(super) struct Native {
    pub actor: ObjectPtr,
    pub action: NativeAction,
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
}

impl Population {
    /// Mapa novo: tudo recomeça.
    pub fn world_unloaded(&mut self) {
        *self = Self::default();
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
        let (tx, rx) = mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new()
            .name("hlmp-populacao".into())
            .spawn(move || {
                let mut found = native_characters(&engine);
                found.extend(story_props(&engine));
                let _ = tx.send(found);
            });
        if spawned.is_ok() {
            self.scan = Some(rx);
        }
    }

    /// Resultado da varredura, se terminou: os personagens vistos também na anterior, ainda
    /// não tratados (ou com decisão nova) e que `protect` não protege (jogador, bonecos do
    /// mod), no máximo [`MAX_PER_SWEEP`].
    pub fn take_pending(&mut self, protect: impl Fn(ObjectPtr) -> bool) -> Vec<Native> {
        let Some(rx) = &self.scan else {
            return Vec::new();
        };
        let found = match rx.try_recv() {
            Ok(found) => found,
            Err(mpsc::TryRecvError::Empty) => return Vec::new(),
            Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.scan = None;
        let found: Vec<Native> = found
            .into_iter()
            .filter(|n| n.action != NativeAction::Keep && !protect(n.actor))
            .collect();
        let current: HashSet<ObjectPtr> = found.iter().map(|n| n.actor).collect();
        let pending = found
            .into_iter()
            .filter(|n| self.previous.contains(&n.actor))
            .filter(|n| {
                self.done.get(&n.actor).is_none_or(|(name, action)| {
                    Some(*name) != object_name(n.actor)
                        || *action != n.action
                        // O jogo recicla os aldeões e os figurantes: mostra de novo e religa a
                        // colisão.
                        || !still_applied(n.actor, n.action)
                })
            })
            .take(MAX_PER_SWEEP)
            .collect();
        self.previous = current;
        pending
    }

    /// Anota o que foi aplicado.
    pub fn mark_done(&mut self, applied: &[Applied]) {
        for (actor, name, action) in applied {
            self.done.insert(*actor, (*name, *action));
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
    let bit = |base: usize, field: hlmp_sdk::BitField| {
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

/// Personagens vivos do jogo e o que fazer com cada um. Varre o GObjects: chame fora da game
/// thread.
fn native_characters(engine: &Engine) -> Vec<Native> {
    let Some(class) = engine.find_class(engine::character::FULL_NAME) else {
        return Vec::new();
    };
    let stations: Vec<Vec3> = engine
        .find_objects_by_class_short(VENDOR_STATION)
        .into_iter()
        .filter_map(actor_location)
        .collect();
    engine
        .instances_of(class)
        .into_iter()
        .filter_map(|actor| {
            // SAFETY: leituras conferidas do cabeçalho do objeto.
            let header = unsafe { engine.header(actor) }?;
            if header.object_flags & RF_ARCHETYPE_OBJECT != 0 {
                return None; // modelo de Blueprint, não um ator no mapa
            }
            // SAFETY: a classe veio do cabeçalho de um objeto vivo do GObjects.
            let class_name = unsafe { engine.name_of(header.class_private as ObjectPtr) }?;
            let position = actor_location(actor)?;
            Some(Native {
                actor,
                action: native_action(&class_name, position, &stations),
            })
        })
        .collect()
}

/// Barreiras e figurantes do modo história (não são personagens). Varre o GObjects uma vez:
/// chame fora da game thread.
fn story_props(engine: &Engine) -> Vec<Native> {
    engine
        .find_objects_by_class_rule(is_story_prop)
        .into_iter()
        .map(|actor| Native {
            actor,
            action: NativeAction::Clear,
        })
        .collect()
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

/// Aplica a decisão a cada personagem ainda vivo. Game thread.
pub(super) fn apply_now(engine: &Engine, natives: &[Native]) -> Result<Vec<Applied>> {
    let mut applied = Vec::new();
    for n in natives.iter().filter(|n| engine.is_live(n.actor)) {
        let Some(name) = object_name(n.actor) else {
            continue;
        };
        match n.action {
            NativeAction::Keep => continue,
            NativeAction::Passable => pass_through_now(engine, n.actor)?,
            NativeAction::Hide => hide_now(engine, n.actor)?,
            NativeAction::Clear => clear_now(engine, n.actor)?,
        }
        applied.push((n.actor, name, n.action));
    }
    Ok(applied)
}

/// Personagens (o jogador e os bonecos) atravessam o vendedor; o chão continua o segurando.
fn pass_through_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
    let Some(capsule) =
        read_checked::<usize>(actor + engine::character::offsets::CAPSULE_COMPONENT)
            .filter(|c| *c != 0 && engine.is_live(*c))
    else {
        return Ok(());
    };
    let mut frame =
        engine.frame(&engine::primitive_component::functions::SET_COLLISION_RESPONSE_TO_CHANNEL)?;
    frame.set::<u8>("Channel", ECC_PAWN)?;
    frame.set::<u8>("NewResponse", ECR_IGNORE)?;
    frame.set_bool("bUpdateOverlaps", false)?;
    // SAFETY: game thread; componente vivo do ator vivo.
    unsafe { engine.invoke(capsule, &mut frame) };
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

/// Tira de cena um objeto que não é personagem, e os atores filhos dele (as alabardas que as
/// armaduras seguram): `SetActorHiddenInGame` (atores comuns), a malha raiz invisível com os
/// componentes presos a ela (figurantes, cuja visibilidade de ator é do sistema de multidão e
/// ignora `SetActorHiddenInGame`) e sem colisão.
fn clear_now(engine: &Engine, actor: ObjectPtr) -> Result<()> {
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
        hidden.set_bool("bNewHidden", true)?;
        // SAFETY: game thread; ator vivo (conferido aqui ou pelo chamador).
        unsafe { engine.invoke(target, &mut hidden) };

        if let Some(root) = read_checked::<usize>(target + engine::actor::offsets::ROOT_COMPONENT)
            .filter(|r| *r != 0 && engine.is_live(*r))
        {
            let mut visible = engine.frame(&engine::scene_component::functions::SET_VISIBILITY)?;
            visible.set_bool("bNewVisibility", false)?;
            visible.set_bool("bPropagateToChildren", true)?;
            // SAFETY: game thread; componente vivo do ator vivo.
            unsafe { engine.invoke(root, &mut visible) };
        }

        let mut collision = engine.frame(&engine::actor::functions::SET_ACTOR_ENABLE_COLLISION)?;
        collision.set_bool("bNewActorEnableCollision", false)?;
        // SAFETY: game thread; ator vivo.
        unsafe { engine.invoke(target, &mut collision) };
    }
    Ok(())
}
