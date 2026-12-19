use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(source: &str) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let program = compile(&ast).map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    Vm::new(&program)
        .with_step_limit(100_000)
        .run(&mut output)
        .map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

#[test]
fn arithmetic_and_variables() {
    assert_eq!(
        run("x = 2 + 3 * 4\nprint(x, (2 + 3) * 4, 5 / 2, 5 // 2, -5 % 2)").unwrap(),
        "14 20 2.5 2 1\n"
    );
}
#[test]
fn indentation_and_branching() {
    assert_eq!(run("x = 0\nwhile x < 3:\n    if x == 1:\n        print('middle')\n    else:\n        print(x)\n    x = x + 1\nprint('done')").unwrap(),
        "0\nmiddle\n2\ndone\n");
}
#[test]
fn short_circuit_and_truthiness() {
    assert_eq!(
        run("print(False and unknown, True or unknown, '' or 'fallback', 7 and 9, not 0)").unwrap(),
        "False True fallback 9 True\n"
    );
}
#[test]
fn strings_and_comments() {
    assert_eq!(run("# initial comment\nname = 'Astra'\nprint('Olá, ' + name, None, True) # comment\nprint()").unwrap(),
        "Olá, Astra None True\n\n");
}
#[test]
fn exact_large_integer_comparison() {
    assert_eq!(
        run("print(9007199254740993 == 9007199254740992.0, 9007199254740993 > 9007199254740992.0)")
            .unwrap(),
        "False True\n"
    );
}
#[test]
fn runtime_diagnostics() {
    assert!(run("print(missing)")
        .unwrap_err()
        .contains("undefined name"));
    assert!(run("print(1 / 0)")
        .unwrap_err()
        .contains("division by zero"));
    assert!(run("print(9223372036854775807 + 1)")
        .unwrap_err()
        .contains("overflow"));
    assert!(run("print('a' - 'b')")
        .unwrap_err()
        .contains("not supported"));
    assert!(run("if False:\n    x = 2\nprint(x)")
        .unwrap_err()
        .contains("undefined name"));
    assert!(run("while True:\n    pass")
        .unwrap_err()
        .contains("step limit"));
}
#[test]
fn invalid_bytecode_is_reported() {
    use astra_bytecode::{Instruction, Location, Op, Program};
    let mut program = Program::default();
    program.code.push(Instruction {
        op: Op::Jump(9),
        location: Location { line: 4, column: 1 },
    });
    let error = Vm::new(&program).run(&mut Vec::new()).unwrap_err();
    assert_eq!(error.location.line, 4);
    assert!(error.message.contains("jump target"));
}

#[test]
fn signed_integer_boundary_and_invalid_not() {
    assert_eq!(
        run("print(-9223372036854775808)").unwrap(),
        "-9223372036854775808\n"
    );
    assert!(run("print(9223372036854775808)")
        .unwrap_err()
        .contains("integer out of range"));
    assert!(run("print(--9223372036854775808)")
        .unwrap_err()
        .contains("overflow"));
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
    assert!(parse(&nested)
        .unwrap_err()
        .message
        .contains("nesting limit"));
    let long = (0..200).map(|_| "1").collect::<Vec<_>>().join("+");
    assert!(parse(&format!("print({long})"))
        .unwrap_err()
        .message
        .contains("size limit"));
    let mut source = String::new();
    for depth in 0..80 {
        source.push_str(&format!("{}if True:\n", " ".repeat(depth * 4)));
    }
    source.push_str(&format!("{}pass\n", " ".repeat(80 * 4)));
    assert!(parse(&source)
        .unwrap_err()
        .message
        .contains("block nesting limit"));
}

#[test]
fn examples_match_expected_output() {
    assert_eq!(
        run(include_str!("../../../examples/hello.astra")).unwrap(),
        "Olá, Astra\nVersão: 0.12.0\n"
    );
    assert_eq!(
        run(include_str!("../../../examples/fibonacci.astra")).unwrap(),
        "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n"
    );
    assert_eq!(
        run(include_str!("../../../examples/control_flow.astra")).unwrap(),
        "Aprovado\nFalse\n2 2\n"
    );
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
    assert!(run("x = 9\ndef f():\n    print(x)\n    x = 1\nf()")
        .unwrap_err()
        .contains("unbound local"));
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
    assert!(run("def f(a):\n    return a\nf()")
        .unwrap_err()
        .contains("expects 1 arguments"));
    assert!(run("x = 3\nx()").unwrap_err().contains("not callable"));
    assert!(run("missing()\ndef missing():\n    pass")
        .unwrap_err()
        .contains("undefined name"));
    assert!(run("return 1")
        .unwrap_err()
        .contains("return outside function"));
    assert!(run("def f(a, a):\n    pass")
        .unwrap_err()
        .contains("duplicate parameter"));
    assert!(run("def f():\n    def g():\n        pass")
        .unwrap_err()
        .contains("module level"));
    assert!(run("if False:\n    def f():\n        pass")
        .unwrap_err()
        .contains("module level"));
}
#[test]
fn recursion_limit_and_early_return() {
    let source = "def f(n):\n    while n > 0:\n        if n == 2:\n            return n\n        n = n - 1\n    return 0\nprint(f(5), 100 + f(0))";
    assert_eq!(run(source).unwrap(), "2 100\n");
    assert!(run("def loop():\n    return loop()\nloop()")
        .unwrap_err()
        .contains("call depth limit"));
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
    assert_eq!(
        run(include_str!("../../../examples/functions.astra")).unwrap(),
        "120 25\n"
    );
}

