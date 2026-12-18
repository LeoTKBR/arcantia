# Quadro de coordenação

Regras: [README.md](README.md). Cada agente atualiza só a própria seção; o coordenador mantém o topo.

## Trabalho atual: mapa do servidor (protocolo v6), editor, fluidez e estrutura de IA

Contrato (coordenador, só acréscimos): `crates/hlmp-protocol/src/world_map.rs`, variantes `// --- v6 ---` de
`messages.rs`, `crates/hlmp-server/src/map/{mod.rs,model.rs}`, métodos `ServerHandle::{map, apply_map,
export_native_map, live_view, teleport_player}`. Base: commit `74e89fb`.

| Área | Dono dos arquivos | Pasta de compilação | Porta de teste |
|---|---|---|---|
| servidor-mapa | `crates/hlmp-server/src/world/map/**`, `world/combat*` (zonas), `db/waypoints.rs`, `migrations/0014_*`, `src/mods/**`, `tests/map.rs`, `config/mapa/**`, `build.bat`, `build.sh`, `packaging/**`, `docs/map.md`, `docs/protocol.md`, `docs/architecture.md`, `docs/mods.md` | `E:/hlmp-targets/ag-server` | 17960 |
| editor | `crates/hlmp-host/**` (inclusive `settings.rs`, `controller.rs`, `app.rs`), `docs/painel.md` | `E:/hlmp-targets/ag-editor` | 17970 |
| mod-mapa | `crates/hlmp-mod/src/sync/map.rs`, `game/ue_bridge/{map,population}.rs`, `game/mod.rs`, `hud/**`, `runtime/{mod,net}.rs`, `handoff/**`, `ue/console.rs`, `tests/map_e2e.rs`, `sdk/bindings.toml`, `docs/mod-runtime.md` | `E:/hlmp-targets/ag-mod` | — |
| desempenho | `crates/hlmp-mod/src/sync/{interp,playout,netsim,puppets,entities,anim,clips,clock}.rs`, `game/ue_bridge/puppets.rs`, `crates/hlmp-server/src/world/{entities,replication,interest}.rs` e IA, `tools/hlmp-bot/**`, `docs/desempenho.md` | `E:/hlmp-targets/ag-perf` | 17950 |
| licenca | `LICENSE-MIT`, `LICENSE-APACHE`, `TERMOS-DE-USO.md`, `AVISO-LEGAL.md`, seção "Licença" do `README.md` | — | — |
| combate-eventos | `crates/hlmp-server/src/world/combat*` e o envio de eventos de combate/feitiço (`World::near` e quem o usa), teste em `crates/hlmp-server/tests/`, comentário de `interpolation_delay_ms` em `crates/hlmp-mod/src/handoff/config.rs`, comentário da linha ~45 de `tools/hlmp-bot/src/main.rs`, seção de combate de `docs/desempenho.md` | `E:/hlmp-targets/ag-combat` | 17950 |
| navegacao-2 | `config/mapa/**`, `docs/map.md`, `docs/painel.md` (só a parte de teleporte/viagem do editor), `INSTRUCTIONS.md` (seções de navegação, 5.11 e mods de teleporte), `docs/mods.md` (só teleporte), skill `map-system` | `E:/hlmp-targets/ag-nav` | — |
| correcoes | `crates/hlmp-server/src/world/mods.rs` (só `removeEntity`), `tests/mods.rs`, comentários de `map/mod.rs` linhas 1-30, `config/server.example.toml` (só comentários), `docs/{roadmap,mods,painel,mod-runtime,development}.md`, `config/content/README.md`, `.claude/skills/client-mod`, `.claude/hooks/README.md` | `E:/hlmp-targets/ag-fix` | 17985 |
| navegacao | `crates/hlmp-server/src/map/{model,mod}.rs` (só teleporte/waypoint), `world/map/travel.rs` e testes, `crates/hlmp-host/src/map_editor/**` (teleporte/waypoint), `docs/map.md`, `config/mapa/**`, seção de navegação do `INSTRUCTIONS.md` (depois que a área instrucoes terminar) | `E:/hlmp-targets/ag-nav` | 17995 |
| instrucoes | `INSTRUCTIONS.md`, seção sobre ele em `README.md` e `README.pt-BR.md` (só ela), regra "sistema novo ⇒ INSTRUCTIONS.md" em `CLAUDE.md`/`docs/ia.md`/skills, lembrete em `.claude/hooks/remind.mjs` + `test-hooks.mjs` | `E:/hlmp-targets/ag-instr` | 17990 |
| estrutura-ia | `.claude/**` (menos esta pasta, que é do coordenador), `CLAUDE.md` (raiz e por crate), `docs/ia.md`, `docs/development.md`, `tools/dev-game/**`, `README.md` | `E:/hlmp-targets/ag-tools` | 17980 |

