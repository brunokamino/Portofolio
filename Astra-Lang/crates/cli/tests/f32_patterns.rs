use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
use std::collections::BTreeMap;

fn run(src: &str, db: bool) -> Result<String, String> {
    let base = "class Base:\n    def value(self):\n        return 40";
    let child = r#"from zbase import Base as Parent
class Child(Parent):
    def value(self):
        return super().value()+2"#;
    let sources = [
        ("astra.orm", include_str!("../stdlib/orm.astra")),
        ("astra.data", include_str!("../stdlib/data.astra")),
        ("astra.mvc", include_str!("../stdlib/mvc.astra")),
        ("astra.dao", include_str!("../stdlib/dao.astra")),
        ("astra.objects", include_str!("../stdlib/objects.astra")),
        ("zbase", base),
        ("achild", child),
    ];
    let mut modules = BTreeMap::new();
    for (name, body) in sources {
        modules.insert(name.to_owned(), parse(body).map_err(|e| e.to_string())?);
    }
    let ast = parse(src).map_err(|e| e.to_string())?;
    let p = compile_mode(&ast, &modules, true).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let execute = |fast| {
        let mut out = Vec::new();
        Vm::new(&p)
            .with_services(false, db, None)
            .with_gc_threshold(1)
            .with_specialization(fast)
            .run(&mut out)
            .map_err(|e| e.to_string())?;
        String::from_utf8(out).map_err(|e| e.to_string())
    };
    let result = execute(true);
    assert_eq!(result, execute(false));
    result
}

#[test]
fn imported_parent_alias_and_super() {
    let src = "from achild import Child as C\nclass D(C):\n    pass\nprint(D().value())";
    assert_eq!(run(src, false).unwrap(), "42\n");
}

#[test]
fn missing_imported_contract_method() {
    let src = "from astra.mvc import View as V\nclass Broken implements V:\n    pass";
    assert!(run(src, false).unwrap_err().contains("must implement"));
}

#[test]
fn mvc_without_db() {
    let src = r#"from astra.mvc import View
from astra.mvc import Model
from astra.mvc import Controller
class Double implements Model:
    def load(self, request):
        return request * 2
class Add implements View:
    def render(self, data):
        return data + 1
print(Controller(Double(), Add()).handle(20))
try:
    Controller(Double(), Double())
except ValueError:
    print("invalid")"#;
    assert_eq!(run(src, false).unwrap(), "41\ninvalid\n");
}

#[test]
fn dao_parameters_cardinality_and_rollback() {
    let src = r#"import sqlite3 as db
from astra.dao import SQLiteDAO
c = db.connect(":memory:")
d = SQLiteDAO(c)
d.execute("CREATE TABLE t (name TEXT, n INTEGER)", [])
print(d.one("SELECT n FROM t", []))
db.begin(c)
name = "O'Brien"
d.execute("INSERT INTO t VALUES (?, ?)", [name, None])
print(d.one("SELECT name FROM t WHERE name = ?", [name])[0])
print(d.one("SELECT n FROM t", [])[0])
try:
    d.one("SELECT 1 UNION ALL SELECT 2", [])
except ValueError:
    print("many")
try:
    d.records("SELECT 1, 2", [], ["a", "a"])
except ValueError:
    print("duplicate")
try:
    d.records("SELECT 1, 2", [], ["a"])
except ValueError:
    print("width")
db.rollback(c)
print(len(d.rows("SELECT n FROM t", [])))
db.close(c)"#;
    let expected = "None\nO'Brien\nNone\nmany\nduplicate\nwidth\n0\n";
    assert_eq!(run(src, true).unwrap(), expected);
    assert!(run(src, false).unwrap_err().contains("--allow-db"));
}

#[test]
fn payments_controller_with_gc() {
    let src = include_str!("../../../examples/pagamentos32.astra");
    let expected = "ADM 20000 2\nBPG 8000 1\n2\nADM 5000\n";
    assert_eq!(run(src, true).unwrap(), expected);
}

#[test]
fn rebound_alias_is_not_a_base() {
    let src = "from zbase import Base\nBase=1\nclass D(Base):\n    pass";
    assert!(run(src, false).unwrap_err().contains("base class"));
}

#[test]
fn same_report_in_sql_and_in_memory() {
    let src = include_str!("../../../examples/pagamentos32.astra");
    let sql = r#"sql = "SELECT carteira, SUM(valor), COUNT(*) FROM pagos WHERE valor >= ? AND valor > 0 GROUP BY carteira ORDER BY SUM(valor) DESC"
resumo = dao.records(sql, [100], ["carteira", "total", "quantidade"])
print(Relatorio().render(resumo))"#;
    let reference = src.replace("print(controle.handle(100))", sql);
    assert_ne!(reference, src);
    assert_eq!(run(&reference, true).unwrap(), run(src, true).unwrap());
}

