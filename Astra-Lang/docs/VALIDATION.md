# Validation report

[Astra 0.12 · F17–F19 — compilador, tipos e orientação a objetos](F17_F19.md)

[Astra 0.11 · F16 — atualização, regressões e medições de consultas](F16.md)

[Astra 0.10 · F15 — fábricas herdadas, memória, testes e desempenho](F15.md)

[0.9 — metodologia, resultados, logs e limitações](REVISAO_09.md)

See the [latest native and cross-target results](#f131-multiline-syntax) and [current release status](RELEASE.md). Earlier entries below describe historical checkpoints.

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

## Final regression — Astra 0.4.0 development

- Code checkpoint: 3f8954ce21d2c53511a586b2d44500b06626e364.
- Rust Playground stable, Rust edition 2021: **55 tests passed in release, 0 failed**; **55 passed in debug, 0 failed**.
- Five differential tests collectively checked **150 deterministic programs** with stdout produced by the local Python reference implementation (arithmetic, logic, range loops, calls and collections).
- One deterministic fuzz smoke test parsed **1,000 short synthetic inputs** without host panics. This is not exhaustive fuzz testing.
- Four 100,000-iteration/startup benchmark fixtures matched the Python reference outputs: arithmetic `14399055`, calls `15000550000`, collections `1000350000 20001 20005`, startup `42`. Wall-clock comparisons are **not yet measured**.
- Native toolchain not installed in agent's environment; GitHub Actions job did not start due to the account billing lock. Cargo workspace build, MSRV 1.74, lockfile acceptance by Cargo, rustfmt, Clippy and actual executable invocation are still to be verified on a machine with Rust.

The exact bundled test source remains at the verified checkpoint in Git. It can be regenerated from the current sources with `python tools/bundle_for_playground.py validation/playground.rs`; it is intentionally not tracked in the final source tree to avoid a duplicate implementation.

### Milestone gates

| Stage | Core code | Evidence | Merge gate |
| --- | --- | --- | --- |
| F0 baseline | Complete | 9/9 compound tests | Native verification pending |
| F1 verifier | Complete | 17/17 debug and release | Native verification pending |
| F2 functions | Complete | 27/27 debug and release | Native verification pending |
| F3 iteration | Complete | 35/35 debug and release | Native verification pending |
| F4 collections | Complete | 44/44 debug and release | Native verification pending |
| F4.1 collector | Complete | 48/48 debug and release | Native verification pending |
| Final QA | Complete | 55/55 in each profile; 150 oracle cases; 1,000 fuzz inputs | Native verification pending |
| F5.1 modules | Complete (draft) | 63/63 debug and release including new tests | Native verification pending |
| F5.2 classes | Complete (draft) | 63/63 debug and release including new tests | Native verification pending |
| F5.3a native stdlib | Complete (draft subset) | 84/84 debug and release, 150 additional Python-oracle cases | Native verification pending |
| F5.3b–F9 | Planned | Not implemented | Not applicable |

Keep the pull request as draft until native checks and review are complete. Continue implementation in the draft branch, with exceptions and standard library as the next F5 deliverable.

## Astra 0.5.0 — modules and classes (F5.1–F5.2)

- Code checkpoint: 8a242138661261858afeb3aadcb293583afff99e.
- Offline structural checker: PASS (UTF-8, all five Cargo manifests, dependency paths, lockfile metadata and deterministic bundle).
- Official Rust Playground, stable, edition 2021: **63 tests passed, 0 failed in debug** and **63 tests passed, 0 failed in release**. Eight new integration tests cover module aliases/cache/namespaces, transitive imports, missing and circular modules, immutable exports, instance constructors/fields, bound and unbound methods, module globals, GC roots, reclamation of instance cycles, and object diagnostics.
- The suite retains the previous 150 deterministic Python oracle cases, 1,000-input parser fuzz smoke test and four benchmark output comparisons.
- The bundle generated warnings for unused items due to its single-crate test layout; no claim of clean Clippy or rustfmt results is made. The CLI module loader compiled as part of the bundle, but native CLI invocation, Cargo workspace and cross-platform verification are still pending.
- No runtime speed comparison against Python has been measured. F5.3 (exceptions and stdlib) remains planned. Keep the pull request a draft.

## F5.P performance checkpoint

- Candidate code checkpoint: cbf16522583206157d9d570cd8053fa1437b3c3a.
- Rust Playground stable, edition 2021: **67 tests passed in debug and 67 in release**, with zero failures. New checks cover reused locals, GC collection with pooled locals, checked integer fast paths and Python reference output for dictionary/class workloads.
- Two same-process release A/B benchmark executions, seven samples per implementation per case: calls took 17.03–18.27% less time, objects 7.88–8.43%, arithmetic 3.52–5.64%, dictionaries 1.93–3.65%; collection timings were inconclusive (-0.45% to +1.84% time reduction). Native Rust references matched outputs. See PERFORMANCE.md for actual medians and limitations.
- All six Python reference fixtures executed locally, and Python harness unit tests cover mocked pass/fail/output-mismatch gates. These are not native Astra-versus-Python speed tests.
- Native controlled-host A/B and Python timings, Cargo, formatting and lint gates remain pending, so the PR stays draft. No representation rewrite or new opcodes were introduced.

## Astra 0.6.0 — native standard library

- Initial code checkpoint: 3ff00111f247b1dc9e1ea4b4e69bcd26cf8c785a (80/80 tests passed in both profiles).
- Final code/test checkpoint: 0b019a9121ba6a8333e2ca3699542217bda4c1d6.
- Official Rust Playground stable, edition 2021: **84 tests passed in debug and 84 in release; zero failures**. Adds 17 tests versus the 0.5 performance checkpoint. Includes 150 new deterministic Python stdlib oracle cases (50 math, 60 statistics, 40 JSON), for a combined 300 Python-oracle programs, plus the original 1,000-input parser fuzz smoke test and six benchmark output fixtures.
- Verified native aliasing, module import without sibling files, numerical domains/overflow, sequence work budget, deterministic random state and bounded shuffle, time monotonicity, strict JSON grammar/Unicode/limits, roundtrip and cycle rejection under GC. Inventory generated from CPython 3.12.16; no claim of full Python library compatibility.
- Offline structural validation passed for six Cargo manifests, local dependency paths, lockfile metadata and reproducible bundle. Three mocked benchmark-harness Python unit tests passed. The native stdlib code uses no third-party Cargo dependencies.
- Native Cargo workspace, actual CLI invocation, MSRV, rustfmt/Clippy, cross-platform validation and 0.6 native performance recheck are still pending. Rust Playground is not a controlled same-host CPython performance test. Tkinter is a design/roadmap only; no GUI backend or window was implemented or tested. Keep the PR in draft.

## F5.3b native checkpoint — 2026-12-18

Linux x86_64. Workspace inputs retrieved from PR #1 at a3146a1 and checked against GitHub blob IDs.
The earlier toolchain blocker above is historical. All Cargo tests used the checked-in lockfile.

| Check | Result |
| --- | --- |
| Before changes, Rust 1.100.1 debug and release, Rust 1.74.0 debug | 84 passed per run |
| New pipeline cases before implementation | All eight failed as expected |
| Explicit exceptions plus verifier test, Rust 1.100.1 debug and release, Rust 1.74.0 debug | 93 passed per run |
| Local standalone bundle, Rust 1.100.1 | 93 passed |
| Release build and CLI smoke tests | hello, fibonacci, stdlib and exceptions passed. The last printed 2, negative input and 4 on separate lines. |
| Initial formatting and strict Clippy | Both failed on the baseline and feature tree |
| Initial 15-sample comparison with a3146a1, CPython 3.12.16 | Six identical outputs. Startup exceeded the 5% threshold (+10.24%). |

### Follow-up checks on the formatted tree

Applied rustfmt and four Clippy suggestions in a separate commit. The Python fixture
generators now invoke rustfmt (edition 2021). Both regenerated files matched byte for byte.
Strict workspace Clippy with all targets and locked dependencies, formatting, the structural
checker, three Python benchmark tests, release build and the five CLI examples (including
collections) passed. Native debug and release on Rust 1.100.1, debug on Rust 1.74.0 and the
local standalone test bundle each passed 93 tests.

Median process time change (%) versus the original release binary at a3146a1.
Each column uses 15 samples per program on the same Linux host, including startup.
Positive numbers indicate slower execution. All six stdout comparisons matched CPython.

| Case | Initial | Final A | Final B |
| --- | ---: | ---: | ---: |
| Arithmetic | +1.32 | +0.24 | +1.40 |
| Calls | -1.19 | -3.46 | -1.01 |
| Collections | +0.43 | -2.15 | +2.27 |
| Dictionaries | -1.01 | +1.20 | +2.80 |
| Objects | -0.03 | +3.75 | +3.07 |
| Startup | +10.24 | -8.33 | -8.97 |

Both final runs passed the 5% gate. Startup varied too much to infer a speedup.
Windows, macOS, independent review and remote CI remain separate release checks.

## F5.3b–d continuation

Native Linux debug tests covered named arguments, context unwinding, GC, packages, command arguments, denied file access, CSV, UTC and regex. Both new F5.3b pipeline cases failed before implementation. The Tk entry point was tested with GUI disabled. No display was available for an interactive window check. Cargo.lock now pins external crates. The legacy single-file Playground and A/B bundlers target the earlier dependency-free snapshot at 184d197 and are superseded by Cargo workspace tests and the executable comparison.

## F6-F9 native and cross-target checkpoint

- Linux x86_64 passed 104 tests per run on Rust 1.100.1 and 1.74.0 in both debug and release. The same suite ran four times. The 300 differential programs are cases inside the suite.
- Rustfmt, strict Clippy, release build, workspace checks, three benchmark harness tests and six CLI example runs passed. ASTC tests cover truncation, version mismatch, bad jumps and execution after source removal.
- CLI integration tests cover a stateful REPL, debugger breakpoint, formatting twice, LSP diagnostic publication and clearing, deterministic local reinstall and changed-source rejection.
- The extension passed Node syntax validation and exchanged diagnostics with the real LSP using a simulated VS Code API. The editor itself was unavailable.
- The two Tcl event paths passed a headless test with mock widgets. Real Tk reported that no display was available. This leaves visual callback checks open.
- Windows x86_64 GNU and Apple Silicon passed cargo check --workspace --all-targets --locked and cross-linking. Native execution on those systems remains open.
- The F9 dictionary transition test checks the fifth insertion and preservation of earlier keys. The final 21-sample results, including regressions against 184d197, are in PERFORMANCE.md.

## F10 — 0.7.0 development

507 tests passed in the first Linux debug run. The 400 independent fixtures in
matrix.rs cover signed division, mixed comparisons, positive and negative ranges,
aliasing, indexing and argument binding with collection pressure. Regenerate via
python tools/generate_matrix.py. A live method receiver survived 500 allocation
cycles under a low heap cap. An acyclic graph with repeated aliases now reports a
formatting work limit instead of expanding exponentially. Concatenation is capped
at 8 MiB. CLI syntax failures show the offending source and a caret.

## F11 and F12

- Linux x86_64 passed 522 tests in each of debug and release on Rust 1.100.1 and Rust 1.74.0. This includes 400 generated CPython fixtures. Run `python tools/release_check.py` and repeat the locked workspace tests with the minimum Rust toolchain.
- Rustfmt, Clippy with warnings denied, the workspace check, benchmark harness tests and seven CLI examples passed. An ASTC v1 Fibonacci image from 0.6 ran on the 0.7 VM. New images use ASTC v2.
- Tests cover checked folding, unreachable instructions, field shadowing and promotion, low-threshold collection, suspended generator handlers, closure capture, malformed bytecode, invalid syntax, slicing and evaluation order.
- Both Windows x64 GNU and macOS arm64 passed locked all-target checks and cross-linking. Native execution, visual Tk, live VS Code and independent review remain open. The Apple linker reported the missing local Apple SDK.
- [Performance](PERFORMANCE.md#f12-checkpoint) records the regression found before optimizing small instances and all final comparison results. The CPython target remains open.

## F13.1 multiline syntax

Linux x86_64 passed 530 tests in each debug and release configuration on
Rust 1.100.1 and 1.74.0. The eight new tests cover nested collections,
operator continuations, local scope, module exports, diagnostics, pipeline
ordering, short-circuit fallback, method stages and CLI integration.
The formatter was applied twice to the new example. The REPL handled a
blank line inside a list. The 0.7 binary also ran the ASTC v2 image compiled
from declarations.astra by 0.8, printing `ADM = 1750`.

Rustfmt, strict Clippy, workspace checks and eight CLI examples passed.
Windows x64 GNU and macOS arm64 passed all-target checks and cross-linking.
Native execution on those platforms remains pending. The Apple build used
Zig without a local Apple SDK.

## F16 experimental installers on Astra 0.8

The Linux x86_64 review passed 530 tests in debug and 530 in release, including 400 generated fixtures per configuration. Both installed editions and the portable Python package passed installer/test_install.py. Tests covered paths containing spaces and non-ASCII characters, REPL input, UTF-8 source, argument isolation, step limits, syntax errors, filesystem opt-in, altered payload detection and preservation of existing files. The example prints 250.0 in Astra and 250 in Python.

Windows x64 and macOS arm64 installers were cross-linked. The Windows resource directory includes an asInvoker manifest. Native execution of these installers, the Windows dialog and the Tk window still require validation. No signing or notarization was performed.