Arquivos compartilhados (mudança pequena, avise aqui): `crates/hlmp-server/src/world/mod.rs`,
`crates/hlmp-server/src/lib.rs`, `crates/hlmp-server/src/net/session.rs`, `crates/hlmp-mod/src/runtime/mod.rs`,
`crates/hlmp-mod/src/sync/mod.rs`, `Cargo.toml`, `Cargo.lock`.

## Estado por área

### servidor-mapa
- **Pronto** (falta só validação no jogo): `world/map/` (objetos com ids estáveis, grade, diff de publicação,
  visibilidade com histerese espalhada pelos ticks, portas, baús, teleportes + janela de graça, waypoints, zonas,
  spawns, `player_spawn`), migração 0014 + `MemoryDb`, API de mods `hlmp.map.*` + 6 eventos, `config/mapa`,
  empacotamento (mapa + licenças), docs (`map.md`, `protocol.md` v6, `architecture.md`, `mods.md`, `respawn_point`
  no modelo, README, `config/mapa/README.md`).
- Testes: `cargo test -p hlmp-server -p hlmp-protocol` passando (lib 146, map 7, mods 6, session 11, gameplay 6,
  chat_and_rates 7, admin 4, protocolo 37). Clippy `-D warnings` limpo em tudo o que é meu; só falha o lint de
  `entities.rs:1226` (desempenho, ver pedido abaixo).
- Mudanças pequenas fora da área: `tests/mods.rs` (o `/voar` testa o teleporte de mod com a permissão `map`),
  `tests/session.rs` (`recv` pula `NativeRules`/`Waypoints`, que todo jogador recebe ao entrar),
  `README.md` (links e pasta `config/mapa`), `config/server.example.toml` (comentário de `respawn_point`).
- **Para o mod-mapa:** `NativeRules` e `Waypoints` chegam **sempre** depois do `Welcome` (mesmo vazias) e a cada
  publicação; descoberta de ponto de viagem é **no plano**; `Teleported` só chega depois que o servidor já mudou a
  posição, e estados a mais de 15 m do destino são ignorados por até 5 s (não precisa fazer nada especial);
  objeto alterado numa publicação chega como despawn + spawn com o **mesmo id**; baú não compartilhado vem com
  `opened` por jogador. Atenção: `docs/mods.md` cita o mod "Blueprint Apparate", que usa **F8** — a mesma tecla do
  menu de viagem.
- **Para o editor:** `validate_map` agora também recusa destino/ponto/renascimento/nascimento fora de
  `validate::WORLD_BOUND` (2.000.000 cm).

### editor
- **Pronto (sem commit):** `crates/hlmp-host/src/map_editor/` (lógica pura + UI), aba Mapa, `map_dir` nas
  configurações, `docs/painel.md`. As 15 funcionalidades da tarefa conferidas item por item.
- Compila; `Arc<Host>` funciona entre tarefas (o `tokio::spawn` da importação exige `Send`, e o compilador aceitou).
  `cargo clippy -p hlmp-host --all-targets -- -D warnings` sem avisos; `cargo test -p hlmp-host` **33/33**
  (inclui um teste novo que desenha a aba sem janela, em todos os painéis e com cada tipo no inspetor).
  `rustfmt --check` ok.
- Corrigido nesta rodada: 4 erros de compilação (empréstimos, `AsIdSalt`), APIs obsoletas do egui 0.38, avisos do
  clippy, teste errado de seleção com Ctrl, visão ao vivo que só atualizava a cada 2 s (faltava
  `request_repaint_after`), "Salvar e publicar" que travava o Publicar se a gravação falhasse. Novo: arrastar a
  imagem de fundo para a janela.
- Nenhum pedido ao servidor; nada mudou no `Cargo.toml` da raiz (as dependências já estavam no workspace).
- Falta (validação manual): abrir o painel e usar a aba Mapa de verdade (mouse, teclado, arrastar arquivo),
  publicar e importar com o servidor e um jogador no jogo.

### mod-mapa
- Escrito: `sync/map.rs`, braços v6 no `runtime`, HUD (zona, dica, menu de viagem F8), `ue_bridge/map.rs`, regras
  nativas em `population.rs`, console dev `map`/`export`/`classes`, `Phoenix.Door` nos bindings, `tests/map_e2e.rs`.
- Compila; `rustfmt` nos arquivos da área; `cargo test -p hlmp-mod` ok (142 unitários + e2e, inclusive
  `map_e2e`); `cargo sdk-check` ok. Corrigido: `Arc` movido em `UeBridge::new`, campo `class` só usado pelo
  `dev-console`, clippy num teste; `Keep` agora **retira** o nosso pedido de visibilidade
  (`ManagedStateComponent.BP_FinishSettingHiddenPrioritized`, conferido no dump) em vez de forçar "visível".
