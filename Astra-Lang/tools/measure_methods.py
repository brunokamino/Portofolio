"""Compare two native Astra executables on the same source and host."""
from pathlib import Path
import argparse
import statistics
import subprocess
import tempfile
import time

SOURCE = """class A:
    def __init__(self, n):
        self.n = n
    def value(self):
        return self.n

class B(A):
    def value(self):
        return self.n + 1

class C(A):
    def value(self):
        return self.n + 2

class D(A):
    def value(self):
        return self.n + 3

def compute(items):
    total = 0
    for i in range(60000):
        for item in items:
            total = total + item.value()
    return total

print(compute([ITEMS]))
"""
CASES = [
    ("uma classe", "A(1), A(2), A(1), A(2)", 6),
    ("duas classes", "A(1), B(2), A(1), B(2)", 8),
    ("três classes", "A(1), B(2), C(3), A(2)", 11),
    ("quatro classes", "A(1), B(2), C(3), D(2)", 14),
]


def measure(binary, program, expected):
    start = time.perf_counter_ns()
    p = subprocess.run([binary, "run", program], capture_output=True, check=True, timeout=30)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if p.stdout.strip() != str(expected).encode():
        raise ValueError((binary, p.stdout, expected))
    return elapsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--runs", type=int, default=20)
    args = parser.parse_args()
    if args.runs < 2:
        parser.error("use at least two runs")
    binaries = [args.base.resolve(), args.candidate.resolve()]
    with tempfile.TemporaryDirectory() as folder:
        program = Path(folder) / "dispatch.astra"
        for label, items, subtotal in CASES:
            program.write_text(SOURCE.replace("ITEMS", items), encoding="utf-8")
            results = [[], []]
            for binary in binaries:
                measure(binary, program, subtotal * 60000)
            for i in range(args.runs):
                for k in (i % 2, 1 - i % 2):
                    results[k].append(measure(binaries[k], program, subtotal * 60000))
            old, new = map(statistics.median, results)
            print(f"{label}: {old:.3f} ms -> {new:.3f} ms ({100*(new/old-1):+.1f}%)")
            print("samples_ms", [[round(v, 3) for v in values] for values in results])


if __name__ == "__main__":
    main()
