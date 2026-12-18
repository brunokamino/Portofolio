use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(source: &str) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let program = compile(&ast).map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    Vm::new(&program).with_step_limit(100_000).run(&mut output).map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

#[test]
fn arithmetic_and_variables() {
    assert_eq!(run("x = 2 + 3 * 4\nprint(x, (2 + 3) * 4, 5 / 2, 5 // 2, -5 % 2)").unwrap(),
        "14 20 2.5 2 1\n");
}
#[test]
fn indentation_and_branching() {
    assert_eq!(run("x = 0\nwhile x < 3:\n    if x == 1:\n        print('middle')\n    else:\n        print(x)\n    x = x + 1\nprint('done')").unwrap(),
        "0\nmiddle\n2\ndone\n");
}
#[test]
fn short_circuit_and_truthiness() {
    assert_eq!(run("print(False and unknown, True or unknown, '' or 'fallback', 7 and 9, not 0)").unwrap(),
        "False True fallback 9 True\n");
}
#[test]
fn strings_and_comments() {
    assert_eq!(run("# initial comment\nname = 'Astra'\nprint('Olá, ' + name, None, True) # comment\nprint()").unwrap(),
        "Olá, Astra None True\n\n");
}
#[test]
fn exact_large_integer_comparison() {
    assert_eq!(run("print(9007199254740993 == 9007199254740992.0, 9007199254740993 > 9007199254740992.0)").unwrap(),
        "False True\n");
}
#[test]
fn runtime_diagnostics() {
    assert!(run("print(missing)").unwrap_err().contains("undefined name"));
    assert!(run("print(1 / 0)").unwrap_err().contains("division by zero"));
    assert!(run("print(9223372036854775807 + 1)").unwrap_err().contains("overflow"));
    assert!(run("print('a' - 'b')").unwrap_err().contains("not supported"));
    assert!(run("if False:\n    x = 2\nprint(x)").unwrap_err().contains("undefined name"));
    assert!(run("while True:\n    pass").unwrap_err().contains("step limit"));
}
#[test]
fn invalid_bytecode_is_reported() {
    use astra_bytecode::{Instruction, Location, Op, Program};
    let mut program = Program::default();
    program.code.push(Instruction { op: Op::Jump(9), location: Location { line: 4, column: 1 } });
    let error = Vm::new(&program).run(&mut Vec::new()).unwrap_err();
    assert_eq!(error.location.line, 4);
    assert!(error.message.contains("jump target"));
}

#[test]
fn signed_integer_boundary_and_invalid_not() {
    assert_eq!(run("print(-9223372036854775808)").unwrap(), "-9223372036854775808\n");
    assert!(run("print(9223372036854775808)").unwrap_err().contains("integer out of range"));
    assert!(run("print(--9223372036854775808)").unwrap_err().contains("overflow"));
    assert!(parse("print(1 + not True)").is_err());
    assert_eq!(run("print(not 1 == 1, not not 1)").unwrap(), "False True\n");
}

#[test]
fn compiler_bytecode_passes_verifier() {
    let source = "x = 3\nwhile x:\n    if x == 2 or x == 1:\n        print(x)\n    else:\n        pass\n    x = x - 1\n";
    let ast = parse(source).unwrap();
    let program = compile(&ast).unwrap();
    assert!(astra_bytecode::verify(&program).is_ok());
    assert_eq!(run(source).unwrap(), "2\n1\n");
}

#[test]
fn parser_limits_large_expressions_and_blocks() {
    let nested = format!("print({}1{})", "(".repeat(100), ")".repeat(100));
    assert!(parse(&nested).unwrap_err().message.contains("nesting limit"));
    let long = (0..200).map(|_| "1").collect::<Vec<_>>().join("+");
    assert!(parse(&format!("print({long})")).unwrap_err().message.contains("size limit"));
    let mut source = String::new();
    for depth in 0..80 {
        source.push_str(&format!("{}if True:\n", " ".repeat(depth * 4)));
    }
    source.push_str(&format!("{}pass\n", " ".repeat(80 * 4)));
    assert!(parse(&source).unwrap_err().message.contains("block nesting limit"));
}