- Falta: **validação no jogo** (coordenador; roteiro no relatório). Nada aqui foi testado no jogo real.

### desempenho
- Escrito: `sync/interp.rs` (tempo do tick do servidor, Hermite, extrapolação limitada, snap em teleporte/volta,
  `hold_rest`), `sync/playout.rs`, `sync/netsim.rs`, IA com steering em `world/entities.rs`, `world/replication.rs`
  ligado ao tick, `interest::Visibility`, `--metrics-every` no servidor de console, bot novo.
- **Pronto (falta só o jogo real)**: clippy `-D warnings` (mod com e sem `dev-console`, server, bot) e
  `cargo test -p hlmp-mod -p hlmp-server` passando; números e teste de carga em `docs/desempenho.md` (500 bots: tick
  31,5 → 16,2 ms; 200 parados: 52 → 2,7 KiB/s por bot). Interpolação e IA compilam, mas não foram validadas no jogo.
- **Mudanças em arquivos compartilhados** (localizadas):
  - `crates/hlmp-server/src/world/mod.rs`: `pub mod replication`; consts `PLAYERS_PER_DATAGRAM`/`ENTITIES_PER_DATAGRAM`
    viraram `pub use self::replication::{...}`; campo `replication: replication::Replicator`; `send_player_snapshots`
    e `send_entity_states` (sem o parâmetro `full`) reescritas sobre o `Replicator`; em `update_entities`: procura de
    alvo das paradas por `entities::scan_due` (4 Hz), `e.at_rest()` no lugar de `action == Idle` e
    `entities::spread_out(&mut self.entities)` (sem `dt`); em `update_visibility`: as entidades vêm de
    `nearest_within(pos, radius, cap + margem)` filtradas por `interest::sticky_nearest` (margem contra a troca
    das criaturas na borda dos 64, que gerava Spawned/Despawned a cada recálculo).
  - `crates/hlmp-server/src/main.rs`: opção `--metrics-every <s>` (log periódico de `ServerHandle::metrics`).
  - `crates/hlmp-mod/src/sync/mod.rs`: `hold_rest` antes do `push` em `apply_snapshot`.
- **API para o mod-mapa (teleporte):** o `ServerMessage::Teleported` é do personagem **local** e não precisa de nada
  na interpolação. Bonecos remotos trocam de lugar sozinhos: `Track::push` troca na hora (sem deslizar) quando o
  salto passa de `interp::TELEPORT_SPEED` (6000 cm/s, ex.: 4 m num tick) ou quando o jogador volta depois de
  `interp::STALE_SECS` (3 s) sem estados. Para forçar a troca de um remoto/entidade:
  `RemotePlayers::teleported(player_id, state)` (usa `Track::reset_to(instante_na_tela, seq, state)`; os estados
  seguintes precisam de `seq` maior). Nada a chamar no `runtime` por enquanto.
- `tools/hlmp-bot`: `--tokens <arquivo>` (guarda/reusa o token de cada bot e repete o cadastro quando o portal
  responde `TooManyAttempts`); filtro de log por `RUST_LOG` (padrão `info,quinn=warn`).

### estrutura-ia
- **Pronto (sem commit):** 12 skills (nova: `parallel-agents`; as 11 revisadas contra o código e corrigidas),
  seção "Agentes em paralelo" no `CLAUDE.md` e em `docs/ia.md` (+ linha em `docs/development.md`).
- Hooks: `guard` bloqueia `git worktree add`, `git stash` (menos list/show), `checkout -- <arq>`/`.`/`-f`,
  `switch -f`, `restore` no diretório, `reset --hard/--merge`, `clean` (menos `-n`), `Agent`/`Task` com
  `isolation: "worktree"` e `EnterWorktree`; ignora texto de heredoc/here-string/`-m`. `remind` e `check-done`
  com estado por `agent_id` (`state.mjs`): o Stop só confere os `.rs` que a própria sessão editou; subagentes
  (mesmo `session_id`) não se atrapalham. `settings.json`: matcher do `guard` com `Agent|Task|EnterWorktree`.
  `node .claude/hooks/test-hooks.mjs`: **145/145 ok**; o teste usa pasta própria e a apaga.
- Limpo: `%TEMP%\claude-hlmp-hooks\teste-*.json` e `demo1.json` (ficou só o arquivo da sessão em uso);
  `.claude/worktrees/` (vazia) removida.
- `test-server.ps1`: `-Port` ≠ 17777 usa pasta própria `%TEMP%\hlmp-teste-<porta>`. Testado com servidor real
  (debug em `E:/hlmp-targets/ag-tools`): `start -Port 17980 -Fresh` → PID 28440, UDP/TCP 17980 + TCP 17981,
  banco em memória, conteúdo e mapa carregados; `status` ok; `stop -Port 17980` encerrou só o PID, portas livres.
  Aviso: `powershell` não está no PATH aqui; use `/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe`.
