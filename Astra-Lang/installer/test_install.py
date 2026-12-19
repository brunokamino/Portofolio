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
            installer = DIST / f"Astra-{name}-0.10.0-dev-{HOST}{EXT}"
            args = (installer, "--dest", path)
            command(temp, *args)
            command(temp, *args, "--verify")
            self.assertEqual((path / "docs/GUIA_PT_BR.md").exists(), name == "Language")
            self.bridge(path)
            sample = path / "examples/total.astra"
            sample.write_text("personal", encoding="utf-8")
            command(temp, *args, "--verify", success=False)
            command(temp, *args, success=False)
            self.assertEqual(sample.read_text(), "personal")

    def test_runtime(self):
        self.edition("Runtime")

    def test_language(self):
        self.edition("Language")

    def test_portable(self):
        with tempfile.TemporaryDirectory() as temp:
            with zipfile.ZipFile(DIST / "Astra-Python-0.10.0-dev.zip") as z:
                self.assertIsNone(z.testzip())
                z.extractall(temp)
            if os.name != "nt":
                (Path(temp) / "bin" / HOST / "astra").chmod(0o755)
            self.bridge(temp)


if __name__ == "__main__":
    unittest.main()
