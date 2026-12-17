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
| `builds\launcher\` | `hlmp-launcher.exe` + `hlmp_mod.dll` + `LEIA-ME.txt` (jogadores) |
| `builds\server\` | `hlmp-host.exe` (painel), `hlmp-server.exe` (console), `server.toml`, `content\`, `mysql\`, `iniciar-servidor-console.bat`, `liberar-firewall.bat`, `LEIA-ME.txt`, `modelos\` |
| `builds\tools\` | `hlmp-bot.exe`, `sdk-gen.exe` |
| `builds\symbols\` | `.pdb` para analisar travamentos |
| `builds\hlmp-launcher-<versão>-windows.zip` | pacote limpo do launcher |
| `builds\hlmp-server-<versão>-windows.zip` | pacote limpo do servidor (sem `data\`) |

- **Os dados do dono são preservados:** se `builds\server` já tiver `data\`, `server.toml` ou `content\`,
  eles não são sobrescritos. Os modelos da versão nova vão para `builds\server\modelos\`.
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

- Mesmas regras do `build.bat`: `server.toml`, `content/` e `data/` de `builds/server-linux` são
  preservados; modelos novos vão para `modelos/`; opções `--no-tar`, `--no-build`, `--mysql-cache`, `--out`;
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
  um contêiner (ex.: `docker run --rm -v "${PWD}:/src" -w /src rust:1-bookworm sh ./build.sh`). O CI
  (`.github/workflows/ci.yml`, job *Linux*) roda clippy, testes, release e o `build.sh --no-mysql`.
- No git do Windows o bit de execução não é gravado: rode com `sh ./build.sh` (ou marque com
  `git add --chmod=+x build.sh packaging/server-linux/iniciar-servidor.sh`).

## Releases (GitHub Actions)

`.github/workflows/release.yml`:

- **Tag `v*`** (ex.: `git tag v0.2.0 && git push origin v0.2.0`): roda `build.bat --check` num runner
  Windows e `build.sh --check` num runner Ubuntu 22.04, e cria uma release **em rascunho** com
  `hlmp-launcher-<versão>-windows.zip`, `hlmp-server-<versão>-windows.zip`,
  `hlmp-server-<versão>-linux-x86_64.tar.gz` e `SHA256SUMS.txt`, com notas (downloads + lista de PRs
  gerada pelo GitHub). O dono revisa e publica.
- A tag precisa bater com a versão do `Cargo.toml` (`v0.2.0` ⇔ `version = "0.2.0"`), senão o job falha.
- **Execução manual** (*Actions → Release → Run workflow*): sem `tag`, só gera os pacotes como artefatos;
  com `tag`, cria o rascunho apontando para o commit escolhido.
- Usa apenas `GITHUB_TOKEN`; `contents: write` só no job de publicação; ações fixadas por SHA; o MySQL
  enxuto fica no cache do Actions (chave = hash do `build.bat`/`build.sh`).

## Testes

| Tipo | Onde | Precisa do jogo? |
|---|---|---|
| Unitários | `#[cfg(test)]` em cada crate | não |
| Integração servidor | `crates/hlmp-server/tests/session.rs` (portal TCP + QUIC reais em localhost: contas, saves, PvP) | não |
| Banco real | os mesmos testes de `db::tests` com `HLMP_TEST_MYSQL_URL=mysql://...` | não |
| E2E mod sem jogo | `crates/hlmp-mod/tests/sync_e2e.rs` (servidor + mods com `GameBridge` falso) | não |
| Interface | `cargo run -p hlmp-host` / `hlmp-launcher` (manual) | não |
| No jogo | manual, via `mod.log` e status no launcher | **sim** |

## Arquivos locais

| Caminho | Criado por |
|---|---|
| `<pasta do server.toml>/data/` | servidor: `tls/`, `mysql/` (banco + `credentials.toml`), chave mestra, `logs/` |
| `%APPDATA%\hlmp\config\launcher.toml` | launcher (servidores e fingerprints; sem senha nem token) |
| `%LOCALAPPDATA%\hlmp\session.json` | launcher → mod (token; apagado pelo mod ao conectar) |
| `%LOCALAPPDATA%\hlmp\mod-status.json` | mod → launcher |
| `%LOCALAPPDATA%\hlmp\mod.toml` | você (opcional) |
| `%LOCALAPPDATA%\hlmp\logs\mod.log` | mod |

## Artes (Pixellab)

As artes da interface (ícones, banners) foram geradas no Pixellab e ficam versionadas em `assets/ui/`
(embutidas nos executáveis pelo `hlmp-ui`) e `assets/icons/*.ico` (ícone dos `.exe`). Para gerar de novo:
`node tools/assets/pixellab-generate.mjs [nome...] [--force]`. As especificações estão em
`assets/pixellab/assets.json`; revise em `assets/generated/` antes de copiar. A chave é carregada pelo
wrapper, nunca lida diretamente (veja `.claude/skills/env-secrets/SKILL.md`).

## Trabalhando com agentes (Claude Code)

- As regras estão em `CLAUDE.md` (raiz), `crates/hlmp-mod/CLAUDE.md` e `sdk/CLAUDE.md`.
- Peça tarefas pelo roadmap (`docs/roadmap.md`) e pelas issues/milestones do GitHub, um item por vez.
- Decisões de arquitetura novas viram um ADR em `docs/adr/` (copie o formato dos existentes).