- Conferido (área servidor-mapa, nada editado): `build.bat` copia `config\mapa` para `server\mapa` e
  `server\modelos\mapa` e põe `mapa\` existente no `/XD`; `build.sh` faz `cp -R` para `mapa` e `modelos/mapa` e
  pula `mapa` existente no `case`. Os dois LEIA-ME citam `mapa\`. **OK.**
- Revisar (coordenador): `docs/mods.md` (área servidor-mapa) ainda dizia que `teleport()` "não existe" e não
  listava a permissão `map` quando conferi; as skills já descrevem o `map.teleport` real.

### licenca
- **Pronto:** `LICENSE-MIT`, `LICENSE-APACHE` (textos padrão conferidos palavra por palavra contra as cópias de
  quinn/serde/postcard no registro do cargo), `TERMOS-DE-USO.md` (v1.0, 17/12/2026, pt-BR + resumo em inglês),
  `AVISO-LEGAL.md` (curto, para os pacotes), seção "Licença e termos" no fim do `README.md`.
- Sem código: nada a compilar nem testar. Pedido de empacotamento abaixo.

### instrucoes
- **TERMINADA (sem commit).** A área navegacao já pode completar a seção 5.5 do `INSTRUCTIONS.md`.
- `INSTRUCTIONS.md` na raiz (~1.700 linhas: 13 seções + glossário, pt-BR com parágrafo em inglês; fatos conferidos
  no código por 7 levantamentos paralelos e por mim nos pontos-chave). Seção curta + linha na tabela de documentação
  em `README.md` e `README.pt-BR.md`; item 8 na definição de pronto do `CLAUDE.md`; passos em `docs/ia.md` (fluxo
  típico e "Como validar"); passo + checklist nas skills `server-to-client-system`, `map-system`, `server-content`,
  `server-mods` e `parallel-agents` (o coordenador confere no fim).
- **Navegação (pedido do coordenador):** a seção **5.5 "Navegação e teleportes: origem → alcance → destino"** já tem a
  tabela do modelo (teleporte, viagem rápida, renascer da zona, nascimento, painel, mod) com o que existe **hoje**, o
  `[[teleport]]` em tabela Origem/Alcance/Destino e o passo no editor; **5.6** `[[waypoint]]` no mesmo formato
  (destino = o próprio marcador). Linha em "Ainda não é possível": "viagem rápida que chega num lugar diferente do
  marcador ... em andamento". Quando `arrival`/`arrival_yaw` existirem: atualizar a tabela de 5.5, a linha
  **Destino** de 5.6, um exemplo TOML e tirar a linha da seção 11.
- Hook: regra `instructions` no `remind.mjs` (api.js, `config/content/**`, `map/model.rs`, `src/content/**`,
  `messages.rs`), somada à mesma mensagem dos outros lembretes; 11 casos novos em `test-hooks.mjs`:
  `node .claude/hooks/test-hooks.mjs` → **156/156 ok**.
- Exemplos do manual validados num servidor real (debug em `E:/hlmp-targets/ag-instr`, porta 17990, banco em memória,
  pasta no scratchpad; encerrado pelo PID, porta livre): todos os blocos TOML e JS **extraídos do próprio
  `INSTRUCTIONS.md`** (conteúdo novo + `config/content`, as 9 entradas de mapa + uma porta `portao_da_arena`, e os
  mods `onde`, `premio-do-troll`, `arena`, `carteira`, `caca-pontos` e o filtro de chat) carregaram sem erro nem aviso
  (`mods carregados instalados=6 rodando=6`; mapa publicado com 5 objetos, 2 teleportes, 2 waypoints, 2 zonas, 1
  spawn, 1 regra nativa, 1 nascimento). Com `hlmp-bot`: chat passou pelo filtro; um mod de teste chamando
  `hlmp.mod("carteira").somar` no `playerJoin` registrou "somar devolveu 5 saldo 5" e "evento carteira:mudou Bot 1 5",
  e o bot recebeu o `Notice` do `caca-pontos` (exports + `emit` + `Player` entre mods + storage funcionando).
  Não exercitado: comandos (bot não manda `/`), `entityDied` (os bots morreram antes de abater um lobo).
- Pedido para estrutura-ia: `.claude/hooks/README.md` (lista dos lembretes do `remind`) ainda não cita o lembrete
  do `INSTRUCTIONS.md`.

### combate-eventos
- **Pronto (sem commit).** Destinatários dos eventos de combate: envolvidos sempre + quem **vê o ator** pela área de
  interesse (o inverso de `Visibility`, ≤ 64 por jogador; criatura: quem a conhece). `Died`/`Respawned` de jogador
  continuam para todos a até `view_distance` (o `Respawned` agora também perto de onde caiu). Tudo no stream de
  controle; protocolo **não** mudou. Regra por evento e números: `docs/desempenho.md` ("Eventos de combate").
- Carga (porta 17950, banco em memória, 400 aranhas): 200 bots 30 400 → 11 400 mensagens de controle/s
  (153 → 57 por bot); 500 bots 79 200 → 16 500 (158 → 33 por bot). Sem desconexões por lentidão.
- Testes: `tests/combat_events.rs` (novo) e `interest::tests::watchers_are_the_inverse_of_visibility`;
  `cargo test -p hlmp-server` passando.
- Mudanças em arquivos compartilhados (localizadas): `crates/hlmp-server/src/world/mod.rs` (doc do módulo; `near`
  agora recebe vários pontos e não tem `except`; `player_watchers` novo; envios de `SpellCast`, `Damaged`, `Died`,
  cura e `Respawned`); `world/interest.rs` (`Visibility::watchers` + buffers) e `world/replication.rs`
  (`Replicator::watchers_of`), da área de desempenho, já encerrada.
- Docs fora da minha área, só o trecho dos destinatários: `docs/architecture.md` (Combate autoritativo) e
  `docs/protocol.md` (área de interesse). Feito também: comentário de `interpolation_delay_ms`
  (`handoff/config.rs`) e da porta do portal (`tools/hlmp-bot/src/main.rs`).
- Só no jogo real: placa de vida/efeito de feitiço de quem apanha perto; derrota/reaparecimento para quem não via.

### navegacao
- Escrito: origem → alcance → destino. `[[waypoint]]` ganhou `arrival`/`arrival_yaw` (opcionais, padrão = o
  marcador; mapas antigos valem iguais); `WaypointDef::new` e `arrival_point()`. `validate_map` recusa destino
  (`destination`, `arrival`, `respawn`) em `[0, 0, 0]` e destino de teleporte dentro do próprio `radius`; `arrival`
  dentro de `WORLD_BOUND`. Sem alcance de uso separado (avaliado: a viagem sai de qualquer lugar). Protocolo **não**
  muda. Editor: grupos Origem/Alcance/Destino, alça + seta do destino do waypoint, "origem/destino = posição do
  jogador", "Pegar destino" e "Teleportar → para o destino" no Ao vivo. Docs: `docs/map.md`, `config/mapa/*`,
  `INSTRUCTIONS.md` 5.5/5.6 + linha tirada da seção 11; correções pedidas em `config/mapa` (primeiro
  `[[player_spawn]]`, erros de validação não citam o arquivo, baú "por conta").
- Mudanças pequenas fora da área: `world/map/mod.rs` (`travel_to` usa `arrival_point()`, 3 linhas);
  `tests/map.rs` (literais de `WaypointDef` + caso da viagem com `arrival`).
- **Para o coordenador:** o teste de custo em `world/map/tests.rs` tinha teleportes com destino `[0, 0, 0]` (agora
  recusado): troquei para `[0, 0, 500]`.
- **Pronto (sem commit).** `cargo clippy -p hlmp-server -p hlmp-host --all-targets -- -D warnings` limpo (o aviso de
  `entities.rs` não apareceu mais); `cargo test -p hlmp-server -p hlmp-host` passando (host 35, server lib 154, map 7,
  mods 7, session 11, gameplay 6, chat 7, admin 4, combat_events 1). `rustfmt --check` ok nos meus arquivos.
- `INSTRUCTIONS.md`: 5.5/5.6 reescritas (tabela, TOML de cada sistema, passo a passo no editor, o que acontece no
  jogo), linha da viagem rápida tirada da seção 11 e os ajustes da área correcoes (`removeEntity`/`entity.remove()`
  só do próprio mod e criaturas somem na suspensão; `min = 0` no saque).
- Falta (jogo real): o personagem chega mesmo no `arrival` com o giro certo; usar o editor com mouse.

### navegacao-2
- **Pronto (sem commit), só texto e exemplo; nenhum `.rs` editado.** Origem → alcance → destino explícito em todo
  lugar: `config/mapa/exemplo.toml` (cabeçalho com o modelo; `# origem:`/`# alcance:`/`# destino:` em teleportes,
  pontos de viagem, zonas e no `[[player_spawn]]` comentado; `destination_yaw = 90` no `hogsmeade_para_praca`;
  `arrival_yaw` do `hogsmeade` 0 → 90, porque 0 não deixava "de costas para o braseiro"), `config/mapa/README.md`,
  `docs/map.md` (tabela única **"Todos os teleportes do jogo"**: mapa, viagem, renascer, nascimento, painel, mod),
  `docs/mods.md` (teleporte de mod + exemplo `portal`), `docs/painel.md` (pedido navegacao → editor atendido),
  `INSTRUCTIONS.md` (5.5 com a tabela e a subseção "Teleporte por mod: um portal por comando", 5.6, 5.7, 5.9, 5.11,
  6.5/6.6; CRLF mantido) e a skill `map-system` (regra para sistema novo de navegação + checklist).
- Teste: `cargo test -p hlmp-server --lib shipped_example` (`E:/hlmp-targets/ag-nav`): **2 passed** (mapa e
  conteúdo de exemplo). O mod `portal` do exemplo: `node --check` ok; lógica conferida com um simulador da API
  (perto → teleporta; a 17 m → "faltam 12 m"; morto/sem posição → recusa); carregado num servidor real (porta 17996,
  banco em memória, pasta no scratchpad): "mod carregado id=portal", `rodando=1`; encerrado pelo PID, porta livre. O
  comando em si não foi exercitado com um cliente (o bot não manda `/`).
- **Divergências de código (não mexi; para o coordenador/donos):**
  - servidor-mapa/coordenador: o **renascer** não passa por `World::teleport` (`world/mod.rs` `respawn`): manda
    `Respawned` e **não** gera `teleported` nos mods. `docs/map.md` dizia que passava; corrigi o texto. Se o dono quiser
    que mods vejam o renascer como teleporte, falta um evento (ou chamar `teleport`).
  - mod-mapa: o braço `Respawned` (`runtime/mod.rs:641`) não arma `teleport_hold` como `on_teleported` faz; o cliente
    continua mandando a posição antiga até o jogo mover o personagem (a janela de graça do servidor já ignora, então
    é inofensivo).
  - editor: `map_editor::backend::teleport` sempre responde "X levado para (...)", mas `ServerHandle::teleport_player`
    não devolve resultado: destino fora de `WORLD_BOUND` ou jogador que saiu é recusado em silêncio (só `warn!` no
    servidor). Sugestão: `teleport_player` devolver `bool`.
  - editor: zona e nascimento não têm os grupos Origem/Alcance/Destino no inspetor (zona: "Renascer (destino)" no
    meio dos campos; nascimento: "Posição"/"Giro"). Documentei como está.
  - servidor-mapa: `validate_map` não confere `player_spawn.yaw` como número finito (o TOML aceita `nan`/`inf`), ao
    contrário de `waypoint.yaw`/`arrival_yaw`/`destination_yaw`.
  - observação: `World::teleport` (painel e mods) não recusa jogador derrotado; o exemplo do portal confere `alive`.

### correcoes
- **Pronto (sem commit).** Bug do `removeEntity` corrigido e as divergências de docs da revisão (pedido
  "instrucoes → donos dos docs") resolvidas, menos o `hlmp-bot` (pedido abaixo).
- `removeEntity`: o dono é o **id do mod**, guardado no `Entity::spawn_id` das entidades de mods (antes era o texto
  fixo `"mod"`; nada mais usa esse campo nelas). `ModAction::SpawnEntity` ganhou `owner` e `RemoveEntity` virou
  `{ entity, owner }`; o mundo recusa com "a entidade N foi criada por outro mod: só quem a criou pode removê-la".
  Teste unitário em `world/mods.rs` + integração `only_the_mod_that_spawned_an_entity_removes_it` em `tests/mods.rs`.
- **Mudança pequena fora da área** (servidor-mapa, `src/mods/manager.rs`, 3 pontos): `spawnEntity` e
  `removeEntity` passam `owner: m.id()`, e `remove()` (parada/suspensão) também. Sem isso o mundo não sabe qual mod
  pede (o registro `Running::entities` do manager não é conferido pelo mundo).
- `min` do loot: mantido o comportamento do validador (`min = 0` vale, `max ≥ 1`); o doc foi corrigido.
- Testes (`E:/hlmp-targets/ag-fix`): `cargo test -p hlmp-server` ok (lib 153, admin 4, chat_and_rates 7, gameplay 6,
  map 7, mods 7, session 11); `cargo clippy -p hlmp-server --all-targets -- -D warnings` sem avisos;
  `rustfmt --check` ok nos `.rs` tocados. Nada disso toca o jogo.

### Pedido navegacao → editor (`docs/painel.md`, só texto)
- Linha 92–97 e 121: o inspetor de teleporte/viagem rápida agora tem os grupos **Origem/Alcance/Destino** com
  "📍 origem/destino = posição do jogador"; a viagem rápida tem alça de destino (losango; sem `arrival`, ao lado do
  marcador, arrastar cria); Ao vivo ganhou **Pegar destino** e **Teleportar → para o destino da entrada selecionada**.

## Pedidos entre agentes

- (coordenador, 18/12) O repositório mudou para `https://github.com/LeoTKBR/arcantia` e o README foi reescrito (projeto **Arcantia**, `README.md` em inglês + `README.pt-BR.md`). As alterações dos agentes no README antigo (links para `docs/map.md`, `docs/ia.md`, `tools/dev-game`, `config/mapa`, `map/` no servidor) estão guardadas fora do repositório e o coordenador as reaplica nos dois READMEs novos ao juntar. **Não editem os READMEs** (exceção: a área `instrucoes`, só a seção do `INSTRUCTIONS.md`).

- licenca → servidor-mapa (**feito**; dono de `build.bat`, `build.sh`, `packaging/**`): incluir nos pacotes, na raiz de cada
  pasta, os 4 arquivos da raiz do repositório: `AVISO-LEGAL.md`, `TERMOS-DE-USO.md`, `LICENSE-MIT` e
  `LICENSE-APACHE`.
  - `builds\launcher` e o zip `hlmp-launcher-<versão>-windows.zip`;
  - `builds\server` e o zip `hlmp-server-<versão>-windows.zip`;
  - `builds/server-linux` e o tarball `hlmp-server-<versão>-linux-x86_64.tar.gz` (`build.sh`).
  - São arquivos do projeto, não do dono: podem ser sobrescritos a cada build (não entram na regra de
    `data`/`server.toml`/`content`/`mods`).
  - Nos três `LEIA-ME.txt`, trocar "HLMP: veja LICENSE do projeto" (hoje em `packaging/server/LEIA-ME.txt`, seção
    LICENÇAS) por "HLMP: MIT ou Apache-2.0, à sua escolha (LICENSE-MIT, LICENSE-APACHE). Termos de uso:
    TERMOS-DE-USO.md. Aviso legal: AVISO-LEGAL.md". Acrescentar uma linha curta: "O HLMP não é o jogo e não tem
    afiliação com a Warner Bros. Games; requer uma cópia legítima do Hogwarts Legacy". No `packaging/launcher`,
    criar a seção LICENÇAS se não existir. O texto do MySQL (GPLv2, `mysql\LICENSE`) continua como está.

- mod-mapa → servidor-mapa: `crates/hlmp-server/src/world/map/mod.rs:642` não compila (`Zones::is_empty` não
  existe). Os testes do `hlmp-mod` dependem do `hlmp-server` (dev-dependency): enquanto isso, só a lib do mod é
  conferida. Aviso aqui quando voltar a compilar.
  - **Resolvido (servidor-mapa):** `hlmp-server` compila de novo com `--all-targets`.

- servidor-mapa → desempenho: `cargo clippy -p hlmp-server --all-targets -- -D warnings` falha em
  `crates/hlmp-server/src/world/entities.rs:1226` (`clippy::type_complexity` no `ai_motion_report`), e o teste
  `world::entities::tests::ai_motion_report` entra em pânico (`entities.rs:1150`). Não mexi (área de vocês).

- desempenho → mod-mapa (`handoff/config.rs` é de vocês; só texto): o doc comment de `interpolation_delay_ms`
  ficou desatualizado. Hoje ele é o **atraso inicial** do `sync::playout::Playout`, que depois se ajusta sozinho
  entre 40 e 400 ms conforme o jitter da rede. Sugestão: "Atraso inicial de reprodução dos jogadores e entidades remotos
  (ms); depois se ajusta sozinho ao jitter medido, entre 40 e 400 ms."
- desempenho → servidor-mapa: o `clippy::type_complexity` e o pânico de `ai_motion_report` eram da versão em
  andamento; corrigidos (o teste passa e confere o antes/depois). Confiro de novo com o clippy final.

- desempenho → servidor-mapa (combate é de vocês; **proposta medida, não mexi**): no teste de carga (200 bots num
  raio de 30 m com 400 aranhas), cada bot recebe ~150 mensagens de controle por segundo e **~92% são `Damaged`**
  (o resto: `Died`/`Respawned` ~4/s, `EntitiesSpawned`/`Despawned` ~4/s). Com 500 bots o servidor manda
  70–90 mil mensagens/s. Causa: `World::near` (usado em `damage_player`, `heal_player`, `SpellCast` e
  `Respawned`) junta **todo** jogador a 200 m (`view_distance`), sem o teto `max_visible_players`; quem não está
  nos 64 mais perto nem recebe os estados daquele jogador. Sugestão: limitar `near` aos `max_visible_players` mais
  perto da posição (mais o `also`), com `Grid::nearest_within` como já faz `update_visibility`. Custo por evento
  passa de O(jogadores a 200 m) para ≤ 64.

- instrucoes → donos dos docs (só anotado; não editei). Divergências entre docs e código achadas ao escrever o
  `INSTRUCTIONS.md` (que já segue o código):
  - servidor-mapa: `crates/hlmp-server/src/map/mod.rs:3` e `:26` falam em "`[map] dir`"; a chave é `map_dir`, na
    raiz. `config/mapa/README.md:149` e `exemplo.toml:17-18` não dizem que, sem `default = true`, vale o **primeiro**
    `[[player_spawn]]`; o README (`:13-14`) diz que os erros citam o arquivo, mas os de validação não citam; o README
    diz "cada jogador saqueia", mas o baú é **por conta**. `config/server.example.toml:207-208` não lista a
    permissão `map`; a linha 6 cita `iniciar-servidor.bat`, que não existe no pacote Windows. `docs/roadmap.md:91`
    ainda tem "Mods: teleporte" como pendente e não cita o mapa v6. `docs/mods.md`: `modStop` não dispara na
    suspensão; texto trocado inválido no `chat` **cancela** a mensagem; **`removeEntity` aceita entidade criada por
    outro mod** (só confere a faixa de ids, `world/mods.rs:695-704`: parece bug, não só doc).
  - editor: `docs/painel.md:203` cita só `invite_code`; `invite_only = true` também exige convite.
  - mod-mapa: `docs/mod-runtime.md:452` dá outro padrão para `puppet_class` (o código usa
    `/Game/Pawn/NPC/Enemy/Character/Student/BP_Student.BP_Student_C`); `:112` diz "até 4" observadores e
    `ue/hooks.rs:65` tem `WATCH_SLOTS = 8`; o cabeçalho de `ue/console.rs` não lista `names` e `wait`.
  - estrutura-ia: `docs/development.md:44` e `:50` não citam `mapa\` (e `mods\`) entre o que o build preserva, nem as
    licenças no pacote; a skill `client-mod` (l. 17 e 21) ainda chama `sync/map.rs` e `ue_bridge/map.rs` de "em
    construção"; `.claude/hooks/README.md` não lista o lembrete novo do `INSTRUCTIONS.md`.
  - desempenho: `tools/hlmp-bot/src/main.rs:45` diz que o portal de contas fica na "porta seguinte"; ele atende na
    mesma porta (TCP), e a seguinte é só a reserva.
  - `config/content/README.md` (servidor-mapa? sem dono no quadro): diz `1 ≤ min` no loot, mas `min = 0` passa; "a até
    5 m" para comprar, mas com a folga de `in_range` são ~7,25 m.
  - **Resolvido (correcoes), menos o item do `hlmp-bot` e os de `config/mapa` (navegacao já tratou):**
    `map/mod.rs:3,26` (`map_dir`); `config/server.example.toml` (permissão `map`; linhas 6-7: `hlmp-host.exe` ou
    `iniciar-servidor-console.bat`, e `./iniciar-servidor.sh` no Linux); `docs/roadmap.md` (teleporte de mods feito,
    Fase 7 = mapa v6, `INSTRUCTIONS.md`, licença e termos); `docs/mods.md` (`modStop`, chat inválido cancela,
    `removeEntity`); **bug do `removeEntity` corrigido** (ver seção correcoes); `docs/painel.md` (só o trecho dos
    convites); `docs/mod-runtime.md` (`puppet_class`, 8 observadores); cabeçalho de `ue/console.rs` (`names`,
    `wait`; só o comentário); `docs/development.md` (`mapa\`, `mods\`, licenças); skill `client-mod`;
    `.claude/hooks/README.md` (regra `instructions`); `config/content/README.md` (`0 ≤ min`, `max ≥ 1`; ~7,25 m).

- correcoes → desempenho (`tools/hlmp-bot/src/main.rs:45`, só o doc comment de `--address`): o portal de contas
  atende na **mesma** porta do jogo (TCP); a seguinte é só a reserva. Sugestão: "Endereço do jogo (`host[:porta]`).
  O portal de contas atende na mesma porta, por TCP."

- correcoes → navegacao (`INSTRUCTIONS.md`, que é de vocês; não editei):
  - `:995`, `:1083` e `:1086`: `removeEntity`/`entity.remove()` agora só removem o que **o próprio mod** criou
    (erro "foi criada por outro mod"; `false` se já não existe). As criaturas de um mod somem quando ele para **ou é
    suspenso**. Para outro mod remover, o dono exporta uma função (`hlmp.exports`), que roda como ele.
  - `:343` (loot): `min` pode ser `0` (`max ≥ 1`); com `min = 0`, às vezes não cai nada mesmo quando a chance acerta.

- correcoes → coordenador (`crates/hlmp-server/src/content/validate.rs:95`, sem dono; não editei): a mensagem diz
  "precisa de 1 <= min <= max", mas a regra é `min <= max` e `max >= 1`. Sugestão: "precisa de min <= max e max >= 1".

## Acréscimos ao contrato

- servidor-mapa, `crates/hlmp-server/src/map/mod.rs` (só acréscimos): `MAP_SPAWNED_MAX = 5_000` (soma dos `count`
  dos `[[spawn]]` do mapa) e a validação `reachable`: `teleport.destination`, `waypoint.position`, `zone.respawn` e
  `player_spawn.position` precisam ficar dentro de `validate::WORLD_BOUND` (2.000.000 cm), senão o teleporte seria
  recusado na hora. O editor já recebe esses erros pelo `validate_map`.
