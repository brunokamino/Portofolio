# Astra language specification (draft)

[Nested types, Decimal and native resource handles (PT-BR)](NATIVAS.md)

[Contratos de coleções, genéricos, enum, match e limites do paralelismo](F21_F25.md)

[Astra 0.12 · F17–F19 — compilador, tipos e orientação a objetos](F17_F19.md)

[Astra 0.10 · F15 — fábricas herdadas, memória, testes e desempenho](F15.md)

[Complemento da versão 0.9 — coleções, objetos e consultas](ASTRA_09.md)

## Source and statements
- UTF-8 source, identifiers restricted to ASCII letters, digits and underscores (first character cannot be a digit).
- One statement per logical line. Blank and comment-only lines are ignored.
- Blocks start after a colon and newline and use consistent spaces; tabs are unsupported. See the continuation rules below.
- `#` begins a comment outside strings.
- `name = expression`, `print(expression, ...)`, `if expression:`, optional `elif expression:` branches and `else:`, `while expression:` `pass`, module-level `def name(params):` and `return [expression]`.
- Bare expressions are evaluated, then discarded. No interactive expression echo.
- Global names start undefined until actual assignment at runtime; function definitions also bind a global when executed.

## Value types
- None, True, False, signed 64-bit integer, finite IEEE 754 double, UTF-8 string, function reference.
- Decimal integer and decimal fraction syntax (digits before/after decimal point). Scientific notation accepts e/E with optional sign and mandatory digits. Leading dots are unsupported. Negative numbers use unary minus; the minimum signed 64-bit literal is explicitly supported. For resource protection, expressions and block nesting have bounded depth and per-expression node limits.
- Quoted strings support single and double quotes, with escapes for newline, tab, carriage return, quote and backslash.
- Truthy/falsy: None, False, zero and empty strings are false; other supported values are true.
- Integers are checked for overflow. Mixed arithmetic converts to f64. Numeric comparisons handle int/float ordering without rounding an integer to f64 first.
- Booleans are not implicit numbers. Equality between unrelated types is false. Ordering is only defined for numeric pairs and string pairs.

## Operator precedence (strongest first)
1. Calls, indexing, attribute access, parentheses and literals
2. Power `**` associates to the right. Unary signs bind less tightly on the left and are allowed on the exponent.
3. Multiplication, division, floor division, remainder
4. Addition and subtraction
5. Comparisons (==, !=, <, <=, >, >=); chains including in / not in evaluate each operand once and stop at the first false comparison
6. not
7. and
8. or
9. `??`
10. `|>`

Other binary arithmetic is left-associative. Nonnegative integer powers use checked i64. Negative exponents and mixed inputs use finite f64. and/or evaluate left-to-right and return one of their operands, skipping the right side when possible. Integer floor division/remainder use Python-like sign conventions; float floor division uses floor(a/b) and remainder uses sign adjustment. Floating edge rounding may differ from Python. Division by zero is an error. String addition concatenates; other string arithmetic is unsupported.

## Errors

Syntax errors and runtime errors report line and column. Syntax checking does not validate whether a global name will be defined on the executed path. VM step limits are optional and count instructions and estimated bounded native work, not elapsed time. Source/bytecode is not sandboxed.

## Functions (0.2 draft)

- Define functions at module level only. Functions can have zero or more positional parameters, with distinct names. Trailing scalar defaults and keyword calls are supported. Nested defs are unavailable. Lambdas capture local values at creation.
- Parameters and all names assigned anywhere inside a function are local to that function; reading an uninitialized local is an error, even if a global has the same name. Otherwise, reads resolve against module globals.
- A function's definition is executed in source order. Global recursion and mutually recursive functions work once the respective names have been bound.
- Calls evaluate the callee and arguments left-to-right, check positional and keyword arguments against the signature and defaults, and produce one result. Functions are values and can be passed or aliased.
- A bare return or falling off the end returns None. Return outside a function is a compile-time error. Recursion uses VM call frames and is limited to 256 active function frames by default. Rust host stack recursion is not used for calls.
- The parser accepts calls in expressions. print is still a statement, not a first-class builtin.

## Iteration (0.3 draft)

- `for name in expression:` evaluates the iterable once. Supported iterable types are range, list, dict (keys) and str (Unicode scalar values).
- `range(stop)`, `range(start, stop)` and `range(start, stop, step)` accept integers only. Stop is exclusive; step cannot be zero; negative steps and empty ranges are supported. Range iteration is lazy and does not allocate all elements.
- `range` is a built-in function value; it can be aliased or shadowed by a normal assignment. A range is false if empty. Range equality currently compares its start/stop/step fields rather than sequence equivalence.
- Iteration variables use the normal local/global rules and retain their last value after the loop. An empty loop assigns nothing.
- `break` exits the innermost loop; `continue` begins its next iteration. They are compile-time errors outside a loop. Returning from inside nested loops discards internal iterator state and preserves the return value.

