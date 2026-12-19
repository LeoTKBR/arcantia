---
name: map-system
description: Como estender o mapa do servidor (objetos, portas, baús, teleportes, viagem rápida, zonas, spawns e regras sobre o que é nativo do jogo) e como o dono usa o editor do painel. Use ao mexer em crates/arcantia-server/src/map, crates/arcantia-server/src/world/map, crates/arcantia-protocol/src/world_map.rs, no editor do mapa do arcantia-host, em sync/map.rs ou ue_bridge/map.rs do mod, ou na pasta mapa/ (config/mapa), e quando pedirem "tipo novo de objeto no mapa", "esconder/manter algo nativo do jogo", "porta/baú/teleporte", ou qualquer sistema de navegação que leve o jogador a outro lugar (origem → alcance → destino).
---

# Mapa do servidor (protocolo v6)

O **mapa do servidor é a fonte de verdade** de tudo o que é sistema no mundo; o jogo só desenha terreno, prédios e
luz. O mod **aplica** o que vem do servidor e **nunca destrói atores nativos**: esconde (`Hide`) ou deixa atravessável
(`Passable`).

Documentação de referência (não duplique aqui; atualize lá):

- formato dos arquivos, regras de cada tipo e uso pelo dono: [docs/map.md](../../../docs/map.md);
- editor (aba Mapa do painel): [docs/painel.md](../../../docs/painel.md);
- mensagens v6: [docs/protocol.md](../../../docs/protocol.md).

## Onde está cada parte

| Camada | Caminho | Papel |
|---|---|---|
| Protocolo | `crates/arcantia-protocol/src/world_map.rs` (+ variantes v6 no fim de `messages.rs`, validação em `validate.rs`) | `MapObjectInfo`/`MapObjectKind`, `MapObjectState`, `NativeRule`/`NativeRuleAction`, `WaypointInfo`, `ZoneInfo`, `NativeObject`, `Transform`; limites `MAP_OBJECT_BATCH_MAX`, `NATIVE_RULES_MAX`, `WAYPOINTS_MAX`, `MAP_EXPORT_*` |
| Formato TOML | `crates/arcantia-server/src/map/model.rs` | `MapFile` com `[[object]]` (`type` = `prop`/`door`/`chest`/`label`), `[[teleport]]`, `[[waypoint]]`, `[[zone]]`, `[[spawn]]` (formato de `content/`), `[[native]]`, `[[player_spawn]]` |
| Carga e validação | `crates/arcantia-server/src/map/mod.rs` | `MapPack::read/load` (todos os `.toml` da pasta, em ordem alfabética, somados), `validate_map` (contra o conteúdo), `EDITOR_FILE = "mundo.toml"` (o único que o editor grava; o resto são camadas à mão) |
| Configuração | `map_dir` em `config.rs` / `config/server.example.toml` (padrão `mapa`, ao lado do `server.toml`; exemplo do repositório em `config/mapa`) | — |
| Mundo | `crates/arcantia-server/src/world/map` | `MapWorld` dentro do ator; `WorldCmd::MapGet`, `MapApply`, `LiveView`, `TeleportPlayer`, `MapExport`, `MapExportChunk`, `InteractObject`, `TravelTo` |
| API | `ServerHandle::{map, apply_map, live_view, teleport_player, export_native_map}` (`src/lib.rs`); subida em `host.rs` (`MapPack::load` + `apply_map`) | painel e console |
| Sessão | `src/net/session.rs` | valida `TravelTo` (`content_id`) e `MapExport` (≤ `MAP_EXPORT_CHUNK_MAX`, `validate::native_object`); repassa `InteractObject` ao mundo, que confere distância, estado e regras |
| Editor | `crates/arcantia-host/src/map_editor/` | aba Mapa: edita `mundo.toml`, mostra as camadas, publica ao vivo, importa o mapa nativo de um jogador |
| Mod | `crates/arcantia-mod/src/sync/map.rs` (puro) + `game/ue_bridge/map.rs` (jogo) | materializa objetos, aplica regras nativas antes da regra padrão (`game::native_action`/`is_story_prop`), obedece `Teleported`, responde `MapExportRequest` |

