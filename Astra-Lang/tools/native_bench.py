"""Astra release vs native Rust. Linux, full-process times in ms."""
import argparse
import json
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CASES = ("arithmetic", "local", "collections", "calls", "objects", "multi", "dense")
LOCAL = """def reduce(n):
    total = 0
    for i in range(n):
        total = total - ((i % 71) * 5 - 2)
    return total
print(reduce(N))
"""


def source(case, n):
    if case == "multi":
        return f"""def mix(x, y, z):
    return x * y + z

total = 0
for i in range({n}):
    total = total + mix(i, 3, 7)
print(total)
"""
    if case == "dense":
        if n % 1000:
            raise ValueError("dense needs a multiple of 1000")
        return f"""import astranum as an
a = an.zeros(1, 1000)
b = an.add(a, 1.0)
for i in range({n // 1000}):
    a = an.add(a, b)
print(an.sum(a))
"""
    if case == "local":
        return LOCAL.replace("(N)", f"({n})")
    code = (ROOT / "benchmarks" / (case + ".astra")).read_text()
    code, count = re.subn(r"range\([0-9]+\)", f"range({n})", code)
    if count != 1:
        raise ValueError(case)
    return code


def execute(command):
    start = time.perf_counter_ns()
    run = subprocess.run(command, capture_output=True, timeout=90)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if run.returncode:
        raise RuntimeError(f"{command}: {run.stderr.decode()}")
    return run.stdout, elapsed


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline", type=Path)
    p.add_argument("candidate", type=Path)
    p.add_argument("--runs", type=int, default=9)
    p.add_argument("--sizes", type=int, nargs="+", default=[1000000, 10000000])
    p.add_argument("--output", type=Path, default=ROOT / "target/native.json")
    p.add_argument("--arithmetic-only", action="store_true")
    p.add_argument("--jit", action="store_true")
    args = p.parse_args()
    if args.runs < 3 or min(args.sizes) <= 0 or max(args.sizes) > 100000000:
        p.error("use >=3 runs and 1..100000000 iterations")
    report = dict(platform=platform.platform(), rust=subprocess.check_output(
        ["rustc", "-V"], text=True).strip(), cases=[])
    with tempfile.TemporaryDirectory() as tmp:
        program = Path(tmp) / "case.astra"
        native = Path(tmp) / "native"
        subprocess.run(["rustc", "--edition=2021", "-O", "-C", "overflow-checks=yes",
                        ROOT / "benchmarks/native.rs", "-o", native], check=True)
        for size in args.sizes:
            cases = ("arithmetic", "local") if args.arithmetic_only else CASES
            for name in cases:
                program.write_text(source(name, size))
                cmds = [[args.baseline, "run", program], [args.candidate, "run", program],
                        [native, name, str(size)]]
                if args.jit:
                    cmds[1].append("--jit")
                    if name in ("calls", "multi") and size >= 10000:
                        stats = subprocess.run(cmds[1]+["--stats"], capture_output=True,
                                               check=True, timeout=90).stderr
                        match = re.search(rb"jit_iterations=(\d+)", stats)
                        if not match or int(match[1]) == 0:
                            raise ValueError((name, stats))
                        print("NATIVE_ITERS", name, size, int(match[1]), flush=True)
                expected = (f"{size}.0\n".encode() if name == "dense"
                            else execute([sys.executable, program])[0])
                samples = [[], [], []]
                for turn in range(-1, args.runs):
                    for pos in range(3):
                        idx = (turn + pos) % 3
                        out, ms = execute(cmds[idx])
                        if out != expected:
                            raise ValueError((name, size, idx, expected, out))
                        if turn >= 0:
                            samples[idx].append(round(ms, 6))
                before, after, rust = map(statistics.median, samples)
                print(f"RESULT {name} {size} {before:.4f} {after:.4f} {rust:.4f} "
                      f"{before/after:.3f} {after/rust:.3f} {expected.decode().strip()}", flush=True)
                report["cases"].append(dict(name=name, size=size, output=expected.decode(),
                                            baseline=samples[0], candidate=samples[1], rust=samples[2]))
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
