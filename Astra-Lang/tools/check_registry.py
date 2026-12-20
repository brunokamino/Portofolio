"""Check offline and HTTP installs without changing the Astra executable."""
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

exe = Path(sys.argv[1]).resolve()
before = sha256(exe.read_bytes()).hexdigest()
with TemporaryDirectory() as temp:
    work = Path(temp)
    registry = work / "catalog"
    shutil.copytree(Path(__file__).resolve().parents[1] / "registry", registry)
    env = dict(os.environ, ASTRA_REGISTRY=str(registry))
    for index in registry.glob("*/index.json"):
        versions = json.loads(index.read_text())
        for version, entry in versions.items():
            source = index.parent / (version + ".astra")
            assert sha256(source.read_bytes()).hexdigest() == entry["sha256"], source
        # Keep the version-selection fixture independent of future releases.
        if index.parent.name in {"itertools", "collections"}:
            index.write_text(json.dumps({"1.0.0": versions["1.0.0"]}))

    def run(*args, ok=True):
        p = subprocess.run([exe, *args], cwd=work, env=env, capture_output=True, timeout=25)
        assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
        return p.stdout.decode().strip().replace("\r\n", "\n")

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
''')
    assert run("run") == "[[1, 2], [3, 4], [5]]\n[100, 80, 85]\n2"
    run("verify")
    run("package", "dist")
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
            versions = json.loads(index.read_text())
            for version in ("1.2.0", "1.10.0", "1.11.0", "2.0.0"):
                code = (folder / "1.0.0.astra").read_bytes() + f'\ndef release():\n    return "{version}"\n'.encode()
                (folder / (version + ".astra")).write_bytes(code)
                versions[version] = dict(api=2 if version == "1.11.0" else 1, sha256=sha256(code).hexdigest())
            index.write_text(json.dumps(versions))
            run("update", "itertools")
            assert "registry:1.10.0" in run("list")
            (work / "main.astra").write_text("import itertools\nprint(itertools.release())\n")
            assert run("run") == "1.10.0"
            lock = work / "astra.lock"
            saved = lock.read_bytes()
            versions["1.10.0"]["sha256"] = "0" * 64
            index.write_text(json.dumps(versions))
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
assert sha256(exe.read_bytes()).hexdigest() == before
print("PASS version selection, cache, integrity, HTTP, rollback and unchanged VM")
