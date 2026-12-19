# Astra standard-library roadmap

[Native automation APIs, permissions and examples (PT-BR)](NATIVAS.md)

Reference: [Python 3.14 standard library](https://docs.python.org/3.14/library/index.html).
Astra implements independently designed subsets of familiar APIs in Rust and
eventually Astra itself. The core runs independently of CPython. The optional desktop adapter uses Tcl/Tk. The [inventory](STDLIB_INVENTORY.md)
lists 212 non-underscore top-level names in the local CPython 3.12 snapshot
(including platform-specific/deprecated modules). API coverage is not a percentage
of all of Python.

## F28 · 19/12/2026

[AstraNum](ASTRANUM.md) adds 15 native calls for vectors and matrices, including dot and matmul. The runtime requires no Python packages.

## F25 · 19/12/2026

Seven additions bring the registry to 74 native functions across 14 modules, plus three constants. See [API examples and limits](F21_F25.md) and [timing and memory](../validation/f21-f25/REVISAO.md).

## Available in 0.12.0 development

[Guia prático em português](GUIA_PT_BR.md) · 15 modules, 89 functions and three constants, including the optional Tk adapter. The first five modules appear below. See [automation](#f53c-initial-automation-apis) and [desktop](#f53d-experimental-desktop) for nine more modules.

| Module | Native functions | Still missing |
| --- | --- | --- |
| math | sqrt, exp, log, log2, log10, pow, sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh, degrees, radians, ceil, floor, trunc, fabs, hypot, factorial, gcd, lcm, isqrt, isfinite, isclose, fsum, prod, expm1, log1p, fmod, copysign; constants pi, e, tau | comb, perm, remainder, erf, gamma; special-value policy |
| statistics | mean, fmean, median, median_low, median_high, variance, pvariance, stdev, pstdev | mode, multimode, quantiles, geometric/harmonic mean, covariance, correlation, regression, Decimal/Fraction |
| random | seed, random, randint, randrange, uniform, choice, shuffle | choices/sample, Gaussian and other distributions, generator instances and OS entropy |
| time | time, monotonic, perf_counter | sleep/scheduler, time_ns, calendar formatting and timezone behavior |
| json | loads, dumps | stream dump/load, keyword options, custom serialization, pretty formatting |

The original five modules have 56 functions and three constants. F5.3c adds 17 functions across eight modules. The optional Tk adapter adds one call.

### Contracts and intended differences

- Import names above are reserved. `import math as m` and imports inside functions
  work without additional files. Native module objects and exports are read-only.
- Native modules use existing Constant/GetAttr/Call instructions, an immutable
  typed registry, a separate `astra-stdlib` crate, and a thin VM collection bridge.
  The current Cargo dependency set is pinned in Cargo.lock.
- Integers remain checked i64 and floating numbers finite f64 (no arbitrary-size
  Python int, NaN/infinity or implicit bool arithmetic). Math returns runtime
  diagnostics for domains/overflow. factorial accepts 0..20; gcd/lcm take two
  integers, hypot two arguments, isclose accepts positional optional tolerances.
- Numeric sequences accept lists and ranges of at most 100,000 items. Statistical
  functions return f64 (even when the Python result would be an int); precision
  can differ for large integers, underflow and extreme inputs. Compensated summation
  reduces ordinary roundoff; results are not guaranteed identical to Python's
  arbitrary-precision intermediate arithmetic. Native loops debit a conservative
  estimated work cost from the optional VM step budget; instruction statistics
  still count bytecode instructions only.
- Random uses independent per-VM SplitMix64 state (deterministic default seed 0).
  Explicit `seed(int)` reproducibly resets the sequence, not the CPython RNG.
  Rejection sampling avoids modulo bias. It is **not cryptographic**. Choice
  supports list/range, shuffle mutates a list. No implicit system entropy.
- time.time uses the Unix epoch; monotonic and perf_counter use a common lazily
  established per-VM monotonic origin. Absolute monotonic values have no external
  meaning. Blocking sleep is deferred pending scheduler/cancellation.
- JSON is strict UTF-8; supports null/booleans, i64/f64, strings with Unicode
  escapes (incl. surrogate pairs), arrays and string-key dictionaries. Duplicate
  object keys resolve last-wins on loading. Dumps uses compact separators and
  unescaped Unicode; repeated non-cyclic aliases are serialized independently.
  It rejects cycles, non-string keys, unsupported objects, malformed documents,
  non-finite numbers and unrepresentable integers. Limits: 1 MiB input/output,
  nesting depth 64 and 100,000 nodes. No untrusted-code sandbox is implied.
- Positional arguments only. Standard-library errors are fatal diagnostics. Typed handlers currently catch only explicit raises.

## Priority order

| Phase | Modules | Essential APIs and prerequisites |
| --- | --- | --- |
| S1 (implemented subset) | math, statistics, random, time, json | Native registry, checked ranges, finite numerics, collection budget |
| S2 (core ergonomics) | builtins, string, collections, itertools, functools, operator, copy | int/float/str/bool, min/max/sum/abs/round/sorted, tuple/set/bytes; iterator protocol, keyword/default arguments, from/import, package resolution, exception handling |
| S3 (automation) | io, pathlib, os, csv, datetime, calendar, time, logging, argparse, configparser, tomllib, re | Text/binary files, context managers and deterministic closing, bounded reads, file path semantics, CSV quoting, date/time types, regex engine and explicit process permissions |
| S4 (data and storage) | decimal, fractions, sqlite3, struct, base64, hashlib, secrets, gzip, zipfile | Exact financial decimals and bigint policy; bindings to reviewed SQLite/crypto/compression crates; parameterized SQL; binary buffers; system entropy |
| S5 (desktop) | tkinter, tkinter.ttk, tkinter.filedialog, tkinter.messagebox | Native GUI backend, main-thread loop, object handles, command callbacks, structured events, keyword arguments and exception propagation |
| S6 (network & advanced tooling) | socket, ssl, urllib, http, email, threading, queue, asyncio, subprocess, unittest, traceback, pdb, importlib, typing | Explicit networking/process capabilities; TLS trust; concurrency and cancellation; testing/introspection; portable packaging |
| Later / optional | cmath, array, zoneinfo, xml, html, multiprocessing, ctypes, turtle, pickle, marshal and others | Evaluate user demand, ABI/safety, dependency licensing, performance and compatibility. Avoid automatic unsafe deserialization or native FFI. |

For Bruno's reporting/SQL/Excel automations, prioritize CSV, JSON, pathlib,
datetime, logging, regex and sqlite3. ODBC/SQL Server, XLSX and data frames are
separate optional ecosystem packages, not Python standard-library modules:
propose `astra_odbc`, `astra_excel` and `astra_table` with parameterized SQL,
streaming reads/exports and explicit credentials supplied by the host. Do not
bundle production passwords or run destructive SQL automatically.

## Tkinter-compatible desktop API proposal

Python's [tkinter](https://docs.python.org/3.14/library/tkinter.html) is a Tcl/Tk
wrapper with an event-driven loop. Implement an optional `astra-gui` binding,
not a hard dependency of the core VM and not a Python process. Evaluate a real
Tcl/Tk binding against original Rust-native backends: Tcl/Tk for closer widget
semantics, a native Rust backend for a visually and architecturally independent
alternative (not guaranteed API parity). A headless event-model test double is
useful for tests, but must not be presented as real GUI support.

**Planned demonstration (not executable in Astra 0.6):**

```python
import tkinter as tk

def clicked():
    label.configure(text="Astra!")

root = tk.Tk()
root.title("Astra Demo")
label = tk.Label(root, text="Olá")
label.pack()
button = tk.Button(root, text="Executar", command=clicked)
button.pack()
root.mainloop()
```

Implementation gates:

1. Implement keyword/default arguments, packages, typed exceptions, native
   opaque handles with generation/ownership, callback rooting and safe return
   continuations. Decide explicit handle cleanup on root destruction; no raw
   host pointers as Astra values.
2. Optional host adapter owns a toolkit on the main thread; native calls enqueue
   typed events. A VM event dispatcher calls rooted Astra callbacks at safe
   points, handles reentrancy/cancellation and preserves GC/step budgets.
   Do not block the VM on worker threads or introduce an implicit Python bridge.
3. Basic Tk, Toplevel, Frame, Label, Button, Entry, Text and variable types;
   pack/grid/place; title/configure/destroy, mainloop/quit, bind and after.
   Then ttk, Canvas, menus, dialogs, notebooks, treeviews and file pickers.
4. Verify callback lifetimes, close paths, invalid/destroyed handles, nested
   events, long-running callbacks, keyboard focus and accessibility.
   Integration tests in actual Windows/Linux/macOS GUI sessions and headless
   tests in CI. Measure startup, event-to-handler latency, memory and timer
   jitter; never claim GUI performance from a mock/headless adapter alone.
5. Optional packaging: default Astra CLI remains dependency-free and works
   on servers without a display. Publish platform installation requirements
   and licensing once the backend is chosen.

## Performance discipline for library development

The previous core A/B gains are historical. Extending Builtin/Value metadata
requires a fresh same-host native performance recheck (F5.P); the new registry
does not alter opcode stack effects. Add dataset-specific benchmarks for JSON
encode/decode, math scalar calls, statistics lists/ranges, CSV and GUI callback
throughput, validating outputs before timing. Avoid per-element VM callbacks
inside native loops; keep libraries separate so performance work does not require
rewriting the VM. Prefer vetted Rust crates for mature complex domains after
native Cargo dependency, license and cross-platform checks are available.

## F5.3c initial automation APIs

| Module | Calls |
| --- | --- |
| pathlib | join(a,b), name(path), exists(path) |
| io | read_text(path), write_text(path,text) returning UTF-8 byte count |
| os | getcwd(), platform() |
| csv | loads(text) and dumps(rows) with equal-width string rows, header included as data |
| datetime | now(), fromtimestamp(seconds) returning UTC RFC 3339 strings |
| logging | info(text), warning(text) to stderr |
| argparse | flag(key) and get(key) using arguments after the CLI separator -- |
| re | search(pattern,text) returns bool, findall(pattern,text) returns full matches using Rust regex syntax |

Use --allow-io only with trusted programs. It grants access with the current user's permissions, including overwriting files. Close new persistent readers explicitly. Direct file and CSV payloads default to 32 MiB. Regex input is capped at 1 MiB, patterns at 4096 bytes and results at 10,000 matches. The CSV parser follows the Rust csv crate, including permissive handling of quoting.

## F5.3d experimental desktop

Run `astra run examples/button.astra --gui` with tclsh and Tk 8.6 installed. tkinter.button(title,label,callback) runs a modal Tk event loop on a helper process's main thread. A click invokes a zero-argument Astra function or bound method once after the window closes. Closing without clicking returns None. The embedded Tcl script uses data-only environment variables for its two labels. No Python interpreter is launched. No general widget tree or native Rust renderer is provided.
