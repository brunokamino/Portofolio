use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_vm::Vm;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

fn execute(
    src: &str,
    fast: bool,
    io: bool,
    db: bool,
    budget: Option<u64>,
) -> Result<String, String> {
    let ast = astra_syntax::parse(src).map_err(|e| e.to_string())?;
    let program = compile_mode(&ast, &Default::default(), true).map_err(|e| e.to_string())?;
    let program = decode(&encode(&program)?)?;
    let mut vm = Vm::new(&program)
        .with_services(false, db, None)
        .with_host(io, false, vec![])
        .with_gc_threshold(1)
        .with_specialization(fast);
    if let Some(steps) = budget {
        vm = vm.with_step_limit(steps);
    }
    let mut output = Vec::new();
    vm.run(&mut output).map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

fn run(src: &str) -> Result<String, String> {
    let fast = execute(src, true, false, true, None);
    assert_eq!(fast, execute(src, false, false, true, None));
    fast
}

struct DiskDb(PathBuf);
impl DiskDb {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "astra-f35-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn opening(&self) -> String {
        format!(
            "import sqlite3 as db\nc=db.connect({})\n",
            serde_json::to_string(&self.0.join("db.sqlite").to_string_lossy()).unwrap()
        )
    }
}
impl Drop for DiskDb {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn batch_types_counts_and_alias_share_the_connection() {
    let source = r#"import astradb as db
import sqlite3 as legacy
import decimal
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, amount TEXT, payload BLOB, enabled INTEGER, n REAL)")
print(db.in_transaction(c))
print(db.executemany(c,"INSERT INTO t VALUES (?,?,?,?,?,?)",[]))
rows=[[1,"ação",decimal.Decimal("19.90"),bytes([0,255]),True,1.25], [2,"O'Brien",None,bytes([]),False,None]]
print(db.executemany(c,"INSERT INTO t VALUES (?,?,?,?,?,?)",rows))
r=legacy.query(c,"SELECT name,amount,payload,enabled,n FROM t ORDER BY id")
print(r[0][0],r[0][1],len(r[0][2]),r[0][2][1],r[0][3],r[0][4])
print(r[1][0],r[1][1],len(r[1][2]),r[1][3],r[1][4])
print(db.in_transaction(c))
print(db.executemany(c,"UPDATE t SET enabled=? WHERE id=?", [[False,1],[True,2],[True,999]]))
print(db.executemany(c,"DELETE FROM t", [[],[]]))
legacy.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "False\n0\n2\nação 19.90 2 255 1 1.25\nO'Brien None 0 0 None\nFalse\n2\n2\n"
    );
}

#[test]
fn batch_constraint_failures_roll_back_every_row() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
for rows in [[[1],[1]], [[1],[2],[2]], [[1],[2],[3],[1]]]:
    try:
        db.executemany(c,"INSERT INTO t VALUES (?)",rows)
    except DatabaseError:
        print("constraint")
    print(db.query(c,"SELECT COUNT(*) FROM t")[0][0],db.in_transaction(c))
print(db.executemany(c,"INSERT INTO t VALUES (?)",[[1],[2]]))
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "constraint\n0 False\nconstraint\n0 False\nconstraint\n0 False\n2\n"
    );
}

#[test]
fn savepoint_preserves_callers_transaction_on_ordinary_errors() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
db.begin(c)
db.execute(c,"INSERT INTO t VALUES (90)")
try:
    db.executemany(c,"INSERT INTO t VALUES (?)",[[1],[2],[1]])
except DatabaseError:
    print("batch failed")
print(db.query(c,"SELECT id FROM t"),db.in_transaction(c))
print(db.executemany(c,"INSERT INTO t VALUES (?)",[[1],[2]]))
print(db.in_transaction(c))
db.rollback(c)
print(db.query(c,"SELECT COUNT(*) FROM t")[0][0],db.in_transaction(c))
db.begin(c)
db.execute(c,"INSERT INTO t VALUES (91)")
db.execute(c,"SAVEPOINT application")
db.executemany(c,"INSERT INTO t VALUES (?)",[[3],[4]])
db.execute(c,"ROLLBACK TO application")
db.execute(c,"RELEASE application")
db.commit(c)
print(db.query(c,"SELECT id FROM t"))
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "batch failed\n[[90]] True\n2\nTrue\n0 False\n[[91]]\n"
    );
}

#[test]
fn engine_rollback_is_reported_and_does_not_leave_broken_cleanup() {
    let prefix = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
db.begin(c)
db.execute(c,"INSERT INTO t VALUES (90)")
"#;
    let error = run(&format!(
        "{prefix}db.executemany(c,\"INSERT OR ROLLBACK INTO t VALUES (?)\",[[1],[1]])"
    ))
    .unwrap_err();
    assert!(
        error.contains("SQLite rolled back the enclosing transaction"),
        "{error}"
    );
    let source = format!(
        r#"{prefix}try:
    db.executemany(c,"INSERT OR ROLLBACK INTO t VALUES (?)",[[1],[1]])
except DatabaseError:
    print("engine rollback")
print(db.query(c,"SELECT COUNT(*) FROM t")[0][0],db.in_transaction(c))
db.begin(c)
db.executemany(c,"INSERT INTO t VALUES (?)",[[2]])
db.commit(c)
print(db.query(c,"SELECT id FROM t"))
db.close(c)"#
    );
    assert_eq!(run(&source).unwrap(), "engine rollback\n0 False\n[[2]]\n");
}

