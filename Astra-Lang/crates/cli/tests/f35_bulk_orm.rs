use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
use std::collections::BTreeMap;

fn run(source: &str) -> Result<String, String> {
    let mut modules = BTreeMap::new();
    for (name, code) in [
        ("astra.dao", include_str!("../stdlib/dao.astra")),
        ("astra.orm", include_str!("../stdlib/orm.astra")),
    ] {
        modules.insert(name.to_owned(), parse(code).map_err(|e| e.to_string())?);
    }
    let program = compile_mode(&parse(source).map_err(|e| e.to_string())?, &modules, true)
        .map_err(|e| e.to_string())?;
    let encoded = encode(&program)?;
    assert_eq!(&encoded[..8], b"ASTC\x09\x00\x00\x00");
    let program = decode(&encoded)?;
    let execute = |specialized| {
        let mut out = Vec::new();
        Vm::new(&program)
            .with_services(false, true, None)
            .with_gc_threshold(1)
            .with_specialization(specialized)
            .run(&mut out)
            .map_err(|e| e.to_string())?;
        String::from_utf8(out).map_err(|e| e.to_string())
    };
    let fast = execute(true);
    assert_eq!(fast, execute(false));
    fast
}

#[test]
fn bulk_update_and_delete_bind_values_and_count_only_matching_rows() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Entry:
    id: str
    name: str
    amount: Optional[int]
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE entries (id TEXT PRIMARY KEY, name TEXT NOT NULL, amount INTEGER)")
t = Table(c,Entry,"entries","id")
t.insert_many([Entry("a","old",10),Entry("b","second",20),Entry("c","kept",30)])
print(t.update_many([Entry("a","D'Ávila ✓",100),Entry("missing","absent",999),Entry("b","β",None)]))
print(t.find("a").name,t.find("b").amount,t.find("c").amount)
print(t.delete_many(["a","a","missing","' OR 1=1 --"]))
print(len(t.page_after(None)),t.find("c").name,t.in_transaction())
print(t.update_many([]),t.delete_many([]),t.upsert_many([]))
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "2\nD'Ávila ✓ None 30\n1\n2 kept False\n0 0 0\n"
    );
}

#[test]
fn bulk_upsert_keeps_unmapped_columns_and_database_defaults() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Payment:
    id: int
    label: str
    amount: Optional[int]
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE payments (id INTEGER PRIMARY KEY, label TEXT NOT NULL, amount INTEGER, extra TEXT DEFAULT 'db-default', created INTEGER DEFAULT 7)")
db.execute(c,"INSERT INTO payments VALUES (1,'old',1,'keep-original',99)")
t = Table(c,Payment,"payments","id")
print(t.upsert_many([Payment(1,"updated",None),Payment(2,"inserted",30)]))
print(t.find(1).label,t.find(1).amount)
rows = db.query(c,"SELECT extra,created FROM payments ORDER BY id")
print(rows[0][0],rows[0][1],rows[1][0],rows[1][1])
print(t.upsert_many([Payment(2,"first",40),Payment(2,"last",50)]))
print(t.find(2).label,t.find(2).amount,t.in_transaction())
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "2\nupdated None\nkeep-original 99 db-default 7\n2\nlast 50 False\n"
    );
}

#[test]
fn failed_bulk_update_restores_earlier_updates_and_preserves_outer_transaction() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Item:
    id: int
    name: str
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT UNIQUE)")
t = Table(c,Item,"items","id")
t.insert_many([Item(1,"first"),Item(2,"second"),Item(3,"locked")])
db.begin(c)
t.insert(Item(9,"outer"))
try:
    t.update_many([Item(1,"changed"),Item(2,"locked"),Item(3,"not reached")])
except DatabaseError:
    print("update rolled back")
print(t.find(1).name,t.find(2).name,t.find(3).name,t.find(9).name,t.in_transaction())
db.rollback(c)
print(t.find(9),t.update_many([Item(1,"usable")]),t.find(1).name,t.in_transaction())
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "update rolled back\nfirst second locked outer True\nNone 1 usable False\n"
    );
}

#[test]
fn failed_bulk_upsert_restores_updates_and_inserts_without_committing_outer_work() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Item:
    id: int
    name: str
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT UNIQUE)")
t = Table(c,Item,"items","id")
t.insert_many([Item(1,"first"),Item(2,"locked")])
db.begin(c)
t.insert(Item(9,"outer"))
try:
    t.upsert_many([Item(1,"changed"),Item(3,"inserted"),Item(4,"locked"),Item(5,"not reached")])
except DatabaseError:
    print("upsert rolled back")
print(t.find(1).name,t.find(3),t.find(4),t.find(5),t.find(9).name,t.in_transaction())
db.rollback(c)
print(t.find(9),t.upsert_many([Item(5,"usable")]),t.find(5).name,t.in_transaction())
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "upsert rolled back\nfirst None None None outer True\nNone 1 usable False\n"
    );
}