#[test]
fn examples_match_expected_output() {
    assert_eq!(run(include_str!("../../../examples/hello.astra")).unwrap(), "Olá, Astra\nVersão: 0.1\n");
    assert_eq!(run(include_str!("../../../examples/fibonacci.astra")).unwrap(), "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
    assert_eq!(run(include_str!("../../../examples/control_flow.astra")).unwrap(), "Aprovado\nFalse\n2 2\n");
}

#[test]
fn functions_parameters_and_recursive_calls() {
    let source = "def fib(n):\n    if n <= 1:\n        return n\n    return fib(n - 1) + fib(n - 2)\ni = 0\nwhile i < 10:\n    print(fib(i))\n    i = i + 1";
    assert_eq!(run(source).unwrap(), "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
}
#[test]
fn nested_call_operands_and_evaluation_order() {
    let source = "def mark(x):\n    print(x)\n    return x\ndef add(a, b):\n    return a + b\nprint(1 + add(mark(2), add(mark(3), mark(4))))";
    assert_eq!(run(source).unwrap(), "2\n3\n4\n10\n");
}
#[test]
fn globals_locals_and_implicit_return() {
    let source = "x = 10\ndef f(x):\n    x = x + 2\n    return x\ndef g():\n    y = x + 3\n    return y\ndef noop():\n    pass\ndef empty():\n    return\nprint(f(5), x, g(), noop(), empty())";
    assert_eq!(run(source).unwrap(), "7 10 13 None None\n");
    assert!(run("x = 9\ndef f():\n    print(x)\n    x = 1\nf()").unwrap_err().contains("unbound local"));
}
#[test]
fn function_value_alias_and_mutual_recursion() {
    let source = "def even(n):\n    if n == 0:\n        return True\n    return odd(n - 1)\ndef odd(n):\n    if n == 0:\n        return False\n    return even(n - 1)\ncheck = even\nprint(check(4), check(5), check == even, -odd(0) if False else None)";
    // Conditional expressions are not implemented; reject them instead of silently misparsing.
    assert!(parse(source).is_err());
    let valid = source.replace(", -odd(0) if False else None", "");
    assert_eq!(run(&valid).unwrap(), "True False True\n");
}
#[test]
fn calls_and_short_circuit() {
    let source = "def one():\n    return 1\ndef get():\n    return one\nprint(-one(), get()(), False and missing(), True or missing())";
    assert_eq!(run(source).unwrap(), "-1 1 False True\n");
}
#[test]
fn arity_callability_and_semantic_errors() {
    assert!(run("def f(a):\n    return a\nf()").unwrap_err().contains("expects 1 arguments"));
    assert!(run("x = 3\nx()").unwrap_err().contains("not callable"));
    assert!(run("missing()\ndef missing():\n    pass").unwrap_err().contains("undefined name"));
    assert!(run("return 1").unwrap_err().contains("return outside function"));
    assert!(run("def f(a, a):\n    pass").unwrap_err().contains("duplicate parameter"));
    assert!(run("def f():\n    def g():\n        pass").unwrap_err().contains("module level"));
    assert!(run("if False:\n    def f():\n        pass").unwrap_err().contains("module level"));
}
#[test]
fn recursion_limit_and_early_return() {
    let source = "def f(n):\n    while n > 0:\n        if n == 2:\n            return n\n        n = n - 1\n    return 0\nprint(f(5), 100 + f(0))";
    assert_eq!(run(source).unwrap(), "2 100\n");
    assert!(run("def loop():\n    return loop()\nloop()").unwrap_err().contains("call depth limit"));
}
#[test]
fn function_disassembly_labels() {
    let program = compile(&parse("def f(a):\n    return a + 1\nprint(f(2))").unwrap()).unwrap();
    let listing = program.disassemble();
    assert!(listing.contains("function #0 f / 1 args"));
    assert!(listing.contains("LoadLocal(0)"));
    assert!(listing.contains("Call(1)"));
    assert!(listing.contains("Return"));
}

#[test]
fn functions_example_matches_expected_output() {
    assert_eq!(run(include_str!("../../../examples/functions.astra")).unwrap(), "120 25\n");
}
