//! Inventário, lojas e saque — regras puras. O servidor é a fonte de verdade do inventário; o
//! mundo aplica estas regras e pede a gravação (`PersistCmd::SaveInventory`).

use std::collections::BTreeMap;

use hlmp_protocol::{Inventory, ItemStack};

use super::rng::Rng;
use crate::content::{GoldRange, ItemDef, LootDef};

/// Máximo de itens diferentes no inventário (cabe com folga num quadro de controle).
pub const MAX_INVENTORY_STACKS: usize = 64;
/// Teto de ouro (evita estouro em somas).
pub const MAX_GOLD: u64 = 1_000_000_000_000;

/// Quantidade de `item` no inventário.
pub fn quantity(inv: &Inventory, item: &str) -> u32 {
    inv.items
        .iter()
        .find(|s| s.item == item)
        .map(|s| s.quantity)
        .unwrap_or(0)
}

/// Quantas unidades de `item` ainda cabem.
pub fn space_for(inv: &Inventory, item: &str, max_stack: u32) -> u32 {
    match inv.items.iter().find(|s| s.item == item) {
        Some(s) => max_stack.saturating_sub(s.quantity),
        None if inv.items.len() < MAX_INVENTORY_STACKS => max_stack,
        None => 0,
    }
}

/// Adiciona até `qty` unidades (limitado por `max_stack` e pelo número de itens diferentes).
/// Retorna quantas entraram.
pub fn add(inv: &mut Inventory, item: &str, qty: u32, max_stack: u32) -> u32 {
    let added = qty.min(space_for(inv, item, max_stack));
    if added == 0 {
        return 0;
    }
    match inv.items.iter_mut().find(|s| s.item == item) {
        Some(s) => s.quantity += added,
        None => inv.items.push(ItemStack {
            item: item.to_owned(),
            quantity: added,
        }),
    }
    added
}

/// Soma ouro, com teto.
pub fn add_gold(inv: &mut Inventory, gold: u64) {
    inv.gold = inv.gold.saturating_add(gold).min(MAX_GOLD);
}

/// Por que uma compra foi recusada (mensagem ao jogador em pt-BR).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PurchaseError {
    #[error("este NPC não está mais aqui")]
    NpcGone,
    #[error("este NPC não vende nada")]
    NotMerchant,
    #[error("chegue mais perto para comprar")]
    TooFar,
    #[error("este item não está à venda aqui")]
    NotSold,
    #[error("estoque insuficiente (restam {available})")]
    OutOfStock { available: u32 },
    #[error("ouro insuficiente (custa {price})")]
    NotEnoughGold { price: u64 },
    #[error("não cabe no inventário")]
    InventoryFull,
    #[error("você está derrotado")]
    Dead,
}

/// Compra `qty` unidades a `price` cada. Confere estoque (`None` = infinito), ouro e espaço;
/// só altera algo se tudo passar. Retorna o preço total.
pub fn buy(
    inv: &mut Inventory,
    item: &ItemDef,
    price: u32,
    stock: &mut Option<u32>,
    qty: u32,
) -> Result<u64, PurchaseError> {
    if let Some(available) = *stock
        && available < qty
    {
        return Err(PurchaseError::OutOfStock { available });
    }
    let total = u64::from(price) * u64::from(qty);
    if inv.gold < total {
        return Err(PurchaseError::NotEnoughGold { price: total });
    }
    if space_for(inv, &item.id, item.max_stack) < qty {
        return Err(PurchaseError::InventoryFull);
    }
    inv.gold -= total;
    add(inv, &item.id, qty, item.max_stack);
    if let Some(available) = stock {
        *available -= qty;
    }
    Ok(total)
}

/// Sorteia o saque de uma criatura: cada entrada com sua chance; ouro entre `min` e `max`.
pub fn roll_loot(loot: &[LootDef], gold: GoldRange, rng: &mut Rng) -> (Vec<ItemStack>, u64) {
    let mut items: Vec<ItemStack> = Vec::new();
    for l in loot {
        if !rng.chance(l.chance) {
            continue;
        }
        let quantity = rng.range_u32(l.min, l.max);
        match items.iter_mut().find(|s| s.item == l.item) {
            Some(s) => s.quantity = s.quantity.saturating_add(quantity),
            None => items.push(ItemStack {
                item: l.item.clone(),
                quantity,
            }),
        }
    }
    let gold = if gold.max == 0 {
        0
    } else {
        u64::from(rng.range_u32(gold.min, gold.max))
    };
    (items, gold)
}

