# Runtime do mod dentro do jogo

Como o `hlmp-mod` encontra e manipula a Unreal Engine do Hogwarts Legacy.

## Estruturas globais

| Estrutura | Para quê | Como achamos |
|---|---|---|
| **GObjects** (`FUObjectArray.ObjObjects`, `FChunkedFixedUObjectArray`) | lista de todos os `UObject` vivos | assinatura `GOBJECTS` ou `gobjects_rva` |
| **FNamePool** (GNames) | texto dos `FName` | assinatura `GNAMES` ou `gnames_rva` |
| **`UObject::ProcessEvent`** | chamar funções refletidas e servir de "relógio" da game thread | `vtable[process_event_vtable_index]` de qualquer UObject |

Layouts (UE 4.27, conferidos com os tamanhos do dump) ficam em `crates/hlmp-sdk/src/ue.rs`:
`UObject` 0x28 (`ClassPrivate` @0x10, `NamePrivate` @0x18, `OuterPrivate` @0x20), `FUObjectItem` 0x18,
64 Ki objetos por chunk, entrada do FNamePool com cabeçalho `u16` (`bIsWide:1`, `Len:10` a partir do bit 6).

### Validação na inicialização

`Engine::init` aceita os endereços somente se:
1. o GObjects tiver entre 1.000 e 50 milhões de objetos;
2. `GObjects[0]` se chamar `/Script/CoreUObject` (sempre o primeiro objeto do UE; confira em
   `sdk/dumps/ObjectsDump_00.txt`, linha `[000000] ... Package CoreUObject`);
3. o ProcessEvent da vtable estiver dentro da imagem do executável.

## Estado das assinaturas

| Assinatura | Padrão | Verificada em |
|---|---|---|
| GObjects | `48 8B 05 ?? ?? ?? ?? 48 8B 0C C8 48 8D 04 D1` | **não verificada** |
| FNamePool | `48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 0F 10` | **não verificada** |
| ProcessEvent | `vtable[0x44]` | **não verificado** |

Ao verificar no jogo real, atualize esta tabela, `ue/signatures.rs` (`verified_on`) e o roadmap.
O jeito recomendado de verificar é o **autoteste** (próxima seção).

## Autoteste e registro de `verified_on` (#1, #2)

Ligue `diagnostics = true` no `mod.toml`. O mod roda o autoteste duas vezes: logo depois de localizar a
engine e de novo na primeira vez que o personagem entra no mundo. O resultado vai para o log e para
`%LOCALAPPDATA%\hlmp\logs\verificacao.toml` (`diagnostics::VerificationReport`):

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
`ue/signatures.rs`, atualize a tabela acima e anexe o `verificacao.toml` ao PR.

## Calibração dos limiares de movimento (#6)

`game::classify_movement_with` converte `EMovementMode` + velocidade horizontal em `MovementMode` do protocolo
usando `MovementThresholds` (`idle_speed` 10, `jog_speed` 250, `sprint_speed` 550 cm/s por padrão, todos no
`mod.toml`, validados para ficarem em ordem e abaixo de `hlmp_protocol::validate::MAX_PLAUSIBLE_SPEED`).
Com `calibration_log = true` o mod registra a cada 10 s, por modo da engine, quantas amostras, velocidade
média/máxima e a classificação resultante: ande, corra e dê sprint por alguns segundos e ajuste os limiares
para cair entre as médias observadas.

### Como obter os endereços manualmente

