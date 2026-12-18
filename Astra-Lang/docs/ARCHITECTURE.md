# Architecture — Astra v0.1 Foundation

## Design goals

- Python-inspired, independent language; no mandatory Python compatibility.
- Standalone Rust toolchain and runtime.
- Clear versioned language semantics and actionable diagnostics.
- Safe Rust by default; optimize after benchmarks rather than assume speed.
- Portable implementation without third-party dependencies in Foundation.

## Pipeline

```mermaid
flowchart TD
    S[".astra source"] --> L["Lexer: tokens + source positions"]
    L --> P["Pratt parser: expressions + statements"]
    P --> A["Abstract syntax tree"]
    A --> C["Bytecode compiler"]
    C --> B["Program: instructions, constants, globals"]
    B --> V["Stack VM"]
    V --> O["Output / runtime diagnostics"]
```

## Current components

- Lexer emits indentation and dedentation, explicit end-of-line and EOF, and literal/keyword/operator tokens. AST carries source spans.
- Parser uses precedence climbing (Pratt-style) and recursive statement suites.
- Compiler turns identifiers into numeric global slots and patches forward branch targets. Each instruction carries its source position.
- Bytecode is a Rust enum, not yet a stable compact binary layout or portable file format.
- VM executes a program via a program counter, operand stack and vector of optional global values. Branches peek rather than consume; the compiler emits matching Pop operations. Undefined variables, overflow, division by zero and malformed indices are runtime errors.
- Strings currently use owned Rust String; value cloning is simple but may allocate. No shared object heap yet.
- Tests cover syntax checks, complete source-to-VM pipelines and basic malformed bytecode.

## Runtime conventions

Each expression leaves one value on the stack. StoreGlobal, Print and Pop consume their values. Statements leave the stack balanced. Conditional jumps only inspect the top value; both paths explicitly remove it where required. Short-circuit logical operators retain the original operand when they skip the right expression.

The VM checks jumps and operand availability at runtime. F1 adds a control-flow stack-height verifier and operand validation before execution, including unreachable instruction operands and invalid fallthrough. Binary encoding and semantic verification of a future object heap remain planned.

## Planned boundaries

| Component | Plan |
| --- | --- |
| Semantic analyzer | Resolve locals, lexical scopes and validate declarations |
| Function runtime | Call frames, arguments, returns, closures |
| Bytecode codec | Versioned magic header, portable opcodes, limits and validation before execution |
| Optimizer | Constant folding that preserves errors, dead code and peephole optimizations |
| Runtime object model | Collections, modules, instances, functions, exceptions |
| Memory manager | Explicit heap and handles; select tracing GC after object graph design |
| Standard library | IO, math, strings, collections, path and time APIs |
| Module loader | Deterministic resolution, imports and module caching |
| Package manager | Manifest, lockfile, registry format and reproducible resolution |
| FFI | Deliberate native ABI, unsafe boundary and ownership specification |
| Concurrency | Design thread/task semantics and GC synchronization; do not assume absence of global locks |
| JIT | Investigate only after interpreter profiling and verified semantics |
| Developer tools | Multiline REPL, formatter, debugger, LSP and editor syntax |
| Testing | Golden tests, fuzzing for parsers, malformed bytecode verification and benchmarks |

## Roadmap

1. Foundation: lexer/parser, AST, bytecode compiler and a stack VM with basic control flow.
2. Execution model: lexical scopes, user functions and stack frames; add for/range and returns.
3. Objects: lists, dictionaries, strings, modules, object model and memory management.
4. Tooling: diagnostics, formatters, multiline REPL and a validated binary format (.astc).
5. Optimization: profiling, benchmark baselines, compact opcodes, constant folding, cached lookups and instruction specialization.
6. Ecosystem: package management, FFI, LSP, standard library, and exploration of concurrency/JIT.

Performance gates: compare semantically equivalent programs with a pinned CPython version, the same inputs, release builds and reported hardware. Measure wall time, allocations and memory for arithmetic loops, function calls, collections and startup independently. Publish results including regressions and limitations.
