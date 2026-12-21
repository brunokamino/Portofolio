"""Check package APIs, offline/HTTP installs and a standalone distribution."""
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
import json
import os
import shutil
import subprocess
import sys

from executable_cleanup import unlink_executable

exe = Path(sys.argv[1]).resolve()
before = sha256(exe.read_bytes()).hexdigest()
with TemporaryDirectory() as temp:
    work = Path(temp)
    registry = work / "catalog"
    shutil.copytree(Path(__file__).resolve().parents[1] / "registry", registry)
    env = dict(os.environ, ASTRA_REGISTRY=str(registry))
    for index in registry.glob("*/index.json"):
        versions = json.loads(index.read_text(encoding="utf-8"))
        for version, entry in versions.items():
            source = index.parent / (version + ".astra")
            assert sha256(source.read_bytes()).hexdigest() == entry["sha256"], source
        # Keep the version-selection fixture independent of future releases.
        if index.parent.name in {"itertools", "collections"}:
            index.write_text(json.dumps({"1.0.0": versions["1.0.0"]}), encoding="utf-8")

    def run(*args, ok=True, error=None):
        p = subprocess.run([exe, *args], cwd=work, env=env, capture_output=True, timeout=25)
        assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
        if error is not None:
            assert error in p.stderr.decode("utf-8"), (args, p.stderr)
        return p.stdout.decode("utf-8").strip().replace("\r\n", "\n")

    run("new", "demo")
    work /= "demo"
    run("install", "itertools")
    run("install", "collections==1.0.0")
    run("install", "math", ok=False)
    run("install", "../bad", ok=False)
    run("install", "collections==1.0", ok=False)
    (work / "main.astra").write_text('''import itertools
import collections

print(itertools.batched([1, 2, 3, 4, 5], 2))
print(itertools.accumulate([100, -20, 5]))
print(collections.counter(["ADM", "CL", "ADM"])["ADM"])
''', encoding="utf-8")
    assert run("run") == "[[1, 2], [3, 4], [5]]\n[100, 80, 85]\n2"

    # Check the public contracts, including aliasing of rows and separate batches.
    (work / "main.astra").write_text('''import itertools
import collections

def expect(label, actual, expected):
    if actual != expected:
        raise ValueError(label)

expect("empty batches", itertools.batched([], 2), [])
expect("incomplete batch", itertools.batched([1, 2, 3], 2), [[1, 2], [3]])
expect("large batch", itertools.batched([1], 5), [[1]])
expect("range batches", itertools.batched(range(4), 2), [[0, 1], [2, 3]])
values = [1, 2, 3, 4]
batches = itertools.batched(values, 2)
append(batches[0], 99)
expect("independent batches", batches[1], [3, 4])
expect("unchanged batch input", values, [1, 2, 3, 4])

expect("empty pairs", itertools.pairwise([]), [])
expect("singleton pairs", itertools.pairwise([None]), [])
expect("pairs with None", itertools.pairwise([None, 1, None]), [[None, 1], [1, None]])
expect("range pairs", itertools.pairwise(range(3)), [[0, 1], [1, 2]])

expect("empty accumulation", itertools.accumulate([], initial=10), [])
expect("initial balance", itertools.accumulate([1, -2, 3], initial=10), [11, 9, 12])
expect("float accumulation", itertools.accumulate([0.5, 1.5, -1.0]), [0.5, 2.0, 1.0])
expect("empty chain", itertools.chain([]), [])
expect("chain skips empty groups", itertools.chain([[], [1, 2], [], [3], []]), [1, 2, 3])

expect("empty counter", len(collections.counter([])), 0)
counted = collections.counter(["ação", "ADM", "ação", "CL", "ADM"])
expect("counter order", keys(counted), ["ação", "ADM", "CL"])
expect("counter occurrences", [counted["ação"], counted["ADM"], counted["CL"]], [2, 2, 1])
expect("empty groups", len(collections.group_by([], "carteira")), 0)
rows = [{"carteira": "CL", "valor": 1}, {"carteira": "ADM", "valor": 2}, {"carteira": "CL", "valor": 3}]
grouped = collections.group_by(rows, "carteira")
expect("group order", keys(grouped), ["CL", "ADM"])
expect("row order", [grouped["CL"][0]["valor"], grouped["CL"][1]["valor"]], [1, 3])
rows[0]["valor"] = 10
expect("original row identity", grouped["CL"][0]["valor"], 10)
grouped["ADM"][0]["valor"] = 20
expect("grouped row identity", rows[1]["valor"], 20)
append(grouped["CL"], {"carteira": "CL", "valor": 4})
expect("separate group lists", len(grouped["ADM"]), 1)
expect("unchanged source list", len(rows), 3)

expect("empty unique", collections.unique([]), [])
values = ["CL", "ação", "CL", "ADM", "ação"]
expect("unique encounter order", collections.unique(values), ["CL", "ação", "ADM"])
expect("unchanged unique input", values, ["CL", "ação", "CL", "ADM", "ação"])
print("PASS seven package functions and edge cases")
''', encoding="utf-8")
    expected_modules = "PASS seven package functions and edge cases"
    assert run("run") == expected_modules
    invalid = work / "invalid.astra"
    for size in ("0", "-1", "True", "1.0"):
        invalid.write_text(
            f"import itertools\nitertools.batched([1, 2], {size})\n",
            encoding="utf-8",
        )
        run("run", invalid.name, ok=False, error="expected a positive batch size")
    invalid.unlink()
    run("verify")
    run("package", "dist")
    standalone = work.parent / "Entrega isolada"
    shutil.move(work / "dist", standalone)
    env["ASTRA_REGISTRY"] = str(work / "absent")
    run("install")
    run("install", "itertools")
    run("verify")
    shutil.rmtree(work / ".astra-packages")
    run("install", ok=False)
    handler = partial(SimpleHTTPRequestHandler, directory=str(registry))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        env["ASTRA_REGISTRY"] = "http://127.0.0.1:" + str(server.server_port)
        try:
            run("install")
            run("verify")
            folder = registry / "itertools"
            index = folder / "index.json"
            versions = json.loads(index.read_text(encoding="utf-8"))
            for version in ("1.2.0", "1.10.0", "1.11.0", "2.0.0"):
                code = (folder / "1.0.0.astra").read_bytes() + f'\ndef release():\n    return "{version}"\n'.encode()
                (folder / (version + ".astra")).write_bytes(code)
                versions[version] = dict(api=2 if version == "1.11.0" else 1, sha256=sha256(code).hexdigest())
            index.write_text(json.dumps(versions), encoding="utf-8")
            run("update", "itertools")
            assert "registry:1.10.0" in run("list")
            (work / "main.astra").write_text("import itertools\nprint(itertools.release())\n", encoding="utf-8")
            assert run("run") == "1.10.0"
            lock = work / "astra.lock"
            saved = lock.read_bytes()
            versions["1.10.0"]["sha256"] = "0" * 64
            index.write_text(json.dumps(versions), encoding="utf-8")
            run("update", "itertools", ok=False)
            (folder / "2.0.0.astra").write_bytes(b"bad")
            run("install", "itertools==2.0.0", ok=False)
            run("install", "itertools==1.11.0", ok=False)
            assert lock.read_bytes() == saved
            run("install", "itertools==1.0.0")
            assert "registry:1.10.0" not in run("list")
            run("remove", "itertools")
            assert "itertools" not in run("list")
        finally:
            server.shutdown()
    # The copied application must not need the original source, cache or catalog.
    shutil.rmtree(work)
    shutil.rmtree(registry)
    assert not (standalone / "main.astra").exists()
    assert not (standalone / "astra.lock").exists()
    assert not (standalone / ".astra-packages").exists()
    env["ASTRA_REGISTRY"] = str(registry)
    runtime = standalone / ("astra.exe" if sys.platform == "win32" else "astra")
    result = subprocess.run(
        [runtime, "run", "main.astc"], cwd=standalone, env=env,
        capture_output=True, timeout=25,
    )
    assert result.returncode == 0, (result.stdout, result.stderr)
    assert result.stdout.decode("utf-8").strip() == expected_modules
    unlink_executable(runtime)
assert sha256(exe.read_bytes()).hexdigest() == before
print("PASS package APIs, version selection, cache, HTTP, rollback, standalone app and unchanged VM")