#[test]
fn records_json_and_query() {
    let src = r#"import astra.objects as objects
from astra.objects import Record
class Item implements Record:
    def __init__(self, data):
        self.dados = data
        self.__hidden = 10
    def to_record(self):
        return self.dados
a = Item({"valor": 50, "grupo": "ADM"})
b = objects.clone_record(a)
b.dados["valor"] = 30
rows = objects.records([a, b])
resumo =
    from rows
    group by grupo
    select grupo, sum(valor) as total
print(len(objects.as_dict(b)), resumo[0]["total"])
try:
    objects.loads("[]", Item)
except ValueError:
    print("invalid")"#;
    assert_eq!(run(src, false).unwrap(), "2 80\ninvalid\n");
}

#[test]
fn data_fields_and_reflection() {
    let src = r#"from astra.objects import Record
@dataclass
class Pago implements Record:
    nome: str
    valor: int = 20
p = Pago("ADM")
print(p.nome, p.to_record()["valor"], inspect_class(p)["fields"][1])
print(Pago("CL", 7).valor)"#;
    assert_eq!(run(src, false).unwrap(), "ADM 20 valor\n7\n");
}

#[test]
fn abstract_and_final() {
    let src = r#"@abstract
class Base:
    @abstractmethod
    def valor(self):
        pass
class Meio(Base):
    pass
@final
class Filha(Meio):
    def valor(self):
        return 1
"#;
    let ok = format!("{src}print(Filha().valor())");
    assert_eq!(run(&ok, false).unwrap(), "1\n");
    for name in ["Base", "Meio"] {
        let error = run(&format!("{src}{name}()"), false).unwrap_err();
        assert!(error.contains("abstract"));
    }
    let bad = format!("{src}class X(Filha):\n    pass");
    assert!(run(&bad, false).unwrap_err().contains("final"));
}

#[test]
fn final_method_guards() {
    let src = "class A:\n    @final\n    def f(self):\n        return 1\n";
    for tail in [
        "class B(A):\n    def f(self):\n        pass",
        "a=A()\na.f=3",
    ] {
        let error = run(&format!("{src}{tail}"), false).unwrap_err();
        assert!(error.contains("final"));
    }
}

#[test]
fn diamond_and_secondary_base() {
    let src = r#"class A:
    def f(self):
        return 1
class B(A):
    pass
class C(A):
    def f(self):
        return 2
class D(B, C):
    pass
print(D().f(), isinstance(D(), C), issubclass(D, A))
"#;
    assert_eq!(run(src, false).unwrap(), "2 True True\n");
    let bad = format!("{src}class X(C, B):\n    pass\nclass Y(D, X):\n    pass");
    assert!(run(&bad, false).unwrap_err().contains("inconsistent"));
}

#[test]
fn generic_binding_is_per_instance() {
    let src = r#"class Box[T]:
    def __init__(self, x: T):
        self.x = x
    def put(self, x: T):
        self.x = x
    def get(self) -> T:
        return self.x
a = Box(1)
b = Box("ADM")
a.put(2)
print(a.get(), b.get())
"#;
    assert_eq!(run(src, false).unwrap(), "2 ADM\n");
    let error = run(&format!("{src}a.put('x')"), false).unwrap_err();
    assert!(error.contains("mismatch"));
}

#[test]
fn binary_object_operators() {
    let src = r#"class V:
    def __init__(self, x):
        self.x = x
    def __add__(self, other):
        return V(self.x + other.x)
    def __mul__(self, n):
        return V(self.x * n)
    def __lt__(self, other):
        return self.x < other.x
    def __eq__(self, other):
        return self.x == other.x
a = V(3)
b = V(4)
print(((a+b)*2).x, a < b, a == V(3))"#;
    assert_eq!(run(src, false).unwrap(), "14 True True\n");
}

#[test]
fn protected_access_and_inheritance() {
    let src = r#"class Parent:
    protected amount
    def __init__(self):
        self.amount = 12
    @protected
    def tax(self):
        return self.amount + 1
class Child(Parent):
    def total(self):
        return self.tax() + self.amount
c = Child()
print(c.total())
"#;
    assert_eq!(run(src, false).unwrap(), "25\n");
    for field in ["amount", "tax"] {
        assert!(run(&format!("{src}print(c.{field})"), false).is_err());
    }
}

#[test]
fn dispatch_by_signature() {
    let src = r#"class Converter:
    @overload
    def convert(self, x: int):
        return x + 10
    @overload
    def convert(self, x: str):
        return x + "!"
c = Converter()
print(c.convert(2), c.convert("abc"))
try:
    c.convert(True)
except TypeError:
    print("invalid")"#;
    assert_eq!(run(src, false).unwrap(), "12 abc!\ninvalid\n");
}

