"""Smoke test local installers without modifying the default installation."""
import os
from pathlib import Path
import platform
import subprocess as sp
import sys
import tempfile
import unittest
import zipfile

DIST = Path(os.environ["ASTRA_DIST"]).resolve()
ARCH = platform.machine().lower().replace("amd64", "x86_64")
HOST = f"{sys.platform}-{ARCH}"
EXT = ".exe" if os.name == "nt" else ".run"


def command(folder, *args, success=True, stdin=""):
    env = dict(os.environ, PYTHONUTF8="1")
    env.pop("ASTRA_BIN", None)
    r = sp.run(args, cwd=folder, env=env, input=stdin, capture_output=True, timeout=30,
               encoding="utf-8")
    if (r.returncode == 0) != success:
        raise AssertionError((args, r.returncode, r.stdout, r.stderr))
    return r


class Install(unittest.TestCase):
    def bridge(self, folder):
        self.assertEqual(command(folder, sys.executable, "demo.py").stdout,
                         "Olá da Astra!\n250.0\n")
        self.assertEqual(command(folder, sys.executable, "astra_runtime.py", "examples/total.astra").stdout,
                         "250.0\n")
        self.assertEqual(command(folder, sys.executable, "astra_runtime.py",
                                 stdin="2 + 2\n:quit\n").stdout, "4\n")
        command(folder, sys.executable, "-c", """
import astra_runtime as a
from subprocess import CalledProcessError
assert a.run_code('import argparse\\nprint(argparse.get("x"))',"x","ação").stdout.strip()=="ação"
for src,keyword in [('print(1 + )','expected'),('while True:\\n    pass','step limit'),
                    ('import io\\nprint(io.read_text("LEIA-ME.md"))','--allow-io')]:
    try:
        a.run_code(src,'--allow-io',max_steps=50)
    except CalledProcessError as exc:
        assert keyword in exc.stderr, exc.stderr
    else:
        raise AssertionError(src)
""")

    def edition(self, name):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "Astra teste ç"
            installer = DIST / f"Astra-{name}-0.12.0-dev-{HOST}{EXT}"
            args = (installer, "--dest", path)
            command(temp, *args)
            command(temp, *args, "--verify")
            self.assertEqual((path / "docs/GUIA_PT_BR.md").exists(), name == "Language")
            if name == "Language":
                exe = path / ("astra.exe" if os.name == "nt" else "astra")
                self.assertTrue((path / "docs/METODOS_E_JANELAS.md").is_file())
                self.assertEqual(command(path, exe, "run", "examples/metodos.astra").stdout, "55\n")
                self.assertTrue((path / "docs/ganhos-jit.svg").is_file())
                self.assertEqual(command(path, exe, "run", "examples/reducao_jit.astra").stdout,
                                 "150000055000000\n")
                command(path, exe, "check", "examples/dialogos/decisao.astra")
            self.bridge(path)
            sample = path / "examples/total.astra"
            sample.write_text("personal", encoding="utf-8")
            command(temp, *args, "--verify", success=False)
            command(temp, *args, success=False)
            self.assertEqual(sample.read_text(), "personal")

    def setup_file(self, edition, previous=False):
        folder = Path(os.environ["ASTRA_PREVIOUS_DIST"]) if previous else DIST
        version = "0.11.0" if previous else "0.12.0"
        return folder / f"Astra-{edition}-{version}-dev-{HOST}{EXT}"

    def test_update_requires_explicit_path_and_exclusive_mode(self):
        with tempfile.TemporaryDirectory() as temp:
            setup = self.setup_file("Runtime")
            for args in [("--upgrade",), ("--rollback",), ("--upgrade", "--verify"),
                         ("--dest", temp, "--dest", temp), ("--dest", "--verify")]:
                command(temp, setup, *args, success=False)
            self.assertFalse(list(Path(temp).iterdir()))

    def test_unknown_directory_and_equal_version(self):
        with tempfile.TemporaryDirectory() as temp:
            setup = self.setup_file("Runtime")
            path = Path(temp) / "empty"
            path.mkdir()
            command(temp, setup, "--dest", path, "--upgrade", success=False)
            self.assertFalse(list(path.iterdir()))
            path.rmdir()
            command(temp, setup, "--dest", path)
            command(temp, setup, "--dest", path, "--upgrade", success=False)
            command(temp, setup, "--dest", path, "--verify")

    @unittest.skipUnless(os.getenv("ASTRA_PREVIOUS_DIST"), "requires 0.11 distribution")
    def test_upgrade_and_restore(self):
        for edition in ("Language", "Runtime"):
            with self.subTest(edition=edition), tempfile.TemporaryDirectory() as temp:
                path = Path(temp) / "Astra ação"
                old = self.setup_file(edition, previous=True)
                new = self.setup_file(edition)
                backup = path.with_name(path.name + f".Astra-{edition}-0.12.0-dev.backup")
                command(temp, old, "--dest", path)
                local = path / "personal.txt"
                local.write_bytes(b"old")
                command(temp, new, "--dest", path, "--upgrade")
                command(temp, new, "--dest", path, "--verify")
                self.assertFalse(local.exists())
                self.assertEqual((backup / "previous/personal.txt").read_bytes(), b"old")
                self.bridge(path)
                local.write_bytes(b"new")
                command(temp, new, "--dest", path, "--rollback")
                command(temp, old, "--dest", path, "--verify")
                self.assertEqual(local.read_bytes(), b"old")
                self.assertEqual((backup / "updated/personal.txt").read_bytes(), b"new")
                command(temp, new, "--dest", path, "--upgrade", success=False)
                self.assertEqual(local.read_bytes(), b"old")

    @unittest.skipUnless(os.getenv("ASTRA_PREVIOUS_DIST"), "requires 0.11 distribution")
    def test_mismatched_upgrade(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "previous"
            command(temp, self.setup_file("Runtime", True), "--dest", path)
            command(temp, self.setup_file("Language"), "--dest", path, "--upgrade", success=False)
            if os.name != "nt":
                link = Path(temp) / "link"
                link.symlink_to(path, target_is_directory=True)
                command(temp, self.setup_file("Runtime"), "--dest", link, "--upgrade", success=False)
            build = path / "BUILD.txt"
            build.write_text("Astra 0.11.0 development\nTarget unsupported\n")
            command(temp, self.setup_file("Runtime"), "--dest", path, "--upgrade", success=False)
            self.assertEqual(len(list(path.parent.glob("*.backup"))), 0)

    def test_runtime(self):
        self.edition("Runtime")

    def test_language(self):
        self.edition("Language")

    def test_portable(self):
        with tempfile.TemporaryDirectory() as temp:
            with zipfile.ZipFile(DIST / "Astra-Python-0.12.0-dev.zip") as z:
                self.assertIsNone(z.testzip())
                z.extractall(temp)
            if os.name != "nt":
                (Path(temp) / "bin" / HOST / "astra").chmod(0o755)
            self.bridge(temp)


if __name__ == "__main__":
    unittest.main()
