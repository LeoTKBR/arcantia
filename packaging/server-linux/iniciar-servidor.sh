#!/bin/sh
# ===========================================================================
#  ARCANTIA - inicia o servidor (console) no Linux.
#  Encerrar: Ctrl+C ou SIGTERM (salva todos os jogadores antes de desligar).
#  Para rodar como serviço, veja arcantia-server.service e o LEIA-ME.txt.
# ===========================================================================
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
cd "$DIR"

# O MySQL gerenciado se recusa a rodar como root (e o servidor não precisa disso).
if [ "$(id -u)" = 0 ] && [ -d "$DIR/mysql" ]; then
    echo "[ERRO] Não rode o servidor como root: o MySQL gerenciado se recusa a iniciar." >&2
    echo "       Crie um usuário (ex.: sudo useradd -r -m -d /opt/arcantia-server arcantia)," >&2
    echo "       dê a pasta a ele (sudo chown -R arcantia: \"$DIR\") e rode:" >&2
    echo "       sudo -u arcantia \"$DIR/iniciar-servidor.sh\"" >&2
    exit 1
fi

exec "$DIR/arcantia-server" --config "$DIR/server.toml" "$@"
