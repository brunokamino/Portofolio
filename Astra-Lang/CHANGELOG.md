# Changelog

## 0.6.0 Development

- F5.3b adds keyword calls, scalar defaults, from-imports, packages, context cleanup and immutable tuple, bytes and set snapshots.
- F5.3c adds bounded automation modules. F5.3d uses a modal Tcl/Tk adapter with explicit opt-in.
- F6 adds verified ASTC images and an optional live object cap. F7 brings a REPL, formatter, debugger, LSP client and server, and locked local installs.
- F8 fuses loop dispatch and reuses field keys. F9 adds native validation and experimental distribution tooling.
- Fixed Rust 1.74 dependency resolution, stale handlers on control flow exits and CLI discovery of imports inside protected suites.

- F5.3b adds explicit raise and try/except, verified handler edges, cross-frame unwinding and an exception example.

- Independent native library crate and immutable module registry.
- First subsets of math, statistics, random, time and json; bounded native sequence and JSON operations.
- Python standard library coverage inventory and roadmap for automation, data, GUI, networking and advanced modules.

## 0.5.0 Development — performance checkpoint

- Bounded reusable call-local storage, direct argument movement and checked integer fast paths.
- Two in-process A/B benchmark rounds against the previous VM, with equivalent native Rust references.
- Native Python comparison and configurable baseline regression gate in the benchmark harness.
- Full debug/release regression suite; native workspace/host performance verification remains pending.

## 0.5.0 Development

- Local sibling module resolution, isolated namespaces, import aliases and one-time initialization.
- Classes with positional initializers, instance attributes and bound methods.
- Instance and bound-method GC roots, cycle collection, and regression tests.
- Explicit restrictions on inheritance, circular imports and exception handling.

## 0.4.0 Development

- Mutable lists and insertion-ordered dictionaries; indexed reads/writes, aliases and builtin len/append/keys.
- Collection and Unicode string iteration; structural cycle-aware collection equality and display.
- VM-owned heap with non-moving mark/sweep GC, free-slot reuse and runtime metrics.
- Deterministic Python-oracle fixtures, benchmark programs and validation tooling.

## 0.3.0 Development

- Lazy range objects, for/in, break/continue, nested-loop cleanup and return cleanup.

## 0.2.0 Development

- Functions, positional parameters, lexical local slots, recursion, first-class function values and bounded VM call frames.

## 0.1.0 Foundation

- Lexer, parser, AST, compiler, bytecode VM, arithmetic, control flow and CLI.
- Bytecode structural/dataflow verifier, parser resource guards and baseline integration tests.
