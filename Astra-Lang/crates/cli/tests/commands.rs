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
