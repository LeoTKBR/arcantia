# ADR 0008 — Criptografia: troca de chaves pós-quântica e dados cifrados em repouso

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O tráfego pode ser gravado hoje e decifrado no futuro por um computador quântico ("harvest now, decrypt
later"). O banco pode vazar (backup exposto, máquina comprometida).

## Decisão

- Provedor `aws-lc-rs` no rustls (substitui o `ring` do ADR 0002), com troca de chaves **somente
  `X25519MLKEM768`** (híbrida: segura se qualquer uma das duas partes for segura). Vale para o jogo e
  para o portal de contas. Um teste garante que nenhum grupo clássico puro foi habilitado.
- Em repouso:
  - senhas com **Argon2id** (custo limitado por um semáforo, para não virar DoS);
  - tokens de sessão só como **SHA-256**;
  - IPs (auditoria, sessões) cifrados com **AES-256-GCM**, com chave mestra em `data/keys/master.key`
    e contexto (AAD) por uso.

## Consequências

- Clientes antigos ou de terceiros sem ML-KEM não conectam.
- A autenticação do servidor é ECDSA P-256 por padrão (certificado autoassinado + fingerprint). Desde o
  [ADR 0012](0012-assinatura-pos-quantica.md) o dono pode escolher um certificado **ML-DSA-65**
  (`tls_signature = "ml-dsa-65"` no `server.toml`).
- Perder `master.key` torna os IPs cifrados ilegíveis (as contas continuam funcionando). Faça backup.
