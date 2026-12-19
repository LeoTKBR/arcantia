# Desempenho: fluidez de jogadores, criaturas e NPCs

Como o movimento atravessa o ARCANTIA, o que cada etapa custa, o que foi medido e como medir de novo. Orçamentos e
regras de projeto: skill `performance` (`.claude/skills/performance/SKILL.md`).

## A cadeia, de ponta a ponta

```
jogo (personagem local)            servidor (tick 20 Hz)                     jogo (bonecos remotos)
 runtime::sync_playing  ──30 Hz──▶  update_state (validate + mapa)  ──tick──▶  RemotePlayers / RemoteEntities
 PlayerState + seq       datagrama  player.state = último              datagrama  Playout (instante a mostrar)
                                    IA: entities::think + spread_out             Track (Hermite + correção)
                                    replication: quem vai, em que datagrama      ue_bridge::puppets (1 lote/tick)
```

| Etapa | Onde | Parâmetros |
|---|---|---|
| Captura | `runtime::sync_playing` lê o personagem e manda `PlayerState` a cada volta do laço | laço de 30 Hz; `seq` sobe a cada envio, mesmo parado |
| Envio | `ClientDatagram::State` (postcard, `f32` sem quantização) | ~60 bytes por estado |
| Validação | `World::update_state`: `validate::player_state` (finito, velocidade ≤ `MAX_PLAUSIBLE_SPEED` = 6000 cm/s), mapa (`accept_state` depois de teleporte) | guarda só o último estado |
| Área de interesse | `interest::Visibility` (jogadores) e `interest::Grid` (IA, eventos, entidades) | `view_distance` 20000 cm, `max_visible_players` 64, `max_visible_entities` 64 |
| Eventos de combate | `World::player_watchers` / `World::near` (`world/mod.rs`), `Visibility::watchers` | envolvidos + quem vê o ator (≤ 64 por jogador); morte e reaparecimento a todos a até `view_distance` |
| Réplica | `world/replication.rs` | parados 1×/s; até 16 jogadores ou 32 entidades por datagrama; até 4 datagramas de entidades por jogador por tick (perto primeiro + rodízio) |
| IA | `world/entities.rs` | procura de alvo 4 Hz; aceleração até a velocidade máxima em 0,3 s; giro ≤ 360°/s; para a 0,7× o alcance e volta a andar além de 0,95× |
| Relógio de reprodução | `sync/playout.rs` | atraso = 1 tick + jitter p95 + 10 ms, entre 40 e 400 ms, ajustado em ±10% de velocidade; pula só com erro > 250 ms |
| Interpolação | `sync/interp.rs` | Hermite no tempo do servidor; extrapola até 250 ms desacelerando (τ = 150 ms); correção some em 100 ms; troca na hora acima de 500 cm, em teleporte (> 6000 cm/s) e na volta depois de 3 s sem estados |
| Aplicação | `game/ue_bridge/puppets.rs` | um lote por tick para a game thread, orçamento de 1 ms, pose igual não se reenvia |

## Auditoria (o que estava errado)

Feita sobre o código de `74e89fb` (antes deste trabalho).

