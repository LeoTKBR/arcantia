-- 0004: banimentos. Uma conta está banida se existir um registro ativo:
--   revoked_at IS NULL AND (expires_at IS NULL OR expires_at > agora)

CREATE TABLE account_bans (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    account_id BIGINT UNSIGNED NOT NULL,
    reason     VARCHAR(255)    NOT NULL,
    created_by VARCHAR(64)     NOT NULL DEFAULT 'console' COMMENT 'Quem aplicou (conta ou "console")',
    created_at BIGINT          NOT NULL,
    expires_at BIGINT          NULL     COMMENT 'NULL = permanente',
    revoked_at BIGINT          NULL,
    PRIMARY KEY (id),
    KEY ix_bans_account (account_id, revoked_at),
    CONSTRAINT fk_bans_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
