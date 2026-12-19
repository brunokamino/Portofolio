#!/usr/bin/env python3
"""Combine the candidate with a baseline VM checkout for same-process A/B timing.
Run the generated program in release mode (not as tests).
Both VMs must have the same bytecode API. No network access is required.
"""
import argparse
from pathlib import Path
import re
import subprocess
import sys

root = Path(__file__).resolve().parents[1]

def module(name, contents):
    return f"mod {name} {{\n{contents}\n}}\n"

def qualify(contents):
    return re.sub(r"(?<![\w:])(astra_(?:syntax|bytecode|compiler|vm|vm_baseline))::", r"crate::\1::", contents)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline_vm_src", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    full = subprocess.check_output([sys.executable, str(root / "tools/bundle_for_playground.py")], text=True)
    marker = "\nuse std::{env, fs, io, process::ExitCode};"
    assert full.count(marker) == 1, "bundle CLI marker changed"
    core = full.split(marker)[0]
    vm = (args.baseline_vm_src / "lib.rs").read_text(encoding="utf-8")
    for child in ("operations", "heap"):
        vm = vm.replace(f"mod {child};", module(child, (args.baseline_vm_src / f"{child}.rs").read_text(encoding="utf-8")))
    runner = (root / "tools/perf_runner.rs").read_text(encoding="utf-8")
    def embed(match):
        value = (root / "benchmarks" / match.group(1)).read_text(encoding="utf-8")
        assert '"#' not in value
        return 'r#"' + value + '"#'
    runner = re.sub(r'include_str!\("\.\./benchmarks/([^"]+)"\)', embed, runner)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(core + "\n" + module("astra_vm_baseline", qualify(vm)) + runner, encoding="utf-8")

if __name__ == "__main__":
    main()
