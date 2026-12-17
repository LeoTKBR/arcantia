# ADR 0013 — Chat global gravado, curva de níveis, XP por diferença e rates

- **Status:** aceito
- **Data:** 2026-12-17

## Contexto

O dono do servidor precisa de um chat que todos vejam, com registro permanente, e de controlar o ritmo do
jogo: experiência, saque, reaparecimento de criaturas e quanto rende derrotar outro jogador no
`pvp_enforced`. O XP fixo por abate (`pvp_kill_xp`) não refletia o quanto a vítima tinha evoluído.

## Decisão

### Curva de níveis

Cada nível tem a própria barra, de 0 a `level_xp_base × nível²` (100, 400, 900...). O banco guarda o **total**
(soma das barras cheias + a atual) e o nível é derivado dele.

| Nível | Barra | Total para chegar nele |
|---|---|---|
| 1 | 0 a 100 | 0 |
| 2 | 0 a 400 | 100 |
| 3 | 0 a 900 | 500 |
| 5 | 0 a 2.500 | 3.000 |
| 10 | 0 a 10.000 | 28.500 |
| 11 | 0 a 12.100 | 38.500 |

A experiência para na barra cheia do `max_level`.

### Experiência por abate (`pvp_enforced`)

1. Só rende se a vítima tiver **mais experiência total** que o matador: mesmo nível com mais experiência, ou
   nível maior.
2. A vítima pode estar no máximo `pvp_max_level_diff` níveis acima (padrão 5; 0 = sem limite).
3. Ganho = (total da vítima − total do matador) × `[rates] exp`. A vítima não perde experiência.

Exemplo com o padrão: nível 5 derrota nível 10 (ambos no início da barra) = 28.500 − 3.000 = **25.500**; nível 5
derrota nível 11 = nada. Todo abate fica em `pvp_kills`, mesmo quando rende 0.

### Rates (`[rates]`, padrão 1.0)

- `exp`: todo ganho de experiência (criaturas e abates).
- `loot`: chance de cada item e ouro. O que passa de 100% vira sorteio extra; frações são sorteadas, então a
  média é exata.
- `spawn`: **velocidade** com que criaturas derrotadas renascem (2 = metade do tempo, nunca menos de 6 s). Não
  muda a quantidade no mapa, que é a de `content/` (`count`).

### Chat

- Global: ignora a área de interesse. Vai para o log e para `chat_messages` (migração 0011), por uma fila
  separada da dos saves e gravada em lotes.
- Quem entra recebe as últimas `history_on_join` mensagens. Limite de envio por conta. Retenção configurável
  (padrão: para sempre).

## Consequências

- Protocolo v4: launcher, mod e servidor precisam da mesma versão.
- Personagens anteriores mantêm a experiência total, mas o nível é recalculado pela curva nova (ex.: 4.500 de
  experiência era nível 10 e passa a ser nível 5).
- `pvp_kill_xp` e `pvp_level_scaling` continuam aceitas no `server.toml`, sem efeito e com aviso no log.
- Com `exp` acima de 1, o matador passa a vítima a cada abate, e dois jogadores combinados conseguem subir
  alternando derrotas. Com `exp = 1` isso não acontece: o matador só alcança a vítima.
- As mensagens do chat são dados dos jogadores: ficam só no servidor e somem com a conta (`ON DELETE
  CASCADE`). Os arquivos de `data/logs` não são apagados pela retenção.
