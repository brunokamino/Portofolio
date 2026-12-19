use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;

fn execute(src: &str, typed: bool, steps: u64) -> Result<String, String> {
    let ast = parse(src).map_err(|e| e.to_string())?;
    let p = compile_mode(&ast, &Default::default(), typed).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let mut out = vec![];
    Vm::new(&p)
        .with_step_limit(steps)
        .run(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}
fn run(src: &str) -> Result<String, String> {
    execute(src, true, 10_000_000)
}

#[test]
fn range_extremes() {
    assert_eq!(
        run("print(min(range(9,-10,-4)),max(range(9,-10,-4)),max(range(-7,9,3)))").unwrap(),
        "-7 9 8\n"
    );
    assert_eq!(
        run("print(max(range(9223372036854775805,9223372036854775807,3)))").unwrap(),
        "9223372036854775805\n"
    );
}
#[test]
fn borrowed_extremes() {
    assert_eq!(
        run("a=[3,1,3]\nprint(min(a),max(a),a[0],min('za'),max(3,4,1),type_name(min([1,1.0])))")
            .unwrap(),
        "1 3 3 a 4 int\n"
    );
    assert!(run("print(max([1,'a']))")
        .unwrap_err()
        .contains("incomparable"));
}
#[test]
fn extremes_limits() {
    for (source, error) in [
        ("print(max([]))", "empty sequence"),
        ("print(min(range(100001)))", "sequence limit"),
    ] {
        assert!(run(source).unwrap_err().contains(error));
    }
    assert!(execute("print(min(range(10000)))", true, 50)
        .unwrap_err()
        .contains("step limit"));
}

#[test]
fn collection_contracts() {
    let src="def total(xs:list[int])->int:\n    return sum(xs)\nd:dict[str,int]={'a':2}\nprint(total([d['a'],3]))";
    assert_eq!(run(src).unwrap(), "5\n");
    for s in [
        "x:list[int]=['x']",
        "x:dict[str,int]={1:1}",
        "x:dict[str,bool]={'x':3}",
        "x:list[str]=1",
    ] {
        assert!(compile_mode(&parse(s).unwrap(), &Default::default(), true).is_err());
        assert!(execute(s, false, 500).is_ok());
    }
}
#[test]
fn recheck_mutable_values() {
    let src = "def f(xs:list[int]):\n    return xs[0]\nx:list[int]=[1]\nx[0]='a'\nprint(f(x))";
    assert!(run(src).unwrap_err().contains("entry 0"));
    let src = "def f(d)->dict[str,int]:\n    return d\nprint(f({'x':'x'}))";
    assert!(run(src).unwrap_err().contains("entry 0"));
}
#[test]
fn direct_calls_and_rebinding() {
    for call in ["f(1,'a')", "f(b='a',a=1)"] {
        let src = format!("def f(a,b:int):\n    pass\n{call}");
        assert!(compile_mode(&parse(&src).unwrap(), &Default::default(), true).is_err());
    }
    assert_eq!(
        run("def f(n:int):\n    return n\nf=lambda x:x\nprint(f('a'))").unwrap(),
        "a\n"
    );
}
#[test]
fn invalid_collections() {
    for s in [
        "x:dict[float,int]={}",
        "x:list[list[int]]=[]",
        "x:dict[str]={}",
    ] {
        assert!(parse(s).is_err());
    }
}

#[test]
fn generic_functions_and_methods() {
    let src="def ident[T](x:T)->T:\n    return x\nclass Caixa:\n    def pegar[T](self, x:T)->T:\n        return ident(x)\nclass Filha(Caixa):\n    pass\nprint(ident(3),Filha().pegar('ok'))";
    assert_eq!(run(src).unwrap(), "3 ok\n");
}
#[test]
fn generic_arguments_and_result() {
    for src in [
        "def f[T](a:T,b:T)->T:\n    return a\nprint(f(1,'a'))",
        "def f[T](a:T)->T:\n    return 0\nprint(f('x'))",
        "def f[T](a:T)->T:\n    a=2\n    return a\nprint(f('x'))",
        "class A:\n    pass\nclass B(A):\n    pass\ndef f[T](a:T,b:T):\n    pass\nf(A(),B())",
    ] {
        assert!(run(src).unwrap_err().contains("generic T mismatch"));
        assert!(execute(src, false, 1000).is_ok());
    }
    assert!(parse("def f[T](x)->T:\n    return x").is_err());
}
#[test]
fn enum_match_and_contracts() {
    let src="enum Estado:\n    ABERTO\n    PAGO\ndef ler(s:Estado):\n    match s:\n        case Estado.PAGO:\n            print(s)\n        case _:\n            print(0)\nler(Estado.PAGO)";
    assert_eq!(run(src).unwrap(), "Estado.PAGO\n");
    assert!(run(&format!("{src}\nler('Estado.X')"))
        .unwrap_err()
        .contains("expected Estado"));
}
#[test]
fn enum_restrictions() {
    for (s, msg) in [
        ("enum E:\n    A\n    A", "duplicate enum"),
        ("enum E:\n    A\nE()", "instantiate enum"),
        ("enum E:\n    A\nclass B(E):\n    pass", "extend enum"),
        ("enum E:\n    A\nprint(E.B)", "unknown enum"),
    ] {
        assert!(run(s).unwrap_err().contains(msg));
    }
}

#[test]
fn ordered_parallel_partitions() {
    for seq in [
        "range(0)",
        "range(4,5)",
        "range(20,-10,-3)",
        "range(-2,50,7)",
        "range(9223372036854775790,9223372036854775807,3)",
        "['x','ab','c','d','ef']",
    ] {
        let src = format!("for i in {seq}:\n    print(i)");
        assert_eq!(run(&format!("parallel {src}")).unwrap(), run(&src).unwrap());
    }
}
#[test]
fn parallel_large_and_limits() {
    let src = "parallel for i in range(100000):\n    if i%25000==0:\n        print(i)";
    assert_eq!(run(src).unwrap(), "0\n25000\n50000\n75000\n");
    assert!(execute(src, true, 500).unwrap_err().contains("step limit"));
    assert!(run("parallel for i in range(100001):\n    pass")
        .unwrap_err()
        .contains("sequence limit"));
    assert!(run("parallel for i in [[1]]:\n    pass")
        .unwrap_err()
        .contains("scalars"));
}

#[test]
fn math_extensions() {
    let src="import math as m\nprint(m.prod([]), m.prod(range(1,6)), m.prod([2.5,3]), m.copysign(4,-1), m.fmod(-5,2))\nprint(m.isclose(m.expm1(m.log1p(0.02)),0.02))";
    assert_eq!(run(src).unwrap(), "1 120 7.5 -4.0 -1.0\nTrue\n");
    for e in [
        "prod([9223372036854775807,2])",
        "prod([True])",
        "prod(range(100001))",
        "log1p(-1)",
        "fmod(1,0)",
        "expm1(10000)",
    ] {
        assert!(run(&format!("import math as m\nm.{e}")).is_err(), "{e}");
    }
}
#[test]
fn medians_no_mutation() {
    let src="import statistics as s\na=[9,1,2,8]\nprint(s.median_low(a),s.median_high(a),s.median(a),a)\nprint(s.median_low([2,3,2]),s.median_high([2,3,2]))";
    assert_eq!(run(src).unwrap(), "2.0 8.0 5.0 [9, 1, 2, 8]\n2.0 2.0\n");
    for arg in ["[]", "range(0)", "[True]", "range(100001)"] {
        assert!(run(&format!("import statistics as s\ns.median_low({arg})")).is_err());
    }
}
#[test]
fn range_stats_equivalent_to_lists() {
    for arg in [
        "range(-5,10,2)",
        "range(12,-3,-2)",
        "range(7,8)",
        "range(9223372036854775790,9223372036854775807,3)",
    ] {
        let source = format!("import statistics as s\nimport math\na={arg}\nb=[v for v in a]\n");
        for f in [
            "s.mean",
            "s.fmean",
            "s.median",
            "s.median_low",
            "s.median_high",
            "math.fsum",
        ] {
            assert_eq!(
                run(&format!("{source}print({f}(a)=={f}(b))")).unwrap(),
                "True\n",
                "{arg} {f}"
            );
        }
    }
}
#[test]
fn native_limits() {
    for expr in [
        "math.prod(range(1000))",
        "math.fsum(range(1000))",
        "s.median(range(1000))",
        "s.mean(range(1000))",
    ] {
        let source = format!("import statistics as s\nimport math\n{expr}");
        assert!(execute(&source, true, 100)
            .unwrap_err()
            .contains("step limit"));
    }
}
#[test]
fn cached_regex_and_csv() {
    assert_eq!(
        run("import re\nprint(re.search('a','xa'),re.findall('a','aaa'),re.search('z','xa'))")
            .unwrap(),
        "True [\"a\", \"a\", \"a\"] False\n"
    );
    assert!(run("import re\nre.search('a','ab')\nre.search('[','ab')").is_err());
    assert_eq!(
        run("import csv\nprint(csv.loads('a,b\\n1,2\\n3,4')[1][1])").unwrap(),
        "2\n"
    );
}

#[test]
fn specialized_dictionary_writeback() {
    let sources=[
        "d={'n':0,'v':1}\ne={'n':3}\nfor i in range(3000):\n    d['n']=d['n']+2\n    d['v']=d['n']-1\n    e['n']=d['n']+3\nprint(d,e)",
        "d={'n':0}\nfor i in range(3000):\n    if i==2500:\n        d['n']=0.5\n    d['n']=d['n']+1\nprint(d['n'])",
        "d={'n':0}\nfor i in range(3000):\n    if i==2500:\n        d['n']=9223372036854775807\n    d['n']=d['n']+1"
    ];
    for (i, src) in sources.iter().enumerate() {
        let p = compile_mode(&parse(src).unwrap(), &Default::default(), false).unwrap();
        let run = |fast| {
            let mut out = Vec::new();
            let result = Vm::new(&p)
                .with_specialization(fast)
                .run_with_stats(&mut out);
            (out, result)
        };
        let (out, fast) = run(true);
        let (reference, slow) = run(false);
        assert_eq!(out, reference);
        if i == 2 {
            assert_eq!(fast.unwrap_err(), slow.unwrap_err());
        } else {
            let stats = fast.unwrap();
            assert!(stats.specialized > 0);
            assert_eq!(stats.instructions, slow.unwrap().instructions);
        }
    }
}
