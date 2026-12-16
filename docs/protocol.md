# Protocolo de rede (versão 1)

Fonte da verdade: `crates/hlmp-protocol`. Este documento precisa acompanhar o código.

## Transporte

- **QUIC** sobre UDP (porta padrão **7777**), TLS 1.3, ALPN `hlmp/1`, SNI `hlmp.server`.
- Certificado do servidor **autoassinado**, validado no cliente por **fingerprint SHA-256** (pinning).
- Keep-alive 4 s, timeout de inatividade 15 s.
- Serialização: **postcard**.

| Canal | QUIC | Enquadramento | Tipos |
|---|---|---|---|
| Controle | 1 stream bidirecional (aberto pelo cliente) | `u32 LE` (tamanho) + payload, máx. 256 KiB | `ClientMessage` / `ServerMessage` |
| Estado | datagramas | payload inteiro, sem prefixo, < 1200 bytes | `ClientDatagram` / `ServerDatagram` |

## Handshake de jogo

```mermaid
sequenceDiagram
    participant C as Cliente (mod)
    participant S as Servidor
    C->>S: QUIC + TLS (verifica fingerprint)
    C->>S: abre stream de controle
    C->>S: ClientMessage::Hello { protocol_version, nickname, appearance, password }
    alt aceito
        S->>C: ServerMessage::Welcome { player_id, tick_rate, players }
        S-->>Outros: ServerMessage::PlayerJoined
        loop a cada tick do cliente
            C-)S: datagrama ClientDatagram::State
        end
        loop a cada tick do servidor
            S-)C: datagrama ServerDatagram::Snapshot (estados dos outros)
        end
    else recusado
        S->>C: ServerMessage::Rejected(RejectReason)
        S->>C: fecha a conexão
    end
```

## Consulta de status (lista de servidores)

`ClientMessage::StatusRequest` como primeira mensagem → `ServerMessage::Status(ServerStatus)` → conexão
encerrada. Não ocupa vaga de jogador.

## Mensagens

### Cliente → servidor (controle)

| Variante | Quando |
|---|---|
| `Hello(Hello)` | primeira mensagem de uma sessão de jogo |
| `StatusRequest` | primeira mensagem de uma consulta de status |
| `Chat { text }` | chat global (máx. 256 caracteres, validado no servidor) |
| `Leave` | saída voluntária |
| `UpdateAppearance(Appearance)` | mudança de aparência/casa |

### Servidor → cliente (controle)

| Variante | Quando |
|---|---|
| `Welcome(Welcome)` | `Hello` aceito |
| `Rejected(RejectReason)` | `Hello` recusado: `VersionMismatch`, `ServerFull`, `InvalidNickname`, `NicknameTaken`, `WrongPassword`, `Banned`, `ProtocolViolation` |
| `Status(ServerStatus)` | resposta a `StatusRequest` |
| `PlayerJoined(PlayerInfo)` / `PlayerLeft { player_id }` / `PlayerUpdated(PlayerInfo)` | mudanças na lista de jogadores |
| `Chat { from, text }` | chat (inclusive o do próprio remetente) |
| `Notice { text }` | aviso do servidor |
| `Kicked { reason }` | o servidor vai encerrar a conexão |

### Datagramas

- `ClientDatagram::State(PlayerState)`: `seq` crescente, posição/rotação/velocidade (cm, graus, cm/s),
  `MovementMode` e `flags` (`state_flags::*`). O servidor descarta `seq` antigo e estados inválidos
  (`validate::player_state`).
- `ServerDatagram::Snapshot { tick, players }`: até 16 jogadores por datagrama. Com mais jogadores, o servidor
  envia vários datagramas no mesmo tick.

## Regras de evolução

1. postcard codifica enums pelo **índice**: reordenar/remover variantes ou mudar campos é **incompatível**.
2. Mudança incompatível ⇒ incrementar `PROTOCOL_VERSION` (o servidor recusa versões diferentes com
   `RejectReason::VersionMismatch`) e atualizar este documento.
3. Variantes novas sempre **no final** do enum.
4. Mantenha os testes de tamanho em `codec.rs` (o snapshot de 16 jogadores precisa caber em 1200 bytes).
