# Quadro de coordenação

Regras: [README.md](README.md). Cada agente atualiza só a própria seção; o coordenador mantém o topo.

## Trabalho atual: mapa do servidor (protocolo v6), editor, fluidez e estrutura de IA

**Concluído (18/12/2026), tudo na `main` até `cde0cf5`.** Todas as áreas abaixo foram juntadas e commitadas pelo
coordenador; nenhum agente está ativo. Validação no jogo real e o que ficou em aberto: `docs/map.md`, seção
"Validado no jogo real". O próximo trabalho em paralelo começa um quadro novo (substitua esta seção e o estado
por área).

Contrato (coordenador, só acréscimos): `crates/arcantia-protocol/src/world_map.rs`, variantes `// --- v6 ---` de
`messages.rs`, `crates/arcantia-server/src/map/{mod.rs,model.rs}`, métodos `ServerHandle::{map, apply_map,
export_native_map, live_view, teleport_player}`. Base: commit `74e89fb`.

| Área | Dono dos arquivos | Pasta de compilação | Porta de teste |
|---|---|---|---|
| servidor-mapa | `crates/arcantia-server/src/world/map/**`, `world/combat*` (zonas), `db/waypoints.rs`, `migrations/0014_*`, `src/mods/**`, `tests/map.rs`, `config/mapa/**`, `build.bat`, `build.sh`, `packaging/**`, `docs/map.md`, `docs/protocol.md`, `docs/architecture.md`, `docs/mods.md` | `E:/arcantia-targets/ag-server` | 17960 |
| editor | `crates/arcantia-host/**` (inclusive `settings.rs`, `controller.rs`, `app.rs`), `docs/painel.md` | `E:/arcantia-targets/ag-editor` | 17970 |
| mod-mapa | `crates/arcantia-mod/src/sync/map.rs`, `game/ue_bridge/{map,population}.rs`, `game/mod.rs`, `hud/**`, `runtime/{mod,net}.rs`, `handoff/**`, `ue/console.rs`, `tests/map_e2e.rs`, `sdk/bindings.toml`, `docs/mod-runtime.md` | `E:/arcantia-targets/ag-mod` | — |
| desempenho | `crates/arcantia-mod/src/sync/{interp,playout,netsim,puppets,entities,anim,clips,clock}.rs`, `game/ue_bridge/puppets.rs`, `crates/arcantia-server/src/world/{entities,replication,interest}.rs` e IA, `tools/arcantia-bot/**`, `docs/desempenho.md` | `E:/arcantia-targets/ag-perf` | 17950 |
| licenca | `LICENSE-MIT`, `LICENSE-APACHE`, `TERMOS-DE-USO.md`, `AVISO-LEGAL.md`, seção "Licença" do `README.md` | — | — |
| combate-eventos | `crates/arcantia-server/src/world/combat*` e o envio de eventos de combate/feitiço (`World::near` e quem o usa), teste em `crates/arcantia-server/tests/`, comentário de `interpolation_delay_ms` em `crates/arcantia-mod/src/handoff/config.rs`, comentário da linha ~45 de `tools/arcantia-bot/src/main.rs`, seção de combate de `docs/desempenho.md` | `E:/arcantia-targets/ag-combat` | 17950 |
| navegacao-2 | `config/mapa/**`, `docs/map.md`, `docs/painel.md` (só a parte de teleporte/viagem do editor), `INSTRUCTIONS.md` (seções de navegação, 5.11 e mods de teleporte), `docs/mods.md` (só teleporte), skill `map-system` | `E:/arcantia-targets/ag-nav` | — |
| correcoes | `crates/arcantia-server/src/world/mods.rs` (só `removeEntity`), `tests/mods.rs`, comentários de `map/mod.rs` linhas 1-30, `config/server.example.toml` (só comentários), `docs/{roadmap,mods,painel,mod-runtime,development}.md`, `config/content/README.md`, `.claude/skills/client-mod`, `.claude/hooks/README.md` | `E:/arcantia-targets/ag-fix` | 17985 |
| navegacao | `crates/arcantia-server/src/map/{model,mod}.rs` (só teleporte/waypoint), `world/map/travel.rs` e testes, `crates/arcantia-host/src/map_editor/**` (teleporte/waypoint), `docs/map.md`, `config/mapa/**`, seção de navegação do `INSTRUCTIONS.md` (depois que a área instrucoes terminar) | `E:/arcantia-targets/ag-nav` | 17995 |
| instrucoes | `INSTRUCTIONS.md`, seção sobre ele em `README.md` e `README.pt-BR.md` (só ela), regra "sistema novo ⇒ INSTRUCTIONS.md" em `CLAUDE.md`/`docs/ia.md`/skills, lembrete em `.claude/hooks/remind.mjs` + `test-hooks.mjs` | `E:/arcantia-targets/ag-instr` | 17990 |
| estrutura-ia | `.claude/**` (menos esta pasta, que é do coordenador), `CLAUDE.md` (raiz e por crate), `docs/ia.md`, `docs/development.md`, `tools/dev-game/**`, `README.md` | `E:/arcantia-targets/ag-tools` | 17980 |

