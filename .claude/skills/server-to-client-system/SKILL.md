---
name: server-to-client-system
description: Receita ponta a ponta para criar um sistema no SERVIDOR que influencia ou modifica o CLIENTE (o jogo). Use quando o pedido for "o servidor manda o jogo fazer X", "o dono configura Y e os jogadores veem", "teleportar/abrir porta/mostrar algo no jogo", "mod do servidor que muda algo no cliente", ou qualquer recurso que atravesse protocolo → mundo → sessão → mod → jogo. Exemplo completo: o mapa do servidor (protocolo v6).
---

# Sistema do servidor que muda o cliente

Princípio: **o servidor é a fonte de verdade e a autoridade**; o cliente só executa e relata. Toda camada abaixo
existe; pular uma quebra os testes, o desempenho ou a segurança. O mapa do servidor (v6, commit 74e89fb) é o
exemplo vivo de cada passo: `crates/arcantia-protocol/src/world_map.rs`, `crates/arcantia-server/src/map/`,
`crates/arcantia-server/src/world/map` (mundo), editor em `crates/arcantia-host/src/map_editor/` e, no mod, `sync/map.rs` +
`game/ue_bridge/map.rs` (lado do mod ainda sem validação no jogo). Guia do mapa: [docs/map.md](../../../docs/map.md) e skill `map-system`.

## 0. Desenhe antes de codar

Responda por escrito (na conversa ou num ADR em `docs/adr/` se for decisão de arquitetura):

- O que o **dono** configura (TOML? painel? mod JS?) e o que o **jogador** vê.
- O que é **estado** (vive no mundo) e o que é **evento** (acontece uma vez).
- Quem recebe: todos (chat, lista de jogadores), só quem está perto (área de interesse), só um jogador.
- O que o cliente pode **pedir** e como o servidor confere (distância da posição que **ele** conhece, nível,
  recarga, permissões).
- Volume com 1000 jogadores: cabe num quadro? Precisa de lotes? Vai por datagrama?

## 1. Protocolo (`crates/arcantia-protocol`, skill `protocol-change`)

- Tipos próprios (nada de `arcantia-sdk`): ex. `MapObjectInfo`, `NativeRule`, `WaypointInfo` em `world_map.rs`.
- Variantes novas **no fim** de `ServerMessage`/`ClientMessage` (`messages.rs`), com comentário `// --- vN ---`.
- Mudança incompatível ⇒ `PROTOCOL_VERSION` + `docs/protocol.md` (tabela e histórico) + teste de roundtrip e de
  tamanho em `codec.rs` (v6: `map_messages_roundtrip_and_fit`).
- Limites como constantes públicas (v6: `MAP_OBJECT_BATCH_MAX = 32`, `NATIVE_RULES_MAX`, `MAP_EXPORT_CHUNK_MAX`).
- Validação compartilhada em `validate.rs` para tudo que o cliente manda (v6: `class_name`, `class_pattern`,
  `map_text`, `native_object`).

**Canal certo:**

| Natureza | Canal | Exemplo |
|---|---|---|
| Evento que não pode se perder (entrar/sair, chat, feitiço, porta abriu, teleporte) | controle: `ServerMessage`/`ClientMessage` | `MapObjectChanged`, `Teleported` |
| Lista que entra/sai da área de interesse | controle, **em lotes** de até 32 | `EntitiesSpawned`, `MapObjectsSpawned` |
| Estado contínuo (posição a cada tick) | datagrama `ServerDatagram`, < ~1200 bytes | `Snapshot`, `Entities` |

## 2. Configuração do dono (`crates/arcantia-server`)

- Opção no `server.toml` ⇒ campo em `src/config.rs` com validação ao iniciar, comentário pt-BR em
  `config/server.example.toml` e controle no painel (`crates/arcantia-host/src/settings.rs`, com teste de roundtrip).
- Conteúdo grande (listas, posições) ⇒ arquivos TOML próprios com `deny_unknown_fields` e validação que diz arquivo,
  entrada e campo (padrões: `src/content/`, `src/map/`). O servidor não sobe com erro.
- Os pacotes nunca sobrescrevem a pasta do dono (skill `release-build`).

## 3. Mundo = ator (`src/world/`)

- Estado novo vive **dentro** do `World` (v6: `map: map::MapWorld`), num submódulo próprio. Sem `Mutex`.
- Tudo de fora entra por **`WorldCmd`** (v6: `MapApply`, `MapGet`, `LiveView`, `TeleportPlayer`, `MapExport`,
  `InteractObject`, `TravelTo`). Respostas por `oneshot`. O braço vai em `World::handle`.
- API para painel/console em `ServerHandle` (`src/lib.rs`: v6 `apply_map`, `map`, `live_view`, `teleport_player`,
  `export_native_map`) e, se for de administração, `impl Host` em `src/admin.rs`.
- Envio: `self.send(player, msg)` (um), `self.broadcast(msg, except)` (todos), `self.near(pos, ...)` (até
  `view_distance`). Tudo passa pela caixa de saída (`World::flush`), que conta e **desconecta quem está com a fila
  cheia** (`OUTBOUND_CAPACITY = 512`).
