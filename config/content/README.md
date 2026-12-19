# Conteúdo do servidor: criaturas, NPCs, spawns, itens e feitiços

O dono do servidor define aqui os monstros (inclusive os **personalizados**), os NPCs, os pontos onde
eles aparecem, os itens (saque e lojas) e os feitiços. Tudo fica em arquivos `.toml` dentro da pasta
`content/`, ao lado do `server.toml` (chave `content_dir`).

- O servidor lê **todos** os `.toml` da pasta e das subpastas. A organização é livre; o padrão é
  `criaturas/`, `npcs/`, `spawns/`, `itens/` e `feiticos/`.
- Um arquivo pode ter quantas entradas quiser de cada tipo (`[[creature]]`, `[[npc]]`, `[[spawn]]`,
  `[[item]]`, `[[spell]]`).
- Ao iniciar, o servidor valida tudo e **não sobe** se houver erro. A mensagem diz o arquivo, a
  entrada e o campo (ex.: `criatura "troll": leash_radius deve ser >= aggro_radius`).
- Campos desconhecidos são erro, para pegar erros de digitação (`helth = 10` não passa).
- Unidades: distâncias e posições em **centímetros** (unidade da engine: 100 = 1 metro); tempos em
  segundos.

## Como o servidor usa este conteúdo

- **Spawns** viram entidades no mundo ao ligar o servidor (cada uma com id, vida e casa). Com
  `count > 1` e `radius > 0`, elas se espalham pelo círculo.
- **IA** (`[gameplay] simulate_creatures = true`): criatura `hostile` persegue o jogador vivo mais perto
  dentro do `aggro_radius` e ataca com a habilidade pronta de maior dano ao alcance, ou com o golpe
  básico (`damage`, a cada 2 s, colada no alvo); `neutral` só revida; `friendly` e NPCs nunca atacam.
  Passou do `leash_radius` (distância da casa), a criatura desiste, volta e recupera a vida.
  O servidor não conhece o terreno: o movimento é em linha reta e o jogo ajusta ao chão.
- **Derrota**: o corpo fica 5 s e a criatura reaparece em casa depois de `respawn_secs`. Quem deu o
  golpe final recebe `experience`, o `gold` e o `loot` sorteados (gravados no banco).
- **Rates** (`[rates]` do `server.toml`): os valores daqui são a base 1x. `exp` multiplica `experience`;
  `loot` multiplica a `chance` de cada item e o `gold`; `spawn` divide o `respawn_secs` das criaturas (nunca
  abaixo de 6 s, a não ser que o próprio conteúdo peça menos). `count` e NPCs não mudam.
- **Dano**: `amount` do feitiço × (1 − resistência da escola) × diferença de nível (±5% por nível,
  entre 50% e 150%).
- **Lojas**: NPCs `merchant` vendem o `shop` para quem estiver perto: 5 m de alcance, mais a folga de rede
  do servidor (+15% +1,5 m), ou seja, a compra é aceita a até ~7,25 m. O estoque é por NPC e não repõe até o
  servidor reiniciar.
- **Réplica**: cada jogador recebe as entidades a até `[gameplay] view_distance` (no máximo
  `max_visible_entities`, as mais perto primeiro).

## Identificadores

`id` aceita `a-z`, `0-9` e `_`, com até 64 caracteres, e deve ser único por tipo (criaturas e NPCs
dividem o mesmo espaço de ids). Spawns referenciam criaturas e NPCs pelo `id`; `loot` e `shop`
referenciam itens pelo `id`.

## `[[creature]]`: criatura ou monstro

