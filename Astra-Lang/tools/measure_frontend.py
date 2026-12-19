"""Compare complete check commands including startup, and verify compiled programs."""
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def measure(source, binaries):
    results = {}
    for i, exe in enumerate(binaries):
        subprocess.run([exe, "build", source], stdout=subprocess.DEVNULL, check=True)
        image = source.with_suffix(".astc")
        result = subprocess.check_output([exe, "run", image], timeout=30)
        if result != subprocess.check_output([sys.executable, source], timeout=30):
            raise ValueError(source.name)
        results[("baseline", "candidate")[i]] = dict(bytes=image.stat().st_size, ms=[])
    for i in range(32):
        for j in (i % 2, 1 - i % 2):
            start = time.perf_counter_ns()
            subprocess.check_output([binaries[j], "check", source], timeout=30)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            if i:
                results[("baseline", "candidate")[j]]["ms"].append(elapsed)
    for entry in results.values():
        entry["median_ms"] = statistics.median(entry["ms"])
    return results


if __name__ == "__main__":
    old, new = sys.argv[1:]
    cases = {"fields": "class X:\n    pass\nx=X()\nx.n=0\n" + "x.n=x.n+1\n"*3000 + "print(x.n)",
             "names": "".join(f"item{i}={i}\n" for i in range(4000)) + "print(item3999)",
             "strings": "d={'total':0}\n" + "d['total']=d['total']+1\n"*2500 + "print(d['total'])"}
    with tempfile.TemporaryDirectory() as temp:
        report = {}
        for name, src in cases.items():
            file = Path(temp, name + ".astra")
            file.write_text(src, encoding="utf-8")
            report[name] = measure(file, (old, new))
        print(json.dumps(report, indent=2))
