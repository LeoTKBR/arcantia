# ADR 0002 — Transporte QUIC com fixação de certificado

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

Precisamos de (a) mensagens confiáveis e ordenadas (entrar/sair, chat, eventos) e (b) atualizações de
estado frequentes onde perdas são aceitáveis e atraso não. Servidores são comunitários, sem domínio nem
certificado de CA.

## Opções consideradas

1. TCP + UDP separados: duas portas, NAT mais difícil, criptografia própria.
2. Bibliotecas de rede para jogos (renet/netcode): boas, mas criptografia exige um backend de autenticação.
3. **QUIC (quinn)**: um socket UDP com streams confiáveis + datagramas não confiáveis, TLS 1.3 embutido.

## Decisão

QUIC via `quinn`. Stream bidirecional de controle (frames postcard com prefixo de tamanho) + datagramas para
estado. Certificado autoassinado gerado pelo servidor e **fixado por fingerprint SHA-256** no cliente
(`CertVerification::Pinned`). Provedor criptográfico `ring` (build simples no Windows).

## Consequências

- Uma porta UDP só (7777). Fácil de liberar no roteador.
- O jogador precisa do fingerprint do servidor (o launcher tem o campo; o servidor o exibe ao iniciar).
- **Atualizado pelo [ADR 0008](0008-criptografia.md):** o provedor agora é `aws-lc-rs` (no lugar do
  `ring`), com troca de chaves pós-quântica `X25519MLKEM768`.
- O portal de contas (cadastro e login) usa TCP numa segunda porta ([ADR 0006](0006-portal-de-contas-tcp.md)).
- `ControlRecv::recv` não é cancel-safe; use `spawn_reader` dentro de `select!`.