#[test]
fn range_variants_and_empty_ranges() {
    let source = "for i in range(4):\n    print(i)\nfor i in range(5, 0, -2):\n    print(i)\nfor i in range(2, 5):\n    print(i)\nfor i in range(0, 3, -1):\n    print('bad')\nprint(i)";
    assert_eq!(run(source).unwrap(), "0\n1\n2\n3\n5\n3\n1\n2\n3\n4\n4\n");
}
#[test]
fn range_boundary_without_overflow() {
    let source = "for i in range(9223372036854775806, 9223372036854775807, 3):\n    print(i)\nfor i in range(-9223372036854775807, -9223372036854775808, -3):\n    print(i)";
    assert_eq!(
        run(source).unwrap(),
        "9223372036854775806\n-9223372036854775807\n"
    );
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
    assert!(run("continue")
        .unwrap_err()
        .contains("continue outside loop"));
    assert!(run("for x in 5:\n    pass")
        .unwrap_err()
        .contains("not iterable"));
    assert!(run("range(0, 3, 0)")
        .unwrap_err()
        .contains("step must not be zero"));
    assert!(run("range(True)").unwrap_err().contains("must be integers"));
    assert!(run("range()").unwrap_err().contains("expects 1, 2 or 3"));
    assert!(parse("for x range(3):\n    pass").is_err());
}

#[test]
fn iteration_example_matches_expected_output() {
    assert_eq!(
        run(include_str!("../../../examples/iteration.astra")).unwrap(),
        "16\n3\n"
    );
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
    assert_eq!(
        run(&valid).unwrap(),
        "{\"b\": 3, \"a\": 2} [\"b\", \"a\"]\nTrue True True\nTrue True\n"
    );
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
    assert!(run("print('a'[0.5])")
        .unwrap_err()
        .contains("index must be an integer"));
    assert!(run("print({}['missing'])")
        .unwrap_err()
        .contains("key not found"));
    assert!(run("d = {[]: 1}").unwrap_err().contains("dictionary key"));
    assert!(run("s = 'a'\ns[0] = 'b'")
        .unwrap_err()
        .contains("indexed assignment"));
    assert!(run("append(1, 2)").unwrap_err().contains("expects a list"));
    assert!(run("len(1)").unwrap_err().contains("len expects"));
    assert!(run("d = {'a': 1}\nfor key in d:\n    d['b'] = 2")
        .unwrap_err()
        .contains("changed size"));
    assert!(parse("1 = 2")
        .unwrap_err()
        .message
        .contains("assignment target"));
}
#[test]
fn cycles_format_and_compare_without_recursion_overflow() {
    let source = "a = []\nappend(a, a)\nb = []\nappend(b, b)\nprint(a, a == b)\nd = {}\nd['self'] = d\ne = {}\ne['self'] = e\nprint(d, d == e)\nappend(b, 1)\nprint(a == b)";
    assert_eq!(
        run(source).unwrap(),
        "[[...]] True\n{\"self\": {...}} True\nFalse\n"
    );
}
#[test]
fn dictionary_pass_by_reference_and_loop_return() {
    let source = "def f(d):\n    for k in d:\n        d[k] = d[k] + 1\n        return d\nd = {'a': 1}\nresult = f(d)\nresult['b'] = 2\nprint(d, result)";
    assert_eq!(
        run(source).unwrap(),
        "{\"a\": 2, \"b\": 2} {\"a\": 2, \"b\": 2}\n"
    );
}

#[test]
fn collections_example_matches_expected_output() {
    assert_eq!(
        run(include_str!("../../../examples/collections.astra")).unwrap(),
        "Astra 16.25\n[\"name\", \"scores\", \"average\"]\n"
    );
}

