//! Lista de travas que o jogo carregou (`ULockManager`), para expandir os padrões do servidor
//! (`FT_OL_*`) sem uma lista fixa de nomes no código.
//!
//! O `ULockManager` não expõe as travas por reflexão: elas ficam num `TMap<FName, ELockStates>`
//! nativo logo depois da parte refletida (`UPhxDbRegistryTypeManager`, 0xa8 bytes). Layout
//! conferido no jogo (build 1613387) com o comando `mem` do console de desenvolvimento: 448
//! travas, cada elemento com 0x14 bytes (`FName` + estado + ligações do hash). Como o layout pode
//! mudar numa atualização do jogo, tudo é lido com leituras conferidas e o resultado só vale se
//! quase todos os elementos parecerem travas de verdade; senão a lista fica vazia (o servidor
//! continua valendo pelos nomes exatos).

use arcantia_sdk::phoenix;
use arcantia_sdk::ue::FName;

use crate::sync::loadout::GameLock;
use crate::ue::Engine;
use crate::ue::memory::read_checked;

/// Início do `TMap` dentro do `ULockManager` (fim da parte refletida).
const LOCKS_MAP: usize = 0xa8;
/// `TSparseArray`: dados, `Num`, `Max`; depois o `TBitArray` de alocação.
const DATA: usize = 0x0;
const NUM: usize = 0x8;
const MAX: usize = 0xc;
const BITS_INLINE: usize = 0x10;
const BITS_SECONDARY: usize = 0x20;
const BITS_NUM: usize = 0x28;
/// Elemento: `TPair<FName, ELockStates>` (0xc) + `HashNextId` + `HashIndex`.
const ELEMENT_SIZE: usize = 0x14;
const STATE: usize = 0x8;
/// `ELockStates`: `Unlocked = 0`, `Locked = 1`, `LastLockState = 2`.
const UNLOCKED: u8 = 0;
const LAST_STATE: u8 = 2;
/// Proteção contra lixo: o jogo tem centenas de travas, não dezenas de milhares.
const MAX_LOCKS: i32 = 20_000;

/// Travas do jogo, ou `None` se o gerenciador ainda não existe ou o layout não confere.
pub(super) fn read_locks(engine: &Engine) -> Option<Vec<GameLock>> {
    let manager = engine.first_instance(phoenix::lock_manager::FULL_NAME)?;
    let map = manager + LOCKS_MAP;
    let data: usize = read_checked(map + DATA)?;
    let num: i32 = read_checked(map + NUM)?;
    let max: i32 = read_checked(map + MAX)?;
    let bits_num: i32 = read_checked(map + BITS_NUM)?;
    if data == 0 || num <= 0 || num > max || max > MAX_LOCKS || bits_num < num {
        return None;
    }
    let secondary: usize = read_checked(map + BITS_SECONDARY)?;
    let bits = if secondary != 0 {
        secondary
    } else {
        map + BITS_INLINE
    };
    let num = num as usize;
    let mut locks = Vec::with_capacity(num);
    let mut allocated = 0usize;
    for i in 0..num {
        let word: u32 = read_checked(bits + (i / 32) * 4)?;
        if word & (1 << (i % 32)) == 0 {
            continue; // posição livre do TSparseArray
        }
        allocated += 1;
        let element = data + i * ELEMENT_SIZE;
        let Some(name) = read_checked::<FName>(element) else {
            continue;
        };
        let Some(state) = read_checked::<u8>(element + STATE).filter(|s| *s <= LAST_STATE) else {
            continue;
        };
        let Some(name) = engine
            .names
            .resolve_checked(name)
            .filter(|n| !n.is_empty() && n != "None")
        else {
            continue;
        };
        locks.push(GameLock {
            name,
            locked: state != UNLOCKED,
        });
    }
    // Layout diferente do esperado: nomes e estados viram lixo e quase nada passa.
    (allocated > 0 && locks.len() * 10 >= allocated * 9).then_some(locks)
}
