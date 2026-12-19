#!/usr/bin/env python3
"""Generate a standalone Rust source for manual core validation on Rust Playground.

This folds the real source files into modules and rewrites crate imports to match
the single-crate layout. Cargo workspace validation is still required.
"""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[1]
crates = root / "crates"

def read(rel: str) -> str:
    return (crates / rel).read_text(encoding="utf-8")

def qualify(text: str) -> str:
    # Match use paths and qualified references, but not existing crate:: paths.
    return re.sub(r"(?<![\w:])(astra_(?:syntax|bytecode|compiler|stdlib|vm))::", r"crate::\1::", text)

def mod(name: str, contents: str) -> str:
    return f"mod {name} {{\n{contents}\n}}\n"

syntax = read("syntax/src/lib.rs")
syntax = syntax.replace("mod lexer;", mod("lexer", read("syntax/src/lexer.rs").replace("use crate::", "use super::", 1)))
syntax = syntax.replace("mod parser;", mod("parser", read("syntax/src/parser.rs").replace("use crate::", "use super::", 1)))
vm = read("vm/src/lib.rs").replace("mod operations;", mod("operations", read("vm/src/operations.rs"))).replace("mod heap;", mod("heap", read("vm/src/heap.rs"))).replace("mod native;", mod("native", read("vm/src/native.rs")))

bundle = "// GENERATED validation bundle; see tools/bundle_for_playground.py.\n"
for name, content in [
    ("astra_syntax", syntax),
    ("astra_bytecode", read("bytecode/src/lib.rs").replace("mod native;", mod("native", read("bytecode/src/native.rs"))).replace("mod verifier;", mod("verifier", read("bytecode/src/verifier.rs").replace("use crate::", "use astra_bytecode::")))),
    ("astra_compiler", read("compiler/src/lib.rs")),
    ("astra_stdlib", read("stdlib/src/lib.rs").replace("pub mod json;", "pub " + mod("json", read("stdlib/src/json.rs")))),
    ("astra_vm", vm),
]:
    bundle += mod(name, qualify(content))

# Include the actual CLI and its integration tests. CARGO_PKG_VERSION belongs
# to the Playground package, so use the workspace version from Cargo.toml.
import tomllib
version = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
cli = read("cli/src/main.rs").replace('env!("CARGO_PKG_VERSION")', f'"{version}"')
bundle += qualify(cli)
tests = read("cli/tests/pipeline.rs")
def embed_example(match):
    content = (root / match.group(1) / match.group(2)).read_text(encoding="utf-8")
    hashes = "#" * 1
    while '"' + hashes in content:
        hashes += "#"
    return f'r{hashes}"{content}"{hashes}'
tests = re.sub(r'include_str!\("\.\./\.\./\.\./(examples|benchmarks)/([^"]+)"\)', embed_example, tests)
bundle += "#[cfg(test)]\n" + mod("integration_tests", qualify(tests))
bundle += "#[cfg(test)]\n" + mod("differential_tests", qualify(read("cli/tests/differential.rs")))
bundle += "#[cfg(test)]\n" + mod("stdlib_differential_tests", qualify(read("cli/tests/stdlib_differential.rs")))

if len(sys.argv) > 2:
    print("usage: bundle_for_playground.py [output.rs]", file=sys.stderr)
    raise SystemExit(2)
if len(sys.argv) == 2:
    output = Path(sys.argv[1])
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(bundle, encoding="utf-8")
else:
    sys.stdout.write(bundle)
