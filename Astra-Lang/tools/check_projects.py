"""Exercise project lifecycle and copy release away from all sources."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as root:
    cwd = Path(root)

    def run(*args, ok=True):
        result = subprocess.run([exe, *args], cwd=cwd, capture_output=True, timeout=15)
        assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
        return result.stdout.decode().strip()

    run("new", "Tela", "--gui")
    run("check", "Tela/main.astra")
    run("new", "Demo")
    run("new", "Demo", ok=False)
    cwd /= "Demo"
    run("test")
    for expr in ['ui.form("x", [ui.input("a","A"), ui.input("a","B")])',
                 'ui.form("x", [ui.tab("A", []), ui.label("B")])',
                 'ui.form("x", [ui.tab("A", [ui.tab("B", [])])])',
                 'ui.form("x", [ui.tab("A", [ui.input("k","A")]), ui.tab("B", [ui.input("k","B")])])',
                 'ui.form("x", [ui.input("a","A")], hint_color="#QQQQQQ")',
                 'ui.form("x", [], width=319)',
                 'ui.form("x", [], padding=65)',
                 'ui.choose("x", ["A"], [[1]], page_size=201)',
                 'ui.choose("x", ["A"], [[1,2]])', 'ui.select("a","A",[])']:
        (cwd / "invalid.astra").write_text("import astraui as ui\n" + expr + "\n")
        run("run", "invalid.astra", "--gui", ok=False)
    (cwd / "invalid.astra").unlink()
    (cwd / "test_fail.astra").write_text('raise ValueError("failure")\n')
    run("test", ok=False)
    (cwd / "test_fail.astra").unlink()
    module = cwd / "vendor" / "taxas.astra"
    module.write_text("def total(n):\n    return n + 1\n")
    run("add", "vendor/taxas.astra")
    run("add", "vendor/taxas.astra", ok=False)
    assert "taxas" in run("list")
    (cwd / "main.astra").write_text("import taxas\nprint(taxas.total(41))\n")
    assert run("run") == "42"
    run("check")
    run("build")
    shutil.rmtree(cwd / ".astra-packages")
    run("install")
    run("verify")
    module.write_text("def total(n):\n    return n + 2\n")
    run("verify", ok=False)
    run("package", "dist", ok=False)
    run("update", "taxas")
    (cwd / "taxas.astra").write_text("print(0)")
    run("verify", ok=False)
    (cwd / "taxas.astra").unlink()
    run("verify")
    assert run("run") == "43"
    run("package", "dist")
    run("package", "dist", ok=False)
    run("remove", "taxas")
    run("run", ok=False)
    target = cwd.parent / "Entrega final"
    shutil.move(cwd / "dist", target)
    shutil.rmtree(cwd)
    command = [str(target / "Start.command")] if sys.platform != "win32" else ["cmd", "/c", "Start.cmd"]
    assert subprocess.check_output(command, cwd=target, timeout=10).strip() == b"43"
    print("PASS offline packages, updates, tests and relocated app")
