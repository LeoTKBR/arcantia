# hlmp-mod — regras específicas

Esta DLL roda **dentro do processo do jogo**. Um erro aqui derruba o Hogwarts Legacy do jogador.
Detalhes técnicos: [docs/mod-runtime.md](../../docs/mod-runtime.md).

## Camadas (não pule camadas)

```
runtime.rs  ──>  sync/ (puro)  ──>  game::GameBridge (trait)
                 net.rs (thread tokio)      └── game/ue_bridge.rs  ──>  ue/ (unsafe, Windows)
```

- `runtime`, `sync`, `net`, `ticket`, `config`, `scan`: **sem `unsafe`, sem Windows**, com testes unitários.
- `ue/` e `game/ue_bridge.rs`: únicos lugares com acesso à memória do jogo. Compilam só em Windows (`#[cfg(windows)]`).
- Para testar lógica nova, implemente-a fora de `ue/` e use um `GameBridge` falso (ver `tests/sync_e2e.rs`).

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
- O usuário pode sobrescrever endereços em `%LOCALAPPDATA%\hlmp\mod.toml` (`gobjects_rva`, `gnames_rva`,
  `process_event_vtable_index`). Mantenha esse caminho de escape ao mudar a inicialização.
- `Engine::init` valida que `GObjects[0]` é `/Script/CoreUObject`. Não remova validações; adicione mais.

## Validação

- Logs do mod: `%LOCALAPPDATA%\hlmp\logs\mod.log` (filtro via variável `HLMP_LOG`).
- Código que depende do jogo **não está pronto** até ser testado no jogo real. Ao entregar, diga o que foi e o que
  não foi validado.
