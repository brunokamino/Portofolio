use astra_bytecode::{decode, encode, Program, Value};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;

fn compile(source: &str) -> Result<Program, String> {
    compile_mode(
        &parse(source).map_err(|e| e.to_string())?,
        &Default::default(),
        true,
    )
    .map_err(|e| e.to_string())
}

fn execute(program: &Program) -> Result<String, String> {
    let program = decode(&encode(program)?)?;
    let run = |specialize| {
        let mut output = Vec::new();
        Vm::new(&program)
            .with_services(false, true, None)
            .with_gc_threshold(1)
            .with_specialization(specialize)
            .run(&mut output)
            .map_err(|e| e.to_string())?;
        String::from_utf8(output).map_err(|e| e.to_string())
    };
    let result = run(true);
    assert_eq!(result, run(false));
    result
}

fn run(source: &str) -> Result<String, String> {
    execute(&compile(source)?)
}

#[test]
fn aggregates_ignore_null_and_match_sqlite_centavos() {
    let source = r#"import sqlite3 as db
rows = [
    {"carteira":"ADM", "valor":10000},
    {"carteira":"ADM", "valor":None},
    {"carteira":"ADM", "valor":-2500},
    {"carteira":"BPG", "valor":8000},
    {"carteira":"BPG", "valor":8000},
    {"carteira":"CL", "valor":None},
    {"carteira":None, "valor":100},
    {"carteira":None, "valor":None}
]
c = db.connect(":memory:")
db.execute(c, "CREATE TABLE pagos(carteira TEXT, valor INTEGER)")
for row in rows:
    db.execute(c, "INSERT INTO pagos VALUES (?, ?)", [row["carteira"], row["valor"]])
summary =
    from rows
    group by carteira
    order by carteira
    select carteira, count() as n, count(valor) as paid, sum(valor) as total, avg(valor) as average, min(valor) as smallest, max(valor) as largest
sql = db.query(c, "SELECT carteira, COUNT(*), COUNT(valor), COALESCE(SUM(valor), 0), AVG(valor), MIN(valor), MAX(valor) FROM pagos GROUP BY carteira ORDER BY carteira")
if len(summary) != len(sql):
    raise ValueError("group count")
for i in range(len(sql)):
    row = summary[i]
    actual = [row["carteira"], row["n"], row["paid"], row["total"], row["average"], row["smallest"], row["largest"]]
    if actual != sql[i]:
        raise ValueError("SQL aggregate mismatch")
db.close(c)
print("SQL aggregates match")"#;
    assert_eq!(run(source).unwrap(), "SQL aggregates match\n");
}

#[test]
fn empty_and_all_null_groups_preserve_sum_zero() {
    let source = r#"for rows in [[], [{"v":None}, {"v":None}]]:
    r = from rows select count() as n, count(v) as present, sum(v) as total, avg(v) as mean, min(v) as lo, max(v) as hi
    print(r[0]["n"], r[0]["present"], r[0]["total"], r[0]["mean"], r[0]["lo"], r[0]["hi"])
empty = from [] group by k select k, count(v) as n
print(len(empty))"#;
    assert_eq!(
        run(source).unwrap(),
        "0 0 0 None None None\n2 0 0 None None None\n0\n"
    );
}

#[test]
fn count_field_has_a_distinct_astc_kind_and_public_count_alias() {
    let mut program = compile(
        "r=from [{\"v\":None},{\"v\":1},{\"v\":False}] select count(v)\nprint(r[0][\"count\"])",
    )
    .unwrap();
    assert_eq!(execute(&program).unwrap(), "2\n");
    let bytes = encode(&program).unwrap();
    assert_eq!(&bytes[..8], b"ASTC\x09\x00\x00\x00");
    let kind = program
        .constants
        .iter_mut()
        .find(|v| **v == Value::Str("count_nonnull".into()))
        .expect("count(field) must not use the legacy count-all operation");
    *kind = Value::Str("count".into());
    assert!(execute(&program)
        .unwrap_err()
        .contains("invalid aggregate field"));
    assert!(parse("r=from [] select count(), count(v)").is_err());
}

