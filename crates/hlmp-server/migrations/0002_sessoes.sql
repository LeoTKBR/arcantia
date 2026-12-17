-- 0002: sessões de login (token entregue pelo lobby, apresentado pelo mod no Hello).
--
-- O token em si nunca é salvo: só o SHA-256 (token_hash). Vazar o banco não permite entrar.
-- IPs são cifrados com AES-256-GCM (chave em data/keys/master.key; ver src/crypto.rs).

CREATE TABLE account_sessions (
    token_hash     BINARY(32)      NOT NULL COMMENT 'SHA-256 do token',
    account_id     BIGINT UNSIGNED NOT NULL,
    created_at     BIGINT          NOT NULL,
    expires_at     BIGINT          NOT NULL,
    last_used_at   BIGINT          NULL     COMMENT 'Último Hello aceito com este token',
    revoked_at     BIGINT          NULL     COMMENT 'Logout ou revogação por moderação',
    client_version VARCHAR(32)     NULL,
    ip_enc         VARBINARY(128)  NULL     COMMENT 'IP do login, cifrado',
    PRIMARY KEY (token_hash),
    KEY ix_sessions_account (account_id),
    KEY ix_sessions_expires (expires_at),
    CONSTRAINT fk_sessions_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
