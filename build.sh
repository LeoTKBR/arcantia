#!/bin/sh
# ===========================================================================
#  ARCANTIA - build do SERVIDOR para Linux (x86_64): só o arcantia-server (console).
#  Sem painel (arcantia-host), sem launcher e sem mod: esses são só para Windows.
#
#  Uso:
#    ./build.sh                  compila em release e monta builds/server-linux
#    ./build.sh --check          antes, roda fmt --check, clippy e testes do servidor
#    ./build.sh --no-tar         não gera o .tar.gz
#    ./build.sh --no-mysql       não baixa nem empacota o MySQL (o dono usará
#                                database.mode = "external" ou database.mysql_dir)
#    ./build.sh --mysql-only     só prepara o MySQL no cache (não precisa do Rust)
#    ./build.sh --no-build       não compila: usa o binário já existente em
#                                builds/target/release (ou $CARGO_TARGET_DIR/release)
#    ./build.sh --mysql-cache <pasta>   cache do MySQL (padrão: builds/cache/mysql-linux)
#    ./build.sh --out <pasta>           pasta de saída (padrão: builds)
#
#  Saída:
#    builds/server-linux/   arcantia-server + server.toml + content/ + mapa/ + mysql/ + scripts
#                           + LICENSE-MIT, LICENSE-APACHE, TERMOS-DE-USO.md, AVISO-LEGAL.md
#                           -> data/, mods/, server.toml, content/ e mapa/ já existentes são PRESERVADOS
#    builds/arcantia-server-<versão>-linux-x86_64.tar.gz   pacote limpo, sem dados
#
#  MySQL Community Server 8.4 (tarball oficial "Linux - Generic, glibc 2.28, minimal"):
#  baixado uma vez para builds/cache/mysql-linux (fora do git), conferido por SHA-256 e
#  reduzido ao necessário. Variáveis opcionais:
#    ARCANTIA_MYSQL_TARBALL=/caminho/mysql-8.4.11-linux-glibc2.28-x86_64-minimal.tar.xz
#    ARCANTIA_MYSQL_CACHE=/pasta          outro cache
#    ARCANTIA_MYSQL_MIRROR=https://...    baixa <espelho>/<arquivo> (o SHA-256 é conferido)
#    ARCANTIA_MIN_FREE_MB=N               espaço livre exigido (padrão 900)
#
#  Este arquivo precisa de finais de linha LF (ver .gitattributes).
# ===========================================================================
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)

RUN_CHECKS=0
MAKE_TAR=0
WITH_MYSQL=1
MYSQL_ONLY=0
DO_BUILD=1
OUT="$ROOT/builds"
MYSQL_CACHE="${ARCANTIA_MYSQL_CACHE:-$ROOT/builds/cache/mysql-linux}"

MYSQL_VERSION=8.4.11
MYSQL_NAME="mysql-$MYSQL_VERSION-linux-glibc2.28-x86_64-minimal"
# SHA-256 de mysql-8.4.11-linux-glibc2.28-x86_64-minimal.tar.xz, calculado de um arquivo cujo
# MD5 confere com o publicado pela Oracle (3358302178e35d893f14fc49be542847,
# downloads.mysql.com/archives). Ao trocar MYSQL_VERSION, atualize do mesmo jeito.
MYSQL_SHA256=383f54e124d5f325d67f0c6912a8f96814eedc761a17ea30112e52fa4cc6b143

info() { printf '%s\n' "$*"; }
err() { printf '[ERRO] %s\n' "$*" >&2; }
warn() { printf '[AVISO] %s\n' "$*" >&2; }

usage() {
    cat <<'EOF'
Uso: ./build.sh [--check] [--tar] [--no-tar] [--no-mysql] [--mysql-only] [--no-build]
                [--mysql-cache <pasta>] [--out <pasta>]
  --check        roda fmt --check, clippy e testes do servidor antes de compilar
  --tar          gera o .tar.gz para distribuicao (opcional)
  --no-tar       não gera o .tar.gz
  --no-mysql     não baixa nem empacota o MySQL
  --mysql-only   só baixa/confere/extrai/enxuga o MySQL no cache (sem Rust)
  --no-build     não compila; empacota o binário já existente em builds/target/release
  --mysql-cache  pasta do cache do MySQL (padrão builds/cache/mysql-linux; ou ARCANTIA_MYSQL_CACHE)
  --out          pasta de saída (padrão builds)
Saída em builds/server-linux e builds/arcantia-server-<versão>-linux-x86_64.tar.gz
EOF
}

