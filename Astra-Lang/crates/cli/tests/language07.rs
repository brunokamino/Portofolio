//! Exercise 0.7 surfaces through the serialized program and a low GC threshold.
use astra_bytecode::{decode, encode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;
fn execute(source: &str) -> Result<String, String> {
    let p = compile(&parse(source).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let mut out = Vec::new();
    Vm::new(&p)
        .with_step_limit(100_000)
        .with_gc_threshold(1)
        .run(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}
#[test]
fn functions_and_annotations() {
    assert_eq!(
        execute(
            r#"def twice(f):
    return lambda x: f(x) * 2
@twice
def inc(x: int) -> int:
    return x + 1
y: int = inc(4)
print(y)"#
        )
        .unwrap(),
        "10\n"
    );
}
#[test]
fn expressions_and_scope() {
    assert_eq!(
        execute(
            r#"x = 42
def scale(factor):
    return [x * factor for x in range(6) if x % 2 == 1]
a = scale(2)
print(a, x, a[::-1], "árvore"[1:5:2])
print(f"{{sum}} = {x + 1}")"#
        )
        .unwrap(),
        "[2, 6, 10] 42 [10, 6, 2] ro\n{sum} = 43\n"
    );
}
#[test]
fn classes_and_operators() {
    assert_eq!(
        execute(
            r#"class A:
    def __init__(self, n):
        self.n = n
    def label(self):
        return "A"
class B(A):
    def label(self):
        return "B"
b = B(4)
b.n += 2
items = [b.n]
items[0] *= 3
n = items[0]
n -= 1
print(b.label(), n)"#
        )
        .unwrap(),
        "B 17\n"
    );
}
#[test]
fn dispatch_and_errors() {
    assert_eq!(
        execute(
            r#"def classify(x):
    match x:
        case 1:
            return "first"
        case 2:
            return "second"
        case _:
            raise ValueError("unknown")
print(classify(2))
try:
    classify(8)
except TypeError:
    print("wrong")
except ValueError as e:
    print(e)"#
        )
        .unwrap(),
        "second\nunknown\n"
    );
}
#[test]
fn methods() {
    assert_eq!(
        execute(
            r#"a = []
a.append(" Ana ".strip().upper())
a.append("BV")
d = {"total": 4}
print("-".join(a),d.get("total"),d.get("missing",3),a.pop())"#
        )
        .unwrap(),
        "ANA-BV 4 3 BV\n"
    );
}
#[test]
fn generators_are_lazy_and_resumable() {
    assert_eq!(
        execute(
            r#"def numbers(n):
    print("started")
    for i in range(n):
        yield [i]
g = numbers(3)
print("ready")
for a in g:
    print(a[0])
    break
print([a[0] for a in g])
for x in g:
    print(9)"#
        )
        .unwrap(),
        "ready\nstarted\n0\n[1, 2]\n"
    );
}
#[test]
fn suspended_handlers_and_gc_roots() {
    assert_eq!(
        execute(
            r#"def stream():
    data = [[5]]
    try:
        yield 1
        raise KeyError("missing")
    except KeyError:
        yield data[0][0]
    raise RuntimeError("closed")
g = stream()
for i in g:
    print(i)
    break
garbage = [[x] for x in range(50)]
try:
    print([v for v in g])
except RuntimeError as err:
    print(err)
print([x for x in g])
"#
        )
        .unwrap(),
        "1\nclosed\n[]\n"
    );
}
#[test]
fn receiver_once_and_bound_methods() {
    assert_eq!(
        execute(
            r#"a = [2]
def get():
    print("called")
    return a
get()[0] += 3
push = a.append
push(7)
a.reverse()
print(a)
print(" hello world ".split(), "aba".replace("a","X"), "Ó".lower())
print("test".startswith("t"), "test".endswith("st"))
d = {"x":3}
print(d.keys(),d.values())"#
        )
        .unwrap(),
        "called\n[7, 5]\n[\"hello\", \"world\"] XbX ó\nTrue True\n[\"x\"] [3]\n"
    );
}
#[test]
fn reject_invalid_syntax_and_operands() {
    for (src, expected) in [
        ("yield 1", "yield"),
        ("print([1][::0])", "zero"),
        ("print(f\"{x\")", "unterminated"),
        ("f = lambda x,x: x", "duplicate"),
        (
            "try:\n    raise 1\nexcept Missing:\n    print(1)",
            "unknown exception",
        ),
        ("print([] .pop())", "empty list"),
        (
            "class A:\n    def __init__(self):\n        yield 1",
            "initializer",
        ),
        (
            "class B(Unknown):\n    def x(self):\n        return 1",
            "base",
        ),
        (
            "def loop():\n    for i in g:\n        yield i\ng = loop()\nfor i in g:\n    print(i)",
            "already executing",
        ),
    ] {
        let err = execute(src).unwrap_err();
        assert!(err.contains(expected), "{src}: {err}");
    }
}
#[test]
fn slice_bounds_and_nested_capture() {
    assert_eq!(
        execute(
            r#"a = [1,2,3,4]
print(a[-100:99:2], a[:-1:-1], a[3:0:-2], ""[::-1])
def factory(a):
    return lambda b: lambda c: a + b + c
print(factory(1)(2)(3))"#
        )
        .unwrap(),
        "[1, 3] [] [4, 2] \n6\n"
    );
}
#[test]
fn reject_invalid_bytecode() {
    use astra_bytecode::{verify, Op, Value};
    let mut p = compile(&parse("print(1)").unwrap()).unwrap();
    for op in [
        Op::Closure(99, 0),
        Op::Yield,
        Op::Dup,
        Op::DupPair,
        Op::ListPush,
        Op::Slice,
        Op::Rotate2,
        Op::Rotate3,
        Op::Format(3),
    ] {
        p.code[0].op = op;
        assert!(verify(&p).is_err());
    }
    p.code[0].op = Op::Constant(0);
    p.constants.push(Value::Generator(0));
    assert!(verify(&p).is_err());
}
#[test]
fn match_literal_only() {
    assert!(execute("match 0:\n    case -f():\n        pass")
        .unwrap_err()
        .contains("literal pattern"));
    assert_eq!(
        execute("match -3:\n    case -3:\n        print(1)").unwrap(),
        "1\n"
    );
}
#[test]
fn field_promotion_keeps_references_and_shadowing() {
    assert_eq!(
        execute(
            r#"class Item:
    def label(self):
        return 9
i = Item()
i.a = [1]
i.b = [2]
i.c = [3]
i.d = [4]
print(i.label())
i.label = [5]
i.c = [30]
trash = [[x] for x in range(100)]
print(i.a,i.b,i.c,i.d,i.label)"#
        )
        .unwrap(),
        "9\n[1] [2] [30] [4] [5]\n"
    );
}
