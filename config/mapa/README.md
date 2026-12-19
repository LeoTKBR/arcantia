# Mapa do servidor: portas, baús, teleportes, viagem rápida, zonas e spawns

O dono do servidor define aqui **o que existe no mundo além do jogo**: objetos (cenário, portas, baús,
textos), teleportes, pontos de viagem rápida, zonas com regras próprias, criaturas/NPCs colocados pelo
mapa, regras sobre o que é nativo do jogo e onde personagens novos começam. Tudo fica em arquivos
`.toml` dentro da pasta `mapa/`, ao lado do `server.toml` (chave `map_dir`).

- O servidor lê **todos** os `.toml` da pasta e das subpastas, em ordem alfabética, e **soma** tudo
  (camadas). Cada arquivo pode ter quantas entradas quiser de cada tipo.
- O **editor do painel** (aba Mapa) grava só `mapa/mundo.toml`. Os outros arquivos são camadas escritas
  à mão: o editor mostra o que está neles, mas não os altera. Publicar pelo painel vale na hora para
  quem está online, sem reiniciar.
- Ao iniciar (e ao publicar), o servidor valida tudo e **recusa** o mapa se houver erro. Erro de sintaxe
  TOML cita o arquivo; erro de validação (feita no mapa já somado) cita a entrada e o campo, não o
  arquivo (ex.: `objeto "porta_x": item "chave" não existe no conteúdo`).
- Campos desconhecidos são erro, para pegar erros de digitação.
- Unidades: posições e distâncias em **centímetros** (100 = 1 metro), coordenadas do jogo `[x, y, z]`;
  rotações em graus; tempos em segundos. No painel (aba Jogadores) a posição aparece em metros.
- `id` aceita `a-z`, `0-9` e `_` (até 64 caracteres) e é único por tipo. **Mantenha o `id`** ao
  editar: é ele que faz o servidor reconhecer "o mesmo objeto" e só atualizar o que mudou.
- `enabled = false` desliga uma entrada sem apagar (ela some do mundo).
- O exemplo comentado está em `exemplo.toml` (em `modelos/mapa` no pacote do servidor).

## Origem → alcance → destino (teleportes e viagem rápida)

Todo sistema que leva o jogador a outro lugar tem três partes, com os mesmos nomes no editor e nos
comentários do `exemplo.toml`:

- **origem**: de onde o teleporte é (onde o jogador precisa estar, ou onde fica o marcador);
- **alcance**: a que distância da origem ele vale;
- **destino**: a posição para onde o jogador é levado e o giro (para onde fica virado).

| Sistema | Origem (de onde é) | Alcance (a que distância vale) | Destino (para onde leva) |
|---|---|---|---|
| Teleporte `[[teleport]]` | `position` | `radius` (pisar na área, esfera) | `destination` + `destination_yaw` |
| Viagem rápida `[[waypoint]]` | `position` (o marcador) | `discover_radius` (descobre o ponto; a viagem sai de qualquer lugar) | `arrival` + `arrival_yaw` (sem eles: o marcador, com o `yaw`) |
| Renascer da zona `[[zone]]` | a zona (`center`) | `radius` / `size` | `respawn` (giro: o que o jogador tinha) |
| Nascimento `[[player_spawn]]` | — | — | `position` + `yaw` |
| Painel (aba Mapa → Ao vivo → Teleportar) | onde o jogador está | — | o ponto escolhido no editor |
| Mod (`player.teleport`, `arcantia.map.teleport`) | onde o jogador está | — (o mod pode conferir o seu) | a coordenada que o mod passa |

Quem é derrotado reaparece, nesta ordem: `respawn` da zona onde caiu → `[[player_spawn]]` padrão →
`[gameplay] respawn_point` → onde caiu. A tabela completa, com o que o jogador vê em cada caso, está em
`docs/map.md` ("Todos os teleportes do jogo").

O servidor recusa o mapa quando um destino fica fora do mundo, em `[0, 0, 0]` (campo esquecido) ou,
no teleporte, dentro do próprio raio (o jogador chegaria em cima dele).

## Objetos: `[[object]]`

| Campo | Padrão | O que é |
|---|---|---|
| `id` | — | identificador |
| `type` | `"prop"` | `"prop"` (cenário), `"door"` (porta), `"chest"` (baú), `"label"` (texto) |
| `name` | `""` | nome exibido (dica de interação) |
| `archetype` | `""` | classe do jogo que o mod cria (ex.: `"BP_Door_Template_C"`). Obrigatória em `prop`, `door` e `chest` |
| `position` | — | `[x, y, z]` |
| `rotation` | `[0, 0, 0]` | `[pitch, yaw, roll]` em graus |
| `scale` | `[1, 1, 1]` | entre 0 e 100 |
| `collision` | `true` | `false` = dá para atravessar |
| `tags` | `[]` | marcadores livres (organização, filtros dos mods) |

