-- 0005: auditoria de segurança do lobby (cadastros e logins). Retenção: 90 dias
-- (limpeza automática pela tarefa de manutenção do servidor). IP sempre cifrado.

CREATE TABLE login_audit (
    id           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    account_id   BIGINT UNSIGNED NULL     COMMENT 'NULL se o usuário não existe',
    username_key VARCHAR(24)     NOT NULL,
    event        ENUM('register', 'login_ok', 'login_fail', 'locked', 'banned', 'rate_limited') NOT NULL,
    ip_enc       VARBINARY(128)  NULL,
    created_at   BIGINT          NOT NULL,
    PRIMARY KEY (id),
    KEY ix_audit_created (created_at),
    KEY ix_audit_account (account_id, created_at),
    CONSTRAINT fk_audit_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
