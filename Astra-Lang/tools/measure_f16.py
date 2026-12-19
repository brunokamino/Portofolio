"""Measure Astra queries on Linux, separately sampling wall time and VmHWM."""
import argparse
import json
from pathlib import Path
import tempfile

from measure_f15 import measure

ROWS = 'rows = [{"n":i, "v":i%71} for i in range(40000)]\n'
CASES = {
    "projection": ("from rows select n, v", '[{"n":i,"v":i%71} for i in range(40000)]'),
    "filtered": ("from rows where v > 35 select n, v", '[r for r in rows if r["v"]>35]'),
    "ordered": ("from rows order by v desc select n, v",
                'sorted(rows, key=lambda r:r["v"], reverse=True)'),
    "grouped": ("from rows group by v select v, sum(n) as n",
                '[{"v":i,"n":sum(range(i,40000,71))} for i in range(71)]'),
}
OUTPUT = """
print(len(result),result[0]["n"],result[-1]["n"])
print(sum([x["n"] for x in result]),sum([x["v"] for x in result]))
"""

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    binaries = {k: v.resolve() for k, v in vars(args).items()}
    with tempfile.TemporaryDirectory() as folder:
        results = {}
        for name, (query, equivalent) in CASES.items():
            path = Path(folder, name + ".astra")
            ref = path.with_suffix(".py")
            path.write_text(ROWS + "result = " + query + OUTPUT, encoding="utf-8")
            ref.write_text(ROWS + "result = " + equivalent + OUTPUT, encoding="utf-8")
            results[name] = measure(path, binaries, reference=ref)
        print(json.dumps(results, indent=2))