## Receita: tipo novo de objeto (ex.: "alavanca")

1. **Protocolo** (skill `protocol-change`): variante nova **no fim** de `MapObjectKind` (e de `MapObjectState`, se tiver
   estado). Isso muda o formato ⇒ `PROTOCOL_VERSION` + `docs/protocol.md` + roundtrip/tamanho em `codec.rs`. Atualize
   `MapObjectKind::archetype()`.
2. **TOML**: variante em `ObjectType` (`label()` em pt-BR, `needs_archetype()`, `ALL`) e, se tiver campos próprios,
   uma `*Def` com `#[serde(default, deny_unknown_fields)]` dentro de `ObjectDef`.
3. **Validação** em `validate_map`: ids únicos, `validate::class_name` no `archetype`, textos com `validate::map_text`,
   coordenadas finitas e dentro de `COORD_MAX`, referências ao conteúdo (itens, criaturas) existentes. Mensagem diz o
   arquivo, a entrada e o campo, em pt-BR.
4. **Mundo**: estado no `MapWorld`, regra no `World` (ex.: `InteractObject` confere distância da posição que o
   **servidor** conhece, nível, chave, recarga), envio por área de interesse em lotes de `MAP_OBJECT_BATCH_MAX`,
   `MapObjectChanged` só para quem conhece o objeto. Teste unitário do comportamento novo.
5. **Editor** (`arcantia-host`): o tipo aparece na lista, no formulário e na validação antes de gravar `mundo.toml`.
6. **Mod**: `sync/map.rs` decide criar/atualizar/remover (puro, com teste); `ue_bridge/map.rs` cria o ator pela classe
   do `archetype` na game thread, em lotes de ≤ 1 ms, e o destrói ao sair do interesse, desconectar ou trocar de mapa
   (só o que o mod criou). Funções novas em `REQUIRED_FUNCTIONS`.
7. **Docs**: `docs/map.md` (campo, exemplo, regra), `docs/protocol.md`, `docs/painel.md` se o editor mudou, e a
   seção 5 do [INSTRUCTIONS.md](../../../INSTRUCTIONS.md) (o manual do dono: campo, exemplo que valida, editor; tire de
   "Ainda não é possível" o que passou a existir).
8. **Jogo real** (skill `game-testing`): classe existe? aparece? colisão certa? Até lá, "compila, mas não foi validado
   no jogo".

## Navegação: origem → alcance → destino (regra para todo sistema que leva o jogador a outro lugar)

