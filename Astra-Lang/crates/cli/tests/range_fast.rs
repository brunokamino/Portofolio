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