| # | Etapa | Achado | Efeito visível |
|---|---|---|---|
| A1 | Cliente: tempo | Estados posicionados pelo **instante de chegada** do datagrama | O jitter da rede e o "bater" dos relógios (cliente 30 Hz × servidor 20 Hz) viravam variação de velocidade: bonecos "tremendo" mesmo em LAN |
| A2 | Cliente: curva | Interpolação **linear** com atraso **fixo** de 100 ms | Cantos vivos a cada estado; atraso demais em LAN, de menos em rede ruim |
| A3 | Cliente: depois do último estado | Jogador: extrapolação linear por 250 ms e **congela**; entidade: **não extrapola** | Pulo para trás quando o estado seguinte chega; criatura para a cada datagrama perdido |
| A4 | Cliente: correção | Estado novo que contradiz o que estava na tela troca **na hora** | Puxões a cada perda de pacote |
| A5 | Cliente: teleporte | Só salto > 6000 cm/s era detectado; volta à área de interesse virava trecho longo | Boneco desliza pelo mapa ao reaparecer |
| A6 | Servidor: réplica | Todo jogador visível ia **a cada tick**, mesmo parado; todas as entidades no **mesmo tick** a cada segundo; sem teto de datagramas de entidades por jogador | Banda desperdiçada; rajada a cada segundo |
| A7 | Servidor: área de interesse | Vetor novo e **ordenação completa** dos vizinhos por observador a cada tick | O(n² log n) numa multidão: 20 ms por tick com 500 jogadores juntos |
| A8 | IA: giro | `face` troca o yaw **na hora** (até 180° num tick) | Criatura "estala" de direção |
| A9 | IA: velocidade | Velocidade máxima no 1º tick e parada instantânea | Aceleração de milhares de cm/s²; animação começa/termina aos trancos |
| A10 | IA: andar↔parar | Um limiar só (0,8 × alcance): o alvo dá um passo e ela anda, para, anda | Pisca da animação |
| A11 | IA: bando | `spread_out` **empurrava a posição** depois da IA mover | Idas e vindas (12,7 por minuto por criatura) |
| A12 | IA: custo | Toda criatura hostil parada consultava a grade de jogadores **a cada tick** | CPU proporcional a criaturas × 20 Hz mesmo sem ninguém perto |
| A13 | Animação de entidades | Velocidade estimada a partir das posições amostradas (`VelocityEstimator`) | Com a curva nova as posições já são suaves; a estimativa ficou coerente (ver propostas) |
| A14 | Envio | `PlayerState` sai a 30 Hz mesmo parado, `f32` sem quantização (≈ 45 bytes) | Servidor agora descarta os iguais; quantizar exige mudar o protocolo (proposta) |

## Melhorias e números (antes → depois)

### Interpolação no cliente (`sync/interp.rs`, `sync/playout.rs`)

- Tempo do **tick do servidor** em vez do instante de chegada; para jogadores, o `seq` vira tempo por um filtro
  alfa-beta (`SendClock`), que devolve o ritmo real do remetente.
- **Hermite** com a velocidade relatada (jogadores) ou a diferença central (entidades), limitada para não passar do
  ponto quando a velocidade não bate com o deslocamento (parede, parada).
- **Atraso adaptativo** (`Playout`): 1 tick + jitter p95 + 10 ms, entre 40 e 400 ms; o relógio mostrado nunca volta
  e só muda de ritmo em ±10%.
- **Extrapolação** que desacelera (`v·τ·(1−e^(−t/τ))`, τ = 150 ms, até 250 ms) para jogadores e entidades.
- **Correção suave** (`Track`): a diferença vira desvio que some em 100 ms; acima de 5 m, em teleporte (> 6000 cm/s)
  e na volta depois de 3 s sem estados (`STALE_SECS`), troca na hora.
- `hold_rest`: parado que volta a andar não "desliza" durante o intervalo de 1 s dos parados.
- Yaw pelo menor arco (jogadores e entidades).

Medição: `netsim` (60 s simulados × 3 sementes por linha; cliente remoto a 30 Hz → servidor a 20 Hz → este cliente a
30 Hz; o "antes" é uma cópia fiel da interpolação antiga). Redes: LAN (2 ms + até 3 ms), internet boa (25 ms + até
20 ms, 1% de perda), internet ruim (60 ms + até 80 ms, 5% de perda), em cada sentido. "Atraso" = deslocamento no
tempo que melhor alinha o boneco com o caminho real; "trancos" = quadros com velocidade errada em mais de 25%.

