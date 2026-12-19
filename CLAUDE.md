# ARCANTIA — Hogwarts Legacy Multiplayer

Mod multiplayer para Hogwarts Legacy (Unreal Engine 4.27, nome interno **Phoenix**), escrito em Rust.
Três peças: **servidor dedicado**, **launcher** (interface do jogador) e **mod** (DLL injetada no jogo).
O jogo é single-player: não há replicação nativa no código Phoenix. Toda a sincronização é nossa.

Leia antes de mudanças grandes: [docs/architecture.md](docs/architecture.md), [docs/roadmap.md](docs/roadmap.md).
Guia para agentes de IA (fluxos, skills, validação, erros que não se repetem): [docs/ia.md](docs/ia.md).
Crates com regras próprias têm um `CLAUDE.md` (`arcantia-server`, `arcantia-host`, `arcantia-protocol`, `arcantia-mod`).

## Mapa do repositório

| Caminho | O que é | Plataforma |
|---|---|---|
| `crates/arcantia-protocol` | Mensagens, codec (postcard), validação, ticket do launcher, `world_map.rs` (tipos do mapa). **Puro, sem IO.** | todas |
| `crates/arcantia-net` | Transporte QUIC (quinn), TLS com fingerprint, stream de controle, cliente | todas |
| `crates/arcantia-server` | Servidor (lib + bin console): `net/` (portal de contas TCP, sessão QUIC, `reach/`: portas no roteador, IP público e teste do endereço), `world/` (ator, área de interesse, combate, criaturas/IA, economia, relógio, saves, progressão e rates, chat, `map`: mapa publicado, portas, viagem, zonas), `map/` (formato e leitura da pasta `mapa/`: [docs/map.md](docs/map.md)), `mods/` (scripts QuickJS do dono, em thread própria: [docs/mods.md](docs/mods.md)), `db/` (MySQL/memória, um arquivo por domínio), `security/`, `content/`, `host.rs`, `admin.rs` (moderação/convites) | todas |
| `crates/arcantia-host` | Painel gráfico do servidor (egui) sobre `arcantia_server::host::Host`: jogadores, moderação, mods, métricas, configurações, editor de mapa (`map_editor/`) ([docs/painel.md](docs/painel.md)) | Windows (compila em todas) |
| `crates/arcantia-ui` | Tema bruxo, artes embutidas (`assets/ui`) e widgets do launcher e do painel | todas |
| `crates/arcantia-sdk` | Tipagens do jogo: `ue.rs` (núcleo UE escrito à mão) + `generated.rs` (gerado) | todas |
| `crates/arcantia-mod` | DLL injetada: `handoff/` (ticket, status, config), `runtime/` (orquestração, bootstrap, rede, reconexão), `sync/` (bonecos, entidades, feitiços, relógio, mapa), `hud/`, `game/` (`GameBridge`; `ue_bridge/` é a única ponte com o jogo, inclusive `ue_bridge/map`), `ue/` | Windows (lógica pura testável em todas) |
| `crates/arcantia-launcher` | GUI egui: `ui/` (servidores, conta, personagem, jogar) e `platform/` (detectar jogo, abrir pela loja, injetar) | Windows |
| `crates/arcantia-server/migrations` | Migrações SQL numeradas (nunca edite uma já aplicada) | — |
| `tools/sdk-gen` | Lê `sdk/headers-1613387` → gera `arcantia-sdk/src/generated.rs`; comandos `inspect`/`find` | todas |
| `tools/arcantia-bot` | Jogadores falsos andando em círculo (testes sem o jogo) | todas |
| `tools/dev-game` | Scripts de teste no jogo real: servidor de teste, launcher em CLI, console dev, teclas, captura de tela, backup de saves ([README](tools/dev-game/README.md)) | Windows |
| `tools/secrets`, `tools/assets` | Wrappers que carregam chaves de `keys/` no processo filho; geração de artes no Pixellab | Node |
| `assets/` | Artes aprovadas: `ui/*.png` (embutidas), `icons/*.ico` (ícones dos `.exe`), `pixellab/assets.json` | — |
| `config/` | `server.example.toml` (modelo comentado) e `content/` (criaturas, NPCs, itens, feitiços, spawns + README) e `mods/` (exemplos de mod, nossos); `mapa/` (exemplo de mapa, quando houver) | — |
| `packaging/` | LEIA-ME e scripts copiados pelo `build.bat` (Windows, CRLF) e pelo `build.sh` (`server-linux/`, LF) | — |
| `sdk/headers-1613387` | Dump em uso, gerado por nós no jogo real (2.757 headers). **Somente leitura.** | — |
| `sdk/headers` | Dump antigo, para consulta (7.380 headers; `--headers sdk/headers`). **Somente leitura.** | — |
| `sdk/dumps` | GNames/GObjects (~230 MB, fora do git). **Somente leitura.** | — |
| `sdk/bindings.toml` | Lista de tipos do dump expostos ao Rust | — |
| `docs/` | Arquitetura, protocolo, mapa, painel, mods do servidor, runtime do mod, SDK, desempenho, guia de IA, roadmap, ADRs | — |
| `.claude/` | `skills/` (receitas por tarefa), `hooks/` (travas e lembretes, com testes), `settings.json`, `coordenacao/` (quadro e tarefas dos agentes em paralelo) | — |