fail() {
    [ -n "${STAGE:-}" ] && rm -rf "$STAGE"
    printf '\n============================================================\n' >&2
    printf '  BUILD FALHOU - veja as mensagens acima\n' >&2
    printf '============================================================\n' >&2
    exit 1
}

# Caminho absoluto sem exigir que a pasta exista (realpath -m não existe em todo lugar).
absolute() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *) printf '%s/%s\n' "$(pwd)" "$1" ;;
    esac
}

while [ $# -gt 0 ]; do
    case "$1" in
        --check) RUN_CHECKS=1 ;;
        --tar) MAKE_TAR=1 ;;
        --no-tar) MAKE_TAR=0 ;;
        --no-mysql) WITH_MYSQL=0 ;;
        --mysql-only) MYSQL_ONLY=1 ;;
        --no-build) DO_BUILD=0 ;;
        --mysql-cache)
            if [ $# -lt 2 ] || [ -z "$2" ]; then
                err "--mysql-cache precisa de uma pasta."; usage; exit 2
            fi
            MYSQL_CACHE=$(absolute "$2"); shift ;;
        --out)
            if [ $# -lt 2 ] || [ -z "$2" ]; then
                err "--out precisa de uma pasta."; usage; exit 2
            fi
            OUT=$(absolute "$2"); shift ;;
        -h|--help) usage; exit 0 ;;
        *) err "Opção desconhecida: $1"; usage; exit 2 ;;
    esac
    shift
done
if [ "$MYSQL_ONLY" = 1 ] && [ "$WITH_MYSQL" = 0 ]; then
    err "--mysql-only e --no-mysql não combinam."; usage; exit 2
fi
MYSQL_CACHE=$(absolute "$MYSQL_CACHE")
cd "$ROOT"

MYSQL_RUNTIME="$MYSQL_CACHE/runtime"
PKG_DIR="$OUT/server-linux"
STAGE=""

# --- Utilitários ------------------------------------------------------------
have() { command -v "$1" >/dev/null 2>&1; }

sha256_of() {
    if have sha256sum; then
        sha256sum "$1" | cut -d' ' -f1
    elif have shasum; then
        shasum -a 256 "$1" | cut -d' ' -f1
    else
        return 1
    fi
}

# check_free <pasta> <MB>
check_free() {
    need=${ARCANTIA_MIN_FREE_MB:-$2}
    probe=$1
    while [ ! -d "$probe" ]; do probe=$(dirname -- "$probe"); done
    free=$(df -Pm "$probe" 2>/dev/null | awk 'NR==2 {print $4}')
    case "$free" in
        ''|*[!0-9]*) warn "Não foi possível medir o espaço livre em $1; seguindo assim mesmo."; return 0 ;;
    esac
    if [ "$free" -lt "$need" ]; then
        err "Espaço insuficiente no disco de $1: $free MB livres, são necessários $need MB."
        err "       Libere espaço ou use outra pasta: ./build.sh --mysql-cache /outra/pasta"
        return 1
    fi
}

# download <url> <arquivo>  - baixa para <arquivo>.part e renomeia no fim
download() {
    rm -f "$2.part"
    if have curl; then
        curl -fL --retry 3 --connect-timeout 20 --progress-bar -o "$2.part" "$1" && mv -f "$2.part" "$2" && return 0
    elif have wget; then
        wget -q --show-progress -T 60 -O "$2.part" "$1" && mv -f "$2.part" "$2" && return 0
    else
        err "Nem curl nem wget encontrados. Instale um deles (ex.: sudo apt install curl)."
    fi
    rm -f "$2.part"
    return 1
}

# fill <modelo> <destino>  - copia trocando @VERSION@ pela versão
fill() {
    [ -f "$1" ] || { err "Modelo não encontrado: $1"; return 1; }
    sed "s/@VERSION@/$VERSION/g" "$1" >"$2"
}

