use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn compare(source: &str, error: bool) {
    let ast = parse(source).unwrap();
    let program = compile(&ast).unwrap();
    let run = |enabled| {
        let mut out = Vec::new();
        let result = Vm::new(&program)
            .with_specialization(enabled)
            .run_with_stats(&mut out)
            .map(|stats| stats.instructions)
            .map_err(|e| e.to_string());
        (out, result)
    };
    let expected = run(false);
    assert_eq!(expected.1.is_err(), error, "{source}");
    assert_eq!(run(true), expected, "{source}");
}

#[test]
fn range_boundaries_and_locals() {
    for n in [0, 1, 127, 128, 129, 257, 1025] {
        compare(
            &format!(
                "i = 45\nt = 7\nfor i in range({n}):\n    t = t + (i % 97) * 3\nprint(t, i)\n"
            ),
            false,
        );
    }
    compare(
        "def f(n):\n    t = 1\n    for i in range(n, -20, -2):\n        t = t - ((i % 71) * 5 - 2)\n    print(t, i)\nf(1500)\n",
        false,
    );
    compare("for i in range(550):\n    i = i + i\nprint(i)\n", false);
}

#[test]
fn failed_guards_preserve_location_and_partial_results() {
    compare(
        "t = 9223372036854770000\nfor i in range(900):\n    t = t + i\n",
        true,
    );
    compare(
        "t = 0\nfor i in range(500):\n    t = t + (i - 350) % 7\nprint(t)\n",
        false,
    );
    compare(
        "a = [9223372036854775600]\nj = 0\nfor i in range(500):\n    a[j] = a[j] + 1\n",
        true,
    );
    compare(
        "a = [1]\nj = 0\nfor i in range(500):\n    a[j] = a[j] + 1\nprint(a[j])\na[j] = a[j] % 0\n",
        true,
    );
}

#[test]
fn list_writeback_requires_same_target() {
    for stmt in ["a[j] = a[j] + 1", "b[j] = a[j] + 1", "a[k] = a[j] + 1"] {
        for j in [0, -1, 5] {
            compare(
                &format!("a = [2, 7]\nb = [1, 4]\nj = {j}\nk = 1\nfor i in range(700):\n    {stmt}\nprint(a, b)\n"),
                j == 5,
            );
        }
    }
}

#[test]
fn limited_execution_stops_at_the_same_instruction() {
    let ast = parse("t = 0\nfor i in range(5000):\n    t = t + i\nprint(t)\n").unwrap();
    let program = compile(&ast).unwrap();
    let fail = |enabled| {
        Vm::new(&program)
            .with_specialization(enabled)
            .with_step_limit(1307)
            .run_with_stats(&mut Vec::new())
            .err()
            .unwrap()
            .to_string()
    };
    assert_eq!(fail(true), fail(false));
}

#[test]
fn direct_calls_check_arguments_and_bindings() {
    compare("def f(x):\n    return x * 3 + 7\nt = 0\nfor i in range(900):\n    t = t + f(i)\nprint(t)\n", false);
    compare("def f(x):\n    return x + 1\nfor i in range(600):\n    t = f(i)\ni = 9223372036854775807\nprint(f(i))\n", true);
    compare("def f(x):\n    return x + 1\ndef g(x):\n    return x - 2\nh = f\nfor i in range(600):\n    if i == 300:\n        h = g\n    t = h(i)\nprint(t)\n", false);
}

#[test]
fn method_updates_across_field_layouts() {
    for fields in [0, 2, 8] {
        let mut src = String::from("class C:\n    def __init__(self):\n        self.v = 1\n");
        for k in 0..fields {
            src.push_str(&format!("        self.f{k} = {k}\n"));
        }
        src.push_str("    def add(self, n):\n        self.v = self.v + n\n        return self.v\n    def read(self):\n        return self.v\n");
        src.push_str(
            "c = C()\nt = 0\nfor i in range(700):\n    t = t + c.add(i % 5)\nprint(c.read(), t)\n",
        );
        compare(&src, false);
    }
}

#[test]
fn register_plan_fallback() {
    compare("def f(x, y, z):\n    return (x - y) * z + 2\nfor i in range(5000):\n    v = f(i, 3, 7)\nprint(v, f(2.5, 1, 3))\n", false);
    compare("def f(x, y):\n    return x * y\nfor i in range(500):\n    v = f(i, 4)\nprint(f(9223372036854775807, 2))\n", true);
    compare("def f(x, y, z, w):\n    return x % y + z - w\nfor i in range(500):\n    v = f(i, 5, 2, 1)\nprint(v, f(-2, 5, 2, 1))\n", false);
    compare("def f(x, y):\n    return x + y\nfor i in range(500):\n    v = f(i, 4)\nprint(f(1, 2, 3))\n", true);
}

#[test]
fn dense_arrays_and_recycled_zeros() {
    let src = "import astranum as an\na = an.array([1, 2, 3])\nb = an.multiply(a, a)\nprint(an.sum(b))\nx = an.array([[1.0, 2.0], [3.0, 4.0]])\ny = an.add(x, x)\nprint(an.sum(y), an.sum(an.subtract(y, an.transpose(x))))\nfor i in range(700):\n    y = an.add(x, x)\nz = an.zeros(2, 2)\nprint(an.sum(z))\n";
    let program = compile(&parse(src).unwrap()).unwrap();
    let mut out = Vec::new();
    Vm::new(&program).run_with_stats(&mut out).unwrap();
    assert_eq!(out, b"14\n20.0 10.0\n0.0\n");
}