#[test]
fn filters_match_sqlite_null_behavior() {
    for (predicate, sql_predicate) in [
        ("v == 5", "v = 5"),
        ("v != 5", "v != 5"),
        ("v < 5", "v < 5"),
        ("v <= 5", "v <= 5"),
        ("v > 5", "v > 5"),
        ("v >= 5", "v >= 5"),
        ("v == None", "v IS NULL"),
        ("v != None", "v IS NOT NULL"),
        ("v > None", "v > NULL"),
        ("v <= None", "v <= NULL"),
    ] {
        let source = r#"import sqlite3 as db
rows = [{"id":0,"v":None}, {"id":1,"v":5}, {"id":2,"v":10}, {"id":3,"v":5}, {"id":4,"v":None}]
c = db.connect(":memory:")
db.execute(c, "CREATE TABLE t(id INTEGER, v INTEGER)")
for row in rows:
    db.execute(c, "INSERT INTO t VALUES (?, ?)", [row["id"], row["v"]])
actual = from rows where PREDICATE order by id select id
expected = db.query(c, "SELECT id FROM t WHERE SQL_PREDICATE ORDER BY id")
if [row["id"] for row in actual] != [row[0] for row in expected]:
    raise ValueError("SQL predicate mismatch")
db.close(c)
print("SQL filter matches")"#
            .replace("SQL_PREDICATE", sql_predicate)
            .replace("PREDICATE", predicate);
        assert_eq!(run(&source).unwrap(), "SQL filter matches\n", "{predicate}");
    }
}

#[test]
fn null_ordering_is_stable_for_hidden_fields_and_aliases() {
    let source = r#"rows = [{"id":0,"v":None}, {"id":1,"v":2}, {"id":2,"v":None}, {"id":3,"v":1}, {"id":4,"v":2}]
a = from rows order by v select id
b = from rows order by v desc select id
c = from rows order by amount select id, v as amount
print([r["id"] for r in a])
print([r["id"] for r in b])
print([r["id"] for r in c])
print([r["id"] for r in rows])
empty = from [] order by v select v
allnull = from [{"v":None},{"v":None}] order by v desc select v
print(len(empty), len(allnull), allnull[0]["v"])"#;
    assert_eq!(
        run(source).unwrap(),
        "[0, 2, 3, 1, 4]\n[1, 4, 3, 0, 2]\n[0, 2, 3, 1, 4]\n[0, 1, 2, 3, 4]\n0 2 None\n"
    );
}

#[test]
fn query_preserves_exact_integer_float_comparison_above_two_to_53() {
    let source = r#"rows = [{"id":0,"v":9007199254740993}, {"id":1,"v":9007199254740992.0}, {"id":2,"v":9007199254740992}, {"id":3,"v":None}]
a = from rows order by v select id
b = from rows order by v desc select id
c = from rows where v > 9007199254740992.0 select id
print([r["id"] for r in a])
print([r["id"] for r in b])
print([r["id"] for r in c])"#;
    assert_eq!(run(source).unwrap(), "[3, 1, 2, 0]\n[0, 1, 2, 3]\n[0]\n");
}

#[test]
fn decimal_aggregates_remain_exact_and_ignore_null() {
    let source = r#"import decimal as d
rows = [{"v":None}, {"v":d.Decimal("0.1")}, {"v":d.Decimal("0.2")}]
r = from rows select sum(v) as total, avg(v) as mean, min(v) as lo, max(v) as hi
print(r[0]["total"], r[0]["mean"] == d.Decimal("0.15"), r[0]["lo"], r[0]["hi"])
ordered = from [{"v":d.Decimal("2")},{"v":1},{"v":None}] order by v select v
print([row["v"] for row in ordered])"#;
    assert_eq!(run(source).unwrap(), "0.3 True 0.1 0.2\n[None, 1, 2]\n");
}

#[test]
fn sorting_incompatible_numeric_families_returns_error_without_panic() {
    for values in [
        "1,d.Decimal('2'),3.0",
        "1,3.0,d.Decimal('2')",
        "d.Decimal('2'),1,3.0",
        "d.Decimal('2'),3.0,1",
        "3.0,1,d.Decimal('2')",
        "3.0,d.Decimal('2'),1",
    ] {
        for operation in [
            "print(sorted(values))",
            "rows=[{\"v\":v} for v in values]\nr=from rows order by v select v",
            "rows=[{\"v\":v} for v in values]\nr=from rows order by v desc select v",
        ] {
            let source = format!("import decimal as d\nvalues=[{values}]\n{operation}");
            assert!(run(&source).unwrap_err().contains("incomparable sort keys"));
        }
    }
}

