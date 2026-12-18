# Validation report

| Item | Result | Evidence |
| --- | --- | --- |
| Baseline commit | Verified | GitHub main: 37a9c04e43beb5030c5629d54d0fc03553c75349 |
| Local source integrity | Pass | All 22 existing project files matched GitHub blob SHA |
| Native Rust toolchain | Blocked | No rustc or cargo in the execution environment |
| GitHub Actions | Blocked | Job was not started because GitHub account is locked due to a billing issue (run 50402196175) |
| Baseline compound Rust build (debug, edition 2021) | Pass | Rust Playground: compilation succeeded; 9 tests passed, 0 failed (user-authorized remote test) |

No native workspace build or benchmark has been reported as passing.

## F1 — bytecode correctness

- Code checkpoint: 316d376849e14d17f429334ba9787df9f38a6cec.
- Offline workspace validation: passed (UTF-8, 5 Cargo member manifests, dependency paths, deterministic bundle).
- Rust Playground (stable, Rust 2021), debug: **17 passed, 0 failed**.
- Recheck in release: **17 passed, 0 failed**. Includes golden outputs for three published examples.
- The bundled test is a real compilation and test run but uses one Rust crate instead of the Cargo workspace; native build/fmt/clippy/CLI executable validation remains pending.

## F2 — function runtime

- Code checkpoint: b576af04c7fcb01204ef7b448eac1d4d42da419e.
- Offline workspace validation: passed.
- Rust Playground (stable, edition 2021), release: **27 passed, 0 failed**.
- Debug recheck: **27 passed, 0 failed**.
- New checks: recursion, mutual recursion, functions as values, evaluation order, local shadowing, unbound locals, implicit returns, return in nested control flow, arity/callability, frame limits, function chunks and golden output.
- Native Cargo workspace build and Clippy remain pending (remote single-file test does not replace them).

## F3 — lazy iteration

- Code checkpoint: d8dbd6b82ab948305107e4fe7dadd0d439a5618e.
- Offline structural validation: passed.
- Rust Playground (stable, edition 2021), debug: **35 passed, 0 failed**.
- Release recheck: **35 passed, 0 failed**.
- New coverage: positive/negative/empty ranges, integer limits without overflow, nested loops, break/continue, return-cleanup, alias/shadowing of builtin range, dynamic errors, and reference fixture output.

## F4 — collections and heap handles

- Code checkpoint: cb040d076cf33555bdaf0e412a9010943d177e7a.
- Offline structural validation: passed.
- Rust Playground (stable, edition 2021), release: **44 passed, 0 failed**.
- Debug recheck: **44 passed, 0 failed**.
- Covered: mutation and aliasing, dictionary key/order semantics, nested indexed assignments, Unicode, structural equality, self-referential object graphs, iterator cleanup, error paths and output fixtures.

## F4.1 — garbage collection

- Code checkpoint: 51ff4c6b50beef53d6ce0b08edd16139736c52cd.
- Rust Playground (stable, edition 2021), debug: **48 passed, 0 failed**.
- Release recheck: **48 passed, 0 failed**.
- Collector tests: cyclic graphs become reclaimable, arena slots are reused, 301-node graph survives iterator roots, globals/locals/stack roots survive collection, and the 500-cycle workload reclaims more than 490 objects while using at most ten arena slots.
- CLI statistics and instructions compile within the validation bundle; actual native executable invocation remains pending.
