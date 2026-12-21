#!/usr/bin/env python3
"""Verify and compare SQLite batches and stable joins in fresh Astra processes.

Example (after building both executables in release mode):
  python tools/benchmark_data_db.py --baseline-exe /path/to/previous/astra --build-profile release \
      --json validation/data-db-batches/benchmark.json

Every insertion variant uses ONE transaction, including the individual-execute
baseline. All join pairs are checked against the deterministic fixture before a
sample is accepted. This optional benchmark is not part of the default CI gate.
"""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
NAMES = ["ADM", "BPG", "Cont1", "ação_日本"]
NOTE = "pago✓"
BATCH_SIZES = (100, 1000)
TIMING_KEYS = (
    "operation_seconds", "setup_seconds", "validation_seconds", "script_seconds",
)


def database_expected(size: int) -> dict:
    rows = [[i, NAMES[i % 4], (i % 101 - 50) * 137,
             None if i % 7 == 0 else NOTE] for i in range(size)]
    groups = []
    for name in sorted(set(row[1] for row in rows)):
        selected = [row for row in rows if row[1] == name]
        groups.append([name, len(selected), sum(row[2] for row in selected)])
    return {
        "summary": [size, sum(row[2] for row in rows),
                    sum(row[0] * row[2] for row in rows),
                    sum(row[3] is None for row in rows),
                    sum(row[3] == NOTE for row in rows)],
        "groups": groups,
        "samples": [rows[i] for i in sorted({0, size // 2, size - 1})],
    }


def database_source(size: int, database: str, batch_size: int | None) -> str:
    if batch_size is None:
        operation = "for row in rows:\n    db.execute(c, statement, row)"
    else:
        operation = (f"for first in range(0, {size}, {batch_size}):\n"
                     f"    db.executemany(c, statement, rows[first:first+{batch_size}])")
    return f'''import sqlite3 as db
import time
import json
started = time.perf_counter()
names = {json.dumps(NAMES, ensure_ascii=False)}
rows = []
for i in range({size}):
    note = {json.dumps(NOTE, ensure_ascii=False)}
    if i % 7 == 0:
        note = None
    append(rows, [i, names[i % 4], (i % 101 - 50) * 137, note])
c = db.connect({json.dumps(database)})
db.execute(c, "CREATE TABLE payments (id INTEGER PRIMARY KEY, carteira TEXT NOT NULL, cents INTEGER NOT NULL, note TEXT)")
statement = "INSERT INTO payments VALUES (?, ?, ?, ?)"
operation_started = time.perf_counter()
db.begin(c)
{operation}
db.commit(c)
operation_finished = time.perf_counter()
summary = db.query(c, "SELECT COUNT(*), COALESCE(SUM(cents), 0), COALESCE(SUM(id*cents), 0), SUM(CASE WHEN note IS NULL THEN 1 ELSE 0 END), SUM(CASE WHEN note = ? THEN 1 ELSE 0 END) FROM payments", [{json.dumps(NOTE, ensure_ascii=False)}])[0]
groups = db.query(c, "SELECT carteira, COUNT(*), SUM(cents) FROM payments GROUP BY carteira ORDER BY carteira")
samples = db.query(c, "SELECT id, carteira, cents, note FROM payments WHERE id IN (0, ?, ?) ORDER BY id", [{size // 2}, {size - 1}])
sqlite_version = db.version()
db.close(c)
finished = time.perf_counter()
print(json.dumps({{"result": {{"summary": summary, "groups": groups, "samples": samples}}, "sqlite_version": sqlite_version, "operation_seconds": operation_finished-operation_started, "setup_seconds": operation_started-started, "validation_seconds": finished-operation_finished, "script_seconds": finished-started}}))
'''


def join_expected(size: int, width: int, how: str) -> list[int]:
    count = left_sum = right_sum = ordered_sum = unmatched = 0
    for left in range(size):
        matches = [] if left % 17 == 0 else [
            right for right in range((left // width) * width,
                                     min((left // width + 1) * width, size))
            if right % 19 != 0
        ]
        if not matches and how == "left":
            matches = [-1]
        for right in matches:
            count += 1
            left_sum += left
            right_sum += right
            ordered_sum += count * ((left + 1) * 17 + (right + 2) * 31)
            unmatched += right == -1
    return [count, left_sum, right_sum, ordered_sum, unmatched]


def join_source(size: int, width: int, how: str) -> str:
    return f'''from astra.data import join
import time
import json
started = time.perf_counter()
left = []
right = []
for i in range({size}):
    left_key = i // {width}
    right_key = i // {width}
    if i % 17 == 0:
        left_key = None
    if i % 19 == 0:
        right_key = None
    append(left, {{"seq": i, "key": left_key}})
    append(right, {{"seq": i, "key": right_key}})
operation_started = time.perf_counter()
pairs = join(left, right, "key", "key", "{how}", 100000)
operation_finished = time.perf_counter()
position = 0
left_sum = 0
right_sum = 0
ordered_sum = 0
unmatched = 0
# Validate EVERY pair, including encounter order, with the fixture's arithmetic
# oracle. This oracle does not use another join, dictionary index or pair sum.
for i in range({size}):
    found = False
    if i % 17 != 0:
        for j in range((i // {width}) * {width}, min((i // {width} + 1) * {width}, {size})):
            if j % 19 != 0:
                if position >= len(pairs):
                    raise ValueError("join omitted a pair")
                pair = pairs[position]
                if pair["right"] == None or pair["left"]["seq"] != i or pair["right"]["seq"] != j:
                    raise ValueError("join pair or order differs from fixture")
                position += 1
                left_sum += i
                right_sum += j
                ordered_sum += position * ((i + 1) * 17 + (j + 2) * 31)
                found = True
    if not found and "{how}" == "left":
        if position >= len(pairs):
            raise ValueError("left join omitted an unmatched row")
        pair = pairs[position]
        if pair["left"]["seq"] != i or pair["right"] != None:
            raise ValueError("left join unmatched row differs from fixture")
        position += 1
        left_sum += i
        right_sum -= 1
        ordered_sum += position * ((i + 1) * 17 + 31)
        unmatched += 1
if position != len(pairs):
    raise ValueError("join returned extra pairs")
finished = time.perf_counter()
print(json.dumps({{"result": [position, left_sum, right_sum, ordered_sum, unmatched], "operation_seconds": operation_finished-operation_started, "setup_seconds": operation_started-started, "validation_seconds": finished-operation_finished, "script_seconds": finished-started}}))
'''


def prepare_measure(folder: Path) -> tuple[Path | None, dict]:
    if sys.platform != "linux":
        return None, {"available": False, "reason": "wait4 launcher is Linux-only"}
    compiler = next((path for name in ("cc", "gcc", "clang")
                     if (path := shutil.which(name))), None)
    if compiler is None:
        return None, {"available": False, "reason": "no C compiler available"}
    launcher = folder / "measure"
    try:
        result = subprocess.run(
            [compiler, "-O2", str(ROOT / "tools/stress/measure.c"), "-o", str(launcher)],
            capture_output=True, text=True, timeout=30,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return None, {"available": False, "reason": str(error)}
    if result.returncode:
        return None, {"available": False, "reason": result.stderr[-4000:]}
    return launcher, {
        "available": True, "method": "Linux wait4/rusage in tools/stress/measure.c",
        "compiler": compiler, "rss_unit": "KiB", "cpu_unit": "seconds",
        "scope": "whole child process; Python driver excluded",
    }


def describe_executable(path: Path) -> dict:
    result = subprocess.run([str(path), "--version"], capture_output=True,
                            text=True, check=True, timeout=15)
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return {"path": str(path), "version": result.stdout.strip(), "sha256": digest}


def observed_command(command: list[str]) -> str | None:
    if shutil.which(command[0]) is None:
        return None
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=10)
        return result.stdout.strip() if result.returncode == 0 else None
    except (OSError, subprocess.SubprocessError):
        return None


def invoke(executable: Path, program: Path, flags: list[str], expected: object,
           timeout: float, launcher: Path | None) -> tuple[dict, str | None]:
    command = [str(executable), "run", str(program), "--stats", *flags]
    if launcher is not None:
        command.insert(0, str(launcher))
    started = time.perf_counter()
    with subprocess.Popen(command, cwd=program.parent, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True, encoding="utf-8",
                          start_new_session=os.name == "posix") as process:
        try:
            stdout, stderr = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired as error:
            # The Linux launcher forks Astra; terminate its entire group so a
            # timed-out sample cannot contaminate the remaining measurements.
            if os.name == "posix":
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            else:
                process.kill()
            process.communicate()
            raise RuntimeError(f"sample exceeded {timeout} seconds") from error
    wall = time.perf_counter() - started
    if process.returncode:
        raise RuntimeError(f"{executable.name} exited {process.returncode}: {stderr[-8000:]}")
    payload = json.loads(stdout)
    if payload.get("result") != expected:
        raise ValueError(f"incorrect output: {payload.get('result')!r} != {expected!r}")
    sample = {key: float(payload[key]) for key in TIMING_KEYS}
    if any(not math.isfinite(value) or value < 0 for value in sample.values()):
        raise ValueError("invalid native timing measurement")
    sample["process_wall_seconds"] = wall
    stats_line = next((line for line in reversed(stderr.splitlines())
                       if line.startswith("instructions=")), None)
    if stats_line is None:
        raise ValueError("VM did not report --stats")
    sample["vm_stats"] = {key: int(value) for key, value in
                          re.findall(r"([a-z_]+)=([0-9]+)", stats_line)}
    measured = re.search(r"wall_ms=([\d.]+) cpu_ms=([\d.]+) rss_kib=(\d+)"
                         r" minor_faults=(\d+) major_faults=(\d+)", stderr)
    if launcher is not None and measured is None:
        raise ValueError("memory launcher did not report measurements")
    if measured:
        sample.update(child_wall_seconds=float(measured[1]) / 1000,
                      cpu_seconds=float(measured[2]) / 1000, rss_kib=int(measured[3]),
                      minor_faults=int(measured[4]), major_faults=int(measured[5]))
    sample["startup_shutdown_seconds"] = (
        sample.get("child_wall_seconds", wall) - sample["script_seconds"]
    )
    return sample, payload.get("sqlite_version")


def distribution(values: list[float | int]) -> dict:
    return {"median": statistics.median(values), "min": min(values), "max": max(values)}


def summarize(samples: list[dict]) -> dict:
    result = {key: distribution([sample[key] for sample in samples])
              for key in samples[0] if key != "vm_stats"}
    result["vm_stats"] = {
        key: distribution([sample["vm_stats"][key] for sample in samples])
        for key in samples[0]["vm_stats"]
    }
    return result


def run_case(case: dict, variants: dict, folder: Path, executables: dict[str, Path],
             runs: int, timeout: float, launcher: Path | None) -> None:
    case["variants"] = {name: {**definition, "samples": []}
                        for name, definition in variants.items()}
    names = list(variants)
    for iteration in range(-1, runs):
        offset = max(iteration, 0) % len(names)
        for name in names[offset:] + names[:offset]:
            variant = case["variants"][name]
            prefix = f"{case['name']}-{name}-{iteration}"
            database = folder / (prefix + ".db")
            program = folder / (prefix + ".astra")
            flags = []
            if case["kind"] == "sqlite":
                flags = ["--allow-db"]
                if case["storage"] == "file":
                    flags.append("--allow-io")
                source = database_source(case["rows"],
                                         str(database) if case["storage"] == "file" else ":memory:",
                                         variant["batch_size"])
            else:
                source = join_source(case["rows_per_side"], case["key_width"], case["how"])
            program.write_text(source, encoding="utf-8")
            try:
                sample, sqlite_version = invoke(executables[variant["executable"]], program,
                                                flags, case["expected"], timeout, launcher)
                if sqlite_version is not None:
                    variant["sqlite_version"] = sqlite_version
                if iteration >= 0:
                    variant["samples"].append(sample)
            except Exception as error:
                raise RuntimeError(f"{case['name']} / {name} / sample {iteration}: {error}") from error
            finally:
                program.unlink(missing_ok=True)
                for suffix in ("", "-journal", "-wal", "-shm"):
                    Path(str(database) + suffix).unlink(missing_ok=True)
    for variant in case["variants"].values():
        variant["summary"] = summarize(variant["samples"])
    case["speedups"] = {}
    references = [name for name in names if name in ("baseline_loop", "candidate_loop", "baseline_wrapper")]
    targets = [name for name in names if name.startswith("candidate_")]
    for reference in references:
        for target in targets:
            if reference == target:
                continue
            ratio = {}
            for metric in ("operation_seconds", "process_wall_seconds"):
                old = case["variants"][reference]["summary"][metric]["median"]
                new = case["variants"][target]["summary"][metric]["median"]
                ratio[metric] = old / new if new else None
            case["speedups"][f"{reference}_over_{target}"] = ratio
    case["status"] = "passed"


def save_report(report: dict, destination: Path | None) -> None:
    if destination is not None:
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate-exe", type=Path,
                        default=ROOT / "target/release" / ("astra.exe" if sys.platform == "win32" else "astra"))
    parser.add_argument("--baseline-exe", type=Path, help="previous release executable; never rebuilt implicitly")
    parser.add_argument("--build-profile", choices=("release", "debug", "unspecified"), default="unspecified",
                        help="caller-confirmed profile of BOTH executables; not inferred from their bytes")
    parser.add_argument("--baseline-revision", help="caller-provided source revision label")
    parser.add_argument("--baseline-note", help="caller-provided provenance or equivalence qualification")
    parser.add_argument("--candidate-revision", help="caller-provided revision label; identify uncommitted builds explicitly")
    parser.add_argument("--work-dir", type=Path, default=ROOT / "target",
                        help="parent for temporary programs/databases; default: repository target directory")
    parser.add_argument("--sizes", nargs="+", type=int, default=[1000, 10000],
                        help="rows per table/join side; 1..50000 (duplicates remain below 100000 pairs)")
    parser.add_argument("--runs", type=int, default=5, help="measured samples after one warm-up per variant; at least 5")
    parser.add_argument("--timeout", type=float, default=120, help="seconds allowed for each child process")
    parser.add_argument("--only", choices=("all", "db", "join"), default="all")
    parser.add_argument("--json", type=Path, help="write full results and failure details; checkpoint after each case")
    args = parser.parse_args()
    if args.runs < 5:
        parser.error("--runs must be at least 5")
    if not args.sizes or any(size < 1 or size > 50000 for size in args.sizes):
        parser.error("--sizes must be between 1 and 50000")
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("--timeout must be positive and finite")
    sizes = list(dict.fromkeys(args.sizes))
    executables = {"candidate": args.candidate_exe.resolve()}
    if args.baseline_exe is not None:
        executables["baseline"] = args.baseline_exe.resolve()
    for name, executable in executables.items():
        if not executable.is_file():
            parser.error(f"{name} executable not found: {executable}")
    report = {
        "schema_version": 1, "status": "running", "started_at_utc": datetime.now(timezone.utc).isoformat(),
        "host": {"platform": platform.platform(), "machine": platform.machine(), "python": sys.version},
        "build": {"profile": args.build_profile, "profile_source": "caller-provided label",
                  "baseline_revision": args.baseline_revision, "candidate_revision": args.candidate_revision,
                  "baseline_note": args.baseline_note,
                  "revision_source": "caller-provided labels; binary SHA-256 identifies the exact measured artifacts",
                  "rustc_observed_on_path": observed_command(["rustc", "--version"]),
                  "toolchain_note": "observed at benchmark time; compiler provenance must be confirmed by build logs"},
        "config": {"sizes": sizes, "runs": args.runs, "warmups": 1, "batch_sizes": list(BATCH_SIZES),
                   "timeout_seconds": args.timeout, "only": args.only},
        "methodology": {
            "order": "rotate variant order each measured round; fresh process/database for every sample",
            "executable_isolation": "copy executables before measuring; concurrent rebuilds cannot change later samples",
            "db_operation": "one BEGIN/COMMIT around all rows for every strategy; input and schema prepared first",
            "join_operation": "astra.data.join wrapper, same fixture and order contract on both executables",
            "validation": "every sample checked: DB totals/groups/NULL/Unicode/samples; every expected join pair in order",
            "startup_shutdown_seconds": "process minus native script timing; includes parsing, compilation, imports, printing and shutdown; not a pure startup probe",
            "vm_stats_scope": "whole program, including setup and validation; not just measured operation",
            "rss_cpu_scope": "whole child process including setup and validation; launcher used for all variants when available",
            "file_storage": "file-backed SQLite with normal commits; physical media and cache durability are not inferred from timings",
            "speedups": "reference median / candidate median for this fixture only; no general language speed claim",
        },
        "cases": [],
    }
    try:
        args.work_dir.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="astra-data-db-", dir=args.work_dir.resolve()) as temporary:
            folder = Path(temporary)
            report["storage_environment"] = {
                "temporary_parent": str(args.work_dir.resolve()),
                "filesystem_type": observed_command(["stat", "-f", "-c", "%T", str(folder)])
                    if sys.platform == "linux" else None,
            }
            snapshots = {}
            report["executables"] = {}
            for name, path in executables.items():
                snapshot = folder / f"{name}{path.suffix}"
                shutil.copy2(path, snapshot)
                metadata = describe_executable(snapshot)
                metadata["path"] = str(path)
                metadata["snapshot_used"] = True
                report["executables"][name] = metadata
                snapshots[name] = snapshot
            executables = snapshots
            launcher, report["memory_measurement"] = prepare_measure(folder)
            for size in sizes:
                if args.only in ("all", "db"):
                    expected = database_expected(size)
                    for storage in ("memory", "file"):
                        case = {"name": f"sqlite-{storage}-{size}", "kind": "sqlite", "rows": size,
                                "storage": storage, "expected": expected}
                        variants = {"baseline_loop": {"executable": "baseline", "batch_size": None}} if "baseline" in executables else {}
                        variants["candidate_loop"] = {"executable": "candidate", "batch_size": None}
                        variants.update({f"candidate_batch_{n}": {"executable": "candidate", "batch_size": n}
                                         for n in BATCH_SIZES})
                        report["cases"].append(case)
                        print(f"Checking {case['name']} ({args.runs} measured rounds)", file=sys.stderr, flush=True)
                        run_case(case, variants, folder, executables, args.runs, args.timeout, launcher)
                        save_report(report, args.json)
                if args.only in ("all", "join"):
                    for width, pattern in ((1, "unique"), (2, "duplicates")):
                        for how in ("inner", "left"):
                            case = {"name": f"join-{pattern}-{how}-{size}", "kind": "join",
                                    "rows_per_side": size, "key_width": width, "how": how,
                                    "expected": join_expected(size, width, how)}
                            variants = {"baseline_wrapper": {"executable": "baseline"}} if "baseline" in executables else {}
                            variants["candidate_wrapper"] = {"executable": "candidate"}
                            report["cases"].append(case)
                            print(f"Checking {case['name']} ({args.runs} measured rounds)", file=sys.stderr, flush=True)
                            run_case(case, variants, folder, executables, args.runs, args.timeout, launcher)
                            save_report(report, args.json)
        report["status"] = "passed"
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        report["status"] = "failed"
        report["error"] = str(error)
        print(f"FAILED: {error}", file=sys.stderr)
    report["finished_at_utc"] = datetime.now(timezone.utc).isoformat()
    save_report(report, args.json)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