| Campo | Tipo | Padrão | Regra / significado |
|---|---|---|---|
| `id` | texto | obrigatório | identificador único |
| `name` | texto | obrigatório | nome exibido (1 a 64 caracteres) |
| `archetype` | texto | obrigatório | modelo do jogo que representa a criatura (ver [Modelos](#modelos-archetype); ex.: `BP_Troll_Forest_C`) |
| `level` | inteiro | `1` | 1 a 100 |
| `health` | número | obrigatório | vida, > 0 |
| `attitude` | `hostile` / `neutral` / `friendly` | `hostile` | `hostile` ataca quem entra no `aggro_radius`; `neutral` só revida; `friendly` nunca ataca |
| `scale` | número | `1.0` | tamanho visual, 0.1 a 10 |
| `speed` | número | `300` | cm/s |
| `aggro_radius` | número | `1500` | distância (cm) em que percebe jogadores |
| `leash_radius` | número | `4000` | distância máxima do spawn antes de voltar; deve ser ≥ `aggro_radius` |
| `respawn_secs` | inteiro | `300` | tempo para renascer depois de derrotada |
| `damage` | `{ min, max }` | obrigatório | dano por golpe básico, `0 ≤ min ≤ max` |
| `resistances` | tabela `escola = 0..1` | vazio | 0 = nenhuma, 1 = imune (ex.: `{ fogo = 0.5 }`) |
| `experience` | inteiro | `0` | XP ao derrotar |
| `gold` | `{ min, max }` | sem ouro | ouro sorteado para quem derrota, `min ≤ max` |
| `tags` | lista de textos | vazio | marcadores livres (`"chefe"`, `"noturna"`) |

### `[[creature.abilities]]`: habilidades

| Campo | Tipo | Padrão | Regra |
|---|---|---|---|
| `id` | texto | obrigatório | único dentro da criatura |
| `name` | texto | `""` | nome exibido |
| `damage` | número | obrigatório | ≥ 0 |
| `range` | número | obrigatório | alcance em cm, > 0 |
| `cooldown_secs` | número | obrigatório | ≥ 0 |
| `school` | texto | `"fisico"` | escola/elemento; casa com `resistances` |

### `[[creature.loot]]`: itens que podem cair

| Campo | Tipo | Padrão | Regra |
|---|---|---|---|
| `item` | id | obrigatório | `id` de um `[[item]]` definido |
| `chance` | número | obrigatório | probabilidade de 0 a 1 |
| `min` / `max` | inteiro | `1` / `1` | `0 ≤ min ≤ max` e `max ≥ 1`. `min = 0`: mesmo quando a `chance` acerta, às vezes não cai nada |

## `[[npc]]`: personagens não jogáveis

| Campo | Tipo | Padrão | Regra / significado |
|---|---|---|---|
| `id`, `name`, `archetype` | texto | obrigatórios | como em criaturas |
| `role` | `ambient` / `merchant` / `quest_giver` / `trainer` / `guard` | `ambient` | papel do NPC |
| `attitude` | `hostile` / `neutral` / `friendly` | `friendly` | |
| `dialogue` | lista de textos | vazio | falas (1 a 500 caracteres cada) |
| `shop` | lista `{ item, price, stock }` | vazio | só para `role = "merchant"`; `item` = `id` de um `[[item]]`; sem `stock` = estoque infinito |
| `invulnerable` | sim/não | `true` | se pode ser atacado |
| `tags` | lista de textos | vazio | marcadores livres |

## `[[item]]`: itens

Todo item citado em `loot` ou `shop` deveria ter um `[[item]]`. Se faltar (por exemplo, conteúdo de uma
versão anterior do servidor), ele vira um **item implícito**: o nome exibido é o próprio `id`, `max_stack = 99`,
e o servidor registra um aviso no log ao subir, com o arquivo de origem. Defina o `[[item]]` para tirar o aviso.
O catálogo tem no máximo 256 itens (vai inteiro para o jogador ao entrar).

| Campo | Tipo | Padrão | Regra / significado |
|---|---|---|---|
| `id` | texto | obrigatório | identificador único |
| `name` | texto | obrigatório | nome exibido (1 a 64 caracteres) |
| `description` | texto | `""` | até 500 caracteres |
| `max_stack` | inteiro | `99` | máximo de unidades no inventário (1 a 9999) |
| `value` | inteiro | `0` | valor de referência em ouro |

Cada personagem tem até 64 itens diferentes. Saque que não cabe (inventário cheio ou acima do
`max_stack`) é perdido.

## `[[spell]]`: feitiços

O jogador lança o feitiço normalmente no jogo; o mod reconhece qual foi pelo `effect` e relata ao
servidor, que confere tudo e decide o resultado. Máximo de 64 feitiços.

| Campo | Tipo | Padrão | Regra / significado |
|---|---|---|---|
| `id` | texto | obrigatório | identificador único |
| `name` | texto | obrigatório | nome exibido (1 a 64 caracteres) |
| `kind` | `damage` / `heal` | `damage` | causa dano ou cura (o lançador ou outro jogador) |
| `school` | texto | `"fisico"` | escola/elemento; casa com `resistances` das criaturas |
| `effect` | texto | obrigatório | classe do feitiço **no jogo** (do dump, ex.: `ConfringoSpellTool`) |
| `amount` | número | obrigatório | dano ou cura base (0 a 1.000.000) |
| `range` | número | obrigatório | alcance em cm, > 0 (o servidor tolera +15% +1,5 m pelo atraso de rede) |
| `cooldown_secs` | número | `0` | recarga (0 a 3600) |
| `level_required` | inteiro | `1` | nível mínimo do personagem |

Regras aplicadas pelo servidor a cada lançamento: o feitiço existe, o jogador está vivo, tem o nível,
a recarga acabou, o alvo está ao alcance **da posição que o servidor conhece** (nunca a que o cliente
diz) e, contra jogadores, `[gameplay] pvp_mode` permite e o alvo não está protegido. Lançar um feitiço
de dano encerra a proteção de quem acabou de reaparecer.

Classes de feitiço confirmadas no dump atual (`Phoenix.<Nome>SpellTool`): `ConfringoSpellTool`,
`IncendioSpellTool`, `DiffindoSpellTool`, `StupefySpellTool`, `ExpelliarmusSpellTool`,
`GlaciusSpellTool`, `DepulsoSpellTool`, `DescendoSpellTool`, `FlipendoSpellTool`, `ReparoSpellTool`
(usado pela cura do exemplo). Não use `EpiskeySpellTool`: o jogo não deixa o jogador lançá-lo. Para procurar outras: `cargo run -p arcantia-sdk-gen -- find "SpellTool"`.

## `[[spawn]]`: onde as coisas aparecem

| Campo | Tipo | Padrão | Regra / significado |
|---|---|---|---|
| `id` | texto | obrigatório | identificador único |
| `entity` | id | obrigatório | `id` de uma criatura ou NPC definido |
| `position` | `[x, y, z]` | obrigatório | posição no mundo, em cm (até ±1.000.000) |
| `yaw` | número | `0` | direção em graus |
| `count` | inteiro | `1` | quantas entidades (1 a 50) |
| `radius` | número | `0` | espalha as `count` entidades num círculo deste raio (cm) |
| `respawn_secs` | inteiro | da criatura | sobrescreve o `respawn_secs` da criatura (NPCs atacáveis: padrão 60) |
| `enabled` | sim/não | `true` | `false` desliga o spawn sem apagar |

Para descobrir uma posição, ande até o lugar no jogo conectado ao servidor: o painel (aba Jogadores)
mostra a posição de cada jogador em **metros** (multiplique por 100 para usar aqui).

## Exemplo mínimo de monstro personalizado

```toml
[[creature]]
id = "lobo_espectral"
name = "Lobo Espectral"
archetype = "BP_Wolf_White_C"
level = 8
health = 600.0
damage = { min = 12.0, max = 20.0 }
resistances = { gelo = 0.8 }
experience = 120

[[spawn]]
id = "matilha_da_floresta"
entity = "lobo_espectral"
position = [388500.0, -518500.0, -81900.0]
count = 4
radius = 800.0
```

## Modelos (`archetype`)

O `archetype` é o nome de uma classe do jogo, com o `_C` no final. Para pessoas use
`Classe:Personagem`: o segundo nome escolhe a aparência (ver `npcs/exemplos.toml`).

| Tipo | Classes |
|---|---|
| Trolls | `BP_Troll_Forest_C`, `BP_Troll_River_C`, `BP_Troll_Armored_C`, `BP_Troll_Armored_02_C`, `BP_Troll_Armored_03_C` |
| Lobos | `BP_Wolf_C`, `BP_Wolf_Black_C`, `BP_Wolf_White_C`, `BP_AnimagusWolf_C`, `BP_DW_Wolf_C` |
| Aranhas | `BP_Spider_Venomous_C`, `BP_Spider_VenomousBaby_C`, `BP_Spider_VenomousTank_C`, `BP_Spider_Venomous_Sniper_C`, `BP_Spider_Venomous_Spitter_C`, `BP_Spider_Woodlouse_C`, `BP_Spider_Accromantula_C` |
| Duendes | `BP_Goblin_Grunt_C`, `BP_Goblin_Assassin_C`, `BP_Goblin_Mage_C`, `BP_Goblin_Sniper_C`, `BP_Goblin_Chieftain_C` |
| Outros | `BP_Inferi1_C`, `BP_Dugbog_Coastal_Corrupted_C`, `BP_Dugbog_Lake_Corrupted_C`, `BP_Dugbog_Marsh_Corrupted_C` |

Testados no jogo até agora: os dos arquivos de exemplo. Se o nome não existir, o servidor sobe, mas a
criatura não aparece para os jogadores e o log do mod diz qual modelo faltou. Para procurar outros:
`cargo run -p arcantia-sdk-gen -- find "BP_Wolf" --limit 200`.
