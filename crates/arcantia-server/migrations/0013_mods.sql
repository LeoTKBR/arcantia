-- 0013: o que os mods do servidor guardam (arcantia.storage).
--
-- Uma linha por chave de cada mod, com o valor em JSON. Sem chave estrangeira: o dado é do mod, não
-- de uma conta. Nome do mod e chave em bytes (UTF-8), para "a", "A" e "a " serem chaves diferentes.
-- Desinstalar um mod não apaga o que ele guardou.

CREATE TABLE mod_storage (
    mod_id      VARBINARY(64)  NOT NULL COMMENT 'Pasta do mod',
    storage_key VARBINARY(512) NOT NULL COMMENT 'Até 128 caracteres',
    value       TEXT           NOT NULL COMMENT 'JSON, até 16 KiB',
    updated_at  BIGINT         NOT NULL,
    PRIMARY KEY (mod_id, storage_key)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin
  COMMENT = 'Armazenamento dos mods';
