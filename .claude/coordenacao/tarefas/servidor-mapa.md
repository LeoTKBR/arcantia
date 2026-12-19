# Tarefa: servidor-mapa (sistemas do mapa no servidor)

O mapa do servidor é a **fonte de verdade** e é injetado no cliente. Contrato: `crates/arcantia-protocol/src/world_map.rs`,
variantes `// --- v6 ---` de `messages.rs`, `crates/arcantia-server/src/map/{mod.rs,model.rs}` (TOML em camadas,
`mundo.toml` do editor, `validate_map`), `WorldCmd` de mapa em `world/mod.rs`, `ServerHandle::{map, apply_map,
export_native_map, live_view, teleport_player}`. Não mude a forma do contrato; só acréscimos (variante no fim do enum,
campo com `#[serde(default)]`), registrados no [quadro](../quadro.md).

## Entregas

1. **Objetos no mundo** (`world/map/`): `MapObjectId` estáveis entre publicações (mesmo `id` do TOML ⇒ mesmo id);
   objetos, teleportes e waypoints com archetype entram numa grade espacial; `MapObjectsSpawned/Despawned` em lotes de
   até `MAP_OBJECT_BATCH_MAX` ao entrar no mundo e conforme o jogador anda (histerese); republicação por diferença
   (removidos → despawn, novos → spawn, alterados → despawn+spawn). Estado do ator, sem Mutex, custo por tick baixo.
2. **`NativeRules`** e **`Waypoints`** (com `discovered` por jogador) após o Welcome e a cada publicação.
3. **Portas** (`InteractObject`): distância (constante documentada), `enabled`, `level_required`, `key_item` no
   inventário; alterna aberta/fechada; `MapObjectChanged` para quem vê; `auto_close_secs`; `Notice` pt-BR ao negar.
4. **Baús**: saque com rng do servidor (`ChestDef.loot`/`gold`) pelo inventário/ouro existentes (persistência via
   `PersistCmd`); `shared` ou por jogador; `respawn_secs`; `opened` correto no spawn.
5. **Teleportes**: gatilho por área no servidor a ~10 Hz, nível, cooldown por jogador; muda a posição e envia
   `Teleported`; a validação de movimento aceita o salto (janela de graça; datagramas antigos não puxam de volta nem
   geram kick). Mesmo mecanismo para `teleport_player` (painel) e viagem rápida.
6. **Waypoints**: descoberta por `discover_radius` ou `unlocked`, persistida (migração nova `0014_*`, `db/`, `MemoryDb`),
   carregada ao entrar, `Notice` ao descobrir; `TravelTo` só para descoberto/`enabled`.
7. **Zonas**: círculo ou caixa com yaw, maior `priority` vence, a ~2–5 Hz; `ZoneChanged` (com `announce`); `pvp`
   sobrepõe o modo do servidor; `safe` = ninguém sofre dano (nem de criatura); `respawn` da zona.
8. **Spawns do mapa** viram criaturas/NPCs (faixa de ids própria), entram/saem na publicação.
9. **`player_spawn`** padrão = entrada de personagem novo e renascer padrão (sem mapa, nada muda).
10. **`export_native_map`**: tempo-limite e jogador que sai, testados.
11. **API de mods**: `arcantia.map.teleport/setDoor/objects/zoneOf` e eventos `doorChanged`, `chestOpened`, `teleported`,
    `zoneEntered`, `zoneLeft`, `waypointDiscovered` (`js/api.js` + `manager.rs` com permissão + `ModAction` + docs).
12. **Exemplo e pacote**: `config/mapa/` (exemplo válido contra `config/content`, com teste), `build.bat`/`build.sh`
    copiam para `modelos\mapa` e **nunca** sobrescrevem `mapa\` do dono; LEIA-ME em `packaging/`.
13. **Docs**: `docs/map.md` (formato de cada tipo, camadas, editor, regras nativas, fluxo servidor→cliente, limites,
    como testar), `docs/protocol.md` v6, `docs/architecture.md`, `docs/mods.md`, comentário de `respawn_point` no
    `config/server.example.toml`, README se citar pastas.
14. **Testes**: unitários (grade, diff, zona por prioridade, caixa com yaw, cooldown, saque com semente) e de
    integração em `tests/map.rs` (porta, baú, teleporte aceito, waypoint persistido + `TravelTo`, zona segura,
    republicação); desempenho com ~20 mil objetos e 200 jogadores (imprime o tempo).

## Pronto

`cargo clippy -p arcantia-server -p arcantia-protocol --all-targets -- -D warnings` e
`cargo test -p arcantia-server -p arcantia-protocol` passando.
