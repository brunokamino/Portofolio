use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
use std::collections::BTreeMap;

fn run(source: &str, database: bool, budget: Option<u64>) -> Result<String, String> {
    let mut modules = BTreeMap::new();
    modules.insert(
        "astra.data".into(),
        parse(include_str!("../stdlib/data.astra")).unwrap(),
    );
    let program = compile_mode(&parse(source).map_err(|e| e.to_string())?, &modules, true)
        .map_err(|e| e.to_string())?;
    let image = encode(&program)?;
    assert_eq!(&image[..8], b"ASTC\x09\x00\x00\x00");
    let program = decode(&image)?;
    let execute = |specialize| {
        let mut output = Vec::new();
        let mut vm = Vm::new(&program)
            .with_services(false, database, None)
            .with_gc_threshold(1)
            .with_specialization(specialize);
        if let Some(steps) = budget {
            vm = vm.with_step_limit(steps);
        }
        vm.run(&mut output).map_err(|e| e.to_string())?;
        String::from_utf8(output).map_err(|e| e.to_string())
    };
    let result = execute(true);
    assert_eq!(result, execute(false));
    result
}

#[test]
fn multiple_fields_and_directions_match_sqlite_with_nulls_and_ties() {
    let source = r#"import astradb as db
from astra.data import order_by
c = db.connect(":memory:")
db.execute(c, "CREATE TABLE pagamentos(seq INTEGER, carteira TEXT, valor INTEGER)")
rows = []
for i in range(48):
    carteira = ["ADM", "BPG", "CL"][i % 3]
    valor = (i % 5) * 100
    if i % 7 == 0:
        carteira = None
    if i % 4 == 0:
        valor = None
    row = {"seq":i, "carteira":carteira, "valor":valor}
    append(rows, row)
    db.execute(c, "INSERT INTO pagamentos VALUES (?, ?, ?)", [i, carteira, valor])
plans = [
    [["carteira", "valor"], [False, True], "carteira ASC, valor DESC"],
    [["carteira", "valor"], [True, False], "carteira DESC, valor ASC"],
    [["valor", "carteira"], [False, False], "valor ASC, carteira ASC"],
    [["carteira", "valor"], True, "carteira DESC, valor DESC"],
    [["carteira", "valor", "seq"], [False, True, False], "carteira ASC, valor DESC, seq ASC"]
]
for plan in plans:
    actual = order_by(rows, plan[0], descending=plan[1])
    expected = db.query(c, "SELECT seq FROM pagamentos ORDER BY " + plan[2] + ", seq ASC")
    if [row["seq"] for row in actual] != [row[0] for row in expected]:
        raise ValueError("order differs from SQLite")
if [row["seq"] for row in rows] != [i for i in range(48)]:
    raise ValueError("source order changed")
db.close(c)
print("SQL order matches")"#;
    assert_eq!(run(source, true, None).unwrap(), "SQL order matches\n");
}

#[test]
fn wrapper_keywords_and_tuples_preserve_identity_and_input_order() {
    let source = r#"from astra.data import order_by
rows = [{"id":0,"g":2,"v":1},{"id":1,"g":1,"v":2},{"id":2,"g":1,"v":3},{"id":3,"g":1,"v":3}]
result = order_by(descending=tuple([False, True]), fields=tuple(["g", "v"]), rows=tuple(rows))
print(type_name(result), [row["id"] for row in result])
print([row["id"] for row in rows])
result[0]["v"] = 99
print(rows[2]["v"])
append(result, {"id":4,"g":0,"v":0})
print(len(rows), len(result))
rows = []
print([row["id"] for row in result])"#;
    assert_eq!(
        run(source, false, None).unwrap(),
        "list [2, 3, 1, 0]\n[0, 1, 2, 3]\n99\n4 5\n[2, 3, 1, 0, 4]\n"
    );
}

#[test]
fn native_single_field_defaults_and_null_order_are_stable() {
    let source = r#"import astradata
rows = [{"id":0,"ação":None},{"id":1,"ação":2},{"id":2,"ação":None},{"id":3,"ação":1},{"id":4,"ação":2}]
print([row["id"] for row in astradata.order_by(rows, "ação")])
print([row["id"] for row in astradata.order_by(rows, "ação", True)])
allnull = [{"id":0,"v":None},{"id":1,"v":None}]
print([row["id"] for row in astradata.order_by(allnull, "v", True)])
print(astradata.order_by([], "v"), astradata.order_by(tuple([]), tuple(["v"])))"#;
    assert_eq!(
        run(source, false, None).unwrap(),
        "[0, 2, 3, 1, 4]\n[1, 4, 3, 0, 2]\n[0, 1]\n[] []\n"
    );
}

