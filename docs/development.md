# Desenvolvimento

## Pré-requisitos

- Windows 10/11 x64 (para o mod e o launcher), Rust stable (o `rust-toolchain.toml` cuida da versão)
- Visual Studio Build Tools (toolchain MSVC: o `minhook` compila C)
- Hogwarts Legacy (somente para testes da fase 1 em diante)
- O servidor compila também em Linux

## Rodando tudo localmente

```bash
# 1. Servidor (mostra o fingerprint no log)
cargo run -p hlmp-server -- --config config/server.example.toml

# 2. Jogadores falsos para ter companhia
cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3

# 3. Cliente
cargo build-client                       # target/release/hlmp_mod.dll + hlmp-launcher.exe
target/release/hlmp-launcher.exe         # a DLL precisa estar na mesma pasta (já está)
```

No launcher: selecione o servidor, cole o fingerprint, defina o apelido e clique em **Jogar** (ou em
**Conectar jogo já aberto** se o jogo já estiver rodando).

Para ver os bots perto do seu personagem, passe a posição dele: `--center x,y,z` (veja no `mod.log`).

## Testes

| Tipo | Onde | Precisa do jogo? |
|---|---|---|
| Unitários | `#[cfg(test)]` em cada crate | não |
| Integração servidor | `crates/hlmp-server/tests/session.rs` (QUIC real em localhost) | não |
| E2E mod sem jogo | `crates/hlmp-mod/tests/sync_e2e.rs` (servidor + 2 mods com `GameBridge` falso) | não |
| No jogo | manual, via `mod.log` | **sim** |

## Arquivos locais

| Caminho | Criado por |
|---|---|
| `data/tls/{cert,key}.der` | servidor (ignorado pelo git) |
| `%APPDATA%\hlmp\config\launcher.toml` | launcher |
| `%LOCALAPPDATA%\hlmp\session.json` | launcher → mod |
| `%LOCALAPPDATA%\hlmp\mod.toml` | você (opcional) |
| `%LOCALAPPDATA%\hlmp\logs\mod.log` | mod |

## Trabalhando com agentes (Claude Code)

- As regras estão em `CLAUDE.md` (raiz), `crates/hlmp-mod/CLAUDE.md` e `sdk/CLAUDE.md`.
- Peça tarefas pelo roadmap (`docs/roadmap.md`), uma fase/item por vez.
- Decisões de arquitetura novas viram um ADR em `docs/adr/` (copie o formato dos existentes).
