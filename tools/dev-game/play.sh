#!/usr/bin/env bash
# Entra no servidor de teste pelo launcher em modo linha de comando (sem janela do launcher).
#
# Faz: cadastro (--register) + login + personagem + abre o jogo PELA LOJA + injeta a DLL, e espera
# o mod chegar em "Running" (no mundo do servidor). Só roda quando alguém pede um teste no jogo.
#
# Uso:
#   bash tools/dev-game/play.sh --user Testador [--server 127.0.0.1:17777] [--game <pasta ou exe>]
#        [--launcher <arcantia-launcher.exe>] [--confirm-creator] [--wait <s>] [-- <opções do launcher>]
#   Ex.: bash tools/dev-game/play.sh --user Luna --confirm-creator -- --house slytherin --gender female
#
# - A senha vem de ARCANTIA_TEST_SENHA (padrão: uma senha fixa de teste). Use só com o servidor de
#   teste em memória (test-server.ps1): nunca com contas reais.
# - O jogo é achado pelo launcher (configuração ou Steam/Epic); --game só se a detecção falhar.
#   Nunca fixe o caminho do jogo em script nem em código.
# - --confirm-creator: conta nova abre o criador de personagem; confirma pelo console de
#   desenvolvimento (DLL com dev-console). Sem isso, alguém confirma na tela.
# - Saída: 0 = mod em Running; 1 = erro, jogo fechado ou tempo esgotado. Log em $ARCANTIA_TESTE/play.log.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
server="127.0.0.1:17777"
user=""
game=""
launcher=""
confirm=0
wait_secs=600
extra=()

while [ $# -gt 0 ]; do
    case "$1" in
        --user) user=$2; shift 2 ;;
        --server) server=$2; shift 2 ;;
        --game) game=$2; shift 2 ;;
        --launcher) launcher=$2; shift 2 ;;
        --confirm-creator) confirm=1; shift ;;
        --wait) wait_secs=$2; shift 2 ;;
        --) shift; extra=("$@"); break ;;
        -h|--help) sed -n '2,21p' "$0"; exit 0 ;;
        *) echo "opção desconhecida: $1 (veja --help)" >&2; exit 2 ;;
    esac
done
[ -n "$user" ] || { echo "falta --user <conta>" >&2; exit 2; }

if [ -z "$launcher" ]; then
    for t in "${CARGO_TARGET_DIR:-}" "$root/builds/target"; do
        [ -n "$t" ] && [ -f "$t/release/arcantia-launcher.exe" ] && { launcher="$t/release/arcantia-launcher.exe"; break; }
    done
fi
[ -n "$launcher" ] && [ -f "$launcher" ] || {
    echo "arcantia-launcher.exe não encontrado: cargo build --release -p arcantia-mod -p arcantia-launcher (ou --launcher)" >&2
    exit 1
}
[ -f "$(dirname "$launcher")/arcantia_mod.dll" ] || {
    echo "arcantia_mod.dll precisa estar ao lado de $launcher" >&2
    exit 1
}

work=${ARCANTIA_TESTE:-${TEMP:-/tmp}/arcantia-teste}
mkdir -p "$work"
out="$work/play.log"
: > "$out"

args=(--play --server "$server" --user "$user" --password-stdin --register --timeout "$wait_secs")
[ -n "$game" ] && args+=(--game "$game")
args+=("${extra[@]}")

echo "launcher: $launcher"
echo "log: $out"
(printf '%s\n' "${ARCANTIA_TEST_SENHA:-senha-de-teste-123}" | nohup "$launcher" "${args[@]}" > "$out" 2>&1 &)

done_re='\] Running:|\] Error:|ERRO|fechado|Fim do tempo'
seen_creator=0
for _ in $(seq "$wait_secs"); do
    sleep 1
    if [ "$seen_creator" = 0 ] && grep -q '\] CreatingCharacter:' "$out"; then
        seen_creator=1
        if [ "$confirm" = 1 ]; then
            sleep 4
            python "$here/hl.py" "call UI_BP_AvatarCreator_C FinalizeClicked" > /dev/null \
                || echo "aviso: não consegui confirmar o criador pelo console (DLL sem dev-console?)" >&2
        else
            echo "criador de personagem aberto: confirme na tela (ou use --confirm-creator)"
        fi
    fi
    grep -qE "$done_re" "$out" && break
done

grep -E '^\[|ERRO|AVISO|Certificado|Conta|Conectado|Jogo \(' "$out" | cut -c1-200
grep -q '\] Running:' "$out"