Grafo de dependências (não crie ciclos nem atalhos):
`protocol ← net ← {server, mod, launcher, bot}` · `server ← host` · `ui ← {host, launcher}` · `sdk ← mod` ·
`sdk-gen` não depende de nenhum crate interno.
O **servidor nunca depende de `arcantia-sdk`** (não conhece a memória do jogo) **nem de `arcantia-ui`** (roda sem interface).

## Comandos

```bash
cargo build                         # membros padrão (sem mod/launcher)
cargo build --workspace             # tudo
cargo test -p <crate>               # testes do crate alterado (ver "Testes")
cargo clippy -p <crate> --all-targets -- -D warnings
cargo ci-check                      # lint do workspace inteiro (só em mudança ampla ou release)
cargo fmt --all
cargo sdk-gen                       # regenera crates/arcantia-sdk/src/generated.rs
cargo sdk-check                     # falha se generated.rs estiver desatualizado
cargo sdk-inspect Biped_Player      # classe + cadeia de herança com offsets
cargo run -p arcantia-sdk-gen -- find "Wand" --members   # busca em nomes de tipos, campos e funções
cargo run -p arcantia-server -- --config config/server.example.toml   # servidor (console)
cargo run -p arcantia-host -- --config config/server.example.toml     # painel do servidor
cargo run -p arcantia-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
cargo build-client                  # release de arcantia_mod.dll + arcantia-launcher.exe
build.bat [--check] [--no-zip] [--no-mysql]   # release + builds\launcher, builds\server, builds\*.zip
build.bat --mysql-only --mysql-cache <dir>    # só baixa/confere/enxuga o MySQL (teste de máquina limpa)
sh ./build.sh                       # Linux: builds/server-linux + tarball (servidor de console)
ARCANTIA_TEST_MYSQL_URL=mysql://... cargo test -p arcantia-server   # testes do banco contra MySQL real
ARCANTIA_TEST_MANAGED_MYSQL=1 cargo test -p arcantia-server managed  # MySQL gerenciado (sobe/desliga o mysqld)
```

