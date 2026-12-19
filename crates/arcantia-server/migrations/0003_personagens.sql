-- 0003: personagem de cada conta. O servidor é a fonte de verdade: o cliente só aplica
-- estes dados na engine.
--
-- Criação em duas etapas:
--   1. launcher: casa + tipo de corpo  -> linha em `characters` (look_completed_at NULL)
--   2. jogo: criador do próprio jogo   -> linhas em `character_presets` + look_completed_at

CREATE TABLE characters (
    account_id        BIGINT UNSIGNED  NOT NULL,
    house             TINYINT UNSIGNED NOT NULL COMMENT '1=Grifinória 2=Lufa-Lufa 3=Corvinal 4=Sonserina',
    gender            TINYINT UNSIGNED NOT NULL COMMENT '1=masculino 2=feminino (rig do corpo)',
    created_at        BIGINT           NOT NULL,
    updated_at        BIGINT           NOT NULL,
    look_completed_at BIGINT           NULL     COMMENT 'NULL = ainda não passou pelo criador do jogo',
    PRIMARY KEY (account_id),
    CONSTRAINT fk_characters_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE,
    CONSTRAINT ck_characters_house CHECK (house BETWEEN 1 AND 4),
    CONSTRAINT ck_characters_gender CHECK (gender BETWEEN 1 AND 2)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;

-- Visual: um preset do jogo (Phoenix.EAvatarPresetType -> FName) por slot.
CREATE TABLE character_presets (
    account_id  BIGINT UNSIGNED  NOT NULL,
    slot        TINYINT UNSIGNED NOT NULL COMMENT 'Valor de Phoenix.EAvatarPresetType (0..14)',
    preset_name VARCHAR(64)      NOT NULL COMMENT 'FName do UAvatarPresetDefinition',
    PRIMARY KEY (account_id, slot),
    CONSTRAINT fk_presets_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE,
    CONSTRAINT ck_presets_slot CHECK (slot <= 14)
) ENGINE = InnoDB DEFAULT CHARSET = ascii COLLATE = ascii_bin;

-- Última posição no mundo (gravada ao sair e periodicamente).
CREATE TABLE player_state (
    account_id BIGINT UNSIGNED NOT NULL,
    pos_x      DOUBLE          NOT NULL COMMENT 'cm (unidades da Unreal)',
    pos_y      DOUBLE          NOT NULL,
    pos_z      DOUBLE          NOT NULL,
    yaw        DOUBLE          NOT NULL COMMENT 'graus',
    updated_at BIGINT          NOT NULL,
    PRIMARY KEY (account_id),
    CONSTRAINT fk_player_state_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE
) ENGINE = InnoDB;