| Caso | Rede | Atraso (ms) | Erro RMS (cm) | Erro p99 (cm) | Erro de velocidade RMS (cm/s) | Aceleração falsa RMS (cm/s²) | Trancos/min |
|---|---|---|---|---|---|---|---|
| jogador, círculo | LAN | 141 → 119 | 4,5 → 1,4 | 11,3 → 3,5 | 169 → 13 | 7782 → 515 | 824 → 0 |
| jogador, círculo | boa | 198 → 180 | 5,5 → 1,8 | 14,2 → 4,3 | 170 → 14 | 7323 → 526 | 820 → 0 |
| jogador, círculo | ruim | 295 → 310 | 10,5 → 4,2 | 26,1 → 10,4 | 232 → 19 | 9062 → 597 | 1060 → 4 |
| jogador, para e vira | LAN | 141 → 119 | 4,8 → 1,5 | 14,8 → 4,5 | 182 → 15 | 8387 → 563 | 672 → 1 |
| jogador, para e vira | boa | 198 → 180 | 6,0 → 2,1 | 17,9 → 6,4 | 185 → 17 | 7979 → 591 | 699 → 9 |
| jogador, para e vira | ruim | 295 → 308 | 11,4 → 4,9 | 33,1 → 13,8 | 257 → 29 | 10163 → 957 | 902 → 65 |
| criatura, círculo | LAN | 122 → 96 | 3,2 → 0,5 | 6,9 → 1,1 | 119 → 7 | 5413 → 298 | 1188 → 0 |
| criatura, círculo | boa | 150 → 128 | 3,9 → 1,0 | 9,0 → 2,4 | 123 → 7 | 5194 → 300 | 1230 → 0 |
| criatura, círculo | ruim | 199 → 208 | 7,7 → 2,3 | 20,0 → 6,0 | 195 → 8 | 8035 → 319 | 1292 → 0,3 |
| criatura, para e vira | LAN | 121 → 96 | 3,4 → 0,5 | 9,0 → 1,5 | 129 → 7 | 5870 → 333 | 922 → 0 |
| criatura, para e vira | boa | 149 → 128 | 4,3 → 1,3 | 11,9 → 3,3 | 132 → 9 | 5603 → 347 | 952 → 8 |
| criatura, para e vira | ruim | 201 → 210 | 8,5 → 2,3 | 24,4 → 7,0 | 219 → 14 | 9030 → 513 | 1036 → 25 |

O erro de velocidade (o "tremido") cai 10 a 25 vezes e o de posição 2 a 6 vezes. Em rede ruim o atraso sobe
~10 ms: o atraso passa a cobrir o jitter medido (com 100 ms fixos, a perda virava extrapolação e puxão).

### IA das criaturas (`world/entities.rs`)

- *Steering*: a velocidade vai até a desejada com aceleração limitada (0 → máxima em `ACCEL_SECS` = 0,3 s) e
  frenagem na chegada; giro ≤ `TURN_RATE` = 360°/s (18° por tick a 20 Hz).
- Margem para parar e voltar a andar: para a `CHASE_STOP` = 0,7 × alcance e só volta além de `CHASE_RESUME` = 0,95 ×;
  "andando" a partir de 40 cm/s e "parada" abaixo de 15 cm/s, só quando ela também quer parar, com 0,25 s mínimos em
  cada estado (a não ser que a velocidade deixe claro).
- Acompanha o ritmo do alvo (velocidade estimada, suavizada): ao lado dele, anda junto; o alvo que se aproxima não a
  faz recuar.
- Bando: a separação virou **parte da velocidade desejada** (simétrica, peso 0,6), não mais um empurrão na posição.
- Procura de alvo das paradas a 4 Hz (`scan_due`, escalonada pelo id); quem está parada de verdade (`at_rest`) e sem
  alvo não roda a IA.

Medição: `ai_motion_report` (60 s a 20 Hz; o "antes" é a IA antiga copiada no teste). "Piscas" = troca andar↔parar
depois de menos de 0,25 s no estado; "anda↔para" conta também as trocas legítimas (o alvo parou ou saiu andando).

| Caso | Giros > 30°/min | Maior giro (°/tick) | Anda↔para/min | Piscas/min | Idas e vindas/min | Aceleração RMS (cm/s²) |
|---|---|---|---|---|---|---|
| 1 criatura rápida (520 cm/s), alvo em círculo | 0 → 0 | 2 → 18 | 0 → 1 | 0 → 0 | 0 → 0 | 2257 → 470 |
| 6 criaturas (280 cm/s), alvo para e anda | 1,7 → 0 | 180 → 18 | 19,7 → 18,3 | 0,8 → 0,2 | 12,7 → 0 | 934 → 280 |
| 6 criaturas (280 cm/s), alvo em círculo | 0 → 0 | 12 → 18 | 0,7 → 1,0 | 0 → 0 | 0 → 0 | 615 → 161 |

O maior giro agora é o teto (18°/tick) usado na virada inicial para o alvo; antes podia ser 180° num tick. A troca
andar↔parar a mais (1/min) é a saída do repouso, que antes acontecia no mesmo tick do aggro.

### Réplica e área de interesse no servidor (`world/replication.rs`, `world/interest.rs`)

