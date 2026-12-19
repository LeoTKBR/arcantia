---
name: release-build
description: Empacotamento oficial do ARCANTIA (build.bat no Windows, build.sh no Linux), pastas builds\, zips/tarball, LEIA-ME e scripts de packaging/. Use ao gerar uma versão para distribuir, ao adicionar um binário, arquivo ou pasta aos pacotes, ao mexer em packaging/ ou nos scripts de build, ou quando o dono perguntar o que o build mantém ou apaga.
---

# Build de release e pacotes

`build.bat` é **o** empacotamento oficial (Windows: launcher, mod, painel, servidor, ferramentas).
`build.sh` monta só o servidor de console para Linux. Os dois documentam as opções no cabeçalho: leia o
cabeçalho antes de mudar ou rodar.

## Comandos

```bat
build.bat                      :: release de tudo + builds\ + zips
build.bat --check              :: antes: fmt --check, sdk-check, clippy e testes do workspace
build.bat --no-zip             :: sem os .zip
build.bat --no-mysql           :: sem MySQL (dono usa database.mode = "external" ou mysql_dir)
build.bat --no-build           :: empacota o que já está em builds\target\release (ou CARGO_TARGET_DIR\release)
build.bat --mysql-only --mysql-cache <pasta>   :: só baixa/confere/enxuga o MySQL
build.bat --out <pasta>        :: outra pasta de saída (teste de empacotamento sem tocar builds\)
```

```bash
sh ./build.sh [--check] [--no-tar] [--no-mysql] [--mysql-only] [--no-build] [--mysql-cache <p>] [--out <p>]
```

- Para testar uma mudança no script sem mexer nos dados de ninguém: `--out` apontando para uma pasta
  temporária (e `--no-build` se os binários já existem).
- `cargo build-client` (`.cargo/config.toml`) compila só `arcantia_mod.dll` + `arcantia-launcher.exe` em release;
  não monta pacote.

## O que sai

| Saída | Conteúdo | Para quem |
|---|---|---|
| `builds\launcher\` | `arcantia-launcher.exe`, `arcantia_mod.dll`, `LEIA-ME.txt` | jogadores |
| `builds\server\` | `arcantia-host.exe`, `arcantia-server.exe`, `server.toml`, `content\`, `mapa\`, `mysql\`, scripts `.bat`, `LEIA-ME.txt`, `modelos\` | dono do servidor |
| `builds\server\modelos\` | `server.toml`, `content\`, `mapa\`, `mods\` de exemplo, sempre atualizados | dono (para comparar) |
| `builds\tools\` | `arcantia-bot.exe`, `arcantia-sdk-gen.exe` | desenvolvimento |
| `builds\symbols\` | `.pdb` (análise de travamentos; não distribuir aos jogadores) | desenvolvimento |
| `builds\arcantia-launcher-<versão>-windows.zip`, `builds\arcantia-server-<versão>-windows.zip` | pacotes limpos, sem dados | distribuição |
| `builds/server-linux/`, `builds/arcantia-server-<versão>-linux-x86_64.tar.gz` | servidor Linux | dono (Linux) |

Os pacotes são montados limpos em `builds\.pacote` e só depois copiados para `builds\`.

## O que o build **nunca** pode sobrescrever ou apagar

No `builds\server\` (e em `builds/server-linux/`) do dono:

- `data\`: banco do MySQL gerenciado, chaves, certificado TLS, logs;
- `server.toml`;
- `content\`;
- `mods\` (os exemplos vão só para `modelos\mods`; a pasta `mods\` nunca é criada nem alterada);
- `mapa\` (mapa do servidor; o editor do painel grava `mapa\mundo.toml`). O `config/mapa` vai para o pacote limpo e
  para `modelos\mapa`; no `builds\server\` existente a pasta fica fora da cópia (`/XD` no `build.bat`, `case mapa)`
  no `build.sh`), igual a `content\`.

Regras do script:

- Nunca `robocopy /MIR` (nem `rsync --delete`) para `builds\server`: apagaria `data\`.
- Item novo do dono (pasta ou arquivo que ele edita) = preservado se já existir, igual a `server.toml` e
  `content\`, com o modelo novo em `modelos\`.
- O `build.bat` nunca baixa nada além do MySQL e confere o SHA-256 do arquivo.

## Adicionar algo aos pacotes

1. **Binário novo distribuído**: entra na seção "Pacotes" do `build.bat` (`call :copy "%RELEASE%\x.exe" ...`
   no pacote certo), no `.pdb` da lista de símbolos se for nosso, e no `LEIA-ME.txt` correspondente em
   `packaging/` (o que é, como usar). Servidor também no Linux? `build.sh` + `packaging/server-linux/`.
2. **Script novo do dono**: arquivo em `packaging/server/` (`.bat`, CRLF) ou `packaging/server-linux/`
   (`.sh`, LF; confira `.gitattributes`). Texto em pt-BR.
3. **Opção nova no `server.toml`**: vai no modelo `config/server.example.toml`, que o build copia sozinho;
   não edite o `server.toml` do dono pelo script.
4. Os `LEIA-ME.txt` passam por `:fill`, que troca `@VERSION@` pela versão do `Cargo.toml` e grava UTF-8 com BOM.

## Nunca nos pacotes

- A feature `dev-console` do mod (`crates/arcantia-mod/Cargo.toml`: "Nunca ligue em pacotes"). O build usa
  `cargo build --release --workspace` sem features extras: não mude isso.
- Arquivos do jogo, dumps (`sdk/dumps`), headers, nada de `keys/` nem `.env`, nem `data\` de teste.
- `CertVerification::InsecureAcceptAny` ou qualquer padrão de desenvolvimento.
- `tools/dev-game/` (scripts de teste no jogo, só para quem desenvolve).

## Validar

- Mudou o script: rode com `--out <pasta-temporária>` (e `--no-zip`/`--no-mysql` se não precisa deles),
  confira a árvore gerada e rode de novo sobre a mesma pasta com um `server.toml`, `content\`, `mods\`,
  `mapa\` e `data\` falsos dentro: eles têm de continuar idênticos.
- Release de verdade: `build.bat --check` (único lugar onde o workspace inteiro é testado; não há CI).
- Abra o `LEIA-ME.txt` gerado e confira a versão.
- Os pacotes não validam o jogo: o mod ainda precisa do teste no jogo real (skill `game-testing`).

## Checklist de pronto

- [ ] Binário/arquivo novo no pacote certo e no `LEIA-ME.txt`.
- [ ] Nada do dono sobrescrito (`data\`, `server.toml`, `content\`, `mods\`, `mapa\`), testado com `--out`.
- [ ] CRLF nos `.bat`, LF nos `.sh`.
- [ ] `dev-console` fora; nada de segredo, dump ou arquivo do jogo.
- [ ] `docs/development.md` e `CLAUDE.md` atualizados se a forma de usar o build mudou.
