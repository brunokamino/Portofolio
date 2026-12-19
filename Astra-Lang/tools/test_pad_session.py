"""Drive the actual editor and VM on a private CI display, without physical input."""
import json
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import sys
import tempfile


def worker():
    source = Path(__file__).resolve().parents[1] / "crates/vm/src/automation/editor.py"
    expected = source.read_bytes()
    assert sys.stdin.buffer.read(len(expected)) == expected
    config = json.loads(sys.stdin.readline())
    backend = runpy.run_path(str(source))
    root = backend["tk"].Tk()
    app = backend["App"](root, config, sys.argv[-2], sys.argv[-1] == "true")
    root.update()
    d = app.doc()
    d.change("001\n002\n001")
    app.record()
    app.action(config["commands"][0])
    app.record()
    assert d.text() == "001\n002", repr(d.text())
    app.action(config["commands"][4])
    assert d.text() == "IN (N'001', N'002')", repr(d.text())
    assert len(app.macro) == 1
    root.destroy()
    Path("passed").write_text("ok")


def test():
    from check_examples import exe
    with tempfile.TemporaryDirectory() as temp:
        launcher = Path(temp) / "test-tk"
        args = [sys.executable, "-I", "-X", "utf8", "-u", str(Path(__file__).resolve())]
        launcher.write_text("#!/bin/sh\nexec " + shlex.join(args) + ' "$@"\n')
        launcher.chmod(0o700)
        subprocess.run([exe, "pad", "--python", launcher], cwd=temp, check=True, timeout=20)
        assert (Path(temp) / "passed").read_text() == "ok"
    print("AstraPad++ Tk / VM bidirectional commands passed")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        worker()
    else:
        test()
