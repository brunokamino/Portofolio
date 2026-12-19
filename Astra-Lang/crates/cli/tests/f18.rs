use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
fn run(src: &str, typed: bool) -> Result<String, String> {
    let ast = parse(src).map_err(|e| e.to_string())?;
    let p = compile_mode(&ast, &Default::default(), typed).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let mut out = vec![];
    Vm::new(&p).run(&mut out).map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}
#[test]
fn inferred_types_and_dynamic_default() {
    let s = "a=3\nb=a+4\nc:str=b\nprint(c)";
    assert!(run(s, true)
        .unwrap_err()
        .contains("expected str, inferred int"));
    assert_eq!(run(s, false).unwrap(), "7\n");
}
#[test]
fn checked_calls() {
    let s = "def f(x:int=1)->int:\n    return x+1\nprint(f(x='a'))";
    assert!(run(s, true).unwrap_err().contains("expected int, got str"));
    assert_eq!(
        run("def f(x:int=1)->int:\n    return x+1\nprint(f())", true).unwrap(),
        "2\n"
    );
}
#[test]
fn result_contract() {
    for body in ["return x", "pass"] {
        assert!(run(
            &format!("def f(x:Any)->int:\n    {body}\nprint(f('a'))"),
            true
        )
        .unwrap_err()
        .contains("expected int"));
    }
}
#[test]
fn annotated_reassignment_and_loop() {
    for tail in [
        "x='oops'",
        "x,b=['a',4]",
        "for x in ['a']:\n    pass",
        "x+=0.5",
    ] {
        assert!(
            run(&format!("x:int=0\n{tail}"), true)
                .unwrap_err()
                .contains("expected int"),
            "{tail}"
        );
    }
}
#[test]
fn inheritance_and_any() {
    assert_eq!(run("class A:\n    pass\nclass B(A):\n    pass\ndef f(x:A)->Any:\n    return type_name(x)\nprint(f(B()))",true).unwrap(),"B\n");
}
#[test]
fn vars_and_comprehension_shadow() {
    assert_eq!(
        run(
            "vars:\n    x:int\nx=4\nv=[a for x,a in [['a',7]]]\nprint(x,v[0])",
            true
        )
        .unwrap(),
        "4 7\n"
    );
}
#[test]
fn guarded_hot_loop() {
    assert!(run("def identity(v):\n    return v\nx:int=0\nfor i in range(90):\n    x=identity(i)\nx=identity('x')",true).unwrap_err().contains("expected int, got str"));
}
#[test]
fn annotations_in_modules() {
    let src = parse("import util\nprint(util.f('oops'))").unwrap();
    let modules = [(
        "util".to_string(),
        parse("def f(x:int):\n    return x").unwrap(),
    )]
    .into_iter()
    .collect();
    let p = compile_mode(&src, &modules, true).unwrap();
    assert!(Vm::new(&p)
        .run(&mut Vec::new())
        .unwrap_err()
        .to_string()
        .contains("expected int"));
}
