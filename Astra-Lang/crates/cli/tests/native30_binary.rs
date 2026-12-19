use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_vm::Vm;
use std::fs;

fn run(src: &str, io: bool, limit: Option<u64>) -> Result<String, String> {
    let ast = astra_syntax::parse(src).map_err(|e| e.to_string())?;
    let program = compile_mode(&ast, &Default::default(), true).map_err(|e| e.to_string())?;
    let program = decode(&encode(&program)?)?;
    let mut vm = Vm::new(&program).with_host(io, false, vec![]);
    if let Some(limit) = limit {
        vm = vm.with_step_limit(limit);
    }
    let mut out = Vec::new();
    vm.run(&mut out).map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn binary_copy_roundtrip() {
    let source = std::env::temp_dir().join(format!("astra-{}-f30-source.bin", std::process::id()));
    let dest = source.with_extension("copy");
    let data: Vec<u8> = (0..=255u8).cycle().take(1_310_723).collect();
    fs::write(&source, &data).unwrap();
    let src = format!(
        r#"import io
s={source:?}
d={dest:?}
r: reader = io.open_binary(s)
io.write_bytes(d, bytes([]))
b=io.read_bytes(r,65536)
n=0
while len(b)>0:
    n=n+io.append_bytes(d,b)
    b=io.read_bytes(r,65536)
print(n,len(io.read_bytes(r,65536)))
io.close(r)"#
    );
    let result = run(&src, true, None);
    let copied = fs::read(&dest);
    fs::remove_file(&source).unwrap();
    if dest.exists() {
        fs::remove_file(&dest).unwrap();
    }
    assert_eq!(result.unwrap(), "1310723 0\n");
    assert_eq!(copied.unwrap(), data);
}

#[test]
fn binary_values_and_rejected_operations() {
    let path = std::env::temp_dir().join(format!("astra-{}-f30-values.bin", std::process::id()));
    fs::write(&path, [0, 255, 128, 10]).unwrap();
    let src = format!(
        r#"import io
p={path:?}
r=io.open_binary(p)
try:
    io.read_bytes(r,0)
except OSError:
    print("zero")
try:
    io.read_bytes(r,65537)
except OSError:
    print("large")
try:
    io.read_lines(r,1)
except OSError:
    print("wrong reader")
b=io.read_bytes(r,3)
print(len(b),b[0],b[1],b[2])
print(len(io.read_bytes(r,10)),len(io.read_bytes(r,10)))
io.close(r)
try:
    io.read_bytes(r,1)
except OSError:
    print("closed")"#
    );
    let result = run(&src, true, None);
    fs::remove_file(path).unwrap();
    assert_eq!(
        result.unwrap(),
        "zero\nlarge\nwrong reader\n3 0 255 128\n1 0\nclosed\n"
    );
}

#[test]
fn binary_permission_and_step_budget() {
    let path = std::env::temp_dir().join(format!("astra-{}-f30-budget.bin", std::process::id()));
    fs::write(&path, vec![0u8; 65536]).unwrap();
    let src = format!("import io\nr=io.open_binary({path:?})\nio.read_bytes(r,65536)");
    let denied = run(&src, false, None);
    let budget = run(&src, true, Some(1000));
    fs::remove_file(path).unwrap();
    assert!(denied.unwrap_err().contains("--allow-io"));
    assert!(budget.unwrap_err().contains("step limit"));
}

#[test]
fn binary_write_validation_precedes_truncate() {
    let path = std::env::temp_dir().join(format!("astra-{}-f30-write.bin", std::process::id()));
    fs::write(&path, [1, 2, 3]).unwrap();
    let src = format!("import io\nio.write_bytes({path:?},'not bytes')");
    let result = run(&src, true, None);
    let data = fs::read(&path).unwrap();
    fs::remove_file(path).unwrap();
    assert!(result.is_err());
    assert_eq!(data, [1, 2, 3]);
}

#[test]
fn directory_roundtrip() {
    let root = std::env::temp_dir().join(format!("astra-{}-f30-dir", std::process::id()));
    fs::create_dir(&root).unwrap();
    let src = format!(
        r#"import pathlib
p={root:?}
print(len(pathlib.listdir(p)))
z=pathlib.join(p,"z")
pathlib.mkdir(z)
a=pathlib.join(p,"a")
child=pathlib.join(a,"child")
pathlib.makedirs(child)
pathlib.makedirs(child)
names=pathlib.listdir(p)
print(len(names),names[0],names[1],len(pathlib.listdir(a)))
try:
    pathlib.mkdir(z)
except OSError:
    print("exists")"#
    );
    let result = run(&src, true, None);
    let created = root.join("a").join("child").is_dir();
    fs::remove_dir_all(root).unwrap();
    assert!(created);
    assert_eq!(result.unwrap(), "0\n2 a z 1\nexists\n");
}

#[test]
fn directory_permissions_and_invalid_paths() {
    let root = std::env::temp_dir().join(format!("astra-{}-f30-deny", std::process::id()));
    for method in ["mkdir", "makedirs", "listdir"] {
        let src = format!("import pathlib\npathlib.{method}({root:?})");
        assert!(run(&src, false, None).unwrap_err().contains("--allow-io"));
    }
    assert!(!root.exists());
    let src = "import pathlib\npathlib.makedirs('')";
    assert!(run(src, true, None).unwrap_err().contains("nonempty"));
}