#[test]
fn failed_bulk_delete_restores_prior_deletions_on_foreign_key_error() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Parent:
    id: int
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE parents (id INTEGER PRIMARY KEY)")
db.execute(c,"CREATE TABLE children (owner INTEGER REFERENCES parents(id))")
t = Table(c,Parent,"parents","id")
t.insert_many([Parent(1),Parent(2),Parent(3)])
db.execute(c,"INSERT INTO children VALUES (2)")
db.begin(c)
t.insert(Parent(9))
try:
    t.delete_many([1,2,3])
except DatabaseError:
    print("delete rolled back")
print(len(t.page_after(None)),t.find(1).id,t.find(3).id,t.find(9).id,t.in_transaction())
db.rollback(c)
print(t.find(9),len(t.page_after(None)),t.in_transaction())
db.execute(c,"DELETE FROM children")
print(t.delete_many([1,999,1,3]),t.find(2).id)
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "delete rolled back\n4 1 3 9 True\nNone 3 False\n2 2\n"
    );
}

#[test]
fn invalid_containers_entities_and_sql_values_are_rejected_before_writes() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Item:
    id: int
    value: Any
@dataclass
class Wrong:
    id: int
    value: Any
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE items (id INTEGER PRIMARY KEY, value TEXT)")
t = Table(c,Item,"items","id")
t.insert(Item(1,"original"))
containers = 0
for action in [t.update_many,t.upsert_many,t.delete_many]:
    for invalid in [None,{},tuple([]),"rows",1]:
        try:
            action(invalid)
        except ValueError:
            containers += 1
entities = 0
values = 0
for action in [t.update_many,t.upsert_many]:
    try:
        action([Item(1,"changed"),Wrong(2,"invalid")])
    except ValueError:
        entities += 1
    try:
        action([Item(1,"changed"),Item(2,[])])
    except DatabaseError:
        values += 1
try:
    t.delete_many([1,[]])
except DatabaseError:
    values += 1
print(containers,entities,values)
print(t.find(1).value,t.find(2),t.in_transaction())
db.close(c)
"#;
    assert_eq!(run(source).unwrap(), "15 2 3\noriginal None False\n");
}

#[test]
fn bulk_row_limit_rejects_10001_before_writes_and_accepts_10000() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Item:
    id: int
    value: int
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE items (id INTEGER PRIMARY KEY, value INTEGER)")
t = Table(c,Item,"items","id")
t.insert(Item(1,7))
item = Item(1,99)
too_many = [item for i in range(10001)]
rejected = 0
for action in [t.update_many,t.upsert_many]:
    try:
        action(too_many)
    except ValueError:
        rejected += 1
try:
    t.delete_many([1 for i in range(10001)])
except ValueError:
    rejected += 1
print(rejected,t.find(1).value)
print(t.delete_many([999 for i in range(10000)]),t.find(1).value,t.in_transaction())
db.close(c)
"#;
    assert_eq!(run(source).unwrap(), "3 7\n0 7 False\n");
}

#[test]
fn key_only_upsert_does_nothing_on_conflict_and_requires_real_unique_target() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Key:
    id: int
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE keys (id INTEGER PRIMARY KEY, extra TEXT DEFAULT 'db-default')")
t = Table(c,Key,"keys","id")
key = Key(1)
print(t.upsert_many([key for i in range(10000)]))
db.execute(c,"UPDATE keys SET extra = 'kept' WHERE id = 1")
print(t.upsert_many([Key(1),Key(2),Key(2)]))
print(db.query(c,"SELECT extra FROM keys ORDER BY id")[0][0],db.query(c,"SELECT extra FROM keys ORDER BY id")[1][0])
try:
    t.update_many([Key(1)])
except ValueError:
    print("no fields")
db.execute(c,"CREATE TABLE not_unique (id INTEGER)")
invalid = Table(c,Key,"not_unique","id")
for objects in [[],[Key(3)]]:
    try:
        invalid.upsert_many(objects)
    except DatabaseError:
        print("unique target required")
print(db.query(c,"SELECT COUNT(*) FROM not_unique")[0][0],t.in_transaction())
db.close(c)
"#;
    assert_eq!(
        run(source).unwrap(),
        "1\n1\nkept db-default\nno fields\nunique target required\nunique target required\n0 False\n"
    );
}

#[test]
fn bulk_upsert_accepts_a_real_unique_key_that_is_not_primary() {
    let source = r#"import sqlite3 as db
from astra.orm import Table
@dataclass
class Entry:
    code: str
    amount: int
c = db.connect(":memory:")
db.execute(c,"CREATE TABLE entries (id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, amount INTEGER)")
t = Table(c,Entry,"entries","code")
print(t.upsert_many([Entry("O'Brien",10),Entry("O'Brien",20)]))
print(db.query(c,"SELECT COUNT(*) FROM entries")[0][0],t.find("O'Brien").amount)
db.close(c)
"#;
    assert_eq!(run(source).unwrap(), "2\n1 20\n");
}
