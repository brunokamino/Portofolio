#!/usr/bin/env python3
"""Compare identical programs, after checking exact stdout, on the same host.

Wall-clock process measurements include startup. No results are assumed.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[1]

def invoke(command: list[str]) -> tuple[bytes, bytes, float]:
    start = time.perf_counter()
    result = subprocess.run(command, cwd=root, capture_output=True, check=True, timeout=120)
    return result.stdout, result.stderr, time.perf_counter() - start

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--reference-only", action="store_true", help="check Python outputs only; no speed comparison")
    parser.add_argument("--json", type=Path, help="optional report output")
    args = parser.parse_args()
    if args.runs <= 0:
        parser.error("--runs must be positive")
    result = {"host": platform.platform(), "processor": platform.processor(), "python": sys.version,
              "runs": args.runs, "process_wall_time_includes_startup": True, "cases": []}
    if not args.reference_only:
        subprocess.run(["cargo", "build", "--release", "-p", "astra"], cwd=root, check=True)
        result["rustc"] = invoke(["rustc", "--version"])[0].decode().strip()
        target = Path(os.environ.get("CARGO_TARGET_DIR", str(root / "target")))
        if not target.is_absolute():
            target = root / target
        astra = str(target / "release" / ("astra.exe" if os.name == "nt" else "astra"))
    for source in sorted((root / "benchmarks").glob("*.astra")):
        expected, _, _ = invoke([sys.executable, str(source)])
        case = {"name": source.stem, "expected_stdout": expected.decode()}
        if not args.reference_only:
            # Verify both implementations after an untimed warm-up.
            actual, stats, _ = invoke([astra, "run", str(source), "--stats"])
            if actual != expected:
                raise ValueError(f"{source.name}: stdout mismatch {actual!r} != {expected!r}")
            case["astra_stats"] = stats.decode().strip()
            timings = {"astra": [], "python": []}
            commands = {"astra": [astra, "run", str(source)], "python": [sys.executable, str(source)]}
            for i in range(args.runs):
                for name in (("astra", "python") if i % 2 == 0 else ("python", "astra")):
                    output, _, duration = invoke(commands[name])
                    if output != expected:
                        raise ValueError(f"{source.name}: {name} output mismatch during measured run")
                    timings[name].append(duration)
            case["seconds"] = {name: {"median": statistics.median(values), "min": min(values), "samples": values}
                               for name, values in timings.items()}
            case["python_over_astra_median"] = (case["seconds"]["python"]["median"] /
                                               case["seconds"]["astra"]["median"])
        result["cases"].append(case)
    if args.reference_only:
        result["note"] = "Python outputs only; no Astra executable or performance comparison."
    rendered = json.dumps(result, indent=2, ensure_ascii=False)
    print(rendered)
    if args.json:
        args.json.write_text(rendered + "\n", encoding="utf-8")
if __name__ == "__main__":
    main()
