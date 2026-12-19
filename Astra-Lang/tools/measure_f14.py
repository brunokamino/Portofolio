"""Same-input A/B comparisons for the F14 data and object workflows."""
from pathlib import Path
import json
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
VM = ROOT / "target/release/astra"
RUNS = 11
rows = 'rows = [{"grupo":i % 20,"valor":i % 79} for i in range(20000)]\n'
loop = """totals = {}
for item in rows:
    k = item["grupo"]
    v = item["valor"]
    if v > 0:
        totals[k] = totals.get(k,0) + v
print(len(totals),totals[7],sum(totals.values()))
"""
query = """result = from rows where valor > 0 group by grupo select grupo, sum(valor) as total
totals = {r["grupo"]:r["total"] for r in result}
print(len(totals),totals[7],sum(totals.values()))
"""
objects = """class Base:
    def amount(self, x):
        return x + 1
class Child(Base):
    def amount(self, x):
        return super().amount(x) * 2
obj = Child()
total = 0
for i in range(20000):
    total += obj.amount(i)
print(total)
"""
cases = {
    "group_20000": (rows + query, rows + loop, rows + loop),
    "vector_50000": ("a=[i for i in range(50000)]\nprint(sum(a .* 3))",
                     "a=[i for i in range(50000)]\nprint(sum([x*3 for x in a]))",
                     "a=[i for i in range(50000)]\nprint(sum([x*3 for x in a]))"),
    "super_20000": (objects, objects, objects),
    "parallel_1000": ("parallel for i in range(1000):\n    print(i*i)",
                      "for i in range(1000):\n    print(i*i)",
                      "for i in range(1000):\n    print(i*i)"),
}


def measure(folder, sources):
    commands = {}
    for name, source in zip(("astra", "alternative", "python"), sources):
        path = folder / (name + ".astra")
        path.write_text(source, encoding="utf-8")
        commands[name] = [sys.executable, path] if name == "python" else [VM, "run", path]
    commands["generic"] = commands["astra"] + ["--no-specialize"]
    expected = subprocess.check_output(commands["python"], timeout=30)
    samples = {name: [] for name in commands}
    names = list(commands)
    for n in range(RUNS + 1):
        for name in names:
            t = time.perf_counter_ns()
            actual = subprocess.check_output(commands[name], timeout=30)
            elapsed = (time.perf_counter_ns() - t) / 1e6
            if actual != expected:
                raise RuntimeError(f"output mismatch in {name}")
            if n:
                samples[name].append(elapsed)
        names = names[1:] + names[:1]
    stats = subprocess.run(commands["astra"] + ["--stats"], capture_output=True, check=True,
                           timeout=30).stderr.decode().strip()
    return {"samples_ms": samples, "stdout_bytes": len(expected), "stats": stats,
            "median_ms": {k: statistics.median(v) for k, v in samples.items()}}


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps({k: measure(Path(tmp), case) for k, case in cases.items()}, indent=2))
