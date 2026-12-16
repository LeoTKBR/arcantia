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
- `ring` está marcado como obsoleto no rustls por não ter troca de chaves pós-quântica. Migrar para
  `aws-lc-rs` está no roadmap; o uso está concentrado em `hlmp_net::tls::crypto_provider`.
- `ControlRecv::recv` não é cancel-safe; use `spawn_reader` dentro de `select!`.