`build.bat` é o empacotamento oficial. Binário novo que deve ser distribuído entra na seção "Pacotes" do
script (launcher ou servidor) e no `LEIA-ME.txt` correspondente em `packaging/`. O script **nunca** pode
sobrescrever `builds\server\data`, `server.toml`, `content\`, `mods\` ou `mapa\` do dono (os exemplos vão só para
`modelos\`). Detalhes: skill `release-build`.

## Definição de pronto (obrigatório antes de dizer que terminou)

1. `cargo fmt --all` aplicado.
2. `cargo clippy -p <crate> --all-targets -- -D warnings` sem avisos nos crates alterados.
3. Testes dos crates alterados, e dos que dependem do que mudou, passando (seção **Testes**).
4. Se mexeu em `sdk/bindings.toml` ou em `tools/sdk-gen`: `cargo sdk-gen` e commit do `generated.rs` junto.
5. Se mudou o protocolo: regras da seção **Protocolo** abaixo cumpridas.
6. Documentação afetada atualizada (`docs/`, este arquivo, `README.md`).
7. Código que só roda dentro do jogo **não pode ser declarado "funcionando"** sem teste no jogo real: diga
   explicitamente "compila, mas não foi validado no jogo".
8. Sistema novo, ou mudança no que o dono pode criar ou customizar (`content/`, `mapa/`, `server.toml`, painel, API
   `arcantia.*`, mensagem servidor→cliente): [INSTRUCTIONS.md](INSTRUCTIONS.md) atualizado (seção certa, exemplo que
   valida, tabela "Quero fazer X" e "Ainda não é possível").

## Testes: locais e objetivos

- **Sem CI.** O GitHub Actions está desativado por decisão do dono: não crie workflows nem dependa deles. Tudo é
  validado localmente, antes do commit.
- **Teste só o que mudou e o que depende disso.** Mexeu em um crate: rode os testes dele. Mudou algo que outros
  crates usam (protocolo, `arcantia-net`): rode também os deles. `--workspace` só em mudança ampla ou antes de release.
- Rode uma vez, depois da última edição. Documentação, artes e textos não pedem testes de código.
- **Teste novo só quando prova um comportamento novo ou evita a volta de um erro real.** Nada de testar getter,
  constante, biblioteca de terceiros ou código que não foi alterado.
- O que depende do jogo se valida **no jogo**, com servidor de teste próprio e banco em memória (passo a passo em
  [docs/mod-runtime.md](docs/mod-runtime.md#como-testar); scripts em `tools/dev-game`, skill `game-testing`). Só
  abra o jogo quando o dono pedir, com backup dos saves antes. Nunca deixe o caminho do jogo fixo no código: cada
  pessoa o instala em um lugar, e o launcher o procura ou pergunta.

## Git

- Todo trabalho vai **direto na `main`**: sem branches permanentes, pull requests, issues ou milestones.

## Convenções

- **Idioma:** identificadores em inglês; comentários, docs, logs, mensagens de erro e UI em **português (pt-BR)**.
- Edition 2024, MSRV em `Cargo.toml`. Dependências novas vão em `[workspace.dependencies]` e os crates usam
  `dep.workspace = true`. Todo crate tem `[lints] workspace = true`.
- Erros: `thiserror` em bibliotecas (`arcantia-protocol`, `arcantia-net`), `anyhow` em binários e no mod.
- Logs com `tracing` (campos estruturados: `info!(player_id, "...")`). Nada de `println!` fora de CLIs.
- Sem `unwrap()`/`expect()` em código de produção (lint ativo); em testes é permitido.
- Testes unitários ao lado do código (`#[cfg(test)]`); testes de integração em `crates/*/tests/`.
- Toda lógica nova que não toca a memória do jogo deve ser **pura e testada** (ex.: `sync/interp.rs`,
  `scan.rs`, `game::classify_movement`). Mantenha a parte `unsafe` fina.
- Commits: Conventional Commits em pt-BR (`feat(server): ...`, `fix(mod): ...`, `docs: ...`).

## Regras de arquitetura

- **Servidor é a autoridade.** Revalide tudo que vem do cliente (`arcantia_protocol::validate`). Nunca confie em
  posição, velocidade, apelido ou texto de chat do cliente.
- **Servidor é a fonte de verdade.** Conta, personagem, visual, posição, XP e regras vêm do banco do servidor; o
  cliente só executa. O mod nunca decide progresso, dano ou abate, apenas relata para o servidor validar.
- **Mundo público único**, sem salas nem "lobby" (o canal TCP de cadastro/login é o **portal de contas**).
  Escala para 1000+ jogadores: estado por tick passa pela área de interesse (`world/interest.rs`); mensagens de
  controle precisam caber em `MAX_FRAME_SIZE` e não podem lotar a fila de saída (`OUTBOUND_CAPACITY`).
- **Mundo do servidor = ator.** Estado só em `world/`, alterado via `WorldCmd`. Não adicione `Mutex` em estado
  de jogo; adicione um comando. IO de banco fica fora do ator (`PersistCmd` → `persist_loop`).
- **Mods do servidor** (`crates/arcantia-server/src/mods`, [docs/mods.md](docs/mods.md)): o mundo nunca espera um mod
  (eventos por `try_send`, pedidos por `WorldCmd::Mod`). Função nova na API `arcantia` = `js/api.js` + operação em
  `manager.rs` (com permissão, se muda algo) + `ModAction` conferido em `world/mods.rs` + docs. Script não ganha
  disco, rede nem processo, e nunca recebe IP, e-mail ou token. A camada compatível (`js/compat.js`) é escrita do
  zero: **nunca** copie código, comentários ou tipagens de terceiros, nem ponha recursos deles no repositório.
- **Banco:** migração nova = arquivo novo em `crates/arcantia-server/migrations` (nunca edite uma aplicada, nem
  comentários); SQL estático (sqlx 0.9); equivalente em `MemoryDb`; dado sensível cifrado ou com hash
  (ver `migrations/README.md`).
