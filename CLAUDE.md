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
| `crates/hlmp-server` | Servidor dedicado (lib + bin). Mundo = ator único, sem locks | todas |
| `crates/hlmp-sdk` | Tipagens do jogo: `ue.rs` (núcleo UE escrito à mão) + `generated.rs` (gerado) | todas |
| `crates/hlmp-mod` | DLL injetada: rede, sincronização, acesso à engine (`ue/`, `game/`) | Windows (lógica pura testável em todas) |
| `crates/hlmp-launcher` | GUI egui: servidores, perfil, iniciar jogo + injetar DLL | Windows |
| `tools/sdk-gen` | Lê `sdk/headers` → gera `hlmp-sdk/src/generated.rs`; comandos `inspect`/`find` | todas |
| `tools/hlmp-bot` | Jogadores falsos andando em círculo (testes sem o jogo) | todas |
| `sdk/headers` | Dump bruto do jogo (7.380 headers). **Somente leitura.** | — |
| `sdk/dumps` | GNames/GObjects (~230 MB, fora do git). **Somente leitura.** | — |
| `sdk/bindings.toml` | Lista de tipos do dump expostos ao Rust | — |
| `docs/` | Arquitetura, protocolo, runtime do mod, SDK, roadmap, ADRs | — |

Grafo de dependências (não crie ciclos nem atalhos):
`protocol ← net ← {server, mod, launcher, bot}` · `sdk ← mod` · `sdk-gen` não depende de nenhum crate interno.
O **servidor nunca depende de `hlmp-sdk`**: ele não conhece a memória do jogo.

## Comandos

```bash
cargo build                         # membros padrão (sem mod/launcher)
cargo build --workspace             # tudo
cargo test --workspace              # todos os testes (inclui e2e servidor↔mod sem o jogo)
cargo ci-check                      # clippy --workspace --all-targets -D warnings
cargo fmt --all
cargo sdk-gen                       # regenera crates/hlmp-sdk/src/generated.rs
cargo sdk-check                     # falha se generated.rs estiver desatualizado
cargo sdk-inspect Biped_Player      # classe + cadeia de herança com offsets
cargo run -p sdk-gen -- find "Wand" --members   # busca em nomes de tipos, campos e funções
cargo run -p hlmp-server -- --config config/server.example.toml
cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
cargo build-client                  # release de hlmp_mod.dll + hlmp-launcher.exe
```

## Definição de pronto (obrigatório antes de dizer que terminou)

1. `cargo fmt --all` aplicado.
2. `cargo ci-check` sem avisos.
3. `cargo test --workspace` passando.
4. Se mexeu em `sdk/bindings.toml` ou em `tools/sdk-gen`: `cargo sdk-gen` e commit do `generated.rs` junto.
5. Se mudou o protocolo: regras da seção **Protocolo** abaixo cumpridas.
6. Documentação afetada atualizada (`docs/`, este arquivo, `README.md`).
7. Código que só roda dentro do jogo **não pode ser declarado "funcionando"** sem teste no jogo real: diga
   explicitamente "compila, mas não foi validado no jogo".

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
- **Mundo do servidor = ator.** Estado só em `world.rs`, alterado via `WorldCmd`. Não adicione `Mutex` em estado
  de jogo; adicione um comando.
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

- `sdk/headers/**` e `sdk/dumps/**` são **somente leitura**: nunca edite, reformate nem "corrija" esses arquivos.
- `crates/hlmp-sdk/src/generated.rs` é **gerado**: nunca edite à mão. Mude `sdk/bindings.toml` (ou o gerador)
  e rode `cargo sdk-gen`.
- Antes de usar um campo/função do jogo, confirme no dump: `cargo sdk-inspect <Classe>` ou
  `cargo run -p sdk-gen -- find <regex> --members`. Não invente nomes nem offsets.
- **Os endereços `@ game+0x...` do dump não são confiáveis** (o próprio dump avisa). Funções são localizadas por
  **nome** em runtime (`FunctionRef::full_name` → `Engine::find_function`). Nunca chame um endereço do dump.
- Offsets valem para a versão do jogo do dump. Prefira resolver via reflexão em runtime quando possível
  (`hlmp_sdk::ue::reflection`).
- Inclua em `bindings.toml` apenas o que o código usa, com um comentário dizendo para quê.
- Buscas no dump bruto: use `Grep` com `glob: "*.h"` em `sdk/headers`; os dumps em `sdk/dumps` têm ~50 MB cada,
  então nunca os leia inteiros (use Grep com padrão específico e `head_limit`).

## Segurança e legal

- Não adicione ao repositório arquivos do jogo (executáveis, `.pak`, assets, áudio) nem dumps de memória.
- Não implemente nada que contorne DRM, que afete o modo online/lojas do jogo ou que distribua conteúdo pago.
- Sem telemetria. Nenhum dado do jogador sai da máquina, exceto para o servidor escolhido por ele.
- `CertVerification::InsecureAcceptAny` é só para desenvolvimento: não o torne padrão em lugar nenhum.
