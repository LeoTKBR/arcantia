---
name: client-mod
description: Como mexer no mod do cliente (arcantia-mod, a DLL injetada no Hogwarts Legacy) sem derrubar o jogo. Use ao editar qualquer coisa em crates/arcantia-mod (runtime, sync, hud, game, game/ue_bridge, ue), ao chamar uma função ou ler um campo do jogo, ao tratar uma ServerMessage nova no cliente, ao esconder/mostrar atores nativos, ao mexer no HUD ou no teclado, ou quando algo "funciona no teste mas trava no jogo".
---

# Mod do cliente (`crates/arcantia-mod`)

A DLL roda **dentro do processo do jogo**: um erro derruba o Hogwarts Legacy de quem joga. Regras locais em
[crates/arcantia-mod/CLAUDE.md](../../../crates/arcantia-mod/CLAUDE.md); detalhes de engine em
[docs/mod-runtime.md](../../../docs/mod-runtime.md). O servidor decide tudo; o mod só aplica e relata.

## Camadas (de cima para baixo, sem pular)

| Camada | Arquivos | Pode | Não pode |
|---|---|---|---|
| `runtime/` | `mod.rs` (`Client::on_message`, laço), `bootstrap.rs` (menu → mundo, puro), `net.rs` (thread tokio, reconexão), `reconnect.rs`, `world.rs` | orquestrar, decidir quando chamar a ponte | `unsafe`, `ue::*` |
| `sync/` | `interp.rs`, `puppets.rs`, `entities.rs`, `spells.rs`, `loadout.rs`, `clock.rs`, `clips.rs`, `anim.rs`, `playout.rs` (relógio de reprodução, atraso adaptativo), `netsim.rs` (simulação da rede, só testes), `map.rs` (`ServerMap`: objetos do mapa do servidor, fila com orçamento por tick, regras nativas, pontos de viagem, zona, exportação) | lógica pura e testada | tocar no jogo |
| `hud/` | `mod.rs` (`Hud`), `draw.rs` (`HudFrame` 1920×1080 virtual), `keys.rs` | modelo e desenho puros | tocar no jogo |
| `handoff/` | `config.rs` (`mod.toml` → `ModConfig`), `ticket.rs`, `status.rs` | arquivos trocados com o launcher | — |
| `game/mod.rs` | trait **`GameBridge`**, `native_action`, `is_story_prop`, `classify_movement` | decidir por nome/posição (puro) | `unsafe` |
| `game/ue_bridge/` | `mod.rs` (`UeBridge`, `REQUIRED_FUNCTIONS`, `STATIC_CLASSES`), `calls.rs`, `entry.rs`, `puppets.rs`, `spells.rs`, `locks.rs`, `population.rs` (população do modo história + regras nativas `keep`/`hide`/`passable` do servidor), `map.rs` (cria/destrói só os atores do mapa que o mod criou, estado de portas `Phoenix.Door` e colisão, varredura da exportação; compila, mas não foi validado no jogo — ver [mod-runtime.md](../../../docs/mod-runtime.md#mapa-do-servidor-no-cliente-protocolo-v6)) | chamar o jogo por reflexão | lógica de jogo que dá para testar fora |
| `ue/` | `mod.rs` (`Engine`), `call.rs` (`CallFrame`), `hooks.rs`, `memory.rs`, `overlay.rs`, `input.rs`, `events.rs`, `signatures.rs`, `console.rs`, `dump.rs`, `diagnostics.rs` | `unsafe`, Windows | regras de jogo |

`runtime`/`sync`/`hud` **nunca** chamam `ue::*`: tudo passa por `GameBridge`. Método novo na ponte = método no trait com
implementação padrão "sem efeito" (as pontes falsas dos testes continuam compilando) + implementação em `UeBridge`.

## Receita: usar uma função ou campo novo do jogo

1. Ache no dump (skill `sdk-dump`): `cargo sdk-inspect <Classe> --functions` ou
   `cargo run -p arcantia-sdk-gen -- find "<regex>" --members`. Nunca invente nomes nem offsets.
2. Se a classe ainda não está exposta: acrescente em `sdk/bindings.toml` com comentário do porquê → `cargo sdk-gen` →
   commit do `generated.rs` junto.
3. Função nova vai em `REQUIRED_FUNCTIONS` (`game/ue_bridge/mod.rs`): o quadro é pré-carregado fora da game thread e o
   autoteste confere que ela existe. Função estática: a classe vai em `STATIC_CLASSES` (usa o CDO).
4. Chame por reflexão, na game thread (padrão real de `population.rs`):

   ```rust
   let mut seats = engine.frame(&population::functions::ENABLE_SEAT_FILLERS)?;
   seats.set_bool("inActivate", false)?;          // parâmetro pelo NOME, offset achado em runtime
   // SAFETY: game thread; gerenciador vivo (conferido com is_live).
   unsafe { engine.invoke(manager, &mut seats) };
   let ret: ObjectPtr = frame.get("ReturnValue")?; // quando há retorno
   ```

   Dentro de `game/ue_bridge/`, chegue à game thread por `self.on_game_thread("o-que", |engine| { ... })` (privado da
   ponte) ou `ue::hooks::run_on_game_thread`. O runtime nunca faz isso: ele chama um método do `GameBridge`.
5. Teste a lógica pura com `GameBridge` falso (`tests/sync_e2e.rs`, `tests/gameplay_e2e.rs`) e valide no jogo
   (skill `game-testing`). Investigue ao vivo com o console: `call <Classe> <Função> p=v`, `props`, `funcs`, `near`.

## Regras que não se negociam

- Todo `unsafe` tem `// SAFETY:`; `unsafe fn` documenta `# Safety`. Nunca crie `&T`/`&mut T` para memória do jogo:
  copie com `ue::memory::read::<T>()`/`read_checked`. Nunca leia `bool`/`enum` Rust direto da memória (leia `u8`).
- Ponteiros do jogo podem ser nulos ou velhos: `read_checked`, `Engine::is_live` + `is_a` antes de usar,
  principalmente depois de troca de mapa (`on_world_unloaded` esquece tudo).
- Escrita, spawn e `ProcessEvent` **só na game thread**, com orçamento de **≤ 1 ms por tick**. Buscas no GObjects
  nunca na game thread (faça antes, com cache; `population.rs` varre numa thread à parte a cada 2 s).
- Observadores (`hooks::watch`) só copiam valores, usam `try_lock` e nunca bloqueiam. Nenhum `panic` atravessa FFI
  (`catch_unwind` em todo callback chamado pelo jogo).
- **Nunca chame endereços `@ game+0x...` do dump**: funções são achadas por nome (`FunctionRef::full_name` →
  `Engine::find_function`).
- `DllMain` só cria a thread do runtime.
- `ServerMessage` nova ⇒ braço no `match` de `runtime/mod.rs` (o compilador obriga).
- O mod nunca decide progresso, dano ou abate: só relata (`CastSpell`, `InteractObject`...) e aplica o que vem.

## Lições aprendidas no jogo real (conferidas em `docs/mod-runtime.md` e no `git log`)

| Lição | Fonte |
|---|---|
| **Nunca destrua atores nativos** nem desligue o `DynamicObjectManager`: as duas coisas travaram a tela de carregamento da viagem rápida. Esconda ou deixe atravessável | `mod-runtime.md` ("Mundo sem a população"), commit 7bf548f |
| Personagens nativos (`Character`) somem pelo gerenciador de visibilidade do jogo, `ManagedStateComponent` com prioridade máxima (ele manda no `SetActorHiddenInGame` deles), mais sem colisão, sem movimento e sem IA (`DetachFromControllerPendingDestroy`). O código só usa esse caminho em `Character` | `population.rs` (`hide_now`), commit 7bf548f |
| Objeto que não é personagem (armaduras, bloqueios) sai de cena com `SetActorHiddenInGame` + sem colisão, junto com os atores filhos (as alabardas) | `population.rs`, commit 057ef1e |
| `Tier4_Actor` (alunos sentados, multidão) **ignora** `SetActorHiddenInGame`: esconda a malha raiz com `SetVisibility` propagado | `mod-runtime.md`, commit 057ef1e |
| `PopulationManager.EnableSeatFillers(false)` em cada mapa: sem figurantes novos nas cadeiras; bichos do ambiente: `AmbientCreatureSpawnManager.SetSpawningEnabled(false)` + `CullAllCreatures` | `population.rs`, commit 057ef1e |
| Para achar o que ainda bloqueia uma passagem: console, `near 1500 [texto]` no lugar | `mod-runtime.md` |
| HUD no canvas do jogo (`ReceiveDrawHUD`), não overlay DX12 (segundo MinHook, risco de travar). Fontes que a engine já carrega: Roboto e `RobotoDistanceField` (só Latin-1: `hud::draw::bold_safe` troca travessões e aspas curvas) | `mod-runtime.md` ("HUD") |
| `NewGame` devolve `true` sem viajar; quem viaja é `PhoenixOpenLevel`. Ter `Biped_Player` não quer dizer estar no mundo (já existe no `RootLevel`) | `mod-runtime.md` ("Entrada") |
| Abrir o criador antes de a tela de título ficar pronta trava o jogo. Primeira execução (idioma, termos): o mod espera; nada é aceito pelo jogador | `mod-runtime.md` |
| `SpellTool.OnCastSpell` existe no dump mas o jogo nunca chama: o lançamento vem de `WandTool.OnActiveSpellToolChanged`; carregar feitiços dispara o mesmo evento (ignore 2 s) | `mod-runtime.md` ("Feitiços") |
| Ordem das travas: `LockManagerInterface.Unlock` → `WandTool.LoadAllSlottedSpells`/`LoadAllAccessibleSpells` → `QuickActionManager.SlotSpellFromCode`; o layout nativo do `TMap` de travas foi lido com `mem` e é conferido antes de usar | `mod-runtime.md`, `locks.rs` |
| NPC criado pelo mod nasce escondido: `ManagedStateComponent.BP_StartSettingHiddenPrioritized` (prioridade 15) o mostra; Animation Blueprint fica parado sem a IA do jogo: use `PlayAnimation` | `mod-runtime.md` ("Bonecos") |
| Classe que o jogo ainda não carregou: ache pelo caminho no pool de nomes e carregue com `KismetSystemLibrary.LoadClassAsset_Blocking` | `mod-runtime.md` |
| Episkey não pode ser lançado pelo jogador; Stupefy/Protego/ataque básico têm botão próprio e não vão para a barra | `config/content/README.md`, `mod-runtime.md` |

## Diagnóstico

- Log: `%LOCALAPPDATA%\arcantia\data\logs\mod.log` (nível por `ARCANTIA_LOG`). Status para o launcher: `mod-status.json`.
- `mod.toml` (`%LOCALAPPDATA%\arcantia\data\mod.toml`): `diagnostics = true` (autoteste → `verificacao.toml`),
  `calibration_log`, endereços manuais (`gobjects_rva`...). Tabela completa em `docs/mod-runtime.md`.
- Console de desenvolvimento: `cargo build --release -p arcantia-mod --features arcantia-mod/dev-console` e
  `python tools/dev-game/hl.py "<comando>"` (skill `game-testing`). Nunca vai nos pacotes.

## Checklist de pronto

- [ ] `cargo fmt --all`; `cargo clippy -p arcantia-mod --all-targets -- -D warnings`; `cargo test -p arcantia-mod`.
- [ ] Lógica nova fora de `ue/`, pura e testada; `unsafe` fino e com `// SAFETY:`.
- [ ] Funções novas em `REQUIRED_FUNCTIONS`; tipos novos em `bindings.toml` + `cargo sdk-gen`.
- [ ] `docs/mod-runtime.md` atualizado (o que foi provado e o que não foi).
- [ ] Testado no jogo real **ou** dito explicitamente: "compila, mas não foi validado no jogo".