Pedido do dono: em **todo** teleporte ou sistema de navegação, deixar explícito **de onde é** (origem), **a que
distância vale** (alcance, ou "não há") e **para onde leva** (destino, com o giro). Tabela completa e atual:
"Todos os teleportes do jogo" em [docs/map.md](../../../docs/map.md#todos-os-teleportes-do-jogo) e em
[INSTRUCTIONS.md 5.5](../../../INSTRUCTIONS.md#55-navegação-e-teleportes-origem--alcance--destino).

| Sistema | Origem | Alcance | Destino |
|---|---|---|---|
| `[[teleport]]` | `position` | `radius` (esfera 3D) | `destination` + `destination_yaw` |
| `[[waypoint]]` | `position` (marcador) | `discover_radius` (no plano; só **descobre**, a viagem sai de qualquer lugar) | `arrival` + `arrival_yaw` (opcionais, `#[serde(default)]`; ausentes = `position` + `yaw`, via `WaypointDef::arrival_point()`) |
| `[[zone]]` (renascer) | a zona | `radius` / `size` | `respawn` (giro: o de antes); sem ele, `player_spawn` padrão → `[gameplay] respawn_point` → onde caiu |
| `[[player_spawn]]` | — | — | `position` + `yaw` |
| Painel (`teleport_player`) e mods (`arcantia.map.teleport`, `player.teleport`) | onde o jogador está | — (o mod confere o seu, se quiser) | a posição passada |

Ao criar um sistema novo de navegação (campo, tipo de entrada, função de mod, botão do painel):

1. **Modelo**: campos com doc comment dizendo **Origem**/**Alcance**/**Destino**; destino novo opcional e compatível
   (`#[serde(default)]`, como `arrival`), com um método que devolve o destino efetivo (como `arrival_point()`).
2. **Validação** (`validate_map`): destino pela função `destination()` (finito, dentro de `COORD_MAX` e de
   `validate::WORLD_BOUND`, **não** `[0, 0, 0]`); se houver área de entrada, recuse destino dentro do próprio alcance
   (laço), com a distância e o raio na mensagem.
3. **Mundo**: mude o jogador **só** por `World::teleport` (posição no servidor, janela de graça, `Teleported`, evento
   `teleported` dos mods); nada de mexer em `state.position` por fora. O renascer (`World::respawn`) é a exceção atual
   (manda `Respawned`, sem `teleported`): não copie esse caminho para sistemas novos.
4. **Editor**: grupos **Origem**, **Alcance** e **Destino** no inspetor, botões "📍 origem = posição do jogador" e
   "📍 destino = posição do jogador", alça do destino (losango + giro) e seta origem → destino no canvas, e o tipo em
   `doc::destination`/`set_destination`/`has_destination` (para **Pegar destino** e "Teleportar ▾ → para o destino").
5. **Docs**: linha nova na tabela "Todos os teleportes do jogo" de `docs/map.md` e do `INSTRUCTIONS.md` (5.5), com
   origem, alcance, destino, quando acontece, o que o jogador vê e se os mods recebem `teleported`; comentários
   `# origem:`/`# alcance:`/`# destino:` no `config/mapa/exemplo.toml`.

## Regras nativas (`[[native]]` → `NativeRules`)

- `class`: nome exato ou padrão com `*` (`validate::class_pattern`), `center` + `radius` (0 = mapa todo), `action` =
  `keep` | `hide` | `passable`. Vale a de **menor raio**; empate, a **última** da lista.
- O mod aplica as regras do servidor **antes** da regra padrão (que esconde a população do modo história). `keep`
  serve para vendedores, portas e decoração que o dono quer manter.
- Para descobrir a classe de algo no jogo: console `near 1500 [texto]` (skill `game-testing`) ou a importação do
  editor (`MapExportRequest` → `NativeObject` com classe e nome no nível).

## Como o dono usa (resumo; detalhes em docs/map.md e docs/painel.md)

1. Painel → aba **Mapa**: vê o mapa somado (camadas à mão + `mundo.toml`) e jogadores/criaturas ao vivo.
2. Cria e edita objetos, teleportes, pontos de viagem, zonas e regras nativas; o editor valida antes de gravar.
   Teleporte e viagem rápida aparecem nos grupos Origem/Alcance/Destino; **Ao vivo** tem **Pegar destino** e
   "Teleportar ▾ → para o destino da entrada selecionada".
3. **Publicar** aplica no mundo sem reiniciar (`apply_map`): quem está online recebe a mudança.
4. **Importar do jogo**: escolhe um jogador online e um raio; o mod dele lista os objetos nativos em volta.
5. Camadas à mão: outros `.toml` na pasta `mapa/`; o editor mostra, mas não altera.

## Checklist de pronto

- [ ] Variante no fim + versão + docs/protocol.md + roundtrip (se mexeu no protocolo).
- [ ] `deny_unknown_fields`, validação com mensagem clara, teste de rejeição.
- [ ] Servidor confere tudo do cliente; lotes e área de interesse; fila de saída respeitada.
- [ ] Editor grava só `mundo.toml` e valida antes.
- [ ] Mod: nada nativo destruído; o que cria, destrói; game thread ≤ 1 ms.
- [ ] `cargo test -p arcantia-protocol -p arcantia-server -p arcantia-host -p arcantia-mod` (os afetados), clippy, fmt, docs.
- [ ] `INSTRUCTIONS.md` (seção 5) com o tipo ou campo novo.
- [ ] Navegação: origem, alcance e destino explícitos (modelo, validação, editor, tabela "Todos os teleportes do jogo").
