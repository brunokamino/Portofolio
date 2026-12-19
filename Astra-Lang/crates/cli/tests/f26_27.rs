use astra_bytecode::{decode, encode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn modes(src: &str, expected: &str, ok: bool) {
    let p = compile(&parse(src).unwrap()).unwrap();
    let bytes = encode(&p).unwrap();
    assert_eq!(bytes[4], 8);
    for program in [&p, &decode(&bytes).unwrap()] {
        for quick in [false, true] {
            let mut out = vec![];
            let result = Vm::new(program).with_specialization(quick).run(&mut out);
            if ok {
                result.unwrap();
                assert_eq!(String::from_utf8(out).unwrap(), expected);
            } else {
                let err = result.unwrap_err().to_string();
                assert!(err.contains(expected), "{err}");
            }
        }
    }
}
#[test]
fn example() {
    modes(
        include_str!("../../../examples/fluxo27.astra"),
        "fim do cálculo\nnormal 64.00\nfim do cálculo\n0\n",
        true,
    );
}
#[test]
fn operators() {
    modes(
        r#"print(-2**2,2**3**2,2**-2,0**0)
print(f"{3.25E-1:.3f} {9007199254740993:.2f}")
print(1 == 1 in [1],1 < 3 not in [2],(2 < 3) == True)"#,
        "-4 512 0.25 1\n0.325 9007199254740993.00\nTrue True True\n",
        true,
    );
    modes("print(2**63)", "overflow", false);
}
#[test]
fn chain_once() {
    modes(
        "def tap(n):\n    print(n)\n    return n\nprint(0 < tap(1) <= tap(2) < 0 < tap(3))",
        "1\n2\nFalse\n",
        true,
    );
}
#[test]
fn loop_and_unwind() {
    modes("for i in range(3):\n    try:\n        if i == 0:\n            continue\n        break\n    finally:\n        print(i)\ntry:\n    try:\n        raise ValueError('a')\n    finally:\n        print(8)\nexcept ValueError:\n    print(9)","0\n1\n8\n9\n",true);
}
#[test]
fn errors() {
    modes("def fail():\n    return 1/0\ntry:\n    fail()\nexcept ZeroDivisionError:\n    print(1)\ntry:\n    print([][0])\nexcept IndexError:\n    print(2)\nx={}\nk='a'\ntry:\n    print(x[k])\nexcept KeyError:\n    print(3)","1\n2\n3\n",true);
    modes(
        "def bad():\n    return 1/0\ndef outer():\n    return bad()\nouter()",
        "at outer (4:",
        false,
    );
}
#[test]
fn malformed() {
    for src in [
        "print(1e+)",
        "print(1e9999)",
        "print(1 < 2 <)",
        "print(2**)",
        "print(f'{1:.19f}')",
        "print(f'{2:.1g}')",
        "elif True:\n    pass",
        "try:\n    pass\nfinally:\n    return 1",
    ] {
        assert!(parse(src).and_then(|s| compile(&s)).is_err(), "{src}");
    }
}
#[test]
fn object_plans_keep_receivers_steps_and_types() {
    let src = r#"class Counter:
    def __init__(self, n):
        self.n = n
    def get(self):
        return self.n
    def add(self,x):
        self.n = self.n + x
        return self.n
class Child(Counter):
    pass
a = Child(0)
b = Counter(10)
inc = a.add
for i in range(200):
    c = Child(i)
    inc(1)
    b.add(2)
    c.get()
print(a.get(), b.get(), c.get())
a.n = 0.5
print(inc(1))
a.add = lambda x: 77
print(a.add(4),inc(3))"#;
    let p = compile(&parse(src).unwrap()).unwrap();
    let mut steps = None;
    for quick in [false, true] {
        let mut out = vec![];
        let stats = Vm::new(&p)
            .with_specialization(quick)
            .with_gc_threshold(1)
            .run_with_stats(&mut out)
            .unwrap();
        assert_eq!(stats.instructions, *steps.get_or_insert(stats.instructions));
        assert_eq!(stats.specialized > 0, quick);
        assert_eq!(out, b"200 410 199\n1.5\n77 4.5\n");
    }
    modes(
        &format!("{src}\na.n=9223372036854775807\ninc(1)"),
        "overflow",
        false,
    );
}
#[test]
fn property_uses_dispatcher() {
    modes(
        r#"class Box:
    def __init__(self,x):
        self.x=x
    @property
    def x(self):
        return self.y
    @x.setter
    def x(self,v):
        self.y=v+1
    def add(self,v):
        self.x=self.x+v
        return self.x
for i in range(100):
    box=Box(i)
    box.add(2)
print(box.x)"#,
        "103\n",
        true,
    );
}
