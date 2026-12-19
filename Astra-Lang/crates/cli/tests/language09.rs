use astra_bytecode::{decode, encode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(s: &str) -> Result<String, String> {
    let p = compile(&parse(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let mut out = vec![];
    Vm::new(&p)
        .with_gc_threshold(1)
        .with_step_limit(200000)
        .run(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}
#[test]
fn mapping() {
    assert_eq!(
        run(r#"d = {"a":1, "b":2}
d.update({"a":3,"c":4})
print(d.setdefault("x",0), d.setdefault("x",9))
e = d.copy()
d.clear()
for k, v in e.items():
    print(k,v)
print(len(d), e.pop("x"), e.pop("missing", -1))
del e["a"]
a,b = e.popitem()
print(a,b)"#)
        .unwrap(),
        "0 0\na 3\nb 2\nc 4\nx 0\n0 0 -1\nc 4\n"
    );
}
#[test]
fn comprehensions() {
    assert_eq!(
        run(r#"x = 77
d = {x: x*x for x in range(6) if x % 2 == 0}
e = {v: k for k,v in d.items()}
s = {x % 2 for x in range(5)}
print(x,d[4],e[4],len(s),1 in s, 2 not in d)
print("bc" in "abc", 2 in [1,2], -1 in range(5,-3,-2))"#)
        .unwrap(),
        "77 16 2 2 True False\nTrue True True\n"
    );
}
#[test]
fn functions() {
    assert_eq!(
        run(r#"a,b = 2,3
a,b = b,a
print(a,b,sum(range(5)),min(3,2),max([4,5]),sorted([3,1,2]))
for i,x in enumerate(["a","b"],5):
    print(i,x)
for x,y in zip([2,3],[4]):
    print(x*y)"#)
        .unwrap(),
        "3 2 10 2 5 [1, 2, 3]\n5 a\n6 b\n8\n"
    );
}
#[test]
fn classes() {
    assert_eq!(
        run(r#"class Conta:
    def __init__(self,x):
        self.valor = x
    def saldo(self):
        return self.valor
class Premium(Conta):
    def __init__(self,x):
        super().__init__(x+1)
    def saldo(self):
        return super().saldo() * 2
class Gold(Premium):
    pass
g = Gold(4)
print(g.saldo(), isinstance(g,Conta),issubclass(Gold,Premium),isinstance(3,Gold),type_name(g))"#)
        .unwrap(),
        "10 True True False Gold\n"
    );
}
#[test]
fn queries() {
    assert_eq!(
        run(
            r#"dados = [{"c":"B","v":3},{"c":"A","v":5},{"c":"B","v":7},{"c":"A","v":0}]
r =
    from dados
    where v > 0
    group by c
    order by total desc
    select
        c,
        sum(v) as total,
        count() as n,
        avg(v) as media
print(r[0]["c"],r[0]["total"],r[0]["n"],r[0]["media"])
s = from dados where v >= 5 order by v desc select c,v
print(s[0]["v"],len(s))"#
        )
        .unwrap(),
        "B 10 2 5.0\n7 2\n"
    );
}
#[test]
fn vectors() {
    assert_eq!(
        run("print([1,2] .* 3, [1,2] .+ [4,5], 6 ./ [2,3], [3,5] .- 1)").unwrap(),
        "[3, 6] [5, 7] [3.0, 2.0] [2, 4]\n"
    );
}
#[test]
fn attempt() {
    assert_eq!(
        run(r#"import json
def bad():
    raise ValueError("bad")
print(attempt bad() fallback 7)
print(attempt 0 fallback bad())
print(attempt json.loads("??") fallback 3)"#)
        .unwrap(),
        "7\n0\n3\n"
    );
}
#[test]
fn parallel() {
    assert_eq!(
        run("def square(x):\n    return x*x\nparallel for i in range(4):\n    print(square(i))")
            .unwrap(),
        "0\n1\n4\n9\n"
    );
}

#[test]
fn quick_and_generic_are_equivalent() {
    for src in [
include_str!("../../../benchmarks/arithmetic.astra"),
include_str!("../../../benchmarks/calls.astra"),
include_str!("../../../benchmarks/objects.astra"),
include_str!("../../../benchmarks/dictionaries.astra"),
include_str!("../../../benchmarks/collections.astra"),
"def f(n):\n    return n*3+1\nfor i in range(90):\n    a=f(i)\nprint(f(2.5))",
"for i in range(100):\n    pass\nprint(9223372036854775807 + i)",
"for i in range(150):\n    d = {\"k\":i}\n    if i%2 == 1:\n        d={\"x\":0,\"k\":i}\n    d[\"k\"]=d[\"k\"]+1\n    print(d[\"k\"])",
"for i in range(100):\n    pass\nprint([1][-2])",
]{
let p=compile(&parse(src).unwrap()).unwrap();
let execute=|on|{let mut out=vec![];let r=Vm::new(&p).with_specialization(on).with_gc_threshold(1).run_with_stats(&mut out);if let Ok(stats)=r{assert_eq!(stats.specialized>0,on,"{src}");}(out,r.map(|v|(v.instructions,v.heap)))};
assert_eq!(execute(true),execute(false),"{src}");
}
}
#[test]
fn no_bypass_of_limits_or_observers() {
    let src = "a=0\nfor x in range(10000):\n    a+=x";
    let p = compile(&parse(src).unwrap()).unwrap();
    assert!(Vm::new(&p)
        .with_step_limit(130)
        .run(&mut vec![])
        .unwrap_err()
        .message
        .contains("step limit"));
    let mut visited = 0;
    let stats = Vm::new(&p)
        .run_observed(&mut vec![], |_, _, _, _| {
            visited += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!((stats.instructions, stats.specialized), (visited, 0));
}
#[test]
fn dictionary_index_after_removal() {
    assert_eq!(
        run(r#"d = {i: i*2 for i in range(10)}
for i in range(6):
    del d[i]
print(d[9], d[6],len(d))
d.update({10:1,11:2})
print(d[11],d[8])
print(dict.fromkeys(["a","a","b"],3).values())"#)
        .unwrap(),
        "18 12 4\n2 16\n[3, 3]\n"
    );
}
#[test]
fn lexical_super_and_static_dispatch() {
    assert_eq!(
        run(r#"class Base:
    @staticmethod
    def taxa():
        return 3
    def valor(self,x=5):
        return self.taxa() + x
class Especial(Base):
    @staticmethod
    def taxa():
        return 4
    def valor(self):
        return super().valor(x=6) + super().taxa()
class Final(Especial):
    pass
a = Final()
f = a.taxa
print(a.valor(), Final.taxa(), f(), issubclass(Final,Base))
a.taxa = lambda: 10
print(a.valor(), f())"#)
        .unwrap(),
        "13 4 4 True\n19 4\n"
    );
}
#[test]
fn grouped_empty_and_aliases() {
    assert_eq!(
        run(r#"dados = [{"a":"A","b":2},{"a":"A","b":4}]
r = from dados group by a select a as nome, min(b) as menor, max(b) as maior
print(r[0]["nome"],r[0]["menor"],r[0]["maior"])
v = from dados where b > 8 select count() as qtd, avg(b) as media
print(v[0]["qtd"],v[0]["media"])
z = from dados order by b desc select a
print(len(z),dados[0]["b"])"#)
        .unwrap(),
        "A 2 4\n0 None\n2 2\n"
    );
}
#[test]
fn malformed_cases() {
    for (s, part) in [
        ("a,b=[1]", "unpack"),
        ("x= [1] .* [1,2]", "length"),
        ("x= [1] ./ 0", "zero"),
        ("x= [9223372036854775807] .+ 1", "overflow"),
        ("x = from [] select c,count()", "grouped"),
        ("x = from [] select c,c", "duplicate"),
        ("x = from [{}] select id", "missing"),
        ("parallel for k in [[1]]:\n    print(k)", "scalar"),
        (
            "class A:\n    @staticmethod\n    def __init__():\n        pass",
            "static",
        ),
        (
            "import io\nx = attempt io.read_text(\"x\") fallback 1",
            "disabled",
        ),
        ("print(attempt 1 / 0 fallback 3)", "zero"),
        ("print(sorted([1,\"x\"]))", "incomparable"),
        ("print(sum([9223372036854775807,1]))", "overflow"),
        (
            "def f():\n    parallel for i in [1]:\n        pass",
            "entry module",
        ),
        ("print({x: x for x in range(100001)})", "limit"),
    ] {
        let err = run(s).unwrap_err();
        assert!(err.contains(part), "{s} {err}");
    }
}
#[test]
fn attempt_multiline_and_compatibility() {
    assert_eq!(run("import json\nx = attempt json.loads('bad')\n    fallback 42\nprint(x)\nattempt=1\nfallback=3\nprint(attempt,fallback)").unwrap(),"42\n1 3\n");
}
#[test]
fn comprehension_shadow_and_nested_scope() {
    assert_eq!(run("def f(z):\n    k=99\n    d = {k:v*z for k,v in enumerate([3,4])}\n    print(k,d[1])\nf(5)").unwrap(),"99 20\n");
}
#[test]
fn forged_metadata_and_opcode() {
    use astra_bytecode::{verify, Op};
    let mut p = compile(&parse("class A:\n    pass\nprint(1)").unwrap()).unwrap();
    p.classes[0].parent = Some(0);
    assert!(verify(&p).is_err());
    p.classes[0].parent = None;
    for op in [
        Op::Unpack(usize::MAX),
        Op::Unpack(0),
        Op::Parallel(0),
        Op::Recover,
    ] {
        p.code[0].op = op;
        assert!(verify(&p).is_err());
    }
}
#[test]
fn sum_boundaries() {
    assert_eq!(
        run("print(sum([],5),sum(range(100000)),sum([1,2.5]))").unwrap(),
        "5 4999950000 3.5\n"
    );
    assert!(run("print(sum(range(100001)))")
        .unwrap_err()
        .contains("limit"));
}
#[test]
fn fallback_missing_file_with_permission() {
    let p=compile(&parse("import io\ntexto = attempt io.read_text('missing-astra-09-folder/no_file.txt') fallback 'vazio'\nprint(texto)").unwrap()).unwrap();
    let mut out = vec![];
    Vm::new(&p)
        .with_host(true, false, vec![])
        .run(&mut out)
        .unwrap();
    assert_eq!(out, b"vazio\n");
}
#[test]
fn worker_cannot_modify_parent_or_open_host_files() {
    assert_eq!(
        run("i=42\nparallel for i in range(2):\n    i+=1\n    print(i)\nprint(i)").unwrap(),
        "1\n2\n42\n"
    );
    let p = compile(
        &parse("import io\nparallel for i in range(2):\n    print(io.read_text('missing.txt'))")
            .unwrap(),
    )
    .unwrap();
    assert!(Vm::new(&p)
        .with_host(true, false, vec![])
        .run(&mut vec![])
        .unwrap_err()
        .message
        .contains("disabled"));
}
#[test]
fn grouping_is_stable_and_ordered() {
    let s = r#"dados = [{"c":x % 3,"v":x} for x in range(2000)]
t = from dados group by c order by n desc select c,sum(v) as s,count() as n
for item in t:
    print(item["c"],item["s"],item["n"])"#;
    let mut expected = String::new();
    for c in 0..3 {
        let a: Vec<_> = (0..2000).filter(|x| x % 3 == c).collect();
        expected.push_str(&format!("{c} {} {}\n", a.iter().sum::<i32>(), a.len()));
    }
    assert_eq!(run(s).unwrap(), expected);
}
