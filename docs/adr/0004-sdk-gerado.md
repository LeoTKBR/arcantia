# ADR 0004 — SDK gerado por lista e funções resolvidas por nome

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O dump tem 21.800 classes/structs e 2.615 enums em headers C++ sem tipos-base (`FString`, `TArray`...) e com
endereços de função declaradamente errados. Converter tudo para Rust geraria centenas de milhares de linhas,
lentas de compilar e cheias de tipos que nunca usaremos.

## Decisão

- `tools/sdk-gen` interpreta o dump inteiro (para `inspect`/`find`), mas **gera só o que está em
  `sdk/bindings.toml`**.
- Classes viram módulos com `SIZE`, `SUPER`, `offsets::*` (incluindo `BitField`) e `functions::*`
  (`FunctionRef` com o nome completo).
- Structs POD viram `#[repr(C)]` com `assert!` de layout em tempo de compilação; enums viram newtypes.
- **Funções são localizadas por nome** no GObjects em runtime e chamadas via `ProcessEvent`. Endereços do dump
  nunca são usados.
- O arquivo gerado é versionado e verificado com `cargo sdk-check`.

## Consequências

- Diffs de `generated.rs` mostram exatamente quais offsets mudaram após um patch do jogo.
- Para usar um tipo novo é preciso adicioná-lo a `bindings.toml` (barreira intencional e documentada).
- Offsets continuam presos à versão do dump; resolução por reflexão em runtime (`arcantia_sdk::ue::reflection`) é a
  evolução natural se patches ficarem frequentes.
