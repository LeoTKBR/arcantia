//! Tipagens do Hogwarts Legacy para Rust.
//!
//! Este crate **não faz IO nem acessa memória**: ele só descreve layouts e nomes.
//! Quem lê/escreve a memória do jogo é o `arcantia-mod`.
//!
//! - [`ue`]: layouts centrais do Unreal Engine 4.27 (FName, TArray, FString, UObject...),
//!   escritos à mão porque o dump não os inclui;
//! - [`generated`]: módulos por pacote (`engine`, `phoenix`, `coreuobject`...) com
//!   `SIZE`, `offsets::*`, `functions::*`, structs `repr(C)` e enums. **Gerado** por
//!   `cargo sdk-gen` a partir de `sdk/bindings.toml` — não edite à mão;
//! - [`types`]: atalhos para os tipos gerados (`types::FVector`, ...).
//!
//! # Regra de ouro
//! Offsets vêm do dump de **uma versão específica do jogo**. Funções são sempre
//! localizadas **por nome** em runtime (via `FunctionRef::full_name`), nunca por endereço:
//! os endereços `@ game+0x...` do dump não são confiáveis.

pub mod generated;
pub mod ue;

pub use generated::*;

/// Posição de um bitfield (`char bFoo : 1`) dentro de um objeto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BitField {
    /// Offset do byte que contém o bit.
    pub offset: usize,
    /// Primeiro bit (0 = menos significativo).
    pub bit: u8,
    /// Quantidade de bits.
    pub width: u8,
}

impl BitField {
    /// Máscara do campo dentro do byte.
    pub const fn mask(self) -> u8 {
        (((1u16 << self.width) - 1) << self.bit) as u8
    }

    /// Lê o valor do campo a partir do byte em `offset`.
    pub const fn get(self, byte: u8) -> u8 {
        (byte & self.mask()) >> self.bit
    }

    /// Retorna `byte` com o campo substituído por `value`.
    pub const fn set(self, byte: u8, value: u8) -> u8 {
        (byte & !self.mask()) | ((value << self.bit) & self.mask())
    }
}

/// Referência a uma função refletida (`UFunction`) do jogo.
///
/// Em runtime, o `UFunction*` é localizado pelo nome no GObjects e invocado com
/// `UObject::ProcessEvent`. Os parâmetros seguem a assinatura em `signature`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FunctionRef {
    /// Como aparece no dump: `Function Engine.Actor.K2_GetActorLocation`.
    pub full_name: &'static str,
    /// Classe dona: `Engine.Actor`.
    pub owner: &'static str,
    /// Nome curto: `K2_GetActorLocation`.
    pub name: &'static str,
    /// Assinatura C++ do dump (para montar a struct de parâmetros).
    pub signature: &'static str,
    /// Flags UE (`Native|Public|BlueprintCallable|...`).
    pub flags: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitfield_ops() {
        let f = BitField {
            offset: 0,
            bit: 2,
            width: 3,
        };
        assert_eq!(f.mask(), 0b0001_1100);
        assert_eq!(f.get(0b0001_0100), 0b101);
        assert_eq!(f.set(0xff, 0), 0b1110_0011);
    }
}