/// Entrega itens ao inventário respeitando os limites. Retorna o que de fato entrou (itens
/// desconhecidos ou sem espaço ficam de fora).
pub fn grant(
    inv: &mut Inventory,
    items: &[ItemStack],
    defs: &BTreeMap<String, ItemDef>,
) -> Vec<ItemStack> {
    let mut received = Vec::new();
    for stack in items {
        let Some(def) = defs.get(&stack.item) else {
            continue;
        };
        let added = add(inv, &def.id, stack.quantity, def.max_stack);
        if added > 0 {
            received.push(ItemStack {
                item: def.id.clone(),
                quantity: added,
            });
        }
    }
    received
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, max_stack: u32) -> ItemDef {
        ItemDef {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            max_stack,
            value: 0,
        }
    }

    #[test]
    fn stacks_are_limited() {
        let mut inv = Inventory::default();
        assert_eq!(add(&mut inv, "pocao", 7, 10), 7);
        assert_eq!(add(&mut inv, "pocao", 7, 10), 3);
        assert_eq!(quantity(&inv, "pocao"), 10);
        assert_eq!(add(&mut inv, "pocao", 1, 10), 0);
        for i in 1..MAX_INVENTORY_STACKS {
            assert_eq!(add(&mut inv, &format!("item_{i}"), 1, 5), 1);
        }
        assert_eq!(
            space_for(&inv, "novo", 5),
            0,
            "sem espaço para item diferente"
        );
        assert_eq!(space_for(&inv, "item_1", 5), 4);
        add_gold(&mut inv, u64::MAX);
        assert_eq!(inv.gold, MAX_GOLD);
    }

    #[test]
    fn purchase_checks_everything_before_changing() {
        let pocao = item("pocao", 5);
        let mut inv = Inventory {
            gold: 100,
            items: vec![],
        };
        let mut stock = Some(3);
        assert_eq!(buy(&mut inv, &pocao, 20, &mut stock, 2), Ok(40));
        assert_eq!((inv.gold, quantity(&inv, "pocao"), stock), (60, 2, Some(1)));
        assert_eq!(
            buy(&mut inv, &pocao, 20, &mut stock, 2),
            Err(PurchaseError::OutOfStock { available: 1 })
        );
        let mut infinite = None;
        assert_eq!(
            buy(&mut inv, &pocao, 50, &mut infinite, 2),
            Err(PurchaseError::NotEnoughGold { price: 100 })
        );
        assert_eq!(
            buy(&mut inv, &pocao, 1, &mut infinite, 4),
            Err(PurchaseError::InventoryFull)
        );
        assert_eq!((inv.gold, quantity(&inv, "pocao")), (60, 2), "nada mudou");
        assert_eq!(buy(&mut inv, &pocao, 0, &mut infinite, 3), Ok(0));
        assert_eq!(infinite, None);
    }

    #[test]
    fn loot_rolls() {
        let loot = vec![
            LootDef {
                item: "osso".into(),
                chance: 1.0,
                min: 1,
                max: 3,
            },
            LootDef {
                item: "nunca".into(),
                chance: 0.0,
                min: 1,
                max: 1,
            },
        ];
        let mut rng = Rng::new(5);
        for _ in 0..100 {
            let (items, gold) = roll_loot(&loot, GoldRange { min: 2, max: 4 }, &mut rng);
            assert_eq!(items.len(), 1);
            assert!((1..=3).contains(&items[0].quantity));
            assert!((2..=4).contains(&gold));
        }
        let (_, gold) = roll_loot(&[], GoldRange::default(), &mut rng);
        assert_eq!(gold, 0);
    }

    #[test]
    fn grant_respects_definitions_and_limits() {
        let defs: BTreeMap<String, ItemDef> = [item("osso", 2)]
            .into_iter()
            .map(|d| (d.id.clone(), d))
            .collect();
        let mut inv = Inventory::default();
        let got = grant(
            &mut inv,
            &[
                ItemStack {
                    item: "osso".into(),
                    quantity: 5,
                },
                ItemStack {
                    item: "desconhecido".into(),
                    quantity: 1,
                },
            ],
            &defs,
        );
        assert_eq!(
            got,
            vec![ItemStack {
                item: "osso".into(),
                quantity: 2
            }]
        );
        assert_eq!(inv.items.len(), 1);
    }
}
