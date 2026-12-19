"""Compare retained data in fresh Linux processes with separate VmHWM sampling."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

from memory import peak

CASES = {
    "one_field": """class Item:
    def __init__(self, i):
        self.x = i
items = [Item(i) for i in range(40000)]
total = 0
for item in items:
    total += item.x
print(len(items), total)
""",
    "two_fields": """class Row:
    def __init__(self, i):
        self.x = i
        self.y = i * 2
items = [Row(i) for i in range(40000)]
total = 0
for item in items:
    total += item.x + item.y
print(len(items), total)
""",
    "two_keys": """items = [{"x": i, "y": i * 2} for i in range(40000)]
total = 0
for item in items:
    total += item["x"] + item["y"]
print(len(items), total)
""",
}


def measure(path, binaries, reference=None):
    expected = subprocess.check_output(["python3", reference or path], timeout=30)
    data = {}
    for metric, runs in (("ms", 15), ("KiB", 7)):
        samples = {key: [] for key in binaries}
        order = list(binaries)
        for i in range(runs + 1):
            for key in order:
                exe = binaries[key]
                if metric == "ms":
                    start = time.perf_counter_ns()
                    output = subprocess.check_output([exe, "run", path], timeout=30)
                    value = (time.perf_counter_ns() - start) / 1e6
                else:
                    value, output = peak(exe, path)
                if output != expected or value <= 0:
                    raise ValueError((path.name, key, metric, output, expected))
                if i:
                    samples[key].append(value)
            order.reverse()
        data[metric] = {key: {"samples": values, "median": statistics.median(values)}
                        for key, values in samples.items()}
    return dict(data, stdout=expected.decode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        result = {}
        for name, code in CASES.items():
            path = Path(folder, name + ".astra")
            path.write_text(code, encoding="utf-8")
            result[name] = measure(path, {k: v.resolve() for k, v in vars(args).items()})
        print(json.dumps(result, indent=2))