#[test]
fn batch_accepts_ctes_and_rolls_back_trigger_side_effects() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
db.execute(c,"CREATE TABLE audit (id INTEGER)")
db.execute(c,"CREATE TRIGGER logged AFTER INSERT ON t BEGIN INSERT INTO audit VALUES (new.id); END")
sql="-- parameterized CTE\nWITH item(x) AS (SELECT ?) INSERT INTO t SELECT x FROM item"
print(db.executemany(c,sql,[[1],[2]]))
try:
    db.executemany(c,sql,[[3],[4],[1]])
except DatabaseError:
    print("trigger rollback")
print(db.query(c,"SELECT id FROM t ORDER BY id"))
print(db.query(c,"SELECT id FROM audit ORDER BY id"))
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "2\ntrigger rollback\n[[1], [2]]\n[[1], [2]]\n"
    );
}

#[test]
fn deferred_failure_at_release_rolls_back_and_cleans_up() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE parent (id INTEGER PRIMARY KEY)")
db.execute(c,"CREATE TABLE child (id INTEGER REFERENCES parent(id) DEFERRABLE INITIALLY DEFERRED)")
try:
    db.executemany(c,"INSERT INTO child VALUES (?)",[[1],[2]])
except DatabaseError:
    print("release failed")
print(db.query(c,"SELECT COUNT(*) FROM child")[0][0],db.in_transaction(c))
db.executemany(c,"INSERT INTO parent VALUES (?)",[[1],[2]])
print(db.executemany(c,"INSERT INTO child VALUES (?)",[[1],[2]]))
print(db.query(c,"SELECT COUNT(*) FROM child")[0][0])
db.close(c)"#;
    assert_eq!(run(source).unwrap(), "release failed\n0 False\n2\n2\n");
}

#[test]
fn batch_rejects_control_ddl_returning_and_multiple_statements() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
db.begin(c)
db.execute(c,"INSERT INTO t VALUES (90)")
for sql in ["-- comment\nCOMMIT", "BEGIN", "END", "ROLLBACK", "SAVEPOINT x", "RELEASE x", "CREATE TABLE other(x)", "SELECT 1", "INSERT INTO t VALUES (1) RETURNING id", "INSERT INTO t VALUES (1); DELETE FROM t", "PRAGMA user_version"]:
    try:
        db.executemany(c,sql,[[]])
    except DatabaseError:
        print("blocked")
    if not db.in_transaction(c) or db.query(c,"SELECT id FROM t") != [[90]]:
        raise ValueError("batch changed caller transaction")
db.commit(c)
db.execute(c,"CREATE TABLE after_error(x)")
print(db.query(c,"SELECT id FROM t"),db.in_transaction(c))
try:
    db.query(c,"PRAGMA user_version")
except DatabaseError:
    print("permissions restored")
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        format!(
            "{}[[90]] False\npermissions restored\n",
            "blocked\n".repeat(11)
        )
    );
}

#[test]
fn every_parameter_set_is_validated_before_writing() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (id INTEGER PRIMARY KEY)")
for rows in [[[1],[]], [[1],[2,3]], [[1],None], [[1],[{}]]]:
    try:
        db.executemany(c,"INSERT INTO t VALUES (?)",rows)
    except DatabaseError:
        print("parameters")
    print(db.query(c,"SELECT COUNT(*) FROM t")[0][0],db.in_transaction(c))
db.close(c)"#;
    assert_eq!(run(source).unwrap(), "parameters\n0 False\n".repeat(4));
}

#[test]
fn batch_limits_are_aggregate_and_leave_no_writes() {
    let columns = (0..11)
        .map(|i| format!("x{i} INTEGER"))
        .collect::<Vec<_>>()
        .join(",");
    let marks = ["?"; 11].join(",");
    let text = "x".repeat(131072);
    let source = format!(
        r#"import sqlite3 as db
c=db.connect(":memory:")
db.execute(c,"CREATE TABLE t (x TEXT)")
db.execute(c,"CREATE TABLE wide ({columns})")
try:
    db.executemany(c,"INSERT INTO t VALUES (?)", [[i] for i in range(10001)])
except DatabaseError:
    print("sets")
row=[0,0,0,0,0,0,0,0,0,0,0]
try:
    db.executemany(c,"INSERT INTO wide VALUES ({marks})", [row for i in range(10000)])
except DatabaseError:
    print("cells")
text="{text}"
try:
    db.executemany(c,"INSERT INTO t VALUES (?)", [[text] for i in range(65)])
except DatabaseError:
    print("bytes")
print(db.query(c,"SELECT COUNT(*) FROM t")[0][0],db.query(c,"SELECT COUNT(*) FROM wide")[0][0],db.in_transaction(c))
db.close(c)"#
    );
    assert_eq!(run(&source).unwrap(), "sets\ncells\nbytes\n0 0 False\n");
}

