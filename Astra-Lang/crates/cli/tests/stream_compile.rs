use astra_bytecode::encode;
use astra_compiler::{compile_mode, compile_stream};
use astra_syntax::{parse, visit_pages};

#[test]
fn same_bytecode_at_page_boundaries() {
    for count in [255, 256, 257, 1024] {
        let mut s = "x = 1\r\n".repeat(count);
        s.push_str("def square(n):\n    return n * n\nprint(square(x))\n");
        s.push_str("rows = [{\"v\":1}]\nr = from rows select sum(v) as total\n");
        let modules = Default::default();
        let reference = compile_mode(&parse(&s).unwrap(), &modules, false).unwrap();
        let actual = compile_stream(&s, &modules, false).unwrap();
        assert_eq!(encode(&reference).unwrap(), encode(&actual).unwrap());
    }
}

#[test]
fn malformed_tail_preserves_location() {
    let s = format!("{}x = (1\n", "x = 0\n".repeat(300));
    let error = visit_pages(&s, |_| Ok(())).unwrap_err();
    assert_eq!(error, parse(&s).unwrap_err());
}
