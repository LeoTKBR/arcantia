-- 0006: histórico de sessões de jogo (entrou/saiu do servidor) e tempo total jogado.

CREATE TABLE play_sessions (
    id             BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    account_id     BIGINT UNSIGNED NOT NULL,
    started_at     BIGINT          NOT NULL,
    ended_at       BIGINT          NULL     COMMENT 'NULL = em andamento (ou servidor caiu)',
    end_reason     VARCHAR(64)     NULL,
    client_version VARCHAR(32)     NULL,
    ip_enc         VARBINARY(128)  NULL,
    PRIMARY KEY (id),
    KEY ix_play_account (account_id, started_at),
    KEY ix_play_open (ended_at),
    CONSTRAINT fk_play_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;

CREATE TABLE player_stats (
    account_id         BIGINT UNSIGNED NOT NULL,
    total_play_seconds BIGINT UNSIGNED NOT NULL DEFAULT 0,
    session_count      INT UNSIGNED    NOT NULL DEFAULT 0,
    first_join_at      BIGINT          NULL,
    last_join_at       BIGINT          NULL,
    PRIMARY KEY (account_id),
    CONSTRAINT fk_stats_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB;