#[test]
fn limited_query_stops_after_the_requested_prefix() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
sql="WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t WHERE x<10000000) SELECT x FROM t"
print(db.query_limited(c,sql,[],2))
print(db.query_limited(c,"SELECT ? WHERE 0",[None],2))
print(db.query_limited(c,"SELECT ?, ?, ?",["ação",None,1.25],1))
print(len(db.query_limited(c,sql,[],10000)))
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "[[1], [2]]\n[]\n[[\"ação\", None, 1.25]]\n10000\n"
    );
    // A full materialization would consume this budget before reaching EOF.
    let small = r#"import sqlite3 as db
c=db.connect(":memory:")
print(db.query_limited(c,"WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t WHERE x<10000000) SELECT x FROM t",[],2))
db.close(c)"#;
    for fast in [true, false] {
        assert_eq!(
            execute(small, fast, false, true, Some(1000)).unwrap(),
            "[[1], [2]]\n"
        );
    }
}

#[test]
fn limited_query_preserves_validation_and_result_limits() {
    let source = r#"import sqlite3 as db
c=db.connect(":memory:")
for limit in [0,10001,-1,True]:
    try:
        db.query_limited(c,"SELECT 1",[],limit)
    except DatabaseError:
        print("limit")
for sql in ["SELECT 1; SELECT 2", "CREATE TABLE t(x)", "SELECT ?", "SELECT zeroblob(100001)"]:
    try:
        db.query_limited(c,sql,[],2)
    except DatabaseError:
        print("query")
try:
    db.query_limited(c,"WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t WHERE x<10000) SELECT x,x,x,x,x,x,x,x,x,x,x FROM t",[],10000)
except DatabaseError:
    print("cells")
print(db.query(c,"SELECT 42"))
db.close(c)"#;
    assert_eq!(
        run(source).unwrap(),
        "limit\n".repeat(4) + &"query\n".repeat(4) + "cells\n[[42]]\n"
    );
}

#[test]
fn database_permissions_and_closed_handles_are_preserved() {
    let source = r#"import astradb as db
c=db.connect(":memory:")
db.close(c)
try:
    db.executemany(c,"INSERT INTO t VALUES (?)",[[1]])
except DatabaseError:
    print("closed batch")
try:
    db.query_limited(c,"SELECT 1",[],2)
except DatabaseError:
    print("closed query")
try:
    db.in_transaction(c)
except DatabaseError:
    print("closed state")"#;
    assert_eq!(
        run(source).unwrap(),
        "closed batch\nclosed query\nclosed state\n"
    );
    for fast in [true, false] {
        assert!(execute(source, fast, false, false, None)
            .unwrap_err()
            .contains("--allow-db"));
        assert!(execute(
            "import astradb as db\ndb.connect('disk.sqlite')",
            fast,
            false,
            true,
            None
        )
        .unwrap_err()
        .contains("--allow-io"));
    }
}

#[test]
fn execute_budget_failure_does_not_commit_the_write() {
    for fast in [true, false] {
        let disk = DiskDb::new();
        let prefix = disk.opening();
        let setup = format!("{prefix}db.execute(c,\"CREATE TABLE t (id INTEGER PRIMARY KEY,value TEXT)\")\ndb.execute(c,\"WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<500) INSERT INTO t SELECT x,'old' FROM n\")\ndb.close(c)");
        execute(&setup, fast, true, true, None).unwrap();
        let update = format!(
            "{prefix}db.execute(c,\"UPDATE t SET value=?\",[\"{}\"])\ndb.close(c)",
            "x".repeat(4096)
        );
        let error = execute(&update, fast, true, true, Some(6000)).unwrap_err();
        assert!(error.contains("step limit"), "{error}");
        let verify = format!("{prefix}print(db.query(c,\"SELECT COUNT(*) FROM t WHERE value<>'old'\")[0][0])\ndb.close(c)");
        assert_eq!(execute(&verify, fast, true, true, None).unwrap(), "0\n");
    }
}

#[test]
fn batch_budget_failure_rolls_back_prior_items() {
    for fast in [true, false] {
        let disk = DiskDb::new();
        let prefix = disk.opening();
        let setup = format!("{prefix}db.execute(c,\"CREATE TABLE t (id INTEGER PRIMARY KEY,value INTEGER)\")\ndb.execute(c,\"WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<500) INSERT INTO t SELECT x,0 FROM n\")\ndb.close(c)");
        execute(&setup, fast, true, true, None).unwrap();
        let batch = format!(
            "{prefix}db.executemany(c,\"UPDATE t SET value=?\",[[1],[2],[3],[4]])\ndb.close(c)"
        );
        let error = execute(&batch, fast, true, true, Some(6500)).unwrap_err();
        assert!(error.contains("step limit"), "{error}");
        let verify = format!("{prefix}print(db.query(c,\"SELECT COUNT(*) FROM t WHERE value<>0\")[0][0])\ndb.close(c)");
        assert_eq!(execute(&verify, fast, true, true, None).unwrap(), "0\n");
    }
}