#[test]
fn gc_reclaims_many_cyclic_temporaries() {
    let source = "i = 0\nwhile i < 500:\n    a = []\n    append(a, a)\n    i = i + 1\nprint(i, a)";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program)
        .with_gc_threshold(4)
        .with_step_limit(100_000)
        .run_with_stats(&mut output)
        .unwrap();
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
    let stats = Vm::new(&program)
        .with_gc_threshold(1)
        .run_with_stats(&mut output)
        .unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        "[[10], [20, 1, 2, 3]]\n"
    );
    assert!(stats.heap.collections > 0);
}

#[test]
fn benchmark_fixtures_match_python_reference() {
    for (source, expected) in [
        (
            include_str!("../../../benchmarks/arithmetic.astra"),
            "14399055\n",
        ),
        (
            include_str!("../../../benchmarks/calls.astra"),
            "15000550000\n",
        ),
        (
            include_str!("../../../benchmarks/collections.astra"),
            "1000350000 20001 20005\n",
        ),
        (include_str!("../../../benchmarks/startup.astra"), "42\n"),
    ] {
        let program = compile(&parse(source).unwrap()).unwrap();
        let mut output = Vec::new();
        let stats = Vm::new(&program)
            .with_step_limit(10_000_000)
            .run_with_stats(&mut output)
            .unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
        assert!(stats.instructions > 0);
    }
}

fn run_modules(source: &str, modules: &[(&str, &str)]) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let mut dependencies = std::collections::BTreeMap::new();
    for (name, source) in modules {
        dependencies.insert(name.to_string(), parse(source).map_err(|e| e.to_string())?);
    }
    let program =
        astra_compiler::compile_with_modules(&ast, &dependencies).map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    Vm::new(&program)
        .with_gc_threshold(1)
        .with_step_limit(100_000)
        .run(&mut output)
        .map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

#[test]
fn modules_initialize_once_and_use_separate_namespaces() {
    let module = "print('init')\nx = 7\ndef f(n):\n    if n == 0:\n        return x\n    return f(n - 1) + 1";
    assert_eq!(
        run_modules(
            "x = 99\nimport util\nimport util as alias\nprint(util.x, alias.f(3), x)",
            &[("util", module)]
        )
        .unwrap(),
        "init\n7 10 99\n"
    );
}
#[test]
fn nested_module_import_and_local_alias() {
    let dependencies = [("outer", "import inner as other\ndef f():\n    import inner as local\n    return local.x + other.x"), ("inner", "print('once')\nx = len([1, 2, 3])")];
    assert_eq!(
        run_modules(
            "import outer\nprint(outer.f(), outer.other.x)",
            &dependencies
        )
        .unwrap(),
        "once\n6 3\n"
    );
}
#[test]
fn modules_reject_missing_circular_and_readonly_exports() {
    assert!(run_modules("import absent", &[])
        .unwrap_err()
        .contains("not found"));
    assert!(
        run_modules("import a", &[("a", "import b"), ("b", "import a")])
            .unwrap_err()
            .contains("circular import")
    );
    assert!(run_modules("import a\nprint(a.missing)", &[("a", "x = 1")])
        .unwrap_err()
        .contains("unknown module attribute"));
    assert!(run_modules("import a\na.x = 2", &[("a", "x = 1")])
        .unwrap_err()
        .contains("requires instance"));
    assert!(
        run_modules("import a\nprint(a.x)", &[("a", "if False:\n    x = 1")])
            .unwrap_err()
            .contains("uninitialized module attribute")
    );
}
#[test]
fn classes_constructor_methods_and_instance_fields() {
    let source = "class Counter:\n    def __init__(self, start):\n        self.value = start\n    def add(self, n):\n        self.value = self.value + n\n        return self.value\na = Counter(10)\nb = Counter(20)\nf = a.add\nprint(f(2), Counter.add(b, 3), a.value, b.value)\nalias = a\nalias.value = 5\nprint(a.value, a == alias, a == b)";
    assert_eq!(
        run_modules(source, &[]).unwrap(),
        "12 23 12 23\n5 True False\n"
    );
}
#[test]
fn classes_in_modules_and_methods_see_module_globals() {
    let module = "scale = 5\nclass Box:\n    def __init__(self, n):\n        self.n = n\n    def value(self):\n        return self.n * scale";
    assert_eq!(
        run_modules(
            "scale = 200\nimport model\nb = model.Box(3)\nprint(b.value())",
            &[("model", module)]
        )
        .unwrap(),
        "15\n"
    );
}
#[test]
fn class_bound_method_and_constructor_are_gc_roots() {
    let source = "class Box:\n    def __init__(self):\n        self.data = [5]\n        self = None\n        tmp = [9]\n    def value(self):\n        return self.data[0]\n    def cycle(self):\n        self.link = self\nb = Box()\nb.cycle()\nf = b.value\nb = None\ntmp = [0]\nprint(f())";
    assert_eq!(run_modules(source, &[]).unwrap(), "5\n");
}
#[test]
fn instance_cycles_are_reclaimed() {
    let program = compile(&parse("class Node:\n    pass\ni = 0\nwhile i < 100:\n    n = Node()\n    n.link = n\n    i = i + 1\nprint(i)").unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program)
        .with_gc_threshold(1)
        .run_with_stats(&mut output)
        .unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "100\n");
    assert!(stats.heap.reclaimed >= 98, "{stats:?}");
}
#[test]
fn class_diagnostics_and_field_shadowing() {
    assert_eq!(
        run("class A:\n    def f(self):\n        return 1\na = A()\na.f = 7\nprint(a.f)").unwrap(),
        "7\n"
    );
    assert!(run("class A:\n    pass\nA(1)")
        .unwrap_err()
        .contains("expects 0"));
    assert!(run("class A:\n    def f():\n        pass")
        .unwrap_err()
        .contains("receiver"));
    assert!(
        run("class A:\n    def f(self):\n        pass\n    def f(self):\n        pass")
            .unwrap_err()
            .contains("duplicate method")
    );
    assert!(run("class A:\n    x = 2")
        .unwrap_err()
        .contains("methods and pass"));
    assert!(
        run("class A:\n    def __init__(self):\n        return 1\nA()")
            .unwrap_err()
            .contains("__init__ must return None")
    );
    assert!(run("class A:\n    pass\nprint(A().x)")
        .unwrap_err()
        .contains("unknown attribute"));
    assert!(run("class A:\n    def f(self, n):\n        pass\nA().f()")
        .unwrap_err()
        .contains("expects 1"));
}

