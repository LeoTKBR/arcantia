# Desenvolvimento

## Pré-requisitos

- Windows 10/11 x64 (para o mod, o launcher e os pacotes); Rust stable (o `rust-toolchain.toml` cuida da
  versão), toolchain **MSVC**
- Visual Studio Build Tools com "Desenvolvimento para desktop com C++" (o `minhook` e o `aws-lc-rs`
  compilam C; o `winresource` embute os ícones)
- Hogwarts Legacy (só para testes no jogo, da fase 1 em diante)
- O servidor (`hlmp-server`, sem interface) compila e roda também em Linux x86_64 (veja
  [Servidor para Linux](#servidor-para-linux-buildsh))

## Rodando tudo localmente

```bash
# 1. Servidor: painel gráfico OU console (ambos criam data/ ao lado do server.toml)
cargo run -p hlmp-host -- --config config/server.example.toml
cargo run -p hlmp-server -- --config config/server.example.toml

# 2. Jogadores falsos para ter companhia
cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3

# 3. Cliente
cargo build-client                       # target/release/hlmp_mod.dll + hlmp-launcher.exe
target/release/hlmp-launcher.exe         # a DLL precisa estar na mesma pasta (já está)
```

O MySQL gerenciado precisa de `mysql/bin/mysqld.exe` (`mysql/bin/mysqld` no Linux). Em desenvolvimento, o
servidor também procura em `.cache/mysql/runtime` (Windows; criado por `build.bat --mysql-only`) ou
`.cache/mysql-linux/runtime` (Linux; `sh ./build.sh --mysql-only`). Sem MySQL, use
`[database] mode = "external"` com a URL de um MySQL seu.

No launcher: adicione o servidor (`127.0.0.1`), crie a conta e o personagem e clique em **Jogar**.

Para ver os bots perto do seu personagem, passe a posição dele: `--center x,y,z` (veja no `mod.log`).

## Build de distribuição (`build.bat`)

Compila tudo em release e monta os pacotes **separados** em `builds\`:

| Saída | Conteúdo |
|---|---|
| `builds\launcher\` | `hlmp-launcher.exe` + `hlmp_mod.dll` + `LEIA-ME.txt` + licenças e termos (jogadores) |
| `builds\server\` | `hlmp-host.exe` (painel), `hlmp-server.exe` (console), `server.toml`, `content\`, `mapa\`, `mysql\`, `iniciar-servidor-console.bat`, `liberar-firewall.bat`, `LEIA-ME.txt`, licenças e termos, `modelos\` (inclusive `modelos\mods`) |
| `builds\tools\` | `hlmp-bot.exe`, `sdk-gen.exe` |
| `builds\symbols\` | `.pdb` para analisar travamentos |
| `builds\hlmp-launcher-<versão>-windows.zip` | pacote limpo do launcher |
| `builds\hlmp-server-<versão>-windows.zip` | pacote limpo do servidor (sem `data\`) |

- **Os dados do dono são preservados:** se `builds\server` já tiver `data\`, `server.toml`, `content\` ou
  `mapa\`, eles não são sobrescritos; `mods\` nunca é criada nem alterada pelo build (os exemplos de mod vão só
  para `modelos\mods`). Os modelos da versão nova vão para `builds\server\modelos\`.
- **Licenças e termos:** `LICENSE-MIT`, `LICENSE-APACHE`, `TERMOS-DE-USO.md` e `AVISO-LEGAL.md` (da raiz do
  repositório) vão para a raiz de `builds\launcher`, `builds\server` e dos dois zips. São arquivos do projeto,
  não do dono: são substituídos a cada build.
- **MySQL:** baixado uma vez para `.cache\mysql` (cerca de 270 MB), **conferido por SHA-256** (valor fixo no
  script, tirado de um arquivo cujo MD5 confere com o publicado pela Oracle), extraído numa pasta temporária
  (uma extração interrompida não é reaproveitada) e reduzido para cerca de 100 MB em `.cache\mysql\runtime`.
- Opções: `--check` (fmt, sdk-check, clippy e testes antes), `--no-zip`, `--no-mysql`, `--mysql-only` (só
  prepara o MySQL; não precisa do Rust), `--no-build` (empacota o que já está em `target\release`),
  `--mysql-cache <pasta>` e `--out <pasta>` (padrão `builds`).
- Variáveis: `HLMP_MYSQL_ZIP` (zip já baixado), `HLMP_MYSQL_CACHE` (cache), `HLMP_MYSQL_MIRROR` (espelho:
  baixa `<espelho>/mysql-8.4.11-winx64.zip`), `HLMP_MIN_FREE_MB` (espaço livre exigido; padrão 1800 MB
  antes de baixar e 1400 MB antes de extrair).
- Textos e scripts do pacote ficam em `packaging/` (`@VERSION@` é trocado pela versão). Os `.bat` e os
  textos de `packaging/server`/`packaging/launcher` têm **CRLF** (com LF o `cmd` quebra); os de
  `packaging/server-linux` e o `build.sh` têm **LF**. O `.gitattributes` garante isso.
- `builds/` e `.cache/` são ignorados pelo git.

### Atualizar a versão do MySQL

1. Troque `MYSQL_VERSION` no `build.bat` (e no `build.sh`).
2. Baixe o arquivo novo em uma pasta vazia, confira o **MD5** com o publicado em
   <https://downloads.mysql.com/archives/community/> (ou na página de downloads atual) e calcule o SHA-256
   (`Get-FileHash -Algorithm SHA256` / `sha256sum`).
3. Ponha o SHA-256 em `MYSQL_SHA256` e registre o MD5 conferido no comentário ao lado.
4. Rode o procedimento de máquina limpa abaixo.

### Validar em "máquina limpa" (issue #33)

Sem apagar o cache real nem tocar em `builds\`:

```powershell
$t = "$env:TEMP\hlmp-limpo"                       # pasta nova e vazia
# 1. Download + SHA-256 + extração + enxugamento, sem Rust e sem o cache do projeto
& .\build.bat --mysql-only --mysql-cache "$t\mysql"
# o resultado deve ser idêntico ao cache conhecido:
#   git bash: diff -rq "$t/mysql/runtime" .cache/mysql/runtime
# 2. Sem internet (espelho inalcançável): deve falhar com a mensagem de conexão/proxy
$env:HLMP_MYSQL_MIRROR = "https://127.0.0.1:9"; & .\build.bat --mysql-only --mysql-cache "$t\off"; Remove-Item Env:HLMP_MYSQL_MIRROR
# 3. Disco cheio (simulado): deve falhar antes de baixar, informando MB livres e necessários
$env:HLMP_MIN_FREE_MB = "99999999"; & .\build.bat --mysql-only --mysql-cache "$t\cheio"; Remove-Item Env:HLMP_MIN_FREE_MB
# 4. Arquivo errado: deve recusar pelo SHA-256 (e apagar o arquivo se foi o script que baixou)
# 5. Sem Rust: deve dizer para instalar pelo rustup e sugerir --mysql-only
$p = $env:PATH; $env:PATH = ($p -split ';' | ? { $_ -notmatch '\\.cargo\\bin' }) -join ';'; & .\build.bat --no-mysql; $env:PATH = $p
# 6. Atualizar um servidor em uso: empacota os binários existentes numa saída de teste que já tem
#    data\, server.toml e content\ "do dono" e confere que nada disso mudou
& .\build.bat --no-build --no-zip --out "$t\builds"
```

Em todos os casos de erro o código de saída é 1 (2 para opção inválida) e nada em `builds\` é apagado.
O `builds\server` nunca é espelhado com `/MIR`: `data\` (banco, chaves, certificado) fica intocado.

## Servidor para Linux (`build.sh`)

O servidor console (`hlmp-server`) roda em Linux x86_64. Painel, launcher e mod continuam só Windows.

```sh
sh ./build.sh                # release + builds/server-linux + builds/hlmp-server-<versão>-linux-x86_64.tar.gz
sh ./build.sh --check        # antes: fmt --check, clippy e testes dos crates do servidor
sh ./build.sh --no-mysql     # sem MySQL (o dono usa database.mode = "external")
sh ./build.sh --mysql-only   # só baixa/confere/enxuga o MySQL em .cache/mysql-linux
```

- Mesmas regras do `build.bat`: `server.toml`, `content/`, `mapa/` e `data/` de `builds/server-linux` são
  preservados e `mods/` nunca é criada nem alterada; modelos novos vão para `modelos/` (inclusive
  `modelos/mods`); as licenças e os termos vão para a raiz da pasta e do tarball; opções `--no-tar`, `--no-build`, `--mysql-cache`, `--out`;
  variáveis `HLMP_MYSQL_TARBALL`, `HLMP_MYSQL_CACHE`, `HLMP_MYSQL_MIRROR`, `HLMP_MIN_FREE_MB`.
- **MySQL:** tarball oficial *Linux - Generic (glibc 2.28) x86_64, Minimal Install* (`.tar.xz`, cerca de 80
  MB), conferido por SHA-256 e reduzido a `bin/{mysqld,mysql,mysqladmin,mysqldump}`, `lib/private`
  (OpenSSL, protobuf etc. carregados via RPATH), `share/` e a licença. O cache fica em
  `.cache/mysql-linux` (separado do Windows; o servidor de desenvolvimento procura em
  `.cache/mysql-linux/runtime` no Linux e em `.cache/mysql/runtime` no Windows).
- Requisitos para compilar: Rust (rustup), `cc`/`gcc` (o `aws-lc-sys` compila C), `curl` ou `wget`, `xz`.
  Na máquina do dono: `libaio` e `libnuma` para o MySQL gerenciado e **não rodar como root** (o `mysqld`
  se recusa). Detalhes em `packaging/server-linux/LEIA-ME.txt`; modelo systemd em
  `packaging/server-linux/hlmp-server.service`.
- **Compilação cruzada a partir do Windows não é suportada:** `cargo check -p hlmp-server --target
  x86_64-unknown-linux-gnu` para no `aws-lc-sys` (precisa de `x86_64-linux-gnu-gcc`). Use Linux, WSL ou
  um contêiner (ex.: `docker run --rm -v "${PWD}:/src" -w /src rust:1-bookworm sh ./build.sh`).
- No git do Windows o bit de execução não é gravado: rode com `sh ./build.sh` (ou marque com
  `git add --chmod=+x build.sh packaging/server-linux/iniciar-servidor.sh`).

## Publicar uma versão

O GitHub Actions está **desativado** neste projeto: a versão é montada e conferida na máquina de quem publica.

1. Atualize `version` no `Cargo.toml` da raiz.
2. `build.bat --check` (roda formatação, `sdk-check`, lint e todos os testes) e, para o pacote Linux, `sh ./build.sh
   --check` em Linux, WSL ou contêiner.
3. Abra o launcher e o painel gerados em `builds\` e entre no jogo pelo menos uma vez.
4. Publique os `.zip`/`.tar.gz` de `builds\` onde preferir. Servidor, launcher e mod da mesma versão andam juntos.

## Testes

Só locais e objetivos: rode os dos crates que você alterou e dos que dependem da mudança
(`cargo test -p <crate>`). A suíte inteira fica para mudanças amplas e versões.

| Tipo | Onde | Precisa do jogo? |
|---|---|---|
| Unitários | `#[cfg(test)]` em cada crate | não |
| Integração servidor | `crates/hlmp-server/tests/session.rs` (portal TCP + QUIC reais em localhost: contas, saves, PvP) | não |
| Banco real | os mesmos testes de `db::tests` com `HLMP_TEST_MYSQL_URL=mysql://...` | não |
| E2E mod sem jogo | `crates/hlmp-mod/tests/sync_e2e.rs` (servidor + mods com `GameBridge` falso) | não |
| Interface | `cargo run -p hlmp-host` / `hlmp-launcher` (manual) | não |
| No jogo | [passo a passo](mod-runtime.md#como-testar), com servidor de teste em memória ([tools/dev-game](../tools/dev-game/README.md)) | **sim** |

## Arquivos locais

| Caminho | Criado por |
|---|---|
| `<pasta do server.toml>/data/` | servidor: `tls/`, `mysql/` (banco + `credentials.toml`), chave mestra, `logs/` |
| `%APPDATA%\hlmp\config\launcher.toml` | launcher (servidores e fingerprints; sem senha nem token) |
| `%LOCALAPPDATA%\hlmp\data\session.json` | launcher → mod (token; apagado pelo mod ao conectar) |
| `%LOCALAPPDATA%\hlmp\data\mod-status.json` | mod → launcher |
| `%LOCALAPPDATA%\hlmp\data\mod.toml` | você (opcional) |
| `%LOCALAPPDATA%\hlmp\data\logs\mod.log` | mod |

## Artes (Pixellab)

As artes da interface (ícones, banners) foram geradas no Pixellab e ficam versionadas em `assets/ui/`
(embutidas nos executáveis pelo `hlmp-ui`) e `assets/icons/*.ico` (ícone dos `.exe`). Para gerar de novo:
`node tools/assets/pixellab-generate.mjs [nome...] [--force]`. As especificações estão em
`assets/pixellab/assets.json`; revise em `assets/generated/` antes de copiar. A chave é carregada pelo
wrapper, nunca lida diretamente (veja `.claude/skills/env-secrets/SKILL.md`).

## Trabalhando com agentes (Claude Code)

- As regras estão em `CLAUDE.md` (raiz), nos `CLAUDE.md` de `crates/hlmp-server`, `crates/hlmp-host`,
  `crates/hlmp-protocol` e `crates/hlmp-mod`, e em `sdk/CLAUDE.md`. Guia de fluxos e erros conhecidos:
  [ia.md](ia.md).
- Receitas por tarefa ficam em `.claude/skills/` e as travas automáticas em `.claude/hooks/` (com testes:
  `node .claude/hooks/test-hooks.mjs`).
- Testes no jogo real: scripts em `tools/dev-game/` (servidor de teste, saves, console de desenvolvimento).
- Vários agentes ao mesmo tempo: todos na raiz do repositório (nunca em worktree), cada um com a sua área, pasta de
  compilação (`CARGO_TARGET_DIR=E:/hlmp-targets/ag-<area>`) e porta de teste; só o coordenador faz commit. Regras e
  quadro em `.claude/coordenacao/`; receita do coordenador na skill `parallel-agents` ([ia.md](ia.md#6-agentes-em-paralelo)).
- Peça tarefas pelo roadmap (`docs/roadmap.md`). O trabalho vai direto na `main`, sem issues nem pull requests.
- Decisões de arquitetura novas viram um ADR em `docs/adr/` (copie o formato dos existentes).
