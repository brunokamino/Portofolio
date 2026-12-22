use std::fs;
use std::io::Write;
use std::process::Command;

#[test]
fn ordered_reuse_and_failure() {
    let dir = std::env::temp_dir().join(format!("astra-batch-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_astra"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    fs::write(dir.join("a.astra"), "print(11)").unwrap();
    fs::write(dir.join("b.astra"), "print(22)").unwrap();
    let ok = run(&[
        "batch",
        "--stats",
        "--workers",
        "2",
        "a.astra",
        "b.astra",
        "b.astra",
        "a.astra",
    ]);
    let stats = String::from_utf8_lossy(&ok.stderr);
    assert!(ok.status.success(), "{stats}");
    assert_eq!(ok.stdout, b"11\n22\n22\n11\n");
    assert_eq!(stats.matches("jobs=2").count(), 2);
    assert!(stats.contains("effective_mib_s="));
    assert!(!run(&["batch", "--workers", "0", "a.astra"])
        .status
        .success());
    fs::write(dir.join("bad.astc"), b"broken").unwrap();
    let bad = run(&["batch", "--workers", "2", "a.astra", "bad.astc"]);
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    fs::write(dir.join("bad.astra"), "print(1 / 0)").unwrap();
    let failed = run(&["batch", "bad.astra"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("division by zero"));
    let big = "x".repeat(70000);
    fs::write(
        dir.join("wide.astra"),
        format!("s = '{big}'\nprint(len(s))"),
    )
    .unwrap();
    let wide = run(&["batch", "--stats", "wide.astra"]);
    assert!(wide.status.success(), "{:?}", wide.stderr);
    assert_eq!(wide.stdout, b"70000\n");
    std::io::stdout().write_all(&wide.stderr).unwrap();
    let built = run(&["build", "a.astra", "--stream"]);
    assert!(built.status.success());
    let mixed = run(&["batch", "--workers", "1", "a.astc", "b.astra"]);
    assert!(mixed.status.success());
    assert_eq!(mixed.stdout, b"11\n22\n");
    fs::remove_dir_all(dir).unwrap();
}
