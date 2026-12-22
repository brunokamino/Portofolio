#!/usr/bin/env python3
"""Offline structural checks; never reports Rust compilation."""
from pathlib import Path
import tomllib

root = Path(__file__).resolve().parents[1]
workspace = tomllib.loads((root / "Cargo.toml").read_text())
members = workspace["workspace"]["members"]
by_name = {}
for file in root.rglob("*"):
    if file.is_file() and file.suffix in {".toml", ".md", ".rs", ".astra", ".py", ".yml", ".tcl", ".js", ".json"} and "target" not in file.parts:
        file.read_text(encoding="utf-8")
for member in members:
    path = root / member
    spec = tomllib.loads((path / "Cargo.toml").read_text())
    assert spec["package"]["name"] not in by_name, f"duplicate crate: {member}"
    by_name[spec["package"]["name"]] = path.resolve()
    assert (path / "src/lib.rs").exists() or (path / "src/main.rs").exists(), member
for name, path in by_name.items():
    spec = tomllib.loads((path / "Cargo.toml").read_text())
    for dependency, attrs in spec.get("dependencies", {}).items():
        if dependency not in by_name:
            assert dependency in {"cranelift", "cranelift-jit", "cranelift-module", "rusqlite", "ureq", "getrandom", "hmac", "subtle", "base64", "rust_decimal", "sha2", "time", "regex", "csv", "serde", "serde_json"}, dependency
            continue
        assert (path / attrs["path"]).resolve() == by_name[dependency], f"bad dependency path: {dependency}"
lock = tomllib.loads((root / "Cargo.lock").read_text())
locked = {p["name"]: p for p in lock["package"]}
assert set(locked) >= set(by_name), "lockfile package set differs from workspace"
for name, path in by_name.items():
    spec = tomllib.loads((path / "Cargo.toml").read_text())
    deps = set(spec.get("dependencies", {}))
    for target, section in spec.get("target", {}).items():
        extra = section.get("dependencies", {})
        if extra:
            assert name == "astra" and target == 'cfg(target_os = "linux")'
            assert extra == {"libc": "0.2"}, f"unexpected target dependency for {name}"
            deps.update(extra)
    assert sorted(d.split()[0] for d in locked[name].get("dependencies", [])) == sorted(deps), f"lockfile dependencies for {name}"
    assert locked[name]["version"] == workspace["workspace"]["package"]["version"], f"lockfile version for {name}"
for package in lock["package"]:
    if package["name"] not in by_name:
        assert package["source"].startswith("registry+") and package["checksum"]
print("PASS: UTF-8, manifests, dependency paths and locked packages")
