//! Regras de validação do conteúdo. Todas as violações são coletadas (não para na primeira).

use std::collections::BTreeSet;

use super::model::{AbilityDef, CreatureDef, ItemDef, NpcDef, SpawnDef, SpellDef};

/// Limite de coordenada (cm). O mapa do jogo cabe com folga em ±10 km.
pub const WORLD_LIMIT: f32 = 1_000_000.0;
pub const MAX_LEVEL: u32 = 100;
pub const MAX_SPAWN_COUNT: u32 = 50;
pub const MAX_TEXT: usize = 500;
/// Máximo de feitiços (todos vão no `Welcome`).
pub const MAX_SPELLS: usize = 64;
/// Máximo de itens no catálogo (vai inteiro no `Welcome`).
pub const MAX_ITEMS: usize = 256;
pub const MAX_STACK: u32 = 9999;
/// Tamanho máximo do nome do feitiço no jogo (`effect`).
pub const MAX_EFFECT: usize = 128;
/// Nível máximo exigido por um feitiço.
pub const MAX_SPELL_LEVEL: u32 = 1000;
/// Recarga máxima de um feitiço (s).
pub const MAX_COOLDOWN_SECS: f32 = 3600.0;

/// `a-z`, `0-9`, `_`, 1..=64 caracteres.
pub fn is_valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn finite_pos(v: f32) -> bool {
    v.is_finite() && v > 0.0
}

pub(crate) fn creature(c: &CreatureDef, errors: &mut Vec<String>) {
    let mut err = |msg: String| errors.push(format!("criatura \"{}\": {msg}", c.id));
    if !is_valid_id(&c.id) {
        err("id inválido (use a-z, 0-9 e _, até 64 caracteres)".into());
    }
    if c.name.trim().is_empty() || c.name.len() > 64 {
        err("name deve ter de 1 a 64 caracteres".into());
    }
    if c.archetype.trim().is_empty() {
        err("archetype é obrigatório".into());
    }
    if !(1..=MAX_LEVEL).contains(&c.level) {
        err(format!("level deve estar entre 1 e {MAX_LEVEL}"));
    }
    if !finite_pos(c.health) {
        err("health deve ser > 0".into());
    }
    if !(c.scale.is_finite() && (0.1..=10.0).contains(&c.scale)) {
        err("scale deve estar entre 0.1 e 10".into());
    }
    for (name, v) in [
        ("speed", c.speed),
        ("aggro_radius", c.aggro_radius),
        ("leash_radius", c.leash_radius),
    ] {
        if !(v.is_finite() && (0.0..=WORLD_LIMIT).contains(&v)) {
            err(format!("{name} fora do intervalo"));
        }
    }
    if c.leash_radius < c.aggro_radius {
        err("leash_radius deve ser >= aggro_radius".into());
    }
    let d = c.damage;
    if !(d.min.is_finite() && d.max.is_finite() && d.min >= 0.0 && d.max >= d.min) {
        err("damage precisa de 0 <= min <= max".into());
    }
    for (school, r) in &c.resistances {
        if !(r.is_finite() && (0.0..=1.0).contains(r)) {
            err(format!("resistances.{school} deve estar entre 0 e 1"));
        }
    }
    let mut ability_ids = BTreeSet::new();
    for a in &c.abilities {
        ability(a, &mut err);
        if !ability_ids.insert(a.id.as_str()) {
            err(format!("habilidade \"{}\" repetida", a.id));
        }
    }
    for l in &c.loot {
        if !is_valid_id(&l.item) {
            err(format!("loot.item \"{}\" inválido", l.item));
        }
        if !(l.chance.is_finite() && (0.0..=1.0).contains(&l.chance)) {
            err(format!(
                "loot \"{}\": chance deve estar entre 0 e 1",
                l.item
            ));
        }
        if l.min > l.max || l.max == 0 {
            err(format!(
                "loot \"{}\": precisa de 0 <= min <= max e max >= 1",
                l.item
            ));
        }
    }
    if c.gold.min > c.gold.max {
        err("gold precisa de min <= max".into());
    }
}

fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 64
}

pub(crate) fn item(i: &ItemDef, errors: &mut Vec<String>) {
    let mut err = |msg: String| errors.push(format!("item \"{}\": {msg}", i.id));
    if !is_valid_id(&i.id) {
        err("id inválido (use a-z, 0-9 e _, até 64 caracteres)".into());
    }
    if !name_ok(&i.name) {
        err("name deve ter de 1 a 64 caracteres".into());
    }
    if i.description.len() > MAX_TEXT {
        err(format!("description deve ter até {MAX_TEXT} caracteres"));
    }
    if !(1..=MAX_STACK).contains(&i.max_stack) {
        err(format!("max_stack deve estar entre 1 e {MAX_STACK}"));
    }
}

