use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;

fn run(src: &str) -> Result<String, String> {
    let p = compile_mode(
        &parse(src).map_err(|e| e.to_string())?,
        &Default::default(),
        true,
    )
    .map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let execute = |fast| {
        let mut out = vec![];
        let r = Vm::new(&p)
            .with_gc_threshold(1)
            .with_specialization(fast)
            .run_with_stats(&mut out);
        (String::from_utf8(out).unwrap(), r.map(|s| s.instructions))
    };
    let a = execute(true);
    assert_eq!(a, execute(false));
    a.1.map_err(|e| e.to_string())?;
    Ok(a.0)
}
const EXAMPLE: &str = include_str!("../../../examples/contas19.astra");
#[test]
fn inherited_accessors() {
    assert_eq!(run(EXAMPLE).unwrap(), "Saldo: 125\nTrue\n");
}
#[test]
fn hot_setters_and_gc() {
    let s = format!("{EXAMPLE}\nfor i in range(200):\n    conta.saldo += 2\nprint(conta.saldo)");
    assert_eq!(run(&s).unwrap(), "Saldo: 125\nTrue\n525\n");
}
#[test]
fn setter_errors() {
    for (value, msg) in [("-1", "Saldo negativo"), ("'a'", "expected int")] {
        assert!(run(&format!("{EXAMPLE}\nconta.saldo={value}"))
            .unwrap_err()
            .contains(msg));
    }
}
#[test]
fn read_only_never_shadowed() {
    let src="class A:\n    @property\n    def x(self):\n        return 4\na=A()\nfor i in range(80):\n    print(a.x)\na.x=8";
    assert!(run(src).unwrap_err().contains("read-only"));
}
#[test]
fn reject_wrong_signatures() {
    let src = "interface I:\n    def f(self,n=1):\n        pass\nclass C implements I:\n    ";
    for body in [
        "pass",
        "def f(self):\n        pass",
        "def f(self,n):\n        pass",
        "@staticmethod\n    def f(self,n=1):\n        pass",
    ] {
        assert!(
            run(&format!("{src}{body}"))
                .unwrap_err()
                .contains("must implement"),
            "{body}"
        );
    }
}
#[test]
fn multiple_contracts() {
    assert_eq!(run("interface A:\n    def a(self):\n        pass\ninterface B:\n    def b(self):\n        pass\nclass C implements A, B:\n    def a(self):\n        return 1\n    def b(self):\n        return 2\nprint(issubclass(C,A),isinstance(C(),B))").unwrap(),"True True\n");
}
#[test]
fn invalid_property_forms() {
    for body in [
        "@x.setter\n    def x(self,v):\n        pass",
        "@property\n    def x(self,v):\n        pass",
        "@property\n    def x(self):\n        yield 1",
    ] {
        assert!(run(&format!("class A:\n    {body}")).is_err());
    }
}
#[test]
fn lexical_privacy() {
    let src="class A:\n    def init(self):\n        self.__v = [3]\n    def __f(self):\n        return self.__v[0]\n    def get(self):\n        return self.__f()\nclass B(A):\n    def set(self):\n        self.__v = 9\nb=B()\nb.init()\nb.set()\nprint(b.get())";
    assert_eq!(run(src).unwrap(), "3\n");
    assert!(run(&format!("{src}\nprint(b.__v)"))
        .unwrap_err()
        .contains("unknown attribute"));
}
#[test]
fn interfaces_are_not_constructors() {
    assert!(run("interface I:\n    pass\ni=I()")
        .unwrap_err()
        .contains("cannot instantiate"));
    assert_eq!(
        run("interface=1\nimplements=2\nprint(interface+implements)").unwrap(),
        "3\n"
    );
}
#[test]
fn invalid_metadata() {
    let mut p = compile_mode(&parse(EXAMPLE).unwrap(), &Default::default(), true).unwrap();
    p.classes[1].properties[0].get = usize::MAX;
    assert!(encode(&p).is_err());
    p.classes[1].properties.clear();
    p.classes[1].contracts = vec![usize::MAX];
    assert!(encode(&p).is_err());
}
#[test]
fn annotated_contract_requires_matching_signature() {
    for signature in [
        "def f(self,n:str)->str:",
        "def f(self,n:int)->int:",
        "def f(self,n)->str:",
    ] {
        let src=format!("interface I:\n    def f(self,n:int)->str:\n        pass\nclass C implements I:\n    {signature}\n        pass");
        assert!(run(&src).unwrap_err().contains("must implement"));
    }
}
#[test]
fn property_depth_limit() {
    let msg = run("class A:\n    @property\n    def x(self):\n        return self.x\nprint(A().x)")
        .unwrap_err();
    assert!(msg.contains("depth limit"));
}
#[test]
fn inherited_contract_cannot_be_broken() {
    let msg = run(&format!(
        "{EXAMPLE}\nclass Invalid(Conta):\n    def resumo(self,extra):\n        return 'bad'"
    ))
    .unwrap_err();
    assert!(msg.contains("must implement"));
}

#[test]
fn hot_writes_preserve_contracts() {
    let src = format!("{EXAMPLE}\nfor i in range(100):\n    pass\nconta.resumo=7");
    assert!(run(&src)
        .unwrap_err()
        .contains("cannot shadow interface method"));
}
#[test]
fn private_write_outside_class() {
    assert!(run(&format!("{EXAMPLE}\nconta.__saldo=0"))
        .unwrap_err()
        .contains("private fields"));
}
#[test]
fn mixed_receivers_share_attribute_site() {
    let s="class Free:\n    pass\nclass Locked:\n    @property\n    def x(self):\n        return 1\ndef put(a):\n    a.x=2\na=Free()\nfor i in range(100):\n    put(a)\nput(Locked())";
    assert!(run(s).unwrap_err().contains("read-only"));
}
