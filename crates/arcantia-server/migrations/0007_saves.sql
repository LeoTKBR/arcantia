-- Saves do jogador: motivo do último save e histórico completo.
--
-- O servidor salva no login (primeira posição válida no mundo), no logout, periodicamente
-- ([persistence] autosave_interval_secs, padrão 1 h) e ao desligar. Cada save atualiza
-- player_state (estado atual) e acrescenta uma linha em save_log (histórico para auditoria
-- e restauração manual). 'manual' = botão "Salvar agora" do painel do servidor. O histórico é podado após [persistence] history_retention_days.

ALTER TABLE player_state
    ADD COLUMN save_reason ENUM ('login', 'logout', 'autosave', 'shutdown', 'manual') NOT NULL
        DEFAULT 'autosave' COMMENT 'motivo do último save' AFTER yaw,
    ADD COLUMN save_count  BIGINT UNSIGNED NOT NULL DEFAULT 0
        COMMENT 'quantos saves esta conta já teve' AFTER save_reason;

CREATE TABLE save_log (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    account_id BIGINT UNSIGNED NOT NULL,
    reason     ENUM ('login', 'logout', 'autosave', 'shutdown', 'manual') NOT NULL,
    pos_x      DOUBLE          NOT NULL COMMENT 'cm (unidades da Unreal)',
    pos_y      DOUBLE          NOT NULL,
    pos_z      DOUBLE          NOT NULL,
    yaw        DOUBLE          NOT NULL COMMENT 'graus',
    created_at BIGINT          NOT NULL,
    PRIMARY KEY (id),
    KEY idx_save_log_account (account_id, created_at),
    KEY idx_save_log_created (created_at),
    CONSTRAINT fk_save_log_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
