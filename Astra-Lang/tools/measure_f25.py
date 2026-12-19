"""Linux: verify outputs against CPython, alternate processes and sample VmHWM separately."""
import json
from pathlib import Path
import sys
import tempfile

from measure_f15 import measure

CASES = {
    "extrema": """values = [i%71 for i in range(80000)]
for _ in range(10):
    x = min(values) + max(values) + max(range(100000))
print(x)
""",
    "parallel": """parallel for i in range(100000):
    if i % 20000 == 0:
        print(i)
""",
    "regex": """import re
n = 0
for i in range(2000):
    if re.search("[a-z]+[0-9]+", "pedido125"):
        n += 1
print(n)
""",
    "median": """import statistics
values = [(i*7919)%99991 for i in range(50000)]
for i in range(12):
    x = statistics.median(values)
print(x == 49996.5)
""",
    "mean": """import statistics
for i in range(32):
    x = statistics.fmean(range(100000))
print(x == 49999.5)
""",
    "fsum": """import math
for i in range(32):
    x = math.fsum(range(100000))
print(x == 4999950000)
""",
    "list_mean": """import statistics
values = [i for i in range(80000)]
for i in range(24):
    x = statistics.mean(values)
print(x == 39999.5)
""",
    "sorted_median": """import statistics
for i in range(24):
    x = statistics.median(range(100000))
print(x == 49999.5)
""",
    "findall": """import re
for i in range(800):
    hits = re.findall("[0-9]+", "pedido125 lote227 e 98")
print(len(hits),hits[1])
""",
    "variance": """import statistics
for i in range(20):
    v = statistics.pvariance(range(50000))
print(v > 208333332, v < 208333334)
""",
    "csv_batch": """import csv
text = "1,2,3"
for i in range(500):
    text = text + "\\n1,2,3"
for i in range(40):
    rows = csv.loads(text)
print(len(rows), rows[500][2])
""",
    "json": """import json
for i in range(2500):
    x = json.loads('{"a":[1,2,3],"b":true}')
print(sum(x["a"]))
""",
    "csv": """import csv
for i in range(600):
    rows = csv.loads("a,b\\n1,2\\n")
print(rows[1][1])
""",
}
if __name__ == "__main__":
    binaries = dict(zip(["f20", "candidate"], map(Path.resolve, map(Path, sys.argv[1:3])), strict=True))
    results = {}
    with tempfile.TemporaryDirectory() as folder:
        for name in sys.argv[3:] or CASES:
            code = CASES[name]
            path = Path(folder, "case_" + name + ".astra")
            path.write_text(code, encoding="utf8")
            ref = path.with_suffix(".py")
            ref.write_text(code.replace("parallel for", "for").replace("csv.loads(text)", "list(csv.reader(text.splitlines()))").replace(
                'csv.loads("a,b\\n1,2\\n")', 'list(csv.reader(["a,b","1,2"]))'), encoding="utf8")
            results[name] = measure(path, binaries, reference=ref)
            print(name, [round(d['median'], 3) for k in ['ms','KiB']
                         for d in results[name][k].values()], file=sys.stderr)
    print(json.dumps(results, indent=2))
