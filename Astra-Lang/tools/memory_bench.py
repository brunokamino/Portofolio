"""Linux. Measure peak RSS (KiB), CPU and elapsed time (s) in separate processes."""
import json
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path


def cases():
    for mb in (1, 10, 100):
        yield f"ascii-{mb}MiB", "#" + "x" * (mb * 1024**2 - 1) + "\nprint(1)\n", "1"
    yield "parser", "x = 1 + 2 * 3\n" * 20000 + "print(x)\n", "7"
    yield "arrays", """import astranum as an
for i in range(1000):
    x = an.zeros(1, 60000)
print(an.sum(x))
""", "0.0"


def main():
    report = {}
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "case.astra"
        stats = Path(tmp) / "stats"
        for name, code, expected in cases():
            src.write_text(code, encoding="utf-8")
            samples = [[], []]
            for turn in range(5):
                for i in [turn % 2, 1 - turn % 2]:
                    out = subprocess.check_output(
                        ["/usr/bin/time", "-o", stats, "-f", "%M %U %S %e",
                         sys.argv[i + 1], "run", src], text=True, timeout=90)
                    if out.strip() != expected:
                        raise ValueError((name, out))
                    samples[i].append(list(map(float, stats.read_text().split())))
            report[name] = samples
            print("MEMORY", name, *[list(map(statistics.median, zip(*s))) for s in samples],
                  flush=True)
    Path("target/memory.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
