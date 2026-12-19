# ADR 0012 — Assinatura pós-quântica (ML-DSA) no certificado do servidor

- **Status:** aceito (opção implementada em `arcantia-net`; padrão continua ECDSA P-256)
- **Data:** 2026-12-16
- **Complementa:** [ADR 0008](0008-criptografia.md), [ADR 0002](0002-transporte-quic.md)

## Contexto

O TLS 1.3 do ARCANTIA (QUIC do jogo e portal de contas TCP) tem duas partes criptográficas:

| Parte | Hoje | Ameaça quântica |
|---|---|---|
| Troca de chaves | `X25519MLKEM768` (híbrida, ADR 0008) | "colher agora, decifrar depois": **já coberta** |
| Autenticação do servidor | certificado autoassinado **ECDSA P-256** + fingerprint SHA-256 fixado (TOFU no launcher) | falsificar o servidor **durante** o handshake |

A issue #35 pedia migrar a autenticação para ML-DSA (FIPS 204) "quando o rustls suportar".

## Análise do suporte (versões do `Cargo.lock`)

Conferido nas fontes das crates em `~/.cargo/registry`:

- **rustls 0.23.49**, provedor `aws_lc_rs` (o nosso): assina com ML-DSA-44/65/87
  (`PqdsaSigningKey`, carregado de PKCS#8 por `any_supported_type`, o mesmo caminho do
  `with_single_cert`) e verifica ML-DSA (`ML_DSA_44/65/87` em `SUPPORTED_SIG_ALGS`). Ou seja, o
  cliente **já anuncia** `0x0904–0x0906` em `signature_algorithms` hoje. Não depende de feature
  instável.
- **rustls-webpki 0.103.17**: algoritmos de verificação ML-DSA (`aws_lc_rs_algs`).
- **rcgen 0.14.12** com `aws_lc_rs`: gera par de chaves e certificado autoassinado ML-DSA
  (`PKCS_ML_DSA_44/65/87`, OIDs NIST `2.16.840.1.101.3.4.3.17–19`) e reconhece chave ML-DSA ao
  ler PKCS#8.
- **aws-lc-rs 1.18.1**: ML-DSA na API estável `signature::ML_DSA_*` (implementação do AWS-LC).
- **quinn 0.11.12**: só repassa o TLS do rustls; nada específico.

Ressalva: os *codepoints* TLS (`0x0904–0x0906`) vêm do **draft-ietf-tls-mldsa**, ainda não RFC.
Como cliente e servidor são nossos e compilados com as mesmas crates, isso não quebra nada hoje; se
o número mudar no RFC, uma atualização do rustls muda os dois lados juntos.

Testes (`crates/arcantia-net/src/tls.rs`) comprovam, com as versões atuais:

- handshake TLS 1.3 real (TCP em memória, como o portal) assinado com `ML_DSA_65` e com
  `ECDSA_NISTP256_SHA256`, ambos com `X25519MLKEM768` negociado;
- handshake **QUIC** real (quinn em localhost) com certificado ML-DSA-65 e fingerprint fixado, e
  recusa com fingerprint errado;
- o cliente oferece ML-DSA-65 e ECDSA;
- um certificado existente **nunca** é trocado por outro algoritmo.

## Por que o fingerprint (TOFU) limita o risco — e o que ele não resolve

- Assinatura só protege **autenticação no momento da conexão**. Gravar o tráfego hoje não ajuda a
  quebrá-lo depois: a confidencialidade vem da troca de chaves, que já é pós-quântica.
- Para se passar por um servidor ECDSA, o atacante precisa de um computador quântico **funcionando no
  momento do ataque**, extrair a chave privada da chave pública do certificado e fazer
  *man-in-the-middle* ativo. O fingerprint fixado não impede isso (o certificado é o mesmo), mas o
  ataque é ativo, direcionado e exige algo que ainda não existe.
- Fixar o certificado fixa também o algoritmo: um servidor que já usa ML-DSA não pode ser
  "rebaixado" para ECDSA por um intermediário (o fingerprint mudaria).
- Não usamos CA nem cadeia: não dependemos de uma PKI pós-quântica pública (que ainda não existe).

## Decisão

1. `arcantia-net` ganha `tls::CertAlgorithm { EcdsaP256 (padrão), MlDsa65 }` (TOML: `"ecdsa-p256"`,
   `"ml-dsa-65"`), `ServerIdentity::generate_with`, `load_or_generate_with(dir, preferido)` e
   `ServerIdentity::algorithm()`.
2. **Ponto de extensão / fallback:**
   - certificado já existente em `data/tls/` é sempre mantido, seja qual for o preferido (trocar
     mudaria o fingerprint de todos os jogadores);
   - se a geração com ML-DSA falhar, cai para ECDSA P-256 com aviso no log;
   - o cliente aceita os dois algoritmos, então não há "modo cliente" para configurar.
3. **ML-DSA-65** (nível 3 do NIST) como opção: equilíbrio entre segurança e tamanho; ML-DSA-87
   aumentaria ainda mais o handshake sem ganho prático aqui.
4. O padrão **continua ECDSA P-256** até cumprir os critérios abaixo.

## Custo medido/esperado

| | ECDSA P-256 | ML-DSA-65 |
|---|---|---|
| Certificado | ~0,5 KB | ~5,5 KB (chave pública 1952 B + assinatura 3309 B) |
| `CertificateVerify` | ~72 B | 3309 B |
| QUIC | cabe no limite antiamplificação (3 × 1200 B) | passa do limite: +1 ida e volta no handshake |

Só o handshake fica maior; o tráfego do jogo (datagramas) não muda.

## Critérios para tornar ML-DSA o padrão

1. A opção ligada no `server.toml` (ex.: `[network] tls_signature = "ml-dsa-65"`), validada ao
   iniciar e exposta no painel, com aviso quando o certificado existente for de outro algoritmo
   (posse do agente do servidor: `config.rs`, `host.rs`, `arcantia-host/src/settings.rs`,
   `config/server.example.toml`).
2. Teste com jogadores reais em redes ruins (perda, MTU baixo) mostrando que o handshake extra não
   aumenta falhas de conexão.
3. `draft-ietf-tls-mldsa` publicado como RFC (ou codepoints estáveis no rustls 0.24+).
4. Procedimento de rotação documentado para o dono (apagar `data/tls/`, divulgar o novo código; os
   jogadores veem o aviso de "certificado mudou" do launcher).

Quando todos valerem, servidores **novos** passam a gerar ML-DSA-65; os existentes continuam como
estão até o dono rotacionar.

## Alternativas descartadas

- **Assinatura híbrida/composta (ECDSA + ML-DSA)**: não há suporte no rustls/webpki nem padrão TLS
  estável. Revisitar se surgir.
- **Esperar sem implementar**: as crates já suportam de forma estável; ter a opção pronta e testada
  custa pouco e evita pressa no futuro.
