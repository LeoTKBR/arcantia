# ADR 0003 — Injeção pelo launcher e ticket em arquivo

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

O código do mod precisa rodar dentro do processo do jogo e saber a qual servidor conectar.

## Opções consideradas

1. **DLL proxy** (ex.: `dxgi.dll`/`dwmapi.dll` na pasta do jogo): carrega sempre, mas altera a instalação e
   conflita com outros mods (UE4SS usa a mesma técnica).
2. **Mod C++ do UE4SS** chamando Rust: reaproveita a infraestrutura do UE4SS, mas cria dependência externa e
   FFI C++↔Rust.
3. **Launcher injeta via `CreateRemoteThread(LoadLibraryW)`**: não altera arquivos do jogo; o mod só carrega
   quando o jogador quer jogar online.

## Decisão

Opção 3. O launcher grava um `LaunchTicket` JSON em `%LOCALAPPDATA%\arcantia\data\session.json` (servidor, fingerprint,
apelido, aparência, senha, validade de 10 min), inicia o jogo, espera `Phoenix\Binaries\Win64\HogwartsLegacy.exe`
e injeta `arcantia_mod.dll`. O mod lê e **apaga** o ticket. Usamos arquivo e não variável de ambiente porque a Steam
pode relançar o executável.

## Consequências

- Jogo instalado continua intacto; desinstalar = apagar o launcher.
- Botão "Conectar jogo já aberto" permite injetar em um jogo em execução (útil em desenvolvimento).
- A injeção pode ser bloqueada por antivírus; documentar se ocorrer. Se isso virar problema, reavaliar a opção 1.
