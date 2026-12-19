"""Teclas para a janela do jogo por PostMessage, sem foco, mouse nem teclado do usuário.

Manda `WM_KEYDOWN`/`WM_KEYUP`/`WM_CHAR` direto para a janela `UnrealWindow` do processo do
jogo. Nada de `SendInput`, `keybd_event`, `SetForegroundWindow` ou movimento do mouse: a pessoa
pode continuar usando o computador enquanto o teste roda.

O HUD do ARCANTIA lê o teclado pela subclasse da janela (`ue::input`), então chat (`Enter`),
jogadores (`F2`), inventário (`F3`), interagir (`F4`) e reaparecer (`F6`) funcionam assim. Teclas
lidas pelo Raw Input do próprio jogo (andar, lançar feitiço) podem **não** reagir a mensagens
postadas: para isso use o console (`hl.py "call ..."`).

Uso:
    python key.py k:Enter t:"olá a todos" k:Enter     # abre o chat, digita, envia
    python key.py k:F2 w:2 k:F2                        # abre e fecha a lista de jogadores
    python key.py --pid 12345 k:0x74                   # VK em hexadecimal (0x74 = F5)

Passos: `k:<tecla>` (nome ou VK hex), `t:<texto>` (caracteres), `w:<segundos>` (espera).
"""

from __future__ import annotations

import argparse
import ctypes
import sys
import time

if sys.platform != "win32":
    sys.exit("key.py só funciona no Windows.")

from ctypes import wintypes as W

from hl import game_pid, is_game

USER32 = ctypes.WinDLL("user32", use_last_error=True)
WM_KEYDOWN, WM_KEYUP, WM_CHAR = 0x0100, 0x0101, 0x0102
GAME_WINDOW_CLASS = "UnrealWindow"

NAMED = {
    "enter": 0x0D,
    "esc": 0x1B,
    "escape": 0x1B,
    "tab": 0x09,
    "space": 0x20,
    "backspace": 0x08,
    "up": 0x26,
    "down": 0x28,
    "left": 0x25,
    "right": 0x27,
    **{f"f{n}": 0x6F + n for n in range(1, 13)},
}

ENUM_PROC = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
USER32.EnumWindows.argtypes = [ENUM_PROC, W.LPARAM]
USER32.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
USER32.GetClassNameW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
USER32.IsWindowVisible.argtypes = [W.HWND]
USER32.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
USER32.MapVirtualKeyW.argtypes = [W.UINT, W.UINT]


def game_window(pid: int) -> int | None:
    """Janela visível `UnrealWindow` do processo `pid`."""
    found: list[int] = []

    @ENUM_PROC
    def visit(hwnd, _):
        owner = W.DWORD()
        USER32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and USER32.IsWindowVisible(hwnd):
            name = ctypes.create_unicode_buffer(256)
            USER32.GetClassNameW(hwnd, name, 256)
            if name.value == GAME_WINDOW_CLASS:
                found.append(hwnd)
        return True

    USER32.EnumWindows(visit, 0)
    return found[0] if found else None


def virtual_key(text: str) -> int:
    low = text.lower()
    if low in NAMED:
        return NAMED[low]
    if len(text) == 1 and text.isalnum():
        return ord(text.upper())
    return int(text, 16)


def press(hwnd: int, vk: int) -> None:
    scan = USER32.MapVirtualKeyW(vk, 0)
    down = 1 | (scan << 16)
    up = down | (1 << 30) | (1 << 31)
    USER32.PostMessageW(hwnd, WM_KEYDOWN, vk, down)
    time.sleep(0.08)
    USER32.PostMessageW(hwnd, WM_KEYUP, vk, up)


def main() -> int:
    parser = argparse.ArgumentParser(description="Teclas por PostMessage só para o jogo.")
    parser.add_argument("--pid", type=int, help="PID do jogo (padrão: hl.py pid)")
    parser.add_argument("steps", nargs="+", help="k:<tecla>  t:<texto>  w:<segundos>")
    opts = parser.parse_args()

    pid = opts.pid if opts.pid is not None else game_pid()
    if pid is None or not is_game(pid):
        print("o jogo não está aberto (ou o PID não é o do jogo)", file=sys.stderr)
        return 1
    hwnd = game_window(pid)
    if not hwnd:
        print(f"janela {GAME_WINDOW_CLASS} do PID {pid} não encontrada", file=sys.stderr)
        return 1

    for step in opts.steps:
        kind, _, value = step.partition(":")
        if kind == "k":
            press(hwnd, virtual_key(value))
        elif kind == "t":
            for ch in value:
                USER32.PostMessageW(hwnd, WM_CHAR, ord(ch), 1)
                time.sleep(0.03)
        elif kind == "w":
            time.sleep(float(value))
        else:
            print(f"passo desconhecido: {step!r} (use k:, t: ou w:)", file=sys.stderr)
            return 2
        time.sleep(0.05)
    return 0


if __name__ == "__main__":
    # Saída em UTF-8 também quando redirecionada (o padrão no Windows é a página de código local).
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