- Jogadores parados (posição, giro, velocidade, modo e bits iguais) vão 1×/s, escalonados pelo id; quem muda vai a
  cada tick. Entidades: as que mudaram + cada uma 1×/s escalonada (antes: todas no mesmo tick); acima de 4 datagramas
  por jogador por tick, metade do orçamento vai para as mais perto e o resto gira.
- `Visibility`: lista ordenada por célula com a posição junto (6 buscas binárias por observador), `select_nth` sobre
  uma chave `u64` e vetores reaproveitados. Mesmo resultado (conferido) que a versão antiga.

Medição da área de interesse (`rustc -O`, mesmo código antigo × novo, média de 200 chamadas, 64 vizinhos no máximo,
raio 200 m):

| Cenário | Antes (ms por tick) | Depois (ms por tick) |
|---|---|---|
| 50 jogadores juntos | 0,16–0,20 | 0,037 |
| 200 jogadores juntos | 3,2–3,4 | 0,65 |
| 500 jogadores juntos | 19,9–20,4 | 2,4 |
| 1000 jogadores juntos | 81,9 | 8,5 |
| 1000 espalhados em 4 km | 1,7–2,9 | 0,95 |

- Entidades: o conjunto das 64 mais perto de cada jogador tem **margem** (`interest::sticky_nearest`, margem
  `max(cap/4, 4)`): uma que já está no conjunto só sai quando outra fica pelo menos `margem` posições à frente
  dela, ou quando sai do raio. Sem margem, numa área com mais de 64 criaturas quase à mesma distância, a borda
  podia trocar a cada recálculo, e cada troca vira um `EntitiesSpawned` + `EntitiesDespawned` no stream de
  controle (teste `crowded_entities_do_not_churn_at_the_edge`). No teste de carga abaixo a taxa ficou igual
  (~4 lotes/s de cada por bot, antes e depois): ali a troca é a legítima, de bots e aranhas andando.

### Eventos de combate (`world/mod.rs`, `interest::Visibility::watchers`)

Antes, `SpellCast`, `Damaged`, a cura (`VitalsChanged`), `Died` e `Respawned` de jogador iam para **todo** jogador a
até `view_distance` (`World::near`), sem o teto de 64 da área de interesse: num combate de multidão, ~90% das
mensagens de controle eram `Damaged` de jogadores que o destinatário nem estava vendo. Agora quem recebe cada evento
é coerente com quem recebe os estados do ator:

| Evento | Envolvidos (recebem sempre) | Demais |
|---|---|---|
| `SpellCast` de jogador | o alvo, se for outro jogador (o conjurador não recebe: o mod dele já mostrou) | quem vê o conjurador |
| `SpellCast` de criatura | o jogador atacado | quem conhece a criatura (o `known` dela, ≤ 64 por jogador) |
| `Damaged` em jogador | a vítima e o atacante, se for jogador | quem vê a vítima |
| `Damaged` em criatura | o atacante | quem conhece a criatura |
| `VitalsChanged` de cura | o alvo e quem curou | quem vê o alvo |
| `VitalsChanged` de criatura (regenerou, renasceu) | — | quem conhece a criatura |
| `VitalsChanged` da regeneração do jogador | só ele | — |
| `Died` de jogador | a vítima e o atacante, se for jogador | **todos** a até `view_distance` de onde caiu |
| `Died` de criatura | o atacante | quem conhece a criatura |
| `Respawned` | ele | **todos** a até `view_distance` do ponto de reaparecimento **e** de onde caiu |
| `PlayerJoined`/`Left`/`Updated`, chat, `WorldTime` | — | todos (lista global; sem mudança) |

- "Quem vê o jogador X" = os observadores que tinham X entre os seus `max_visible_players` no último tick, isto é,
  exatamente quem recebeu os estados de X. `Visibility` monta o inverso da área de interesse junto com ela
  (`watchers`, O(jogadores + pares visíveis), sem alocar) e `Replicator::watchers_of` o consulta pelo id.
- A relação não é simétrica: Ana pode ver Beto sem que Beto veja Ana. O evento segue quem vê **o ator** do evento (a
  vítima no dano e na cura, o conjurador no feitiço), porque é o boneco dele que a tela do destinatário mostra.