## Collections (0.4 draft)

- List literals `[a, b]` and dictionary literals `{key: value}` support trailing commas. Pairs, elements, callees and indices are evaluated left-to-right.
- Lists are mutable and ordered. Index with integers; negative indices count from the end. Indexed assignment replaces an existing item; `append(list, value)` adds one and returns None.
- Dictionaries are mutable and keep insertion order. Keys are int, bool, str and None (bool and int are distinct); assigning a key updates or inserts it. Duplicate literal keys retain the last value. Missing keys report an error.
- Use `len` for str (Unicode scalar count), list, dict or range; `keys(dict)` creates a list snapshot of keys in insertion order. Strings can be indexed by Unicode scalar position but are immutable.
- Assignment and function arguments preserve collection handles. Equality is structural and cycle-aware; dict order is ignored for equality. Display is cycle-aware and bounded in nesting depth. Collection ordering is unsupported.
- List iteration visits live elements including appended items; dict iteration visits keys and rejects dictionary size changes. Existing value updates are allowed. Use del or pop for key removal. Dictionary comprehensions support a single source. See F12 for methods and list comprehensions.
- On indexed assignment, evaluate the RHS, then collection and index. Empty collections are false in truth testing.
- The VM heap periodically reclaims unreachable collection graphs using mark/sweep at instruction boundaries. GC preserves live globals, operand stack slots and frame locals, including iterators. Memory use still depends on the live set and is not capped; do not run untrusted programs as a sandbox.

## Modules and classes (0.5 draft)

- `import module` or `import module as alias` binds a module object. The CLI resolves ASCII module names to sibling `module.astra` files of the entry file, including transitive references (maximum 128). Compilation loads all referenced modules; initialization is lazy and cached for each VM execution. Circular initialization is diagnosed instead of exposing partially initialized modules.
- Modules have separate global namespaces. Functions and methods use the globals of their defining module. Module attributes expose top-level assigned names, functions, classes and aliases; accessing missing or uninitialized exports is an error. External attribute writes to modules are not supported.
- `class Name:` is supported at module level. The body contains method definitions or `pass`. Instance methods require at least one positional parameter for the instance receiver; duplicate method names are rejected.
- Calling a class allocates an instance and invokes its optional `__init__` with that instance and positional arguments. It must return None. Without an initializer, the class takes zero arguments.
- Instance attributes may be assigned dynamically using `obj.name = value`, evaluating RHS first. Reading checks the instance fields before resolving a class method. A method accessed on an instance retains its receiver when stored or passed; a method accessed on the class requires an explicit receiver argument.
- Instance equality is identity-based; mutable instance fields can contain arbitrary runtime values. Class and module identifiers refer to immutable compiled metadata. Instance fields and bound receivers are traced by GC, including a pending constructor's instance.
- Supported decorators include @staticmethod, @classmethod, @property and property setters. Missing features include multiple inheritance, class variable declarations, relative imports, writable module exports.

## Standard library (0.6 draft)

Native imports use the same syntax as sibling module imports. Reserved names:
[astranum](ASTRANUM.md), math, statistics, random, time, json, io, pathlib, os, csv, datetime, logging, argparse, re and tkinter. The names resolve to immutable module
identities without local files; named exports are accessed with dot notation
and may be aliased as callable values. Native collections use existing
references; random shuffle mutates its list. See [STDLIB.md](STDLIB.md) for the
implemented APIs, numerical semantics, state model, explicit JSON/sequence
limits, and deliberate incompatibilities with Python. See the same reference for the optional modal Tk adapter.

## Explicit exceptions (F5.3b)

`raise expression` transfers an Astra value to the nearest active handler, including across calls.
A `try` suite requires at least one handler or a finally clause. See the F12 rules below.
The optional name is an ordinary binding and retains the original value after the handler.
See [exceptions.astra](../examples/exceptions.astra).

A successful suite skips its handler. A handler runs outside its own protected region.
An uncaught value reports its last raise location, including a rethrow after cleanup. A failed module
initializer can be retried. Completed side effects are not rolled back.

Explicit raises and VM division by zero, missing dictionary keys and sequence bounds on reads are catchable. A finally suite runs on normal exit, handled or propagated exceptions, return, break and continue. Cleanup cannot contain return, yield, loop transfer or another finally. Yield is also unsupported inside a protected try-finally body. The compiler bounds expanded cleanup code. Fatal diagnostics (including overflow, resource limits and invalid bytecode) still abort without cleanup. The narrower attempt/fallback rules are unchanged. No bare rethrow, exception class hierarchy or try-else yet.

## F5.3b additions

