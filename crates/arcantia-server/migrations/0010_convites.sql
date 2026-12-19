-- 0010: convites de uso único gerados pelo painel do servidor.
--
-- O código em claro é mostrado UMA vez ao administrador e nunca é gravado: o banco guarda só o
-- SHA-256 do código normalizado (maiúsculas, sem hífens/espaços). Um convite é válido se:
--   used_at IS NULL AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at > agora)
-- O consumo é atômico: o cadastro marca used_at/used_by na mesma transação que cria a conta.

CREATE TABLE invite_codes (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    code_hash  BINARY(32)      NOT NULL COMMENT 'SHA-256 do código normalizado (nunca o código)',
    label      VARCHAR(64)     NOT NULL DEFAULT '' COMMENT 'Anotação do administrador (para quem é)',
    created_by VARCHAR(64)     NOT NULL DEFAULT 'painel' COMMENT 'Quem gerou (conta ou "painel")',
    created_at BIGINT          NOT NULL,
    expires_at BIGINT          NULL     COMMENT 'NULL = sem validade',
    used_at    BIGINT          NULL     COMMENT 'Quando foi usado (uso único)',
    used_by    BIGINT UNSIGNED NULL     COMMENT 'Conta criada com o convite',
    revoked_at BIGINT          NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_invites_code_hash (code_hash),
    KEY ix_invites_created (created_at),
    CONSTRAINT fk_invites_account FOREIGN KEY (used_by)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin
  COMMENT = 'Convites de uso único (só o hash do código)';
