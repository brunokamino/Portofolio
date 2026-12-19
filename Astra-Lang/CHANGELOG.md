# Changelog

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