- User functions, bound methods and constructors accept positional arguments followed by named arguments. Trailing defaults are scalar literals. Missing, repeated and unknown parameters are diagnosed. Native calls remain positional.
- `from pkg.mod import symbol as alias` imports one export. Dotted imports load a file or package directory with __init__.astra relative to the entry. The last component is bound unless aliased. Parent initializers do not run implicitly.
- `tuple(iterable)`, `bytes(iterable)` and `set(iterable)` are immutable snapshots, capped at 100,000 input items. Bytes require integers from 0 to 255. Sets use dictionary keys and iterate in insertion order. Tuple and bytes support indexing.
- `with manager as name` calls __enter__() then __exit__() on normal completion, loop exits, return and explicit raises. Cleanup takes no arguments and cannot suppress exceptions. Fatal VM diagnostics abort execution.

## F12 language subset in 0.7

Run `astra run examples/roadmap07.astra` to see a generator feed a filtered
comprehension, a decorator wrap a scoring function and a subclass display
the resulting rows. The expected output is `REPORT [8, 5]` followed by `ok`.

| Feature | Supported behavior and limits |
| --- | --- |
| List comprehensions | `[f(x) for x in xs if condition]` accepts one loop and one optional filter. The loop binding is private. Results are capped at 100,000 items. |
| Lambda | `lambda x, y: x + y` captures referenced local values at creation. Shared collections retain their identity. Globals are read at call time. |
| Interpolation | `f"{{count}} = {len(xs)}"` accepts single-line expressions and doubled literal braces. Fixed point .0f through .18f is supported. Nested fields and other format specifiers are unsupported. |
| Slices | `s[start:stop:step]` copies strings by Unicode scalar, lists, tuples and bytes. The stop is exclusive. Negative indices and steps work. A zero step fails. |
| Classes | `class Child(Base):` inherits the methods of one earlier class in the same module. Overrides win, including for the initializer. Use super() for inherited methods. |
| Decorators | Stacked simple names such as `@double` apply bottom up to module functions. Method decorators are restricted to built-in forms. No decorator factories. |
| Generators | A function containing `yield expression` runs on iteration by for or a comprehension. Break leaves it resumable. Completion and escaping exceptions exhaust it. No send, close or implicit finalization. |
| Selection | `match` evaluates once. The first equal literal or final `case _:` runs. No structural destructuring or guards. |
| Annotations | Single names in parameters, return types and initialized variables document intent. Use --types for checked contracts including the collection and generic forms in F21_F25.md. |
| Exceptions | Explicit raises accept ValueError, TypeError, IndexError, KeyError, RuntimeError, ZeroDivisionError, OverflowError, DatabaseError, NetworkError and OSError with an optional message string. Handlers run in order. A bare handler or Exception matches every payload and must come last. Step budget exhaustion remains fatal. |
| Updates | `+=`, `-=` and `*=` on names, attributes and indices evaluate the receiver and key once. |
| Methods | Strings support strip, upper, lower, split, startswith, endswith, replace and join. Lists support append, pop without arguments and reverse. Dictionaries support get with an optional default, keys and values. Method arguments are positional. |

The words `yield` and `lambda` are reserved. Recompile sources with the new CLI
to emit ASTC v7. The decoder accepts verified v1 through v7 images. Earlier readers reject v7.

## F13.1 multiline expressions and declarations

Inside `()`, `[]` and `{}` physical newlines, blank lines and comments are
allowed. Each closing delimiter must match the most recent opener.
Outside delimiters, end a line with `=`, `+=`, `-=`, `*=`, a binary arithmetic
or comparison operator, `and`, `or`, `??` or `|>` to continue. Indent each
continuation beyond the enclosing block. A leading operator alone does
not join lines. Quoted strings and f-string fields remain single-line.

```astra
vars:
    config = {
        "bonus": 0,
    }
    amount: int
    total =
        (amount ?? 100) +
        (config.get("bonus") ?? 25)

print(total)
```

This prints 100 because the configured zero is preserved.

- A `vars:` header starts an indented group of simple names with optional type
  annotations and initializers. A missing initializer assigns None. Names
  are assigned in order in the surrounding scope. Rebinding is allowed,
  but repeating a name within one group is an error. Annotations remain
  informational. The name vars is otherwise available to programs.
- `a ?? b` evaluates a once. It evaluates b only when a is None. Use
  `d.get(key) ?? fallback` for optional keys. A failing index lookup still
  raises a VM diagnostic.
- `x |> f |> g(n=2)` passes the result of f(x) as the first positional
  argument of g. Each stage accepts a function name, bound method, lambda
  or call. The input runs before the callee and its other arguments.
  Both new operators associate to the left. The precedence from strongest
  to weakest here is `or`, `??`, then `|>`. To default the result of a
  pipeline, write `(x |> f) ?? fallback`.