- Cada jogador passa a receber eventos de no máximo 64 jogadores (os que ele vê) + 64 criaturas (as que conhece) + os
  dele mesmo, com qualquer número de pessoas por perto.
- **Continua tudo no stream de controle** (nada virou datagrama). `Died` e `Respawned` de jogador ficaram com o
  alcance antigo: são raros (no máximo um por jogador a cada `respawn_secs`) e mudam o estado do jogador (derrotado ↔
  de pé). Quem estava perto e não o via ainda o encontra depois; se perdesse o `Died` ou o `Respawned`, veria a vida
  errada dele até o próximo dano. Pelo mesmo motivo o `Respawned` agora também vai para quem está perto de onde ele
  caiu (antes só do ponto de reaparecimento: quem viu a derrota longe dali ficava com ele "derrotado").
- Efeito colateral aceito: uma criatura atacando um jogador que o observador não vê não toca a animação de ataque
  para ele (o `Damaged` não chega); ela atacaria o vazio, já que o boneco da vítima não está na tela dele.
- **Agregar `Damaged` do mesmo alvo no mesmo tick não foi feito**: a mesma origem não repete num tick (recarga do
  feitiço e do ataque da IA) e juntar origens diferentes perderia a origem (a animação de ataque e o "(por X)" do
  HUD). E o ganho seria pequeno: no teste de 200 bots o mundo inteiro gera ~140 golpes por segundo, ~0,035 por bot por
  tick, então um golpe tem ~3% de chance de cair no mesmo tick que outro no mesmo alvo. Sem mudar o protocolo, não há o que somar
  (proposta abaixo).

Medição: o mesmo teste de carga de [Teste de carga](#teste-de-carga) (servidor de console em `--release`, banco em
memória, 400 aranhas, bots `--pattern wander --radius 3000`, todos dentro da área de interesse de todos, prioridade
alta), "antes" = a árvore com o `World::near` antigo, "depois" = esta mudança; uma rodada de cada, média dos
relatórios de 10 s com todos os bots dentro (pulando o primeiro).

| Bots | Servidor | Mensagens de controle/s (servidor) | Mensagens/s por bot | `Damaged`/s por bot | Tick médio (ms) | Tick máx. (ms) | Datagramas/s | KiB/s por bot | Desconectados por lentidão |
|---|---|---|---|---|---|---|---|---|---|
| 200 | antes | 30 400 (23 600–33 300) | 153 | 138 | 8,1 | 33 | 23 400 | 66 | 0 |
| 200 | depois | **11 400** (9 600–12 300) | **57** | **41** | 5,2 | 14 | 23 400 | 66 | 0 |
| 500 | antes | 79 200 (76 200–83 400) | 158 | 143 | 15,4 | 60 | 59 800 | 72 | 0 |
| 500 | depois | **16 500** (15 400–17 400) | **33** | **18** | 14,0 | 52 | 59 800 | 72 | 0 |

- **−79% das mensagens de controle com 500 bots** (79 200 → 16 500 por segundo; `Damaged` por bot 143 → 18) e −63%
  com 200 (`Damaged` por bot 138 → 41). Quanto mais gente por perto, maior o ganho: antes cada bot recebia o dano de
  todos; agora, só o dos 64 que ele vê. A fila de saída (`OUTBOUND_CAPACITY` = 512 mensagens) passa a ter folga de
  ~15 s de combate por bot em vez de ~3 s (500 bots; com 200, ~9 s em vez de ~3 s).
