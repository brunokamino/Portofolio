use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
use std::collections::BTreeMap;

fn run(source: &str, database: bool) -> Result<String, String> {
    run_with_budget(source, database, None)
}

fn run_with_budget(source: &str, database: bool, budget: Option<u64>) -> Result<String, String> {
    let sources = [
        ("astra.data", include_str!("../stdlib/data.astra")),
        ("astra.dao", include_str!("../stdlib/dao.astra")),
        ("astra.orm", include_str!("../stdlib/orm.astra")),
    ];
    let mut modules = BTreeMap::new();
    for (name, code) in sources {
        modules.insert(name.to_owned(), parse(code).map_err(|e| e.to_string())?);
    }
    let program = compile_mode(&parse(source).map_err(|e| e.to_string())?, &modules, true)
        .map_err(|e| e.to_string())?;
    let program = decode(&encode(&program)?)?;
    let execute = |specialized| {
        let mut out = Vec::new();
        let mut vm = Vm::new(&program)
            .with_services(false, database, None)
            .with_gc_threshold(1)
            .with_specialization(specialized);
        if let Some(steps) = budget {
            vm = vm.with_step_limit(steps);
        }
        vm.run(&mut out).map_err(|e| e.to_string())?;
        String::from_utf8(out).map_err(|e| e.to_string())
    };
    let fast = execute(true);
    assert_eq!(fast, execute(false));
    fast
}

#[test]
fn composite_join_preserves_order_nulls_and_identity() {
    let source = r#"from astra.data import join
left = [{"day":"2026-12-20","id":1},{"day":"2026-12-20","id":2},{"day":None,"id":1}]
right = [{"date":"2026-12-20","key":1,"n":10},{"date":"2026-12-20","key":1,"n":20},{"date":"2026-12-19","key":2,"n":30},{"date":None,"key":1,"n":40}]
pairs = join(left, right, ["day","id"], ["date","key"], how="left")
print(len(pairs), pairs[0]["right"]["n"], pairs[1]["right"]["n"])
print(pairs[2]["right"], pairs[3]["right"])
pairs[0]["left"]["id"] = 99
pairs[1]["right"]["n"] = 77
print(left[0]["id"], right[1]["n"])
print(len(join([], right, ["day","id"], ["date","key"])))
"#;
    assert_eq!(
        run(source, false).unwrap(),
        "4 10 20\nNone None\n99 77\n0\n"
    );
}

#[test]
fn join_distinguishes_boolean_integer_and_text_keys() {
    let source = r#"import astradata
a = [{"k":True},{"k":1},{"k":"1"},{"k":None}]
b = [{"k":1,"n":10},{"k":True,"n":20},{"k":"1","n":30},{"k":None,"n":40}]
p = astradata.join(a,b,"k","k")
print(len(p),p[0]["right"]["n"],p[1]["right"]["n"],p[2]["right"]["n"])
"#;
    assert_eq!(run(source, false).unwrap(), "3 20 10 30\n");
}

#[test]
fn join_charges_field_lookups_even_for_repeated_rows_and_empty_left() {
    let field = "k".repeat(2000);
    for left in ["[]", "[row]"] {
        let source = format!(
            r#"import astradata
field="{field}"
row={{field:1}}
rows=[row for i in range(2000)]
try:
    astradata.join({left},rows,field,field)
except ValueError:
    print("budget must remain fatal")
"#
        );
        let error = run_with_budget(&source, false, Some(200000)).unwrap_err();
        assert!(error.contains("VM step limit"), "{error}");
    }
}

#[test]
fn join_input_and_key_byte_limits_apply_before_materialization() {
    let text = "x".repeat(131072);
    let source = format!(
        r#"import astradata
row={{"k":1}}
rows=[row for i in range(100000)]
append(rows,row)
try:
    astradata.join([],rows,"k","k")
except ValueError:
    print("rows limited")
row={{"k":"{text}"}}
rows=[row for i in range(65)]
try:
    astradata.join([],rows,"k","k")
except ValueError:
    print("bytes limited")
print(len(astradata.join([{{"k":1}}],[{{"k":1}}],"k","k")))
"#
    );
    assert_eq!(
        run(&source, false).unwrap(),
        "rows limited\nbytes limited\n1\n"
    );
}

