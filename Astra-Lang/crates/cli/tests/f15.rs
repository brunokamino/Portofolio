use astra_bytecode::{decode, encode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn check(source: &str, expected: &str) {
    let p = decode(&encode(&compile(&parse(source).unwrap()).unwrap()).unwrap()).unwrap();
    let mut baseline = None;
    for fast in [false, true] {
        let mut out = vec![];
        let stats = Vm::new(&p)
            .with_gc_threshold(1)
            .with_specialization(fast)
            .run_with_stats(&mut out)
            .unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), expected);
        assert_eq!(
            *baseline.get_or_insert(stats.instructions),
            stats.instructions
        );
    }
}
#[test]
fn inherited_factory_and_detached_method() {
    check(
        r#"class Account:
    def __init__(self, amount):
        self.amount = amount
    @classmethod
    def create(cls, amount=10):
        return cls(amount)
class Child(Account):
    pass
f = Child.create
a = f(amount=7)
b = a.create()
print(type_name(a), type_name(b), a.amount, b.amount, issubclass(classof(a), Account))"#,
        "Child Child 7 10 True\n",
    );
}
#[test]
fn lexical_super_dynamic_class() {
    check(
        r#"class Base:
    @classmethod
    def make(cls, v):
        x = cls()
        x.v = v
        return x
class Child(Base):
    @classmethod
    def make(cls, v):
        return super().make(v=v+1)
    def copy(self):
        return super().make(self.v)
class Leaf(Child):
    pass
a = Leaf.make(9)
b = a.copy()
print(type_name(a),type_name(b),b.v)"#,
        "Leaf Leaf 10\n",
    );
}
#[test]
fn invalid_class_methods() {
    for code in [
        "class Bad:\n    @classmethod\n    def __init__(cls):\n        pass",
        "class Bad:\n    @classmethod\n    def missing():\n        pass",
    ] {
        assert!(compile(&parse(code).unwrap()).is_err());
    }
}
#[test]
fn fields_survive_promotion_and_collection() {
    check(
        r#"class Box:
    pass
a = Box()
a.one = [1]
a.two = [2]
a.three = [3]
a.four = [4]
a.five = [5]
a.six = [6]
a.one = [10]
for i in range(80):
    t = Box()
    t.one = [i]
print(a.one[0],a.two[0],a.three[0],a.four[0],a.five[0],a.six[0],t.one[0])"#,
        "10 2 3 4 5 6 79\n",
    );
}
#[test]
fn polymorphism_and_shadowing() {
    check(
        r#"class A:
    def f(self):
        return 1
class B(A):
    def f(self):
        return 2
a = A()
b = B()
s = 0
for i in range(100):
    if i == 50:
        a.f = lambda: 3
    s += a.f() + b.f()
print(s)"#,
        "400\n",
    );
}

#[test]
fn inherited_method_cache_and_instance_shadow() {
    check(
        r#"class A:
    @classmethod
    def create(cls):
        return cls()
class B(A):
    pass
b = B()
make = b.create
for i in range(100):
    if i == 90:
        b.create = lambda: A()
    a = b.create()
print(type_name(a), type_name(make()), type_name(B.create()))"#,
        "A B B\n",
    );
}

#[test]
fn method_kind_overrides() {
    check(
        r#"class Base:
    @classmethod
    def get(cls):
        return 1
class Middle(Base):
    @staticmethod
    def get():
        return 2
class Child(Middle):
    def get(self):
        return super().get() + 1
print(Base.get(), Middle().get(), Child().get())"#,
        "1 2 3\n",
    );
}

#[test]
fn session_keeps_field_identity() {
    let start = "class Item:\n    pass\na = Item()\na.v = [7]\n";
    let mut s = astra_vm::Session::default();
    let mut out = Vec::new();
    for src in [start.to_owned(), format!("{start}print(a.v[0])")] {
        s.submit(compile(&parse(&src).unwrap()).unwrap(), &mut out)
            .unwrap();
    }
    assert_eq!(out, b"7\n");
}

#[test]
fn malformed_method_metadata() {
    let p = compile(&parse("class A:\n    def f(self):\n        return 1").unwrap()).unwrap();
    for (statics, class_methods) in [(vec![1], vec![]), (vec![0], vec![0]), (vec![], vec![0, 0])] {
        let mut bad = p.clone();
        bad.classes[0].statics = statics;
        bad.classes[0].class_methods = class_methods;
        assert!(encode(&bad).is_err());
    }
    let mut bad = p;
    bad.classes[0].methods.push(("f".into(), 0));
    assert!(encode(&bad).is_err());
}

#[test]
fn legacy_class_image() {
    let p =
        compile(&parse("class A:\n    def f(self):\n        return 1\nprint(A().f())").unwrap())
            .unwrap();
    let mut json = serde_json::to_value(&p).unwrap();
    json["classes"][0]
        .as_object_mut()
        .unwrap()
        .remove("class_methods");
    let payload = serde_json::to_vec(&json).unwrap();
    let mut bytes = b"ASTC\x03\0\0\0".to_vec();
    bytes.extend((payload.len() as u32).to_le_bytes());
    bytes.extend(payload);
    assert_eq!(
        encode(&decode(&bytes).unwrap()).unwrap(),
        encode(&p).unwrap()
    );
}

#[test]
fn list_store_and_arithmetic_fallback() {
    check(
        "a=[1,2]\nfor i in range(100):\n    k=i%2-1\n    a[k]=i*3+1\nprint(a[0],a[1])",
        "298 295\n",
    );
    for tail in [
        "a[k]=5",
        "x=i+2+9223372036854775807",
        "x=i%0",
        "x=classof(1)",
    ] {
        let src = format!("a=[1]\nk=5\nfor i in range(100):\n    pass\n{tail}");
        let p = compile(&parse(&src).unwrap()).unwrap();
        let run = |fast| {
            Vm::new(&p)
                .with_specialization(fast)
                .run(&mut Vec::new())
                .unwrap_err()
        };
        assert_eq!(run(true), run(false));
    }
}
