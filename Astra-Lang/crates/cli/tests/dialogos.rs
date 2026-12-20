use astra_compiler::compile_with_modules;
use astra_syntax::parse;
use astra_vm::Vm;
use std::collections::BTreeMap;

fn execute(source: &str, gui: bool, specialized: bool) -> Result<String, String> {
    let program = compile_with_modules(&parse(source).unwrap(), &BTreeMap::new()).unwrap();
    let mut output = Vec::new();
    Vm::new(&program)
        .with_host(false, gui, Vec::new())
        .with_specialization(specialized)
        .with_gc_threshold(1)
        .run(&mut output)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(output).unwrap())
}

#[test]
fn inherited_methods_follow_the_receiver_and_respect_shadowing() {
    let source = r#"class Base:
    def __init__(self, n):
        self.n = n
    def get(self):
        return self.n
class Other(Base):
    def get(self):
        return self.n + 1
def read(x):
    return x.get()
a = Base(2)
b = Other(4)
c = Base(7)
total = 0
for i in range(2000):
    total = total + read(a) + read(b) + read(c)
a.get = b.get
print(total, read(a), read(c))"#;
    for specialized in [true, false] {
        assert_eq!(execute(source, false, specialized).unwrap(), "28000 5 7\n");
    }
}

#[test]
fn dialogs_check_permissions_and_arguments_before_launch() {
    let prefix = "import tkinter as tk\ndef ok():\n    return 1\n";
    for (suffix, gui, message) in [
        ("tk.button('t','a',ok,'b',ok)", false, "--gui"),
        ("tk.button('t','a',ok,'b')", true, "second label"),
        ("tk.button('t','a',ok,' ',ok)", true, "nonempty"),
        ("tk.button('t','a',ok,'b',1)", true, "callback"),
    ] {
        let error = execute(&format!("{prefix}{suffix}"), gui, true).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}
