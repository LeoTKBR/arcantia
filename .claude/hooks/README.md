# Hooks do Claude Code neste projeto

Registrados em [`.claude/settings.json`](../settings.json). Todos são scripts Node que leem o JSON do Claude Code no
stdin. Bloqueio = código 2 com o motivo no stderr (o agente vê o motivo e o que fazer); lembrete = `additionalContext`
em stdout.

Vários agentes trabalham ao mesmo tempo **na raiz** ([coordenação](../coordenacao/README.md)): os hooks não podem
bloquear trabalho legítimo de ninguém, e o arquivo pela metade de um agente nunca pode travar outro.

| Hook | Evento | Ferramentas | O que faz |
|---|---|---|---|
| `protect-env.mjs` | PreToolUse | Read, Edit, Write, Grep, Bash, PowerShell... | **Bloqueia** qualquer acesso a `.env` e à pasta de chaves, despejo de variáveis de ambiente e expansão de `*_TOKEN`/`*_SECRET`/`*_API_KEY`/`*_PASSWORD` ([skill env-secrets](../skills/env-secrets/SKILL.md)) |
| `guard.mjs` | PreToolUse | Edit, MultiEdit, Write, NotebookEdit, Bash, PowerShell, Agent, Task, EnterWorktree | **Bloqueia**: editar migração já versionada; escrever em `sdk/headers*/**`, `sdk/dumps/**`, `crates/arcantia-sdk/src/generated.rs`; criar workflows em `.github/workflows`; matar processos pelo nome; `gh pr create`/`gh issue create`; `git push` forçado ou para branch que não seja `main`; git que apaga trabalho de outros agentes; agente em worktree |
| `remind.mjs` | PostToolUse | Edit, MultiEdit, Write | **Lembra** (uma vez por agente por regra) o que acompanha a mudança em arquivos-chave e anota os `.rs` editados para o `check-done` |
| `check-done.mjs` | Stop | — | Se algum `.rs` que **esta sessão** editou está sem `rustfmt`, devolve a vez **uma vez** com o comando e a definição de pronto |
| `state.mjs` | — | — | Não é hook: estado por sessão e por agente usado pelo `remind` e pelo `check-done` |

## Regras de cada hook

### `guard.mjs`

- **Migrações:** `crates/arcantia-server/migrations/*.sql` que já existe no disco **e** está no git (`git ls-files`) não
  se edita. Arquivo novo (próximo número) é livre, inclusive editá-lo antes do primeiro commit. O `README.md` da pasta é
  livre.
- **Somente leitura:** `sdk/headers*/**`, `sdk/dumps/**`, `crates/arcantia-sdk/src/generated.rs` (também estão no `deny` do
  `settings.json`). `sdk/bindings.toml` é livre.
- **Processos:** bloqueia `taskkill /IM` e `/FI` (também `-im`, `//IM` do Git Bash e via `cmd /c`), `Stop-Process -Name`
  / `-ProcessName` (e `spps`, `kill -Name` no PowerShell, inclusive dentro de `powershell -Command "..."`),
  `Get-Process <nome> | Stop-Process` (sem `-Id`), `pkill`, `killall` e `wmic process ... delete/terminate`. Por PID é
  livre: `taskkill /PID`, `Stop-Process -Id`, `kill <pid>`, `python tools/dev-game/hl.py kill <pid>`.
- **Git/GitHub:** bloqueia `gh pr create`, `gh issue create`, `git push` com `--force`, `-f`, `--force-with-lease`,
  `--force-if-includes`, `+refspec`, `--mirror`, `--all`, `--delete`/`-d`, `--prune`, refspec que não termine em `main`
  e `git push` sem destino fora da branch `main`. `git push origin main`, `git push -u origin main` e
  `git push origin HEAD:main` passam, também com redirecionamento (`git push origin main 2>&1 | tail`).
- **Trabalho de outros agentes** (o diretório é um só e quase tudo está sem commit):

  | Bloqueado | Liberado |
  |---|---|
  | `git worktree add` | `git worktree list`, `git worktree prune` |
  | `git stash`, `stash push/save/pop/apply/drop/clear/...`, `stash -u` | `git stash list`, `git stash show` |
  | `git checkout -- <arq>`, `git checkout <ref> -- <arq>`, `git checkout .`, `git checkout <arquivo que existe>`, `git checkout -f`/`--ours`/`--theirs` | `git checkout main` (branch) |
  | `git switch -f`/`--discard-changes` | `git switch main` |
  | `git restore <arq>`, `git restore .`, `--worktree`/`-W` (também com `--staged`) | `git restore --staged <arq>`/`-S` (só o índice) |
  | `git reset --hard`, `git reset --merge` | `git reset <arq>`, `git reset --soft` |
  | `git clean` (`-f`, `-fd`, `-xdf`...) | `git clean -n`/`--dry-run` |
  | ferramenta `Agent`/`Task` com `isolation: "worktree"`; `EnterWorktree` | `Agent` sem `isolation` |

  A mensagem diz o motivo e o que fazer: desfazer só a própria mudança com Edit/Write, ver com `git diff -- <arq>`,
  guardar uma cópia no scratchpad, ou pedir ao coordenador (quadro).