#[test]
fn general_sorted_keeps_rejecting_nulls() {
    for values in ["[None]", "[1,None]", "[None,None]"] {
        assert!(run(&format!("sorted({values})"))
            .unwrap_err()
            .contains("incomparable sort keys"));
    }
    assert_eq!(run("print(sorted([]))").unwrap(), "[]\n");
}

#[test]
fn missing_fields_are_errors_instead_of_implicit_nulls() {
    for query in [
        "from [{}] select count(v)",
        "from [{}] select sum(v)",
        "from [{}] select avg(v)",
        "from [{}] select min(v)",
        "from [{}] select max(v)",
        "from [{}] where v == None select count()",
        "from [{\"id\":1}] order by v select id",
    ] {
        assert!(run(&format!("r={query}"))
            .unwrap_err()
            .contains("missing query field"));
    }
}

#[test]
fn decoded_query_rejects_invalid_sort_direction() {
    let mut program = compile("r=from [{\"v\":1}] order by v select v").unwrap();
    let direction = program
        .constants
        .iter_mut()
        .find(|v| **v == Value::Str("asc".into()))
        .unwrap();
    *direction = Value::Str("sideways".into());
    assert!(execute(&program)
        .unwrap_err()
        .contains("invalid query sort direction"));
}

#[test]
fn query_and_sorted_failures_are_catchable_without_changing_inputs() {
    let source = r#"import decimal as d
values = [1,d.Decimal("2"),3.0]
rows = [{"v":v} for v in values]
try:
    r = from rows order by v select v
except ValueError:
    print("query family")
try:
    sorted(values)
except ValueError:
    print("sorted family")
try:
    r = from [{"v":"text"}] select sum(v)
except ValueError:
    print("aggregate type")
print(values == [1,d.Decimal("2"),3.0], [r["v"] for r in rows] == values)"#;
    assert_eq!(
        run(source).unwrap(),
        "query family\nsorted family\naggregate type\nTrue True\n"
    );
}

#[test]
fn query_work_budget_cannot_be_caught_as_value_error() {
    let projection = (0..100)
        .map(|i| format!("sum(v) as s{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let source = format!(
        "try:\n    r=from [{{\"v\":1}}] select {projection}\nexcept ValueError:\n    print(\"caught\")"
    );
    let program = decode(&encode(&compile(&source).unwrap()).unwrap()).unwrap();
    for specialize in [false, true] {
        let mut output = Vec::new();
        let error = Vm::new(&program)
            .with_gc_threshold(1)
            .with_specialization(specialize)
            .with_step_limit(350)
            .run(&mut output)
            .unwrap_err();
        assert!(error
            .to_string()
            .contains("VM step limit exceeded during native operation"));
        assert!(output.is_empty());
    }
}

#[test]
fn extrema_cannot_bridge_decimal_and_float_through_an_integer() {
    for (op, pivot) in [("min", 1), ("max", 4)] {
        let keys = [pivot.to_string(), "d.Decimal('2')".into(), "3.0".into()];
        for i in 0..3 {
            for j in 0..3 {
                if i == j {
                    continue;
                }
                let (a, b, c) = (&keys[i], &keys[j], &keys[3 - i - j]);
                let source = format!(
                    r#"import decimal as d
rows = [{{"v":v}} for v in [{a},None,{b},{c}]]
try:
    r = from rows select {op}(v)
except ValueError:
    print("caught")"#
                );
                assert_eq!(run(&source).unwrap(), "caught\n");
            }
        }
    }
}

#[test]
fn field_names_cannot_change_the_exception_kind() {
    let source = r#"import astradata as data
for field in ["VM step limit", "requires --allow-io", "budget exceeds limit"]:
    try:
        data.order_by([{}],field)
    except ValueError:
        print("caught")"#;
    assert_eq!(run(source).unwrap(), "caught\ncaught\ncaught\n");
}

#[test]
fn comparison_domain_is_local_to_each_group() {
    let source = r#"import decimal as d
rows = [{"g":1,"v":1},{"g":1,"v":d.Decimal("2")},{"g":2,"v":3.0},{"g":2,"v":4}]
r = from rows group by g order by g select g, min(v) as lo, max(v) as hi
print(r[0]["lo"], r[1]["hi"])"#;
    assert_eq!(run(source).unwrap(), "1 4\n");
}