#[test]
fn recycled_locals_never_leak_values_between_calls() {
    let source = "def f(flag):\n    if flag:\n        x = [1]\n    return x\nf(True)\nf(False)";
    assert!(run(source).unwrap_err().contains("unbound local 'x'"));
    let source = "def a(x, y, z):\n    return [x, y, z]\ndef b(x):\n    return x\nprint(a(1, 2, 3), b(4), a(5, 6, 7), b(8))";
    assert_eq!(
        run_modules(source, &[]).unwrap(),
        "[1, 2, 3] 4 [5, 6, 7] 8\n"
    );
}
#[test]
fn pooled_frames_do_not_keep_collected_objects_alive() {
    let source = "def make(n):\n    x = []\n    append(x, x)\n    return n\ni = 0\nwhile i < 200:\n    i = make(i + 1)\nprint(i)";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program)
        .with_gc_threshold(1)
        .run_with_stats(&mut output)
        .unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "200\n");
    assert!(stats.heap.reclaimed >= 198, "{stats:?}");
}
#[test]
fn fast_integer_ops_preserve_overflow_and_dynamic_fallback() {
    assert_eq!(
        run("print(3 + 4, 3 - 4, -3 * 4, 3 + 0.5, 'a' + 'b')").unwrap(),
        "7 -1 -12 3.5 ab\n"
    );
    assert!(run("9223372036854775807 + 1")
        .unwrap_err()
        .contains("overflow"));
    assert!(run("-9223372036854775808 - 1")
        .unwrap_err()
        .contains("overflow"));
    assert!(run("9223372036854775807 * 2")
        .unwrap_err()
        .contains("overflow"));
}
#[test]
fn object_and_dictionary_benchmarks_match_python() {
    for (source, expected) in [
        (
            include_str!("../../../benchmarks/objects.astra"),
            "2499950000 100000\n",
        ),
        (
            include_str!("../../../benchmarks/dictionaries.astra"),
            "2398830 50000\n",
        ),
    ] {
        let program = compile(&parse(source).unwrap()).unwrap();
        let mut output = Vec::new();
        Vm::new(&program)
            .with_step_limit(10_000_000)
            .run(&mut output)
            .unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
    }
}

