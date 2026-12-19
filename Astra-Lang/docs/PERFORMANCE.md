# Performance gate before expanding Astra

[Resultados da Astra 0.12 contra o CPython em Linux, macOS e Windows](BENCHMARKS.md). Abaixo estão os experimentos anteriores e os critérios usados durante o desenvolvimento.

[Astra 0.12 · F17–F19 — compilador, tipos e orientação a objetos](F17_F19.md)

[Astra 0.11 · F16 — atualização, regressões e medições de consultas](F16.md)

[Astra 0.10 · F15 — fábricas herdadas, memória, testes e desempenho](F15.md)

[0.9 — metodologia, resultados, logs e limitações](REVISAO_09.md)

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

## F8 — Linux x86_64, Rust 1.100.1, CPython 3.12.16

The line profiler at ee15f70 recorded 500,009 instructions on the 100,000-iteration
arithmetic loop header. ForGlobal and ForLocal bind the next item or jump to shared
cleanup without temporary boolean and sentinel values. This removed 300,003 dispatches
from that workload. The verifier validates the target, destination slot and both
control-flow edges. Step budgets count the new instructions. Repeated field writes
also reuse the existing string key.

Two 15-sample comparisons of the loop change alone against ee15f70 reduced median
arithmetic time by 15.87% and 16.15%. Startup changed by +0.16% and +10.10%.
The F8 candidate with both changes used 21 samples per case per comparison,
including startup. The first two timing columns are from the same run as the F7
comparison. The last percentage is from a separate run against 184d197, before
automation and tooling. Positive changes are slower. Every stdout matched.

| Case | Astra ms | Python ms | vs F7 | vs 184d197 | Observed peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Arithmetic | 13.827 | 17.480 | -14.72% | -9.88% | 2680 |
| Calls | 19.631 | 20.855 | -19.44% | -8.89% | 2868 |
| Collections | 33.033 | 24.012 | -7.88% | +2.25% | 2848 |
| Dictionaries | 25.051 | 15.867 | -4.92% | +2.68% | 2840 |
| Objects | 22.338 | 15.722 | -9.61% | -2.21% | 2856 |
| Startup | 1.264 | 9.590 | +0.93% | +13.59% | 2708 |

The F7 comparison passed the 5% gate. **Startup failed the same gate against
184d197**. Keep the release in draft. Use tools/benchmark.py with --runs 21 and
--baseline-exe, then run python tools/memory.py target/release/astra separately.
Memory is the median of seven sampled Linux VmHWM readings. Sampling can miss
a short process's true peak. These small programs cannot establish general speed.


## F9 package candidate

The distribution uses Tcl/Tk directly. A follow-up optimization scans up to
four dictionary entries before creating a hash index for larger dictionaries.
A new test verifies replacement and ordering across that transition. Each
comparison used 21 samples per case with Rust 1.100.1. Times and memory below
refer to the release configuration, with a separate run for each baseline.
The time columns are from the 184d197 comparison. All program outputs matched.

| Program | Astra ms | CPython ms | vs 184d197 | vs F7 | Peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| arithmetic | 14.041 | 16.967 | -7.37% | -16.07% | 2832 |
| calls | 19.987 | 21.558 | -5.14% | -19.51% | 2832 |
| collections | 32.821 | 24.526 | +5.76% | -9.46% | 2864 |
| dictionaries | 20.599 | 18.185 | -16.37% | -21.19% | 2848 |
| objects | 22.534 | 15.885 | -0.22% | -9.08% | 2860 |
| startup | 1.314 | 9.442 | +13.28% | +6.96% | 2812 |

**The 5% gate remains open.** Startup exceeded it against both baselines.
Collections also exceeded it against 184d197. A separate trial with ThinLTO
and one code generation unit exceeded the gate in five workloads, so the
release configuration was left unchanged. A preliminary run with a different
toolchain writing to the same target directory was excluded. The binary was
rebuilt and checked byte for byte before and after the reported timing runs.

## F11 compiler and dispatch experiment

Compared with the F9 binary from 5d89b56 on Linux x86_64 using the same Rust
1.100.1 release compiler and 15 process samples per program. All outputs
matched CPython. Median changes at F11 were arithmetic -12.3%, calls -3.9%,
collections -23.6%, dictionaries +0.3%, objects -0.5% and startup -3.6%.

The compiler folds checked integer arithmetic and prunes unreachable function
instructions after scope analysis. Dynamic field lookups precede the bounded
method cache. One-argument calls move the operand straight into its local slot.
IndexGlobals tests a register-style instruction using two verified slot indices.
The measured collection improvement includes positive-integer modulo and index
fast paths. It does not isolate the effect of dispatch. Keep the stack VM until
a full register design demonstrates broader gains against these workloads.

## F12 checkpoint

Linux x86_64, Rust 1.100.1 release, CPython 3.12.16. The table shows median
wall time in milliseconds over 31 process launches per case, including
startup. Negative changes indicate less time than the F9 executable built
from 5d89b56. Peak RSS is the median of seven separate VmHWM samples in KiB.
All six programs printed the expected output.

| Program | F9 ms | F12 ms | Change | Python ms | F9 KiB | F12 KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| arithmetic | 13.017 | 12.905 | -0.9% | 15.912 | 2756 | 2920 |
| calls | 19.285 | 20.227 | +4.9% | 19.400 | 2884 | 2852 |
| collections | 30.429 | 25.747 | -15.4% | 23.366 | 2860 | 2976 |
| dictionaries | 20.233 | 20.912 | +3.4% | 17.187 | 2840 | 2920 |
| objects | 22.697 | 20.191 | -11.0% | 16.416 | 2900 | 2908 |
| startup | 1.169 | 1.157 | -1.0% | 9.547 | 2808 | 2904 |

Before the field storage change, objects took 16.2% longer than F9 in a
15-sample run and 10.7% longer in a 31-sample repeat. Instances now scan
up to four fields directly and switch to a hash map at the fifth field.
The final run passed the 5% regression threshold. Calls sit close to the
threshold and need more measurements on independent hosts. Astra beat
CPython in two of six cases, below the experimental 80% target.

Run `python tools/benchmark.py --skip-build --baseline-exe /path/to/astra9 --runs 31`
after building both releases. Measure each binary separately with
`python tools/memory.py target/release/astra`. Peak RSS includes process
overhead. Results on this shared host do not establish cross-platform speed.
