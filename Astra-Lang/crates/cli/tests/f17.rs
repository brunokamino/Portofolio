use astra_bytecode::Value;
use astra_compiler::compile;
use astra_syntax::{lex, parse, Kind};
#[test]
fn unicode_columns_and_eof() {
    let tokens = lex("s = '🌙' + name\r\n# ação\n").unwrap();
    assert!(tokens
        .iter()
        .any(|t| matches!(&t.kind,Kind::Name(s) if s=="name") && t.span.column == 11));
    assert_eq!(tokens.last().unwrap().span.line, 3);
    assert_eq!(lex("").unwrap()[0].span.line, 1);
}
#[test]
fn shared_constants_and_append_only_sessions() {
    let a = "d={'x': 4}\nprint(d['x'])\n";
    let b = format!("{a}print(d['x'] + 1)");
    let mut s = astra_vm::Session::default();
    let mut out = vec![];
    for src in [a, b.as_str()] {
        let p = compile(&parse(src).unwrap()).unwrap();
        assert_eq!(
            p.constants
                .iter()
                .filter(|v| matches!(v,Value::Str(s) if s=="x"))
                .count(),
            1
        );
        s.submit(p, &mut out).unwrap();
    }
    assert_eq!(out, b"4\n5\n");
}
#[test]
fn tokens_in_nested_syntax() {
    let p = compile(&parse("s='ação'\nz=[f'{s} {i}' for i in range(2)]\nprint(z[1])").unwrap())
        .unwrap();
    let mut out = vec![];
    astra_vm::Vm::new(&p).run(&mut out).unwrap();
    assert_eq!(out, "ação 1\n".as_bytes());
}
