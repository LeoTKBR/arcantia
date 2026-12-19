"""Packaging regression tests using dummy binaries, without MySQL or compilation.

Run: python tools/test_packaging.py
Windows also tests build.sh when Git Bash is installed.
"""

import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASH = shutil.which("bash") if os.name != "nt" else "C:/Program Files/Git/bin/bash.exe"


def shell_path(path):
    path = Path(path).as_posix()
    return f"/{path[0].lower()}{path[2:]}" if os.name == "nt" else path


class PackagingTests(unittest.TestCase):
    def exercise(self, windows):
        with tempfile.TemporaryDirectory(prefix="arcantia-package-") as tmp:
            base = Path(tmp)
            release = base / "target/release"
            release.mkdir(parents=True)
            names = (
                ["arcantia-launcher.exe", "arcantia_mod.dll", "arcantia-host.exe", "arcantia-server.exe"]
                if windows else ["arcantia-server"]
            )
            for name in names:
                binary = release / name
                binary.write_bytes(b"#!/bin/sh\nexit 0\n")
                binary.chmod(0o755)
            out = base / "output with spaces"
            target = str(release.parent) if windows else shell_path(release.parent)
            env = dict(os.environ, CARGO_TARGET_DIR=target)
            command = (
                ["cmd", "/c", str(ROOT / "build.bat")]
                if windows else [BASH, str(ROOT / "build.sh")]
            )
            command += ["--no-build", "--no-mysql", "--out", str(out) if windows else shell_path(out)]

            def run(*args):
                result = subprocess.run(
                    command + list(args), cwd=ROOT, env=env,
                    capture_output=True, timeout=180,
                )
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

            run()
            self.assertFalse(list(out.glob("*.zip")) + list(out.glob("*.tar.gz")))
            self.assertFalse((out / "tools").exists())
            self.assertFalse((out / "symbols").exists())
            server = out / ("server" if windows else "server-linux")
            config = server / "server.toml"
            config.write_text("owner-config", encoding="utf-8")
            template = server / "modelos/server.toml"
            template.write_text("outdated-template", encoding="utf-8")
            for directory in ["data", "mods", "mapa", "content", "mysql"]:
                folder = server / directory
                folder.mkdir(exist_ok=True)
                (folder / "owner-sentinel").write_text(directory, encoding="utf-8")
            run("--zip" if windows else "--tar")
            self.assertEqual(config.read_text(encoding="utf-8"), "owner-config")
            self.assertNotEqual(template.read_text(encoding="utf-8"), "outdated-template")
            for directory in ["data", "mods", "mapa", "content", "mysql"]:
                self.assertEqual((server / directory / "owner-sentinel").read_text(), directory)
            if windows:
                self.assertEqual(len(list(out.glob("*.zip"))), 2)
                with zipfile.ZipFile(next(out.glob("arcantia-server*.zip"))) as archive:
                    self.assertFalse(any("owner-sentinel" in n for n in archive.namelist()))
                    self.assertNotEqual(archive.read("server.toml"), b"owner-config")
            else:
                with tarfile.open(next(out.glob("*.tar.gz"))) as archive:
                    self.assertFalse(any("owner-sentinel" in n for n in archive.getnames()))
                    config_entry = next(m for m in archive.getmembers()
                                        if m.name.endswith("/server.toml") and "/modelos/" not in m.name)
                    self.assertNotEqual(archive.extractfile(config_entry).read(), b"owner-config")
            self.assertFalse((out / (".pacote" if windows else ".pacote-linux")).exists())

    @unittest.skipUnless(os.name == "nt", "Windows packaging requires cmd and robocopy")
    def test_windows(self):
        self.exercise(True)

    @unittest.skipUnless(BASH and Path(BASH).is_file(), "Bash not available")
    def test_linux(self):
        self.exercise(False)


if __name__ == "__main__":
    unittest.main()