Arquivos compartilhados (mudança pequena, avise aqui): `crates/arcantia-server/src/world/mod.rs`,
`crates/arcantia-server/src/lib.rs`, `crates/arcantia-server/src/net/session.rs`, `crates/arcantia-mod/src/runtime/mod.rs`,
`crates/arcantia-mod/src/sync/mod.rs`, `Cargo.toml`, `Cargo.lock`.

## Estado por área

### servidor-mapa
- **Pronto** (falta só validação no jogo): `world/map/` (objetos com ids estáveis, grade, diff de publicação,
  visibilidade com histerese espalhada pelos ticks, portas, baús, teleportes + janela de graça, waypoints, zonas,
  spawns, `player_spawn`), migração 0014 + `MemoryDb`, API de mods `arcantia.map.*` + 6 eventos, `config/mapa`,
  empacotamento (mapa + licenças), docs (`map.md`, `protocol.md` v6, `architecture.md`, `mods.md`, `respawn_point`
  no modelo, README, `config/mapa/README.md`).
- Testes: `cargo test -p arcantia-server -p arcantia-protocol` passando (lib 146, map 7, mods 6, session 11, gameplay 6,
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
- **Pronto (sem commit):** `crates/arcantia-host/src/map_editor/` (lógica pura + UI), aba Mapa, `map_dir` nas
  configurações, `docs/painel.md`. As 15 funcionalidades da tarefa conferidas item por item.
- Compila; `Arc<Host>` funciona entre tarefas (o `tokio::spawn` da importação exige `Send`, e o compilador aceitou).
  `cargo clippy -p arcantia-host --all-targets -- -D warnings` sem avisos; `cargo test -p arcantia-host` **33/33**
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
- Compila; `rustfmt` nos arquivos da área; `cargo test -p arcantia-mod` ok (142 unitários + e2e, inclusive
  `map_e2e`); `cargo sdk-check` ok. Corrigido: `Arc` movido em `UeBridge::new`, campo `class` só usado pelo
  `dev-console`, clippy num teste; `Keep` agora **retira** o nosso pedido de visibilidade
  (`ManagedStateComponent.BP_FinishSettingHiddenPrioritized`, conferido no dump) em vez de forçar "visível".
- Falta: **validação no jogo** (coordenador; roteiro no relatório). Nada aqui foi testado no jogo real.

### desempenho
- Escrito: `sync/interp.rs` (tempo do tick do servidor, Hermite, extrapolação limitada, snap em teleporte/volta,
  `hold_rest`), `sync/playout.rs`, `sync/netsim.rs`, IA com steering em `world/entities.rs`, `world/replication.rs`
  ligado ao tick, `interest::Visibility`, `--metrics-every` no servidor de console, bot novo.
- **Pronto (falta só o jogo real)**: clippy `-D warnings` (mod com e sem `dev-console`, server, bot) e
  `cargo test -p arcantia-mod -p arcantia-server` passando; números e teste de carga em `docs/desempenho.md` (500 bots: tick
  31,5 → 16,2 ms; 200 parados: 52 → 2,7 KiB/s por bot). Interpolação e IA compilam, mas não foram validadas no jogo.
- **Mudanças em arquivos compartilhados** (localizadas):
  - `crates/arcantia-server/src/world/mod.rs`: `pub mod replication`; consts `PLAYERS_PER_DATAGRAM`/`ENTITIES_PER_DATAGRAM`
    viraram `pub use self::replication::{...}`; campo `replication: replication::Replicator`; `send_player_snapshots`
    e `send_entity_states` (sem o parâmetro `full`) reescritas sobre o `Replicator`; em `update_entities`: procura de
    alvo das paradas por `entities::scan_due` (4 Hz), `e.at_rest()` no lugar de `action == Idle` e
    `entities::spread_out(&mut self.entities)` (sem `dt`); em `update_visibility`: as entidades vêm de
    `nearest_within(pos, radius, cap + margem)` filtradas por `interest::sticky_nearest` (margem contra a troca
    das criaturas na borda dos 64, que gerava Spawned/Despawned a cada recálculo).
  - `crates/arcantia-server/src/main.rs`: opção `--metrics-every <s>` (log periódico de `ServerHandle::metrics`).
  - `crates/arcantia-mod/src/sync/mod.rs`: `hold_rest` antes do `push` em `apply_snapshot`.
- **API para o mod-mapa (teleporte):** o `ServerMessage::Teleported` é do personagem **local** e não precisa de nada
  na interpolação. Bonecos remotos trocam de lugar sozinhos: `Track::push` troca na hora (sem deslizar) quando o
  salto passa de `interp::TELEPORT_SPEED` (6000 cm/s, ex.: 4 m num tick) ou quando o jogador volta depois de
  `interp::STALE_SECS` (3 s) sem estados. Para forçar a troca de um remoto/entidade:
  `RemotePlayers::teleported(player_id, state)` (usa `Track::reset_to(instante_na_tela, seq, state)`; os estados
  seguintes precisam de `seq` maior). Nada a chamar no `runtime` por enquanto.
- `tools/arcantia-bot`: `--tokens <arquivo>` (guarda/reusa o token de cada bot e repete o cadastro quando o portal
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
- Limpo: `%TEMP%\claude-arcantia-hooks\teste-*.json` e `demo1.json` (ficou só o arquivo da sessão em uso);
  `.claude/worktrees/` (vazia) removida.
- `test-server.ps1`: `-Port` ≠ 17777 usa pasta própria `%TEMP%\arcantia-teste-<porta>`. Testado com servidor real
  (debug em `E:/arcantia-targets/ag-tools`): `start -Port 17980 -Fresh` → PID 28440, UDP/TCP 17980 + TCP 17981,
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
- Exemplos do manual validados num servidor real (debug em `E:/arcantia-targets/ag-instr`, porta 17990, banco em memória,
  pasta no scratchpad; encerrado pelo PID, porta livre): todos os blocos TOML e JS **extraídos do próprio
  `INSTRUCTIONS.md`** (conteúdo novo + `config/content`, as 9 entradas de mapa + uma porta `portao_da_arena`, e os
  mods `onde`, `premio-do-troll`, `arena`, `carteira`, `caca-pontos` e o filtro de chat) carregaram sem erro nem aviso
  (`mods carregados instalados=6 rodando=6`; mapa publicado com 5 objetos, 2 teleportes, 2 waypoints, 2 zonas, 1
  spawn, 1 regra nativa, 1 nascimento). Com `arcantia-bot`: chat passou pelo filtro; um mod de teste chamando
  `arcantia.mod("carteira").somar` no `playerJoin` registrou "somar devolveu 5 saldo 5" e "evento carteira:mudou Bot 1 5",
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
  `cargo test -p arcantia-server` passando.
- Mudanças em arquivos compartilhados (localizadas): `crates/arcantia-server/src/world/mod.rs` (doc do módulo; `near`
  agora recebe vários pontos e não tem `except`; `player_watchers` novo; envios de `SpellCast`, `Damaged`, `Died`,
  cura e `Respawned`); `world/interest.rs` (`Visibility::watchers` + buffers) e `world/replication.rs`
  (`Replicator::watchers_of`), da área de desempenho, já encerrada.
- Docs fora da minha área, só o trecho dos destinatários: `docs/architecture.md` (Combate autoritativo) e
  `docs/protocol.md` (área de interesse). Feito também: comentário de `interpolation_delay_ms`
  (`handoff/config.rs`) e da porta do portal (`tools/arcantia-bot/src/main.rs`).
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
- **Pronto (sem commit).** `cargo clippy -p arcantia-server -p arcantia-host --all-targets -- -D warnings` limpo (o aviso de
  `entities.rs` não apareceu mais); `cargo test -p arcantia-server -p arcantia-host` passando (host 35, server lib 154, map 7,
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
- Teste: `cargo test -p arcantia-server --lib shipped_example` (`E:/arcantia-targets/ag-nav`): **2 passed** (mapa e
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
  "instrucoes → donos dos docs") resolvidas, menos o `arcantia-bot` (pedido abaixo).
- `removeEntity`: o dono é o **id do mod**, guardado no `Entity::spawn_id` das entidades de mods (antes era o texto
  fixo `"mod"`; nada mais usa esse campo nelas). `ModAction::SpawnEntity` ganhou `owner` e `RemoveEntity` virou
  `{ entity, owner }`; o mundo recusa com "a entidade N foi criada por outro mod: só quem a criou pode removê-la".
  Teste unitário em `world/mods.rs` + integração `only_the_mod_that_spawned_an_entity_removes_it` em `tests/mods.rs`.
- **Mudança pequena fora da área** (servidor-mapa, `src/mods/manager.rs`, 3 pontos): `spawnEntity` e
  `removeEntity` passam `owner: m.id()`, e `remove()` (parada/suspensão) também. Sem isso o mundo não sabe qual mod
  pede (o registro `Running::entities` do manager não é conferido pelo mundo).
- `min` do loot: mantido o comportamento do validador (`min = 0` vale, `max ≥ 1`); o doc foi corrigido.
- Testes (`E:/arcantia-targets/ag-fix`): `cargo test -p arcantia-server` ok (lib 153, admin 4, chat_and_rates 7, gameplay 6,
  map 7, mods 7, session 11); `cargo clippy -p arcantia-server --all-targets -- -D warnings` sem avisos;
  `rustfmt --check` ok nos `.rs` tocados. Nada disso toca o jogo.

### Pedido navegacao → editor (`docs/painel.md`, só texto)
- Linha 92–97 e 121: o inspetor de teleporte/viagem rápida agora tem os grupos **Origem/Alcance/Destino** com
  "📍 origem/destino = posição do jogador"; a viagem rápida tem alça de destino (losango; sem `arrival`, ao lado do
  marcador, arrastar cria); Ao vivo ganhou **Pegar destino** e **Teleportar → para o destino da entrada selecionada**.

## Pedidos entre agentes

(nenhum pendente: todos foram atendidos e juntados)

## Acréscimos ao contrato

- servidor-mapa, `crates/arcantia-server/src/map/mod.rs` (só acréscimos): `MAP_SPAWNED_MAX = 5_000` (soma dos `count`
  dos `[[spawn]]` do mapa) e a validação `reachable`: `teleport.destination`, `waypoint.position`, `zone.respawn` e
  `player_spawn.position` precisam ficar dentro de `validate::WORLD_BOUND` (2.000.000 cm), senão o teleporte seria
  recusado na hora. O editor já recebe esses erros pelo `validate_map`.
