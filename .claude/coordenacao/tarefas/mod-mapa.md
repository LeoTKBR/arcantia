# Tarefa: mod-mapa (o mapa do servidor aplicado no cliente)

O mod só aplica o que o servidor manda. Leia `crates/arcantia-mod/CLAUDE.md` (unsafe, game thread) e as skills
`client-mod`, `sdk-dump` e `map-system`.

## O que chega do servidor

- `MapObjectsSpawned` / `MapObjectsDespawned` (área de interesse; republicação = despawn+spawn).
- `MapObjectChanged{object, state}` (porta aberta/fechada/trancada, baú aberto).
- `NativeRules` (substitui as anteriores), `Waypoints` (lista completa com `discovered`).
- `Teleported{position, yaw, reason}`: mover o personagem já e seguir enviando posições dali.
- `ZoneChanged(Option<ZoneInfo>)`, `MapExportRequest{request, radius}`.

## O que o cliente envia

`InteractObject{object}`, `TravelTo{waypoint}`, `MapExport{request, objects ≤ MAP_EXPORT_CHUNK_MAX, done}` (total ≤
`MAP_EXPORT_MAX`; filtre com `validate::native_object`, senão o servidor derruba a sessão).

## Entregas

1. `sync/map.rs` puro e testado: estado dos objetos, fila de spawn/despawn com orçamento por tick, regras nativas
   (menor raio vence, empate = última, raio 0 = mapa todo), waypoints, zona, exportação (`is_exportable`, pedaços).
2. `runtime/mod.rs`: cada variante v6 tratada; tecla de interagir e menu de viagem rápida.
3. `GameBridge` (métodos com padrão vazio) + `game/ue_bridge/map.rs`: spawn por nome curto de classe com transform e
   escala e colisão; destruir **só** atores criados pelo mod (nunca nativos); porta (colisão + função da classe
   confirmada no dump); baú; rótulo (texto no mundo pelo HUD); teleporte local com yaw; regras nativas em
   `population.rs` **antes** da regra padrão (`Keep` impede esconder, `Hide` = `Clear`, `Passable` = visível sem
   colisão), nunca em atores do mapa nem bonecos; exportação varrendo GObjects fora da game thread.
4. HUD: faixa de zona, dica de interação mesclada com a de NPC, menu de viagem (teclado), estilo atual.
5. Console dev: `map spawn <classe> [escala]`, `map list`, `map clear`, `export <raio>`, `classes <regex>`.
6. Bindings novos só se preciso (`sdk/bindings.toml` + `cargo run -q -p arcantia-sdk-gen -- generate`).
7. `docs/mod-runtime.md`: seção "Mapa do servidor no cliente" (o que, como, orçamento, limitações, comandos dev).

## Pronto

`cargo clippy -p arcantia-mod --all-targets -- -D warnings` (com e sem `--features arcantia-mod/dev-console`),
`cargo test -p arcantia-mod`, `cargo sdk-check`. **Não abrir o jogo**: o coordenador valida; entregar um roteiro de
validação no jogo passo a passo.
