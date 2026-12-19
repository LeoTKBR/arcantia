-- 0001: contas de jogador.
--
-- Regras:
-- * Nunca altere uma migração já publicada; crie a próxima (0007_..., 0008_...).
-- * Datas são BIGINT em segundos desde UNIX_EPOCH (sem fuso horário, igual ao código Rust).
-- * Senhas: só o hash Argon2id (formato PHC). Nada de senha em texto puro em lugar nenhum.

CREATE TABLE accounts (
    id                  BIGINT UNSIGNED  NOT NULL AUTO_INCREMENT,
    username            VARCHAR(24)      NOT NULL COMMENT 'Como foi cadastrado; é o nome exibido no jogo',
    username_key        VARCHAR(24)      NOT NULL COMMENT 'Minúsculas: unicidade sem diferenciar maiúsculas',
    password_hash       VARCHAR(255)     NOT NULL COMMENT 'Argon2id (PHC)',
    role                ENUM('player', 'moderator', 'admin') NOT NULL DEFAULT 'player',
    failed_logins       INT UNSIGNED     NOT NULL DEFAULT 0 COMMENT 'Falhas seguidas (zera no login certo)',
    locked_until        BIGINT           NULL     COMMENT 'Bloqueio temporário após muitas falhas',
    created_at          BIGINT           NOT NULL,
    updated_at          BIGINT           NOT NULL,
    password_changed_at BIGINT           NOT NULL,
    last_login_at       BIGINT           NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_accounts_username_key (username_key)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin
  COMMENT = 'Contas do servidor (criadas pelo launcher)';
