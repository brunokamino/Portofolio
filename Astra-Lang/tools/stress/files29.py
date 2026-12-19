"""Linux. Run from Astra-Lang after cargo build --release --locked."""
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import sys

binary = Path("target/release/astra").resolve()
with TemporaryDirectory(dir=Path("target").resolve()) as directory:
    tmp = Path(directory)
    measure = tmp / "measure"
    subprocess.run(["cc", "-O2", "tools/stress/measure.c", "-o", measure], check=True)
    line = b"0123456789,1234.56,2026-12-19\n"
    case = tmp / "case.astra"

    def check(src, n, exe=binary, baseline=False):
        case.write_text('import csv\nimport io\n' + src + '\n', encoding="utf-8")
        result = subprocess.run([measure, exe, "run", case, "--allow-io"], cwd=tmp,
                                timeout=120, text=True, capture_output=True)
        print(exe.name, n, src.splitlines()[0], result.stdout.strip(), result.stderr.strip(), flush=True)
        if baseline:
            assert result.returncode and ("1 MiB" in result.stderr or "CSV field limit" in result.stderr)
        else:
            assert result.returncode == 0 and result.stdout.strip() == str(n)

    for rows in [90000, 1000000, 10000000, 40000000]:
        with (tmp / "data.csv").open("wb") as f:
            for _ in range(rows // 10000):
                f.write(line * 10000)
        print("bytes", (tmp / "data.csv").stat().st_size, flush=True)
        if rows == 90000:
            direct = 'print(len(csv.loads(io.read_text("data.csv"))))'
            if len(sys.argv) > 1:
                old = Path(sys.argv[1]).resolve()
                check(direct, rows, old, True)
                (tmp / "small.csv").write_bytes(b"x,y\n" * rows)
                check(direct.replace("data.csv", "small.csv"), rows, old, True)
            check(direct, rows)
        check('print(csv.count("data.csv"))', rows)
        check('''r = csv.open("data.csv")
n = 0
batch = csv.read_batch(r, 1000)
while len(batch) > 0:
    n = n + len(batch)
    batch = csv.read_batch(r, 1000)
csv.close(r)
print(n)''', rows)
