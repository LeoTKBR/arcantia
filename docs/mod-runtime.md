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

`game/ue_bridge.rs`:
1. `Class Phoenix.Biped_Player` → instâncias que não são CDO (`RF_ClassDefaultObject`);
2. `Actor.RootComponent` → `SceneComponent.RelativeLocation`/`RelativeRotation`;
3. `Character.CharacterMovement` → `MovementComponent.Velocity` e `CharacterMovementComponent.MovementMode`.

Busca do personagem é limitada a uma vez a cada 2 s, e o ponteiro em cache é revalidado com `is_a` a cada tick.

## Game thread

A engine não é thread-safe. `ue::hooks::install` coloca um detour (MinHook) em `ProcessEvent`; a cada chamada
na game thread, a fila de `run_on_game_thread` é drenada (sem reentrância, com `catch_unwind` por tarefa).

Use a fila para: spawn/destroy de atores, `K2_SetActorLocationAndRotation`, qualquer `ProcessEvent`.

## Logs e configuração

| Arquivo | Conteúdo |
|---|---|
| `%LOCALAPPDATA%\hlmp\session.json` | ticket do launcher (apagado pelo mod ao ler) |
| `%LOCALAPPDATA%\hlmp\mod.toml` | overrides opcionais (`ModConfig`) |
| `%LOCALAPPDATA%\hlmp\logs\mod.log` | log do mod; nível via variável de ambiente `HLMP_LOG` |
