# Mapa do servidor

O **mapa do servidor é a fonte de verdade** de tudo o que é *sistema* no mundo: portas, baús, teleportes,
viagem rápida, zonas com regras próprias, criaturas/NPCs colocados pelo mapa, onde personagens novos começam
e o que fazer com o que é nativo do jogo. O jogo continua desenhando o terreno, os prédios e a luz (nada disso
trafega nem é copiado); o servidor decide e o mod **aplica**.

- Formato e leitura: `crates/arcantia-server/src/map` (`MapPack`, `validate_map`, `model.rs`).
- Regras no mundo: `crates/arcantia-server/src/world/map` (estado dentro do ator, sem `Mutex`).
- Protocolo (v6): `crates/arcantia-protocol/src/world_map.rs` e as variantes `// --- v6 ---` de `messages.rs`
  ([protocol.md](protocol.md#mapa-do-servidor-v6)).
- Editor: aba **Mapa** do painel ([painel.md](painel.md)).
- Mod: `crates/arcantia-mod/src/sync/map.rs` (puro) e `game/ue_bridge/map.rs` (jogo) ([mod-runtime.md](mod-runtime.md)).
- Exemplo comentado: [`config/mapa/exemplo.toml`](../config/mapa/exemplo.toml) (vai para `modelos/mapa` no
  pacote do servidor). Guia curto para o dono: [`config/mapa/README.md`](../config/mapa/README.md).

## Pasta, camadas e editor

- `map_dir` no `server.toml` (padrão `mapa`, ao lado do `server.toml`; no repositório, `config/mapa`).
- O servidor lê **todos** os `.toml` da pasta e das subpastas, em **ordem alfabética do caminho**, e soma tudo
  (camadas). Cada arquivo pode ter quantas entradas quiser de cada tipo. Pasta ausente = mapa vazio (nada muda
  no jogo).
- O editor do painel grava **só** `mapa/mundo.toml` (`EDITOR_FILE`), num temporário trocado de uma vez. Os outros
  arquivos são camadas escritas à mão: o editor mostra o que há neles, mas não altera.
- Ao iniciar e a cada publicação o servidor **valida** o mapa somado contra o `content/` (itens do saque, chaves,
  criaturas dos spawns). Com erro, o servidor não sobe (ou a publicação é recusada e o mapa anterior continua). A
  mensagem diz a entrada e o campo, em pt-BR.
- Campos desconhecidos são erro (`deny_unknown_fields`), para pegar erros de digitação.
- **Publicar** (`ServerHandle::apply_map`) vale na hora, sem reiniciar: o servidor manda a quem está online só a
  diferença (ver [Publicação](#publicação-e-ids-estáveis)).

Unidades: posições e distâncias em **centímetros** (100 = 1 m), coordenadas do jogo `[x, y, z]`; rotações em graus
`[pitch, yaw, roll]`; tempos em segundos. `id` aceita `a-z`, `0-9` e `_` (até 64) e é único **por tipo** de
entrada. `enabled = false` desliga a entrada sem apagá-la.

## Navegação: origem → alcance → destino

Todo sistema que **leva o jogador a outro lugar** segue o mesmo modelo, com os mesmos nomes no editor (grupos
**Origem**, **Alcance** e **Destino** no inspetor do teleporte e da viagem rápida; na zona, o campo
**Renascer (destino)**):

- **origem**: de onde o teleporte é (onde o jogador precisa estar, ou o marcador que ele encontra no mundo);
- **alcance**: a que distância da origem ele vale;
- **destino**: a posição para onde o jogador é levado e para onde fica virado ao chegar.

Sistema **novo** de navegação (no mapa, no painel ou num mod) segue o mesmo modelo: diga qual é a origem, qual é o
alcance (ou que não há) e qual é o destino, nos campos, no editor e nesta tabela.

### Todos os teleportes do jogo

| Sistema | Origem (de onde é) | Alcance | Destino (para onde vai) | Quando acontece | O que o jogador recebe | Evento `teleported` dos mods |
|---|---|---|---|---|---|---|
| Teleporte do mapa (`[[teleport]]`) | `position` (centro da área) | `radius` (esfera, em 3D) | `destination` + `destination_yaw` | ao **entrar** no alcance (conferido a ~10 Hz), se estiver "armado", com o `level_required` e fora do `cooldown_secs` | `Teleported`, motivo = `name` (vazio: "Teleporte") | sim |
| Viagem rápida (`[[waypoint]]`) | `position` (o marcador) | `discover_radius` (no plano): **descobre** o ponto; a viagem em si sai de qualquer lugar | `arrival` + `arrival_yaw`; sem eles, o marcador (`position` + `yaw`) | pelo menu de viagem (F8, `TravelTo`), para um ponto descoberto, vivo e fora de combate | `Teleported`, "Viagem rápida: <nome>" | sim |
| Renascer | a zona que vale onde o jogador caiu (a de maior prioridade) | `radius` ou `size` da zona (no plano) | 1. `respawn` da zona (giro: o de antes); 2. `[[player_spawn]]` padrão (com o `yaw` dele); 3. `[gameplay] respawn_point` (giro: o de antes); 4. onde caiu | ao reaparecer depois de derrotado | `Respawned` (não `Teleported`) | **não** (use `playerDied`) |
| Nascimento (`[[player_spawn]]`) | — | — | `position` + `yaw` do ponto padrão | personagem **novo** (sem posição gravada), ao entrar | `Welcome.character.spawn` | não |
| Painel (aba Mapa → Ao vivo → **Teleportar ▾**, ou clique direito → "Teleportar jogador para cá") | onde o jogador está | — | o centro da vista ou o ponto clicado (com a altura atual do jogador), a **origem** da entrada selecionada (com o giro dela) ou o **destino** da entrada selecionada | na hora (`ServerHandle::teleport_player`) | `Teleported`, "editor do mapa" | sim |
| Mod (`player.teleport`, `arcantia.map.teleport`; permissão `map`) | onde o jogador está (`player.position`) | — (o mod pode conferir um alcance próprio) | `x, y, z` + `yaw` passados pelo mod | na hora | `Teleported`, "Teleporte do servidor" | sim |

- Levar um jogador à **origem** de um teleporte do mapa (painel, mod) não o dispara: depois de qualquer teleporte ele
  fica "desarmado" até sair de todas as áreas.
- O renascer não passa por `World::teleport` (ver [Teleporte e janela de graça](#teleporte-e-janela-de-graça)): muda a
  posição do mesmo jeito, mas avisa com `Respawned` a quem está perto, e os mods não recebem `teleported`.
- Exemplo de mod que faz um "portal" por comando (origem = onde o jogador está, alcance conferido pelo próprio mod,
  destino = uma coordenada): [mods.md](mods.md#mapa-do-servidor).

Regras comuns a todo destino do mapa (`validate_map`; a mensagem diz a entrada e o campo):

- dentro de `validate::WORLD_BOUND` (2.000.000 cm em cada eixo), senão o teleporte seria recusado na hora;
- **não** em `[0, 0, 0]`: é o que um campo esquecido teria, e nada do mapa do jogo fica exatamente na origem
  (`destination`, `arrival`, `respawn`);
- o destino de um teleporte **não** pode ficar dentro do próprio alcance (`radius` em volta de `position`): o jogador
  chegaria em cima do teleporte e ficaria parado nele.

Destinos do painel e dos mods são conferidos na hora: fora de `WORLD_BOUND` ou não finitos, o mod recebe um erro
("posição fora dos limites do mundo") e o painel é ignorado pelo servidor (aviso no registro).

O destino é sempre decidido pelo **servidor**: ele muda a posição que conhece e manda `Teleported` (ver
[Teleporte e janela de graça](#teleporte-e-janela-de-graça)); o protocolo não muda com o destino separado.

## Tipos de entrada

### `[[object]]`: cenário, portas, baús e textos

| Campo | Padrão | O que é |
|---|---|---|
| `id` | — | identificador (mantenha ao editar: é o que liga "o mesmo objeto" entre publicações) |
| `type` | `"prop"` | `"prop"`, `"door"`, `"chest"` ou `"label"` |
| `name` | `""` | nome exibido (dica de interação, rótulo), até 200 caracteres |
| `archetype` | `""` | classe do jogo que o mod cria (ex.: `"BP_Door_Template_C"`); obrigatória menos em `label` |
| `position` | — | `[x, y, z]` |
| `rotation` | `[0, 0, 0]` | `[pitch, yaw, roll]` |
| `scale` | `[1, 1, 1]` | cada eixo entre 0 (exclusive) e 100 |
| `collision` | `true` | `false` = atravessável |
| `enabled` | `true` | |
| `tags` | `[]` | marcadores livres (organização no editor, filtros dos mods) |

O servidor só confere o **formato** de `archetype` (`validate::class_name`). Se a classe não existir no jogo, o mod
registra e não cria o objeto. Para descobrir classes: `cargo run -p arcantia-sdk-gen -- find <regex>`, o console de
desenvolvimento do mod (`near`, `classes`) ou a importação do editor.

#### Portas (`[object.door]`)

| Campo | Padrão | O que é |
|---|---|---|
| `open` | `false` | começa aberta |
| `locked` | `false` | começa trancada |
| `key_item` | — | item de `content/` que abre a porta trancada (precisa estar no inventário; não é gasto) |
| `level_required` | `0` | nível mínimo para **abrir** |
| `auto_close_secs` | `0` | fecha sozinha depois de tantos segundos aberta (0 = fica aberta) |

Regras (`world/map/doors.rs`):

- Interagir **abre** a porta fechada e **fecha** a aberta. Qualquer um perto fecha.
- **Porta trancada**: abre para quem tem a `key_item` e o nível. Sem `key_item`, basta o `level_required`. Trancada
  sem chave e sem nível só abre por um mod (`arcantia.map.setDoor`) ou pelo painel.
- **Abrir com a chave não destranca.** Ao fechar (pela mão de alguém ou por `auto_close_secs`) a porta volta a ficar
  trancada. Quem tira a tranca é um mod (`setDoor(id, "closed")`) ou uma nova publicação do mapa.
- Recusa vira `Notice` em pt-BR: "Trancada: precisa de Chave da Torre.", "Trancada: precisa do nível 10.",
  "Esta porta exige o nível 3.", "Trancada.".
- O estado é **um só para todos** e fica em memória: reiniciar o servidor, ou mudar a porta no mapa, a devolve ao
  estado do arquivo.

#### Baús (`[object.chest]`)

| Campo | Padrão | O que é |
|---|---|---|
| `loot` | `[]` | `[{ item, chance, min, max }]`, como o saque das criaturas |
| `gold` | `{ min = 0, max = 0 }` | ouro sorteado |
| `respawn_secs` | `600` | tempo para encher de novo (0 = nunca) |
| `shared` | `false` | `true` = um saque para todos (o primeiro leva); `false` = cada **conta** saqueia uma vez |
| `level_required` | `0` | nível mínimo para abrir |

Regras (`world/map/chests.rs`):

- O sorteio é do servidor (`economy::roll_loot`, com o `[rates] loot`), e o resultado entra no inventário pelo mesmo
  caminho do saque das criaturas: `ItemsReceived` + `Inventory` para o jogador e gravação via `PersistCmd`. O que não
  couber na mochila se perde.
- Não compartilhado: o baú aparece **aberto** só para quem já saqueou (o `opened` do `MapObjectsSpawned` é por
  jogador) e enche de novo para essa conta depois de `respawn_secs`. Compartilhado: aberto para todos até renascer.
- Baú vazio avisa "Este baú está vazio. Volte em 12 min." (ou "Este baú está vazio." quando não renasce).
- **Quem já saqueou fica em memória**, não no banco: reiniciar o servidor enche todos os baús de novo. Foi
  escolhido assim porque um baú é um recurso do mundo, não do personagem; se um dia precisar sobreviver a
  reinícios, entra numa migração nova.

#### Textos (`[object.label]`)

| Campo | Padrão | O que é |
|---|---|---|
| `text` | — | o texto (até 200 caracteres, sem controles) |
| `color` | `[255, 255, 255, 255]` | RGBA |

### `[[teleport]]`: áreas que levam o jogador a outro lugar

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` vai no `Teleported.reason` (vazio = "Teleporte") |
| `position` | — | **origem**: centro da área de entrada |
| `radius` | `150` | **alcance**: raio da área (**esfera**, em 3D) |
| `destination` | — | **destino**: para onde vai (dentro de `WORLD_BOUND`, fora do `radius`, não `[0, 0, 0]`) |
| `destination_yaw` | `0` | para onde fica virado ao chegar |
| `level_required` | `0` | nível mínimo (quem não tem recebe um aviso, uma vez por entrada na área) |
| `cooldown_secs` | `3` | espera entre dois usos pelo mesmo jogador |
| `archetype` | — | objeto do jogo que marca a área (opcional) |

- O **servidor** detecta quem está na área (a ~10 Hz, com a posição que ele conhece) e muda o jogador de lugar; o
  cliente só obedece ao `Teleported`. Com duas áreas sobrepostas, vale a de centro mais perto.
- Para usar de novo é preciso **sair** da área antes ("armar"): quem chega em cima de outro teleporte não é jogado de
  volta, e quem entra no mundo já dentro de uma área não é teleportado.
- Todo teleporte ativo aparece no mundo como um objeto `Teleport { radius, archetype }` (com ou sem `archetype`), para
  o mod poder marcar a área.

### `[[waypoint]]`: viagem rápida

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` obrigatório (aparece no menu de viagem) |
| `position`, `yaw` | — | **origem**: o marcador do ponto (centro da descoberta) e o giro dele |
| `discover_radius` | `800` | **alcance**: chegar a essa distância **no plano** descobre o ponto |
| `arrival` | — | **destino**: onde o jogador chega ao viajar; ausente = no marcador (`position`) |
| `arrival_yaw` | — | giro na chegada; ausente = `yaw` |
| `unlocked` | `false` | já vem descoberto para todos |
| `archetype` | — | objeto do jogo que marca o ponto (opcional) |

```toml
[[waypoint]]
id = "ponte"
name = "Ponte coberta"
position = [361000.0, -455000.0, -78000.0]   # origem: o marcador
discover_radius = 1200.0                     # alcance: descobre a 12 m
arrival = [361250.0, -455000.0, -78000.0]    # destino: 2,5 m à frente do marcador
arrival_yaw = 180.0                          # olhando de volta para ele
```

- `arrival` serve para o jogador **não** aparecer dentro do objeto que marca o ponto, numa parede ou no meio de uma
  escada. Mapas antigos (sem `arrival`) continuam iguais: chega no marcador, com o `yaw` dele.
- Descoberta a ~5 Hz, ou interagindo com o marcador (alcance = o maior entre 4 m e `discover_radius`). Mostra "Ponto de
  viagem descoberto: X", reenvia a lista `Waypoints` e grava no banco (`character_waypoints`, migração 0014). A chegada
  **não** descobre nada: só o marcador.
- `TravelTo` sai de **qualquer lugar** (menu de viagem) e só vale para ponto **ativo** e **descoberto** (ou
  `unlocked`), com o jogador vivo e **fora de combate** (o mesmo `COMBAT_TIMEOUT_SECS` que segura o logout). Recusa
  vira `Notice`. Aceito, leva ao **destino** (`arrival`/`arrival_yaw`, ou o marcador).
- **Sem alcance de uso separado** (avaliado e deixado de fora): a viagem não exige estar perto de nenhum ponto, e o
  único uso "de perto", interagir com o marcador, só descobre o ponto, o que o `discover_radius` já faz sozinho. A
  lista `Waypoints` que o cliente recebe leva a posição do **marcador** (para o menu e o mapa), não a chegada.
- Apagar um ponto do mapa não apaga a descoberta: se ele voltar com o mesmo `id`, continua conhecido.

### `[[zone]]`: áreas com nome e regras

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | `name` aparece ao entrar |
| `shape` | `"circle"` | `"circle"` (usa `radius`) ou `"box"` (usa `size` e `yaw`) |
| `center` | — | centro |
| `radius` | `2000` | raio do círculo |
| `size` | `[4000, 4000]` | `[largura, profundidade]` do retângulo, girado por `yaw` (graus) |
| `pvp` | — | `"no_pvp"`, `"pvp"` ou `"pvp_enforced"`; ausente = o `pvp_mode` do servidor |
| `safe` | `false` | área segura |
| `announce` | `true` | avisa "Você entrou em X. Área segura." / "Você saiu de X." |
| `respawn` | — | **destino** do renascer: quem cai dentro da zona (origem e alcance = a própria área) reaparece aqui (não `[0, 0, 0]`) |
| `priority` | `0` | zonas sobrepostas: vale a de maior prioridade; empate = a que vem **depois** no mapa |

- Zonas valem **no plano** (a altura não conta). A zona de cada jogador é recalculada a ~5 Hz; ao trocar, ele recebe
  `ZoneChanged` (o HUD mostra o nome) e os mods `zoneEntered`/`zoneLeft`.
- **PvP:** entre dois jogadores vale o modo **mais restritivo** dos dois lugares (`no_pvp` < `pvp` < `pvp_enforced`):
  quem está numa zona sem PvP não fere nem é ferido. O abate em `pvp_enforced` também usa esse modo.
- **`safe`:** nenhum **jogador** dentro dela sofre dano, nem de outro jogador (o feitiço é recusado com "o alvo está
  numa área segura") nem de criatura (a IA não escolhe como alvo quem está numa zona segura e o dano é descartado).
  Criaturas dentro de uma zona segura continuam podendo ser atacadas.

### `[[spawn]]`: criaturas e NPCs do mapa

O mesmo formato de `content/spawns` (`id`, `entity`, `position`, `yaw`, `count`, `radius`, `respawn_secs`,
`enabled`). Diferenças:

- Vêm com o mapa: publicar sem o spawn tira as criaturas/NPCs do mundo; publicar com ele as coloca; um spawn que
  **mudou** sai e entra de novo; os que não mudaram continuam vivos onde estão.
- O `id` não pode repetir um de `content/`. No máximo `MAP_SPAWNED_MAX` = 5.000 criaturas/NPCs somando os `count`.
- Ids de entidade próprios, a partir de `MAP_ENTITY_BASE` = 2.000.000.000 (os de `content/` começam em 1 e os de mods
  em `MOD_ENTITY_BASE`). Mods não podem removê-las (`removeEntity` só vale para as criadas por mods) e elas não contam
  no limite de entidades de mods.

### `[[player_spawn]]`: nascimento

| Campo | Padrão | O que é |
|---|---|---|
| `id`, `name` | — | |
| `position`, `yaw` | — | |
| `default` | `false` | o primeiro marcado vale (sem nenhum marcado, vale o primeiro da lista) |

- **Personagem novo** (sem posição gravada) começa no ponto padrão (`Welcome.character.spawn`). Sem
  `[[player_spawn]]`, nada muda: o jogo decide.
- **Renascimento**, nesta ordem: `respawn` da zona onde o jogador caiu → `player_spawn` padrão (com o `yaw` dele) →
  `[gameplay] respawn_point` → onde caiu.

### `[[native]]`: o que é nativo do jogo

| Campo | Padrão | O que é |
|---|---|---|
| `class` | — | classe do jogo, com `*` opcional (`"BP_HW_*Armor*"`, `validate::class_pattern`) |
| `center`, `radius` | `[0,0,0]`, `0` | raio no plano; 0 = o mapa todo |
| `action` | `"keep"` | `"keep"` (fica), `"hide"` (sai de cena: invisível e sem colisão), `"passable"` (visível, sem colisão) |
| `note` | `""` | anotação do dono (só no editor; não vai para o cliente) |

O mod aplica estas regras **antes** da regra padrão dele (que tira do mundo a população do modo história). Quando
várias casam, vale a de **menor raio**; empate = a **última**. O mod **nunca destrói** um ator nativo: só esconde ou
deixa atravessável. No máximo `NATIVE_RULES_MAX` = 512 regras.

## Do servidor para o cliente

```mermaid
sequenceDiagram
    participant E as Editor (painel)
    participant W as Mundo (ator)
    participant M as Mod (jogo)
    E->>W: apply_map(MapFile) (valida, calcula a diferença)
    M->>W: Hello
    W->>M: Welcome (character.spawn = player_spawn padrão, se novo)
    W->>M: NativeRules · Waypoints (com discovered deste jogador)
    loop ~4 Hz, se andou ou há pendências
        W->>M: MapObjectsSpawned / MapObjectsDespawned (lotes de 32)
    end
    M->>W: InteractObject { object } / TravelTo { waypoint }
    W->>M: MapObjectChanged (para quem conhece o objeto) · Notice · Teleported
    W->>M: ZoneChanged (ao trocar de zona)
    E->>W: apply_map(novo)
    W->>M: MapObjectsDespawned (removidos e alterados) · NativeRules · Waypoints
    W->>M: MapObjectsSpawned (alterados e novos, na passada seguinte)
```

### Publicação e ids estáveis

- O `MapObjectId` sai do par (tipo de entrada, `id` do TOML) e **não muda** enquanto o servidor estiver ligado, nem se
  o objeto sair do mapa e voltar. Objetos (`[[object]]`), teleportes e pontos de viagem ativos viram objetos do mundo.
- Numa nova publicação: removido → `MapObjectsDespawned`; novo → `MapObjectsSpawned`; **alterado em qualquer campo**
  → despawn e spawn de novo (o estado volta ao do arquivo: porta como no mapa, baú cheio). O que não mudou não é
  reenviado e mantém o estado.
- `NativeRules` e `Waypoints` são listas completas: vão logo depois do `Welcome` e de novo a cada publicação.

### Área de interesse dos objetos

- Os objetos ficam numa grade espacial (`interest::Grid`, célula = `view_distance`), montada a cada publicação (eles
  não andam).
- Um objeto **entra** a até `view_distance` do jogador e só **sai** depois de `view_distance × 1,1` (histerese de
  `VISIBILITY_HYSTERESIS` = 10%: não pisca na borda). No máximo `MAP_VISIBLE_MAX` = 1.024 por jogador, os mais perto
  primeiro.
- Cada jogador passa pela verificação ~4 vezes por segundo, com os jogadores **espalhados pelos ticks** (um pedaço
  deles em cada tick, por `player_id`), para nenhum tick pagar por todos. Só recalcula quem andou mais de metade da
  faixa de histerese, entrou, recebeu uma publicação ou foi teleportado; quem só tem lotes pendentes (o cálculo achou
  mais do que cabe numa passada) recebe os próximos sem recalcular. Cada passada manda até 4 lotes de
  `MAP_OBJECT_BATCH_MAX` = 32 objetos, os mais perto primeiro, e só quando a fila de saída tem folga
  (`OUTBOUND_HEADROOM`).

### Interação

- `InteractObject` é conferido com a posição que o **servidor** conhece: até `OBJECT_REACH_CM` = 400 cm do objeto
  (pontos de viagem: o maior entre isso e o `discover_radius`). Longe: "Chegue mais perto.". Jogador derrotado não
  interage.
- `MapObjectChanged` vai para todos que **conhecem** o objeto (baú não compartilhado: só para quem saqueou).

### Teleporte e janela de graça

Teleporte do mapa, viagem rápida, painel (`ServerHandle::teleport_player`) e mods (`arcantia.map.teleport`,
`player.teleport`) passam por `World::teleport`. O **renascer** (`World::respawn`) faz os passos 1, 3 e 4 do mesmo
jeito, mas no lugar do passo 2 manda `Respawned` a quem está perto (o mod local também põe o personagem no ponto) e
não gera o evento `teleported` dos mods.

1. A posição do jogador **no servidor** passa a ser o destino na hora (velocidade zerada, `yaw` do destino).
2. O cliente recebe `Teleported { position, yaw, reason }` (o mod põe o personagem no destino, mostra o `reason` e
   só volta a mandar a posição quando ele chega) e os mods recebem `teleported`.
3. Começa a **janela de graça** (`world/map/travel.rs`): datagramas que o cliente mandou antes de obedecer ainda chegam
   com a posição antiga e `seq` maior. Até o cliente confirmar (um estado a até `CONFIRM_CM` = 1.500 cm do destino) ou
   até `GRACE_SECS` = 5 s, estados longe do destino são **ignorados**: não puxam o jogador de volta, não disparam
   outro teleporte e não geram correção nem expulsão. Vencida a janela sem confirmação, o servidor volta a aceitar o
   que o cliente diz (o teleporte falhou no jogo e o servidor não tem como forçar).
4. Depois de um teleporte o jogador fica "desarmado" até sair de todas as áreas de teleporte.

Destinos fora de `validate::WORLD_BOUND` (2.000.000 cm) ou não finitos são recusados; a validação do mapa já recusa
`destination`, `waypoint.position`, `waypoint.arrival`, `zone.respawn` e `player_spawn.position` fora desse limite
(e `destination`, `arrival` e `respawn` em `[0, 0, 0]`; ver [Navegação](#navegação-origem--alcance--destino)).

### Importação do mapa do jogo (editor)

`ServerHandle::export_native_map(player, radius)` → `MapExportRequest { request, radius }` (raio entre 100 cm e
`MAP_EXPORT_RADIUS_MAX`) → o mod responde `MapExport { request, objects, done }` em pedaços de até
`MAP_EXPORT_CHUNK_MAX` = 256, somando no máximo `MAP_EXPORT_MAX` = 20.000. Só vale o pedaço do jogador e do `request`
certos. Uma importação por vez (a nova cancela a anterior). Desiste com erro se passar `EXPORT_TIMEOUT` = 60 s ou se o
jogador sair.

## Custo por tick

Nada é recalculado para todos a cada tick (`world/map/mod.rs`, `map_tick`):

| Verificação | Frequência | Custo |
|---|---|---|
| Teleportes | ~10 Hz | uma consulta ao índice de áreas (`area.rs`) por jogador |
| Zonas e descoberta de pontos de viagem | ~5 Hz | uma consulta ao índice de áreas por jogador |
| Objetos visíveis | ~4 Hz por jogador, espalhados pelos ticks | só quem andou, com a grade (célula = metade da distância de visão); lotes limitados; sem tabelas de hash (listas ordenadas) |
| Portas que fecham sozinhas, baús que renascem | 1 Hz | só os que estão abertos/saqueados |

Medição (`cargo test --release -p arcantia-server map_tick_cost -- --nocapture`): ~20 mil objetos, 50 teleportes, 50
pontos de viagem, 50 zonas e 200 jogadores andando a 30 m/s, 3 s de ticks a 20 Hz; o teste imprime o tempo de
publicar e o tempo médio e o pior do `map_tick`. O caso é pesado de propósito (um objeto a cada 10 m: ~1.500 no raio
de cada jogador, todos andando e recebendo lotes o tempo todo). Na máquina de desenvolvimento, compartilhada com
outras compilações: publicar ~50 ms; tick ~5 ms de média em release (~100–150 ms em debug).

## Mods

`arcantia.map.teleport(player, x, y, z, yaw)`, `player.teleport(x, y, z, yaw)` e `arcantia.map.setDoor(id, state)` exigem a
permissão `map`; `arcantia.map.objects()` e `arcantia.map.zoneOf(player)` só leem. Eventos: `doorChanged`, `chestOpened`,
`teleported`, `zoneEntered`, `zoneLeft`, `waypointDiscovered`. Detalhes em [mods.md](mods.md#mapa-do-servidor).

No teleporte de um mod, a **origem** é a posição atual do jogador (`player.position`), não há **alcance** (o servidor
não confere distância nenhuma; o mod confere a sua, se quiser) e o **destino** é a coordenada passada.

## Limites

| O quê | Limite |
|---|---|
| Entradas no mapa todo | `MAP_ENTRIES_MAX` = 100.000 |
| Pontos de viagem | `WAYPOINTS_MAX` = 512 |
| Regras nativas | `NATIVE_RULES_MAX` = 512 |
| Criaturas/NPCs de spawns do mapa | `MAP_SPAWNED_MAX` = 5.000 (`count` de 1 a 100 por spawn) |
| Textos (`name`, `label.text`) | `MAP_TEXT_MAX` = 200 caracteres, sem controles |
| Coordenadas | `COORD_MAX` = 10.000.000 cm; onde o jogador vai parar, `WORLD_BOUND` = 2.000.000 cm |
| Objetos visíveis por jogador | `MAP_VISIBLE_MAX` = 1.024 |

## Como testar

Sem o jogo (banco em memória):

```bash
cargo test -p arcantia-server map                 # unitários (grade, diff, zonas, portas, baús, teleporte, graça)
cargo test -p arcantia-server --test map          # porta, baú, teleporte, viagem rápida (com e sem arrival), zona segura, republicação, mods
cargo test -p arcantia-server shipped_example     # config/mapa é válido contra config/content
```

`tests/map.rs` sobe um servidor real (`testkit.rs`) e clientes reais (`arcantia-net`) e publica o mapa como o editor faz
(`ServerHandle::apply_map`).

No jogo real (skill `game-testing`, servidor de teste com banco em memória e `map_dir = "config/mapa"` ou uma pasta
própria): a classe do `archetype` existe e aparece? a colisão está certa? a porta abre e fecha para dois jogadores? o
baú mostra aberto só para quem saqueou? o teleporte não "puxa de volta"? o menu de viagem (F8) lista os pontos? a zona
aparece no HUD? Até isso ser feito, o que depende do jogo fica como "compila, mas não foi validado no jogo".

### Validado no jogo real (18/12/2026, mapa de `config/mapa`, um jogador)

| O que | Resultado |
|---|---|
| Objetos (`BP_Crates_B_C`, `BP_M_TreasureChest_C`, `BP_Door_Template_C`) | aparecem com colisão; `map list` mostra os quatro vivos |
| Porta trancada | o HUD mostra "F4 Destrancar porta: Porta do depósito"; o F4 vai ao servidor e volta "Trancada: precisa de Osso de Troll." |
| Baú | F4 sorteia no servidor ("Recebido: 2× Poção Revigorante, 25 ouro"); o ouro do HUD sobe |
| Zona | "Você entrou em Praça do Encontro. Área segura." e "Você saiu de Praça do Encontro." |
| Teleporte por área | entrar na origem leva a Hogsmeade ("Para Hogsmeade"), com o ponto de viagem descoberto |
| Teleporte por mod (`player.teleport`) | o jogo move o personagem; o evento `teleported` chega ao mod |
| Rótulos e textos | "Para Hogsmeade", "Praça do Encontro" e a placa aparecem no mundo |
| Viagem rápida (F8) | o menu lista os pontos descobertos |
| `export <raio>` | lista os atores nativos em volta |

Ainda não validado: porta aberta/fechada para dois jogadores, regras nativas (`hide`/`passable`) de um mapa real,
reconexão no meio do mapa (com banco em memória, reiniciar o servidor apaga a sessão e o mod recusa voltar, o que é
esperado).

**Problema conhecido: o "F" nativo do baú.** Um baú criado com um archetype de baú do jogo (`BP_M_TreasureChest_C`)
ainda mostra o aviso do próprio jogo ("Chest · F SEARCH"), e o F nativo abre o baú com o saque **do jogo** (um item
da tabela nativa vai para o inventário local do jogo; o inventário do servidor não muda). O caminho no jogo, visto com
`trace`: botão de interagir → `BTS_Biped_TopLevel.OpenChest` → `BTT_Biped_OpenChest` → `BP_M_TreasureChest_C.OpenChest`
→ `ShowLootUI`. Tentativas que **não** resolvem: `InteractiveObjectComponent.SetEnabled(false)` e `Deactivate` do
`CognitionStimuliSourceComponent`. A testar: remover o `LootDrop` do ator do mapa (é nosso, não nativo) ou barrar
`BTS_Biped_TopLevel.OpenChest` no gancho do `ProcessEvent` quando o alvo é um objeto do mapa. Até lá, prefira um
`archetype` sem interação própria para baús (por exemplo, um `prop` de cenário com a interação do F4).
