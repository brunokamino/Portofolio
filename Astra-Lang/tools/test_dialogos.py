"""Linux integration check. Run with xvfb-run -a python tools/test_dialogos.py."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ASTRA = ROOT / "target/release/astra"


def main():
    tcl = shutil.which("tclsh")
    if not tcl:
        raise RuntimeError("tclsh is required")
    with tempfile.TemporaryDirectory() as tmp:
        # Schedule a real Tk action before the modal wait starts. Only this
        # subprocess sees the temporary launcher. No test hooks in the VM.
        wrapper = Path(tmp) / "tclsh"
        wrapper.write_text(r"""#!/bin/sh
{ printf '%s\n' 'after 5000 {exit 90}' 'after 100 $::env(ASTRA_TEST_ACTION)'; cat; } | "$ASTRA_TEST_TCL"
""", encoding="utf-8")
        wrapper.chmod(0o755)
        env = dict(os.environ, PATH=tmp + os.pathsep + os.environ["PATH"], ASTRA_TEST_TCL=tcl)

        def check(path, event, expected):
            proc = subprocess.run([ASTRA, "run", path, "--gui"], timeout=12, capture_output=True,
                                  env=dict(env, ASTRA_TEST_ACTION=event), cwd=tmp)
            output = proc.stdout.decode("utf-8")
            if proc.returncode or output != expected:
                raise AssertionError((event, output, proc.stderr))
            print(path.name, event, "OK")

        example = ROOT / "examples/dialogos/decisao.astra"
        check(example, ".go invoke", "aprovado\naprovado\n")
        check(example, ".other invoke", "em revisão\nem revisão\n")
        check(example, "destroy .", "sem ação\npendente\n")
        check(example, "focus -force .go; update; event generate .go <Return>", "aprovado\naprovado\n")
        check(example, "focus -force .go; update; event generate .go <Escape>", "sem ação\npendente\n")
        simple = Path(tmp) / "simple.astra"
        simple.write_text("""import tkinter as tk
def ok():
    return 1
def back():
    return 2
print(tk.button("Astra", "Sim", ok, "Voltar", back))
""", encoding="utf-8")
        check(simple, ".other invoke", "2\n")
        check(ROOT / "examples/button.astra", ".go invoke", "Astra\n")
        check(ROOT / "examples/button.astra", "destroy .", "")


if __name__ == "__main__":
    main()
