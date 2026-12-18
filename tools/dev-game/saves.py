"""Backup e restauração dos saves do jogo, conferidos por SHA-256.

O jogo guarda saves, configurações e relatórios em `%LOCALAPPDATA%\\Phoenix\\Saved`. O mod bloqueia
o save local durante a sessão, mas o jogo ainda escreve configurações, logs e a lista de
personagens. Antes de qualquer teste no jogo, faça um backup; depois, confira e restaure.

Regras: nada é apagado. Arquivos que só existem depois do teste são **movidos** para dentro da
pasta do backup (`fora-do-backup-<data>`), e a restauração só acontece com `--apply`, com o
jogo fechado.

Uso:
    python saves.py backup  <pasta-nova>            # copia Saved + manifest.json (SHA-256)
    python saves.py check   <pasta-do-backup>       # compara o atual com o backup
    python saves.py restore <pasta-do-backup>       # mostra o que faria (não muda nada)
    python saves.py restore <pasta-do-backup> --apply
Opção: --saved <pasta> para outra pasta Saved (padrão %LOCALAPPDATA%\\Phoenix\\Saved).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import time
from pathlib import Path

MANIFEST = "manifest.json"
COPY = "Saved"


def default_saved() -> Path:
    base = os.environ.get("LOCALAPPDATA")
    if not base:
        sys.exit("LOCALAPPDATA não definido: informe --saved")
    return Path(base) / "Phoenix" / "Saved"


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def snapshot(root: Path) -> dict[str, str]:
    """Caminho relativo (com `/`) -> SHA-256 de cada arquivo."""
    files: dict[str, str] = {}
    if not root.exists():
        return files
    for path in sorted(root.rglob("*")):
        if path.is_file():
            files[path.relative_to(root).as_posix()] = sha256(path)
    return files


def game_running() -> bool:
    if sys.platform != "win32":
        return False
    from hl import game_pid

    return game_pid() is not None


def diff(old: dict[str, str], new: dict[str, str]) -> tuple[list[str], list[str], list[str]]:
    """(só no backup, só no atual, conteúdo diferente)."""
    missing = sorted(set(old) - set(new))
    extra = sorted(set(new) - set(old))
    changed = sorted(k for k in set(old) & set(new) if old[k] != new[k])
    return missing, extra, changed


def load_manifest(backup: Path) -> dict[str, str]:
    path = backup / MANIFEST
    if not path.exists():
        sys.exit(f"{path} não existe: isto não é uma pasta criada por 'saves.py backup'")
    return json.loads(path.read_text(encoding="utf-8"))["files"]


def cmd_backup(saved: Path, backup: Path) -> int:
    if not saved.exists():
        print(f"{saved} não existe: nada a copiar (o jogo nunca rodou nesta conta?)")
        return 1
    if backup.exists() and any(backup.iterdir()):
        print(f"{backup} já existe e não está vazia: escolha uma pasta nova", file=sys.stderr)
        return 2
    if game_running():
        print("aviso: o jogo está aberto; o backup pode pegar arquivos pela metade", file=sys.stderr)
    shutil.copytree(saved, backup / COPY)
    files = snapshot(saved)
    copied = snapshot(backup / COPY)
    if files != copied:
        missing, extra, changed = diff(files, copied)
        print(f"cópia diferente do original: {missing + extra + changed}", file=sys.stderr)
        return 1
    (backup / MANIFEST).write_text(
        json.dumps(
            {"source": str(saved), "created": time.strftime("%Y-%m-%d %H:%M:%S"), "files": files},
            indent=1,
            ensure_ascii=False,
        ),
        encoding="utf-8",
    )
    print(f"backup conferido: {len(files)} arquivos em {backup / COPY}")
    return 0


def report(missing: list[str], extra: list[str], changed: list[str]) -> None:
    for title, items in (
        ("só no backup (sumiram)", missing),
        ("só no atual (novos)", extra),
        ("conteúdo diferente", changed),
    ):
        print(f"--- {title}: {len(items)}")
        for item in items:
            print(f"    {item}")


def cmd_check(saved: Path, backup: Path) -> int:
    manifest = load_manifest(backup)
    missing, extra, changed = diff(manifest, snapshot(saved))
    report(missing, extra, changed)
    same = not (missing or extra or changed)
    print("idêntico ao backup" if same else "diferente do backup")
    return 0 if same else 1


def cmd_restore(saved: Path, backup: Path, apply: bool) -> int:
    manifest = load_manifest(backup)
    stored = snapshot(backup / COPY)
    if stored != manifest:
        print("o próprio backup não confere com o manifest.json; nada feito", file=sys.stderr)
        return 1
    missing, extra, changed = diff(manifest, snapshot(saved))
    report(missing, extra, changed)
    if not (missing or extra or changed):
        print("já idêntico ao backup")
        return 0
    if not apply:
        print("simulação: nada mudou. Rode de novo com --apply (jogo fechado) para restaurar.")
        return 1
    if game_running():
        print("feche o jogo antes de restaurar (por PID: hl.py kill <pid>)", file=sys.stderr)
        return 1

    parked = backup / time.strftime("fora-do-backup-%Y%m%d-%H%M%S")
    for rel in extra:
        target = parked / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(saved / rel), str(target))
    for rel in missing + changed:
        target = saved / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(backup / COPY / rel, target)

    missing, extra, changed = diff(manifest, snapshot(saved))
    if missing or extra or changed:
        report(missing, extra, changed)
        print("restauração incompleta (arquivo em uso?)", file=sys.stderr)
        return 1
    if parked.exists():
        print(f"arquivos novos guardados em {parked}")
    print("restaurado e conferido por SHA-256: idêntico ao backup")
    return 0


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description="Backup/restauração dos saves do jogo.")
    parser.add_argument("action", choices=["backup", "check", "restore"])
    parser.add_argument("backup", type=Path, help="pasta do backup")
    parser.add_argument("--saved", type=Path, default=None, help="pasta Saved do jogo")
    parser.add_argument("--apply", action="store_true", help="restore: aplica de verdade")
    opts = parser.parse_args()
    saved = opts.saved or default_saved()
    if opts.action == "backup":
        return cmd_backup(saved, opts.backup)
    if opts.action == "check":
        return cmd_check(saved, opts.backup)
    return cmd_restore(saved, opts.backup, opts.apply)


if __name__ == "__main__":
    # Saída em UTF-8 também quando redirecionada (o padrão no Windows é a página de código local).
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
