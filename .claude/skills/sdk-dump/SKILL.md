---
name: sdk-dump
description: Como achar classes, campos, funções e enums do jogo no dump (sdk/headers-1613387) e expô-los ao Rust (sdk/bindings.toml → cargo sdk-gen → generated.rs). Use antes de usar qualquer nome ou offset do jogo no mod, ao escolher um archetype/effect para conteúdo ou mapa, ao ver "função não encontrada"/"classe não encontrada" no mod.log, ou depois de um patch do jogo.
---

# SDK do jogo: dump → tipagens

Guia completo: [docs/sdk.md](../../../docs/sdk.md); regras locais: [sdk/CLAUDE.md](../../../sdk/CLAUDE.md);
decisão: [ADR 0004](../../../docs/adr/0004-sdk-gerado.md).

## Somente leitura (um hook bloqueia a escrita)

- `sdk/headers-1613387/` (em uso, 2.757 headers), `sdk/headers/` (antigo, 7.380, para consulta) e `sdk/dumps/`
  (GNames/GObjects, ~230 MB, fora do git): **nunca** edite, reformate, renomeie ou apague.
- `crates/arcantia-sdk/src/generated.rs` é **gerado**: nunca à mão. Mude `sdk/bindings.toml` (ou `tools/sdk-gen`) e rode
  `cargo sdk-gen`.
- O que é editável: `sdk/bindings.toml` e `crates/arcantia-sdk/src/ue.rs` (núcleo UE escrito à mão).

## Procurar (prefira o gerador às buscas brutas)

```bash
cargo sdk-inspect Biped_Player                    # classe + herança completa com offsets
cargo sdk-inspect Biped_Player --own --functions  # só a própria classe, com funções
cargo run -p arcantia-sdk-gen -- find "^Phoenix\.Wand"      # tipos por regex (sem diferenciar maiúsculas)
cargo run -p arcantia-sdk-gen -- find "SpellTool" --members --limit 100   # também campos e funções
cargo run -p arcantia-sdk-gen -- find "BP_Troll" --headers sdk/headers    # no dump antigo (mais Blueprints)
```

Busca bruta (quando o gerador não basta): ferramenta Grep com `glob: "*.h"` em `sdk/headers-1613387`. Nos
`sdk/dumps/*.txt` (até 50 MB cada) **sempre** padrão específico + `head_limit`; nunca leia inteiros.

Blueprint só entra no dump se estava carregado na hora. Não achou no novo: procure no antigo e **confirme no jogo**
com o console de desenvolvimento (`find`, `names`, `inst`; skill `game-testing`).

## Endereços e offsets

- Os endereços `@ game+0x...` do dump **não são confiáveis** (o próprio dump avisa). **Nunca chame um endereço do
  dump.** Funções são achadas por nome em runtime: `FunctionRef::full_name` → `Engine::find_function`, chamadas com
  `ProcessEvent` e parâmetros montados por reflexão (`ue::call::CallFrame`, offset de cada `FProperty` por nome).
- Offsets de `generated.rs` valem para o build do dump (conteúdo 1613387). Prefira reflexão em runtime
  (`arcantia_sdk::ue::reflection`) quando der. Layout nativo sem reflexão (ex.: o `TMap` de travas em `locks.rs`) só depois
  de conferido com `mem` no jogo, e com conferência antes de usar.

## Expor um tipo ao Rust

1. Entrada `"Pacote.Nome"` exatamente como no dump (`// Class Pacote.Nome`) em `sdk/bindings.toml`, no grupo certo e
   **com um comentário dizendo para quê**. Mínimo necessário: só o que o código usa.
2. `cargo sdk-gen` (regenera) e `cargo sdk-check` (falha se estiver desatualizado).
3. Commit do `generated.rs` **junto** com o `bindings.toml`.
4. No mod: `arcantia_sdk::<pacote>::<classe>::{FULL_NAME, offsets::*, functions::*}`; função nova também em
   `REQUIRED_FUNCTIONS` (skill `client-mod`). Classes de Blueprint (`BP_*_C`) não entram no `bindings.toml`: são achadas
   pelo nome em runtime e conferidas com `Engine::is_a` contra a classe nativa.

O gerado: structs POD viram `#[repr(C)]` com `assert!` de layout; enums viram newtypes (`EMovementMode(pub u8)`), então
nunca há UB com valor desconhecido; offsets são só os próprios da classe (herdados no módulo da classe pai).

## Patch novo do jogo

1. Dump novo numa pasta **nova** (`sdk/headers-<versão do conteúdo>`): DLL com `dev-console`, jogo no mundo, console
   `dump <pasta>`. Nunca sobrescreva uma pasta existente.
2. Aponte o padrão de `--headers` em `tools/sdk-gen/src/main.rs` para ela; `cargo sdk-gen`; o gerador lista o que falta.
3. Revise o diff de `generated.rs`: offset que mudou = código do mod a reverificar.
4. Assinaturas de `ue/signatures.rs` no executável novo (autoteste `diagnostics = true`) e teste no jogo.

## Checklist

- [ ] Nome conferido no dump (e no jogo, se for Blueprint fora do dump novo).
- [ ] `bindings.toml` com comentário; `cargo sdk-gen`; `cargo sdk-check`; `generated.rs` no mesmo commit.
- [ ] Nenhum endereço do dump no código; nada editado em `sdk/headers*` ou `sdk/dumps`.
