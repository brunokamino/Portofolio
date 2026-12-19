# Astra engineering roadmap and quality gates

## Current checkpoint — 0.6.0 development

[Native audit and reproducible checks](AUDITORIA.md) cover commit
`a3146a1` on `astra/roadmap-f1-f2`, 15 commits ahead of `main`.
F1–F4.1, F5.1, F5.2 and the first F5.3a subsets have running code.
F6 has a verifier, heap and GC. Serialized bytecode remains open.
F0 and F5.P still have open checks. This snapshot supersedes earlier
pending Linux results in VALIDATION.md for the checks actually rerun.

1. Reconcile the missing continuity document, reference archive and Studio
   sources before feature work. Preserve later changes on both sides.
2. Resolve formatting and strict Clippy in isolated changes. Check generated
   tests for reproducibility. Repeat the objects benchmark on a controlled
   host, profile dictionary and Unicode indexing, then rerun compatibility tests.
3. Specify procedural syntax and compatibility before implementing overloads.
   Keep ordinary assignment. Test existing uses of `let` as an identifier
   and existing class programs before changing parser behavior. Freeze F5.2
   as legacy functionality pending a migration decision.
4. Reassess F5.3b–d after reconciliation. Track Studio separately from GUI
   library proposals. Require cross-platform evidence before release.

## Principles

1. Establish a reproducible baseline before changes.
2. Preserve semantics through tests; design intended divergences from Python explicitly.
3. Each milestone gets implementation, positive and negative tests, an independent review, and a regression recheck. Record actual evidence, not assumed results.
4. A milestone that cannot be compiled/tested remains **unverified**. Never call it stable or merge it on that basis.
5. Avoid unnecessary external dependencies; profile before each performance optimization.

## Execution workflow

- Start from the last published commit; make a development branch.
- Audit syntax, compiler stack balance, VM bounds, error paths, docs and examples.
- Implement a minimal coherent feature slice. Add failing cases first where possible.
- Run the focused tests, then the entire workspace test suite in debug and release.
- Run formatter and Clippy; execute CLI examples and compare expected output.
- Recheck the diff for regressions and update specification plus changelog.
- Publish a reviewable commit and record gate results. Open PR; merge only when required gates are green (or leave explicitly unverified).

## Milestones

| Stage | Deliverable | Acceptance criteria |
| --- | --- | --- |
| F0 Baseline | Current source, reproducible commands, audited docs | UTF-8/TOML valid; baseline hashes match GitHub; tests compile and pass; examples match |
| F1 Correctness | Harden lexer/parser and runtime; bytecode verifier | Bad input gives diagnostic not panic; no invalid jump/stack/constant/global index; branch joins balance; loops verified |
| F2 Functions | def, parameters, return, local scope, calls and recursion | Correct nested calls, arity, local shadowing, recursion, early return; bad return and undefined names diagnosed |
| F3 Iteration | for/range, break/continue, collection iteration | Empty, positive and negative ranges; nested loops and correct stack cleanup; break/continue scope checks |
| F4 Collections | Lists, dictionaries, indexing, basic builtins | Mutable object semantics documented; bounds/type diagnostics; aliasing tested; memory model selected |
| F4.1 Heap hardening | Mark/sweep GC and runtime metrics | Reclaim unreachable cycles, preserve all operand/local/global/iterator roots, bound arena growth in allocation loops |
| F5.1 Modules | Local imports and isolated namespaces | Explicit sibling resolution/caching; circular imports and missing exports diagnosed |
| F5.2 Objects | Classes, constructors, fields, methods | Correct binding, arity and lifecycle; GC roots and cycle reclamation |
| F5.P Performance checkpoint (prioritized before F5.3) | Same-host A/B, reference benchmark, hot-path optimization and performance regression gate | Semantic equivalence, release samples, repeat measurements, profile before representation changes, native baseline before stable progression |
| F5.3a Native standard library | math, statistics, random, time, json | Registry reuse, API contracts, bounded native work, differential tests |
| F5.3b Language ergonomics and exceptions | try/except/raise, keyword/default arguments, from-import, packages, tuple/bytes/set, context managers | Exceptions unwind across frames; resource limits remain fatal; contracts tested |
| F5.3c Automation library | pathlib, io, os, csv, datetime, logging, argparse, re | File/resource lifetime, deterministic error handling, cross-platform tests |
| F5.3d Desktop (optional) | tkinter-inspired native GUI module | Optional backend, callback rooting, main-thread event loop, visual GUI integration tests |
| F6 Runtime | Heap/GC, serialized bytecode, verifier, safe resource limits | Cycle reclamation, malformed bytecode rejection, compatible version headers, observable failure modes |
| F7 Tooling | REPL, formatter, debugger, LSP/VS Code, package management | End-to-end CLI, tooling integration tests and reproducible installs |
| F8 Performance | Benchmarks; profile, optimize, repeat | Comparable inputs; release builds; semantic-equivalence tests; time/memory reported; no unsupported speed claims |
| F9 Release | Versioned documentation, distribution, compatibility | All gates green on Linux/Windows/macOS; documented unsupported cases; release artifacts reproducible |

## Performance checkpoint (prioritized)

Before extending exceptions, the standard library or the serialized-bytecode ABI, establish a reproducible performance baseline, run refactoring experiments one at a time, and preserve stack/verifier and GC contracts. See [PERFORMANCE.md](PERFORMANCE.md) for the measured results, native CPython comparison procedure, regression threshold and next optimization targets. Report microbenchmark limitations and do not claim a Python speedup without same-host measurements.

## Required validation commands

From Astra-Lang, with the Rust toolchain installed:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --release
cargo build --release --workspace
cargo run -p astra -- run examples/hello.astra
cargo run -p astra -- run examples/fibonacci.astra
```

The offline structural checker and single-file Playground bundle are supplemental, not substitutes for a native workspace build. GitHub Actions is documented as blocked by the account billing status; do not interpret that as a compiler failure.

## Validation evidence

The report at [VALIDATION.md](VALIDATION.md) records each executed check and any blockers. Every new stage extends the tests and report.

See [STDLIB.md](STDLIB.md) for the prioritized library roadmap and [STDLIB_INVENTORY.md](STDLIB_INVENTORY.md) for the CPython module-name inventory. Development may continue on the draft branch; the native performance and correctness gates still block stable release/merge.