#[test]
fn math_module_constants_functions_and_aliases() {
    let source = "import math as m\nimport math\nf = m.sqrt\nprint(f(81), m.factorial(5), m.gcd(84, 18), m.lcm(12, 18), m.isqrt(9223372036854775807))\nprint(m.isclose(m.sin(m.pi / 2), 1), m.isclose(m.log(1024, 2), 10), m.isclose(m.tau, 2 * m.pi), m.ceil(-2.7), m.floor(-2.7), m.trunc(-2.7), m.hypot(3, 4), math == m)";
    assert_eq!(
        run(source).unwrap(),
        "9.0 120 6 36 3037000499\nTrue True True -2 -3 -2 5.0 True\n"
    );
}
#[test]
fn mathematical_domain_arity_and_type_errors() {
    for expr in [
        "m.sqrt(-1)",
        "m.log(0)",
        "m.log(4, 1)",
        "m.exp(1000)",
        "m.factorial(21)",
        "m.factorial(-1)",
        "m.isqrt(-1)",
        "m.gcd(-9223372036854775808, 0)",
        "m.ceil(9223372036854775808.0)",
        "m.sqrt(True)",
        "m.sqrt()",
        "m.isclose(1, 2, -1)",
    ] {
        assert!(run(&format!("import math as m\n{expr}")).is_err(), "{expr}");
    }
    assert_eq!(
        run("import math\nprint(math.ceil(9223372036854775807), math.isclose(1.0, 1.0))").unwrap(),
        "9223372036854775807 True\n"
    );
}
#[test]
fn math_more_functions_and_precision_cases() {
    assert_eq!(run("import math as m\nprint(m.isclose(m.cos(0), 1), m.isclose(m.tan(0), 0), m.isclose(m.asin(1), m.pi/2), m.isclose(m.acos(0), m.pi/2), m.isclose(m.atan(1), m.pi/4), m.isclose(m.atan2(1, 1), m.pi/4), m.isclose(m.degrees(m.pi), 180), m.isclose(m.radians(180), m.pi), m.isclose(m.log2(16), 4), m.isclose(m.log10(1000), 3), m.isclose(m.exp(0), 1), m.isclose(m.pow(2, 5), 32), m.isclose(m.sinh(0), 0), m.isclose(m.cosh(0), 1), m.isclose(m.tanh(0), 0), m.fabs(-2), m.isfinite(10))").unwrap(),
        "True True True True True True True True True True True True True True True 2.0 True\n");
}
#[test]
fn statistics_list_range_and_fsum() {
    let source = "import statistics as s\nimport math as m\na = [1, 2, 3, 4, 5]\nprint(s.mean(a), s.fmean(range(1, 6)), s.median(a), s.median([4, 1, 3, 2]), s.variance(a), s.pvariance(a))\nprint(m.isclose(s.stdev(a), m.sqrt(2.5)), m.isclose(s.pstdev(a), m.sqrt(2)), m.fsum([10000000000000000.0, 1.0, -10000000000000000.0]), m.fsum([]))\nprint(a)";
    // Population/sample variance are floating point; assert tolerance rather than display precision.
    let source = source.replace(
        "s.variance(a), s.pvariance(a)",
        "m.isclose(s.variance(a), 2.5), m.isclose(s.pvariance(a), 2.0)",
    );
    assert_eq!(
        run(&source).unwrap(),
        "3.0 3.0 3.0 2.5 True True\nTrue True 1.0 0.0\n[1, 2, 3, 4, 5]\n"
    );
}
#[test]
fn statistics_bounds_and_native_budget() {
    for expr in [
        "s.mean([])",
        "s.variance([1])",
        "s.mean([1, 'x'])",
        "s.median(range(100001))",
        "s.mean(5)",
    ] {
        assert!(
            run(&format!("import statistics as s\n{expr}")).is_err(),
            "{expr}"
        );
    }
    let program =
        compile(&parse("import statistics\nprint(statistics.mean(range(1000)))").unwrap()).unwrap();
    let err = Vm::new(&program)
        .with_step_limit(100)
        .run(&mut Vec::new())
        .unwrap_err();
    assert!(err.message.contains("step limit"));
}
#[test]
fn native_module_is_reserved_and_immutable() {
    assert!(run("import math\nmath.pi = 4")
        .unwrap_err()
        .contains("requires instance"));
    assert!(run("import math\nmath.no_such_function()")
        .unwrap_err()
        .contains("unknown attribute"));
    assert!(run_modules("import math", &[("math", "x = 1")])
        .unwrap_err()
        .contains("reserved standard module"));
    assert_eq!(
        run_modules(
            "import util\nprint(util.result)",
            &[("util", "import math\nresult = math.sqrt(16)")]
        )
        .unwrap(),
        "4.0\n"
    );
}
#[test]
fn random_seed_is_reproducible_and_state_is_vm_local() {
    let source = "import random as r\nr.seed(42)\na = [r.random(), r.randint(-9, 9), r.randrange(20, 0, -3), r.uniform(1, 7)]\nr.seed(42)\nb = [r.random(), r.randint(-9, 9), r.randrange(20, 0, -3), r.uniform(1, 7)]\nprint(a == b, a[0] >= 0 and a[0] < 1, a[1] >= -9 and a[1] <= 9, a[2] > 0 and a[2] <= 20, a[3] >= 1 and a[3] <= 7)\nprint(r.randint(3, 3), r.choice([42]), r.choice(range(5, 6)))";
    assert_eq!(
        run_modules(source, &[]).unwrap(),
        "True True True True True\n3 42 5\n"
    );
    assert_eq!(
        run("import random\nprint(random.random())").unwrap(),
        run("import random\nprint(random.random())").unwrap()
    );
}
#[test]
fn random_shuffle_and_random_errors() {
    assert_eq!(run("import random as r\nr.seed(7)\na = [1, 2, 3, 4, 5]\nb = a\nprint(r.shuffle(a))\ntotal = 0\nfor n in a:\n    total = total + n\nprint(total, len(a), a == b)").unwrap(), "None\n15 5 True\n");
    for expr in [
        "r.randint(3, 2)",
        "r.randrange(0)",
        "r.randrange(1, 10, 0)",
        "r.choice([])",
        "r.shuffle(1)",
        "r.seed('x')",
        "r.random(1)",
    ] {
        assert!(
            run(&format!("import random as r\n{expr}")).is_err(),
            "{expr}"
        );
    }
}
#[test]
fn time_clocks_no_sleep_or_external_io() {
    assert_eq!(run("import time\na = time.monotonic()\nb = time.perf_counter()\nprint(time.time() > 0, b >= a, time.monotonic() >= b)").unwrap(), "True True True\n");
    assert!(run("import time\ntime.time(1)").is_err());
}
#[test]
fn json_roundtrip_shared_references_and_gc() {
    let source = r#"import json
a = {"name": "Astra", "values": [1, 2.5, True, None], "unicode": "Olá 😃"}
b = json.loads(json.dumps(a))
print(a == b, b["values"][2], b["unicode"])
shared = [7]
print(json.dumps([shared, shared]))
print(json.loads('{"x":1,"x":2}')["x"])
"#;
    assert_eq!(
        run_modules(source, &[]).unwrap(),
        "True True Olá 😃\n[[7],[7]]\n2\n"
    );
}
#[test]
fn json_rejects_cycles_invalid_values_and_limits() {
    let circular = "import json\na = []\nappend(a, a)\njson.dumps(a)";
    assert!(run(circular).unwrap_err().contains("circular"));
    assert!(run("import json\njson.dumps({1: 2})")
        .unwrap_err()
        .contains("keys must be strings"));
    for data in [
        "'[1,]'",
        "'NaN'",
        "'01'",
        "'null false'",
        "'9223372036854775808'",
    ] {
        assert!(
            run(&format!("import json\njson.loads({data})")).is_err(),
            "{data}"
        );
    }
    let program = compile(&parse("import json\njson.loads('[1,2,3,4,5,6,7]')").unwrap()).unwrap();
    assert!(Vm::new(&program)
        .with_step_limit(10)
        .run(&mut Vec::new())
        .unwrap_err()
        .message
        .contains("step limit"));
}

