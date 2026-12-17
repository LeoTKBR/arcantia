-- 0012: experiência por abate em 64 bits.
--
-- O abate em pvp_enforced passou a valer a diferença de experiência total entre vítima e matador,
-- multiplicada por [rates] exp: em níveis altos isso passa do limite de INT UNSIGNED (~4,3 bilhões).

ALTER TABLE pvp_kills
    MODIFY COLUMN xp_awarded BIGINT UNSIGNED NOT NULL DEFAULT 0;
