"""Compare the F19 and F20 check commands on identical branch-heavy input."""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time


def measure(path, binaries, flags):
    samples = [[], []]
    for i in range(34):
        for j in (i % 2, 1 - i % 2):
            start = time.perf_counter_ns()
            subprocess.run([binaries[j], "check", path, *flags],
                           stdout=subprocess.DEVNULL, check=True)
            if i >= 2:
                samples[j].append((time.perf_counter_ns() - start) / 1e6)
    return {name: {"median_ms": statistics.median(row), "ms": row}
            for name, row in zip(["baseline", "candidate"], samples)}


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("python tools/measure_flow.py baseline candidate")
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "branches.astra"
        path.write_text("flag=True\n" + "".join(
            f"if flag:\n    n={i}\nelse:\n    n=0\n"
            "value:int=n\n"
            for i in range(1500)), encoding="utf-8")
        print(json.dumps({mode: measure(path, sys.argv[1:], flags)
                          for mode, flags in [("dynamic", []), ("typed", ["--types"])]},
                         indent=2))
