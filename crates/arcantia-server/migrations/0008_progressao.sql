-- Progressão do personagem e combate entre jogadores.
--
-- character_progress: experiência, nível e placar de PvP (uma linha por personagem, criada
-- na primeira alteração). pvp_kills: histórico de abates — base da experiência concedida no
-- modo [gameplay] pvp_mode = "pvp_enforced" e de auditoria contra abuso (farm de abates).

CREATE TABLE character_progress (
    account_id BIGINT UNSIGNED NOT NULL,
    experience BIGINT UNSIGNED NOT NULL DEFAULT 0,
    level      INT UNSIGNED    NOT NULL DEFAULT 1,
    pvp_kills  INT UNSIGNED    NOT NULL DEFAULT 0,
    pvp_deaths INT UNSIGNED    NOT NULL DEFAULT 0,
    updated_at BIGINT          NOT NULL,
    PRIMARY KEY (account_id),
    CONSTRAINT fk_progress_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE,
    CONSTRAINT chk_progress_level CHECK (level >= 1)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;

CREATE TABLE pvp_kills (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    killer_id   BIGINT UNSIGNED NOT NULL,
    victim_id   BIGINT UNSIGNED NOT NULL,
    pvp_mode    ENUM ('no_pvp', 'pvp', 'pvp_enforced') NOT NULL,
    xp_awarded  INT UNSIGNED    NOT NULL DEFAULT 0,
    created_at  BIGINT          NOT NULL,
    PRIMARY KEY (id),
    KEY idx_pvp_kills_killer (killer_id, created_at),
    KEY idx_pvp_kills_victim (victim_id, created_at),
    CONSTRAINT fk_pvp_kills_killer FOREIGN KEY (killer_id)
        REFERENCES characters (account_id) ON DELETE CASCADE,
    CONSTRAINT fk_pvp_kills_victim FOREIGN KEY (victim_id)
        REFERENCES characters (account_id) ON DELETE CASCADE,
    CONSTRAINT chk_pvp_kills_self CHECK (killer_id <> victim_id)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
