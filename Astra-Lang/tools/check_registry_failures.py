"""Regression checks for registry transactions and failure recovery.

Usage: python3 tools/check_registry_failures.py target/debug/astra
All catalogs and HTTP requests are local. No published registry is modified.
"""

from contextlib import contextmanager
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Event, Lock, Thread
import argparse
import json
import os
import shutil
import subprocess


LIMIT = 1024 * 1024
BUSY = "another package operation is active"


def check(condition, detail):
    if not condition:
        raise AssertionError(detail)


class Project:
    def __init__(self, root, exe):
        self.exe = exe
        self.work = root / "project"
        self.catalog = root / "catalog"
        self.work.mkdir(parents=True)
        self.catalog.mkdir()
        self.env = dict(os.environ, ASTRA_REGISTRY=str(self.catalog))
        self.lock = self.work / "astra.lock"
        self.busy = self.work / "astra.lock.busy"
        self.lock.write_text("{}\n", encoding="utf-8")
        (self.work / "main.astra").write_text(
            "import alpha\nprint(alpha.value())\n", encoding="utf-8"
        )

    def publish(self, name, version, code=None):
        folder = self.catalog / name
        folder.mkdir(exist_ok=True)
        index = folder / "index.json"
        versions = json.loads(index.read_text(encoding="utf-8")) if index.exists() else {}
        data = (code or f'def value():\n    return "{version}"\n').encode("utf-8")
        (folder / f"{version}.astra").write_bytes(data)
        versions[version] = {"api": 1, "sha256": sha256(data).hexdigest()}
        index.write_text(json.dumps(versions), encoding="utf-8")
        return versions[version]["sha256"]

    def run(self, *args, ok=True, contains=None, timeout=25):
        result = subprocess.run(
            [str(self.exe), *args], cwd=self.work, env=self.env,
            capture_output=True, timeout=timeout,
        )
        output = result.stdout.decode("utf-8", errors="replace").strip()
        error = result.stderr.decode("utf-8", errors="replace").strip()
        check((result.returncode == 0) == ok, (args, result.returncode, output, error))
        if contains is not None:
            check(contains in error, (args, contains, error))
        return output.replace("\r\n", "\n")

    def clean(self):
        check(not self.busy.exists(), "package operation left astra.lock.busy")
        leftovers = [str(p.relative_to(self.work)) for p in self.work.rglob("*.tmp")]
        check(not leftovers, ("temporary files left behind", leftovers))

    def installed(self, version="1.0.0"):
        self.publish("alpha", version)
        self.run("install", f"alpha=={version}")
        self.clean()

    def still_works(self, saved, version="1.0.0"):
        check(self.lock.read_bytes() == saved, "failed operation changed astra.lock")
        check(self.run("run", "main.astra") == version, "previous package stopped working")
        self.run("verify")
        self.clean()

    def cache(self, name="alpha"):
        entries = json.loads(self.lock.read_text(encoding="utf-8"))
        return self.work / ".astra-packages" / (entries[name][1] + ".astra")


@contextmanager
def serve(catalog, blocked=None):
    """A controllable server makes concurrency checks independent of timing."""
    entered, release, expired = Event(), Event(), Event()
    paths, paths_lock = [], Lock()

    class Handler(SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(catalog), **kwargs)

        def log_message(self, *args):
            pass

        def do_GET(self):
            with paths_lock:
                paths.append(self.path)
            if self.path == blocked:
                entered.set()
                if not release.wait(20):
                    expired.set()
                    self.send_error(503, "test synchronization timed out")
                    return
            super().do_GET()

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.daemon_threads = True
        thread = Thread(target=lambda: server.serve_forever(poll_interval=0.05), daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}", paths, entered, release
        finally:
            release.set()
            server.shutdown()
            thread.join(timeout=5)
            check(not expired.is_set(), "HTTP synchronization expired")