O servidor só confere o **formato** de `archetype`; se a classe não existir no jogo, o mod avisa e não
cria o objeto. Para interagir com uma porta ou baú, o jogador precisa estar a até **4 m** dele (a
posição que vale é a que o servidor conhece).

### Portas: `[object.door]`

| Campo | Padrão | O que é |
|---|---|---|
| `open` | `false` | começa aberta |
| `locked` | `false` | começa trancada |
| `key_item` | — | item de `content/` que abre a porta trancada (continua no inventário) |
| `level_required` | `0` | nível mínimo para abrir |
| `auto_close_secs` | `0` | fecha sozinha depois de tantos segundos aberta (0 = fica aberta) |

- Interagir **abre** a porta fechada e **fecha** a aberta. Qualquer um fecha.
- Porta **trancada**: abre para quem tem a `key_item` (e o nível). Sem `key_item`, abre para quem tem
  o `level_required`; trancada sem chave e sem nível só abre por um mod ou pelo painel.
- Abrir com a chave **não destranca**: ao fechar (pela mão de alguém ou por `auto_close_secs`) ela
  volta a ficar trancada.
- Quem não pode abrir recebe um aviso: "Trancada: precisa de Chave X.", "Esta porta exige o nível 5.".
- O estado (aberta/fechada/trancada) é de todos e volta ao do arquivo quando o servidor reinicia ou
  quando a porta é editada.

### Baús: `[object.chest]`

| Campo | Padrão | O que é |
|---|---|---|
| `loot` | `[]` | `[{ item, chance, min, max }]`, como o saque das criaturas |
| `gold` | `{ min = 0, max = 0 }` | ouro sorteado |
| `respawn_secs` | `600` | tempo para o baú encher de novo (0 = nunca: uma vez só) |
| `shared` | `false` | `true` = um saque para todos (o primeiro leva); `false` = cada **conta** saqueia uma vez |
| `level_required` | `0` | nível mínimo para abrir |

- O sorteio é do servidor e usa `[rates] loot` (multiplica a chance e o ouro). Itens e ouro vão para o
  inventário e são gravados no banco; o que não couber na mochila se perde, como no saque de criaturas.
- Baú vazio avisa: "Este baú está vazio. Volte em 12 min.".
- Quem já saqueou o quê fica **na memória**: reiniciar o servidor enche todos os baús de novo.

### Textos: `[object.label]`

| Campo | Padrão | O que é |
|---|---|---|
| `text` | — | o texto (até 200 caracteres) |
| `color` | `[255, 255, 255, 255]` | RGBA |

## Teleportes: `[[teleport]]`

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` aparece como motivo ("Para Hogsmeade") |
| `position` | — | **origem**: centro da área de entrada |
| `radius` | `150` | **alcance**: raio da área (esfera) |
| `destination` | — | **destino**: para onde vai (fora do `radius`) |
| `destination_yaw` | `0` | para onde fica virado ao chegar |
| `level_required` | `0` | nível mínimo (quem não tem recebe um aviso) |
| `cooldown_secs` | `3` | espera entre dois usos pelo mesmo jogador |
| `archetype` | — | objeto do jogo que marca a área (opcional) |

```toml
[[teleport]]
id = "praca_para_hogsmeade"
name = "Para Hogsmeade"
position = [357102.0, -456700.0, -78069.0]       # origem: centro da área de entrada
radius = 150.0                                   # alcance: 1,5 m em volta da origem
destination = [385297.0, -521400.0, -81896.0]    # destino: onde o jogador aparece
destination_yaw = 180.0                          # e para onde fica virado
```

Pisar na área leva o jogador ao destino. Para usar de novo, ele precisa **sair** da área antes (assim
dois teleportes de ida e volta não ficam se chamando). Todo teleporte e ponto de viagem aparece no
mundo como um objeto (com ou sem `archetype`), para o mod poder marcá-lo.

## Pontos de viagem rápida: `[[waypoint]]`

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` obrigatório (aparece no menu de viagem) |
| `position`, `yaw` | — | **origem**: o marcador do ponto e o giro dele |
| `discover_radius` | `800` | **alcance**: chegar a essa distância (no plano) descobre o ponto |
| `arrival` | — | **destino**: onde o jogador chega ao viajar; sem ele, chega no marcador |
| `arrival_yaw` | — | giro na chegada; sem ele, o `yaw` do marcador |
| `unlocked` | `false` | já vem descoberto para todos |
| `archetype` | — | objeto do jogo que marca o ponto (opcional) |