#[test]
fn mixed_integer_float_order_remains_exact_above_two_to_53() {
    let source = r#"from astra.data import order_by
rows = [{"id":0,"g":1,"v":9007199254740993},{"id":1,"g":1,"v":9007199254740992.0},{"id":2,"g":1,"v":9007199254740992},{"id":3,"g":1,"v":None}]
print([row["id"] for row in order_by(rows, ["g","v"])])
print([row["id"] for row in order_by(rows, ["g","v"], [False,True])])"#;
    assert_eq!(
        run(source, false, None).unwrap(),
        "[3, 1, 2, 0]\n[0, 1, 2, 3]\n"
    );
}

#[test]
fn decimal_integer_columns_work_but_decimal_float_columns_are_rejected() {
    let source = r#"import decimal as d
from astra.data import order_by
rows = [{"id":0,"v":d.Decimal("2.25")},{"id":1,"v":1},{"id":2,"v":d.Decimal("0.1")},{"id":3,"v":None}]
print([row["id"] for row in order_by(rows, "v")])
for values in [[1,d.Decimal("2"),3.0],[d.Decimal("2"),3.0,1],[3.0,1,d.Decimal("2")]]:
    rows = [{"v":value,"other":0} for value in values]
    try:
        order_by(rows, ["other","v"])
    except ValueError:
        print("mixed family")
    if [row["v"] for row in rows] != values:
        raise ValueError("input changed")"#;
    assert_eq!(
        run(source, false, None).unwrap(),
        "[3, 2, 1, 0]\nmixed family\nmixed family\nmixed family\n"
    );
}

#[test]
fn invalid_rows_selectors_and_directions_raise_value_error() {
    for call in [
        "order_by([], [])",
        "order_by([], ['a','b','c','d','e','f','g','h','i'])",
        "order_by([], [1])",
        "order_by([], None)",
        "order_by([], 'v', 1)",
        "order_by([], ['a','b'], [False])",
        "order_by([], 'v', [0])",
        "order_by([], 'v', None)",
        "order_by(None, 'v')",
        "order_by([1], 'v')",
        "order_by([{}], 'v')",
        "order_by([{'v':True}], 'v')",
        "order_by([{'v':[]}], 'v')",
        "order_by([{'v':1},{'v':'1'}], 'v')",
    ] {
        let source = format!(
            "from astra.data import order_by\ntry:\n    {call}\nexcept ValueError:\n    print('rejected')"
        );
        assert_eq!(run(&source, false, None).unwrap(), "rejected\n", "{call}");
    }
}

#[test]
fn row_and_key_text_limits_are_checked_without_changing_inputs() {
    let text = "x".repeat(65_536);
    let source = format!(
        r#"import astradata
row={{"v":1}}
rows=[row for i in range(100000)]
append(rows,row)
try:
    astradata.order_by(rows,"v")
except ValueError:
    print("row limit",len(rows))
row={{"v":"{text}"}}
rows=[row for i in range(128)]
print(len(astradata.order_by(rows,"v")))
append(rows,row)
try:
    astradata.order_by(rows,"v")
except ValueError:
    print("key limit",len(rows))
print(astradata.order_by([{{"v":2}},{{"v":1}}],"v")[0]["v"])
"#
    );
    assert_eq!(
        run(&source, false, None).unwrap(),
        "row limit 100001\n128\nkey limit 129\n1\n"
    );
}

#[test]
fn selector_bytes_have_a_separate_eight_mib_limit_even_without_rows() {
    let part = "k".repeat(131_072);
    let source = format!(
        r#"import astradata
name="{part}"
name=name+name
name=name+name
name=name+name
print(len(astradata.order_by([], [name for i in range(8)])))
name=name+"x"
try:
    astradata.order_by([], [name for i in range(8)])
except ValueError:
    print("selector limit")
"#
    );
    assert_eq!(run(&source, false, None).unwrap(), "0\nselector limit\n");
}

#[test]
fn long_field_lookups_charge_work_before_repeated_access() {
    let field = "k".repeat(2000);
    let source = format!(
        r#"import astradata
field="{field}"
row={{field:1}}
rows=[row for i in range(1000)]
try:
    astradata.order_by(rows,field)
except ValueError:
    print("must not catch budget")
"#
    );
    let error = run(&source, false, Some(200_000)).unwrap_err();
    assert!(error.contains("VM step limit exceeded during native operation"));
}

#[test]
fn string_comparison_work_is_charged_before_sorting_and_stays_fatal() {
    let text = "prefix".repeat(342);
    let source = format!(
        r#"import astradata
row={{"v":"{text}"}}
rows=[row for i in range(128)]
try:
    astradata.order_by(rows,"v")
except ValueError:
    print("must not catch budget")
"#
    );
    let error = run(&source, false, Some(1_000_000)).unwrap_err();
    assert!(error.contains("VM step limit exceeded during native operation"));
}