#[test]
fn exceptions_local_and_normal_paths() {
    let source = "try:\n    print(1)\nexcept:\n    print(0)\ntry:\n    raise 'oops'\n    print(0)\nexcept Exception as e:\n    print(e)";
    assert_eq!(run(source).unwrap(), "1\noops\n");
}

#[test]
fn exceptions_cross_frames_and_keep_payload_alive() {
    let source = "def fail():\n    raise [7]\ndef middle():\n    return 1 + fail()\ndef outer():\n    try:\n        print(2, middle())\n    except Exception as e:\n        x = [3]\n        return e[0] + x[0]\nprint(outer())";
    assert_eq!(run_modules(source, &[]).unwrap(), "10\n");
}

#[test]
fn exceptions_uncaught_report_origin() {
    let err = run("def f():\n    raise 'bad'\nf()").unwrap_err();
    assert!(err.contains("2:5: uncaught exception: bad"), "{err}");
}

#[test]
fn exceptions_do_not_hide_resource_limits() {
    let steps = "try:\n    while True:\n        pass\nexcept:\n    print(0)";
    assert!(run(steps).unwrap_err().contains("step limit"));
    let calls = "def f():\n    return f()\ntry:\n    f()\nexcept:\n    print(0)";
    assert!(run(calls).unwrap_err().contains("call depth limit"));
}

#[test]
fn exceptions_nested_handlers_and_loop_exits() {
    let source = "try:\n    for i in range(3):\n        try:\n            if i == 0:\n                continue\n            break\n        except:\n            print(0)\n    try:\n        raise 1\n    except Exception as e:\n        raise e + 1\nexcept Exception as result:\n    print(result)";
    assert_eq!(run(source).unwrap(), "2\n");
    let source = "for i in range(3):\n    try:\n        for j in range(2):\n            raise i\n    except Exception as e:\n        print(e)";
    assert_eq!(run(source).unwrap(), "0\n1\n2\n");
}

