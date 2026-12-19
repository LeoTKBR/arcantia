# Runtime do mod dentro do jogo

Como o `arcantia-mod` encontra e manipula a Unreal Engine do Hogwarts Legacy.

## Estruturas globais

| Estrutura | Para quê | Como achamos |
|---|---|---|
| **GObjects** (`FUObjectArray.ObjObjects`, `FChunkedFixedUObjectArray`) | lista de todos os `UObject` vivos | assinatura `GOBJECTS` ou `gobjects_rva` |
| **FNamePool** (GNames) | texto dos `FName` | assinatura `GNAMES` ou `gnames_rva` |
| **`UObject::ProcessEvent`** | chamar funções refletidas e servir de "relógio" da game thread | `vtable[process_event_vtable_index]` de qualquer UObject |

Layouts (UE 4.27, conferidos com os tamanhos do dump) ficam em `crates/arcantia-sdk/src/ue.rs`:
`UObject` 0x28 (`ClassPrivate` @0x10, `NamePrivate` @0x18, `OuterPrivate` @0x20), `FUObjectItem` 0x18,
64 Ki objetos por chunk, entrada do FNamePool com cabeçalho `u16` (`bIsWide:1`, `Len:10` a partir do bit 6).

### Validação na inicialização

`Engine::init` aceita os endereços somente se:
1. o GObjects tiver entre 1.000 e 50 milhões de objetos;
2. `GObjects[0]` se chamar `/Script/CoreUObject` (sempre o primeiro objeto do UE; confira em
   `sdk/dumps/ObjectsDump_00.txt`, linha `[000000] ... Package CoreUObject`);
3. o ProcessEvent da vtable estiver dentro da imagem do executável.

## Estado das assinaturas

Cada estrutura tem uma lista de padrões em `ue/signatures.rs`, do mais confiável para o menos. Todos foram
conferidos no executável `pe-6914bcfe-1bcc2000` (conteúdo 1613387, UE 4.27.2):

| Estrutura | Padrões | Como é conferida em tempo de execução |
|---|---|---|
| GObjects | 4 | todas as ocorrências precisam apontar para o mesmo alvo; `GObjects[0]` = `/Script/CoreUObject` |
| FNamePool | 3 | idem, e o pool precisa resolver nomes conhecidos |
| ProcessEvent | prólogo da função; índice `0x44` na vtable | a vtable de vários objetos aponta para ela |
| GGameThreadId | 1 | o valor precisa ser o id do thread que chama o ProcessEvent |

Se um patch do jogo mudar os padrões, o `mod.log` mostra "engine ainda não disponível" e os endereços podem
ser informados em `mod.toml` enquanto as assinaturas não são refeitas.

## Autoteste e registro de `verified_on`

Ligue `diagnostics = true` no `mod.toml`. O mod roda o autoteste duas vezes: logo depois de localizar a
engine e de novo na primeira vez que o personagem entra no mundo. O resultado vai para o log e para
`%LOCALAPPDATA%\arcantia\data\logs\verificacao.toml` (`diagnostics::VerificationReport`):

| Campo | O que confere |
|---|---|
| `game_build` | identificação do executável: `pe-<TimeDateStamp>-<SizeOfImage>` (sem ler arquivos do jogo) |
| `address_source` | `assinatura` ou `mod.toml` |
| `signatures[]` | quantas vezes cada padrão casa no executável (o certo é **exatamente 1**) e o RVA resolvido |
| `object_count`, `first_object` | tamanho do GObjects e se `GObjects[0]` é `/Script/CoreUObject` |
| `process_event` | `vtable[índice]` de 16 objetos de classes **diferentes**: todos devem apontar para a mesma função dentro da imagem |
| `detour_calls` | chamadas do detour de ProcessEvent em ~1 s (zero = hook não pega a game thread) |
| `game_thread_ms` | ida e volta de uma tarefa por `run_on_game_thread` |
| `tests[]` | todas as funções de `REQUIRED_FUNCTIONS` existem no GObjects; `K2_GetActorLocation` por ProcessEvent bate com a posição lida da memória (< 100 cm) |
| `problems` / `suggested_verified_on` | lista de falhas; se vazia, o texto a gravar em `verified_on` |

Quando `problems` vier vazio: copie `suggested_verified_on` para o `verified_on` das assinaturas em
`ue/signatures.rs`, e atualize a tabela acima.

## Calibração dos limiares de movimento

`game::classify_movement_with` converte `EMovementMode` + velocidade horizontal em `MovementMode` do protocolo
usando `MovementThresholds` (`idle_speed` 10, `jog_speed` 250, `sprint_speed` 550 cm/s por padrão, todos no
`mod.toml`, validados para ficarem em ordem e abaixo de `arcantia_protocol::validate::MAX_PLAUSIBLE_SPEED`).
Com `calibration_log = true` o mod registra a cada 10 s, por modo da engine, quantas amostras, velocidade
média/máxima e a classificação resultante: ande, corra e dê sprint por alguns segundos e ajuste os limiares
para cair entre as médias observadas.