pub(crate) fn spell(s: &SpellDef, errors: &mut Vec<String>) {
    let mut err = |msg: String| errors.push(format!("feitiço \"{}\": {msg}", s.id));
    if !is_valid_id(&s.id) {
        err("id inválido (use a-z, 0-9 e _, até 64 caracteres)".into());
    }
    if !name_ok(&s.name) {
        err("name deve ter de 1 a 64 caracteres".into());
    }
    if s.school.trim().is_empty() || s.school.len() > 64 {
        err("school deve ter de 1 a 64 caracteres".into());
    }
    if s.effect.trim().is_empty()
        || s.effect.len() > MAX_EFFECT
        || s.effect.chars().any(char::is_control)
    {
        err(format!(
            "effect (nome do feitiço no jogo) é obrigatório, até {MAX_EFFECT} caracteres"
        ));
    }
    if !(s.amount.is_finite() && s.amount >= 0.0 && s.amount <= 1_000_000.0) {
        err("amount deve estar entre 0 e 1000000".into());
    }
    if !finite_pos(s.range) || s.range > WORLD_LIMIT {
        err("range deve ser > 0".into());
    }
    if !(s.cooldown_secs.is_finite() && (0.0..=MAX_COOLDOWN_SECS).contains(&s.cooldown_secs)) {
        err(format!(
            "cooldown_secs deve estar entre 0 e {MAX_COOLDOWN_SECS}"
        ));
    }
    if !(1..=MAX_SPELL_LEVEL).contains(&s.level_required) {
        err(format!(
            "level_required deve estar entre 1 e {MAX_SPELL_LEVEL}"
        ));
    }
}

/// Ids de itens citados em saques e lojas que não têm `[[item]]` (ids inválidos já são erros de
/// `creature`/`npc`).
pub(crate) fn item_refs<'a>(
    creatures: &[&'a CreatureDef],
    npcs: &[&'a NpcDef],
    items: &BTreeSet<&str>,
) -> Vec<&'a str> {
    let loot = creatures
        .iter()
        .flat_map(|c| c.loot.iter().map(|l| l.item.as_str()));
    let shop = npcs
        .iter()
        .flat_map(|n| n.shop.iter().map(|i| i.item.as_str()));
    loot.chain(shop)
        .filter(|id| is_valid_id(id) && !items.contains(id))
        .collect()
}

fn ability(a: &AbilityDef, err: &mut impl FnMut(String)) {
    if !is_valid_id(&a.id) {
        err(format!("habilidade \"{}\": id inválido", a.id));
    }
    if !(a.damage.is_finite() && a.damage >= 0.0) {
        err(format!("habilidade \"{}\": damage deve ser >= 0", a.id));
    }
    if !finite_pos(a.range) || a.range > WORLD_LIMIT {
        err(format!("habilidade \"{}\": range deve ser > 0", a.id));
    }
    if !(a.cooldown_secs.is_finite() && a.cooldown_secs >= 0.0) {
        err(format!(
            "habilidade \"{}\": cooldown_secs deve ser >= 0",
            a.id
        ));
    }
}

pub(crate) fn npc(n: &NpcDef, errors: &mut Vec<String>) {
    let mut err = |msg: String| errors.push(format!("NPC \"{}\": {msg}", n.id));
    if !is_valid_id(&n.id) {
        err("id inválido (use a-z, 0-9 e _, até 64 caracteres)".into());
    }
    if n.name.trim().is_empty() || n.name.len() > 64 {
        err("name deve ter de 1 a 64 caracteres".into());
    }
    if n.archetype.trim().is_empty() {
        err("archetype é obrigatório".into());
    }
    if n.dialogue
        .iter()
        .any(|l| l.trim().is_empty() || l.len() > MAX_TEXT)
    {
        err(format!("cada fala deve ter de 1 a {MAX_TEXT} caracteres"));
    }
    for item in &n.shop {
        if !is_valid_id(&item.item) {
            err(format!("shop.item \"{}\" inválido", item.item));
        }
    }
    if !n.shop.is_empty() && n.role != super::model::NpcRole::Merchant {
        err("shop só vale para role = \"merchant\"".into());
    }
}

pub(crate) fn spawn(s: &SpawnDef, entities: &BTreeSet<&str>, errors: &mut Vec<String>) {
    let mut err = |msg: String| errors.push(format!("spawn \"{}\": {msg}", s.id));
    if !is_valid_id(&s.id) {
        err("id inválido".into());
    }
    if !entities.contains(s.entity.as_str()) {
        err(format!(
            "entity \"{}\" não é uma criatura nem um NPC definido",
            s.entity
        ));
    }
    if s.position
        .iter()
        .any(|v| !v.is_finite() || v.abs() > WORLD_LIMIT)
    {
        err("position fora do mundo".into());
    }
    if !s.yaw.is_finite() {
        err("yaw inválido".into());
    }
    if !(1..=MAX_SPAWN_COUNT).contains(&s.count) {
        err(format!("count deve estar entre 1 e {MAX_SPAWN_COUNT}"));
    }
    if !(s.radius.is_finite() && (0.0..=WORLD_LIMIT).contains(&s.radius)) {
        err("radius fora do intervalo".into());
    }
}
