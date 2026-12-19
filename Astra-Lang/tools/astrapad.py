"""Build and start the editor from a checkout using this Python interpreter."""
import argparse
import os
from pathlib import Path
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--allow-db", action="store_true", help="enable read-only SQLite queries")
    parser.add_argument("--no-build", action="store_true", help="use an existing release binary")
    opts = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    target = root / os.environ.get("CARGO_TARGET_DIR", "target")
    exe = target / "release" / ("astra.exe" if os.name == "nt" else "astra")
    try:
        import tkinter
    except ImportError:
        raise SystemExit("Instale Tk para o interpretador Python selecionado.")
    if not opts.no_build:
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "astra"], cwd=root, check=True)
    if not exe.is_file():
        raise SystemExit(f"Executável ausente: {exe}")
    args = [str(exe), "pad", "--python", sys.executable]
    if opts.allow_db:
        args.append("--allow-db")
    return subprocess.call(args, cwd=root)


if __name__ == "__main__":
    raise SystemExit(main())
