"""Measure complete processes with identical source and checked stdout."""
import argparse
import json
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BASE = (ROOT / "benchmarks/objects.astra").read_text(encoding="utf-8")
CLASS = BASE.split("counter =")[0] + """
    def get(self):
        return self.value
    def plus(self, x):
        return self.value + x

class Child(Counter):
    pass

counter = Counter(0)
child = Child(0)
total = 0
"""
CASES = {
    "create": "counter = Counter(i)",
    "read": "total = total + counter.value",
    "write": "counter.value = i",
    "get": "total = total + counter.get()",
    "plus": "total = total + counter.plus(i)",
    "inherited": "total = total + child.add(i % 5)",
}


def sources(n):
    for name, statement in CASES.items():
        yield name, CLASS + f"for i in range({n}):\n    {statement}\nprint(total, counter.value, child.value)\n"
    yield "objects", BASE.replace("range(50000)", f"range({n})")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--python", required=True)
    parser.add_argument("--baseline", required=True)
    parser.add_argument("--candidate", default=str(ROOT / "target/release/astra"))
    parser.add_argument("--runs", type=int, default=9)
    parser.add_argument("--iterations", type=int, default=1_000_000)
    parser.add_argument("--json", required=True, type=Path)
    args = parser.parse_args()
    if args.runs < 3 or args.iterations < 1:
        parser.error("need >=3 runs and positive iterations")
    engines = {"python": [args.python], "base": [args.baseline,"run"], "candidate": [args.candidate,"run"]}
    report = {"system": platform.system(), "arch": platform.machine(),
              "python": subprocess.check_output([args.python, "--version"], text=True).strip(),
              "iterations": args.iterations, "runs": args.runs, "cases": {}}
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "case.astra"
        for name, src in sources(args.iterations):
            path.write_text(src, encoding="utf-8")
            ref = None
            times = {k: [] for k in engines}
            order = list(engines)
            for i in range(args.runs + 1):
                for engine in order:
                    start = time.perf_counter_ns()
                    out = subprocess.check_output([*engines[engine], path], timeout=60)
                    elapsed = (time.perf_counter_ns() - start) / 1e6
                    if ref is None:
                        ref = out
                    if out != ref:
                        raise ValueError((name, engine, out, ref))
                    if i:
                        times[engine].append(round(elapsed, 3))
                order = order[1:] + order[:1]
            medians = {k: statistics.median(v) for k,v in times.items()}
            report["cases"][name] = {"stdout": ref.decode().strip(), "ms": times, "median_ms": medians}
            print(name, medians, flush=True)
    args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
