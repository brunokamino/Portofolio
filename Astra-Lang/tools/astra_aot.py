"""Compile a single pure Astra integer function into a standalone executable."""
import argparse
from pathlib import Path
import subprocess


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("astra")
    p.add_argument("source", type=Path)
    p.add_argument("output", type=Path)
    a = p.parse_args()
    if a.output.exists():
        p.error("output already exists")
    src = subprocess.check_output([a.astra, "emit-kernel", a.source])
    subprocess.run(["rustc", "--edition=2021", "--crate-name", "astra_kernel",
                    "-O", "-C", "overflow-checks=yes", "-", "-o", a.output],
                   input=src, check=True)


if __name__ == "__main__":
    main()
