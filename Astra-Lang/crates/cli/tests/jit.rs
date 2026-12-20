#![cfg(feature = "jit")]
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn compare(src: &str, native: bool, fails: bool) {
    let p = compile(&parse(src).unwrap()).unwrap();
    let run = |jit| {
        let mut out = Vec::new();
        let res = Vm::new(&p)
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