- **Configuração do dono** em TOML (`server.toml`, `content/`), validada ao iniciar, com comentários em pt-BR
  no modelo `config/server.example.toml`. Opção nova ⇒ modelo + validação + painel (`arcantia-host/src/settings.rs`).
- **Interfaces** (launcher e painel) usam `arcantia-ui` (tema, artes, widgets). Arte nova: Pixellab →
  `assets/generated/` → revisão → `assets/ui/`. Sem nomes, brasões ou logos oficiais da franquia.
- **Canais de rede:** eventos que não podem se perder (entrar/sair, chat, feitiço lançado) → stream de controle
  (`ServerMessage`/`ClientMessage`). Estado contínuo (posição a cada tick) → datagrama (`*Datagram`).
  Datagramas precisam caber em ~1200 bytes (há teste em `codec.rs`).
- **`select!` + stream de controle:** `ControlRecv::recv` **não é cancel-safe**. Dentro de `tokio::select!` use
  `ControlRecv::spawn_reader()` e leia do canal.
- **Mapa do servidor** (`arcantia-server/src/map`, `world/map`, editor no painel, `sync/map` no mod): o servidor é a
  fonte de verdade de objetos, portas, teleportes, zonas e regras sobre o que é nativo; o mod só aplica. Atores
  nativos do jogo **nunca são destruídos**: só escondidos ou deixados atravessáveis.
- **Mod:** o acesso ao jogo passa pelo trait `game::GameBridge`. `runtime`/`sync` não podem chamar `ue::*`
  diretamente. Regras de `unsafe` e game thread estão em `crates/arcantia-mod/CLAUDE.md`.

## Protocolo (`crates/arcantia-protocol`)

- postcard codifica enums pelo índice da variante: **reordenar, remover ou alterar campos quebra a compatibilidade**.
- Mudança incompatível ⇒ incrementar `PROTOCOL_VERSION`, atualizar `docs/protocol.md` e os testes de roundtrip.
- Variantes novas vão sempre **no final** do enum.
- Tipos do protocolo são próprios (`Vec3`, `House`...). Não exponha tipos de `arcantia-sdk` no protocolo.

## SDK do jogo (`sdk/` e `crates/arcantia-sdk`)

- `sdk/headers-*/**`, `sdk/headers/**` e `sdk/dumps/**` são **somente leitura**: nunca edite, reformate nem "corrija" esses arquivos.
- `crates/arcantia-sdk/src/generated.rs` é **gerado**: nunca edite à mão. Mude `sdk/bindings.toml` (ou o gerador)
  e rode `cargo sdk-gen`.
- Antes de usar um campo/função do jogo, confirme no dump: `cargo sdk-inspect <Classe>` ou
  `cargo run -p arcantia-sdk-gen -- find <regex> --members`. Não invente nomes nem offsets.
- **Os endereços `@ game+0x...` do dump não são confiáveis** (o próprio dump avisa). Funções são localizadas por
  **nome** em runtime (`FunctionRef::full_name` → `Engine::find_function`). Nunca chame um endereço do dump.
- Offsets valem para a versão do jogo do dump. Prefira resolver via reflexão em runtime quando possível
  (`arcantia_sdk::ue::reflection`).
- Inclua em `bindings.toml` apenas o que o código usa, com um comentário dizendo para quê.
- Buscas no dump bruto: use `Grep` com `glob: "*.h"` em `sdk/headers-1613387`; os dumps em `sdk/dumps` têm ~50 MB cada,
  então nunca os leia inteiros (use Grep com padrão específico e `head_limit`).

## Skills e hooks (`.claude/`)

Antes de começar, carregue a skill da tarefa (`.claude/skills/<nome>/SKILL.md`):

| Skill | Quando |
|---|---|
| `client-mod` | Mexer na DLL: função nova do jogo, `GameBridge`, `ue_bridge`, travas, população, HUD |
| `server-to-client-system` | Sistema novo em que o servidor decide e o cliente aplica (do protocolo ao jogo) |
| `map-system` | Mapa do servidor: formato `mapa/`, editor do painel, regras nativas, aplicação no mod |
| `protocol-change` | Qualquer mudança em `arcantia-protocol` (mensagens, datagramas, versão) |
| `server-content` | Criaturas, NPCs, itens, feitiços e spawns em `content/` |
| `server-mods` | API `arcantia` dos scripts do dono (QuickJS), permissões, `compat.js` |
| `server-db` | Tabela, coluna, migração, `MemoryDb`, dado sensível |
| `sdk-dump` | Achar classe/campo/função do jogo, `bindings.toml`, `sdk-gen` |
| `game-testing` | Validar no jogo real com `tools/dev-game` (servidor de teste, saves, console) |
| `performance` | Orçamento por tick, área de interesse, fila de saída, medir com `arcantia-bot` |
| `release-build` | `build.bat`/`build.sh`, pacotes, `LEIA-ME`, o que nunca sobrescrever |
| `env-secrets` | Qualquer chave, token ou arquivo de segredo |
| `parallel-agents` | Coordenar vários agentes ao mesmo tempo na raiz: áreas, tarefas, quadro, juntar e commitar |

