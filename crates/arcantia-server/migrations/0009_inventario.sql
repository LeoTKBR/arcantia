-- Inventário do personagem: carteira (ouro) e itens.
--
-- O servidor é a fonte de verdade: saque de criaturas e compras nas lojas dos NPCs são decididos
-- pelo mundo e gravados aqui. Sem linha em character_wallet = personagem ainda não mexeu no
-- inventário (recebe o ouro inicial de [gameplay] starting_gold).
--
-- character_wallet: uma linha por personagem.
-- character_items: uma linha por item (id do conteúdo, content/[[item]]), na ordem do inventário.

CREATE TABLE character_wallet (
    account_id BIGINT UNSIGNED NOT NULL,
    gold       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_at BIGINT          NOT NULL,
    PRIMARY KEY (account_id),
    CONSTRAINT fk_wallet_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;

CREATE TABLE character_items (
    account_id BIGINT UNSIGNED NOT NULL,
    item_id    VARCHAR(64)     NOT NULL COMMENT 'id do item em content/ (a-z, 0-9, _)',
    quantity   INT UNSIGNED    NOT NULL,
    sort_order INT UNSIGNED    NOT NULL DEFAULT 0 COMMENT 'posição no inventário',
    updated_at BIGINT          NOT NULL,
    PRIMARY KEY (account_id, item_id),
    CONSTRAINT fk_items_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE,
    CONSTRAINT chk_items_quantity CHECK (quantity >= 1)
) ENGINE = InnoDB DEFAULT CHARSET = ascii COLLATE = ascii_bin;
