-- 0011: chat global (registro de todas as mensagens aceitas pelo servidor).
--
-- Uma linha por mensagem, na ordem em que o mundo a distribuiu (id crescente). O apelido é
-- copiado para a linha: o registro continua mostrando quem falou como aparecia na hora.
-- Mensagens recusadas (limite de envio, vazias, grandes demais) não entram aqui.
-- Retenção: [chat] retention_days no server.toml (0 = guardar para sempre).

CREATE TABLE chat_messages (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    account_id BIGINT UNSIGNED NOT NULL,
    nickname   VARCHAR(24)     NOT NULL COMMENT 'Apelido no momento do envio',
    message    VARCHAR(256)    NOT NULL COMMENT 'Texto já limpo e validado pelo servidor',
    sent_at    BIGINT          NOT NULL,
    PRIMARY KEY (id),
    KEY ix_chat_account (account_id, id),
    KEY ix_chat_sent_at (sent_at),
    CONSTRAINT fk_chat_account FOREIGN KEY (account_id)
        REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin
  COMMENT = 'Chat global: todas as mensagens distribuídas';
