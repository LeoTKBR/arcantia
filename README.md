# HLMP — Hogwarts Legacy Multiplayer

Servidor dedicado, launcher e mod em **Rust** para jogar Hogwarts Legacy em grupo.

> Projeto de fã, sem afiliação com Warner Bros. Games, Avalanche Software ou Wizarding World. Requer uma cópia
> legítima do jogo. Nenhum arquivo do jogo é distribuído aqui.

```
 Jogador                                  Servidor
┌──────────────────────────────┐        ┌─────────────────┐
│ hlmp-launcher (GUI)          │        │ hlmp-server     │
│   └─ inicia o jogo + injeta  │        │  (Windows/Linux)│
│ HogwartsLegacy.exe           │  QUIC  │                 │
│   └─ hlmp_mod.dll  ◄─────────┼───────►│  mundo          │
└──────────────────────────────┘  UDP   └─────────────────┘
```

## Estado

| Peça | Situação |
|---|---|
| Servidor | ✅ funcional: entrar/sair, status, chat, snapshots de posição, senha, limites |
| Launcher | ✅ funcional: lista de servidores, teste de conexão, perfil, iniciar + injetar |
| Mod: rede e sincronização | ✅ testado ponta a ponta sem o jogo |
| Mod: leitura da engine | 🔄 implementado, **ainda não validado no jogo** (fase 1) |
| Mod: personagens remotos visíveis | ⏳ fase 2 |

Detalhes em [docs/roadmap.md](docs/roadmap.md).

## Começo rápido

```bash
cargo test --workspace                                          # tudo verde?
cargo run -p hlmp-server -- --config config/server.example.toml # anote o fingerprint
cargo run -p hlmp-bot -- --fingerprint <fingerprint> --count 2  # jogadores de teste
cargo build-client                                              # DLL + launcher (release)
target/release/hlmp-launcher.exe
```

Passo a passo completo: [docs/development.md](docs/development.md).

## Hospedando um servidor

1. `cargo build --release -p hlmp-server` (ou use o binário da release).
2. Copie `config/server.example.toml` para `config/server.toml` e ajuste nome, vagas e senha.
3. `hlmp-server --config config/server.toml`.
4. Libere a porta **UDP 7777** no firewall/roteador.
5. Divulgue **endereço + fingerprint** (aparece no log ao iniciar; fica estável enquanto `data/tls/` existir).

## Estrutura

```
crates/
  hlmp-protocol/   mensagens, codec, validação (puro)
  hlmp-net/        QUIC + TLS com fingerprint
  hlmp-server/     servidor dedicado
  hlmp-sdk/        tipagens do jogo (núcleo UE + gerado do dump)
  hlmp-mod/        DLL injetada no jogo
  hlmp-launcher/   interface do jogador
tools/
  sdk-gen/         gerador de tipagens + inspect/find no dump
  hlmp-bot/        jogadores simulados
sdk/               dump do jogo (headers) + bindings.toml
config/            exemplos de configuração
docs/              arquitetura, protocolo, runtime do mod, SDK, roadmap, ADRs
```

## Documentação

- [Arquitetura](docs/architecture.md) · [Protocolo](docs/protocol.md) · [Runtime do mod](docs/mod-runtime.md)
- [SDK e gerador](docs/sdk.md) · [Desenvolvimento](docs/development.md) · [Roadmap](docs/roadmap.md)
- Regras para agentes de IA: [CLAUDE.md](CLAUDE.md)
