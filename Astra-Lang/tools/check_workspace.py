#!/usr/bin/env python3
"""Offline structural checks; never reports Rust compilation."""
from pathlib import Path
import subprocess
import sys
import tomllib

root = Path(__file__).resolve().parents[1]
workspace = tomllib.loads((root / "Cargo.toml").read_text())
members = workspace["workspace"]["members"]
by_name = {}
for file in root.rglob("*"):
    if file.is_file() and file.suffix in {".toml", ".md", ".rs", ".astra", ".py", ".yml"} and "target" not in file.parts:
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
        assert dependency in by_name and "path" in attrs, f"unexpected dependency: {dependency}"
        assert (path / attrs["path"]).resolve() == by_name[dependency], f"bad dependency path: {dependency}"
bundle = subprocess.check_output([sys.executable, str(root / "tools/bundle_for_playground.py")])
assert bundle.startswith(b"// GENERATED validation bundle")
generated = root / "validation/playground.rs"
if generated.exists():
    assert generated.read_bytes() == bundle, "generated validation bundle is stale"
print(f"PASS: UTF-8, {len(members)} Cargo manifests, local dependencies, deterministic validation bundle")
print("NOT CHECKED: Rust compilation, tests, formatting or runtime execution")
