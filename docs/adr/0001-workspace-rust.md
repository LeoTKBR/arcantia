# ADR 0001 — Workspace Rust e fronteiras entre crates

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O projeto tem três executáveis com requisitos diferentes: um servidor que deve rodar em Linux, uma DLL dentro
de um processo de jogo Windows (`unsafe`, sem console) e uma GUI. Eles compartilham protocolo e transporte.

## Decisão

Um único workspace Cargo com crates pequenos e de responsabilidade única:
`arcantia-protocol` (puro) ← `arcantia-net` ← {`arcantia-server`, `arcantia-mod`, `arcantia-launcher`, `arcantia-bot`};
`arcantia-sdk` (layouts do jogo) ← `arcantia-mod`. O servidor não conhece o jogo. Dependências e lints
centralizados no `Cargo.toml` raiz. `default-members` exclui mod/launcher para builds rápidos e para o servidor
compilar em qualquer SO.

## Consequências

- Mudanças de protocolo quebram a compilação de todos os lados ao mesmo tempo (bom: sem divergência).
- A lógica testável do mod fica fora de `ue/` e é coberta por testes em qualquer plataforma.
- Novos binários entram como novos crates, não como features de crates existentes.
