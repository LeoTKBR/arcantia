# ADR 0009 — Mundo público único com área de interesse e modos PvP

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O objetivo é um servidor público: todos no mesmo mundo, sem salas nem lobby, com até 1000 jogadores
(ou o limite que o dono definir). Mandar o estado de todos para todos a cada tick custaria O(n²) de banda.

## Decisão

- **Um mundo por servidor**, com `max_players` padrão de 1000.
- **Lista de jogadores global** (nome, casa, visual), que muda pouco e chega por eventos. O `Welcome`
  leva até 100 jogadores; o resto segue como `PlayerJoined`, para caber nos limites de quadro e de fila.
- **Área de interesse** nos snapshots: grade espacial (`world/interest.rs`). Cada jogador recebe só quem
  está a até `view_distance`, no máximo `max_visible_players`, com os mais próximos primeiro.
- **Modos de combate** em `[gameplay] pvp_mode`:
  - `no_pvp`: sem dano entre jogadores;
  - `pvp`: duelos livres, sem recompensa;
  - `pvp_enforced`: abater outro jogador dá XP. O cálculo mudou no
    [ADR 0013](0013-chat-e-rates.md): diferença de experiência entre os dois, com limite de níveis
    (as opções antigas `pvp_kill_xp` e `pvp_level_scaling` não têm mais efeito).
- Abates são decididos **pelo servidor** (`World::player_killed`) e gravados em `pvp_kills`.

## Consequências

- A banda por jogador fica limitada pelo `max_visible_players`, não pelo total online.
- Falta a fonte dos abates: o combate (dano/vida no servidor e relato do mod) é a próxima fase.
  O caminho do servidor (regras, XP, registro e mensagem) já está pronto e testado.
