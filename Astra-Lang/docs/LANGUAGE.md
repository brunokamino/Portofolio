# Astra language specification (draft)

## Source and statements
- UTF-8 source, identifiers restricted to ASCII letters, digits and underscores (first character cannot be a digit).
- One statement per physical line. Blank and comment-only lines are ignored.
- Blocks start after a colon and newline and use consistent spaces; tabs and multiline expressions are not implemented.
- `#` begins a comment outside strings.
- `name = expression`, `print(expression, ...)`, `if expression:`, optional `else:`, `while expression:` `pass`, module-level `def name(params):` and `return [expression]`.
- Bare expressions are evaluated, then discarded. No interactive expression echo.
- Global names start undefined until actual assignment at runtime; function definitions also bind a global when executed.

## Value types
- None, True, False, signed 64-bit integer, finite IEEE 754 double, UTF-8 string, function reference.
- Decimal integer and decimal fraction syntax (digits before/after decimal point). No exponent syntax or leading dot yet. Negative numbers use unary minus; the minimum signed 64-bit literal is explicitly supported. For resource protection, expressions and block nesting have bounded depth and per-expression node limits.
- Quoted strings support single and double quotes, with escapes for newline, tab, carriage return, quote and backslash.
- Truthy/falsy: None, False, zero and empty strings are false; other supported values are true.
- Integers are checked for overflow. Mixed arithmetic converts to f64. Numeric comparisons handle int/float ordering without rounding an integer to f64 first.
- Booleans are not implicit numbers. Equality between unrelated types is false. Ordering is only defined for numeric pairs and string pairs.

## Operator precedence (strongest first)
1. Calls, indexing, attribute access, parentheses and literals
2. Unary + and -
3. Multiplication, division, floor division, remainder
4. Addition and subtraction
5. Comparisons (==, !=, <, <=, >, >=); chained comparisons are rejected
6. not
7. and
8. or

Binary arithmetic is left-associative. and/or evaluate left-to-right and return one of their operands, skipping the right side when possible. Integer floor division/remainder use Python-like sign conventions; float floor division uses floor(a/b) and remainder uses sign adjustment. Floating edge rounding may differ from Python. Division by zero is an error. String addition concatenates; other string arithmetic is unsupported.

## Errors

Syntax errors and runtime errors report line and column. Syntax checking does not validate whether a global name will be defined on the executed path. VM step limits are optional and count instructions and estimated bounded native work, not elapsed time. Source/bytecode is not sandboxed.

## Functions (0.2 draft)

- Define functions at module level only. Functions can have zero or more positional parameters, with distinct names. Trailing scalar defaults and keyword calls are supported. Nested defs and closures are unavailable.
- Parameters and all names assigned anywhere inside a function are local to that function; reading an uninitialized local is an error, even if a global has the same name. Otherwise, reads resolve against module globals.
- A function's definition is executed in source order. Global recursion and mutually recursive functions work once the respective names have been bound.
- Calls evaluate the callee and arguments left-to-right, require a callable value and exact positional argument count, and produce one result. Functions are values and can be passed or aliased.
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
- List iteration visits live elements including appended items; dict iteration visits keys and rejects dictionary size changes. Existing value updates are allowed. No deletion, slicing, comprehensions or collection methods yet.
- On indexed assignment, evaluate the RHS, then collection and index. Empty collections are false in truth testing.
- The VM heap periodically reclaims unreachable collection graphs using mark/sweep at instruction boundaries. GC preserves live globals, operand stack slots and frame locals, including iterators. Memory use still depends on the live set and is not capped; do not run untrusted programs as a sandbox.

## Modules and classes (0.5 draft)

- `import module` or `import module as alias` binds a module object. The CLI resolves ASCII module names to sibling `module.astra` files of the entry file, including transitive references (maximum 128). Compilation loads all referenced modules; initialization is lazy and cached for each VM execution. Circular initialization is diagnosed instead of exposing partially initialized modules.
- Modules have separate global namespaces. Functions and methods use the globals of their defining module. Module attributes expose top-level assigned names, functions, classes and aliases; accessing missing or uninitialized exports is an error. External attribute writes to modules are not supported.
- `class Name:` is supported at module level. The body contains method definitions or `pass`. Methods require at least one positional parameter for the instance receiver; duplicate method names are rejected.
- Calling a class allocates an instance and invokes its optional `__init__` with that instance and positional arguments. It must return None. Without an initializer, the class takes zero arguments.
- Instance attributes may be assigned dynamically using `obj.name = value`, evaluating RHS first. Reading checks the instance fields before resolving a class method. A method accessed on an instance retains its receiver when stored or passed; a method accessed on the class requires an explicit receiver argument.
- Instance equality is identity-based; mutable instance fields can contain arbitrary runtime values. Class and module identifiers refer to immutable compiled metadata. Instance fields and bound receivers are traced by GC, including a pending constructor's instance.
- Not implemented: inheritance, static/class methods, decorators, properties, class variable declarations, relative imports, writable module exports.

## Standard library (0.6 draft)

Native imports use the same syntax as sibling module imports. Reserved names:
math, statistics, random, time, json, io, pathlib, os, csv, datetime, logging, argparse, re and tkinter. The names resolve to immutable module
identities without local files; named exports are accessed with dot notation
and may be aliased as callable values. Native collections use existing
references; random shuffle mutates its list. See [STDLIB.md](STDLIB.md) for the
implemented APIs, numerical semantics, state model, explicit JSON/sequence
limits, and deliberate incompatibilities with Python. See the same reference for the optional modal Tk adapter.

## Explicit exceptions (F5.3b)

`raise expression` transfers an Astra value to the nearest active handler, including across calls.
A `try` suite requires one `except:`, `except Exception:` or `except Exception as name:` suite.
The optional name is an ordinary binding and retains the original value after the handler.
See [exceptions.astra](../examples/exceptions.astra).

A successful suite skips its handler. A handler runs outside its own protected region.
An uncaught value terminates execution with its original raise location. A failed module
initializer can be retried. Completed side effects are not rolled back.

Only explicit raises are catchable in this subset. VM diagnostics (including arithmetic errors),
step and call limits, I/O failures and invalid bytecode remain fatal. There is no bare rethrow,
exception class hierarchy, multiple handlers, finally or try-else yet.

## F5.3b additions

- User functions, bound methods and constructors accept positional arguments followed by named arguments. Trailing defaults are scalar literals. Missing, repeated and unknown parameters are diagnosed. Native calls remain positional.
- `from pkg.mod import symbol as alias` imports one export. Dotted imports load a file or package directory with __init__.astra relative to the entry. The last component is bound unless aliased. Parent initializers do not run implicitly.
- `tuple(iterable)`, `bytes(iterable)` and `set(iterable)` are immutable snapshots, capped at 100,000 input items. Bytes require integers from 0 to 255. Sets use dictionary keys and iterate in insertion order. Tuple and bytes support indexing.
- `with manager as name` calls __enter__() then __exit__() on normal completion, loop exits, return and explicit raises. Cleanup takes no arguments and cannot suppress exceptions. Fatal VM diagnostics abort execution.