- Os datagramas e a banda dos estados não mudam (só o stream de controle mudou). O tick cai um pouco (200: 8,1 →
  5,2 ms; 500: 15,4 → 14,0 ms, perto da variação entre rodadas): montar e entregar menos mensagens custa menos ao
  ator (`flush`), mas com 500 o tick é dominado pela área de interesse. Com outros agentes compilando na máquina, a
  variação do tick entre rodadas é grande (ver [Teste de carga](#teste-de-carga)).
- Por bot, a conta bate com a área de interesse: cada um vê 64 dos outros (32% de 199; 13% de 499) e recebe os
  `Damaged` deles mais os próprios. O que sobra no stream de controle são ~4/s de `Died`, ~4/s de `Respawned` (bots
  que não revidam morrem sem parar) e ~4/s de cada lote de entidades.
- Teste: `combat_events_go_to_those_involved_and_to_who_sees_the_actor` (`crates/arcantia-server/tests/combat_events.rs`,
  servidor real com `max_visible_players = 1`): quem está perto mas não vê a vítima não recebe o `Damaged`; vítima e
  atacante recebem mesmo sem se verem; quem vê a vítima recebe o dano, mas não o `SpellCast` de quem não vê.
  `watchers_are_the_inverse_of_visibility` (`interest.rs`) confere o inverso numa multidão com teto.

## Teste de carga

Servidor de console em `--release` com banco em memória, `--metrics-every 10`, conteúdo do exemplo mais **400
aranhas hostis** num anel de 25 m em volta dos bots (16 grupos × 25), bots `--pattern wander --radius 3000` (todos
andando, num círculo de 30 m: todo mundo dentro da área de interesse de todo mundo). Os bots não revidam: as aranhas
perseguem, batem e matam sem parar, e eles reaparecem. É o pior caso de combate e de multidão.

- "antes" = `HEAD` (`70ceb79`, mesmo código de `74e89fb` no servidor) com só a opção `--metrics-every` acrescentada;
  "depois" = a árvore de trabalho, **com o trabalho dos outros agentes junto** (mapa do servidor etc.). Mesmo bot
  nos dois (o protocolo não mudou).
- 60 s de medição depois de todos entrarem; os números são a média dos relatórios de 10 s, e a faixa é entre
  rodadas. Mesma máquina (12 núcleos), com outros agentes compilando em parte das rodadas: as rodadas com
  prioridade alta (servidor e bot) são as menos ruidosas e estão incluídas.
- CPU = tempo de processador do processo inteiro (inclui QUIC e criptografia) ÷ tempo de relógio. Tick = só o
  laço do ator do mundo; o orçamento é 50 ms (20 Hz).

| Bots | Servidor | Rodadas | CPU (% de 1 núcleo) | Memória (MB) | Tick médio (ms) | Tick máx. (ms) | Datagramas/s | Mensagens/s | KiB/s por bot | Estados de jogadores/s por bot | Desconectados por lentidão |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 50 | antes | 2 | 20–23 | 37–44 | 1,4–1,5 | 5 | 5970 | 3250 | 62 | 980 | 0 |
| 50 | depois | 2 | 19–22 | 28–35 | 1,5 | 9 | 4130–4310 | 3070–3570 | 45–47 | 620 | 0 |
| 200 | antes | 3 | 79–88 | 45–94 | 6,5–7,4 | 19 | 24 000 | 22 500–27 200 | 76 | 1280 | 0 |
| 200 | depois | 4 | 79–99 | 46–83 | 6,1–11,3 | 97 | 23 350–23 980 | 26 600–30 900 | 66–69 | 1050–1120 | 0 |
| 500 | antes | 3 | 246–291 | 130–208 | 31,5–50,7 | 153 | 53 800–59 800 | 66 200–70 100 | 65–76 | 1150–1280 | 0 |
| 500 | depois | 3 | 218–271 | 118–191 | 16,1–30,0 | 92 | 53 000–59 500 | 72 500–80 700 | 61–73 | 910–1200 | 0 |

Com prioridade alta (a comparação mais limpa): 200 bots, tick 7,4 → 6,1 ms; **500 bots, tick 31,5 → 16,2 ms e
máximo 105 → 65 ms**. Nas rodadas comuns, o "antes" com 500 bots ficou com tick médio de 48–51 ms, no limite do
orçamento, e picos de 90–153 ms; o "depois" ficou em 16–30 ms. O ganho vem da área de interesse (A7). A rodada de
200 do "depois" com 11 ms foi medida com outro agente compilando (a mesma versão deu 6,1–6,3 ms nas outras).

Jogadores **parados** (o caso comum de um servidor cheio: gente conversando, na loja, AFK): 200 bots
`--pattern idle` no mesmo lugar, sem as aranhas, prioridade alta, 40 s:

| Servidor | CPU (% de 1 núcleo) | Tick médio (ms) | Tick máx. (ms) | Datagramas/s | KiB/s por bot | Estados de jogadores/s por bot | Maior datagrama (bytes) |
|---|---|---|---|---|---|---|---|
| antes | 65 | 5,4 | 12 | 16 000 | 52 | 1280 | 675 |
| depois | 42 | 1,1 | 3 | 3990 | 2,7 | 64 | 335 |

Os 64 vizinhos visíveis continuam chegando 1×/s cada (escalonados: um datagrama pequeno por tick), e o boneco
continua de pé no cliente porque a extrapolação de quem está parado é zero. **−95% de banda** e tick 5× menor.

O que os números mostram:

- **O stream de controle era dominado por `Damaged`.** O bot conta as mensagens por variante: com 200 bots,
  ~150 por segundo por bot, ~90% `Damaged`, ~4/s de `Died`/`Respawned` e ~4/s de `EntitiesSpawned`/`Despawned`.
  Cada golpe de criatura ia para **todo** jogador a 200 m (`World::near`, sem o teto de 64 da área de interesse).
  Resolvido depois desta medição: [Eventos de combate](#eventos-de-combate-worldmodrs-interestvisibilitywatchers)
  (200 bots: 153 → 57 mensagens por segundo por bot).
- Banda: com todo mundo andando, quase todo estado muda a cada tick, então a economia é menor (−5% a −26% por
  bot). Os bots mortos à espera de reaparecer já mostram o efeito dos parados a 1×/s (50 bots: 980 → 620 estados de
  jogadores por segundo).
- O jitter dos snapshots medido pelo bot (p95 ~13 ms com 50; ~37–45 ms com 500) é quase todo do próprio processo
  dos 500 bots disputando a CPU com o servidor; foi igual antes e depois.
- Maior datagrama: 676–677 bytes (limite ~1200). Nenhuma desconexão por lentidão em nenhuma rodada.

## Propostas (não feitas)

- **Lote de eventos de combate por tick** (muda o protocolo: variante nova no fim de `ServerMessage`, por exemplo
  `CombatEvents(Vec<DamageEvent>)`, `PROTOCOL_VERSION`, roundtrip e teste de tamanho): o mundo juntaria os `Damaged`
  de cada destinatário num tick numa mensagem só. Não diminui os bytes, mas troca ~18–41 mensagens por segundo por
  bot por ≤ 20 (uma por tick), o que conta para a fila de saída (`OUTBOUND_CAPACITY` conta mensagens, não bytes).
- **Aviso "X foi derrotado" só de quem se vê** (mod, sem mudar o protocolo): `Died` de jogador ainda vai a todos a
  200 m para o estado ficar certo, mas numa multidão o HUD de quem está perto recebe um aviso por derrota. O mod pode
  mostrar o aviso só quando conhece o boneco (ou quando é o atacante) e só aplicar a vida nos outros casos.
- **Quantizar `PlayerState`/`EntityState`** (posição em cm inteiros relativos à célula, yaw em `u16`, velocidade em
  `i16`): corta ~40% dos bytes por estado. Muda o protocolo (`PROTOCOL_VERSION`, roundtrip, tamanho).
- **Cliente para de mandar o estado igual** (hoje sai a 30 Hz parado): mandar 1×/s quando nada muda (o servidor
  guarda o último estado e a réplica já repete os parados 1×/s). Corta a subida dos parados; conferir antes se algo
  no servidor conta a falta de estados como inatividade.
- **Velocidade da curva para a animação das entidades**: `Track` já sabe a velocidade da Hermite; passá-la pelo
  `GameBridge` dispensa o `VelocityEstimator` (exige mexer no contrato `sync` ↔ `ue_bridge`).
- **Marca de teleporte no estado** (um bit em `PlayerState.flags` ou `seq` de época): o cliente troca o boneco de
  lugar mesmo em teleportes curtos e lentos, que hoje só são detectados pela velocidade.
- **Multidões de 1000 no mesmo lugar**: a área de interesse custa ~8,5 ms por tick (CPU de um núcleo). Para ir além,
  recalcular a visibilidade a cada 2 ticks (os conjuntos mudam pouco) ou dividir por região entre threads.

## Como reproduzir

```bash
# Interpolação (rede simulada com atraso, jitter e perda; cliente antigo × atual)
cargo test -p arcantia-mod netsim -- --nocapture
# Movimento da IA (IA antiga × steering)
cargo test -p arcantia-server ai_motion -- --nocapture
# Destinatários dos eventos de combate (servidor real, teto de 1 jogador visível)
cargo test -p arcantia-server --test combat_events
```

Carga (servidor de console com banco em memória, porta própria; encerre só pelos PIDs que você abriu):

```bash
cargo build --release -p arcantia-server -p arcantia-bot
# server.toml: cópia de config/server.example.toml com bind = "127.0.0.1:17950", upnp = false,
# discover_public_ip = false, [database] mode = "memory" e [mods] enabled = false
builds/target/release/arcantia-server --config <pasta>/server.toml --metrics-every 10
builds/target/release/arcantia-bot --address 127.0.0.1:17950 --tokens <pasta>/tokens.txt \
    --count 200 --pattern wander --radius 3000 --report-every 10
```

- O servidor registra `métricas` a cada `--metrics-every` s: tick médio/máximo contra o orçamento
  (`1000 / tick_rate` ms), datagramas e mensagens por segundo, entidades vivas, desconexões por lentidão.
- O bot registra `recebido` a cada `--report-every` s: datagramas e KiB/s por bot, maior datagrama, estados de
  jogadores/entidades por segundo, intervalo entre snapshots e o jitter dele (p95/p99), mensagens de controle por
  segundo por bot e as 4 variantes mais comuns (`mensagens_mais_comuns`).
- `--tokens <arquivo>` guarda o token de cada bot: a segunda rodada entra em segundos, sem passar pelo limite de
  cadastros do portal (10 por minuto por IP; 100 no loopback). Sem o arquivo, o bot espera e repete quando o portal
  pede. Com o banco **em memória** o servidor esquece as contas ao reiniciar e o bot as cria de novo: 200 bots levam
  ~3 min para entrar e 500, ~9 min (meça só depois do relatório com todos dentro).
- Sem `--fingerprint`, o bot confia no primeiro certificado que vê (só para teste local).
- Criaturas da carga: um `spawns/carga.toml` na cópia de `content/` com 16 `[[spawn]]` de `aranha_sombria`
  (`count = 25`, `radius = 600`) num anel de 2500 cm em volta da origem (onde os bots nascem). Sem ele e com
  `--pattern idle`, mede-se o caso dos parados.
- CPU do processo: `Get-Process -Id <pid>` (`TotalProcessorTime`) no começo e no fim de uma janela.
- Meça em `--release` e repita: com outros programas compilando na máquina, a variação entre rodadas é grande.

## O que só se valida no jogo real

Tudo acima foi medido em simulação (`netsim`, `ai_motion_report`) e com bots. A interpolação e a IA nova
**compilam, mas não foram validadas no jogo**. Com dois clientes no mesmo servidor de teste (banco em memória), observe:

- **Bonecos de jogadores**: andar em círculo e em zigue-zague sem "tremido" nem pequenos puxões; parar e sair
  correndo sem deslizar antes de começar (`hold_rest`); atraso visível perto de 0,1 s em LAN.
- **Teleporte e reaparecimento**: viagem rápida, teleporte do mapa e sair/voltar da área de interesse trocam o boneco de
  lugar na hora, sem atravessar o mapa deslizando.
- **Rede ruim** (`clumsy` ou similar, 60 ms ± 80 ms, 5% de perda): o boneco continua andando liso, com um atraso maior
  (até ~0,3 s), e não volta para trás quando um estado atrasado chega.
- **Criaturas**: saem do repouso acelerando (sem dar o passo inteiro no primeiro quadro), viram aos poucos (no máximo
  meia volta em meio segundo), param perto do alvo e não ficam alternando andar/parar quando o alvo dá um passo; o
  bando se espalha em volta sem ficar empurrando um ao outro.
- **Animação das criaturas**: a velocidade estimada no cliente bate com a animação de andar/correr (sem patinar).
- **Eventos de combate**: com outro jogador apanhando perto (de uma criatura ou de um terceiro), a vida dele na placa
  e o efeito do feitiço aparecem para quem o vê; derrota e reaparecimento aparecem mesmo para quem não o via (com
  mais de 64 jogadores por perto, os que não estão na tela não mandam mais dano nem feitiço).
- **Custo no jogo**: `ue_bridge::puppets` continua dentro de 1 ms por tick com 64 jogadores e 64 criaturas visíveis
  (`near`/`mem` no console de desenvolvimento).