- Listas por área de interesse: siga `World::update_visibility` (grade `world/interest.rs`, 4×/s, no máximo
  `SPAWN_BATCHES_PER_PASS` lotes por passada, e só se `outbound.capacity() >= OUTBOUND_HEADROOM`).
- IO de banco nunca no ator: `PersistCmd` → `persist_loop` (skill `server-db`).
- Eventos para os mods: `ModEvent` por `try_send` (o mundo nunca espera um mod).

## 4. Sessão (`src/net/session.rs`)

- `ClientMessage` nova ⇒ braço em `read_inbound`: valida o formato (`validate::*`), e o inválido encerra com
  `"protocol violation"`; depois vira `WorldCmd`. O mundo revalida regras de jogo (distância, estado, permissões).
- O servidor nunca confia em posição, velocidade, texto ou id vindos do cliente.

## 5. Mod: runtime → sync → GameBridge → ue_bridge (skill `client-mod`)

1. `runtime/mod.rs`, `Client::on_message`: braço para cada `ServerMessage` nova (o compilador obriga; as v6 vão para
   `sync::map`, seção `// --- v6 ---`). Só orquestra.
2. `sync/<sistema>.rs`: estado puro e testado (o que deveria existir, falhas com nova tentativa, orçamento por tick).
   Modelo: `sync/entities.rs` + `sync/puppets.rs` (`SpawnBudget`).
3. `game::GameBridge`: métodos novos com implementação padrão "sem efeito" (ex.: `teleport_local` já existe).
4. `game/ue_bridge/<sistema>.rs`: chamadas por reflexão na game thread, **um lote por tick** com ≤ 1 ms; funções em
   `REQUIRED_FUNCTIONS`. **Nunca destrua atores nativos**: esconda ou deixe atravessável (lição de
   `population.rs`). O que o mod cria, ele mesmo destrói ao sair/desconectar/trocar de mapa.
5. HUD: `hud/mod.rs` (modelo) + `hud/draw.rs` (quadro). Aviso simples: `hud.notify(texto, NoticeKind, now)`.
6. Relatos do cliente (o jogador usou algo) viram `ClientMessage`, nunca decisão local.

## 6. API dos mods do servidor (opcional, skill `server-mods`)

Se o dono deve poder usar por script: `js/api.js` + operação em `mods/manager.rs` (permissão se muda algo) +
`ModAction` conferido em `world/mods.rs` + `docs/mods.md`. Ex.: `player.teleport()`/`arcantia.map.teleport()` →
`"map.teleport"` (permissão `map`) → `ModAction::Teleport` → o mesmo teleporte do servidor que manda `Teleported`.

## 7. Testes de cada camada (só os afetados)

| Camada | Onde | Comando |
|---|---|---|
| Protocolo | `codec.rs`, `validate.rs` | `cargo test -p arcantia-protocol` |
| Servidor (unidade) | `#[cfg(test)]` no submódulo do mundo, `map/`, `config.rs` | `cargo test -p arcantia-server` |
| Servidor (integração) | `crates/arcantia-server/tests/*.rs` (portal + QUIC reais em localhost) | idem |
| Painel | `arcantia-host` (settings, editor) | `cargo test -p arcantia-host` |
| Mod puro + e2e | `sync/*`, `tests/sync_e2e.rs`, `tests/gameplay_e2e.rs` (servidor real + `GameBridge` falso) | `cargo test -p arcantia-mod` |
| Dependentes do protocolo | net, bot, launcher | `cargo test -p arcantia-net`; `cargo build --workspace` |

Mudou o protocolo: rode os testes de **todos** os crates que dependem dele.

## 8. Validação no jogo

Skill `game-testing`: servidor de teste em memória, DLL com `dev-console`, `play.sh`, `hl.py`, capturas e limpeza.
Até lá: "compila, mas não foi validado no jogo". Registre o que foi provado em `docs/mod-runtime.md` e o estado em
`docs/roadmap.md`.

## 9. `INSTRUCTIONS.md` (o manual do dono)

O que o dono passou a poder criar ou customizar entra no [INSTRUCTIONS.md](../../../INSTRUCTIONS.md): a seção do
sistema (conteúdo, mapa, configuração, mods), a tabela da seção 7 ("O que o servidor muda no cliente", com a mensagem
nova), a tabela "Quero fazer X" e a seção "Ainda não é possível" (tire o que passou a existir). Exemplos que validam.

## Checklist de pronto

- [ ] Protocolo: variantes no fim, versão, `docs/protocol.md`, roundtrip + tamanho.
- [ ] Servidor revalida tudo; estado só no ator; comandos novos; nada de IO no tick.
- [ ] Config do dono: modelo comentado + validação + painel.
- [ ] Mod: braço no runtime, lógica pura testada, ponte fina, game thread ≤ 1 ms, nada nativo destruído.
- [ ] Desempenho: lotes, área de interesse, fila de saída (skill `performance`).
- [ ] fmt, clippy e testes dos crates afetados; docs atualizadas; validação no jogo ou o aviso explícito.
- [ ] `INSTRUCTIONS.md` atualizado com o que o dono pode criar agora (seção 9 acima).
