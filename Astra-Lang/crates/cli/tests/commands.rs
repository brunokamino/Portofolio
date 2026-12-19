use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("astra-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn cmd(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_astra"));
        cmd.current_dir(&self.0);
        cmd
    }
    fn run(&self, args: &[&str]) -> Output {
        self.cmd().args(args).output().unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{:?}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn packages_files_and_arguments() {
    let p = Project::new("files");
    fs::create_dir(p.0.join("pkg")).unwrap();
    p.write("pkg/__init__.astra", "n = 5");
    p.write("pkg/util.astra", "k = 2");
    p.write("entry.astra","from pkg import n\nfrom pkg.util import k\nimport io\nimport argparse\nio.write_text('out',argparse.get('--name'))\nprint(n+k,io.read_text('out'))");
    assert!(!p
        .run(&["run", "entry.astra", "--", "--name", "Bruno"])
        .status
        .success());
    assert!(!p.0.join("out").exists());
    assert_eq!(
        p.ok(&["run", "entry.astra", "--allow-io", "--", "--name", "Bruno"]),
        "7 Bruno\n"
    );
    fs::remove_file(p.0.join("out")).unwrap();
}
#[test]
fn bytecode_survives_source_removal() {
    let p = Project::new("codec");
    p.write("helper.astra", "def f(x=1):\n    return x+1");
    p.write("entry.astra", "from helper import f\nprint(f(x=4))");
    p.ok(&["build", "entry.astra"]);
    fs::remove_file(p.0.join("helper.astra")).unwrap();
    assert_eq!(p.ok(&["run", "entry.astc"]), "5\n");
    p.write("entry.astra", "try:\n    x = [[1]]\nexcept:\n    print(1)");
    let out = p.run(&["run", "entry.astra", "--max-objects", "1"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("live object limit"));
}
impl Project {
    fn input(&self, args: &[&str], data: &str) -> Output {
        use std::{io::Write, process::Stdio};
        let mut child = self
            .cmd()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(data.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        output
    }
}
#[test]
fn repl_format_debug_profile() {
    let p = Project::new("dev");
    let out = p.input(
        &["repl"],
        "x = [1]\nappend(x,2)\nprint(x)\ndef f(a):\n    return a+2\n\nf(3)\n:quit\n",
    );
    assert_eq!(out.stdout, b"None\n[1, 2]\n5\n");
    p.write("a.astra", "if True:\n  print('ok')  ");
    p.ok(&["fmt", "a.astra"]);
    p.ok(&["fmt", "a.astra"]);
    assert_eq!(
        fs::read_to_string(p.0.join("a.astra")).unwrap(),
        "if True:\n    print('ok')\n"
    );
    let debug = p.input(&["debug", "a.astra"], "b 2\nc\n");
    assert_eq!(debug.stdout, b"ok\n");
    assert!(String::from_utf8_lossy(&debug.stderr).contains("line 2"));
    let profile = p.run(&["profile", "a.astra"]);
    assert!(String::from_utf8_lossy(&profile.stderr).contains("instructions="));
}
#[test]
fn locked_reinstall_rejects_changed_source() {
    let p = Project::new("local");
    fs::create_dir(p.0.join("vendor")).unwrap();
    p.write("vendor/demo.astra", "x = 3");
    p.ok(&["install", "vendor/demo.astra"]);
    p.write("entry.astra", "from demo import x\nprint(x)");
    assert_eq!(p.ok(&["run", "entry.astra"]), "3\n");
    fs::remove_dir_all(p.0.join(".astra-packages")).unwrap();
    p.ok(&["install"]);
    assert_eq!(p.ok(&["run", "entry.astra"]), "3\n");
    p.write("vendor/demo.astra", "x = 9");
    assert!(!p.run(&["install"]).status.success());
}
#[test]
fn lsp_opens_and_clears_diagnostics() {
    use serde_json::json;
    let p = Project::new("lsp");
    let mut input = String::new();
    for msg in [
        json!({"method":"initialize","id":1}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///a.astra","text":"print("}}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.astra"},"contentChanges":[{"text":"print(1)"}]}}),
        json!({"method":"shutdown","id":2}),
        json!({"method":"exit"}),
    ] {
        let body = msg.to_string();
        input.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    }
    let out = String::from_utf8(p.input(&["lsp"], &input).stdout).unwrap();
    assert!(
        out.contains("capabilities")
            && out.contains("severity")
            && out.contains("\"diagnostics\":[]")
            && out.contains("\"id\":2")
    );
}
#[test]
fn parser_reports_source_position() {
    let p = Project::new("diagnostic");
    p.write("bad.astra", "x = 2\nprint(1 + )");
    let result = p.run(&["check", "bad.astra"]);
    let message = String::from_utf8(result.stderr).unwrap();
    assert!(
        !result.status.success()
            && message.contains("bad.astra:2:11:")
            && message.contains("print(1 + )")
            && message.contains('^'),
        "{message}"
    );
}
#[test]
fn multiline_tools_and_image() {
    let p = Project::new("multiline");
    let src = include_str!("../../../examples/declarations.astra");
    p.write("vars.astra", src);
    p.ok(&["check", "vars.astra"]);
    p.ok(&["fmt", "vars.astra"]);
    p.ok(&["fmt", "vars.astra"]);
    assert_eq!(fs::read_to_string(p.0.join("vars.astra")).unwrap(), src);
    p.ok(&["build", "vars.astra"]);
    assert_eq!(p.ok(&["run", "vars.astc"]), "ADM = 1750\n");
    let out = p.input(
        &["repl"],
        "x =\n    [\n\n        1, 2,\n    ]\nx |> len\nvars:\n    a\n    b = a ?? 3\n\nb\n:quit\n",
    );
    assert_eq!(
        out.stdout,
        b"2\n3\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn formatter_preserves_crlf() {
    let p = Project::new("crlf");
    p.write("crlf.astra", "a = 1  \r\nprint(a)\r\n");
    p.ok(&["fmt", "crlf.astra"]);
    assert_eq!(
        fs::read_to_string(p.0.join("crlf.astra")).unwrap(),
        "a = 1\r\nprint(a)\r\n"
    );
}