#[test]
fn residue_boundaries_and_register_reuse() {
    for m in [1, 2, 7, 8, 9, 127, 128, 129, 901, i64::MAX] {
        compare(
            &format!(
                "t = 1\nfor i in range(27, 913):\n    t = t - ((i % {m}) * 7 + 4)\nprint(i, t)\n"
            ),
            false,
        );
    }
    compare(
        "t = 9223372036854775000\nfor i in range(900):\n    t = t + (i % 3) * 4\n",
        true,
    );
    compare("def f(a,b,c,d,e,f,g,h):\n    return a*b+c*d+e*f+g*h\nfor i in range(600):\n    t = f(i,2,3,4,5,6,7,8)\nprint(t)\n", false);
}

#[test]
fn paged_syntax_preserves_boundaries() {
    let mut src = "x = 1\n".repeat(2050);
    src.push_str("if x == 1:\n    print('ação')\n");
    let pages = astra_syntax::parse_pages(&src).unwrap();
    assert!(pages.len() > 1);
    let flat = parse(&src).unwrap();
    assert!(pages.iter().flatten().eq(&flat));
    src.push_str("y = )\n");
    assert_eq!(
        astra_syntax::parse_pages(&src).unwrap_err(),
        parse(&src).unwrap_err()
    );
}

#[test]
fn computed_field_reads_match_dispatch() {
    for (x, error) in [("3", false), ("2.5", false), ("9223372036854775807", true)] {
        let src = format!(
            "class C:\n    def __init__(self, x):\n        self.x = x\n    def read(self):\n        return self.x + 1\ndef f(c):\n    t = 0\n    for i in range(500):\n        t = t + c.read()\n    return t\nprint(f(C(1)), f(C({x})))\n"
        );
        compare(&src, error);
    }
}

#[test]
fn packed_and_scalar_batches() {
    compare("a = [2, 3, 5]\nb = a\nt = 1\nfor i in range(2000):\n    j = i % 3\n    a[j] = a[j] + 2\n    t = t + a[j]\nprint(b, t, j, i)\n", false);
    compare("a = [9223372036854775600]\nt = 0\nfor i in range(2000):\n    j = i % 1\n    a[j] = a[j] + 1\n    t = t + a[j]\n", true);
    compare("class A:\n    def __init__(self):\n        self.x = 1\n    def add(self, v):\n        self.x = self.x + v\n        return self.x\na = A()\nt = 0\nfor i in range(2000):\n    t = t + a.add(i % 7)\nprint(t, a.x, i)\n", false);
    compare(
        "def f(x,y):\n    return x*y+x\nfor i in range(200):\n    t = f(2.5, -1.0)\nprint(t)\n",
        false,
    );
}

#[test]
fn temporary_objects_do_not_escape() {
    let src = "class Cell:\n    def __init__(self, x):\n        self.x = x\nt = 0\nfor i in range(2000):\n    t = t + Cell(i).x\nprint(t)\n";
    compare(src, false);
    let p = compile(&parse(src).unwrap()).unwrap();
    let stats = Vm::new(&p).run_with_stats(&mut Vec::new()).unwrap();
    assert!(stats.heap.allocations < 100);
}

#[test]
fn nursery_matches_major_collection() {
    let src = "a = [None]\nfor i in range(5000):\n    a[0] = [i]\nprint(a[0][0])\n";
    let p = compile(&parse(src).unwrap()).unwrap();
    let mut out = Vec::new();
    let stats = Vm::new(&p)
        .with_generational_gc()
        .run_with_stats(&mut out)
        .unwrap();
    assert!(stats.heap.minor_collections > 0);
    assert_eq!(out, b"4999\n");
}

#[test]
fn batch_boundaries_fallback_and_late_overflow() {
    for n in [255, 256, 257, 513, 4099] {
        for op in ["+", "-"] {
            compare(
                &format!("a = [1, 2, 3]\nt = 0\nfor i in range({n}):\n    j = i % 3\n    a[j] = a[j] {op} 2\n    t = t + a[j]\nprint(a, t, i, j)\n"),
                false,
            );
            compare(
                &format!("class C:\n    def __init__(self):\n        self.x = 1\n    def f(self, v):\n        self.x = self.x {op} v\n        return self.x\nc = C()\nt = 0\nfor i in range({n}):\n    t = t + c.f(i % 5)\nprint(c.x, t, i)\n"),
                false,
            );
        }
    }
    compare("a = [0]\nt = 9223372036854700000\nfor i in range(1000):\n    j = i % 1\n    a[j] = a[j] + 1\n    t = t + a[j]\n", true);
    compare("class C:\n    def __init__(self):\n        self.x = 0\n    def f(self, v):\n        self.x = self.x + v\n        return self.x\nc = C()\nt = 9223372036854700000\nfor i in range(1000):\n    t = t + c.f(i % 3)\n", true);
}
