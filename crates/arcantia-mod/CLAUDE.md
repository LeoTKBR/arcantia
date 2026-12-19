# arcantia-mod — regras específicas

Esta DLL roda **dentro do processo do jogo**. Um erro aqui derruba o Hogwarts Legacy do jogador.
Detalhes técnicos: [docs/mod-runtime.md](../../docs/mod-runtime.md).

## Pastas e camadas (não pule camadas)

```
handoff/ (config, ticket, status)     ← arquivos trocados com o launcher
runtime/mod.rs ──> runtime/bootstrap.rs (máquina de estados pura)
     │         ──> runtime/net.rs (thread tokio, reconexão) + reconnect.rs, world.rs (puros)
     ├──> hud/ (puro: modelo do HUD, teclas, quadro de desenho)
     ├──> diagnostics.rs (puro: relatório de verificação, calibração)
     └──> sync/ (puro: interp, bonecos, entidades, feitiços, relógio, mapa) ──> game::GameBridge (trait)
                               └── game/ue_bridge/ (calls, puppets, spells, population, locks, map)
                                        └──> ue/ (unsafe, Windows: memory, call, hooks,
                                                  overlay, input, events, diagnostics)
scan.rs (puro)  ← usado por ue/ para achar GObjects/GNames
```

- `runtime/`, `sync/`, `hud/`, `handoff/`, `diagnostics.rs`, `scan.rs`: **sem `unsafe`, sem Windows**, com testes unitários.
- `ue/` e `game/ue_bridge/`: únicos lugares com acesso à memória do jogo. Compilam só em Windows (`#[cfg(windows)]`).
- Observadores de funções do jogo (`ue::hooks::watch`) rodam na game thread: só copiam valores (sem buscas no
  GObjects, sem alocação grande, sem bloquear — use `try_lock`).
- `runtime` e `sync` **nunca** chamam `ue::*`: tudo passa por `GameBridge` (entrar no mundo, aplicar/capturar o
  visual, posição, mensagens na tela).
- O **servidor é a fonte de verdade**: o mod só aplica o que vem dele (personagem, visual, posição salva, regras de
  PvP, XP). Nada no cliente decide progresso, dano ou abate; o mod apenas relata eventos para o servidor validar.
- **Mapa do servidor** (`sync/map.rs` decide, `game/ue_bridge/map.rs` aplica): objetos, portas, teleportes, zonas e
  regras nativas (`keep`/`hide`/`passable`) vêm do servidor; o mod não inventa nem guarda mapa próprio.
- **Nunca destrua atores nativos do jogo** (`K2_DestroyActor` e afins em ator que não foi o mod que criou): o jogo
  continua usando esses atores (agenda dos alunos, carregamento da viagem rápida) e destruir já travou a viagem
  rápida (7bf548f). Para tirar de cena, esconda e desligue a colisão: em `Character`, o caminho de
  `population.rs`; nos outros, `SetActorHiddenInGame` (figurantes `Tier4_Actor` ignoram: esconda a malha raiz).
- Para testar lógica nova, implemente-a fora de `ue/` e use um `GameBridge` falso (ver `tests/sync_e2e.rs`).
- Mensagem nova do servidor (`ServerMessage`) ⇒ trate no `match` de `runtime/mod.rs` (o compilador obriga).

## Regras de `unsafe`

- Todo bloco `unsafe` tem um comentário `// SAFETY:` explicando por que é correto (lint ativo).
- Funções `unsafe fn` documentam a seção `# Safety`.
- Nunca crie `&T`/`&mut T` apontando para memória do jogo. Copie com `ue::memory::read::<T>()` ou `read_checked`.
- Nunca leia `bool` ou `enum` Rust diretamente da memória do jogo (valor inválido = UB). Leia `u8` e converta;
  os enums gerados no SDK são newtypes (`EMovementMode(pub u8)`) por isso.
- Ponteiros vindos do jogo podem ser nulos ou estar obsoletos: valide com `read_checked`/`is_readable` ao seguir
  cadeias (ator → componente → campo), principalmente após carregamentos de mapa.
- Nenhum `panic` pode atravessar FFI: `DllMain`, o detour de `ProcessEvent` e as tarefas da game thread já usam
  `catch_unwind`; mantenha isso em qualquer callback novo chamado pelo jogo.

## Game thread

- **Leituras** de posição fora da game thread são toleradas (valores podem vir "rasgados"; tudo bem para posição).
- **Escritas, spawn de atores e chamadas `ProcessEvent`** só na game thread: use
  `ue::hooks::run_on_game_thread(|| { ... })`.
- Nada de trabalho pesado na game thread (≤ 1 ms por tick). Buscas no GObjects são caras: faça cache
  (`Engine::find_object` já usa cache) e limite a frequência.
- `DllMain` só cria a thread do runtime. Nunca bloqueie, aloque muito ou carregue bibliotecas ali.

## Endereços e assinaturas

- Assinaturas em `ue/signatures.rs` estão **não verificadas** até alguém confirmar no binário real. Ao verificar,
  preencha `verified_on` com a versão do jogo e registre em `docs/mod-runtime.md`.
- O usuário pode sobrescrever endereços em `%LOCALAPPDATA%\arcantia\data\mod.toml` (`gobjects_rva`, `gnames_rva`,
  `process_event_vtable_index`). Mantenha esse caminho de escape ao mudar a inicialização.
- `Engine::init` valida que `GObjects[0]` é `/Script/CoreUObject`. Não remova validações; adicione mais.

## Validação

- Logs do mod: `%LOCALAPPDATA%\arcantia\data\logs\mod.log` (filtro via variável `ARCANTIA_LOG`).
- Código que depende do jogo **não está pronto** até ser testado no jogo real. Ao entregar, diga o que foi e o que
  não foi validado.