#[test]
fn join_validation_errors_are_recoverable() {
    for call in [
        "join([{}],[],\"k\",\"k\")",
        "join([],[{}],\"k\",\"k\")",
        "join([1],[],\"k\",\"k\")",
        "join([],[],[],[])",
        "join([],[],[\"a\"],[\"a\",\"b\"])",
        "join([{\"k\":1.0}],[{\"k\":1}],\"k\",\"k\")",
        "join([{\"k\":1}],[{\"k\":1},{\"k\":1}],\"k\",\"k\",limit=1)",
        "join([],[],\"k\",\"k\",limit=True)",
        "join([],[],\"k\",\"k\",how=\"outer\")",
    ] {
        let source = format!(
            "from astra.data import join\ntry:\n    {call}\nexcept ValueError:\n    print('rejected')\n"
        );
        assert_eq!(run(&source, false).unwrap(), "rejected\n", "{call}");
    }
}

#[test]
fn join_matches_sql_with_duplicate_and_null_keys() {
    let source = r#"import astradb as db
from astra.data import join
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE l (seq INTEGER, k INTEGER)")
db.execute(c,"CREATE TABLE r (seq INTEGER, k INTEGER)")
left = []
right = []
db.begin(c)
for i in range(35):
    key = i % 7
    if i % 9 == 0:
        key = None
    append(left,{"seq":i,"k":key})
    db.execute(c,"INSERT INTO l VALUES (?,?)",[i,key])
for i in range(28):
    key = i % 6
    if i % 8 == 0:
        key = None
    append(right,{"seq":i,"k":key})
    db.execute(c,"INSERT INTO r VALUES (?,?)",[i,key])
db.commit(c)
for mode in ["inner","left"]:
    actual = []
    for pair in join(left,right,"k","k",mode):
        right_seq = None
        if pair["right"] != None:
            right_seq = pair["right"]["seq"]
        append(actual,[pair["left"]["seq"],right_seq])
    sql = "SELECT l.seq,r.seq FROM l " + mode + " JOIN r ON l.k=r.k ORDER BY l.seq,r.seq"
    if actual != db.query(c,sql):
        raise ValueError("join differs from SQLite")
print("SQL matches")
db.close(c)
"#;
    assert_eq!(run(source, true).unwrap(), "SQL matches\n");
}

#[test]
fn dao_one_checks_cardinality_before_full_result_limit() {
    let source = r#"import astradb as db
from astra.dao import SQLiteDAO
c = db.connect(":memory:")
d = SQLiteDAO(c)
print(d.one("SELECT NULL",[]), d.one("SELECT 1 WHERE 0",[]))
try:
    d.one("WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t WHERE x<10001) SELECT x FROM t",[])
except ValueError:
    print("many")
print(d.in_transaction())
db.close(c)
"#;
    assert_eq!(run(source, true).unwrap(), "[None] None\nmany\nFalse\n");
}

#[test]
fn orm_batches_and_keyset_pages_share_callers_transaction() {
    let source = r#"import astradb as db
from astra.orm import Table
from astra.orm import migrate
@dataclass
class Payment:
    id: int
    carteira: str
    valor: Optional[int]
c = db.connect(":memory:")
print(migrate(c,1,["CREATE\nTABLE payments (id INTEGER PRIMARY KEY, carteira TEXT, valor INTEGER)"]))
t = Table(c,Payment,"payments","id")
db.begin(c)
print(t.insert_many([Payment(3,"ADM",1000),Payment(1,"BPG",None),Payment(5,"ADM",3000)]))
print(t.in_transaction())
a = t.page_after(None,2)
b = t.page_after(a[1].id,2)
print(a[0].id,a[1].id,b[0].id,len(t.page_after(b[0].id,2)))
try:
    t.insert_many([Payment(7,"ADM",1),Payment(3,"ADM",2)])
except DatabaseError:
    print("batch rolled back")
print(t.find(7),t.in_transaction())
db.rollback(c)
print(len(t.page_after(None)), t.insert_many([]))
db.close(c)
"#;
    assert_eq!(
        run(source, true).unwrap(),
        "True\n3\nTrue\n1 3 5 0\nbatch rolled back\nNone True\n0 0\n"
    );
}
