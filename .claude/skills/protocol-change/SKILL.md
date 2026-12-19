---
name: protocol-change
description: Regras para mudar o protocolo de rede (crates/arcantia-protocol): postcard por índice de variante, PROTOCOL_VERSION, docs/protocol.md, testes de roundtrip e de tamanho, validação compartilhada e revalidação no servidor. Use ao editar messages.rs, world_map.rs, gameplay.rs, character.rs, accounts.rs, handoff.rs, rules.rs, codec.rs ou validate.rs, ao criar uma mensagem/variante/campo novo entre servidor, mod e launcher, ou ao ver VersionMismatch.
---

# Mudança no protocolo (`crates/arcantia-protocol`)

Fonte da verdade do formato: o código. Documento que o acompanha: [docs/protocol.md](../../../docs/protocol.md).
O crate é **puro** (sem IO, sem tokio, sem `arcantia-sdk`) e usa `thiserror`.

## O que é incompatível

postcard codifica enums pelo **índice** da variante e structs campo a campo, sem nomes:

| Mudança | Compatível? |
|---|---|
| Variante nova **no fim** do enum | não lê em versões antigas ⇒ incremente a versão (o servidor recusa versões diferentes) |
| Reordenar, remover ou renomear-e-mudar variantes | **incompatível** |
| Campo novo, removido, reordenado ou com tipo diferente numa struct | **incompatível** |
| Mudar só comentários ou nomes de função | compatível |

Na prática: qualquer mudança de formato ⇒ `PROTOCOL_VERSION` + 1 (em `src/lib.rs`, com a linha do histórico no
comentário). Servidor, mod e launcher da mesma versão andam juntos.

## Passo a passo

1. Tipos novos **próprios** (`Vec3`, `Rot3`, `House`, `Transform`...); nunca tipos do `arcantia-sdk`. Use `#[serde(rename_all
   = "snake_case")]` em enums que também aparecem em TOML.
2. Variante nova **no fim** de `ClientMessage`/`ServerMessage`/`ClientDatagram`/`ServerDatagram`, com comentário
   `// --- vN ---` e doc em pt-BR dizendo quando é enviada e quem confere.
3. Limites como constantes públicas (`ENTITY_BATCH_MAX`, `MAP_OBJECT_BATCH_MAX`, `CHAT_HISTORY_MAX`...).
4. Validação compartilhada em `validate.rs` para tudo que vem do cliente (texto, ids, classes, posições finitas), com
   testes. O **servidor revalida tudo** (`net/session.rs` rejeita formato inválido com `"protocol violation"`; o mundo
   confere as regras de jogo) e nunca confia em posição, velocidade, apelido ou texto do cliente.
5. `PROTOCOL_VERSION` + 1 e o histórico no comentário dela.
6. Testes em `src/codec.rs`:
   - roundtrip de cada mensagem nova (ex.: `v3_messages_roundtrip`, `map_messages_roundtrip_and_fit`);
   - tamanho: datagrama **< 1200 bytes** no pior caso (`snapshot_with_many_players_fits_in_datagram`: 16 jogadores;
     `entity_snapshot_fits_in_datagram`: 32 entidades); lote de controle bem abaixo de `MAX_FRAME_SIZE` (256 KiB).
7. `docs/protocol.md`: título "(versão N)", tabelas de mensagens, regras e a linha do **Histórico**.
8. Todos os lados compilam: braço novo no `match` de `crates/arcantia-mod/src/runtime/mod.rs` (`ServerMessage`), em
   `crates/arcantia-server/src/net/session.rs` (`ClientMessage`), no `tools/arcantia-bot` e no launcher se usarem.
9. Testes dos dependentes: `cargo test -p arcantia-protocol -p arcantia-net -p arcantia-server -p arcantia-mod` e
   `cargo build --workspace` (launcher, bot, host).

## Canal

- **Controle** (stream confiável, `ServerMessage`/`ClientMessage`): eventos que não podem se perder (entrar/sair,
  chat, feitiço lançado, porta abriu, teleporte) e listas em lotes. Quadro até `MAX_FRAME_SIZE`; a fila de saída do
  servidor tem `OUTBOUND_CAPACITY = 512` mensagens por jogador e quem enche é desconectado.
- **Datagrama** (`*Datagram`): estado contínuo a cada tick, perda tolerada, **< ~1200 bytes**. Vários por tick se
  precisar (16 jogadores ou 32 entidades por datagrama).
- `ControlRecv::recv` **não é cancel-safe**: dentro de `tokio::select!`, use `ControlRecv::spawn_reader()`.

## Portal de contas e ticket

- Portal TCP (`accounts.rs`): `AccountRequest { protocol_version, action }`; mesma regra de versão.
- Ticket launcher → mod (`handoff.rs`, `session.json`): token, nunca senha.

## Checklist

- [ ] Variante no fim; nada reordenado/removido; tipos próprios.
- [ ] `PROTOCOL_VERSION` + 1 e histórico (código e `docs/protocol.md`).
- [ ] Roundtrip + tamanho em `codec.rs`; validação em `validate.rs` com teste.
- [ ] Servidor revalida (sessão + mundo); mod trata a variante nova.
- [ ] Testes de todos os crates que dependem do protocolo.
