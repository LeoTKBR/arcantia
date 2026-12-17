# HLMP — Hogwarts Legacy Multiplayer

Mod multiplayer para Hogwarts Legacy (Unreal Engine 4.27, nome interno **Phoenix**), escrito em Rust.
Três peças: **servidor dedicado**, **launcher** (interface do jogador) e **mod** (DLL injetada no jogo).
O jogo é single-player: não há replicação nativa no código Phoenix. Toda a sincronização é nossa.

Leia antes de mudanças grandes: [docs/architecture.md](docs/architecture.md), [docs/roadmap.md](docs/roadmap.md).

## Mapa do repositório

| Caminho | O que é | Plataforma |
|---|---|---|
| `crates/hlmp-protocol` | Mensagens, codec (postcard), validação, ticket do launcher. **Puro, sem IO.** | todas |
| `crates/hlmp-net` | Transporte QUIC (quinn), TLS com fingerprint, stream de controle, cliente | todas |
| `crates/hlmp-server` | Servidor (lib + bin console): `net/` (portal de contas TCP, sessão QUIC, `reach/`: portas no roteador, IP público e teste do endereço), `world/` (ator, área de interesse, combate, criaturas/IA, economia, relógio, saves, progressão e rates, chat), `mods/` (scripts QuickJS do dono, em thread própria: [docs/mods.md](docs/mods.md)), `db/` (MySQL/memória, um arquivo por domínio), `security/`, `content/`, `host.rs`, `admin.rs` (moderação/convites) | todas |
| `crates/hlmp-host` | Painel gráfico do servidor (egui) sobre `hlmp_server::host::Host`: jogadores, moderação, mods, métricas, configurações ([docs/painel.md](docs/painel.md)) | Windows (compila em todas) |
| `crates/hlmp-ui` | Tema bruxo, artes embutidas (`assets/ui`) e widgets do launcher e do painel | todas |
| `crates/hlmp-sdk` | Tipagens do jogo: `ue.rs` (núcleo UE escrito à mão) + `generated.rs` (gerado) | todas |
| `crates/hlmp-mod` | DLL injetada: `handoff/` (ticket, status, config), `runtime/` (orquestração, bootstrap, rede, reconexão), `sync/` (bonecos, entidades, feitiços, relógio), `hud/`, `game/`, `ue/` | Windows (lógica pura testável em todas) |
| `crates/hlmp-launcher` | GUI egui: `ui/` (servidores, conta, personagem, jogar) e `platform/` (detectar jogo, abrir pela loja, injetar) | Windows |
| `crates/hlmp-server/migrations` | Migrações SQL numeradas (nunca edite uma já aplicada) | — |
| `tools/sdk-gen` | Lê `sdk/headers-1613387` → gera `hlmp-sdk/src/generated.rs`; comandos `inspect`/`find` | todas |
| `tools/hlmp-bot` | Jogadores falsos andando em círculo (testes sem o jogo) | todas |
| `tools/secrets`, `tools/assets` | Wrappers que carregam chaves de `keys/` no processo filho; geração de artes no Pixellab | Node |
| `assets/` | Artes aprovadas: `ui/*.png` (embutidas), `icons/*.ico` (ícones dos `.exe`), `pixellab/assets.json` | — |
| `config/` | `server.example.toml` (modelo comentado) e `content/` (criaturas, NPCs, itens, feitiços, spawns + README) e `mods/` (exemplos de mod, nossos) | — |
| `packaging/` | LEIA-ME e scripts copiados pelo `build.bat` (Windows, CRLF) e pelo `build.sh` (`server-linux/`, LF) | — |
| `sdk/headers-1613387` | Dump em uso, gerado por nós no jogo real (2.757 headers). **Somente leitura.** | — |
| `sdk/headers` | Dump antigo, para consulta (7.380 headers; `--headers sdk/headers`). **Somente leitura.** | — |
| `sdk/dumps` | GNames/GObjects (~230 MB, fora do git). **Somente leitura.** | — |
| `sdk/bindings.toml` | Lista de tipos do dump expostos ao Rust | — |
| `docs/` | Arquitetura, protocolo, mods do servidor, runtime do mod, SDK, roadmap, ADRs | — |

Grafo de dependências (não crie ciclos nem atalhos):
`protocol ← net ← {server, mod, launcher, bot}` · `server ← host` · `ui ← {host, launcher}` · `sdk ← mod` ·
`sdk-gen` não depende de nenhum crate interno.
O **servidor nunca depende de `hlmp-sdk`** (não conhece a memória do jogo) **nem de `hlmp-ui`** (roda sem interface).

## Comandos

