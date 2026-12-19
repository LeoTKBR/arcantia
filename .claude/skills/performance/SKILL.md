---
name: performance
description: Orçamentos de desempenho do ARCANTIA (game thread do mod ≤ 1 ms por tick, tick do servidor, datagramas < ~1200 bytes, MAX_FRAME_SIZE, OUTBOUND_CAPACITY, área de interesse, 1000+ jogadores) e como medir com arcantia-bot e as métricas do painel. Use ao mexer em laços por tick (world/, sync/, ue_bridge/), em mensagens que vão para muitos jogadores, em listas que crescem com o número de jogadores/entidades/objetos, ou quando algo "trava", "engasga", "desconecta por lentidão" ou precisa escalar.
---

# Desempenho

Medições, metas e resultados: [docs/desempenho.md](../../../docs/desempenho.md) (mantido pelo trabalho de
desempenho; atualize lá o que medir). Aqui ficam os orçamentos que o código já impõe e como não estourá-los.

## Orçamentos

| Onde | Limite | Fonte no código |
|---|---|---|
| Game thread do jogo (mod) | **≤ 1 ms por tick** para o nosso trabalho; um lote por tick (destruir → visual → criar → efeitos → mover), o excedente fica para o próximo | `game/ue_bridge/puppets.rs`, `crates/arcantia-mod/CLAUDE.md` |
| Buscas no GObjects | nunca na game thread; cache (`Engine::find_object`), pré-carga em `UeBridge::warm_caches` fora da game thread (`REQUIRED_FUNCTIONS`), varreduras em thread à parte a cada 2 s | `game/ue_bridge/mod.rs`, `population.rs` |
| Observadores do `ProcessEvent` | só copiam valores, `try_lock`, sem alocação grande | `ue/hooks.rs` |
| HUD | ≤ 700 comandos de desenho por quadro, `try_lock` | `ue/overlay.rs` |
| Bonecos | `puppet_spawns_per_second` (4, no `mod.toml`), `SpawnBudget`, até 1024 entidades | `handoff/config.rs`, `sync/puppets.rs`, `sync/entities.rs` |
| Efeitos de feitiço remotos | rajada 4, 6/s | `game/ue_bridge/mod.rs` (`FX_BURST`, `FX_PER_SECOND`) |
| Tick do servidor | `tick_rate` (padrão 20 ⇒ 50 ms por tick); o painel desenha a linha `1000 / tick_rate` | `config.rs`, `arcantia-host/src/app.rs` (aba Desempenho) |
| Datagrama | **< ~1200 bytes** no pior caso: 16 jogadores (`Snapshot`) ou 32 entidades (`Entities`) por datagrama | `arcantia-protocol/src/codec.rs` (testes), `world/mod.rs` (`PLAYERS_PER_DATAGRAM`, `ENTITIES_PER_DATAGRAM`) |
| Quadro de controle | `MAX_FRAME_SIZE` = 256 KiB; `Welcome` leva no máximo `WELCOME_ROSTER_MAX` = 100 jogadores | `codec.rs`, `world/mod.rs` (teste `welcome_fits_a_control_frame_in_the_worst_case`) |
| Fila de saída por jogador | `OUTBOUND_CAPACITY` = 512 mensagens; cheia ⇒ o cliente é desconectado ("cliente lento"); lotes novos só com `OUTBOUND_HEADROOM` (32) livres | `world/mod.rs` (`World::flush`, `update_visibility`) |
| Lotes | até 32 por mensagem (`ENTITY_BATCH_MAX`, `MAP_OBJECT_BATCH_MAX`); por passada, até 4 lotes de entidades (`SPAWN_BATCHES_PER_PASS`) e 4 de objetos do mapa (`OBJECT_BATCHES_PER_PASS`); 4 passadas/s (`VISIBILITY_HZ`) | `arcantia-protocol/src/messages.rs`, `world_map.rs`; `world/mod.rs`, `world/map/mod.rs` |
| Área de interesse | `view_distance` (20000 cm), `max_visible_players` (64), `max_visible_entities` (64), grade espacial | `world/interest.rs`, `[gameplay]` |
| Mundo | `max_players` 1000 por padrão; nada O(n²) por tick | ADR 0009 |
| Mods do servidor | `time_limit_ms` por evento, 500 pedidos de uma vez e 200/s, eventos por `try_send` | `docs/mods.md` |

## Regras de projeto

- Estado por tick passa pela **área de interesse** (grade de `world/interest.rs`), nunca "para todos".
- Lista que cresce com jogadores/entidades/objetos ⇒ **lotes** + teto + só com folga na fila de saída.
- Mensagem nova grande ⇒ teste de tamanho no pior caso em `codec.rs` (ou no módulo do mundo).
- Nada de IO de banco no ator (`PersistCmd`), nada de `Mutex` em estado de jogo, nada de espera por mod.
- No mod: trabalho caro fora da game thread, com cache e frequência limitada; na game thread, orçamento por tick e
  continuação no próximo tick. Pose igual não se reenvia.
- Clone de mensagens para muitos jogadores: monte uma vez, envie por `send_to_all`.

## Medir

```bash
# Servidor de teste (banco em memória, porta própria; agente em paralelo: -Port <porta do quadro>)
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start -Fresh
# Carga: N jogadores falsos andando em círculo (com feitiço opcional nas criaturas)
cargo run --release -p arcantia-bot -- --address 127.0.0.1:17777 --fingerprint <hex> --count 200 --center 0,0,0 --radius 3000
cargo run --release -p arcantia-bot -- --address 127.0.0.1:17777 --fingerprint <hex> --count 20 --spell <id> --cast-every 2
```

- Painel (`cargo run -p arcantia-host -- --config <server.toml>`), aba **Desempenho**: tick médio/máximo contra o orçamento,
  datagramas e mensagens por segundo, desconexões por fila cheia, entidades vivas (`ServerHandle::metrics`, só local).
- Log do servidor: avisos "fila de saída cheia; desconectando cliente lento".
- No jogo: `mod.log` e o comportamento com bots perto (`--center` = posição do personagem); skill `game-testing`.
- Rode release para medir (`--release`); debug distorce tudo.

## Checklist

- [ ] Nada novo O(jogadores²) por tick; área de interesse e lotes usados.
- [ ] Testes de tamanho para mensagens novas; datagramas < 1200 bytes.
- [ ] Game thread: orçamento respeitado e trabalho caro fora dela.
- [ ] Medição antes/depois registrada em `docs/desempenho.md` quando a mudança for de desempenho.
