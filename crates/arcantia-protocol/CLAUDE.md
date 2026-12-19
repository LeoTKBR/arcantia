# arcantia-protocol — regras específicas

Contrato entre servidor, mod, launcher e bot. **Puro**: sem IO, sem tokio, sem rede, sem `arcantia-sdk`.
Documentação: [docs/protocol.md](../../docs/protocol.md). Receita completa: skill `protocol-change`.

## Arquivos

- `messages.rs`: `ServerMessage`/`ClientMessage` (stream de controle) e os `*Datagram` (estado por tick).
- `codec.rs`: postcard + quadro com tamanho; `MAX_FRAME_SIZE`; testes de tamanho de datagrama.
- `validate.rs`: validação de tudo que vem do cliente (o servidor chama; o cliente pode usar para avisar antes).
- `world_map.rs`: tipos do mapa do servidor. `gameplay.rs`, `rules.rs`, `character.rs`, `accounts.rs`,
  `handoff.rs` (ticket launcher → mod), `address.rs` (endereço do servidor), `math.rs` (`Vec3`...).
- `lib.rs`: `PROTOCOL_VERSION`, ALPNs, porta padrão.

## Regras

- postcard codifica enum pelo **índice da variante** e struct pela **ordem dos campos**: variante nova só **no
  final**; nunca reordene, remova ou mude campo de tipo existente sem subir `PROTOCOL_VERSION`.
- Subiu a versão: `docs/protocol.md` (versão e tabela de mensagens) + testes de roundtrip atualizados.
- Controle (não pode se perder) vs. datagrama (estado contínuo, < ~1200 bytes). Lista que cresce com o número de
  jogadores/objetos é paginada ou dividida em lotes, nunca enviada inteira.
- Tipos próprios (`Vec3`, `House`, ...); nada de tipos do jogo. Erros com `thiserror`.
- Texto e números que vêm do cliente têm limite em `validate.rs` (tamanho, faixa, finito).
- O hook `remind` lembra estas regras ao editar `messages.rs`/`world_map.rs`.

## Testes

Mudança aqui afeta todo mundo: rode `cargo test -p arcantia-protocol` e os testes de quem usa o que mudou
(`arcantia-net`, `arcantia-server`, `arcantia-mod`, `arcantia-launcher`, `arcantia-bot`). O compilador aponta os `match` que faltam.