```bash
cargo build                         # membros padrão (sem mod/launcher)
cargo build --workspace             # tudo
cargo test -p <crate>               # testes do crate alterado (ver "Testes")
cargo clippy -p <crate> --all-targets -- -D warnings
cargo ci-check                      # lint do workspace inteiro (só em mudança ampla ou release)
cargo fmt --all
cargo sdk-gen                       # regenera crates/hlmp-sdk/src/generated.rs
cargo sdk-check                     # falha se generated.rs estiver desatualizado
cargo sdk-inspect Biped_Player      # classe + cadeia de herança com offsets
cargo run -p sdk-gen -- find "Wand" --members   # busca em nomes de tipos, campos e funções
cargo run -p hlmp-server -- --config config/server.example.toml   # servidor (console)
cargo run -p hlmp-host -- --config config/server.example.toml     # painel do servidor
cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
cargo build-client                  # release de hlmp_mod.dll + hlmp-launcher.exe
build.bat [--check] [--no-zip] [--no-mysql]   # release + builds\launcher, builds\server, builds\*.zip
build.bat --mysql-only --mysql-cache <dir>    # só baixa/confere/enxuga o MySQL (teste de máquina limpa)
sh ./build.sh                       # Linux: builds/server-linux + tarball (servidor de console)
HLMP_TEST_MYSQL_URL=mysql://... cargo test -p hlmp-server   # testes do banco contra MySQL real
HLMP_TEST_MANAGED_MYSQL=1 cargo test -p hlmp-server managed  # MySQL gerenciado (sobe/desliga o mysqld)
```

`build.bat` é o empacotamento oficial. Binário novo que deve ser distribuído entra na seção "Pacotes" do
script (launcher ou servidor) e no `LEIA-ME.txt` correspondente em `packaging/`. O script **nunca** pode
sobrescrever `builds\server\data`, `server.toml`, `content\` ou `mods\` do dono (os exemplos de mod vão só para
`modelos\mods`).

## Definição de pronto (obrigatório antes de dizer que terminou)

1. `cargo fmt --all` aplicado.
2. `cargo clippy -p <crate> --all-targets -- -D warnings` sem avisos nos crates alterados.
3. Testes dos crates alterados, e dos que dependem do que mudou, passando (seção **Testes**).
4. Se mexeu em `sdk/bindings.toml` ou em `tools/sdk-gen`: `cargo sdk-gen` e commit do `generated.rs` junto.
5. Se mudou o protocolo: regras da seção **Protocolo** abaixo cumpridas.
6. Documentação afetada atualizada (`docs/`, este arquivo, `README.md`).
7. Código que só roda dentro do jogo **não pode ser declarado "funcionando"** sem teste no jogo real: diga
   explicitamente "compila, mas não foi validado no jogo".

## Testes: locais e objetivos

- **Sem CI.** O GitHub Actions está desativado por decisão do dono: não crie workflows nem dependa deles. Tudo é
  validado localmente, antes do commit.
- **Teste só o que mudou e o que depende disso.** Mexeu em um crate: rode os testes dele. Mudou algo que outros
  crates usam (protocolo, `hlmp-net`): rode também os deles. `--workspace` só em mudança ampla ou antes de release.
- Rode uma vez, depois da última edição. Documentação, artes e textos não pedem testes de código.
- **Teste novo só quando prova um comportamento novo ou evita a volta de um erro real.** Nada de testar getter,
  constante, biblioteca de terceiros ou código que não foi alterado.
- O que depende do jogo se valida **no jogo**, com servidor de teste próprio e banco em memória (passo a passo em
  [docs/mod-runtime.md](docs/mod-runtime.md#como-testar)). Nunca deixe o caminho do jogo fixo no código: cada pessoa
  o instala em um lugar, e o launcher o procura ou pergunta.

## Git

- Todo trabalho vai **direto na `main`**: sem branches permanentes, pull requests, issues ou milestones.

## Convenções

- **Idioma:** identificadores em inglês; comentários, docs, logs, mensagens de erro e UI em **português (pt-BR)**.
- Edition 2024, MSRV em `Cargo.toml`. Dependências novas vão em `[workspace.dependencies]` e os crates usam
  `dep.workspace = true`. Todo crate tem `[lints] workspace = true`.
- Erros: `thiserror` em bibliotecas (`hlmp-protocol`, `hlmp-net`), `anyhow` em binários e no mod.
- Logs com `tracing` (campos estruturados: `info!(player_id, "...")`). Nada de `println!` fora de CLIs.
- Sem `unwrap()`/`expect()` em código de produção (lint ativo); em testes é permitido.
- Testes unitários ao lado do código (`#[cfg(test)]`); testes de integração em `crates/*/tests/`.
- Toda lógica nova que não toca a memória do jogo deve ser **pura e testada** (ex.: `sync/interp.rs`,
  `scan.rs`, `game::classify_movement`). Mantenha a parte `unsafe` fina.
- Commits: Conventional Commits em pt-BR (`feat(server): ...`, `fix(mod): ...`, `docs: ...`).

## Regras de arquitetura

- **Servidor é a autoridade.** Revalide tudo que vem do cliente (`hlmp_protocol::validate`). Nunca confie em
  posição, velocidade, apelido ou texto de chat do cliente.
