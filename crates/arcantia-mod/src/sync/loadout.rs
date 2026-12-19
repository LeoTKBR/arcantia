//! O que o jogo precisa liberar e equipar para o jogador usar os feitiços do servidor.
//!
//! Um personagem sem a história concluída tem quase tudo travado (feitiços, barra 1–4, viagens).
//! Quem decide o que abrir é o servidor: a lista `Welcome.game_unlocks` (nomes e padrões como
//! `FT_OL_*`, expandidos sobre a lista de travas que o jogo carregou) e, para cada feitiço do
//! catálogo, o nível pedido. Aqui só se monta a lista; quem aplica no jogo é a ponte.

use arcantia_protocol::{SpellInfo, validate};

use super::spells::{SpellBook, game_spell_name};

/// Espaços da barra de feitiços do jogo (teclas 1 a 4).
pub const SLOTS: usize = 4;

/// Não vão para a barra: o jogo os lança por botões próprios ou (Episkey) não os deixa lançar.
const NOT_IN_BAR: [&str; 4] = ["Stupefy", "Protego", "BasicCast", "Episkey"];

/// Limite de travas abertas de uma vez (padrões largos sobre a lista do jogo).
pub const UNLOCKS_MAX: usize = 1_000;

/// Trava que o jogo carregou (lista do `LockManager`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLock {
    pub name: String,
    pub locked: bool,
}

/// Feitiço a pôr na barra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellSlot {
    /// Nome no jogo, sem prefixo (`Confringo`).
    pub spell: String,
    /// 0 a 3.
    pub slot: u8,
}

/// O que aplicar no jogo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loadout {
    /// Travas a abrir (`Spell_Confringo`, `FT_HW_Library`).
    pub unlocks: Vec<String>,
    pub slots: Vec<SpellSlot>,
    /// Mostrar o aviso do jogo de feitiço novo (subiu de nível). Na entrada seriam dezenas.
    pub announce: bool,
}

/// Expande a lista do servidor: nomes exatos entram sempre; um padrão (`FT_OL_*`) abre as travas
/// do jogo que casam com ele e ainda estão fechadas; `!padrão` tira da lista o que casar.
/// `*` sozinho abre as travas não relacionadas a Spell_*; entradas explícitas ainda
/// podem liberar feitiços. Entradas inválidas são ignoradas.
pub fn expand_unlocks(game_unlocks: &[String], game_locks: &[GameLock]) -> Vec<String> {
    let entries: Vec<&str> = game_unlocks
        .iter()
        .map(String::as_str)
        .filter(|u| validate::game_unlock(u))
        .take(validate::GAME_UNLOCKS_MAX)
        .collect();
    let excluded: Vec<&str> = entries.iter().filter_map(|e| e.strip_prefix('!')).collect();
    let keep = |name: &str| !excluded.iter().any(|p| validate::unlock_matches(p, name));
    let mut unlocks: Vec<String> = Vec::new();
    for entry in entries.iter().filter(|e| !e.starts_with('!')) {
        if entry.contains('*') {
            for lock in game_locks.iter().filter(|l| l.locked) {
                if (*entry != "*" || !lock.name.starts_with("Spell_"))
                    && validate::unlock_matches(entry, &lock.name)
                    && !unlocks.contains(&lock.name)
                {
                    unlocks.push(lock.name.clone());
                }
            }
        } else if !unlocks.iter().any(|u| u == entry) {
            unlocks.push((*entry).to_owned());
        }
    }
    unlocks.retain(|u| keep(u));
    unlocks.truncate(UNLOCKS_MAX);
    unlocks
}

