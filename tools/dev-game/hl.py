"""Console de desenvolvimento do mod (DLL compilada com `--features arcantia-mod/dev-console`).

O mod lê `%LOCALAPPDATA%\\arcantia\\data\\dev\\cmd.txt` (um comando por linha; apaga ao ler) e
acrescenta as respostas em `out.txt`, terminando cada lote com a linha `--fim--`. Este script
escreve os comandos, espera o `--fim--` e imprime só a resposta nova.

Uso:
    python hl.py "near 1500" "inst Biped_Player"     # um ou mais comandos (um lote)
    python hl.py --timeout 120 "dump C:/tmp/sdk"      # lote demorado
    python hl.py pid                                  # PID do jogo (vazio se fechado)
    python hl.py kill <pid>                           # encerra o jogo, SÓ por PID conferido

Comandos do console: veja crates/arcantia-mod/src/ue/console.rs e tools/dev-game/README.md.

Regras: nunca encerra processos pelo nome; `kill` só aceita um PID que seja mesmo o
HogwartsLegacy.exe (caminho com `Phoenix\\Binaries`). Nada aqui abre o jogo.
"""

from __future__ import annotations

import argparse
import ctypes
import os
import sys
import time

if sys.platform != "win32":
    sys.exit("hl.py só funciona no Windows (o jogo roda lá).")

from ctypes import wintypes as W

KERNEL32 = ctypes.WinDLL("kernel32", use_last_error=True)

TH32CS_SNAPPROCESS = 0x2
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_TERMINATE = 0x0001
GAME_EXE = "hogwartslegacy.exe"
GAME_DIR_MARK = "phoenix\\binaries"
END_MARK = "--fim--"


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", W.DWORD),
        ("cntUsage", W.DWORD),
        ("th32ProcessID", W.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", W.DWORD),
        ("cntThreads", W.DWORD),
        ("th32ParentProcessID", W.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", W.DWORD),
        ("szExeFile", W.WCHAR * 260),
    ]


KERNEL32.CreateToolhelp32Snapshot.restype = W.HANDLE
KERNEL32.CreateToolhelp32Snapshot.argtypes = [W.DWORD, W.DWORD]
KERNEL32.Process32FirstW.argtypes = [W.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
KERNEL32.Process32NextW.argtypes = [W.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
KERNEL32.OpenProcess.restype = W.HANDLE
KERNEL32.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
KERNEL32.CloseHandle.argtypes = [W.HANDLE]
KERNEL32.QueryFullProcessImageNameW.argtypes = [
    W.HANDLE,
    W.DWORD,
    W.LPWSTR,
    ctypes.POINTER(W.DWORD),
]
KERNEL32.TerminateProcess.argtypes = [W.HANDLE, W.UINT]


def dev_dir() -> str:
    """Pasta do console: `%LOCALAPPDATA%\\arcantia\\data\\dev` (a mesma do mod)."""
    base = os.environ.get("LOCALAPPDATA")
    if not base:
        sys.exit("LOCALAPPDATA não definido")
    return os.path.join(base, "arcantia", "data", "dev")


def image_path(pid: int) -> str | None:
    """Caminho completo do executável de `pid`, ou None."""
    handle = KERNEL32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return None
    try:
        buf = ctypes.create_unicode_buffer(1024)
        size = W.DWORD(len(buf))
        if KERNEL32.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)):
            return buf.value
        return None
    finally:
        KERNEL32.CloseHandle(handle)


def is_game(pid: int) -> bool:
    path = image_path(pid)
    if not path:
        return False
    low = path.lower()
    return low.endswith("\\" + GAME_EXE) and GAME_DIR_MARK in low


def game_pid() -> int | None:
    """PID do HogwartsLegacy.exe do jogo (o de `Phoenix\\Binaries`, não o lançador da loja)."""
    snap = KERNEL32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if not snap or snap == W.HANDLE(-1).value:
        return None
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        ok = KERNEL32.Process32FirstW(snap, ctypes.byref(entry))
        while ok:
            if entry.szExeFile.lower() == GAME_EXE and is_game(entry.th32ProcessID):
                return int(entry.th32ProcessID)
            ok = KERNEL32.Process32NextW(snap, ctypes.byref(entry))
        return None
    finally:
        KERNEL32.CloseHandle(snap)


def send(commands: list[str], timeout: float) -> str:
    """Escreve o lote em `cmd.txt` (troca atômica) e devolve a resposta até o `--fim--`."""
    folder = dev_dir()
    os.makedirs(folder, exist_ok=True)
    out = os.path.join(folder, "out.txt")
    start = os.path.getsize(out) if os.path.exists(out) else 0
    tmp = os.path.join(folder, "cmd.tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write("\n".join(commands) + "\n")
    os.replace(tmp, os.path.join(folder, "cmd.txt"))

    deadline = time.monotonic() + timeout
    text = ""
    while time.monotonic() < deadline:
        if os.path.exists(out):
            with open(out, encoding="utf-8", errors="replace") as f:
                f.seek(start)
                text = f.read()
            if END_MARK in text:
                return text.split(END_MARK, 1)[0].rstrip("\n")
        if game_pid() is None:
            return text + "\n[o jogo fechou]"
        time.sleep(0.1)
    return text + f"\n[sem resposta em {timeout:.0f} s: o mod tem o dev-console? o jogo travou?]"


def kill(pid_text: str) -> int:
    """Encerra o jogo pelo PID, só se o PID for mesmo o HogwartsLegacy.exe do jogo."""
    try:
        pid = int(pid_text)
    except ValueError:
        print(f"PID inválido: {pid_text!r}", file=sys.stderr)
        return 2
    if not is_game(pid):
        print(f"o PID {pid} não é o HogwartsLegacy.exe do jogo; nada feito", file=sys.stderr)
        return 1
    handle = KERNEL32.OpenProcess(PROCESS_TERMINATE, False, pid)
    if not handle:
        print(f"sem permissão para encerrar o PID {pid}", file=sys.stderr)
        return 1
    try:
        if not KERNEL32.TerminateProcess(handle, 1):
            print(f"falhou ao encerrar o PID {pid}", file=sys.stderr)
            return 1
    finally:
        KERNEL32.CloseHandle(handle)
    print(f"jogo encerrado (PID {pid})")
    return 0


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(
        description="Console de desenvolvimento do mod (cmd.txt -> out.txt).",
    )
    parser.add_argument("--timeout", type=float, default=70.0, help="segundos (padrão 70)")
    parser.add_argument("args", nargs="+", help='"pid", "kill <pid>" ou comandos do console')
    opts = parser.parse_args()

    if opts.args == ["pid"]:
        pid = game_pid()
        if pid is not None:
            print(pid)
        return 0 if pid is not None else 1
    if opts.args[0] == "kill":
        if len(opts.args) != 2:
            print("uso: hl.py kill <pid>  (veja o PID com: hl.py pid)", file=sys.stderr)
            return 2
        return kill(opts.args[1])
    if game_pid() is None:
        print("o jogo não está aberto", file=sys.stderr)
        return 1
    print(send(opts.args, opts.timeout))
    return 0


if __name__ == "__main__":
    # Saída em UTF-8 também quando redirecionada (o padrão no Windows é a página de código local).
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
