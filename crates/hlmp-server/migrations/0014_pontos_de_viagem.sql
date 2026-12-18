-- 0014: pontos de viagem rápida do mapa do servidor que cada personagem já descobriu.
--
-- O mapa (pasta mapa/) define os pontos; aqui fica só quem chegou perto de cada um. Um ponto que
-- sai do mapa deixa a linha sem efeito (volta a valer se ele for recolocado com o mesmo id).

CREATE TABLE character_waypoints (
    account_id    BIGINT UNSIGNED NOT NULL,
    waypoint_id   VARCHAR(64)     NOT NULL COMMENT 'id do ponto no mapa (a-z, 0-9, _)',
    discovered_at BIGINT          NOT NULL,
    PRIMARY KEY (account_id, waypoint_id),
    CONSTRAINT fk_waypoints_character FOREIGN KEY (account_id)
        REFERENCES characters (account_id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = ascii COLLATE = ascii_bin
  COMMENT = 'Pontos de viagem rápida descobertos';
