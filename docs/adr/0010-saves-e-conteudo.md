# ADR 0010 — Saves e conteúdo configuráveis em TOML

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O dono precisa controlar quando o progresso é salvo e criar monstros, NPCs e pontos de surgimento sem
recompilar nada.

## Decisão

- **Saves** (`[persistence]` no `server.toml`): ao entrar (primeira posição válida), ao sair, no
  autosave (`autosave_interval_secs`, padrão 3600 = 1 hora), ao desligar e manual (painel). Cada save
  grava o motivo e entra no `save_log`, podado após `history_retention_days`.
- **Conteúdo** em `content/**/*.toml` (`[[creature]]`, `[[npc]]`, `[[spawn]]`), com
  `deny_unknown_fields` e validação completa ao iniciar. O servidor não sobe com conteúdo inválido, e a
  mensagem diz o arquivo e o campo.
- TOML porque já é o formato do `server.toml`, aceita comentários e é editado à mão. O painel usa
  `toml_edit` para salvar sem perder os comentários.

## Consequências

- Referência de campos: `config/content/README.md`. O `build.bat` não sobrescreve `content/` nem
  `server.toml` do dono; os modelos novos vão para `builds/server/modelos/`.
- `archetype` precisa ser uma classe existente no jogo: confirmar no dump (`sdk-gen find`).
- Spawn, IA e combate das criaturas no jogo são a próxima fase; o formato já é o definitivo.
