# arcantia-server — regras específicas

Servidor dedicado: autoridade e fonte de verdade de tudo (conta, personagem, posição, combate, XP, mapa).
Roda sem interface (o painel é o `arcantia-host`) e **nunca** depende de `arcantia-sdk` nem de `arcantia-ui`.
Visão geral: [docs/architecture.md](../../docs/architecture.md).

## Onde fica cada coisa

| Pasta | O que é | Skill |
|---|---|---|
| `net/` | portal de contas (TCP), sessão QUIC por jogador (`session.rs`), `reach/` (UPnP, IP público) | `protocol-change` |
| `world/` | o **ator** `World` e os sistemas dele (interesse, combate, entidades, economia, relógio, chat, progressão, mods, mapa) | `server-to-client-system` |
| `map/` | formato e leitura da pasta `mapa/` (`MapPack`); o mundo aplica em `world/map` | `map-system` |
| `content/` | leitura e validação de `content/` (criaturas, NPCs, itens, feitiços, spawns) | `server-content` |
| `mods/` | scripts QuickJS do dono em thread própria (`js/api.js`, `manager.rs`) | `server-mods` |
| `db/` + `migrations/` | MySQL/memória, um arquivo por domínio | `server-db` |
| `security/` | Argon2id, tokens, AES-256-GCM | `server-db` |
| `lib.rs`, `host.rs`, `admin.rs` | API usada pelo painel: `ServerHandle` (definido em `lib.rs`), subida do servidor (`host.rs`), moderação e convites (`admin.rs`) | — |
| `testkit.rs` | servidor real em `127.0.0.1` com banco em memória para testes de integração | — |

## Regras

- **Ator:** estado de jogo só em `world/`, alterado por `WorldCmd`. Nada de `Mutex`/`RwLock` em estado de jogo,
  nada de `.await` em banco, disco ou rede dentro do ator. Banco: `PersistCmd` → `persist_loop` (`lib.rs`).
- **Revalide tudo do cliente** (`arcantia_protocol::validate` + regras do mundo: distância, recarga, permissão).
  Cliente só relata; o servidor decide dano, abate, saque, porta aberta, teleporte.
- **Escala:** o que é por jogador ou por tick passa pela área de interesse (`world/interest.rs`). Envios em lote
  respeitam `OUTBOUND_CAPACITY` (512) e a folga do `outbox`; mensagem de controle cabe em `MAX_FRAME_SIZE`;
  datagrama em ~1200 bytes. Nada O(jogadores²) por tick. Skill `performance`.
- **Mods nunca travam o mundo:** eventos por `try_send`, pedidos por `WorldCmd::Mod`; script não recebe IP,
  e-mail nem token.
- **Configuração** nova: `config.rs` (validação) + `config/server.example.toml` (comentário pt-BR) + painel
  (`arcantia-host/src/settings.rs`).
- Mudou algo que o `arcantia-host` usa (`host.rs`, `admin.rs`, `ServerHandle`, config): rode também os testes dele.

## Testes

```bash
cargo test -p arcantia-server                    # unitários + tests/ (banco em memória)
cargo test -p arcantia-server --test gameplay    # um arquivo de integração
```

Testes de integração sobem um servidor real via `testkit.rs`; prefira estendê-los a criar outro harness.
MySQL real e MySQL gerenciado: ver a skill `server-db`.