- **Servidor é a fonte de verdade.** Conta, personagem, visual, posição, XP e regras vêm do banco do servidor; o
  cliente só executa. O mod nunca decide progresso, dano ou abate, apenas relata para o servidor validar.
- **Mundo público único**, sem salas nem "lobby" (o canal TCP de cadastro/login é o **portal de contas**).
  Escala para 1000+ jogadores: estado por tick passa pela área de interesse (`world/interest.rs`); mensagens de
  controle precisam caber em `MAX_FRAME_SIZE` e não podem lotar a fila de saída (`OUTBOUND_CAPACITY`).
- **Mundo do servidor = ator.** Estado só em `world/`, alterado via `WorldCmd`. Não adicione `Mutex` em estado
  de jogo; adicione um comando. IO de banco fica fora do ator (`PersistCmd` → `persist_loop`).
- **Mods do servidor** (`crates/hlmp-server/src/mods`, [docs/mods.md](docs/mods.md)): o mundo nunca espera um mod
  (eventos por `try_send`, pedidos por `WorldCmd::Mod`). Função nova na API `hlmp` = `js/api.js` + operação em
  `manager.rs` (com permissão, se muda algo) + `ModAction` conferido em `world/mods.rs` + docs. Script não ganha
  disco, rede nem processo, e nunca recebe IP, e-mail ou token. A camada compatível (`js/compat.js`) é escrita do
  zero: **nunca** copie código, comentários ou tipagens de terceiros, nem ponha recursos deles no repositório.
- **Banco:** migração nova = arquivo novo em `crates/hlmp-server/migrations` (nunca edite uma aplicada, nem
  comentários); SQL estático (sqlx 0.9); equivalente em `MemoryDb`; dado sensível cifrado ou com hash
  (ver `migrations/README.md`).
- **Configuração do dono** em TOML (`server.toml`, `content/`), validada ao iniciar, com comentários em pt-BR
  no modelo `config/server.example.toml`. Opção nova ⇒ modelo + validação + painel (`hlmp-host/src/settings.rs`).
- **Interfaces** (launcher e painel) usam `hlmp-ui` (tema, artes, widgets). Arte nova: Pixellab →
  `assets/generated/` → revisão → `assets/ui/`. Sem nomes, brasões ou logos oficiais da franquia.
- **Canais de rede:** eventos que não podem se perder (entrar/sair, chat, feitiço lançado) → stream de controle
  (`ServerMessage`/`ClientMessage`). Estado contínuo (posição a cada tick) → datagrama (`*Datagram`).
  Datagramas precisam caber em ~1200 bytes (há teste em `codec.rs`).
- **`select!` + stream de controle:** `ControlRecv::recv` **não é cancel-safe**. Dentro de `tokio::select!` use
  `ControlRecv::spawn_reader()` e leia do canal.
- **Mod:** o acesso ao jogo passa pelo trait `game::GameBridge`. `runtime`/`sync` não podem chamar `ue::*`
  diretamente. Regras de `unsafe` e game thread estão em `crates/hlmp-mod/CLAUDE.md`.

## Protocolo (`crates/hlmp-protocol`)

- postcard codifica enums pelo índice da variante: **reordenar, remover ou alterar campos quebra a compatibilidade**.
- Mudança incompatível ⇒ incrementar `PROTOCOL_VERSION`, atualizar `docs/protocol.md` e os testes de roundtrip.
- Variantes novas vão sempre **no final** do enum.
- Tipos do protocolo são próprios (`Vec3`, `House`...). Não exponha tipos de `hlmp-sdk` no protocolo.

## SDK do jogo (`sdk/` e `crates/hlmp-sdk`)

- `sdk/headers-*/**`, `sdk/headers/**` e `sdk/dumps/**` são **somente leitura**: nunca edite, reformate nem "corrija" esses arquivos.
- `crates/hlmp-sdk/src/generated.rs` é **gerado**: nunca edite à mão. Mude `sdk/bindings.toml` (ou o gerador)
  e rode `cargo sdk-gen`.
- Antes de usar um campo/função do jogo, confirme no dump: `cargo sdk-inspect <Classe>` ou
  `cargo run -p sdk-gen -- find <regex> --members`. Não invente nomes nem offsets.
- **Os endereços `@ game+0x...` do dump não são confiáveis** (o próprio dump avisa). Funções são localizadas por
  **nome** em runtime (`FunctionRef::full_name` → `Engine::find_function`). Nunca chame um endereço do dump.
- Offsets valem para a versão do jogo do dump. Prefira resolver via reflexão em runtime quando possível
  (`hlmp_sdk::ue::reflection`).
- Inclua em `bindings.toml` apenas o que o código usa, com um comentário dizendo para quê.
- Buscas no dump bruto: use `Grep` com `glob: "*.h"` em `sdk/headers-1613387`; os dumps em `sdk/dumps` têm ~50 MB cada,
  então nunca os leia inteiros (use Grep com padrão específico e `head_limit`).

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
