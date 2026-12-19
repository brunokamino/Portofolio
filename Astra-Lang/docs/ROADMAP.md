# Astra engineering roadmap and quality gates

## Current status — 0.12.0 development

F5.3b and F5.3c have working subsets documented in LANGUAGE.md and STDLIB.md.
F5.3d has one modal Tcl/Tk button. Visual checks and a general widget API remain open.
F6 adds ASTC v1 and live object limits. F7 covers local tooling and locked single-file modules.
F8 includes time and peak memory measurements. Startup and collection performance remain release risks.
F9 produces experimental archives. See [release checks](RELEASE.md) for remaining gates.
Keep the PR in draft until native validation and independent review are complete.

F10–F12 are implemented as experimental subsets in 0.7. See the
[language limits](LANGUAGE.md#f12-language-subset-in-07), [validation](VALIDATION.md#f11-and-f12)
and [performance comparison](PERFORMANCE.md#f12-checkpoint).
Keep native Windows and macOS runs, visual checks, independent review
and the 80% CPython performance target as open gates.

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
- Use [the summary checklist](PR_TEMPLATE.md) in each new or updated pull request. Publish a reviewable commit and record gate results. Open PR; merge only when required gates are green (or leave explicitly unverified).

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
| F5.3b Language ergonomics and exceptions | Explicit try/except/raise, keyword/default arguments, from-import, packages, tuple/bytes/set, context managers | Exceptions unwind across frames; resource limits remain fatal; contracts tested |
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

Use tools/release_check.py on each native release host. The old Playground bundler applies to 184d197 only. GitHub Actions is documented as blocked by the account billing status; do not interpret that as a compiler failure.

## Validation evidence

The report at [VALIDATION.md](VALIDATION.md) records each executed check and any blockers. Every new stage extends the tests and report.

See [STDLIB.md](STDLIB.md) for the prioritized library roadmap and [STDLIB_INVENTORY.md](STDLIB_INVENTORY.md) for the CPython module-name inventory. Development may continue on the draft branch; the native performance and correctness gates still block stable release/merge.

## Astra 0.7 development cycle

| Stage | Scope | Evidence required |
| --- | --- | --- |
| F10 | Diagnostics, bounded work, GC roots and 500+ tests | Rust stable and MSRV, native and cross-platform status, baseline comparison |
| F11 | Checked folding, unreachable code, dispatch caches, calls, allocations and register-VM evaluation | Same-host output, time and memory comparisons against 0.6 and CPython |
| F12 | Comprehensions, lambdas, f-strings, slices, inheritance, decorators, generators, match, type hints, exceptions, augmented assignments and methods | Executable examples, negative tests, ASTC round trips and scope checks |

## Astra 0.8 development cycle

F13.1 adds multiline expressions, declaration groups, None fallback and
pipelines. See [declarations.astra](../examples/declarations.astra) and
[language rules](LANGUAGE.md#f131-multiline-expressions-and-declarations).

## Astra 0.9 development cycle

- F13.2–6 — dictionary methods, comprehensions, unpacking, membership and sequence functions.
- F13.7–9 — adaptive execution, guarded slot cache and reusable GC buffers.
- F13.10 — evaluated a local accumulator and retained the stack VM.
- F14 — in-memory queries, numeric vectors, attempt and parallel for.
- Objects — lexical super, static methods and ancestry checks.

See [scope](ASTRA_09.md) and [review](REVISAO_09.md).

## F15 · Astra 0.10

- VM dispatch for checked integer expressions, indexed stores and cached method access.
- Compact object fields and capacity-aware dictionary creation.
- Class methods, inherited factories, dynamic class lookup and ASTC 4 validation.
- [Examples, measurements and limits](F15.md).

## F16 · Astra 0.11 · per-user distribution

- Implemented explicit upgrade, rollback and streamed verification for both installer editions. [Installation guide](INSTALACAO.md).
- Revisited F14 query allocations and F15 class method dispatch in isolated workers. [Benchmarks and validation](F16.md).
- Open work includes native Windows and macOS installation tests, signing and macOS notarization.

## Astra 0.12 · F17–F19

- F17 — reduce lexer and parser allocation, reuse compiler strings, measure end-to-end checks and ASTC size.
- F18 — opt-in local inference and runtime contracts in source builds.
- F19 — nominal interfaces, inherited accessors, lexical private fields and methods.
- [Examples, compatibility and review](F17_F19.md). Native Windows and macOS installer runs and signing from F16 are still pending.

## Astra 0.12 · F20 · gradual type checking

- [Branch inference and parameter checks](F20.md) under the existing --types flag.
- Track common assignments across if/else and exhaustive match. Keep dynamic checks for incomplete or divergent paths.
- Follow-up candidates include direct calls with known signatures, isolated loop analysis and diagnostic locations for individual default values. Native validation and independent review remain open.

## Astra 0.12 · F21–F25 · 19/12/2026

| Stage | Implemented scope | Remaining work |
|---|---|---|
| F21 | Borrowed min/max and range endpoints, checked dictionary updates | More collection shapes and longer workloads |
| F22 | Direct call checks, list and dict element contracts | Nested types, tracking mutations through aliases |
| F23 | Generic functions and methods with one T, string enums, simple attribute patterns | Generic classes, multiple type variables and exhaustive matching |
| F24 | Range partitions and moving scalar inputs to isolated workers | Larger data sources and reductions |
| F25 | Seven math/statistics functions, streaming, median selection, regex reuse and CSV record reuse | Broader workload coverage and native validation on other hosts |

[Portuguese guide](F21_F25.md) · [Dated review and performance evidence](../validation/f21-f25/REVISAO.md). This remains a development build.

## F26 e F27 · Revisão de 19/12/2026

- F26 prioriza confiabilidade, especificação e validação dos exemplos. A promoção depende de CI e testes nativos nas três plataformas.
- F27 cobre semântica de fluxo e operações numéricas com [limites documentados](F26_F27.md).
- O perfil de objetos antecipa parte da F29. A [avaliação de matrizes](../validation/f26-f27/REVISAO.md) propõe uma biblioteca numérica separada. O protótipo Rust continua isolado do runtime.

## F28 · Biblioteca numérica AstraNum · 19/12/2026

A [referência](ASTRANUM.md) descreve a primeira versão. O [diário](../validation/f28/REVISAO.md) separa medidas da VM, memória residente e validação de resultados.

| Etapa | Entrega | Escopo verificado |
|---|---|---|
| F28.1 | dot sem lista de produtos | Listas e vetores emprestados, comprimentos e estouro |
| F28.2 | Arrays homogêneos | int64, float64, vetores, matrizes e transposição sem cópia |
| F28.3 | matmul nativo | Formatos retangulares, blocos, dimensões vazias e resultados finitos |
| F28.4 | Orçamento de memória | Limite em bytes dos buffers e recuperação via coletor |
| F28.5 | Broadcasting | Escalar, vetor e matriz, expansão de eixos unitários |
| F28.6 | SIMD e threads | Vetorização automática confirmada em Linux x64, partição por linhas de 1 a 8 threads |
| F28.7 | Ensaios | NumPy, CPython, Astra vetorial e Rust isolado, amostras brutas e testes de regressão |

Próxima avaliação sugerida — reduzir conversões de listas, medir reaproveitamento seguro da saída e testar blocos por colunas para diminuir a diferença em relação ao NumPy. O escopo atual mantém arrays imutáveis de uma ou duas dimensões.