- **Workflows:** bloqueia criar/copiar/gravar em `.github/workflows` (Edit/Write ou `mkdir`, `cp`, `mv`, `New-Item`,
  `Set-Content`, `Out-File`, redirecionamento `>`). Listar, ler e `git rm` passam.
- **Texto não é comando:** antes de conferir, o hook tira os corpos de heredoc (`<<'EOF' ... EOF`, inclusive dentro
  de `$(cat <<'EOF' ...)`), os here-strings do PowerShell (`@' ... '@`) e a mensagem de `-m "..."`/`--message`. Depois
  divide o comando em trechos por `; & | ( ) { }`, quebras de linha e aspas, e só conta o que **começa** um trecho.
  Assim `git commit -m "git stash apaga trabalho"` passa, e `bash -c "git clean -f"` continua bloqueado.

### `remind.mjs`

| Arquivo editado | Lembrete |
|---|---|
| `crates/arcantia-protocol/src/messages.rs`, `world_map.rs` | variante nova só no fim; `PROTOCOL_VERSION`; `docs/protocol.md`; roundtrip/tamanho em `codec.rs`; braço no `runtime` do mod |
| `sdk/bindings.toml` | `cargo sdk-gen` e commit do `generated.rs` |
| `crates/arcantia-mod/src/ue/**`, `crates/arcantia-mod/src/game/ue_bridge/**` | `// SAFETY:`, game thread (≤ 1 ms), `REQUIRED_FUNCTIONS`, nunca destruir atores nativos, validar no jogo real |
| `config/server.example.toml` | validação em `config.rs` + painel `arcantia-host/src/settings.rs` |
| `crates/arcantia-server/src/mods/js/api.js` | `manager.rs` + `ModAction` + `docs/mods.md` |
| `crates/arcantia-server/migrations/*.sql` (novo) | SQL estático, FK com cascata, `MemoryDb`, README das migrações |
| `crates/arcantia-server/src/mods/js/api.js`, `config/content/**`, `crates/arcantia-server/src/content/**`, `crates/arcantia-server/src/map/model.rs`, `crates/arcantia-protocol/src/messages.rs` | atualizar o [`INSTRUCTIONS.md`](../../INSTRUCTIONS.md) se mudou o que o dono pode criar: seção do sistema com exemplo que valida, "Quero fazer X" e "Ainda não é possível" (regra `instructions`; em `api.js` e `messages.rs` vem na mesma mensagem do outro lembrete) |

Cada `.rs` editado (Edit/Write) também é anotado no estado do agente, para o `check-done`.

### Estado (`state.mjs`)

Um arquivo por sessão em `%TEMP%\claude-arcantia-hooks\<sessão>.json` (ou em `ARCANTIA_HOOKS_STATE_DIR`):
`{ "seen": { "<agente>": { "<regra>": true } }, "rs": { "<agente>": ["...arquivo.rs"] } }`. `<agente>` é o
`agent_id` que o Claude Code manda quando o hook dispara dentro de um subagente (`""` = sessão principal). Isso
importa porque os subagentes lançados pelo coordenador têm o **mesmo** `session_id` dele: sem o `agent_id`, um agente
silenciaria o lembrete do outro e o coordenador pararia por causa do arquivo de um subagente. Pode ser apagado a
qualquer hora (só faz um lembrete repetir).

### `check-done.mjs`

Ao parar, roda `rustfmt --check --edition 2024` **só** nos `.rs` que a própria sessão principal editou (lista do
`remind`), não no `git status`. Formatados: libera. Algum com diferença: código 2 com a lista, o comando
`rustfmt --edition 2024 <arquivos>` (não `cargo fmt --all`, que reformataria o trabalho de outros agentes) e os 7
itens da definição de pronto. Sempre libera quando:

- já devolveu a vez nesta parada (`stop_hook_active`): nunca prende em laço;
- o arquivo não compila no `rustfmt` (edição em andamento): só "Diff in" conta;
- não há `session_id`, estado, `.rs` editado, `rustfmt`, ou demorou mais de 50 s.