Hooks ativos (`.claude/settings.json`; regras e testes em [.claude/hooks/README.md](.claude/hooks/README.md)):
`protect-env` (segredos); `guard` (bloqueia editar migração que já está no git, escrever em `sdk/headers*`,
`sdk/dumps` ou `generated.rs`, criar workflow, matar processo pelo nome, `git push` forçado ou fora da `main`,
`gh pr create`/`gh issue create`, e o que apaga trabalho de outros agentes: `git worktree add`, `git stash`,
`git checkout -- <arq>`/`.`, `git restore`, `git reset --hard`, `git clean`, agente com `isolation: "worktree"`);
`remind` (lembrete depois de editar protocolo, `bindings.toml`, `ue/`/`ue_bridge/`, `server.example.toml`, `api.js`
ou migração); `check-done` (ao encerrar, aponta os `.rs` que **a própria sessão** editou e deixou sem `rustfmt`).
Bloqueio de hook não se contorna: mude a abordagem ou pergunte ao dono.

## Agentes em paralelo

Vários agentes podem trabalhar ao mesmo tempo. Regras completas: [.claude/coordenacao/README.md](.claude/coordenacao/README.md);
receita do coordenador: skill `parallel-agents`.

- **Todos trabalham na raiz do repositório**, na `main`. Nunca `git worktree`, cópia da pasta, branch nem agente com
  `isolation: "worktree"` (subagente em worktree não pode ser retomado depois que o worktree some).
- Cada agente tem uma **área** com dono de arquivos, registrada no quadro
  ([.claude/coordenacao/quadro.md](.claude/coordenacao/quadro.md)), e uma tarefa em `.claude/coordenacao/tarefas/<area>.md`.
  Edita só a sua área; precisa de arquivo de outro, pede no quadro. Contratos (protocolo, formatos, traits) são do
  coordenador e só recebem acréscimos.
- **Pasta de compilação própria** fora do repositório e poucos núcleos: `CARGO_TARGET_DIR=E:/arcantia-targets/ag-<area>`,
  `CARGO_BUILD_JOBS=2`. Servidor de teste em porta própria (`test-server.ps1 -Port <porta>`), encerrado pelo PID.
- `rustfmt --edition 2024 <seus arquivos>`, não `cargo fmt --all` (reformataria o que outro está editando).
  Compilação quebrada em arquivo de outra área: anote no quadro e tente depois; não conserte o arquivo do outro.
- **Agentes não fazem commit nem push**, e nunca `git stash`, `git reset --hard`, `git checkout -- <arq>`,
  `git restore` ou `git clean` (o hook bloqueia). O coordenador junta, roda a definição de pronto, faz os commits
  por área na `main` e o push.
- Ao terminar: atualize sua seção do quadro e entregue o relatório (arquivos, decisões, testes com resultado, o que
  só se valida no jogo).

## Segredos (.env) — regra absoluta

- **Nunca leia, imprima, copie ou "confira" os valores de arquivos `.env`** nem de nada em `keys/`.
  Segredos ficam só em `keys/<serviço>.env` (fora do git — o repositório remoto é **público**).
- Um hook (`.claude/hooks/protect-env.mjs`) bloqueia esses acessos; não tente contorná-lo.
- Para usar uma chave, siga a skill [`.claude/skills/env-secrets/SKILL.md`](.claude/skills/env-secrets/SKILL.md):
  wrappers em `tools/secrets/` carregam a chave direto no processo filho (ex.: MCP `pixellab` em `.mcp.json`).

## Segurança e legal

- Não adicione ao repositório arquivos do jogo (executáveis, `.pak`, assets, áudio) nem dumps de memória.
- Não implemente nada que contorne DRM, que afete o modo online/lojas do jogo ou que distribua conteúdo pago.
- Sem telemetria. Nenhum dado do jogador sai da máquina, exceto para o servidor escolhido por ele.
- `CertVerification::InsecureAcceptAny` é só para desenvolvimento: não o torne padrão em lugar nenhum.
