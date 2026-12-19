use astra_bytecode::{decode, encode, Program};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;

fn check(source: &str, types: bool) -> Result<Program, String> {
    compile_mode(&parse(source).unwrap(), &Default::default(), types).map_err(|e| e.to_string())
}
fn run(source: &str, types: bool) -> Result<String, String> {
    let program = decode(&encode(&check(source, types)?)?)?;
    let mut output = Vec::new();
    Vm::new(&program)
        .run(&mut output)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(output).unwrap())
}
fn rejects(source: &str, diagnostic: &str) {
    let error = check(source, true).expect_err("expected compile error");
    assert!(error.contains(diagnostic), "{error}");
    assert!(check(source, false).is_ok());
}

#[test]
fn independent_match_arms() {
    let source = "x='ok'\nmatch 2:\n    case 1:\n        x=5\n    case _:\n        y:str=x\n        print(y)";
    assert_eq!(run(source, true).unwrap(), "ok\n");
}
#[test]
fn exhaustive_match() {
    rejects("match 2:\n    case 1:\n        a=1\n    case 2:\n        a=2\n    case _:\n        a=3\nb:str=a", "expected str, inferred int");
}
#[test]
fn if_join_in_function() {
    rejects(
        "def f(n:int)->str:\n    if n:\n        x=4\n    else:\n        x=8\n    return x",
        "expected str, inferred int",
    );
}
#[test]
fn nested_branches() {
    rejects(
        "if True:\n    if False:\n        a=1\n    else:\n        a=2\nelse:\n    a=3\nx:bool=a",
        "expected bool, inferred int",
    );
}
#[test]
fn implicit_paths_keep_runtime_guards() {
    for block in ["if False:\n    x=1", "match 2:\n    case 1:\n        x=1"] {
        let source = format!("x='ok'\n{block}\ny:str=x\nprint(y)");
        assert_eq!(run(&source, true).unwrap(), "ok\n");
    }
}
#[test]
fn divergent_types_checked_at_runtime() {
    let source = "if True:\n    x=1\nelse:\n    x='ok'\ny:str=x";
    assert!(check(source, true).is_ok());
    assert!(run(source, true)
        .unwrap_err()
        .contains("expected str, got int"));
}
#[test]
fn parameter_inference() {
    rejects(
        "def f(x:int)->str:\n    return x+1",
        "expected str, inferred int",
    );
    assert_eq!(
        run("def f(x:Any)->str:\n    return x\nprint(f('a'))", true).unwrap(),
        "a\n"
    );
}
#[test]
fn trailing_default_alignment() {
    let source = "def f(a:str, b:int=-2, c:bool=1):\n    return c\nprint(f('a'))";
    rejects(source, "default for c: expected bool, inferred int");
    assert_eq!(run(source, false).unwrap(), "1\n");
}
#[test]
fn method_defaults() {
    rejects(
        "class C:\n    def f(self, x:int='a'):\n        return x",
        "default for x: expected int, inferred str",
    );
}
#[test]
fn declaration_resets_prior_facts() {
    let source = "x=1\nvars:\n    x: Any\ny:str=x";
    assert!(check(source, true).is_ok());
    assert!(run(source, true)
        .unwrap_err()
        .contains("expected str, got None"));
}
#[test]
fn example_roundtrip() {
    let source = include_str!("../../../examples/fluxo20.astra");
    for types in [false, true] {
        assert_eq!(run(source, types).unwrap(), "125 amanhã\n0 agendar\n");
    }
}
