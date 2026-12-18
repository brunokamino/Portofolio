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

#[test]
fn range_variants_and_empty_ranges() {
    let source = "for i in range(4):\n    print(i)\nfor i in range(5, 0, -2):\n    print(i)\nfor i in range(2, 5):\n    print(i)\nfor i in range(0, 3, -1):\n    print('bad')\nprint(i)";
    assert_eq!(run(source).unwrap(), "0\n1\n2\n3\n5\n3\n1\n2\n3\n4\n4\n");
}
#[test]
fn range_boundary_without_overflow() {
    let source = "for i in range(9223372036854775806, 9223372036854775807, 3):\n    print(i)\nfor i in range(-9223372036854775807, -9223372036854775808, -3):\n    print(i)";
    assert_eq!(run(source).unwrap(), "9223372036854775806\n-9223372036854775807\n");
}
#[test]
fn break_continue_nested_loops() {
    let source = "for i in range(3):\n    if i == 1:\n        continue\n    for j in range(5):\n        if j == 2:\n            break\n        print(i, j)\nprint('end')";
    assert_eq!(run(source).unwrap(), "0 0\n0 1\n2 0\n2 1\nend\n");
    let while_source = "i = 0\nwhile True:\n    i = i + 1\n    if i == 1:\n        continue\n    if i == 3:\n        break\n    print(i)\nprint(i)";
    assert_eq!(run(while_source).unwrap(), "2\n3\n");
}
#[test]
fn iterator_cleanup_when_returning_from_nested_loops() {
    let source = "def f():\n    for i in range(3):\n        while True:\n            for j in range(3):\n                if j == 1:\n                    return i + j + 10\nprint(100 + f(), f())";
    assert_eq!(run(source).unwrap(), "111 11\n");
    let no_item = "def f():\n    for i in range(0):\n        pass\n    return i\nf()";
    assert!(run(no_item).unwrap_err().contains("unbound local"));
}
#[test]
fn for_iterable_evaluated_once_and_builtin_aliasing() {
    let source = "def values():\n    print('once')\n    return range(2)\nfor x in values():\n    print(x)\nconstructor = range\nrange = 3\nfor x in constructor(2):\n    print(x)\nprint(not constructor(0))";
    assert_eq!(run(source).unwrap(), "once\n0\n1\n0\n1\nTrue\n");
}
#[test]
fn iteration_and_range_errors() {
    assert!(run("break").unwrap_err().contains("break outside loop"));
    assert!(run("continue").unwrap_err().contains("continue outside loop"));
    assert!(run("for x in 5:\n    pass").unwrap_err().contains("not iterable"));
    assert!(run("range(0, 3, 0)").unwrap_err().contains("step must not be zero"));
    assert!(run("range(True)").unwrap_err().contains("must be integers"));
    assert!(run("range()").unwrap_err().contains("expects 1, 2 or 3"));
    assert!(parse("for x range(3):\n    pass").is_err());
}

#[test]
fn iteration_example_matches_expected_output() {
    assert_eq!(run(include_str!("../../../examples/iteration.astra")).unwrap(), "16\n3\n");
}

