//! Baús do mapa: quem já saqueou e quando enchem de novo. Puro e testado.
//!
//! - `shared = false`: cada **conta** saqueia uma vez; o baú enche de novo para ela depois de
//!   `respawn_secs`. Os outros jogadores continuam vendo o baú fechado.
//! - `shared = true`: o primeiro leva tudo e o baú fica aberto para todos até renascer.
//! - `respawn_secs = 0`: não renasce (um saque por conta, ou um só no compartilhado).
//! - O saque é sorteado pelo servidor ([`roll`]), com o `[rates] loot`, como o das criaturas.
//! - **Fica em memória**: reiniciar o servidor enche todos os baús de novo (ver `docs/map.md`).

use std::collections::HashMap;

use arcantia_protocol::ItemStack;

use crate::db::AccountId;
use crate::map::ChestDef;
use crate::world::economy;
use crate::world::rng::Rng;

/// Estado de um baú no mundo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chest {
    /// Compartilhado: quando foi saqueado.
    pub looted_at: Option<f64>,
    /// Por conta: quando cada uma saqueou.
    pub looted_by: HashMap<AccountId, f64>,
}

/// Por que o baú não abriu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChestDenied {
    Level(u32),
    /// Já saqueado; enche de novo em tantos segundos (`None` = nunca).
    Empty(Option<f64>),
}

impl ChestDenied {
    pub fn notice(self) -> String {
        match self {
            Self::Level(n) => format!("Este baú exige o nível {n}."),
            Self::Empty(Some(secs)) => {
                let mins = (secs / 60.0).ceil().max(1.0) as u64;
                format!("Este baú está vazio. Volte em {mins} min.")
            }
            Self::Empty(None) => "Este baú está vazio.".into(),
        }
    }
}

fn refills_at(def: &ChestDef, looted: f64) -> Option<f64> {
    (def.respawn_secs > 0).then(|| looted + f64::from(def.respawn_secs))
}

impl Chest {
    /// Quando foi saqueado para esta conta (o próprio saque ou o compartilhado).
    fn looted(&self, def: &ChestDef, account: AccountId) -> Option<f64> {
        if def.shared {
            self.looted_at
        } else {
            self.looted_by.get(&account).copied()
        }
    }

    /// Aparece aberto (vazio) para esta conta.
    pub fn opened_for(&self, def: &ChestDef, account: AccountId) -> bool {
        self.looted(def, account).is_some()
    }

    /// Abre para esta conta, se puder. Quem chama sorteia e entrega o saque.
    pub fn open(
        &mut self,
        def: &ChestDef,
        account: AccountId,
        level: u32,
        now: f64,
    ) -> Result<(), ChestDenied> {
        if let Some(looted) = self.looted(def, account) {
            let left = refills_at(def, looted).map(|t| (t - now).max(0.0));
            return Err(ChestDenied::Empty(left));
        }
        if level < def.level_required {
            return Err(ChestDenied::Level(def.level_required));
        }
        if def.shared {
            self.looted_at = Some(now);
        } else {
            self.looted_by.insert(account, now);
        }
        Ok(())
    }

    /// Enche de novo o que venceu. Retorna as contas para quem o baú voltou a ficar fechado
    /// (`None` = para todos, no compartilhado).
    pub fn refill(&mut self, def: &ChestDef, now: f64) -> Refilled {
        let due = |looted: f64| refills_at(def, looted).is_some_and(|t| now >= t);
        if self.looted_at.is_some_and(due) {
            self.looted_at = None;
            return Refilled::Everyone;
        }
        let mut accounts = Vec::new();
        self.looted_by.retain(|&account, &mut looted| {
            let keep = !due(looted);
            if !keep {
                accounts.push(account);
            }
            keep
        });
        if accounts.is_empty() {
            Refilled::Nobody
        } else {
            accounts.sort_unstable();
            Refilled::Accounts(accounts)
        }
    }

    /// Ainda tem algo para encher (vale olhar no próximo passo).
    pub fn pending(&self) -> bool {
        self.looted_at.is_some() || !self.looted_by.is_empty()
    }
}

/// Resultado de [`Chest::refill`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refilled {
    Nobody,
    Everyone,
    Accounts(Vec<AccountId>),
}

/// Sorteia o saque do baú (mesmas regras do saque das criaturas).
pub fn roll(def: &ChestDef, loot_rate: f64, rng: &mut Rng) -> (Vec<ItemStack>, u64) {
    economy::roll_loot(&def.loot, def.gold, loot_rate, rng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{GoldRange, LootDef};

    fn def(shared: bool, respawn_secs: u32) -> ChestDef {
        ChestDef {
            loot: vec![
                LootDef {
                    item: "pocao".into(),
                    chance: 1.0,
                    min: 2,
                    max: 2,
                },
                LootDef {
                    item: "raro".into(),
                    chance: 0.5,
                    min: 1,
                    max: 1,
                },
            ],
            gold: GoldRange { min: 5, max: 9 },
            respawn_secs,
            shared,
            level_required: 0,
        }
    }

    #[test]
    fn each_account_once_until_refill() {
        let d = def(false, 60);
        let mut chest = Chest::default();
        assert!(chest.open(&d, 1, 1, 0.0).is_ok());
        assert!(chest.opened_for(&d, 1) && !chest.opened_for(&d, 2));
        assert_eq!(
            chest.open(&d, 1, 1, 30.0),
            Err(ChestDenied::Empty(Some(30.0)))
        );
        assert!(
            chest.open(&d, 2, 1, 30.0).is_ok(),
            "outra conta ainda saqueia"
        );
        assert_eq!(chest.refill(&d, 59.0), Refilled::Nobody);
        assert_eq!(chest.refill(&d, 60.0), Refilled::Accounts(vec![1]));
        assert!(chest.open(&d, 1, 1, 61.0).is_ok());
        assert!(chest.pending());
    }

    #[test]
    fn shared_chest_is_one_loot_for_everyone() {
        let d = def(true, 0);
        let mut chest = Chest::default();
        assert!(chest.open(&d, 1, 1, 0.0).is_ok());
        assert!(chest.opened_for(&d, 2));
        assert_eq!(chest.open(&d, 2, 1, 5.0), Err(ChestDenied::Empty(None)));
        assert_eq!(chest.refill(&d, 1e9), Refilled::Nobody, "0 = não renasce");

        let d = def(true, 10);
        let mut chest = Chest::default();
        chest.open(&d, 1, 1, 0.0).unwrap();
        assert_eq!(chest.refill(&d, 10.0), Refilled::Everyone);
        assert!(!chest.pending());

        let leveled = ChestDef {
            level_required: 4,
            ..def(false, 10)
        };
        assert_eq!(
            Chest::default().open(&leveled, 1, 3, 0.0),
            Err(ChestDenied::Level(4))
        );
        assert_eq!(
            ChestDenied::Empty(Some(61.0)).notice(),
            "Este baú está vazio. Volte em 2 min."
        );
    }

    #[test]
    fn loot_roll_is_reproducible_with_a_seed() {
        let d = def(false, 60);
        let first = roll(&d, 1.0, &mut Rng::new(42));
        assert_eq!(first, roll(&d, 1.0, &mut Rng::new(42)));
        let (items, gold) = first;
        assert_eq!(items[0].item, "pocao");
        assert_eq!(items[0].quantity, 2, "chance 1: sempre");
        assert!((5..=9).contains(&gold));
        assert_eq!(
            roll(&d, 0.0, &mut Rng::new(42)),
            (Vec::new(), 0),
            "rate 0: nada"
        );
    }
}