# --- MySQL ------------------------------------------------------------------
ensure_mysql() {
    if [ -x "$MYSQL_RUNTIME/bin/mysqld" ] && [ -f "$MYSQL_RUNTIME/arcantia-mysql-version.txt" ] &&
        [ "$(cat "$MYSQL_RUNTIME/arcantia-mysql-version.txt")" = "$MYSQL_VERSION" ]; then
        info "   Em cache: $MYSQL_RUNTIME"
        return 0
    fi
    have tar || { err "tar não encontrado."; return 1; }
    have xz || { err "xz não encontrado (o tarball do MySQL é .tar.xz). Instale: sudo apt install xz-utils"; return 1; }
    mkdir -p "$MYSQL_CACHE" || { err "Não foi possível criar $MYSQL_CACHE."; return 1; }
    src="$MYSQL_CACHE/$MYSQL_NAME"
    # Só existe se uma extração anterior terminou (extraímos numa pasta temporária).
    if [ ! -x "$src/bin/mysqld" ]; then
        tarball="$MYSQL_CACHE/$MYSQL_NAME.tar.xz"
        ours=1
        if [ -n "${ARCANTIA_MYSQL_TARBALL:-}" ]; then
            tarball=$ARCANTIA_MYSQL_TARBALL
            ours=0
            [ -f "$tarball" ] || { err "ARCANTIA_MYSQL_TARBALL aponta para um arquivo que não existe: $tarball"; return 1; }
        fi
        if [ ! -f "$tarball" ]; then
            check_free "$MYSQL_CACHE" 900 || return 1
            info "   Baixando $MYSQL_NAME.tar.xz (cerca de 80 MB, só na primeira vez)..."
            if [ -n "${ARCANTIA_MYSQL_MIRROR:-}" ]; then
                download "$ARCANTIA_MYSQL_MIRROR/$MYSQL_NAME.tar.xz" "$tarball" || tarball=""
            else
                download "https://cdn.mysql.com/Downloads/MySQL-8.4/$MYSQL_NAME.tar.xz" "$tarball" ||
                    download "https://cdn.mysql.com/archives/mysql-8.4/$MYSQL_NAME.tar.xz" "$tarball" ||
                    tarball=""
            fi
            if [ -z "$tarball" ]; then
                err "Não foi possível baixar o MySQL $MYSQL_VERSION."
                err "       Verifique a conexão com a internet, o proxy e o espaço livre em disco."
                err "       Ou baixe \"Linux - Generic, glibc 2.28, x86_64, Compressed TAR Archive, Minimal Install\""
                err "       $MYSQL_VERSION em https://downloads.mysql.com/archives/community/ e rode:"
                err "         ARCANTIA_MYSQL_TARBALL=/caminho/$MYSQL_NAME.tar.xz ./build.sh"
                err "       Ou gere sem MySQL: ./build.sh --no-mysql"
                return 1
            fi
        fi
        info "   Conferindo SHA-256 de $tarball..."
        got=$(sha256_of "$tarball") || { err "sha256sum/shasum não encontrados."; return 1; }
        if [ "$got" != "$MYSQL_SHA256" ]; then
            err "O arquivo do MySQL não confere (corrompido, incompleto ou de outra versão)."
            err "       esperado: $MYSQL_SHA256"
            err "       obtido:   $got"
            if [ "$ours" = 1 ]; then
                rm -f "$tarball"
                err "       O arquivo baixado foi apagado. Rode de novo para baixar outra vez."
            else
                err "       Confira ARCANTIA_MYSQL_TARBALL: precisa ser $MYSQL_NAME.tar.xz oficial."
            fi
            return 1
        fi
        check_free "$MYSQL_CACHE" 600 || return 1
        info "   Extraindo..."
        tmp="$MYSQL_CACHE/.extraindo"
        rm -rf "$tmp"
        mkdir -p "$tmp"
        if ! tar -xJf "$tarball" -C "$tmp" || [ ! -x "$tmp/$MYSQL_NAME/bin/mysqld" ]; then
            rm -rf "$tmp"
            err "Falha ao extrair $tarball (disco cheio?). Esperado: $MYSQL_NAME/bin/mysqld."
            return 1
        fi
        rm -rf "$src"
        mv "$tmp/$MYSQL_NAME" "$src"
        rm -rf "$tmp"
    fi

    info "   Reduzindo ao necessário (servidor, cliente, bibliotecas, mensagens, licença)..."
    rm -rf "$MYSQL_RUNTIME"
    if ! {
        mkdir -p "$MYSQL_RUNTIME/bin" "$MYSQL_RUNTIME/lib" &&
            for f in mysqld mysql mysqladmin mysqldump; do
                cp -p "$src/bin/$f" "$MYSQL_RUNTIME/bin/" || exit 1
            done &&
            # lib/private: OpenSSL, protobuf, abseil etc. que o mysqld carrega via RPATH.
            cp -RP "$src/lib/private" "$MYSQL_RUNTIME/lib/" &&
            cp -RP "$src/share" "$MYSQL_RUNTIME/" &&
            cp -p "$src/LICENSE" "$MYSQL_RUNTIME/" &&
            { cp -p "$src/README" "$MYSQL_RUNTIME/" 2>/dev/null || true; }
    }; then
        rm -rf "$MYSQL_RUNTIME"
        err "Falha ao montar $MYSQL_RUNTIME (disco cheio?)."
        return 1
    fi
    # A marca de versão vai por último: sem ela, a próxima execução refaz tudo.
    printf '%s\n' "$MYSQL_VERSION" >"$MYSQL_RUNTIME/arcantia-mysql-version.txt"
    rm -rf "$src"
    rm -f "$MYSQL_CACHE/$MYSQL_NAME.tar.xz"
    info "   Pronto: $MYSQL_RUNTIME"
}