#[test]
fn list_dictionary_indexing_and_aliases() {
    let source = "a = [1, 2, 3,]\nb = a\nb[-1] = 9\nappend(a, 4)\nd = {'name': 'Astra', 'scores': a,}\nd['name'] = 'VM'\nd['scores'][0] = 8\nprint(a, b, d['name'], len(d), len(a))";
    assert_eq!(run(source).unwrap(), "[8, 2, 9, 4] [8, 2, 9, 4] VM 2 4\n");
}
#[test]
fn dictionary_order_duplicates_and_structural_equality() {
    let source = "d = {'b': 1, 'a': 2, 'b': 3}\nprint(d, keys(d))\nprint(d == {'a': 2, 'b': 3}, [1, [2]] == [1.0, [2]], [] != [1])\nprint(not {}, not [], bool_like = 1)";
    assert!(parse(source).is_err());
    let valid = source.replace(", bool_like = 1", "");
    assert_eq!(run(&valid).unwrap(), "{\"b\": 3, \"a\": 2} [\"b\", \"a\"]\nTrue True True\nTrue True\n");
}
#[test]
fn collections_iterate_and_unicode_strings() {
    let source = "for x in [3, 4]:\n    print(x)\nfor k in {'a': 2, 'b': 3}:\n    print(k)\nfor ch in 'á猫':\n    print(ch)\nprint('á猫'[-1], len('á猫'), len(range(10, -1, -3)))";
    assert_eq!(run(source).unwrap(), "3\n4\na\nb\ná\n猫\n猫 2 4\n");
}
#[test]
fn collection_return_and_rhs_before_target() {
    let source = "def value():\n    print('right')\n    return 7\ndef idx():\n    print('left')\n    return 0\ndef create():\n    return [1]\na = create()\na[idx()] = value()\nprint(a)";
    assert_eq!(run(source).unwrap(), "right\nleft\n[7]\n");
}
#[test]
fn collection_errors_are_diagnostics() {
    assert!(run("print([1][1])").unwrap_err().contains("out of bounds"));
    assert!(run("print('a'[0.5])").unwrap_err().contains("index must be an integer"));
    assert!(run("print({}['missing'])").unwrap_err().contains("key not found"));
    assert!(run("d = {[]: 1}").unwrap_err().contains("dictionary key"));
    assert!(run("s = 'a'\ns[0] = 'b'").unwrap_err().contains("indexed assignment"));
    assert!(run("append(1, 2)").unwrap_err().contains("expects a list"));
    assert!(run("len(1)").unwrap_err().contains("len expects"));
    assert!(run("d = {'a': 1}\nfor key in d:\n    d['b'] = 2").unwrap_err().contains("changed size"));
    assert!(parse("1 = 2").unwrap_err().message.contains("assignment target"));
}
#[test]
fn cycles_format_and_compare_without_recursion_overflow() {
    let source = "a = []\nappend(a, a)\nb = []\nappend(b, b)\nprint(a, a == b)\nd = {}\nd['self'] = d\ne = {}\ne['self'] = e\nprint(d, d == e)\nappend(b, 1)\nprint(a == b)";
    assert_eq!(run(source).unwrap(), "[[...]] True\n{\"self\": {...}} True\nFalse\n");
}
#[test]
fn dictionary_pass_by_reference_and_loop_return() {
    let source = "def f(d):\n    for k in d:\n        d[k] = d[k] + 1\n        return d\nd = {'a': 1}\nresult = f(d)\nresult['b'] = 2\nprint(d, result)";
    assert_eq!(run(source).unwrap(), "{\"a\": 2, \"b\": 2} {\"a\": 2, \"b\": 2}\n");
}

#[test]
fn collections_example_matches_expected_output() {
    assert_eq!(run(include_str!("../../../examples/collections.astra")).unwrap(), "Astra 16.25\n[\"name\", \"scores\", \"average\"]\n");
}

#[test]
fn gc_reclaims_many_cyclic_temporaries() {
    let source = "i = 0\nwhile i < 500:\n    a = []\n    append(a, a)\n    i = i + 1\nprint(i, a)";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(4).with_step_limit(100_000).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "500 [[...]]\n");
    assert_eq!(stats.heap.allocations, 500);
    assert!(stats.heap.collections > 0);
    assert!(stats.heap.reclaimed > 490);
    assert!(stats.heap.arena_slots <= 10, "{stats:?}");
    assert!(stats.instructions > 500);
}
#[test]
fn gc_preserves_stack_iterator_globals_and_locals() {
    let source = "global_list = [10]\ndef collect(n):\n    local_list = [20]\n    for item in [1, 2, 3]:\n        tmp = []\n        tmp2 = {'x': tmp}\n        append(local_list, item)\n    return [global_list, local_list]\nprint(collect(0))";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(1).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "[[10], [20, 1, 2, 3]]\n");
    assert!(stats.heap.collections > 0);
}

#[test]
fn benchmark_fixtures_match_python_reference() {
    for (source, expected) in [
        (include_str!("../../../benchmarks/arithmetic.astra"), "14399055\n"),
        (include_str!("../../../benchmarks/calls.astra"), "15000550000\n"),
        (include_str!("../../../benchmarks/collections.astra"), "1000350000 20001 20005\n"),
        (include_str!("../../../benchmarks/startup.astra"), "42\n"),
    ] {
        let program = compile(&parse(source).unwrap()).unwrap();
        let mut output = Vec::new();
        let stats = Vm::new(&program).with_step_limit(10_000_000).run_with_stats(&mut output).unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
        assert!(stats.instructions > 0);
    }
}