/// Monta a lista para o `level` do personagem. `equipped` = quantos espaços o mod já preencheu
/// nesta sessão: eles ficam como o jogador os arrumou, e só os feitiços novos entram nos vagos.
/// `game_locks` = travas que o jogo carregou (vazia se não deu para ler: só os nomes exatos).
pub fn build(
    spells: &SpellBook,
    level: u32,
    game_unlocks: &[String],
    game_locks: &[GameLock],
    equipped: usize,
) -> Loadout {
    let mut available: Vec<&SpellInfo> = spells
        .iter()
        .filter(|s| s.level_required <= level)
        .collect();
    // Ordem estável: um nível novo só acrescenta feitiços no fim.
    available.sort_by_key(|s| s.level_required);
    let names: Vec<&str> = available
        .iter()
        .filter_map(|s| game_spell_name(&s.effect))
        .collect();

    let mut unlocks = expand_unlocks(game_unlocks, game_locks);
    for name in &names {
        let lock = format!("Spell_{name}");
        if !unlocks.contains(&lock) {
            unlocks.push(lock);
        }
    }
    let slots = (0u8..)
        .zip(names.into_iter().filter(|n| !NOT_IN_BAR.contains(n)))
        .take(SLOTS)
        .skip(equipped)
        .map(|(slot, name)| SpellSlot {
            spell: name.to_owned(),
            slot,
        })
        .collect();
    Loadout {
        unlocks,
        slots,
        announce: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::SpellKind;

    fn spell(effect: &str, level_required: u32) -> SpellInfo {
        SpellInfo {
            id: effect.to_lowercase(),
            name: effect.into(),
            kind: SpellKind::Damage,
            school: "fogo".into(),
            effect: effect.into(),
            amount: 1.0,
            range: 1000.0,
            cooldown_ms: 1000,
            level_required,
        }
    }

    fn slots(l: &Loadout) -> Vec<(&str, u8)> {
        l.slots.iter().map(|s| (s.spell.as_str(), s.slot)).collect()
    }

    #[test]
    fn follows_level_and_keeps_equipped_slots() {
        let book = SpellBook::new(vec![
            spell("GlaciusSpellTool", 4),
            spell("ConfringoSpellTool", 1),
            spell("StupefySpellTool", 1),
            spell("IncendioSpellTool", 3),
        ]);
        let base = vec!["Spell_Lumos".to_owned(), "nome inválido!".to_owned()];

        let first = build(&book, 1, &base, &[], 0);
        assert_eq!(
            first.unlocks,
            ["Spell_Lumos", "Spell_Confringo", "Spell_Stupefy"]
        );
        assert_eq!(slots(&first), [("Confringo", 0)]);

        // Subiu de nível: o espaço já preenchido não é mexido.
        let later = build(&book, 4, &base, &[], first.slots.len());
        assert_eq!(slots(&later), [("Incendio", 1), ("Glacius", 2)]);
        assert!(later.unlocks.contains(&"Spell_Glacius".to_owned()));
    }

    #[test]
    fn at_most_four_slots() {
        let names = ["Confringo", "Incendio", "Glacius", "Diffindo", "Depulso"];
        let book = SpellBook::new(names.map(|n| spell(&format!("{n}SpellTool"), 0)).to_vec());
        let all = build(&book, 1, &[], &[], 0);
        assert_eq!(all.slots.len(), SLOTS);
        assert_eq!(all.unlocks.len(), names.len());
        assert!(build(&book, 1, &[], &[], SLOTS).slots.is_empty());
    }

    #[test]
    fn sandbox_wildcard_preserves_spell_progression_and_exclusions() {
        let game = [
            "Menu_Inventory",
            "Gear_Access",
            "Spell_Glacius",
            "Mission_Intro",
        ]
        .map(|name| GameLock {
            name: name.into(),
            locked: true,
        });
        let rules = ["*", "!Mission_*", "Spell_Lumos"].map(str::to_owned);
        assert_eq!(
            expand_unlocks(&rules, &game),
            ["Menu_Inventory", "Gear_Access", "Spell_Lumos"]
        );
    }

    #[test]
    fn patterns_open_only_matching_closed_locks() {
        let lock = |name: &str, locked| GameLock {
            name: name.into(),
            locked,
        };
        let game = [
            lock("FT_OL_HamletHearth_HN_BD", true),
            lock("FT_OL_Pitt-UponFord_HN_AK", false),
            lock("FT_OL_SNC_02_MooncalfDen_HN_AZ", true),
            lock("FT_Floo_TestA", true),
            lock("M_FIG_07_SkipToTomb", true),
        ];
        let server: Vec<String> = ["FT_*", "Spell_Lumos", "!*Test*", "!FT_OL_SNC_*"]
            .map(str::to_owned)
            .into();
        assert_eq!(
            expand_unlocks(&server, &game),
            ["FT_OL_HamletHearth_HN_BD", "Spell_Lumos"],
            "só travas fechadas, sem as excluídas nem as da história"
        );
        // Sem a lista do jogo, os nomes exatos continuam valendo.
        assert_eq!(expand_unlocks(&server, &[]), ["Spell_Lumos"]);
    }
}
