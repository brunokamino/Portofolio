use astra_bytecode::{decode, encode, verify, Program, Value};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::{ExecutionStats, Vm};

fn source(body: &str) -> Program {
    compile(&parse(&format!("import astranum as an\n{body}")).unwrap()).unwrap()
}
fn execute(
    body: &str,
    bytes: usize,
    steps: Option<u64>,
    gc: usize,
) -> Result<(String, ExecutionStats), String> {
    let p = source(body);
    let p = decode(&encode(&p)?)?;
    let mut vm = Vm::new(&p).with_gc_threshold(gc).with_array_limit(bytes);
    if let Some(n) = steps {
        vm = vm.with_step_limit(n);
    }
    let mut output = vec![];
    let stats = vm.run_with_stats(&mut output).map_err(|e| e.to_string())?;
    Ok((String::from_utf8(output).unwrap(), stats))
}
fn check(body: &str, expected: &str) {
    for steps in [None, Some(10_000_000)] {
        let (out, _) = execute(body, 1 << 20, steps, 1).unwrap();
        assert_eq!(out, expected);
    }
}
#[test]
fn rectangular_and_shared_view() {
    check("a=an.array([[1,2,3],[4,5,6]])\nb=an.transpose(a)\nprint(an.shape(b),an.dtype(b),an.nbytes(b),len(b))\nprint(an.matmul(a,b))\nprint(an.matmul(b,a,4))\nprint(an.transpose(b),an.get(b,-1,0))","[3, 2] int64 48 3\n[[14, 32], [32, 77]]\n[[17, 22, 27], [22, 29, 36], [27, 36, 45]]\n[[1, 2, 3], [4, 5, 6]] 3\n");
}
#[test]
fn broadcast_both_axes_and_scalars() {
    check("a=an.array([[1],[2]])\nb=an.array([3,4])\nprint(an.add(a,b),b .- a)\nprint(an.multiply(b,3),2 .* a)\nprint(an.divide(a,2),an.sum(b),an.get(b,-1))\nprint(an.subtract(10,b))","[[4, 5], [5, 6]] [[2, 3], [1, 2]]\n[9, 12] [[2], [4]]\n[[0.5], [1.0]] 7 4\n[7, 6]\n");
}
#[test]
fn no_aliasing_on_conversion() {
    check("x=[[1,2],[3,4.5]]\na=an.array(x)\nx[0][0]=8\ny=an.tolist(a)\ny[0][1]=7\nprint(an.dtype(a),a,an.sum(a))","float64 [[1.0, 2.0], [3.0, 4.5]] 10.5\n");
}
#[test]
fn dot_without_product_list() {
    let (s, stats) = execute(
        "a=[1,2,3]\nb=[2,3,4]\nfor i in range(100):\n    d=an.dot(a,b)\nprint(d)",
        0,
        None,
        256,
    )
    .unwrap();
    assert_eq!(s, "20\n");
    assert_eq!(stats.heap.allocations, 2);
    check(
        "print(an.dot(an.array([1,2]),[2.5,3]),an.dot([],[]))",
        "8.5 0\n",
    );
}
#[test]
fn limits_gc_and_views() {
    let (out,stats)=execute("a=an.zeros(2,2)\nb=an.transpose(a)\na=None\nprint(b)\nb=None\nc=an.zeros(2,2)\nprint(an.nbytes(c))",32,None,1024).unwrap();
    assert_eq!(out, "[[0.0, 0.0], [0.0, 0.0]]\n32\n");
    assert_eq!(stats.heap.peak_array_bytes, 32);
    assert_eq!(stats.heap.array_bytes, 32);
    assert_eq!(stats.heap.reclaimed, 1);
    for body in [
        "a=an.zeros(2,2)\nb=an.transpose(a)\na=None\nc=an.zeros(1,1)",
        "a=an.zeros(100000,100000)",
        "a=an.zeros(2,2)\nb=a .+ 1",
    ] {
        assert!(execute(body, 32, None, 1024).unwrap_err().contains("limit"));
    }
    assert!(execute(
        "a=an.zeros(20,20)\nprint(an.matmul(a,a,4))",
        10000,
        Some(1500),
        512
    )
    .unwrap_err()
    .contains("step limit"));
}
#[test]
fn zeros_and_empty_axes() {
    check("print(an.shape(an.array([])),an.shape(an.zeros(0,3)))\nprint(an.matmul(an.zeros(2,0),an.zeros(0,2),2))\nprint(an.array([[],[]]) .+ 1)","[0] [0, 3]\n[[0.0, 0.0], [0.0, 0.0]]\n[[], []]\n");
}
#[test]
fn numeric_and_shape_errors() {
    for (expr, why) in [
        ("an.array([[1],[2,3]])", "rectangular"),
        ("an.array([True])", "finite"),
        ("an.array([[1],'bad'])", "rectangular"),
        ("an.divide(an.array([1]),0)", "zero"),
        ("an.zeros(-1,2)", "dimensions"),
        ("an.get(an.array([1]),1)", "bounds"),
        ("an.matmul(an.zeros(1,2),an.zeros(3,2))", "dimensions"),
        ("an.matmul(an.zeros(2,2),an.zeros(2,2),9)", "arguments"),
        (
            "an.matmul(an.array([[9223372036854775807],[1]]),an.array([[2]]),2)",
            "overflow",
        ),
        (
            "an.matmul(an.array([[1e308]]),an.array([[2.0]]))",
            "nonfinite",
        ),
        ("an.dot([9223372036854775807,1],[1,1])", "overflow"),
        ("an.dot([1],[])", "length"),
        ("an.zeros(1,2) .+ an.zeros(3,4)", "broadcast"),
        ("an.tolist(an.zeros(320,320))", "limit"),
    ] {
        let e = execute(&format!("print({expr})"), 1 << 20, None, 512).unwrap_err();
        assert!(e.contains(why), "{expr}: {e}");
    }
}
#[test]
fn blocked_parallel_and_mixed_types() {
    check("a=[]\nfor i in range(35):\n    a.append([i+1 for j in range(67)])\nb=[]\nfor i in range(67):\n    b.append([0.5,1.0,2.0])\nx=an.array(a)\ny=an.array(b)\nprint(an.tolist(an.matmul(x,y))==an.tolist(an.matmul(x,y,4)))\nprint(an.get(an.matmul(x,y,3),34,2))","True\n4690.0\n");
}
#[test]
fn handles_are_never_valid_constants() {
    let mut p = source("pass");
    p.constants.push(Value::Array(0, true));
    assert!(verify(&p).is_err());
}
#[test]
fn cli_memory_flag() {
    let exe = env!("CARGO_BIN_EXE_astra");
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/astranum28.astra"
    );
    let output = std::process::Command::new(exe)
        .args(["run", file, "--max-array-bytes", "31"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("array byte limit"));
}
