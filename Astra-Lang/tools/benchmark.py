#!/usr/bin/env python3
"""Compare identical programs, after checking text stdout with normalized line endings, on the same host.

Wall-clock process measurements include startup. No results are assumed.
"""
import argparse
import json
import math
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
    elapsed = time.perf_counter() - start
    # Python print on Windows uses CRLF while Astra emits LF on all hosts.
    return result.stdout.replace(b"\r\n", b"\n"), result.stderr, elapsed

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--reference-only", action="store_true", help="check Python outputs only; no speed comparison")
    parser.add_argument("--json", type=Path, help="optional report output")
    parser.add_argument("--python-exe", default=sys.executable, help="reference Python executable (CPython, PyPy, etc.)")
    parser.add_argument("--baseline-exe", type=Path, help="previous Astra release built on this host")
    parser.add_argument("--max-regression-pct", type=float, default=5.0,
                        help="fail when any candidate median exceeds baseline by this percentage")
    parser.add_argument("--generic", action="store_true", help="also measure the same binary with specialization disabled")
    parser.add_argument("--skip-build", action="store_true", help="use an existing release candidate binary")
    args = parser.parse_args()
    if args.runs <= 0:
        parser.error("--runs must be positive")
    if not math.isfinite(args.max_regression_pct) or args.max_regression_pct < 0:
        parser.error("--max-regression-pct must be non-negative")
    if args.baseline_exe and args.runs < 5:
        parser.error("baseline comparisons require at least five samples")
    if args.reference_only and (args.baseline_exe or args.skip_build):
        parser.error("--reference-only is incompatible with native executable options")
    python_version = invoke([args.python_exe, "-c", "import sys; print(sys.version)"])[0].decode().strip()
    result = {"host": platform.platform(), "processor": platform.processor(), "python": python_version,
              "runs": args.runs, "process_wall_time_includes_startup": True, "cases": []}
    if not args.reference_only:
        if not args.skip_build:
            subprocess.run(["cargo", "build", "--release", "-p", "astra"], cwd=root, check=True)
        result["rustc"] = invoke(["rustc", "--version"])[0].decode().strip()
        target = Path(os.environ.get("CARGO_TARGET_DIR", str(root / "target")))
        if not target.is_absolute():
            target = root / target
        astra = str(target / "release" / ("astra.exe" if os.name == "nt" else "astra"))
        if args.baseline_exe:
            baseline = str(args.baseline_exe.resolve())
            result["baseline_exe"] = baseline
            result["max_regression_pct"] = args.max_regression_pct
    regressions = []
    for source in sorted((root / "benchmarks").glob("*.astra")):
        expected, _, _ = invoke([args.python_exe, str(source)])
        case = {"name": source.stem, "expected_stdout": expected.decode()}
        if not args.reference_only:
            # Verify both implementations after an untimed warm-up.
            actual, stats, _ = invoke([astra, "run", str(source), "--stats"])
            if actual != expected:
                raise ValueError(f"{source.name}: stdout mismatch {actual!r} != {expected!r}")
            case["astra_stats"] = stats.decode().strip()
            commands = {"astra": [astra, "run", str(source)], "python": [args.python_exe, str(source)]}
            if args.generic:
                commands["generic"] = [astra, "run", str(source), "--no-specialize"]
            if args.baseline_exe:
                commands["baseline"] = [baseline, "run", str(source)]
                base_output, _, _ = invoke(commands["baseline"])
                if base_output != expected:
                    raise ValueError(f"{source.name}: baseline stdout mismatch")
            timings = {name: [] for name in commands}
            names = list(commands)
            for i in range(args.runs):
                offset = i % len(names)
                for name in names[offset:] + names[:offset]:
                    output, _, duration = invoke(commands[name])
                    if output != expected:
                        raise ValueError(f"{source.name}: {name} output mismatch during measured run")
                    timings[name].append(duration)
            case["seconds"] = {name: {"median": statistics.median(values), "min": min(values), "max": max(values), "samples": values}
                               for name, values in timings.items()}
            case["python_over_astra_median"] = (case["seconds"]["python"]["median"] /
                                               case["seconds"]["astra"]["median"])
            if args.baseline_exe:
                old = case["seconds"]["baseline"]["median"]
                new = case["seconds"]["astra"]["median"]
                case["relative_to_baseline_pct"] = 100 * (new / old - 1)
                if case["relative_to_baseline_pct"] > args.max_regression_pct:
                    regressions.append(source.stem)
        result["cases"].append(case)
    if args.reference_only:
        result["note"] = "Python outputs only; no Astra executable or performance comparison."
    if args.baseline_exe:
        result["regressions"] = regressions
        result["gate_passed"] = not regressions
    rendered = json.dumps(result, indent=2, ensure_ascii=False)
    print(rendered)
    if args.json:
        args.json.write_text(rendered + "\n", encoding="utf-8")
    if regressions:
        print(f"Regression gate failed: {', '.join(regressions)}", file=sys.stderr)
        return 1
    return 0
if __name__ == "__main__":
    raise SystemExit(main())
