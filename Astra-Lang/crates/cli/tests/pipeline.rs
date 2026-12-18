use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(source: &str) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let program = compile(&ast);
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
    let program = compile(&ast);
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
