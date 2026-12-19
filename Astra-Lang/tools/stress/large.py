"""Larger, bounded-memory matmul comparison without converting matrices to lists."""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

from matrix import HERE, ROOT, run

ASTRA = """
import astranum as an
import time
x = an.array([[(i%5-2)*1.0] for i in range(n)])
y = an.array([(i%7-3)*1.0 for i in range(n)])
a = x .+ y
b = an.array([[(i%11-5)*1.0] for i in range(n)]) .+ an.array([(i%13-6)*1.0 for i in range(n)])
start = time.perf_counter()
c = an.matmul(a,b,workers)
print((time.perf_counter()-start)*1000000)
print(an.sum(c))
for i in range(31):
    print(an.get(c,(i*43)%n,(i*97)%n))
"""

NUMPY = """
import numpy as np
import time
i,j=np.ogrid[:n,:n]
a=((i%5-2)+(j%7-3)).astype(np.float64)
b=((i%11-5)+(j%13-6)).astype(np.float64)
start=time.perf_counter()
c=a@b
print((time.perf_counter()-start)*1000000)
print(c.sum())
for i in range(31):
    print(c[(i*43)%n,(i*97)%n])
"""


def main():
    report = {}
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        launcher = work / "measure"
        subprocess.run(["cc", "-O2", HERE/"measure.c", "-o", launcher], check=True)
        for n in [512, 1024]:
            commands = {}
            for threads in [0, 1, 4]:
                name = f"astranum{threads}" if threads else "numpy"
                src = work / f"{name}.astra"
                src.write_text(f"n={n}\nworkers={threads}\n" + (ASTRA if threads else NUMPY))
                # Three full buffers and six extra vectors for the broadcast inputs.
                cmd = [ROOT/"target/release/astra", "run", src, "--stats",
                       "--max-array-bytes", str(8*(3*n*n+6*n))]
                commands[name] = [launcher, *(cmd if threads else [sys.executable,src])]
            commands["numpy4"] = commands["numpy"]
            order = list(commands)
            samples = {key: [] for key in order}
            ref = None
            for i in range(9):
                for key in order:
                    out, metrics = run(commands[key], False, 4 if key=="numpy4" else 1)
                    if ref is None:
                        ref = out
                    if len(out) != 32 or out != ref:
                        raise ValueError((n, key, out, ref))
                    if i:
                        samples[key].append(metrics)
                order = order[1:] + order[:1]
            report[n] = {}
            for key, data in samples.items():
                med = {k:statistics.median(row[k] for row in data) for k in data[0]}
                report[n][key] = {"median":med, "samples":data}
    print(json.dumps(report, indent=2))


if __name__=="__main__":
    main()