```toml
[[waypoint]]
id = "hogsmeade"
name = "Hogsmeade"
position = [385297.0, -521900.0, -81896.0]   # origem: o braseiro
discover_radius = 1500.0                     # alcance: descobre a 15 m
arrival = [385297.0, -521600.0, -81896.0]    # destino: 3 m do braseiro, fora dele
arrival_yaw = 90.0                           # virado para +Y, de costas para o braseiro
```

Sem `arrival` (como `praca_do_encontro` no exemplo), o destino é o próprio marcador.

- Descobrir mostra "Ponto de viagem descoberto: X" e fica **gravado no personagem** (banco).
  Interagir com o marcador também descobre.
- Viajar sai de qualquer lugar (menu de viagem, F8), exige o ponto descoberto e **não** funciona
  durante um combate (o mesmo tempo de `[gameplay]` que segura o logout em combate). Leva ao destino
  (`arrival`) ou, sem ele, ao marcador.
- Apagar um ponto do mapa não apaga a descoberta: se ele voltar com o mesmo `id`, continua conhecido.

## Zonas: `[[zone]]`

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` aparece ao entrar |
| `shape` | `"circle"` | `"circle"` (usa `radius`) ou `"box"` (usa `size` e `yaw`) |
| `center` | — | centro |
| `radius` | `2000` | raio do círculo |
| `size` | `[4000, 4000]` | `[largura, profundidade]` do retângulo |
| `yaw` | `0` | giro do retângulo, em graus |
| `pvp` | — | `"no_pvp"`, `"pvp"` ou `"pvp_enforced"`; ausente = o `pvp_mode` do servidor |
| `safe` | `false` | área segura: nenhum jogador sofre dano aqui, nem de criaturas (que também o ignoram) |
| `announce` | `true` | mostra "Você entrou em X." / "Você saiu de X." |
| `respawn` | — | `[x, y, z]`: **destino** de quem é derrotado dentro da zona (a origem e o alcance são a própria zona) |
| `priority` | `0` | zonas sobrepostas: vale a de maior prioridade (empate: a que vem depois) |

- Zonas valem no **plano** (a altura não conta).
- Entre dois jogadores em zonas diferentes, vale o modo **mais restrito** dos dois lugares: quem está
  numa zona sem PvP não fere nem é ferido.
- `safe` protege **jogadores**; criaturas dentro de uma zona segura continuam podendo ser atacadas.

## Spawns do mapa: `[[spawn]]`

O mesmo formato de `content/spawns` (`id`, `entity`, `position`, `yaw`, `count`, `radius`,
`respawn_secs`, `enabled`). A diferença é que vêm com o mapa: publicar um mapa sem o spawn tira as
criaturas/NPCs do mundo, e publicar com ele as coloca, sem reiniciar. O `id` não pode repetir um de
`content/`. No máximo 5.000 criaturas/NPCs somando todos os spawns do mapa.

## Nascimento: `[[player_spawn]]`

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | |
| `position`, `yaw` | — | **destino**: onde o personagem aparece e para onde fica virado (não há origem nem alcance) |
| `default` | `false` | o primeiro marcado é usado; sem nenhum marcado, vale o primeiro da lista |

O ponto padrão (`default = true`, ou o primeiro `[[player_spawn]]` se nenhum for marcado) é onde
**personagens novos** começam e onde reaparece quem é derrotado fora
de uma zona com `respawn` (antes do `[gameplay] respawn_point`). Sem nenhum, nada muda: o jogo decide
onde o personagem novo começa.

Ordem do renascimento: `respawn` da zona onde caiu → `player_spawn` padrão → `[gameplay] respawn_point`
→ onde caiu.

## Regras do que é nativo: `[[native]]`

| Campo | Padrão | O que é |
|---|---|---|
| `class` | — | classe do jogo, com `*` opcional (`"BP_HW_*Armor*"`) |
| `center`, `radius` | `[0,0,0]`, `0` | raio no plano; 0 = o mapa todo |
| `action` | `"keep"` | `"keep"` (fica), `"hide"` (sai de cena), `"passable"` (visível, sem colisão) |
| `note` | `""` | anotação sua |

O mod aplica estas regras antes da regra padrão dele (que tira do mundo a população do modo história).
Quando várias casam, vale a de raio menor; empate = a última. No máximo 512 regras.

## Limites

- 100.000 entradas no mapa todo; 512 pontos de viagem; 512 regras nativas; 5.000 criaturas/NPCs de spawns.
- Textos (`name`, `label.text`) com até 200 caracteres, sem caracteres de controle.
- Coordenadas até 10.000.000 cm em cada eixo; onde o **jogador** vai parar (`destination` dos teleportes,
  `position` e `arrival` dos pontos de viagem, `respawn` das zonas, `player_spawn`) até 2.000.000 cm.
