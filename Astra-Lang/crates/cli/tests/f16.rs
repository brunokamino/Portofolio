use astra_bytecode::{decode, encode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(src: &str) -> Result<String, String> {
    let p = decode(&encode(&compile(&parse(src).unwrap()).unwrap())?)?;
    let mut out = vec![];
    Vm::new(&p)
        .with_gc_threshold(1)
        .run(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn class_method_crosses_workers_without_heap_handles() {
    assert_eq!(
        run(r#"class Base:
    @classmethod
    def make(cls,n):
        obj = cls()
        obj.n = n
        return obj
class Sub(Base):
    pass
make = Sub.make
parallel for i in range(4):
    obj = make(i)
    print(type_name(obj),obj.n)"#)
        .unwrap(),
        "Sub 0\nSub 1\nSub 2\nSub 3\n"
    );
}
#[test]
fn projection_preserves_order_and_handles() {
    assert_eq!(
        run(r#"rows=[{"v":[i],"k":i%2} for i in range(9)]
r=from rows where k == 0 select v as item
rows=[]
for x in r:
    print(x["item"][0])"#)
        .unwrap(),
        "0\n2\n4\n6\n8\n"
    );
}
#[test]
fn sort_by_hidden_field_stable() {
    assert_eq!(
        run(r#"rows=[{"v":i,"k":i%2} for i in range(5)]
r=from rows order by k desc select v as x
print([a["x"] for a in r])"#)
        .unwrap(),
        "[1, 3, 0, 2, 4]\n"
    );
}
#[test]
fn empty_projection_and_global_aggregate() {
    assert_eq!(
        run(r#"rows=[]
a=from rows select v
b=from rows select count() as n, sum(v) as s, avg(v) as m
print(len(a),b[0]["n"],b[0]["s"],b[0]["m"])"#)
        .unwrap(),
        "0 0 0 None\n"
    );
}
#[test]
fn grouped_first_seen_order() {
    assert_eq!(
        run(r#"rows=[{"k":i%3,"v":i} for i in range(7)]
r=from rows group by k select k, sum(v) as s
for a in r:
    print(a["k"],a["s"])"#)
        .unwrap(),
        "0 9\n1 5\n2 7\n"
    );
}
#[test]
fn missing_field_still_fails() {
    assert!(run("rows=[{}]\nr=from rows select v")
        .unwrap_err()
        .contains("missing query field"));
}
