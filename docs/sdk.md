# SDK: do dump às tipagens Rust

```mermaid
flowchart LR
    H[sdk/headers-1613387/*.h<br/>dump do jogo] --> P[sdk-gen: parser]
    B[sdk/bindings.toml<br/>o que expor] --> G[sdk-gen: gerador]
    P --> G --> R[rustfmt] --> O[crates/arcantia-sdk/src/generated.rs]
    P --> I[sdk-gen inspect / find]
```

## Formato do dump

```cpp
// Class Engine.Actor                          ← rótulo + Pacote.Nome
// Size: 0x248 (Inherited: 0x28)
struct AActor : UObject {                      ← nome C++ : pai
	struct USceneComponent* RootComponent; // 0x158(0x08)        ← campo // offset(tamanho)
	char bHidden : 1; // 0x58(0x01)                               ← bitfield
	char pad_28[0x8]; // 0x28(0x08)                               ← preenchimento
	struct FVector K2_GetActorLocation(); // Function Engine.Actor.K2_GetActorLocation // (flags) // @ game+0x...
};
// Enum Engine.EMovementMode
enum class EMovementMode : uint8 { MOVE_None = 0, ... };
```

Rótulos: `Class`, `BlueprintGeneratedClass`, `AnimBlueprintGeneratedClass`, `WidgetBlueprintGeneratedClass`,
`AblAbilityBlueprintGeneratedClass`, `ControlRigBlueprintGeneratedClass`, `ScriptStruct`, `UserDefinedStruct`,
`Enum`, `UserDefinedEnum`. Campos e funções de Blueprint podem ter espaços no nome (`float Rotation Rate X ;`).
O parser reconhece 100% das linhas do dump atual; linhas desconhecidas viram avisos (não interrompem).

## O que é gerado

Para cada item de `bindings.toml`, dentro de `arcantia_sdk::<pacote>` (`engine`, `phoenix`, `coreuobject`...):

```rust
pub mod actor {                         // Class Engine.Actor
    pub const FULL_NAME: &str = "Engine.Actor";
    pub const OBJECT_PATH: Option<&str> = Some("/Script/Engine.Actor");
    pub const SIZE: usize = 0x248;
    pub const SUPER: Option<&str> = Some("CoreUObject.Object");
    pub mod offsets {
        pub const ROOT_COMPONENT: usize = 0x158;
        pub const B_HIDDEN: crate::BitField = crate::BitField { offset: 0x58, bit: 0, width: 1 };
    }
    pub mod functions {
        pub const K2_GET_ACTOR_LOCATION: crate::FunctionRef = crate::FunctionRef { full_name: "Function Engine.Actor.K2_GetActorLocation", .. };
    }
}
```

- **Structs** só com campos primitivos/POD (ex.: `FVector`, `FTransform`) viram `#[repr(C)] struct`, com
  `assert!` de tamanho e offsets em tempo de compilação. `bool` vira `u8`.
- **Enums** viram newtypes (`pub struct EMovementMode(pub u8)` + constantes). Valores desconhecidos não geram UB.
- `arcantia_sdk::types::*` reexporta structs POD e enums.
- Offsets em `offsets` são só os **próprios** da classe. Para herdados, use o módulo da classe pai (`SUPER`).

## Tipos do jogo usados pelo mod

Cada entrada de `bindings.toml` tem um comentário dizendo para quê. Resumo por recurso (detalhes em
[mod-runtime.md](mod-runtime.md)):

| Recurso | Classes / enums |
|---|---|
| Personagem local, bootstrap | `Phoenix.Biped_Player`, `Engine.Actor`/`SceneComponent`/`Character`/`CharacterMovementComponent`, `Phoenix.PhoenixGameInstance`, `Phoenix.AvatarPresetsManager`, `Engine.KismetStringLibrary`, `Engine.EMovementMode` |
| Casa | `Phoenix.SocialEnumsBlueprintLibrary`, `Phoenix.HouseIds` |
| Save local | `Phoenix.SaveManager`, `Phoenix.ESaveBlockReason` |
| Bonecos e entidades | `Engine.GameplayStatics`, `Engine.Pawn`, `Engine.EAutoPossessAI`, `Engine.ESpawnActorCollisionHandlingMethod`, `CoreUObject.Transform`/`Quat` |
| HUD | `Engine.HUD` (`ReceiveDrawHUD`, `DrawText`, `DrawRect`, `Project`), `CoreUObject.LinearColor` |
| Entrada | `Phoenix.PhoenixGameInstance`, `RootLevel.RootLevel_C`, `PersistentData.PersistentData`, `Phoenix.UIManager` |
| Feitiços (#19) | `Phoenix.WandTool` (`OnActiveSpellToolChanged`), `Phoenix.SpellTool` (`GetActiveTarget`, `DatabaseName`, `MuzzleFX2`), `Phoenix.LockManagerInterface`, `Phoenix.QuickActionManager`, `MultiFX2.MultiFX2Manager` (`SpawnFX`) |
| Vida e derrota | `Phoenix.ObjectStateInfo`, `Phoenix.NPC_Character` (`Kill`) |
| Hora e clima (#27) | `GameScheduler.Scheduler`, `Weather.WeatherMasterComponent` |

Classes de blueprint (`BP_Student_C`, `BP_<X>Spell_C`, arquétipos das entidades) não entram no
`bindings.toml`: são achadas pelo nome em runtime e conferidas com `Engine::is_a` contra a classe nativa.

## Fluxo de trabalho

```bash
cargo sdk-inspect Biped_Player              # herança completa com offsets
cargo sdk-inspect Biped_Player --own --functions
cargo run -p arcantia-sdk-gen -- find "^Phoenix\.Wand" # tipos por regex
cargo run -p arcantia-sdk-gen -- find "SpellTool" --members --limit 100
# edite sdk/bindings.toml
cargo sdk-gen                               # regenera
cargo sdk-check                             # confere se está atualizado
```

## Os dumps no repositório

| Pasta | Origem | Uso |
|---|---|---|
| `sdk/headers-1613387/` | gerado por nós, com o jogo aberto no mundo (2.757 arquivos, pacotes carregados) | **padrão** do gerador e das buscas |
| `sdk/headers/` | dump antigo de terceiros (7.380 arquivos, mais Blueprints carregados) | consulta: `--headers sdk/headers` |

Os dois são somente leitura. Um Blueprint só entra no dump se estava carregado na hora: se não achar no novo,
procure no antigo e confirme no jogo com o console de desenvolvimento.

## Atualizando para um novo patch do jogo

1. Gere um dump novo numa pasta própria (`sdk/headers-<versão do conteúdo>`): mod com `--features dev-console`,
   jogo no mundo, comando `dump <pasta>` no console. Nunca sobrescreva uma pasta existente.
2. Aponte o padrão de `--headers` (`tools/sdk-gen/src/main.rs`) para ela e rode `cargo sdk-gen`. Se uma classe
   sumiu ou mudou de nome, o gerador lista o que falta.
3. Revise o diff de `generated.rs`: offsets que mudaram indicam código do mod a reverificar.
4. Confira as assinaturas no executável novo (`ue/signatures.rs`) e teste no jogo.
