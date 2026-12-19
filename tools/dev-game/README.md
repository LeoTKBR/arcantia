# Testes no jogo real (`tools/dev-game`)

Scripts para validar o mod no Hogwarts Legacy de verdade, com segurança para a máquina e para os saves de quem
joga. Guia completo (com o porquê de cada regra): skill [`game-testing`](../../.claude/skills/game-testing/SKILL.md)
e [docs/mod-runtime.md](../../docs/mod-runtime.md#como-testar).

> **Nada aqui abre o jogo sozinho.** Só `play.sh` abre o jogo (pela loja, via launcher), e só quando alguém pede
> um teste no jogo.

| Script | Para quê |
|---|---|
| `saves.py` | backup, conferência e restauração de `%LOCALAPPDATA%\Phoenix\Saved` por SHA-256 (nunca apaga nada) |
| `test-server.ps1` | servidor de teste isolado: `127.0.0.1:17777` (ou `-Port <n>`), banco em memória, sem UPnP nem IP público; PID em `srv.pid` |
| `play.sh` | launcher em modo CLI (`--play ... --register --password-stdin`) até o mod chegar em `Running` |
| `hl.py` | console de desenvolvimento (`cmd.txt` → `out.txt` até `--fim--`); `pid`; `kill <pid>` só por PID conferido |
| `key.py` | teclas por `PostMessage` **só** para a janela do jogo (sem foco, mouse ou teclado do usuário) |
| `shot.ps1` | captura da janela do jogo por `PrintWindow` (`-ProcId`, `-Out`) |

Requisitos: Windows, Python 3.10+, PowerShell 5.1+, Git Bash (para `play.sh`) e o jogo instalado pela loja.
Os scripts procuram os executáveis em `$CARGO_TARGET_DIR` ou em `builds\target\` do repositório.
Se `powershell` não estiver no PATH (acontece no Git Bash e no terminal dos agentes), use o caminho completo:
`/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -ExecutionPolicy Bypass -File ...`.

## Regras (obrigatórias)

1. **Saves:** `saves.py backup` antes, `saves.py restore --apply` e `saves.py check` depois. Nunca apague nem
   edite nada em `%LOCALAPPDATA%\Phoenix\Saved` à mão.
2. **Servidor próprio**, porta própria (`17777`) e banco em memória. Nunca use `builds\server`, o banco de alguém
   ou a porta 7777 de um servidor em uso. Agentes em paralelo usam a porta da área no
   [quadro](../../.claude/coordenacao/quadro.md): `test-server.ps1 start -Port 17980` (pasta `%TEMP%\arcantia-teste-17980`)
   e `test-server.ps1 stop -Port 17980`; com `play.sh`, `--server 127.0.0.1:17980` e `ARCANTIA_TESTE` apontando para a pasta.
3. **Processos só por PID.** Nada de `taskkill /IM`, `Stop-Process -Name`, `pkill`, `killall` (um hook bloqueia).
   Pegue o PID com `hl.py pid` (jogo) ou `srv.pid` (servidor).
4. **Teclado e mouse do usuário são intocáveis:** só `key.py` (PostMessage para a janela do jogo). Nada de
   `SendInput`, mover o mouse ou trazer janelas para a frente.
5. **Relatório de travamento:** se o `CrashReportClient` abrir, não envie nada. Anote o que aconteceu (o
   `CrashContext.runtime-xml` fica em `%LOCALAPPDATA%\Phoenix\Saved\Crashes\...`) e feche a janela dele pelo PID.
6. **EULA e primeira execução:** termos, idioma e login da WB são do jogador. Nunca aceite por ele (o mod espera
   esse fluxo terminar). Se aparecer, pare e peça para a pessoa.
7. **Nunca** fixe o caminho do jogo em script ou código: o launcher acha pela loja; `--game` só se falhar.
8. **Limpeza no fim**, sempre (abaixo), mesmo se o teste falhar.

## Passo a passo

```bash
D=tools/dev-game
# 0. Backup dos saves numa pasta NOVA (fora do repositório)
python $D/saves.py backup "$TEMP/arcantia-saves-$(date +%Y%m%d-%H%M%S)"

# 1. Build rápido (release sem LTO, incremental) da DLL com o console de desenvolvimento + launcher
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 \
CARGO_PROFILE_RELEASE_INCREMENTAL=true \
cargo build --release -p arcantia-mod -p arcantia-launcher -p arcantia-server --features arcantia-mod/dev-console

# 2. Servidor de teste (mostra PID e fingerprint)
powershell -NoProfile -ExecutionPolicy Bypass -File $D/test-server.ps1 start -Fresh

# 3. Entrar (conta nova a cada servidor em memória)
bash $D/play.sh --user Testador --confirm-creator

# 4. Investigar
python $D/hl.py "near 1500" "call Biped_Player K2_GetActorLocation"
python $D/key.py k:Enter t:"teste do chat" k:Enter
powershell -NoProfile -ExecutionPolicy Bypass -File $D/shot.ps1 -ProcId $(python $D/hl.py pid) -Out "$TEMP/hl-1.png"
cargo run -p arcantia-bot -- --address 127.0.0.1:17777 --fingerprint <hex> --count 3 --center x,y,z
```

A DLL com `dev-console` é **só para desenvolvimento**: o `build.bat` nunca liga essa feature.

## Console de desenvolvimento

Comandos (fonte: `crates/arcantia-mod/src/ue/console.rs`). `<alvo>` = endereço hex, `ClasseCurta` (primeira
instância viva) ou `cdo:ClasseCurta`.

| Comando | O que faz |
|---|---|
| `find <texto> [texto...]` | objetos do GObjects cujo nome completo contém todos os textos (até 80) |
| `names <texto> [texto...]` | nomes do FNamePool (inclui caminhos de assets não carregados) |
| `inst <ClasseCurta>` | instâncias vivas da classe e subclasses |
| `props <alvo> [filtro]` | propriedades com valor |
| `funcs <alvo> [filtro]` | funções com parâmetros |
| `call <alvo> <Função> [p=v ...]` | chama na game thread e mostra os parâmetros de volta |
| `trace on` / `trace off` / `trace dump [filtro]` | funções que passaram pelo ProcessEvent |
| `near <raio cm> [texto]` | atores perto do jogador: classe, distância, oculto, colisão |
| `mem <hex> [bytes]` | memória crua conferida, com os FNames possíveis |
| `dump <pasta>` | headers do SDK do jogo em execução (pasta nova; veja `docs/sdk.md`) |
| `map spawn <classe> [escala]` · `map list` · `map clear` | ator 3 m à frente do jogador; atores do mapa criados pelo mod; destrói os criados pelo console |
| `export <raio cm>` | o que a exportação do mapa enviaria ao servidor |
| `classes <regex>` | classes carregadas cujo nome casa com a expressão |
| `wait <s>` | pausa dentro do lote |

Saída: `%LOCALAPPDATA%\arcantia\data\dev\out.txt` (cada lote termina em `--fim--`). Log do mod:
`%LOCALAPPDATA%\arcantia\data\logs\mod.log`.

## Limpeza (sempre)

```bash
python tools/dev-game/hl.py pid                       # PID do jogo, se ainda aberto
python tools/dev-game/hl.py kill <pid>                # só se o teste abriu o jogo
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 stop
python tools/dev-game/saves.py restore "<backup>"           # simulação: mostra o que mudou
python tools/dev-game/saves.py restore "<backup>" --apply   # restaura; arquivos novos vão para o backup
python tools/dev-game/saves.py check "<backup>"             # "idêntico ao backup"
```

O launcher em modo CLI termina sozinho (`--timeout`) ou quando o jogo fecha. A pasta de teste
(`%TEMP%\arcantia-teste`, ou `%TEMP%\arcantia-teste-<porta>`) pode ficar; `test-server.ps1 start -Fresh` a recria.
