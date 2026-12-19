# ADR 0006 — Portal de contas em TCP, jogo em UDP

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

Cadastro, login e status do servidor são requisição/resposta raras, sem exigência de latência. O jogo
manda posição a cada tick e precisa do caminho mais rápido.

## Opções consideradas

1. Tudo em QUIC (uma porta): o launcher precisaria manter um cliente QUIC só para contas.
2. HTTP/REST: traz um servidor web inteiro e outro formato de mensagens.
3. **TCP + TLS com as mesmas mensagens postcard**, porta do jogo + 1.

## Decisão

Opção 3. Uma requisição por conexão (`AccountRequest` → `AccountResponse`), com o mesmo certificado e o
mesmo fingerprint do jogo, e ALPN `arcantia-accounts/1`. Este canal já foi chamado de "lobby"; o nome atual
é **portal de contas**, porque não há salas: o servidor é um mundo único (ADR 0009).

## Consequências

- Duas portas: UDP 7777 (jogo) e TCP 7778 (contas). O UPnP abre as duas (ADR 0011).
- O launcher não depende de QUIC para nada além de abrir o jogo.
- O limite por IP e o bloqueio de conta ficam concentrados em `net/accounts.rs`.