#[test]
fn exceptions_return_removes_handlers() {
    let source = "def f():\n    try:\n        for i in range(2):\n            return i\n    except:\n        return 9\ntry:\n    print(f())\n    raise 1\nexcept:\n    print(2)";
    assert_eq!(run(source).unwrap(), "0\n2\n");
}

#[test]
fn exceptions_retry_module_initialization() {
    let source =
        "for i in range(2):\n    try:\n        import broken\n    except:\n        print(i)";
    assert_eq!(
        run_modules(source, &[("broken", "raise 'failed'")]).unwrap(),
        "0\n1\n"
    );
}

#[test]
fn exceptions_require_complete_syntax() {
    for source in [
        "try:\n    pass",
        "except:\n    pass",
        "raise",
        "try:\n    pass\nexcept Unknown:\n    pass",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
}

#[test]
fn argument_binding_and_imports() {
    assert_eq!(run("from math import sqrt as root\ndef f(a,b=4,c=3):\n    return a + b * c\nprint(f(1,c=2),f(c=1,a=5),root(16))").unwrap(),"9 9 4.0\n");
    for call in ["f(1,a=2)", "f(b=1)", "f(x=3)", "f(a=1,2)", "f(a=1,a=2)"] {
        assert!(run(&format!("def f(a,b=0):\n    return a\n{call}")).is_err());
    }
    assert!(run("def f(a=0,b):\n    pass").is_err());
    assert_eq!(
        run("class A:\n    def f(self,n=4):\n        return n\nprint(A().f(),A().f(n=2))").unwrap(),
        "4 2\n"
    );
}
#[test]
fn context_cleanup_and_immutable_collections() {
    let class="class C:\n    def __enter__(self):\n        return 8\n    def __exit__(self):\n        print('exit')\n";
    let body="def f():\n    with C() as c:\n        return c\nprint(f())\ntry:\n    with C() as c:\n        raise c\nexcept Exception as e:\n    print(e)";
    assert_eq!(
        run_modules(&format!("{class}{body}"), &[]).unwrap(),
        "exit\n8\nexit\n8\n"
    );
    assert_eq!(run_modules("t = tuple([[2],3])\ns = set([3,1,3])\nb = bytes([0,255])\nprint(t[0][0],len(s),b[-1],s == set([1,3]))",&[]).unwrap(),"2 2 255 True\n");
    assert!(run("t = tuple([1])\nt[0] = 2").is_err());
    assert!(run("bytes([256])").is_err());
}

#[test]
fn automation_checks_limits_and_contracts() {
    let src = r#"import csv
import datetime
import re
import pathlib
import os
import argparse
import logging
data = [["a,b", "c"], ["ü", "3"]]
print(csv.loads(csv.dumps(data)) == data)
print(pathlib.name(pathlib.join("folder", "test.txt")))
print(datetime.fromtimestamp(0))
print(re.search("[0-9]+","123"),len(re.findall("[0-9]+","4 6")))
print(len(os.platform()) > 0, argparse.flag("--x"))
logging.info("ok")"#;
    assert_eq!(
        run_modules(src, &[]).unwrap(),
        "True\ntest.txt\n1970-01-01T00:00:00Z\nTrue 2\nTrue False\n"
    );
    for src in [
        "import re\nre.search('[','')",
        "import csv\ncsv.loads('a,b\\nc')",
        "import io\nio.read_text('x')",
        "import tkinter\ntkinter.button('a','b',None)",
    ] {
        assert!(run(src).is_err());
    }
}

#[test]
fn optimized_iteration_keeps_targets_and_closes_handlers() {
    let code="def f():\n    n = 4\n    for n in []:\n        pass\n    for x in range(3):\n        try:\n            if x == 1:\n                break\n            n = n + 1\n        except:\n            return 0\n    return n\nfor k in [7]:\n    print(k,f())";
    let p = compile(&parse(code).unwrap()).unwrap();
    assert!(p.disassemble().contains("ForLocal") && p.disassemble().contains("ForGlobal"));
    assert_eq!(run(code).unwrap(), "7 5\n");
}

#[test]
fn dictionary_index_transition_preserves_replaced_values_and_order() {
    let source="d = {0: 1, 1: 2, 2: 3, 3: 4}\nd[2] = 8\nprint(d[2])\nd[4] = 5\nd[3] = 9\nprint(d[2],d[3],d[4],keys(d))";
    assert_eq!(
        run_modules(source, &[]).unwrap(),
        "8\n8 9 5 [0, 1, 2, 3, 4]\n"
    );
}

#[test]
fn shared_dags_do_not_expand_without_bound() {
    let err = run("a = [0]\nfor n in range(40):\n    a = [a,a]\nprint(a)").unwrap_err();
    assert!(err.contains("formatted value"));
}
#[test]
fn unreachable_cycles_and_live_bound_receivers() {
    let src="class C:\n    def read(self):\n        return self.x\na = C()\na.x = [4]\nread = a.read\na = None\nfor i in range(500):\n    b = []\n    append(b,b)\nprint(read())";
    let p = compile(&parse(src).unwrap()).unwrap();
    let mut out = Vec::new();
    let stats = Vm::new(&p)
        .with_gc_threshold(1)
        .with_object_limit(8)
        .run_with_stats(&mut out)
        .unwrap();
    assert_eq!(out, b"[4]\n");
    assert!(stats.heap.reclaimed > 490 && stats.heap.arena_slots <= 9);
}

#[test]
fn folded_values_preserve_failure_paths_and_unreachable_returns() {
    let src = "def f():\n    return 3 + 4 * 2\n    print(1)\nprint(f())";
    let p = compile(&parse(src).unwrap()).unwrap();
    assert_eq!(p.functions[0].code.len(), 2);
    assert_eq!(run(src).unwrap(), "11\n");
    assert!(run("print(9223372036854775807 + 1)")
        .unwrap_err()
        .contains("overflow"));
    assert_eq!(
        run("print(False and 1 // 0, -5 % 2, 5 % -2)").unwrap(),
        "False 1 -1\n"
    );
}
#[test]
fn polymorphic_method_cache_observes_shadowing() {
    let src="class A:\n    def f(self):\n        return 1\nclass B:\n    def f(self):\n        return 2\ndef call(x):\n    return x.f()\na = A()\nb = B()\nprint(call(a),call(b),call(a))\na.f = b.f\nprint(call(a))";
    assert_eq!(run_modules(src, &[]).unwrap(), "1 2 1\n2\n");
}
#[test]
fn multiline_literals_and_operator_continuation() {
    assert_eq!(
        run(r#"if True:
    values = [
        {"a": 1}, # ] } ignored

        {
            "a": 4,
        },
    ]
    values[0]["a"] +=
        2 +
        3
    print(
        values[0]["a"],
        values[1]["a"],
        "([#",
    )
print(9)"#)
        .unwrap(),
        "6 4 ([#\n9\n"
    );
}
#[test]
fn vars_scope_and_soft_keyword() {
    assert_eq!(run("vars = 8\nx = 9\ndef read():\n    vars:\n        x: int\n        y = x ?? vars\n        z = y + 1\n    print(x,y,z)\nread()\nprint(x,vars)").unwrap(),"None 8 9\n9 8\n");
}
#[test]
fn pipeline_calls_and_defaults() {
    assert_eq!(run("def add(x,n=1):\n    return x+n\nprint(None ?? 2+3 |> add |> add(n=4))\nprint(0 ?? missing(), False ?? missing(), None ?? None ?? 7)\nprint([1,2] |> len)").unwrap(),"10\n0 False 7\n2\n");
}
#[test]
fn pipeline_order_and_short_circuit() {
    assert_eq!(run("def trace(n):\n    print(n)\n    return n\ndef add(a,b):\n    return a+b\nprint(trace(0) ?? trace(1) |> add(trace(2)))").unwrap(),"0\n2\n2\n");
}
#[test]
fn multiline_errors() {
    for (src, msg) in [
        ("a = [\n    1,\n}", "3:1"),
        ("a = (\n    1", "1:5"),
        ("x =\ny = 1", "indent"),
        ("vars:\n    a\n    a = 2", "duplicate"),
        ("vars:\n    a[0] = 1", "expected"),
        ("n = 1 |> 2", "pipeline"),
        ("x =\n    2 +", "continuation"),
    ] {
        let err = run(src).unwrap_err();
        assert!(err.contains(msg), "{src}: {err}");
    }
}
#[test]
fn multiline_module_exports_and_defaults() {
    let config = "vars:\r\n    rate =\r\n        3\r\n    note\r\n";
    assert_eq!(
        run_modules(
            "import cfg\nprint(cfg.rate, cfg.note ?? 'ok')",
            &[("cfg", config)]
        )
        .unwrap(),
        "3 ok\n"
    );
}
#[test]
fn multiline_signature_and_method_stage() {
    assert_eq!(
        run(r#"def transform(
    xs,
    factor: int = 2,
):
    return [
        n * factor
        for n in xs
        if n > 0
    ]
values = (
    [0,1,2]
    |> transform(factor=4)
)
print(values)
print(["a","b"] |> "-".join)
print("" ?? "fallback", [] ?? [1], {} ?? {"a": 1})"#)
        .unwrap(),
        "[4, 8]\na-b\n [] {}\n"
    );
}
