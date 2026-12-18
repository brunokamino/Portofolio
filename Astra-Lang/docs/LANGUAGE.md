# Astra language specification (draft)

## Source and statements
- UTF-8 source, identifiers restricted to ASCII letters, digits and underscores (first character cannot be a digit).
- One statement per physical line. Blank and comment-only lines are ignored.
- Blocks start after a colon and newline and use consistent spaces; tabs and multiline expressions are not implemented.
- `#` begins a comment outside strings.
- `name = expression`, `print(expression, ...)`, `if expression:`, optional `else:`, `while expression:` and `pass`.
- Bare expressions are evaluated, then discarded. No interactive expression echo.
- Global names start undefined until actual assignment at runtime.

## Value types
- None, True, False, signed 64-bit integer, finite IEEE 754 double, UTF-8 string.
- Decimal integer and decimal fraction syntax (digits before/after decimal point). No exponent syntax or leading dot yet. Negative numbers use unary minus; the minimum signed 64-bit literal is explicitly supported. For resource protection, expressions and block nesting have bounded depth and per-expression node limits.
- Quoted strings support single and double quotes, with escapes for newline, tab, carriage return, quote and backslash.
- Truthy/falsy: None, False, zero and empty strings are false; other supported values are true.
- Integers are checked for overflow. Mixed arithmetic converts to f64. Numeric comparisons handle int/float ordering without rounding an integer to f64 first.
- Booleans are not implicit numbers. Equality between unrelated types is false. Ordering is only defined for numeric pairs and string pairs.

## Operator precedence (strongest first)
1. Parentheses and literals
2. Unary + and -
3. Multiplication, division, floor division, remainder
4. Addition and subtraction
5. Comparisons (==, !=, <, <=, >, >=); chained comparisons are rejected
6. not
7. and
8. or

Binary arithmetic is left-associative. and/or evaluate left-to-right and return one of their operands, skipping the right side when possible. Integer floor division/remainder use Python-like sign conventions; float floor division uses floor(a/b) and remainder uses sign adjustment. Floating edge rounding may differ from Python. Division by zero is an error. String addition concatenates; other string arithmetic is unsupported.

## Errors

Syntax errors and runtime errors report line and column. Syntax checking does not validate whether a global name will be defined on the executed path. VM step limits are optional and count instructions, not elapsed time. Source/bytecode is not sandboxed.