Opção prática: rode o [UE4SS](https://github.com/UE4SS-RE/RE-UE4SS) uma vez no jogo. O `UE4SS.log` mostra os
endereços de `GUObjectArray` e do FNamePool encontrados por ele. Converta para RVA (endereço − base do módulo,
também no log) e informe em `%LOCALAPPDATA%\hlmp\mod.toml`:

```toml
gobjects_rva = 0x0      # RVA do início de GUObjectArray (o mod soma 0x10 para chegar em ObjObjects)
gnames_rva = 0x0        # RVA do FNamePool
process_event_vtable_index = 0x44
```

> A assinatura `GOBJECTS` resolve direto para `ObjObjects` (o `FChunkedFixedUObjectArray`). Já o
> `gobjects_rva` é o RVA do **início** de `GUObjectArray`, como o UE4SS exibe; o mod soma
> `hlmp_sdk::ue::FUOBJECTARRAY_OBJOBJECTS_OFFSET` (0x10) sozinho.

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

Além da fila, o detour tem **observadores** (`hooks::watch(função, handler, Pre|Post)`, até 4 de cada): o
handler recebe `this` e o bloco de parâmetros da chamada do jogo, roda na game thread com proteção contra
reentrância e `catch_unwind`, e só copia valores. Usados por:

| Observador | Função do jogo | Para quê |
|---|---|---|
| `ue::overlay` (pós) | `Engine.HUD.ReceiveDrawHUD(SizeX, SizeY)` | desenhar o HUD do HLMP no canvas do jogo |
| `ue::events` (pré) | `Phoenix.SpellTool.OnCastSpell(Target, Location, MuzzleLocation)` | detectar feitiço lançado |

Buscas no GObjects nunca acontecem dentro da game thread: `UeBridge::new` pré-carrega classes, CDOs e quadros
de todas as funções usadas (`REQUIRED_FUNCTIONS`), e classes de bonecos/feitiços são resolvidas no thread do
runtime, com cache e nova tentativa a cada 30–60 s.

## Chamadas de função por reflexão (`ue::call`)

Funções do jogo são achadas **por nome** (`FunctionRef::full_name` → `Engine::find_function`) e chamadas
com `ProcessEvent`. O `CallFrame` aloca o bloco de parâmetros com o tamanho da `UFunction` e escreve cada
parâmetro no offset da sua `FProperty`, também achada por nome em tempo de execução (nada de offsets fixos
do dump). Tipos auxiliares: `UeString` (`FString`), `NameArray` (`TArray<FName>`), `make_name`,
`default_object` (CDO) e `first_instance`.

## Bootstrap: do menu direto para o mundo do servidor

Máquina de estados pura em `runtime/bootstrap.rs` (testada sem o jogo). Usa só `GameBridge`:

| Etapa | O que o mod faz | Função do jogo (`game/ue_bridge/calls.rs`) |
|---|---|---|
| Esperar o `Welcome` | nada no jogo antes de o servidor aceitar | — |
| Menu inicial detectado | pula a tela inicial | `PhoenixGameInstance.HasLoadSaveData`, depois `NewGame(bInIsIntro)` ou `ContinueGame` |
| Conta nova (sem visual) | deixa o jogador no criador de personagem do jogo; ao terminar, captura o visual e envia `SubmitLook` | `AvatarPresetsManager.LoadAvatarPresetDefinitionsFromSaveGameDB` + `GetAvatarPresetNames` |
| Conta com visual | aplica o visual e a posição que vieram do servidor | `AvatarPresetsManager.LoadLookFromArrays` + `Actor.K2_SetActorLocationAndRotation` |
| No mundo | começa a sincronização | — |

O menu inicial é reconhecido pela classe `UI_BP_FrontEnd_Menu_C`. Toda chamada roda na game thread
(`on_game_thread`, com tempo limite de 5 s).

> **Estado:** compila, mas **não foi validado no jogo**. Limitações conhecidas: o mundo é carregado a
> partir do save local do jogador (`ContinueGame`) ou de um jogo novo (`NewGame`), então o progresso da
> história continua sendo o do save local. O servidor controla visual, posição, XP e regras.

**Casa (#7).** Com `apply_house = true`, `LoadLookFromArrays` recebe `HouseIDOverride` = FName devolvido por
`Phoenix.SocialEnumsBlueprintLibrary.GetHouseIDNameFromID(HouseIds)` (enum `Phoenix.HouseIds`: Grifinória 0,
Lufa-Lufa 1, Corvinal 2, Sonserina 3; os FNames `Gryffindor`/`Hufflepuff`/`Ravenclaw`/`Slytherin` existem no
`NamesDump`). Se a função falhar, o visual é aplicado sem forçar a casa.

**Save local (#8).** Com `block_local_saves = true`, a cada 30 s (fora do carregamento) o mod chama
`Phoenix.SaveManager.IsSaveGameBlocked()` e, se o save não estiver bloqueado, `AddBlockRequest(BLOCK_SAVE_UNKNOWN)`
(funções estáticas no CDO). Assim nada do que acontece na sessão multiplayer é gravado no save do jogador; o
save só serve de "palco" para carregar o mundo. O bloqueio é refeito a cada troca de mapa e **não** é removido
ao desconectar (o estado do mundo nessa hora não é confiável para gravar). Carregar um mundo sem save algum
(`PhoenixGameInstance.LoadGame`) existe no dump, mas exige um save válido: fica para depois da validação.

## Reconexão (#28)

`runtime/net.rs` reconecta sozinho quando a conexão cai por rede ou servidor lotado
(`reconnect::DisconnectCause::is_retryable`; expulsão, recusa e saída pedida não reconectam), com
`reconnect::Backoff` exponencial de 1 s a 30 s e até `reconnect_max_attempts` tentativas (0 = sem limite),
reutilizando o **mesmo** token de sessão do ticket. Enquanto isso o HUD mostra "Conexão perdida — reconectando (tentativa N) em X s".
No `Welcome` seguinte o bootstrap continua de onde estava (quem já jogava não recarrega o mundo nem reaplica o
personagem) e o runtime reconcilia bonecos e entidades: remove quem não está mais na lista e recria o resto.

## Bonecos de jogadores e entidades (#9–#14, #25)

Lógica pura em `sync/` (testada): `sync::puppets::PuppetRegistry` (o que deveria existir, falhas com nova
tentativa em 5 s até 3 vezes, criação limitada por `SpawnBudget`), `sync::interp::InterpBuffer` genérico
(jogadores e entidades), `sync::anim` (locomoção) e `sync::entities` (até 1024 entidades). A parte do jogo
fica em `game/ue_bridge/puppets.rs` e manda **um lote por tick** para a game thread (destruir → visual →
criar → efeitos → mover), com orçamento de 1 ms (movimentos excedentes ficam para o próximo tick) e sem
acumular lotes enquanto a game thread está parada.

| Etapa | Função/campo do jogo (conferidos no dump) |
|---|---|
| Criar | `GameplayStatics.BeginDeferredActorSpawnFromClass(..., AlwaysSpawn)` → se for `Pawn`: `AutoPossessAI = Disabled` (0x259) e `AIControllerClass = nullptr` (0x260) → `FinishSpawningActor` → `Actor.SetActorEnableCollision(puppet_collision)` |
| Classe | jogadores: `puppet_class` (padrão `BlueprintGeneratedClass BP_Student.BP_Student_C`); entidades: `EntityInfo.archetype` (nome curto, ex. `BP_Enemy_Character_C`, resolvido por `Engine::find_class_named`) e `scale` |
| Visual | `AvatarPresetsManager.LoadLookFromArrays` com o `PlayerInfo.look` e a casa do servidor; reaplicado quando o `PlayerUpdated` muda o visual |
| Mover | `Actor.K2_SetActorLocationAndRotation` (sem varredura) com o estado interpolado |
| Animação | escreve `MovementComponent.Velocity` (0xdc) e `CharacterMovementComponent.MovementMode` (0x181) do boneco: o Animation Blueprint escolhe parado/andar/correr/cair/nadar/voar. Entidades estimam a velocidade pelas posições (`VelocityEstimator`) |
| Destruir | `Actor.K2_DestroyActor` ao sair, ao desconectar (`clear_remotes`) e quando a entidade some |
| Troca de mapa | `runtime::world::WorldTracker` detecta o personagem sumindo por 3 ticks → `on_world_unloaded`: os ponteiros são esquecidos sem destruir (o mapa já os levou) e os bonecos são recriados no mapa novo |
| Nome sobre a cabeça | `HUD.Project` da posição + 110 cm, até `nameplate_distance` cm; inimigos em vermelho |

Todo ator é conferido com `Engine::is_live` (índice do GObjects + flags `PendingKill`/`Unreachable`) na game
thread antes de qualquer chamada; ator morto pelo jogo vira "recriar".

## Feitiços (#19, #22)

- **Local → servidor.** O observador pré-`SpellTool.OnCastSpell` copia `DatabaseName` (0x450), a classe,
  `Owner`/`Instigator` do `SpellTool` e os parâmetros `Target`/`Location`. Só valem lançamentos cujo
  `Owner` ou `Instigator` é o personagem local. O nome (ou a classe `BP_<X>Spell_C`) é normalizado
  (`sync::spells::spell_key`) e casado com `Welcome.spells[].effect`; o alvo vira boneco de jogador, boneco de
  entidade ou ponto mirado. Feitiço de dano sem alvo não é enviado; cura sem alvo vira `Target::Caster`.
  `CastGate` evita repetir o mesmo feitiço antes do cooldown. O servidor valida tudo.
- **Remoto → visual.** `ServerMessage::SpellCast` de outro jogador/entidade dispara só o efeito: os
  `UMultiFX2_Base*` de `MuzzleFX2` (0x370) e `ProjectileFiredFX2` (0x390) do CDO da classe do feitiço
  (`BP_<X>Spell_C`, conferida como `SpellTool`) via `MultiFX2.MultiFX2Manager.SpawnFX` no boneco de quem lançou,
  virado para o alvo. Limite de 6 efeitos/s. Nada que aplique dano no jogo é chamado (dano é do servidor).

## Hora do dia e clima (#27)

`sync::clock::WorldClock` extrapola a hora do `WorldTime` do servidor. A cada 30 s o mod lê a hora do jogo
(`GameScheduler.Scheduler.GetSimulatedHourBP/MinuteBP`, estáticas) e, se a diferença passar de 15 min, chama
`Scheduler.Get()` → `AdvanceTimeTo(0, h, m, 0)`; relógio parado no servidor vira `StopTime(true, "HLMP")`.
Clima: `Weather.WeatherMasterComponent.GetValidWeatherPresets` (uma vez por mapa) → preset escolhido por
`weather_presets` do `mod.toml` ou por palavra-chave (`clear`, `rain`, `storm`...) → `SetOverrideWeather(...,
bInstantChange = false)`. Desligue com `sync_world_time = false`.

## HUD, chat e avisos (#15–#17)

**Avaliação do overlay DX12 (#15).** Um overlay próprio exigiria hook de `IDXGISwapChain::Present` +
`ExecuteCommandLists` e uma camada de UI (ex. `hudhook`/imgui). Isso traz um segundo MinHook para o processo
(conflito com o nosso), depende de offsets da fila de comandos do D3D12 e não pode ser validado sem o jogo:
risco alto de travar o jogo de todos. Escolhemos desenhar **no canvas do próprio jogo**: observador pós
`Engine.HUD.ReceiveDrawHUD` chamando `HUD.DrawRect`, `HUD.DrawText` e `HUD.Project` (todas no dump), sem
hook gráfico nem dependência nova.

- Camada pura (`hud/`, testada): `Hud` (chat com histórico, avisos com prazo, lista de jogadores, vida/XP,
  inventário, diálogo/loja, dica de interação, estado da conexão) gera um `HudFrame` em coordenadas virtuais
  1920×1080 (`hud::draw`). `hud::keys` converte teclas configuráveis.
- Camada gráfica (`ue::overlay`): recebe o quadro pronto (`GameBridge::render_hud`) e só desenha; nunca
  bloqueia a game thread (`try_lock`), no máximo 400 comandos por quadro.
- Teclado (`ue::input`): subclasse da janela `UnrealWindow` deste processo (`SetWindowLongPtrW`). Em modo de
  digitação, `WM_KEYDOWN`/`WM_CHAR` não chegam ao jogo; `WM_KEYUP` sempre passa (sem teclas "presas").

| Tecla (padrão, `[keys]` no `mod.toml`) | Ação |
|---|---|
| `Enter` | abre o chat / envia; `Esc` cancela |
| `F2` | lista de jogadores |
| `F3` | inventário |
| `F4` | falar com o NPC mais próximo (até `interact_distance` cm) — abre diálogo/loja; `1`–`9` compra |
| `F6` | reaparecer depois de derrotado |

Avisos (#17): entrada/saída, expulsão, XP e subida de nível, dano recebido, derrota/reaparecimento, itens
recebidos, compras e recusas, avisos do servidor e mudança de clima.

## Testes sem o jogo

`cargo test -p hlmp-mod` roda os testes unitários da parte pura (`sync/`, `hud/`, `runtime/`, `handoff/`,
`diagnostics`) e dois testes ponta a ponta com o servidor real e pontes falsas: `tests/sync_e2e.rs` (conta
nova, visual, posição) e `tests/gameplay_e2e.rs` (criatura replicada para o mod; feitiço "lançado" por um mod
chega ao servidor e vira efeito visual no outro). A parte `ue/` + `game/ue_bridge/` só se valida no jogo.

## Roteiro de validação no jogo

Ordem sugerida (cada passo depende do anterior). Registre o resultado em `docs/roadmap.md` e, para os
endereços, em `ue/signatures.rs`.

1. **Endereços (#1–#3):** `diagnostics = true`; abrir o jogo pelo launcher; conferir `verificacao.toml` sem
   `problems` (assinaturas com 1 ocorrência, vtable concordando, detour chamado, game thread < 100 ms).
2. **Personagem local:** no mundo, o segundo relatório deve trazer `K2_GetActorLocation` ok; `calibration_log =
   true` e ajustar `idle/jog/sprint_speed` (#6).
3. **Bootstrap:** conta nova (criador do jogo → `SubmitLook`) e conta existente (visual, casa (#7) e posição
   aplicados). Conferir no log `IsSaveGameBlocked` verdadeiro (#8) e que o save do jogo não muda ao sair.
4. **HUD (#15–#17):** HUD aparece; `Enter` abre o chat e o personagem não anda enquanto digita; avisos.
5. **Bonecos (#9–#14):** com `hlmp-bot` (`--count 3`): bonecos aparecem, andam com animação, têm nome, somem
   ao sair do bot e são recriados após viagem rápida/troca de mapa. Testar `puppet_class` alternativa se o
   estudante não aparecer.
6. **Feitiços (#19, #22):** lançar Incendio/Confringo num bot e num inimigo do servidor; conferir
   `CastSpell` no log do servidor e o efeito visual no outro cliente.
7. **Entidades (#25, #26):** criaturas/NPCs do `content/` aparecem com a classe certa; `F4` abre diálogo e
   loja; compra chega ao inventário (`F3`).
8. **Morte e reaparecimento (#21):** ser derrotado, `F6`, teleporte para o ponto do servidor.
9. **Hora e clima (#27):** hora do jogo segue a do servidor; trocar clima no painel.
10. **Reconexão (#28):** derrubar a rede/servidor por 10 s; o mod reconecta e os bonecos voltam.

## Logs e configuração

| Arquivo | Conteúdo |
|---|---|
| `%LOCALAPPDATA%\hlmp\session.json` | ticket do launcher (apagado pelo mod ao ler) |
| `%LOCALAPPDATA%\hlmp\mod.toml` | overrides opcionais (`ModConfig`) |
| `%LOCALAPPDATA%\hlmp\logs\mod.log` | log do mod; nível via variável de ambiente `HLMP_LOG` |
| `%LOCALAPPDATA%\hlmp\logs\verificacao.toml` | relatório do autoteste (`diagnostics = true`) |

Opções do `mod.toml` (todas opcionais; valores inválidos impedem o mod de iniciar, com o erro no log):

| Opção | Padrão | Para quê |
|---|---|---|
| `gobjects_rva`, `gnames_rva`, `process_event_vtable_index` | assinaturas, `0x44` | endereços manuais |
| `diagnostics` | `false` | autoteste + `verificacao.toml` |
| `calibration_log` | `false` | velocidades medidas no log (#6) |
| `idle_speed`, `jog_speed`, `sprint_speed` | 10, 250, 550 | limiares de movimento (cm/s) |
| `sync_rate` | 30 | ticks por segundo do runtime |
| `interpolation_delay_ms` | 100 | atraso de interpolação |
| `auto_enter_world` | `true` | pular o menu do jogo |
| `reconnect`, `reconnect_max_attempts` | `true`, 20 | reconexão automática (#28) |
| `apply_house` | `true` | casa do servidor no visual (#7) |
| `block_local_saves` | `true` | bloquear o save local (#8) |
| `sync_world_time` | `true` | hora e clima do servidor (#27) |
| `weather_presets` | vazio | tabela `clear`/`cloudy`/`rain`/`storm`/`fog`/`snow` → preset do jogo |
| `puppet_class` | `BlueprintGeneratedClass BP_Student.BP_Student_C` | classe dos bonecos de jogadores |
| `puppet_collision` | `false` | bonecos colidem |
| `puppet_spawns_per_second` | 4 | ritmo de criação de bonecos |
| `nameplate_distance`, `interact_distance` | 3000, 400 | distâncias (cm) |
| `spell_effects`, `report_spells` | `true`, `true` | feitiços (#22, #19) |
| `hud` | `true` | HUD, chat e teclado |
| `[keys]` `chat`, `players`, `inventory`, `interact`, `respawn` | `Enter`, `F2`, `F3`, `F4`, `F6` | teclas (`A`–`Z`, `0`–`9`, `F1`–`F12`, `Enter`, `Tab`...; `Esc` é reservado) |
