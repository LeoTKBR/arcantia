//! Assinaturas (padrões de bytes) para localizar estruturas globais da engine.
//!
//! ⚠️ **NÃO VERIFICADAS no executável do Hogwarts Legacy.** São padrões comuns em jogos
//! UE 4.23–4.27, usados como ponto de partida. Ao confirmar uma assinatura no binário real
//! (x64dbg, IDA, ou comparando com o `UE4SS.log`), registre a versão do jogo aqui e em
//! `docs/mod-runtime.md`. Se falharem, o usuário pode informar os RVAs em `mod.toml`.

/// Como transformar a posição encontrada no endereço desejado.
#[derive(Debug, Clone, Copy)]
pub struct Signature {
    pub name: &'static str,
    pub pattern: &'static str,
    /// Offset, a partir do início do padrão, da instrução com operando RIP-relativo.
    pub instruction_offset: usize,
    /// Offset do deslocamento `i32` dentro da instrução.
    pub displacement_offset: usize,
    /// Tamanho total da instrução.
    pub instruction_len: usize,
    /// Versão do jogo em que foi verificada (`None` = não verificada).
    pub verified_on: Option<&'static str>,
}

/// `mov rax, [rip+X]` que carrega `GUObjectArray.ObjObjects.Objects`. O alvo resolvido é
/// tratado como `FChunkedFixedUObjectArray` (offset `ObjObjects` já aplicado).
pub const GOBJECTS: &[Signature] = &[Signature {
    name: "GObjects/mov-rax",
    pattern: "48 8B 05 ?? ?? ?? ?? 48 8B 0C C8 48 8D 04 D1",
    instruction_offset: 0,
    displacement_offset: 3,
    instruction_len: 7,
    verified_on: None,
}];

/// `lea rcx, [rip+X]` seguido da inicialização do FNamePool.
pub const GNAMES: &[Signature] = &[Signature {
    name: "FNamePool/lea-rcx",
    pattern: "48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 0F 10",
    instruction_offset: 0,
    displacement_offset: 3,
    instruction_len: 7,
    verified_on: None,
}];
