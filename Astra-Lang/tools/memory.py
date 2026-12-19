"""Linux VmHWM sampler. Run separately from timed comparisons."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess

root = Path(__file__).resolve().parents[1]


def peak(executable, source):
    with subprocess.Popen([executable, "run", source], stdout=subprocess.PIPE) as p:
        status = Path(f"/proc/{p.pid}/status")
        observed = 0
        while p.poll() is None:
            try:
                for line in status.read_text().splitlines():
                    if line.startswith("VmHWM:"):
                        observed = max(observed, int(line.split()[1]))
            except (FileNotFoundError, ProcessLookupError):
                break
        output = p.communicate()[0]
        if p.returncode:
            raise RuntimeError(source.name)
    return observed, output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    result = {}
    for path in sorted((root / "benchmarks").glob("*.astra")):
        expected = subprocess.check_output(["python3", path])
        samples = []
        for _ in range(7):
            kib, actual = peak(args.executable.resolve(), path)
            if actual != expected:
                raise ValueError(path.name)
            if kib:
                samples.append(kib)
        result[path.stem] = {"samples_KiB": samples, "median_KiB": statistics.median(samples) if samples else None}
    print(json.dumps(result, indent=2))
