# Arquitetura

## Visão geral

```mermaid
flowchart LR
    subgraph PC do jogador
        L[hlmp-launcher<br/>GUI egui] -- 1. grava ticket --> T[(session.json)]
        L -- 2. inicia o jogo<br/>3. injeta DLL --> G[HogwartsLegacy.exe]
        subgraph G[HogwartsLegacy.exe]
            M[hlmp_mod.dll]
        end
        T -- 4. lê e apaga --> M
    end
    M <-- QUIC/UDP 7777<br/>controle + datagramas --> S[hlmp-server]
    L -. consulta status .-> S
    B[hlmp-bot] <-- QUIC --> S
```

1. O jogador escolhe um servidor no **launcher** (endereço + fingerprint) e clica em **Jogar**.
2. O launcher grava um `LaunchTicket` em `%LOCALAPPDATA%\hlmp\session.json`, inicia o jogo, espera o
   processo `Phoenix\Binaries\Win64\HogwartsLegacy.exe` aparecer e injeta `hlmp_mod.dll`.
3. O **mod** lê o ticket, conecta ao **servidor** e espera a engine carregar.
4. Em loop (30 Hz): lê o estado do personagem local, envia por datagrama, recebe snapshots dos outros,
   interpola e aplica aos "bonecos" (puppets) remotos.

## Crates

```mermaid
flowchart BT
    protocol[hlmp-protocol<br/>mensagens · codec · validação]
    net[hlmp-net<br/>QUIC · TLS pinning · controle]
    sdk[hlmp-sdk<br/>layouts UE + gerado]
    server[hlmp-server]
    mod[hlmp-mod<br/>cdylib]
    launcher[hlmp-launcher]
    bot[hlmp-bot]
    gen[sdk-gen] -. gera .-> sdk
    net --> protocol
    server --> net
    mod --> net
    mod --> sdk
    launcher --> net
    bot --> net
```

| Crate | Responsabilidade | Não deve |
|---|---|---|
| `hlmp-protocol` | Tipos de mensagem, codec, regras de validação, ticket | fazer IO, depender de tokio/jogo |
| `hlmp-net` | Endpoints QUIC, TLS, stream de controle, `ClientSession`, `query_status` | conhecer regras de jogo |
| `hlmp-server` | Sessões, mundo autoritativo, broadcast de snapshots | depender de `hlmp-sdk` |
| `hlmp-sdk` | Layouts de memória e nomes do jogo | acessar memória |
| `hlmp-mod` | Integração com o jogo, sincronização | colocar lógica de jogo em `ue/` |
| `hlmp-launcher` | UI do jogador, ticket, injeção | ter regras de protocolo próprias (usa `validate`) |

## Servidor

```mermaid
flowchart LR
    I[Endpoint QUIC<br/>accept loop] -->|1 task por conexão| S1[session]
    I --> S2[session]
    S1 -- WorldCmd --> W[World<br/>ator único]
    S2 -- WorldCmd --> W
    W -- ServerMessage<br/>fila por jogador --> S1
    W -- datagrama Snapshot<br/>a cada tick --> C[(conexões)]
```

- `session.rs`: handshake (`Hello`/`StatusRequest`), leitura de controle e datagramas, escrita da fila de saída.
- `world.rs`: **dono exclusivo** do estado. Processa `WorldCmd` em sequência e, a cada tick, envia a cada
  jogador um snapshot com os estados dos outros. Clientes lentos (fila cheia) são desconectados.
- Sem locks no estado de jogo: novas funcionalidades viram novos `WorldCmd`.

## Mod

```mermaid
flowchart TB
    DllMain -->|thread| R[runtime::run]
    R --> TK[ticket::take]
    R --> N[net::NetClient<br/>thread tokio]
    R --> E[ue::Engine::init<br/>GObjects · FNamePool · ProcessEvent]
    E --> H[ue::hooks<br/>detour ProcessEvent → fila da game thread]
    R --> L[runtime::sync_loop]
    L <--> N
    L --> SY[sync::RemotePlayers<br/>interpolação]
    L --> GB[game::GameBridge]
    GB --> UB[game::ue_bridge<br/>leitura/escrita no jogo]
```

- `GameBridge` isola o jogo: o loop de sincronização é testado com pontes falsas (`tests/sync_e2e.rs`).
- Leitura de estado acontece na thread do mod. Escritas e chamadas de função vão para a **game thread**
  pela fila drenada no hook de `ProcessEvent`.
- Detalhes de engine: [mod-runtime.md](mod-runtime.md).

## Decisões registradas

- [ADR 0001 — Workspace Rust e fronteiras entre crates](adr/0001-workspace-rust.md)
- [ADR 0002 — Transporte QUIC com fixação de certificado](adr/0002-transporte-quic.md)
- [ADR 0003 — Injeção pelo launcher e ticket em arquivo](adr/0003-injecao-pelo-launcher.md)
- [ADR 0004 — SDK gerado por lista e funções por nome](adr/0004-sdk-gerado.md)
