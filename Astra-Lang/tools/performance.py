"""Interleave two Astra builds, CPython and native Rust on one Linux host."""
import json
import platform
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

from native_bench import CASES, ROOT, execute, source


def main():
    batches = sys.argv[3:] == ["--batches"]
    base, candidate = map(Path, sys.argv[1:3] if batches else sys.argv[1:])
    result = dict(cpu=next(line.split(":", 1)[1].strip() for line in
                           Path("/proc/cpuinfo").read_text().splitlines()
                           if line.startswith("model name")),
                  platform=platform.platform(), python=sys.version,
                  rust=subprocess.check_output(["rustc", "-V"], text=True).strip(),
                  cases=[])
    with tempfile.TemporaryDirectory() as tmp:
        program = Path(tmp) / "test.astra"
        native = Path(tmp) / "native"
        subprocess.run(["rustc", "--edition=2021", "-O", "-C", "overflow-checks=yes",
                        ROOT / "benchmarks/native.rs", "-o", native], check=True)
        sizes = [(10**6, 5), (10**7, 7), (10**8, 3)]
        for size, runs in ([(10**7, 7)] if batches else sizes):
            cases = CASES if size < 10**8 else ("arithmetic", "local", "calls", "multi")
            for name in (("collections", "objects") if batches else cases):
                program.write_text(source(name, size))
                py = program
                if name == "dense":
                    py = Path(tmp) / "vectors.py"
                    py.write_text("a = [0.0]*1000\nb = [1.0]*1000\n"
                                  f"for i in range({size//1000}):\n"
                                  "    a = [x+y for x,y in zip(a,b)]\nprint(sum(a))\n")
                cmds = [[base, "run", program], [candidate, "run", program] + ([] if batches else ["--jit"]),
                        [sys.executable, "-B", py], [native, name, str(size)]]
                check = subprocess.run(cmds[1]+["--stats"], capture_output=True,
                                       timeout=90, check=True)
                info = dict(item.split("=") for item in check.stderr.decode().split() if "=" in item)
                iterations = int(info.get("jit_iterations", 0))
                if name in ("calls", "multi") and not iterations:
                    raise ValueError((name, info))
                samples = [[], [], [], []]
                for turn in range(-1, runs):
                    for index in range(4):
                        k = (turn + index) % 4
                        output, ms = execute(cmds[k])
                        if output != check.stdout:
                            raise ValueError((size, name, k, output, check.stdout))
                        if turn >= 0:
                            samples[k].append(round(ms, 6))
                print("RESULT", name, size, *[round(statistics.median(x), 4) for x in samples],
                      "native_iterations", iterations, flush=True)
                result["cases"].append(dict(name=name, size=size, output=check.stdout.decode(),
                                            jit_iterations=iterations, baseline=samples[0],
                                            candidate=samples[1], python=samples[2], rust=samples[3]))
                (ROOT / "target/performance.json").write_text(json.dumps(result, indent=2)+"\n")


if __name__ == "__main__":
    main()
