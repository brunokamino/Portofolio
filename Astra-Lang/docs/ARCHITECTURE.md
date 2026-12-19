# Architecture — Astra v0.8 Development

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
- Bytecode uses Rust enums in memory and versioned ASTC images on disk.
- VM executes a program via a program counter in each call frame, shared operand stack, vector of optional global values and per-frame local slots. Branches peek rather than consume; the compiler emits matching Pop operations. Undefined variables, overflow, division by zero and malformed indices are runtime errors.
- Strings currently use owned Rust String; value cloning is simple but may allocate. Lists and dictionaries use shared VM heap handles.
- Tests cover syntax checks, complete source-to-VM pipelines and basic malformed bytecode.

## Runtime conventions

Each expression leaves one value on the stack. StoreGlobal, Print and Pop consume their values. Statements leave the stack balanced. Conditional jumps only inspect the top value; both paths explicitly remove it where required. Short-circuit logical operators retain the original operand when they skip the right expression.

The VM checks jumps and operand availability at runtime. F1 adds a control-flow stack-height verifier and operand validation before execution, including unreachable instruction operands and invalid fallthrough. The ASTC loader verifies decoded bytecode. Class and module metadata and attribute operands are verified before VM execution.

## Planned boundaries

| Component | Plan |
| --- | --- |
| Semantic analyzer | Resolve locals, lexical scopes and validate declarations |
| Function runtime | Call frames, arguments, returns, closures |
| Bytecode codec | Versioned magic header, portable opcodes, limits and validation before execution |
| Optimizer | Constant folding that preserves errors, dead code and peephole optimizations |
| Runtime object model | Collections, modules, instances, functions, exceptions |
| Memory manager | Extend the existing heap/mark-sweep roots for new object types, profile memory and introduce resource limits |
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

## Function runtime (F2)

Each function has a separate instruction chunk, arity and ordered local slots. The module creates function references from the global constants table. The compiler reserves the function name globally before compiling and resolves assigned names/parameters to local slots.
A call consumes callee + arguments from the caller operand stack, then pushes a frame with its own instruction pointer, local slots and stack base. Return consumes exactly one operand and restores the caller with the returned value. The bytecode verifier analyzes each chunk in isolation; calls have a known stack effect and function-only opcodes are rejected in the module. Call depth is bounded.

## Iteration runtime (F3)

Ranges are immutable triples; a range iterator keeps its own next index and advances with checked arithmetic. GetIter consumes a range and produces an internal iterator. IterNext keeps the iterator on the stack and pushes a value-or-None and a boolean, so both outcomes have the same stack effect. F8 emits ForLocal or ForGlobal to advance and bind in one instruction. The legacy IterNext remains supported for earlier ASTC images. DropBelowTop preserves a return value while removing active iterators before Return. The verifier validates operand counts while the VM checks dynamic value types.

## Heap and collections (F4)

The VM heap uses stable numeric handles identifying tagged list and dictionary objects. Lists store vectors of values; dictionaries combine ordered key/value entries with a hash index. References may form cycles without using cyclic Rust Rc ownership. The object arena owns each object once; F4.1 adds early reclamation with slot reuse.
Runtime-aware formatting, structural equality, truthiness and indexing resolve handles through the heap. Equality uses an iterative pair worklist and a visited set; rendering detects cycles and caps nesting depth. These decisions enable the mark/sweep collector; roots include globals, call-frame locals, operand stacks and iterators.

## Garbage collection and stats (F4.1)

A non-moving mark/sweep collector runs between instructions, after a configurable allocation threshold (default 256; grows with live-set size). It traverses the root graph iteratively, including references embedded in active list/dict iterators. It sweeps unreachable slots into a free list, reuses slots on subsequent allocations and tracks allocations, collections, reclaimed objects, live/peak objects and arena slots. Heap references cannot appear in bytecode constants, so the root set covers the runtime values.
This draft collector does not collect Rust strings individually, compact arena capacity, enforce a memory ceiling, or support finalizers/weak refs. Its correctness depends on extending root discovery when closures or modules are introduced.

## Modules and classes (F5.1–F5.2)

The CLI discovers local imports recursively, parses each sibling module and passes a deterministic module map to the compiler. Its initializer is emitted into a separate zero-argument function chunk; symbols are allocated as qualified global slots. ImportModule executes the initializer on its first use and caches the module object; re-entrant initialization is rejected. Export metadata maps public names to global slots.

