"""Run the native checks on each release host before considering promotion."""
import os
import shutil
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
os.chdir(root)
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"


def run(*args):
    print("+", *args, flush=True)
    subprocess.run(args, check=True)


run(sys.executable, "tools/check_workspace.py")
run(sys.executable, "tools/test_benchmark.py")
run(sys.executable, "tools/test_astra_odbc.py")
run(sys.executable, "tools/test_bridge.py")
if sys.platform == "linux" and shutil.which("xvfb-run"):
    run("xvfb-run", "-a", sys.executable, "tools/test_pad.py")
else:
    run(sys.executable, "tools/test_pad.py")
run("cargo", "fmt", "--all", "--", "--check")
run("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings")
for flags in [[], ["--release"]]:
    run("cargo", "test", "--locked", "--workspace", *flags)
run("cargo", "build", "--locked", "--workspace", "--release")
for case in ["hello", "fibonacci", "stdlib", "exceptions", "automation", "collections", "roadmap07", "declarations", "total", "relatorio09", "contas09", "paralelo09", "fabrica15", "tipos18", "contas19"]:
    run("cargo", "run", "--locked", "--release", "-p", "astra", "--", "run", f"examples/{case}.astra")
run(sys.executable, "tools/benchmark.py", "--skip-build", "--runs", "21")
run("cargo", "run", "--locked", "--release", "-p", "astra", "--", "run", "examples/fluxo20.astra", "--types")
run("cargo", "run", "--locked", "--release", "-p", "astra", "--", "run", "examples/bibliotecas25.astra", "--types")
run(sys.executable, "tools/check_examples.py")
run(sys.executable, "tools/check_next.py")
if sys.platform == "linux" and shutil.which("xvfb-run"):
    run("xvfb-run", "-a", sys.executable, "tools/test_pad_session.py")

if sys.platform == "linux" and Path("/usr/bin/time").exists():
    for source in sorted((root / "benchmarks").glob("*.astra")):
        run("/usr/bin/time", "-f", f"RSS_KIB {source.stem} %M", "target/release/astra", "run", str(source))