if [ "$MYSQL_ONLY" = 1 ]; then
    info ""
    info ">> MySQL $MYSQL_VERSION (--mysql-only), cache: $MYSQL_CACHE"
    ensure_mysql || fail
    info ""
    info "MySQL pronto em $MYSQL_RUNTIME"
    exit 0
fi

# --- Pré-requisitos -----------------------------------------------------------
if ! have cargo; then
    err "cargo não encontrado. Instale o Rust (https://rustup.rs):"
    err "       curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    err "       e abra um novo terminal. Para só preparar o MySQL: ./build.sh --mysql-only"
    fail
fi
if ! rustc -vV >/dev/null 2>&1; then
    err "cargo existe, mas o rustc não roda. Rode \"rustup default stable\" e tente de novo."
    fail
fi
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) ;;
    *) warn "Este script gera o pacote linux-x86_64; a máquina atual é $(uname -s)-$(uname -m)." ;;
esac
if ! have cc && ! have gcc && ! have clang; then
    warn "Nenhum compilador C encontrado (cc/gcc/clang). O aws-lc-rs precisa de um: sudo apt install build-essential cmake"
fi

# pkgid: "path+file:///.../arcantia-server#0.1.0" ou "...#arcantia-server@0.1.0"
VERSION=$(cargo pkgid -p arcantia-server 2>/dev/null | sed -e 's/.*#//' -e 's/.*@//') || VERSION=""
[ -n "$VERSION" ] || VERSION=dev
RELEASE="${CARGO_TARGET_DIR:-$ROOT/builds/target}/release"
TARBALL="$OUT/arcantia-server-$VERSION-linux-x86_64.tar.gz"

info ""
info "============================================================"
info "  ARCANTIA $VERSION - servidor Linux"
info "============================================================"
cargo --version

if [ "$RUN_CHECKS" = 1 ]; then
    info ""
    info ">> [1/3] Formatação: cargo fmt --check"
    cargo fmt --all --check || fail
    info ""
    info ">> [2/3] Clippy -D warnings (servidor)"
    cargo clippy -p arcantia-protocol -p arcantia-net -p arcantia-server --all-targets -- -D warnings || fail
    info ""
    info ">> [3/3] Testes do servidor"
    cargo test -p arcantia-protocol -p arcantia-net -p arcantia-server || fail
fi

if [ "$DO_BUILD" = 1 ]; then
    info ""
    info ">> Compilando arcantia-server em release"
    cargo build --release -p arcantia-server || fail
else
    info ""
    info ">> --no-build: usando o binário de $RELEASE"
fi
[ -x "$RELEASE/arcantia-server" ] || { err "Binário não encontrado: $RELEASE/arcantia-server"; fail; }

if [ "$WITH_MYSQL" = 1 ]; then
    info ""
    info ">> MySQL $MYSQL_VERSION para o servidor"
    ensure_mysql || fail
fi

# --- Pacote limpo (montado em <saída>/.pacote-linux) --------------------------
info ""
info ">> Montando o pacote"
mkdir -p "$OUT"
STAGE="$OUT/.pacote-linux"
rm -rf "$STAGE"
S="$STAGE/server"
mkdir -p "$S/modelos" || fail
PKG="$ROOT/packaging/server-linux"
cp -p "$RELEASE/arcantia-server" "$S/" || fail
cp "$PKG/iniciar-servidor.sh" "$PKG/arcantia-server.service" "$S/" || fail
fill "$PKG/LEIA-ME.txt" "$S/LEIA-ME.txt" || fail
# Licenças, termos de uso e aviso legal do projeto (não são do dono: sempre os desta versão).
for f in AVISO-LEGAL.md TERMOS-DE-USO.md LICENSE-MIT LICENSE-APACHE; do
    cp "$ROOT/$f" "$S/" || fail