def concurrent_mutations(root, exe):
    p = Project(root, exe)
    p.installed()
    saved = p.lock.read_bytes()
    p.publish("alpha", "1.1.0")
    p.publish("beta", "1.0.0")
    (p.work / "vendor").mkdir()
    (p.work / "vendor/local.astra").write_text("x = 1\n", encoding="utf-8")
    with serve(p.catalog, "/alpha/1.1.0.astra") as (url, paths, entered, release):
        p.env["ASTRA_REGISTRY"] = url
        child = subprocess.Popen(
            [str(exe), "update", "alpha"], cwd=p.work, env=p.env,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            check(entered.wait(10), "first update did not reach the controlled download")
            check(p.busy.is_file(), "first update has no transaction guard")
            check(p.run("run", "main.astra") == "1.0.0", "in-progress update changed execution")
            for args in [
                ("install", "beta"), ("update", "alpha"), ("remove", "alpha"),
                ("install",), ("add", "vendor/local.astra"),
                ("install", "vendor/local.astra"),
            ]:
                p.run(*args, ok=False, contains=BUSY, timeout=5)
                check(p.lock.read_bytes() == saved, ("busy mutation changed lock", args))
                check(p.busy.is_file(), ("rejected mutation removed another process's guard", args))
            check(not any(path.startswith("/beta/") for path in paths), "busy install fetched beta")
        finally:
            release.set()
            try:
                output, error = child.communicate(timeout=20)
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate()
                raise
        check(child.returncode == 0, ("first update failed", output, error))
    p.clean()
    check(p.run("run", "main.astra") == "1.1.0", "first update did not commit")
    p.env["ASTRA_REGISTRY"] = str(p.catalog)
    p.run("install", "beta")
    check(set(json.loads(p.lock.read_text(encoding="utf-8"))) == {"alpha", "beta"},
          "sequential retry lost a dependency")
    p.clean()


def shadow_and_metadata(root, exe):
    p = Project(root, exe)
    p.installed()
    saved = p.lock.read_bytes()
    shadow = p.work / "alpha.astra"
    shadow.write_text("x = 99\n", encoding="utf-8")
    for args in [("install",), ("install", "alpha"), ("verify",)]:
        p.run(*args, ok=False, contains="shadows")
        check(p.lock.read_bytes() == saved, "shadow rejection changed lock")
        p.clean()
    shadow.unlink()
    p.still_works(saved)
    entries = json.loads(saved)
    entries["alpha"][0] = "registry:garbage"
    p.lock.write_text(json.dumps(entries), encoding="utf-8")
    malformed = p.lock.read_bytes()
    for args in [("verify",), ("run", "main.astra"), ("install",)]:
        p.run(*args, ok=False)
        check(p.lock.read_bytes() == malformed, "invalid metadata was rewritten")
        p.clean()
    p.lock.write_bytes(saved)
    p.still_works(saved)


def cache_integrity(root, exe):
    p = Project(root, exe)
    p.installed()
    saved, cached = p.lock.read_bytes(), p.cache()
    original = cached.read_bytes()
    cached.write_bytes(b"def value():\n    return 99\n")
    for args in [("verify",), ("run", "main.astra"), ("install",), ("install", "alpha")]:
        p.run(*args, ok=False)
        check(p.lock.read_bytes() == saved, "cache rejection changed lock")
        p.clean()
    cached.write_bytes(original)
    p.still_works(saved)

    # Windows can require elevated symlink privileges. Report the narrow skip.
    outside = root / "valid-copy.astra"
    outside.write_bytes(original)
    probe = root / "symlink-probe"
    try:
        probe.symlink_to(outside)
    except (OSError, NotImplementedError) as error:
        print(f"SKIP cache symlinks: {error}")
        return
    probe.unlink()
    cached.unlink()
    cached.symlink_to(outside)
    try:
        for args in [("verify",), ("run", "main.astra"), ("install",), ("install", "alpha")]:
            p.run(*args, ok=False, contains="symlink")
            p.clean()
    finally:
        cached.unlink()
        cached.write_bytes(original)
    cache_dir = cached.parent
    moved = root / "cache-outside"
    cache_dir.rename(moved)
    cache_dir.symlink_to(moved, target_is_directory=True)
    try:
        for args in [("verify",), ("run", "main.astra"), ("install",)]:
            p.run(*args, ok=False, contains="symlink")
            p.clean()
    finally:
        cache_dir.unlink()
        moved.rename(cache_dir)
    p.still_works(saved)


def failed_updates(root, exe):
    p = Project(root, exe)
    p.installed()
    saved = p.lock.read_bytes()
    folder = p.catalog / "alpha"
    index = folder / "index.json"
    original_index = index.read_bytes()

    def reject(label):
        p.run("update", "alpha", ok=False)
        p.still_works(saved)
        check(len(list((p.work / ".astra-packages").glob("*.astra"))) == 1,
              (label, "failed validation published a cache entry"))
        index.write_bytes(original_index)

    p.publish("alpha", "1.1.0")
    (folder / "1.1.0.astra").write_bytes(b"def value():\n    return 123\n")
    reject("checksum")
    p.publish("alpha", "1.1.0", "def value(:\n    return 1\n")
    reject("syntax")
    index.write_text("{broken", encoding="utf-8")
    reject("JSON")
    index.write_text("[]", encoding="utf-8")
    reject("index shape")
    p.publish("alpha", "1.1.0", "#" + "x" * LIMIT + "\n")
    reject("source size")
    index.write_bytes(b" " * (LIMIT + 1))
    reject("index size")
    p.publish("alpha", "1.1.0")
    versions = json.loads(index.read_text(encoding="utf-8"))
    versions["1.1.0"]["sha256"] = "not-a-digest"
    index.write_text(json.dumps(versions), encoding="utf-8")
    reject("digest metadata")

    # A later successful update proves error paths did not retain the guard.
    p.publish("alpha", "1.1.0")
    p.run("update", "alpha")
    check(p.run("run", "main.astra") == "1.1.0", "update after failure did not recover")
    p.clean()


def cached_rollback(root, exe):
    p = Project(root, exe)
    p.installed()
    p.publish("alpha", "1.1.0")
    p.run("update", "alpha")
    p.clean()
    # The index stays available, but fetching the old source must now fail.
    (p.catalog / "alpha/1.0.0.astra").unlink()
    with serve(p.catalog) as (url, paths, _, __):
        p.env["ASTRA_REGISTRY"] = url
        p.run("install", "alpha==1.0.0")
        check(paths == ["/alpha/index.json"], ("rollback redownloaded a cached source", paths))
    check(p.run("run", "main.astra") == "1.0.0", "rollback did not select cached package")
    p.clean()


def compatible_versions(root, exe):
    p = Project(root, exe)
    for version in ("0.0.1", "0.0.2", "0.1.0", "0.2.0", "0.2.1", "0.3.0",
                    "1.0.0", "1.2.0", "1.10.0", "2.0.0"):
        p.publish("alpha", version)
    for start, expected in [("0.0.1", "0.0.1"), ("0.2.0", "0.2.1"), ("1.0.0", "1.10.0")]:
        p.run("install", f"alpha=={start}")
        p.run("update", "alpha")
        check(p.run("run", "main.astra") == expected, ("incompatible update", start, expected))
        p.clean()
    p.run("install", "alpha==2.0.0")
    check(p.run("run", "main.astra") == "2.0.0", "explicit major selection failed")
    p.clean()


def local_packages(root, exe):
    p = Project(root, exe)
    (p.work / "vendor").mkdir()
    source = p.work / "vendor/alpha.astra"
    source.write_text('def value():\n    return "local-1"\n', encoding="utf-8")
    p.run("add", "vendor/alpha.astra")
    p.clean()
    p.run("add", "vendor/alpha.astra", ok=False)
    p.clean()
    source.write_text('def value():\n    return "local-2"\n', encoding="utf-8")
    saved = p.lock.read_bytes()
    p.run("install", ok=False)
    check(p.lock.read_bytes() == saved, "failed local restore changed lock")
    check(p.run("run", "main.astra") == "local-1", "local cache was changed without update")
    p.clean()
    p.run("update", "alpha")
    check(p.run("run", "main.astra") == "local-2", "local update failed")
    p.clean()
    shutil.rmtree(p.work / ".astra-packages")
    p.run("install")
    p.run("verify")
    p.run("remove", "alpha")
    p.clean()
    p.run("remove", "alpha", ok=False)
    p.clean()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    exe = parser.parse_args().executable.resolve()
    before = sha256(exe.read_bytes()).hexdigest()
    checks = [concurrent_mutations, shadow_and_metadata, cache_integrity, failed_updates,
              cached_rollback, compatible_versions, local_packages]
    with TemporaryDirectory(prefix="astra-registry-failures-") as temp:
        for test in checks:
            test(Path(temp) / test.__name__, exe)
            print(f"PASS {test.__name__}", flush=True)
    check(sha256(exe.read_bytes()).hexdigest() == before, "tests changed the Astra executable")
    print(f"PASS {len(checks)} registry regression groups and unchanged VM")


if __name__ == "__main__":
    main()