Subagentes disparam `SubagentStop`, que não está registrado: o `check-done` nunca os para. O coordenador também não
para por arquivo de subagente (estado separado por `agent_id`).

## Testes

```bash
node .claude/hooks/test-hooks.mjs
```

Roda 145 casos (entrada JSON → código de saída e, quando importa, o texto) contra os quatro hooks, com repositórios git
temporários para o `git push` sem destino e para o hook de Stop. O estado dos hooks vai para uma pasta temporária
própria (`ARCANTIA_HOOKS_STATE_DIR`), e tudo é apagado no fim, mesmo se um caso falhar (o teste confere a limpeza): nada
fica em `%TEMP%\claude-arcantia-hooks`. Nenhum segredo é lido: os casos do `protect-env` só citam caminhos.
Resultado em 2026-12-17: **145/145 ok**. Exemplos:

| Entrada | Saída |
|---|---|
| `Edit crates/arcantia-server/migrations/0001_contas.sql` | bloqueado (já no git) |
| `Write crates/arcantia-server/migrations/0999_nova.sql` | liberado |
| `Edit sdk/headers-1613387/Engine_classes.h` · `Edit crates/arcantia-sdk/src/generated.rs` | bloqueado |
| `Write .github/workflows/ci.yml` · `mkdir -p .github/workflows` | bloqueado |
| `taskkill /IM HogwartsLegacy.exe /F` · `cmd //c taskkill //IM x //F` · `Stop-Process -Name x` · `Get-Process x \| Stop-Process` · `pkill -f x` · `killall x` | bloqueado |
| `taskkill /PID 1234 /F` · `Stop-Process -Id 1234` · `Get-Process -Id 1234 \| Stop-Process` · `kill 1234` | liberado |
| `gh pr create ...` · `gh issue create ...` | bloqueado |
| `git push --force origin main` · `git push -f ...` · `git push origin +main` · `git push origin minha-branch` | bloqueado |
| `git push origin main` · `git push -u origin main` · `git push origin HEAD:main` · `git push` (na main) · `git push origin main 2>&1` | liberado |
| `git worktree add ../x` · `git stash` · `git stash pop` · `cargo build; git stash; cargo test` (PowerShell) | bloqueado |
| `git checkout -- lib.rs` · `git checkout .` · `git checkout crates/.../lib.rs` · `git checkout -f main` | bloqueado |
| `git restore lib.rs` · `git restore -SW x` · `git reset --hard` · `cd ... && git reset --hard HEAD~1` · `git clean -fd` · `bash -c "git clean -f"` | bloqueado |
| `git worktree list` · `git stash list` · `git checkout main` · `git restore --staged x` · `git reset --soft HEAD~1` · `git clean -n` · `git diff -- x` | liberado |
| `git commit -m "git stash e git reset --hard ..."` · commit por heredoc, `$(cat <<'EOF')` ou here-string citando esses comandos | liberado |
| `Agent` com `isolation: "worktree"` · `Task` idem · `EnterWorktree` | bloqueado |
| `Agent` sem `isolation` · `CARGO_TARGET_DIR=E:/arcantia-targets/ag-tools CARGO_BUILD_JOBS=2 cargo build ...` | liberado |
| PostToolUse `sdk/bindings.toml` (1ª vez do agente) | `additionalContext` com "rode `cargo sdk-gen`..." |
| PostToolUse do mesmo arquivo (2ª vez do mesmo agente) · outro subagente na mesma sessão | nada · o lembrete dele |
| Stop: sessão A editou `lib.rs` sem formatação | código 2 + "rustfmt --edition 2024 .../lib.rs" |
| Stop: sessão B (não editou) com o mesmo `lib.rs` pela metade · sessão C cujo subagente editou `outro.rs` | liberado |
| Stop: arquivo editado com erro de sintaxe · `stop_hook_active: true` · `lib.rs` já formatado | liberado |
| `Read keys/pixellab.env` · `cat .env` (protect-env) | bloqueado |

## Mudando um hook

1. Edite o `.mjs` e acrescente casos em `test-hooks.mjs` (um que deve passar e um que deve ser bloqueado).
2. `node .claude/hooks/test-hooks.mjs` sem falhas.
3. Pense nos outros agentes: um hook vale para todos, inclusive os que trabalham agora na raiz. Nada de bloquear
   comandos comuns (`cargo`, `git status`, `git diff`, `git push origin main`) nem de parar um agente por arquivo de
   outro.
4. `protect-env.mjs` não se afrouxa: ele protege segredos de um repositório público.