done
cp "$ROOT/config/server.example.toml" "$S/server.toml" || fail
cp "$ROOT/config/server.example.toml" "$S/modelos/server.toml" || fail
cp -R "$ROOT/config/content" "$S/content" || fail
cp -R "$ROOT/config/content" "$S/modelos/content" || fail
cp -R "$ROOT/config/mapa" "$S/mapa" || fail
cp -R "$ROOT/config/mapa" "$S/modelos/mapa" || fail
# Só como modelo: a pasta mods/ é do dono e nunca é criada nem alterada aqui.
cp -R "$ROOT/config/mods" "$S/modelos/mods" || fail
# Permissões previsíveis (o checkout pode vir de um sistema de arquivos sem bits Unix).
find "$S" -type d -exec chmod 755 {} + || fail
find "$S" -type f -exec chmod 644 {} + || fail
chmod 755 "$S/arcantia-server" "$S/iniciar-servidor.sh" || fail
if [ "$WITH_MYSQL" = 1 ]; then
    cp -RP "$MYSQL_RUNTIME" "$S/mysql" || fail
    rm -f "$S/mysql/arcantia-mysql-version.txt"
fi

if [ "$MAKE_TAR" = 1 ]; then
    info ">> Compactando"
    top="arcantia-server-$VERSION-linux-x86_64"
    rm -f "$TARBALL"
    mv "$S" "$STAGE/$top"
    tar -C "$STAGE" -czf "$TARBALL" "$top" || fail
    mv "$STAGE/$top" "$S"
fi

# --- Atualiza <saída>/server-linux preservando os dados do dono ---------------
# Nunca apague $PKG_DIR inteiro: data/ (banco, chaves, certificado) é do dono.
info ">> Atualizando $PKG_DIR"
mkdir -p "$PKG_DIR"
if [ "$WITH_MYSQL" = 1 ] && [ -d "$PKG_DIR/mysql" ]; then
    if have pgrep && pgrep -f "$PKG_DIR/mysql/bin/mysqld" >/dev/null 2>&1; then
        err "O MySQL de $PKG_DIR está em execução. Pare o servidor e rode de novo."
        fail
    fi
    rm -rf "$PKG_DIR/mysql"
fi
for item in "$S"/* ; do
    name=$(basename -- "$item")
    case "$name" in
        data) continue ;;
        server.toml)
            if [ -e "$PKG_DIR/server.toml" ]; then
                info "   server.toml existente mantido (modelo novo em modelos/)"
                continue
            fi ;;
        content)
            if [ -e "$PKG_DIR/content" ]; then
                info "   content/ existente mantido (exemplos novos em modelos/content)"
                continue
            fi ;;
        mapa)
            # O mapa é do dono (o editor do painel grava mapa/mundo.toml): só é criado se não existir.
            if [ -e "$PKG_DIR/mapa" ]; then
                info "   mapa/ existente mantido (exemplo novo em modelos/mapa)"
                continue
            fi ;;
    esac
    if [ -d "$item" ]; then
        rm -rf "${PKG_DIR:?}/$name"
        cp -RP "$item" "$PKG_DIR/$name" || fail
    else
        # Substitui sem escrever por cima de um executável em uso ("Text file busy").
        if ! { cp -p "$item" "$PKG_DIR/.$name.novo" && mv -f "$PKG_DIR/.$name.novo" "$PKG_DIR/$name"; }; then
            fail
        fi
    fi
done
rm -rf "$STAGE"
STAGE=""

info ""
info "============================================================"
info "  Build concluído com sucesso - ARCANTIA $VERSION (Linux)"
info "============================================================"
info "  Servidor: $PKG_DIR   (./iniciar-servidor.sh; ajuste server.toml)"
[ "$MAKE_TAR" = 1 ] && info "  Pacote:   $TARBALL"
[ "$WITH_MYSQL" = 0 ] && warn "Sem MySQL no pacote (--no-mysql): use database.mode = \"external\"."
[ "$RUN_CHECKS" = 0 ] && info "Dica: use \"./build.sh --check\" para rodar também fmt, clippy e testes."
exit 0