#[test]
fn orm_crud_and_bound_filters() {
    let src = r#"from astra.orm import Table
import sqlite3 as db
@dataclass
class Conta:
    id: int
    nome: str
c = db.connect(":memory:")
db.execute(c, "CREATE TABLE contas (id INTEGER PRIMARY KEY, nome TEXT)")
t = Table(c, Conta, "contas", "id")
print(t.insert(Conta(7, "O'Brien")))
print(t.find(7).nome, len(t.where("nome", "=", "O'Brien")))
print(t.update(Conta(7, "ADM")), t.find(7).nome)
try:
    t.where("erro", "=", 1)
except ValueError:
    print("field")
print(t.delete(7), t.find(7))
db.close(c)"#;
    let expected = "1\nO'Brien 1\n1 ADM\nfield\n1 None\n";
    assert_eq!(run(src, true).unwrap(), expected);
}

#[test]
fn join_cardinality_null_and_limit() {
    let src = r#"from astra.data import join
a = [{"id":1}, {"id":None}, {"id":2}]
b = [{"k":1}, {"k":1}, {"k":None}]
print(len(join(a, b, "id", "k")))
r = join(a, b, "id", "k", "left")
print(len(r), r[2]["right"])
try:
    join(a, b, "id", "k", "inner", 1)
except ValueError:
    print("limit")"#;
    assert_eq!(run(src, false).unwrap(), "2\n4 None\nlimit\n");
}

#[test]
fn abstract_signature_and_invalid_order() {
    let src = r#"class A:
    @abstractmethod
    def cost(self, n: int):
        pass
class B(A):
    def cost(self):
        return 0"#;
    assert!(run(src, false).unwrap_err().contains("compatible"));
    let ast = parse("class A:\n    pass\nclass B(A):\n    pass").unwrap();
    let mut p = compile_mode(&ast, &BTreeMap::new(), true).unwrap();
    p.classes[1].rules.order = vec![1];
    assert!(encode(&p).is_err());
}

#[test]
fn cooperative_super_diamond() {
    let src = r#"class Root:
    def cost(self):
        return 1
class B(Root):
    def cost(self):
        return 2 + super().cost()
class C(Root):
    def cost(self):
        return 4 + super().cost()
class D(B, C):
    def cost(self):
        return 8 + super().cost()
print(D().cost(), B().cost(), C().cost())"#;
    assert_eq!(run(src, false).unwrap(), "15 3 5\n");
}

#[test]
fn pair_and_arity() {
    let src = r#"class Pair[K, V]:
    def __init__(self, k: K, v: V):
        self.k = k
        self.v = v
    def set_value(self, v: V):
        self.v = v
    @overload
    def sum_of(self, a: int):
        return a
    @overload
    def sum_of(self, a: int, b: int):
        return a+b
p = Pair("id", 12)
p.set_value(20)
print(p.k, p.v, p.sum_of(2), p.sum_of(2,3))
"#;
    assert_eq!(run(src, false).unwrap(), "id 20 2 5\n");
    let bad = format!("{src}p.set_value('oops')");
    assert!(run(&bad, false).unwrap_err().contains("mismatch"));
}

#[test]
fn migrations_relations_and_filters() {
    let src = r#"from astra.orm import migrate
from astra.orm import Column
from astra.orm import Table
import sqlite3 as db
@dataclass
class Parent:
    id: int
@dataclass
class Child:
    id: int
    owner: int
c = db.connect(":memory:")
ddl = ["CREATE TABLE parents (id INTEGER PRIMARY KEY)", "CREATE TABLE children (id INTEGER PRIMARY KEY, owner INTEGER)"]
print(migrate(c, 1, ddl), migrate(c, 1, ddl))
try:
    migrate(c, 2, ["CREATE TABLE temp_test (n INTEGER)", "CREATE TABLE temp_test (n INTEGER)"])
except DatabaseError:
    print("rolled back")
print(migrate(c, 2, ["CREATE TABLE temp_test (n INTEGER)"]))
parents = Table(c, Parent, "parents", "id")
children = Table(c, Child, "children", "id")
p = Parent(10)
parents.insert(p)
children.insert(Child(1, 10))
children.insert(Child(2, 10))
print(len(parents.has_many(p, children, "owner")))
print(children.belongs_to(Child(1, 10), "owner", parents).id)
print(len(children.select([Column("owner") == 10, Column("id") > 1])))
db.close(c)"#;
    let expected = "True False\nrolled back\nTrue\n2\n10\n1\n";
    assert_eq!(run(src, true).unwrap(), expected);
}

#[test]
fn class_hook_and_dynamic_binding() {
    let src = r#"class Registry:
    @staticmethod
    def prepare(cls):
        print(inspect_class(cls)["name"])
class Invoice(metaclass=Registry):
    def total(self, amount):
        return amount + 5
method = inspect_class(Invoice())["bindings"]["total"]
print(method(10))"#;
    assert_eq!(run(src, false).unwrap(), "Invoice\n15\n");
}

#[test]
fn compact_bytes_roundtrip() {
    let src = r#"b = bytes([0, 127, 255])
print(len(b), b[2], b[::-1] == bytes([255, 127, 0]))
total = 0
for v in b:
    total = total + v
print(total, bytes(b) == b)"#;
    assert_eq!(run(src, false).unwrap(), "3 255 True\n382 True\n");
}
