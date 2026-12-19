"""Linux matrix stress. Requires cc, rustc, a release Astra and NumPy on this driver."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
NUMPY = """
import numpy as np
import time
i,j=np.ogrid[:n,:n]
a=((i*3+j*7)%17-8).astype(np.float64)
b=((i*5+j*2)%19-9).astype(np.float64)
c=np.zeros_like(a)
t=time.perf_counter_ns()
np.matmul(a,b,out=c)
print('kernel_us='+str((time.perf_counter_ns()-t)//1000),file=__import__('sys').stderr)
for row in c.tolist():
    print(sum(row))
"""


def run(cmd, complete, threads=1):
    env = dict(os.environ, OPENBLAS_NUM_THREADS=str(threads), MKL_NUM_THREADS=str(threads),
               OMP_NUM_THREADS=str(threads), BLIS_NUM_THREADS=str(threads))
    env.pop("CHECK_ALL", None)
    if complete:
        env["CHECK_ALL"] = "1"
    res = subprocess.run(cmd, capture_output=True, text=True, timeout=90, env=env)
    if res.returncode:
        raise RuntimeError((cmd, res.stderr))
    data = {k:float(v) for k,v in re.findall(r"(\w+)=([\d.]+)",res.stderr)}
    if data["rss_kib"] <= 0:
        raise ValueError("missing RSS")
    lines = res.stdout.splitlines()
    if "kernel_us" not in data:
        data["kernel_us"] = round(float(lines.pop(0)),3)
    return [json.loads(row) for row in lines], data


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--python", required=True)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--sizes", type=int, nargs="+", default=[64,128,256])
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--astranum", action="store_true", help="include native dot and 1/4-thread matmul")
    args = ap.parse_args()
    if not 3 <= args.runs <= 50 or not all(1 <= n <= 512 for n in args.sizes):
        ap.error("use 3..50 runs and sizes in 1..512")
    apis = ["dot","astranum1","astranum4"] if args.astranum else []
    if apis and max(args.sizes)>316:
        ap.error("AstraNum full validation requires n² <= 100000 for tolist")
    import numpy
    report = {"system":platform.system(), "arch":platform.machine(), "numpy":numpy.__version__,
              "numpy_python":platform.python_version(),
              "python":subprocess.check_output([args.python,"--version"],text=True).strip(),
              "runs":args.runs, "matrices":{}}
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        exe = ROOT / "target/release/astra"
        launch = d / "measure"
        rust = d / "dense"
        subprocess.run(["cc","-O2",HERE/"measure.c","-o",launch],check=True)
        subprocess.run(["rustc","-O",HERE/"dense.rs","-o",rust],check=True)
        for n in args.sizes:
            results = report["matrices"][str(n)] = {}
            samples = {name:[] for name in ("python","scalar","transposed","vector","numpy","dense",*apis)}
            # One extra run validates every entry. Only checksums are printed when timed.
            for i in range(args.runs+1):
                for name in ["scalar","transposed","vector","numpy",*apis]:
                    if name.startswith("astranum"):
                        src = f"workers = {name[-1]}\n" + (HERE/"astranum.astra").read_text()
                    elif name == "dot":
                        src = "import astranum as an\n" + (HERE/"vector.astra").read_text().replace(
                            "sum(row .* b[j])", "an.dot(row, b[j])")
                    else:
                        src = NUMPY if name=="numpy" else (HERE/f"{name}.astra").read_text()
                    if not i:
                        src=src.replace("print(sum(row))","print(row)")
                    (d/name).with_suffix(".astra").write_text(f"n={n}\n"+src)
                cmds = {"python":[args.python,d/"scalar.astra"],
                        "scalar":[exe,"run",d/"scalar.astra","--stats"],
                        "transposed":[exe,"run",d/"transposed.astra","--stats"],
                        "vector":[exe,"run",d/"vector.astra","--stats"],
                        "numpy":[sys.executable,d/"numpy.astra"],
                        "dense":[rust,str(n)]}
                for name in apis:
                    cmds[name] = [exe,"run",d/f"{name}.astra","--stats"]
                order = list(cmds)
                offset = i%len(order)
                for name in order[offset:]+order[:offset]:
                    out, metrics = run([launch,*cmds[name]],not i)
                    if not i and name=="python":
                        if len(out)!=n or any(len(row)!=n for row in out):
                            raise ValueError("bad shape")
                        reference = out
                        sums = [sum(row) for row in reference]
                    if out != (sums if i else reference):
                        raise ValueError(f"mismatch {n} {name} {i}")
                    if i:
                        samples[name].append(metrics)
                print(n,i,flush=True)
            for name,rows in samples.items():
                results[name] = {"median":{k:statistics.median(x[k] for x in rows) for k in rows[0]},
                                 "samples":rows}
            args.json.write_text(json.dumps(report,indent=2)+"\n")


if __name__=="__main__":
    main()