### Como obter os endereços manualmente

Opção prática: rode o [UE4SS](https://github.com/UE4SS-RE/RE-UE4SS) uma vez no jogo. O `UE4SS.log` mostra os
endereços de `GUObjectArray` e do FNamePool encontrados por ele. Converta para RVA (endereço − base do módulo,
também no log) e informe em `%LOCALAPPDATA%\arcantia\data\mod.toml`:

```toml
gobjects_rva = 0x0      # RVA do início de GUObjectArray (o mod soma 0x10 para chegar em ObjObjects)
gnames_rva = 0x0        # RVA do FNamePool
process_event_vtable_index = 0x44
```

> A assinatura `GOBJECTS` resolve direto para `ObjObjects` (o `FChunkedFixedUObjectArray`). Já o
> `gobjects_rva` é o RVA do **início** de `GUObjectArray`, como o UE4SS exibe; o mod soma
> `arcantia_sdk::ue::FUOBJECTARRAY_OBJOBJECTS_OFFSET` (0x10) sozinho.

Também é possível usar x64dbg/IDA para achar as referências e criar assinaturas novas.

## Nomes no formato do dump

`Engine::full_name` produz nomes iguais aos do dump (`Class Engine.Actor`,
`Function Engine.Actor.K2_GetActorLocation`): o caminho do pacote (`/Script/Engine`, `/Game/.../BP_X`) é
reduzido ao último segmento. Por isso as constantes geradas (`FULL_NAME`, `FunctionRef::full_name`) servem
diretamente para `find_class`/`find_function`.

## Leitura do jogador local

`game/ue_bridge/mod.rs`:
1. `Class Phoenix.Biped_Player` → instâncias que não são CDO (`RF_ClassDefaultObject`);
2. `Actor.RootComponent` → `SceneComponent.RelativeLocation`/`RelativeRotation`;
3. `Character.CharacterMovement` → `MovementComponent.Velocity` e `CharacterMovementComponent.MovementMode`.

Busca do personagem é limitada a uma vez a cada 2 s, e o ponteiro em cache é revalidado com `is_live` +
`is_a` a cada tick. Bonecos (que podem ser de uma classe derivada) nunca são escolhidos como personagem local.

## Game thread

A engine não é thread-safe. `ue::hooks::install` coloca um detour (MinHook) em `ProcessEvent`; a cada chamada
na game thread, a fila de `run_on_game_thread` é drenada (sem reentrância, com `catch_unwind` por tarefa).

Use a fila para: spawn/destroy de atores, `K2_SetActorLocationAndRotation`, qualquer `ProcessEvent`.

Além da fila, o detour tem **observadores** (`hooks::watch(função, handler, Pre|Post)`, até 8 de cada, `WATCH_SLOTS`): o
handler recebe `this` e o bloco de parâmetros da chamada do jogo, roda na game thread com proteção contra
reentrância e `catch_unwind`, e só copia valores. Usados por:

| Observador | Função do jogo | Para quê |
|---|---|---|
| `ue::overlay` (pós) | `Engine.HUD.ReceiveDrawHUD(SizeX, SizeY)` | desenhar o HUD do ARCANTIA no canvas do jogo |
| `ue::events` (pré) | `Phoenix.WandTool.OnActiveSpellToolChanged` | detectar feitiço lançado (`SpellTool.OnCastSpell` existe no dump, mas o jogo nunca o chama) |
| `ue_bridge::entry` | `RootLevel_C.AvatarFinalized` | o jogador confirmou o personagem no criador |

`hooks::mute(função, tempo)` descarta por um tempo as chamadas de um evento de interface. Serve para os avisos
"NEW SPELL UNLOCKED" que o jogo enfileira quando o mod abre as travas na entrada.

Buscas no GObjects nunca acontecem dentro da game thread: `UeBridge::new` pré-carrega classes, CDOs e quadros
de todas as funções usadas (`REQUIRED_FUNCTIONS`), e classes de bonecos/feitiços são resolvidas no thread do
runtime, com cache e nova tentativa a cada 30–60 s.

## Chamadas de função por reflexão (`ue::call`)

Funções do jogo são achadas **por nome** (`FunctionRef::full_name` → `Engine::find_function`) e chamadas
com `ProcessEvent`. O `CallFrame` aloca o bloco de parâmetros com o tamanho da `UFunction` e escreve cada
parâmetro no offset da sua `FProperty`, também achada por nome em tempo de execução (nada de offsets fixos
do dump). Tipos auxiliares: `UeString` (`FString`), `NameArray` (`TArray<FName>`), `make_name`,
`default_object` (CDO) e `first_instance`.

## Entrada: do launcher direto para o mundo do servidor

Máquina de estados pura em `runtime/bootstrap.rs`; chamadas em `game/ue_bridge/entry.rs`. Sem vídeos, sem
introdução, sem menu:

| Etapa | O que o mod faz |
|---|---|
| O mapa de abertura (`RootLevel`) existe e o servidor aceitou (`Welcome`) | já dá para viajar: não espera logos nem título |
| Conta com visual | `SaveManager.AddBlockRequest` → `PhoenixGameInstance.NewGame(false)` → `SetPlayingFromFrontend` → `PhoenixOpenLevel(RootLevel_C, "Overland")` |
| Conta nova | espera a tela de título, abre o criador (`RootLevel_C.TransitionToAvatarCreator`); ao confirmar, captura o visual, envia `SubmitLook` e viaja como acima. A introdução não roda |
| No mundo | aplica nome, casa, visual e posição do servidor, tira o modo de cutscene, libera travas e feitiços |

Cuidados que custaram a descobrir:

- O `NewGame` devolve `true` sem ter viajado; quem viaja é o `PhoenixOpenLevel`.
- Um `Biped_Player` já existe no `RootLevel`, antes do título. Ter personagem local **não** quer dizer estar no
  mundo: a fase é decidida pelo mapa (`WorldPhase`).
- Abrir o criador antes de a tela de título ficar pronta trava o jogo.
- Se o jogo nunca foi aberto neste computador (`PersistentData.HasEverLaunchedGame`), o mod espera o fluxo
  inicial do jogo terminar (idioma, termos). Nada é aceito no lugar do jogador.
- `NewGame` registra um personagem na lista local do jogo: o mod retira o que ele criou ao entrar.

**Provado no jogo (2026-12):** conta nova vai do launcher ao criador e, confirmado, ao mundo; conta existente
cai direto no mundo em cerca de 1 min, sem menu. Funciona sem nenhum save no computador.

**Casa.** Com `apply_house = true`, `Phoenix.UIManager.SetPlayerHouseEnum` recebe a casa do servidor (enum
`Phoenix.HouseIds`: Grifinória 0, Lufa-Lufa 1, Corvinal 2, Sonserina 3). O nome vai por
`UIManager.SetPlayerFirstAndLastName`; sem ele, as legendas mostram "FirstName LastName".

**Save local.** Com `block_local_saves = true`, a cada 30 s (fora do carregamento) o mod chama
`Phoenix.SaveManager.IsSaveGameBlocked()` e, se o save não estiver bloqueado, `AddBlockRequest(BLOCK_SAVE_UNKNOWN)`
(funções estáticas no CDO). Assim nada do que acontece na sessão multiplayer é gravado no save do jogador, e o
mundo nem usa um save para abrir (é sempre um jogo novo, sem introdução). O bloqueio é refeito a cada troca de
mapa e **não** é removido ao desconectar (o estado do mundo nessa hora não é confiável para gravar).

## Reconexão (#28)

`runtime/net.rs` reconecta sozinho quando a conexão cai por rede ou servidor lotado
(`reconnect::DisconnectCause::is_retryable`; expulsão, recusa e saída pedida não reconectam), com
`reconnect::Backoff` exponencial de 1 s a 30 s e até `reconnect_max_attempts` tentativas (0 = sem limite),
reutilizando o **mesmo** token de sessão do ticket. Enquanto isso o HUD mostra "Conexão perdida — reconectando (tentativa N) em X s".
No `Welcome` seguinte o bootstrap continua de onde estava (quem já jogava não recarrega o mundo nem reaplica o
personagem) e o runtime reconcilia bonecos e entidades: remove quem não está mais na lista e recria o resto.

## Bonecos de jogadores e entidades

Lógica pura em `sync/` (testada): `sync::puppets::PuppetRegistry` (o que deveria existir, falhas com nova
tentativa em 5 s até 3 vezes, criação limitada por `SpawnBudget`), `sync::interp` (`InterpBuffer`/`Track`,
genéricos para jogadores e entidades), `sync::playout::Playout` (que instante do servidor mostrar),
`sync::anim` (locomoção) e `sync::entities` (até 1024 entidades). A parte do jogo
fica em `game/ue_bridge/puppets.rs` e manda **um lote por tick** para a game thread (destruir → visual →
criar → efeitos → mover), com orçamento de 1 ms (movimentos excedentes ficam para o próximo tick) e sem
acumular lotes enquanto a game thread está parada.

| Etapa | Função/campo do jogo |
|---|---|
| Classe | jogadores: `puppet_class` (padrão `BP_Student_C`); entidades: `EntityInfo.archetype` (`Classe` ou `Classe:Personagem`). Classe que o jogo ainda não carregou é achada pelo caminho no pool de nomes e carregada com `KismetSystemLibrary.LoadClassAsset_Blocking` |
| Criar | `GameplayStatics.BeginDeferredActorSpawnFromClass(..., AlwaysSpawn)`, sem IA (`AutoPossessAI`, `AIControllerClass`) → `FinishSpawningActor` → `SetActorEnableCollision(puppet_collision)` |
| Visibilidade | NPC criado assim nasce escondido: `ManagedStateComponent.BP_StartSettingHiddenPrioritized` com prioridade 15 o mostra |
| Visual | `AvatarPresetsManager` com o `PlayerInfo.look`, sempre com `bShowDefaultAvatarGear = true`; NPC com personagem: `CustomizableCharacterComponent.SetCharacterId` + `ReloadCharacter` |
| Mover | `Actor.K2_SetActorLocationAndRotation` com o estado interpolado; criaturas são apoiadas no chão (`LineTraceSingle`). Pose igual à anterior não é reenviada |
| Animação | `SkeletalMeshComponent.PlayAnimation` + `SetPlayRate`. O Animation Blueprint não serve: sem a IA do jogo ele fica parado. Pessoas usam 7 animações achadas por nome; criaturas, ver abaixo |
| Vida | `ObjectStateInfo.SetHealth` acompanha o servidor (mínimo 1); o dano do próprio jogo fica desligado no boneco |
| Derrota | `NPC_Character.Kill`: criaturas têm a morte delas e o jogo retira o corpo; pessoas caem pela física (`Ragdoll`) e o mod retira o corpo em 8 s. Reaparecer cria outro boneco |
| Destruir | `Actor.K2_DestroyActor` ao sair, ao desconectar e quando a entidade some |
| Troca de mapa | `runtime::world::WorldTracker` → `on_world_unloaded`: os ponteiros são esquecidos e os bonecos recriados |
| Nome sobre a cabeça | `HUD.Project` acima da cabeça, até `nameplate_distance` cm; inimigos em vermelho |

**Fluidez (interpolação e atraso).** Os estados remotos são posicionados no **tempo do tick do servidor** (não no
instante de chegada): `Playout` mede o atraso de cada datagrama e mostra `agora − atraso`, com o atraso = 1 tick +
jitter p95 + 10 ms, entre 40 e 400 ms (`interpolation_delay_ms` é só o valor inicial), corrigido em ±10% de
velocidade. Entre dois estados, curva de Hermite com a velocidade relatada (jogadores) ou estimada (entidades);
depois do último, extrapolação que desacelera até parar (até 250 ms); um estado que contradiz a extrapolação vira
desvio que some em 100 ms. Teleporte (> 6000 cm/s), volta depois de 3 s sem estados e desvio > 5 m trocam na hora.
Parâmetros, medições e o que observar no jogo: [desempenho.md](desempenho.md).

**Animação das criaturas (`sync/clips.rs`).** O jogo carrega as animações da espécie junto com a classe. Cerca de
2 s depois de criar o boneco, o mod lista os `AnimSequence` do mesmo esqueleto e escolhe pelo nome parado, andar,
correr e atacar (`SPD_BM_Idle_anm`, `Trl_BM_Walk_Loop_Fwd_anm`...). Vale para qualquer criatura que o dono usar,
sem tabela por espécie. O ataque toca quando chega `SpellCast` ou `Damaged` daquela entidade.

Todo ator é conferido com `Engine::is_live` (índice do GObjects + flags `PendingKill`/`Unreachable`) na game
thread antes de qualquer chamada; ator morto pelo jogo vira "recriar".

## Feitiços (#19)

- **O que o jogador pode usar.** Um jogo novo tem tudo trancado. Na entrada e a cada nível, `sync::loadout` monta o
  pacote: travas de `Welcome.game_unlocks` (`[gameplay] game_unlocks` do servidor), feitiços do nível e a barra de
  4 espaços. A lista do servidor aceita nomes exatos e padrões (`FT_OL_*`; `!*Test*` exclui): o mod lê as travas
  que o jogo carregou no `ULockManager` (`game/ue_bridge/locks.rs`: `TMap<FName, ELockStates>` nativo em 0xa8,
  elementos de 0x14 bytes, conferido no build 1613387 com o comando `mem` do console; leitura toda conferida e
  descartada se o layout não bater) e abre só as que casam e ainda estão fechadas. As travas da história (`M_*`,
  `Mission_*`) nunca entram nos padrões padrão. Ordem que funciona: `LockManagerInterface.Unlock` → `WandTool.LoadAllSlottedSpells`/
  `LoadAllAccessibleSpells` → `QuickActionManager.SlotSpellFromCode`. Feitiços com botão próprio (Stupefy,
  Protego, ataque básico) não vão para a barra, nem Episkey, que o jogo não deixa lançar.
- **Local → servidor.** O observador de `WandTool.OnActiveSpellToolChanged` copia a ferramenta ativa; na game
  thread, `SpellTool.GetActiveTarget` dá o alvo e, sem ele, vale a mira (`sync::spells::aimed_target`). O nome é
  normalizado (`spell_key`) e casado com `Welcome.spells[].effect`. Feitiço de dano sem alvo não é enviado; cura
  sem alvo vira `Target::Caster`. Os 2 s seguintes à carga dos feitiços são ignorados: carregar dispara o mesmo
  evento. `CastGate` evita repetir antes da recarga. O servidor valida tudo.
- **Remoto → visual.** `ServerMessage::SpellCast` de outro jogador/entidade dispara só o efeito: os
  `UMultiFX2_Base*` de `MuzzleFX2` (0x370) e `ProjectileFiredFX2` (0x390) do CDO da classe do feitiço
  (`BP_<X>Spell_C`, conferida como `SpellTool`) via `MultiFX2.MultiFX2Manager.SpawnFX` no boneco de quem lançou,
  virado para o alvo. Limite de 6 efeitos/s. Nada que aplique dano no jogo é chamado (dano é do servidor).

## Mundo sem a população do modo história

O jogo enche o mapa sozinho (guardas, aldeões `BP_Tier3_Character_C`, alunos agendados, fantasmas, bichos do
ambiente, inimigos dos encontros). Para o servidor essa gente não existe e ainda fecha passagens. Em cada mapa
(`game/ue_bridge/population.rs`):

- `AmbientCreatureSpawnManager.SetSpawningEnabled(false)` + `CullAllCreatures`: sem bichos do ambiente;
  `PopulationManager.EnableSeatFillers(false)`: sem figurantes novos nas cadeiras.
- A cada 2 s uma thread à parte lista os `Character` vivos e as estações de venda (`BP_StationVendor_C`), e
  `game::native_action` decide: placas de viagem, quadros, montarias, vassoura, prévias e o jogador ficam como
  estão; **NPC a até 3 m de uma estação de venda** fica visível e atravessável (cápsula ignora o canal `Pawn`);
  **o resto** é escondido pelo gerenciador de visibilidade do jogo (`ManagedStateComponent`, prioridade máxima),
  sem colisão, sem movimento e sem IA (`DetachFromControllerPendingDestroy`). O jogo recicla aldeões e os mostra
  de novo: quem voltar a aparecer é tratado na varredura seguinte.
- Na mesma varredura, `game::is_story_prop` acha o que **não é personagem** e fecha passagem ou enche a cena:
  figurantes de multidão (`Tier4_Actor`, os alunos sentados; a visibilidade de ator deles é do sistema de
  multidão e ignora `SetActorHiddenInGame`), as armaduras que cruzam as alabardas na escada do dormitório
  (`BP_HW_RavenclawArmor_C`, `BlockPath`) e os bloqueios de progresso (`BP_ProgressBlocker*`,
  `BP_ForcefieldBlocker_C`). Saem de cena com os atores filhos (as alabardas): `SetActorHiddenInGame`, malha raiz
  invisível (`SetVisibility` propagado) e sem colisão. As armaduras de enfeite (`BP_HW_Armor_Kit_C`) ficam.
- Para achar a classe de algo que ainda bloqueia: console de desenvolvimento, `near 1500 [texto]` no lugar.
- **Nada é destruído** e o `DynamicObjectManager` não é desligado: as duas coisas travaram a tela de carregamento
  da viagem rápida no teste. Bonecos do mod nunca são tocados (precisam aparecer em duas varreduras seguidas e não
  estar no registro de bonecos).

## Mapa do servidor no cliente (protocolo v6)

O servidor publica um mapa próprio (objetos, regras para os atores do jogo, pontos de viagem e zonas); o mod só
executa. O estado fica no `sync::map::ServerMap` (puro, testado) e o jogo é tocado pelos métodos v6 do
`GameBridge` (`game/ue_bridge/map.rs` e `population.rs`).

| Mensagem do servidor | No cliente |
|---|---|
| `MapObjectsSpawned` / `MapObjectsDespawned` | entra/sai do `ServerMap`; republicação = despawn + spawn (o ator antigo é destruído e um novo é criado) |
| `MapObjectChanged{object,state}` | estado novo (porta aberta/fechada/trancada, baú saqueado) vai para o ator, mesmo se ele ainda estiver nascendo |
| `NativeRules` | **substitui** as regras anteriores; a população refaz a varredura na hora |
| `Waypoints` | lista completa; o menu de viagem mostra só os `discovered` |
| `Teleported{position,yaw,reason}` | move o personagem (`teleport_local`: perto, direto; longe, pela viagem do jogo) e vira a câmera (`Controller.SetControlRotation`); o envio de posição espera chegar (até 10 s) |
| `ZoneChanged` | faixa no centro da tela por 4 s: "Área segura" ou "PvP: desligado/ligado/ligado, abates valem XP"; ao sair, "Saindo de ..." |
| `MapExportRequest{request,radius}` | varredura dos atores em volta (thread à parte) e resposta em pedaços `MapExport` |

**Objetos.** Fila com orçamento: no máximo `map_spawns_per_tick` criações e 16 destruições por tick; até 4096
objetos. A classe vem do nome curto (`archetype`, ex.: `BP_Door_Template_C`): primeiro entre as carregadas
(GObjects, fora da game thread, com cache); se não estiver carregada, pelo caminho do asset no registro de nomes,
carregada na game thread (`KismetSystemLibrary.LoadClassAsset_Blocking`). O ator nasce com
`GameplayStatics.BeginDeferredActorSpawnFromClass` + `FinishSpawningActor` com posição, rotação e **escala** (cada
eixo entre 0,01 e 100) e a colisão do objeto (`SetActorEnableCollision`). `Pawn` nasce sem controlador de IA.
Classe que não existe neste jogo: aviso no log uma vez por classe e um marcador de texto no lugar.
Rótulos, pontos de viagem e teleportes sem ator viram texto no mundo pelo HUD (até `map_label_distance` cm).
O mod **só destrói o que ele criou** (registro por ponteiro + nome interno do objeto); um ator nativo nunca é
destruído. Troca de mapa: os atores somem com o mundo e o mapa todo volta para a fila; reconexão ou fim da
sessão: tudo é destruído.

**Portas.** Atores da classe `Phoenix.Door` (as portas de Blueprint, como `BP_Door_Template_C`, herdam dela):
aberta = `Door.SetState(Open)`; fechada = `Door.CloseDoor(ForceClose)` + `SetState(Locked)` sem o cadeado à mostra
(só o servidor abre; destrancada a porta do jogo se abriria ao encostar); trancada = o mesmo com o cadeado. Em
qualquer porta, aberta = sem colisão. Outras classes usadas como porta só mudam a colisão.
**Baús** não têm função nativa segura no dump (abrir é evento de Blueprint): só a dica do HUD muda.

**Interagir.** `F4` vale para o que estiver mais perto, NPC ou objeto do mapa (até `interact_distance`): "Abrir
porta", "Fechar porta", "Destrancar porta", "Abrir baú", "Viajar", "Usar" (com o nome do objeto, se houver) →
`InteractObject`. Num ponto de viagem a tecla também abre o menu de viagem. `F8` abre o menu de viagem rápida:
`↑`/`↓` escolhem, `Enter` ou `1`–`9` viajam (`TravelTo`), `Esc` ou `F8` fecham. O servidor decide e responde com
`Teleported`.

**Regras nativas.** Cada regra casa pelo nome da classe ou de uma ancestral (sem diferença de maiúsculas, com
`*`); entre as que valem para a posição do ator vence a de **menor raio** (raio 0 = mapa todo), e no empate a
**última** da lista. A regra vem **antes** do tratamento padrão da população: `Keep` deixa o ator como o jogo o
pôs (desfaz o que o mod tinha feito: o pedido de visibilidade é retirado com
`ManagedStateComponent.BP_FinishSettingHiddenPrioritized` e a colisão volta; a IA de um personagem escondido não volta), `Hide` = esconder (personagem)
ou tirar de cena (o resto), `Passable` = visível e sem colisão com o jogador. Bonecos, o jogador e os atores do
mapa (e os presos a eles) nunca são tocados.

**Exportação.** Atores vivos a até `radius` cm do jogador, com a transformação da raiz (lida com
`read_checked`; atores presos a outro ator ficam de fora, porque a posição deles é relativa). Ficam de fora os
nossos (bonecos, atores do mapa, jogador) e a infraestrutura (`Info`, `Controller`, `HUD`,
`PlayerCameraManager`, `Brush`, o próprio `Biped_Player`). O filtro `is_exportable` repete a validação do
servidor (`validate::native_object`), porque um objeto inválido derruba a sessão; o envio sai do mais perto ao
mais longe, em pedaços de até `MAP_EXPORT_CHUNK_MAX` (4 por tick), com no máximo `MAP_EXPORT_MAX` no total e
sempre com um pedaço final `done` (mesmo vazio).

## Hora do dia e clima (#27)

`sync::clock::WorldClock` extrapola a hora do `WorldTime` do servidor. A cada 30 s o mod lê a hora do jogo
(`GameScheduler.Scheduler.GetSimulatedHourBP/MinuteBP`, estáticas) e, se a diferença passar de 15 min, chama
`Scheduler.Get()` → `AdvanceTimeTo(0, h, m, 0)`; relógio parado no servidor vira `StopTime(true, "ARCANTIA")`.
Clima: `Weather.WeatherMasterComponent.GetValidWeatherPresets` (uma vez por mapa) → preset escolhido por
`weather_presets` do `mod.toml` ou por palavra-chave (`clear`, `rain`, `storm`...) → `SetOverrideWeather(...,
bInstantChange = false)`. Desligue com `sync_world_time = false`.

## HUD, chat e avisos

**Avaliação do overlay DX12.** Um overlay próprio exigiria hook de `IDXGISwapChain::Present` +
`ExecuteCommandLists` e uma camada de UI (ex. `hudhook`/imgui). Isso traz um segundo MinHook para o processo
(conflito com o nosso), depende de offsets da fila de comandos do D3D12 e não pode ser validado sem o jogo:
risco alto de travar o jogo de todos. Escolhemos desenhar **no canvas do próprio jogo**: observador pós
`Engine.HUD.ReceiveDrawHUD` chamando `HUD.DrawRect`, `HUD.Project` e, no `UCanvas` do HUD, `K2_DrawText`
(contorno, sombra, centralizar) e `K2_TextSize` (medir para alinhar) — todas no dump —, sem hook gráfico nem
dependência nova.

**Visual.** Fontes que a engine já carrega: texto corrido em Roboto e destaque em `RobotoDistanceField` (Roboto
Black de campo de distância: grossa e nítida em qualquer tamanho; só tem Latin-1, então `hud::draw::bold_safe` troca
travessões e aspas curvas). A altura de cada fonte é medida no primeiro quadro e cada texto é escalado para o
tamanho pedido (`hud::draw::size`, 22 a 64 px numa tela de 1080). Blocos: cartão de status (servidor, PvP, nome,
nível, barra de vida em degradê, ouro, XP e relógio), avisos com faixa colorida que somem no último segundo, chat
com autor em negrito, painéis com faixa de título e moldura dourada (jogadores, inventário com quantidade à
direita), loja com selos de tecla e preço em vermelho quando falta ouro, faixa de derrota e, sobre a cabeça,
nome com contorno, nível das criaturas e barra de vida de quem é hostil ou está ferido.

- Camada pura (`hud/`, testada): `Hud` (chat com histórico, avisos com prazo, lista de jogadores, vida/XP,
  inventário, diálogo/loja, dica de interação, estado da conexão) gera um `HudFrame` em coordenadas virtuais
  1920×1080 (`hud::draw`). `hud::keys` converte teclas configuráveis.
- Camada gráfica (`ue::overlay`): recebe o quadro pronto (`GameBridge::render_hud`) e só desenha; nunca
  bloqueia a game thread (`try_lock`), no máximo 700 comandos por quadro.
- Teclado (`ue::input`): subclasse da janela `UnrealWindow` deste processo (`SetWindowLongPtrW`). Em modo de
  digitação, `WM_KEYDOWN`/`WM_CHAR` não chegam ao jogo; `WM_KEYUP` sempre passa (sem teclas "presas").

| Tecla (padrão, `[keys]` no `mod.toml`) | Ação |
|---|---|
| `Enter` | abre o chat / envia; `Esc` cancela |
| `F2` | lista de jogadores |
| `F3` | inventário |
| `F4` | falar com o NPC mais próximo ou usar o objeto do mapa mais próximo (porta, baú, ponto de viagem; até `interact_distance` cm) — abre diálogo/loja; `1`–`9` compra |
| `F6` | reaparecer depois de derrotado |
| `F8` | menu de viagem rápida (pontos descobertos); `↑`/`↓` escolhem, `Enter` ou `1`–`9` viajam |

Avisos: entrada/saída, expulsão, XP e subida de nível, dano recebido, derrota/reaparecimento, itens
recebidos, compras e recusas, avisos do servidor e mudança de clima.

## Testes sem o jogo

`cargo test -p arcantia-mod` roda os testes unitários da parte pura (`sync/`, `hud/`, `runtime/`, `handoff/`,
`diagnostics`) e três testes ponta a ponta com o servidor real e pontes falsas: `tests/sync_e2e.rs` (conta
nova, visual, posição), `tests/gameplay_e2e.rs` (criatura replicada para o mod; feitiço "lançado" por um mod
chega ao servidor e vira efeito visual no outro) e `tests/map_e2e.rs` (exportação do mapa só com objetos
válidos; teleporte do servidor move o personagem). A parte `ue/` + `game/ue_bridge/` só se valida no jogo.

## O que já foi provado no jogo

Conferido no jogo real em dezembro de 2026 (conteúdo 1613387), com o servidor de console e `arcantia-bot`:

| Recurso | Estado |
|---|---|
| Entrada sem menu, conta nova (criador) e conta existente | provado |
| Visual, casa, nome e posição do servidor | provado |
| HUD, avisos, chat nos dois sentidos, teclado | provado |
| Bonecos de jogadores: visual, corrida, nome, derrota, volta | provado |
| Criaturas e NPCs: modelo, chão, animação, perseguição e ataque | provado com troll, aranha e pessoas |
| Feitiço da barra → servidor → dano, recusa exibida, vida nas barras do jogo | provado |
| Derrota do jogador local e `F6` | provado |
| Hora e clima do servidor | provado |
| Servidor fora do ar: aviso, novas tentativas, recusa de sessão vencida | provado |
| Criatura derrotada pelo servidor (morte do jogo), XP, renascimento | provado |
| Subida de nível: feitiços novos liberados e postos na barra, com o aviso do jogo | provado |
| PvP pela mira contra um bot | provado |
| Loja (`F4`): compra e recusa por falta de ouro; inventário (`F3`) | provado |
| Sair para o menu principal no meio da sessão: o mod volta sozinho ao mundo (cerca de 40 s) | provado |
| Criaturas atrás do mesmo jogador se espalham em volta dele | provado |
| HUD novo (fontes grandes em negrito, cartão, faixa de derrota, nome e vida sobre a cabeça) | provado |
| Travas por padrão (`FT_OL_*`...): lista do jogo lida (436 travas) e 113 abertas numa conta nova | provado |
| Guardas, aldeões, alunos e bichos nativos escondidos e sem colisão em Hogsmeade; viagem rápida conclui | provado |
| Armaduras com alabardas da torre da Corvinal fora de cena e passagem aberta; alunos sentados invisíveis | provado |

Ainda **não** conferido: vendedor nativo numa estação de venda (fica visível e atravessável; nenhum estava
carregado no teste), bloqueios de progresso (`BP_ProgressBlocker*`, `BP_ForcefieldBlocker_C`: nenhum carregado
nos lugares testados), ataque básico (clique do mouse), Protego, duelo entre duas pessoas reais, viagem rápida
pelo menu do mapa, montaria, carregar um save do jogo pelo menu durante a sessão, outros modelos de criatura e
outras versões do jogo. Também não conferido: **todo o mapa do servidor (v6)** — criação de objetos pela classe
(e o carregamento de classes não carregadas), `Door.SetState`/`CloseDoor` nas portas criadas, regras nativas,
viagem rápida pelo menu `F8`, giro da câmera no teleporte, faixa de zona e exportação.

### Como testar

1. Servidor à parte, com porta própria e `[database] mode = "memory"`, sem tocar no banco de ninguém.
2. `cargo build --release -p arcantia-mod --features dev-console`: a DLL ganha um console por arquivo em
   `%LOCALAPPDATA%\arcantia\data\dev\` (`cmd.txt` → `out.txt`) com `inst`, `props`, `funcs`, `call`, `trace`, `find` e
   `names`, além de `near <raio cm> [texto]` (atores em volta do jogador, com classe, oculto e colisão) e
   `mem <endereço hex> [bytes]` (dump conferido de memória, com FNames dos pares de u32; foi assim
   que o layout das travas foi lido). Para o mapa: `map spawn <classe> [escala]` (cria um ator 3 m à frente),
   `map list`, `map clear` (destrói só os do console), `export <raio cm>` (o que a exportação enviaria) e
   `classes <regex>` (classes carregadas). É só para desenvolvimento: **nunca** vai nos pacotes (`build.bat` não liga esse recurso).
3. Entrada sem cliques: `arcantia-launcher --play --server <endereço> --user <conta> --password-stdin`.
4. Bots perto do personagem: `arcantia-bot --center=x,y,z --radius 300`.
5. Guarde uma cópia de `%LOCALAPPDATA%\Phoenix\Saved` antes e devolva depois.

## Logs e configuração

| Arquivo | Conteúdo |
|---|---|
| `%LOCALAPPDATA%\arcantia\data\session.json` | ticket do launcher (apagado pelo mod ao ler) |
| `%LOCALAPPDATA%\arcantia\data\mod.toml` | overrides opcionais (`ModConfig`) |
| `%LOCALAPPDATA%\arcantia\data\logs\mod.log` | log do mod; nível via variável de ambiente `ARCANTIA_LOG` |
| `%LOCALAPPDATA%\arcantia\data\logs\verificacao.toml` | relatório do autoteste (`diagnostics = true`) |

Opções do `mod.toml` (todas opcionais; valores inválidos impedem o mod de iniciar, com o erro no log):

| Opção | Padrão | Para quê |
|---|---|---|
| `gobjects_rva`, `gnames_rva`, `process_event_vtable_index` | assinaturas, `0x44` | endereços manuais |
| `diagnostics` | `false` | autoteste + `verificacao.toml` |
| `calibration_log` | `false` | velocidades medidas no log |
| `idle_speed`, `jog_speed`, `sprint_speed` | 10, 250, 550 | limiares de movimento (cm/s) |
| `sync_rate` | 30 | ticks por segundo do runtime |
| `interpolation_delay_ms` | 100 | atraso inicial de interpolação (depois se adapta à rede: 40–400 ms, ver [desempenho.md](desempenho.md)) |
| `auto_enter_world` | `true` | pular o menu do jogo |
| `reconnect`, `reconnect_max_attempts` | `true`, 20 | reconexão automática (#28) |
| `apply_house` | `true` | casa do servidor no visual |
| `block_local_saves` | `true` | bloquear o save local |
| `sync_world_time` | `true` | hora e clima do servidor (#27) |
| `weather_presets` | vazio | tabela `clear`/`cloudy`/`rain`/`storm`/`fog`/`snow` → preset do jogo |
| `puppet_class` | `/Game/Pawn/NPC/Enemy/Character/Student/BP_Student.BP_Student_C` | classe dos bonecos de jogadores (caminho da classe no jogo; também aceita `Tipo Nome.Nome_C`) |
| `puppet_collision` | `false` | bonecos colidem |
| `puppet_spawns_per_second` | 4 | ritmo de criação de bonecos |
| `nameplate_distance`, `interact_distance` | 3000, 400 | distâncias (cm) |
| `map_spawns_per_tick` | 2 | objetos do mapa criados por tick (1–16) |
| `map_label_distance` | 5000 | até onde aparecem rótulos e marcadores do mapa (cm) |
| `spell_effects`, `report_spells` | `true`, `true` | feitiços (#19) |
| `hud` | `true` | HUD, chat e teclado |
| `[keys]` `chat`, `players`, `inventory`, `interact`, `respawn`, `travel` | `Enter`, `F2`, `F3`, `F4`, `F6`, `F8` | teclas (`A`–`Z`, `0`–`9`, `F1`–`F12`, `Enter`, `Tab`...; `Esc` e as setas `Up`/`Down` são reservados) |
