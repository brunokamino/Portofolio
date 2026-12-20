#![cfg(feature = "jit")]
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn compare(src: &str, native: bool, fails: bool) {
    let p = compile(&parse(src).unwrap()).unwrap();
    let run = |jit| {
        let mut out = Vec::new();
        let res = Vm::new(&p)
            .with_specialization(jit)
            .with_jit(jit)
            .run_with_stats(&mut out)
            .map(|s| (s.instructions, s.jit_iterations))
            .map_err(|e| e.to_string());
        (out, res)
    };
    let (before, expected) = run(false);
    let (after, actual) = run(true);
    assert_eq!(before, after);
    assert_eq!(actual.is_err(), fails);
    if let Ok((_, iterations)) = &actual {
        assert_eq!(*iterations > 0, native);
    }
    assert_eq!(expected.map(|s| s.0), actual.map(|s| s.0));
}

#[test]
fn reduction_matches_dispatch() {
    compare("def f(x):\n    return x * 3 + 7\nt = 0\nfor i in range(140000):\n    t = t + f(i)\nprint(t, i)\n", true, false);
    compare("def f(x,y,z):\n    return x*y-z\nt = 8\nfor i in range(-12, 9045):\n    t = t + f(i, 5, 7)\nprint(t, i)\n", true, false);
    compare(
        "def f(x):\n    return x % 3\nt = 0\nfor i in range(7000):\n    t = t + f(i)\nprint(t)\n",
        false,
        false,
    );
    compare("def f(x):\n    return x * 1000000000000000\nt = 0\nfor i in range(10000):\n    t = t + f(i)\n", false, true);
}

#[test]
fn steps_disable_jit() {
    let p = compile(
        &parse("def f(x):\n    return x + 1\nt = 0\nfor i in range(6000):\n    t = t + f(i)\n")
            .unwrap(),
    )
    .unwrap();
    let s = Vm::new(&p)
        .with_jit(true)
        .with_step_limit(1000000)
        .run_with_stats(&mut Vec::new())
        .unwrap();
    assert_eq!(s.jit_iterations, 0);
}

#[test]
fn local_reductions_recheck_site_and_callee() {
    compare("def f(x, y):\n    return x * y\ndef g(x, y):\n    return x + y\nh = f\ndef a(n):\n    t = 0\n    for i in range(n):\n        t = t + h(i, 4)\n    return t\ndef b(n):\n    t = 0\n    for i in range(n):\n        t = t + h(i, 9)\n    return t\nh = f\nprint(a(17000), b(17000))\nh = g\nprint(a(17000))\n", true, false);
}

#[test]
fn checked_intermediates_and_float_order() {
    compare("def f(x, y):\n    a = x * y\n    b = a - 2\n    return a + b * 3\nt = 0\nw = 4\nfor i in range(70000):\n    t = t - f(i, w)\nprint(t,i)\n",true,false);
    compare("def f(x, y):\n    a = x * y\n    return a + 0.125\nt = 0.0\nfor i in range(-100, 71000):\n    t = t + f(i, 0.5)\nprint(t,i)\n", true,false);
    compare("def f(x,y):\n    return x * y\nt = 0.0\nfor i in range(9000):\n    t = t + f(i, 1e303)\n",false,true);
    compare("def f(x,y):\n    return x*y\nt = 1\nfor i in range(6000):\n    t = t + f(i,t)\n",false,true);
}

#[test]
fn snapshots_are_checked_on_reentry() {
    compare("def f(x):\n    return x * x\na = [1,2,3]\nt = 0\nfor j in range(3):\n    a[1] = j\n    for i in range(17000):\n        t = t + f(a[i % 3])\nprint(t, i, a)\n",true,false);
    compare("class C:\n    def __init__(self, w):\n        self.w = w\n    def apply(self, n):\n        return self.w * n + 1\nc = C(2)\nt = 0\nfor j in range(3):\n    c.w = j\n    for i in range(17000):\n        t = t + c.apply(i)\nprint(t, c.w)\n",true,false);
    compare("def f(x):\n    return x + 1\na = [1,2.5]\nt = 0.0\nfor i in range(7000):\n    t = t + f(a[i % 2])\nprint(t)\n",false,false);
}
