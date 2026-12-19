# Performance gate before expanding Astra

## Decision

Move performance work ahead of F5.3 (exceptions and the standard library). Avoid an unmeasured rewrite: preserve the parsed language, compiler/bytecode API, checked arithmetic, diagnostics, GC invariants and step-budget semantics. Establish native same-host comparisons and profile hot paths before committing to a new Value layout, compact encoding, superinstructions, specialization, register VM or JIT. A source-level speed claim needs identical outputs and a reproducible workload.

## Measured A/B experiment — 2026-12-18

- Baseline VM: commit `e704bb2bbe9035ce9bf234e1404e70f565fb7414`.
- Candidate VM and exact generated benchmark/test bundles: `cbf16522583206157d9d570cd8053fa1437b3c3a`.
- Official Rust Playground, stable channel, edition 2021, release. Each round ran both VMs and equivalent native Rust reference functions in the **same executable**, sharing compiler and bytecode. One untimed warm-up, seven measured samples per implementation per case, rotating order, exact stdout checks and equal VM instruction counts. Repeated in a second execution. VM times include initialization, verification and execution; parsing/compilation and process startup are excluded. Native reference functions use static types, so they are lower-overhead comparison kernels rather than a general language runtime.
- Native Rust times below are not expected targets for a dynamically typed VM. Host hardware and stable rustc version were not exposed by this run; remote resource variability limits precision.
- Two changes were tested together: bounded local-slot recycling/direct argument transfer and a checked integer Add/Sub/Mul fast path. No causal attribution to one change is made; the measured combined effect supports retaining the pair in the development branch. No opcodes/semantics changed.

| Workload | VM instructions | Old R1 (ms) | New R1 (ms) | Old R2 (ms) | New R2 (ms) | R1/R2 time reduction | Native Rust R1/R2 (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| arithmetic | 1,300,014 | 13.101 | 12.363 | 12.804 | 12.353 | 5.64% / 3.52% | 0.113 / 0.113 |
| calls | 1,700,016 | 22.025 | 18.002 | 21.448 | 17.796 | 18.27% / 17.03% | 0.163 / 0.163 |
| collections | 2,300,027 | 24.655 | 24.200 | 24.093 | 24.201 | 1.84% / -0.45% | 0.123 / 0.124 |
| dictionaries | 1,150,023 | 19.217 | 18.845 | 19.819 | 19.095 | 1.93% / 3.65% | 1.416 / 1.415 |
| objects | 1,150,027 | 19.068 | 17.460 | 18.089 | 16.664 | 8.43% / 7.88% | 0.104 / 0.102 |

Time reduction = 100 × (old − new) / old. Calls were 1.20–1.22× as fast as baseline. Four workloads improved in both runs; collections varied within about 2%, so its improvement is inconclusive. No case regressed more than 5% in either run. These are hosted microbenchmarks, not a native CLI/CI gate or a Python speed result.

All six benchmark fixtures matched CPython 3.12.16 reference output locally (including startup), but Rust is absent from that host. **No cross-host ratio between Python and Astra is reported.** A same-host native comparison remains required; the previous 5–10× aspirations are explicitly not acceptance promises.

## Reproduce on a native Rust + Python host

From the repository root, build the baseline in a separate worktree, using the same compiler and profile as the candidate:
```bash
git worktree add --detach ../astra-baseline e704bb2bbe9035ce9bf234e1404e70f565fb7414
cargo build --release --manifest-path ../astra-baseline/Astra-Lang/Cargo.toml -p astra
cd Astra-Lang
python tools/benchmark.py --runs 15 --baseline-exe ../../astra-baseline/Astra-Lang/target/release/astra --max-regression-pct 5 --json perf-native.json
```
Adjust the executable path if CARGO_TARGET_DIR is overridden; on Windows use astra.exe. `--python-exe` selects a specific Python executable. Build the baseline and candidate using identical flags, pin versions, run on an otherwise idle machine, repeat the report and inspect sample variation before making a decision. Each case verifies stdout; a regression above the configured threshold returns exit status 1. This process-level measurement includes startup (unlike the in-process experiment), so ratios cannot be mixed.

To regenerate the in-process A/B runner, with that worktree still present:
```bash
python tools/bundle_perf.py ../../astra-baseline/Astra-Lang/crates/vm/src validation/perf.rs
rustc --edition=2021 -C opt-level=3 validation/perf.rs -o validation/perf
./validation/perf
```
The generator assumes the baseline VM has the same bytecode API. Full sample arrays are printed in nanoseconds. It does not require external packages. Do not treat the hosted result as a reproducible controlled-hardware threshold.

## Core quality gate

1. Run all correctness tests in debug and release, including Python-oracle checks, fuzz smoke tests, GC lifecycle, overflow and call-frame tests.
2. Check the five steady-state workloads plus startup on the same host using version-pinned binaries. Reject output changes; flag median regressions >5% for review and rerun before accepting a change. Never silently relax a gate.
3. Capture instruction counts, wall time, allocation/GC stats and live/peak heap values. Track the native baseline and variance; use profiler results to select a single next optimization.
4. Before changing the VM representation, profile dispatch/Value size and copy cost, frame allocations, dictionary and method lookup, and GC pauses. Consider compact bytecode, string interning/cache and specialized opcodes only when data supports them; document compatibility and verifier changes first.
5. Preserve the draft branch and complete native Cargo, MSRV, rustfmt and Clippy checks before merge. Do not proceed to a stable higher version until the native and performance gates have evidence.

### Next candidates, in priority order

- Separate parse/compile/verify/startup versus VM execution and quantify overhead per opcode; benchmark on a pinned native host.
- Investigate collection indexing/dict hashing/temporary string allocations and bound-method creation with focused tests.
- Profile data layout and interpreter dispatch. Decide whether to keep the enum/stack layout or prototype a compact representation behind a validated bytecode boundary. Do not ship a JIT or unsafe hot path based on these microbenchmarks alone.
- Recheck GC pressure and memory retention in long-lived programs before expanding exceptions, library allocations or concurrency.


## Compatibility note for 0.6 and later

The original A/B generator requires a matching bytecode API. To reproduce the
recorded 0.5 experiment, run it from the tested 0.5 candidate checkpoint
(`cbf16522583206157d9d570cd8053fa1437b3c3a`) against its recorded 0.5 baseline.
Astra 0.6 adds native module and builtin enum variants; mixing a legacy VM source
with the new registry would not be a valid same-API comparison. Use two
separately built native executable versions for cross-version comparison.
