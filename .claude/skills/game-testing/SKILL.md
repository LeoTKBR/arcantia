---
name: game-testing
description: Como testar o mod no Hogwarts Legacy REAL com segurança (saves do usuário, processos, teclado e mouse). Use quando alguém pedir para "testar no jogo", "validar no jogo real", "abrir o jogo", "ver se aparece/funciona no jogo", tirar captura de tela do jogo, usar o console de desenvolvimento (cmd.txt/out.txt, near, mem, call), ou antes de declarar pronto um código que toca a memória do jogo.
---

# Testes no jogo real

Scripts em [`tools/dev-game/`](../../../tools/dev-game/README.md); passo a passo original em
[docs/mod-runtime.md](../../../docs/mod-runtime.md#como-testar).

**Nunca abra o jogo sem pedido explícito** do usuário (ou de quem delegou a tarefa com essa autorização). Sem isso,
entregue com "compila, mas não foi validado no jogo" e diga como validar.

## Regras de segurança (todas obrigatórias)

1. **Saves do usuário:** `%LOCALAPPDATA%\Phoenix\Saved` nunca é apagado nem editado à mão. Backup conferido por
   SHA-256 antes; restauração e conferência depois (`saves.py`). Arquivos novos são movidos para dentro do backup.
   O backup vai numa pasta própria (`$TEMP/arcantia-saves-<data>`), **nunca** dentro de uma pasta de compilação
   (`E:/arcantia-targets/*`, `builds/target/`): elas são limpas para liberar disco, e um backup guardado lá já se perdeu
   no meio de um teste (18/12/2026), sem como restaurar `SaveGameList.sav` e `SavedUserOptions.sav`.
2. **Servidor próprio:** `test-server.ps1` sobe em `127.0.0.1:17777`, banco em memória, sem UPnP nem IP público, numa
   pasta temporária. Agente em paralelo: a porta da área no quadro (`-Port 17980` → pasta `%TEMP%\arcantia-teste-17980`),
   repetida no `stop`. Nunca use `builds\server`, `data\` de ninguém nem a porta de um servidor em uso.
3. **Processos só por PID** (um hook bloqueia por nome): jogo por `hl.py pid` → `hl.py kill <pid>`; servidor pelo
   `srv.pid` (`test-server.ps1 stop`). Encerre só o que o teste abriu.
4. **Teclado e mouse do usuário são intocáveis:** teclas só por `key.py` (PostMessage para a janela `UnrealWindow` do
   jogo). Nada de `SendInput`, mover o mouse, clicar ou trazer janelas para a frente.
5. **Relatórios de travamento:** se o `CrashReportClient` abrir, não envie nada. Leia o `CrashContext.runtime-xml`
   (em `%LOCALAPPDATA%\Phoenix\Saved\Crashes\...`) se ajudar, e feche a janela dele pelo PID.
6. **EULA e primeira execução** (idioma, termos, login WB): são do jogador. Nunca aceite por ele; peça para a pessoa.
7. **Caminho do jogo** nunca fixo em script ou código: o launcher acha pela loja (Steam/Epic); `--game` só se falhar.
8. **DLL com `dev-console`** é só para teste: nunca vai em pacote (o `build.bat` não liga a feature).
9. **Limpeza no fim**, mesmo se falhar.

## Passo a passo

```bash
D=tools/dev-game
B="$TEMP/arcantia-saves-$(date +%Y%m%d-%H%M%S)"
python $D/saves.py backup "$B"                                    # 1. backup conferido

CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 \
CARGO_PROFILE_RELEASE_INCREMENTAL=true \
cargo build --release -p arcantia-mod -p arcantia-launcher -p arcantia-server --features arcantia-mod/dev-console   # 2. build rápido

powershell -NoProfile -ExecutionPolicy Bypass -File $D/test-server.ps1 start -Fresh   # 3. PID + fingerprint
bash $D/play.sh --user Testador --confirm-creator                 # 4. launcher CLI até "Running"
```

- `play.sh` chama `arcantia-launcher --play --server 127.0.0.1:17777 --user <nome> --password-stdin --register` (senha
  de teste via `ARCANTIA_TEST_SENHA`; servidor em memória = conta nova a cada subida). Opções extras do launcher depois
  de `--` (`--house slytherin --gender female`). Saída 0 = mod em `Running`.
- Conta nova abre o criador do jogo; `--confirm-creator` confirma pelo console (`call UI_BP_AvatarCreator_C
  FinalizeClicked`).
- `test-server.ps1 start -Pvp pvp` muda o modo de combate; `-Mods` copia os exemplos de `config/mods`.

## Durante o teste

```bash
python $D/hl.py "near 1500" "call Biped_Player K2_GetActorLocation"      # console (lote até --fim--)
python $D/hl.py --timeout 180 "dump C:/caminho/sdk/headers-NOVO"         # lote demorado
python $D/key.py k:Enter t:"teste do chat" k:Enter                      # chat do HUD
python $D/key.py k:F2 w:2 k:F2                                          # lista de jogadores
powershell -NoProfile -ExecutionPolicy Bypass -File $D/shot.ps1 -ProcId $(python $D/hl.py pid) -Out "$TEMP/hl-1.png"
cargo run -p arcantia-bot -- --address 127.0.0.1:17777 --fingerprint <hex> --count 3 --center x,y,z --radius 300
```

Veja a captura com a ferramenta Read (ela mostra imagens). Teclas lidas pelo Raw Input do jogo (andar, lançar) podem
não reagir a PostMessage: use `hl.py "call ..."` para provocar a ação.

**Console de desenvolvimento** (`crates/arcantia-mod/src/ue/console.rs`; `cmd.txt` → `out.txt` em
`%LOCALAPPDATA%\arcantia\data\dev\`, cada lote termina em `--fim--`):

| Comando | Uso típico |
|---|---|
| `find <texto...>` / `names <texto...>` | achar objeto vivo / nome de asset no pool |
| `inst <Classe>` | instâncias vivas (endereço + nome) |
| `props <alvo> [filtro]` / `funcs <alvo> [filtro]` | ler campos / ver assinaturas |
| `call <alvo> <Função> p=v ...` | chamar na game thread (alvo: hex, `Classe` ou `cdo:Classe`) |
| `trace on` → ação → `trace off` → `trace dump [filtro]` | descobrir qual função o jogo chama |
| `near <raio cm> [texto]` | atores em volta: classe, distância, oculto, colisão (o que bloqueia a passagem) |
| `mem <hex> [bytes]` | memória crua conferida + FNames (layout de mapas nativos) |
| `dump <pasta nova>` | headers de um patch novo (`docs/sdk.md`) |
| `map spawn\|list\|clear` · `export <raio>` · `classes <regex>` | objetos do mapa do servidor, exportar os nativos em volta, classes carregadas (em construção com o mapa v6) |
| `wait <s>` | pausa dentro do lote |

Logs: `%LOCALAPPDATA%\arcantia\data\logs\mod.log` (o mod), `%TEMP%\arcantia-teste\srv.log` e `data\logs` (servidor),
`%TEMP%\arcantia-teste\play.log` (launcher).

## Limpeza (sempre)

```bash
python $D/hl.py pid && python $D/hl.py kill <pid>        # só se o teste abriu o jogo
powershell -NoProfile -ExecutionPolicy Bypass -File $D/test-server.ps1 stop
python $D/saves.py restore "$B"           # simulação
python $D/saves.py restore "$B" --apply   # jogo fechado
python $D/saves.py check "$B"             # precisa dizer "idêntico ao backup"
```

## Relatório

Diga o que foi **provado** (com captura/log), o que **não** foi e por quê. Atualize a tabela "O que já foi provado
no jogo" de `docs/mod-runtime.md` (se a tarefa permitir editar esse arquivo) e o `docs/roadmap.md` (✅ só com prova
no jogo; 🧪 implementado e compilando).

## Checklist

- [ ] Backup antes, `check` "idêntico ao backup" no fim.
- [ ] Servidor de teste em memória, porta 17777, encerrado pelo PID.
- [ ] Nenhuma tecla/clique fora do `key.py`; nada aceito pelo jogador; nenhum relatório de crash enviado.
- [ ] Jogo encerrado só pelo PID e só se o teste o abriu.