Classes use immutable metadata with method function IDs. Instances hold a class ID and dynamic field map in the existing heap. GetAttr resolves fields or methods, producing a bound method when needed; StoreAttr writes an instance field. Constructors and module initialization use distinguished frame return continuations to deliver an instance or module instead of the raw return value. The GC roots include bound-method receivers and pending constructor instances, and instance fields are traced even through cycles. The verifier checks class/method references, module initializer/export references, attribute name constants and the stack effects of the new instructions.

## Measured VM optimization checkpoint (F5.P)

Frames now recycle bounded, cleared local-slot vectors (at most 32 retained vectors, each capacity at most 1024); arguments move directly from the operand stack into the local slots without an intermediary allocation. Recycled slots contain no values and therefore are not GC roots. Integer Add/Sub/Mul use checked in-place operations when both operand tags are integers; dynamic and overflow behavior remain unchanged. The bytecode API and verifier stack effects remain identical. See PERFORMANCE.md for timing evidence and the native measurement gate.

## Native standard library (F5.3a)

An immutable NativeModule/NativeFunction registry lives with bytecode metadata.
Compiler imports native names as constant module values; local sibling loading
skips those names. Existing GetAttr resolves native exports; Call dispatches via
Builtin::Native. Thus no new opcodes, jumps or stack effects are required.
The astra-stdlib crate implements pure numerical, random/time state and JSON
operations; VM-owned collections are accessed only through the native bridge. State
is per VM, clocks initialize lazily; native sequence and JSON operations are bounded,
debit estimated work from the step budget and cannot run GC mid-instruction.
The standard-library registry extends the Value/Builtin representation, so native
benchmarks must be repeated before claims about 0.6 performance. File and desktop access require separate opt-ins.

## F6 native program images

`astra build file.astra` writes file.astc with embedded module bytecode. The first
eight bytes are ASTC, version byte 5 (versions 1 through 4 remain readable) and three reserved zero bytes. A little-endian
u32 payload length precedes tagged UTF-8 JSON. Decoding enforces an 8 MiB image
cap, checks version, length, operands, stack states and handler joins. Heap
handles cannot be imported as constants. Use run, check or disassemble on the image.
Treat compiled programs as executable code. Validation does not provide a sandbox.
The optional --max-objects limit checks live arena objects after GC at instruction
boundaries. It does not cap bytes or transient allocations. Combine with --max-steps.

## F10–F12 execution changes

Constant folding uses checked integer arithmetic. A failed fold leaves the
runtime diagnostic intact. A reachability walk remaps function jumps after
local name analysis. Module code retains stable offsets for the REPL.

Captured environments and native bound receivers are traced heap objects.
A generator owns either a suspended frame, a running marker or an exhausted
marker. A suspended frame includes locals, the operand stack and relative
exception handler offsets. During iteration the caller keeps the generator
rooted while the VM restores its frame. Yield saves the frame again and
binds the caller's target. Recursive resumption is rejected.

## F13.1 logical lines and expressions

The lexer tracks expected closing delimiters with source spans. Physical
line breaks inside delimiters and after continuation operators do not emit
indentation changes. The REPL uses the same scanner for incomplete input.
The parser expands a vars group into ordinary assignments, retaining the
location of each name. A pipeline emits its input before the callee, then
Rotate2 and the usual Call or CallKw. Coalescing uses a conditional jump
after comparison with None. Both expressions use verified ASTC v2 instructions.

## 0.9

ASTC 3 adds unpack, recovery and parallel execution instructions. Parent indices must precede their children. The on-disk program is immutable during specialization. After warm-up, guarded runs of up to 512 operations can use a local accumulator and cached dictionary slots. The normal dispatcher handles misses. See [measurements](REVISAO_09.md).

## 0.10

ASTC 4 stores class method IDs separately from static method IDs. Older images default to an empty class method list. A bound class method captures a class ID and a function ID. Neither is a heap reference. Method lookup starts at the lexical parent for super calls, with the dynamic class passed to a class method. Instance fields always take precedence over cached methods.

Field keys use the first matching string constant in the append-only program. The first field lives inside the arena slot. Two through four fields use a vector and the fifth promotes the instance to a hash map. All representations trace their values during collection. See [F15](F15.md).

## 0.12

ASTC 5 adds CheckType, method signature annotations, interface IDs and property accessors. The verifier validates contract references, parameter names and arity, annotations and accessor shapes before dispatch. Getter and setter frames use the VM call limit and the regular collector roots. Names that could refer to accessors or required methods fall back to ordinary dispatch on writes. Private names use the lexical class index, which stays stable in append-only sessions.
