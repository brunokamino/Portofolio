use super::{env, fs, packages, Path};
use std::process::Command;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn new(name: &str, gui: bool) -> Result<(), String> {
    let root = Path::new(name);
    fs::create_dir(root).map_err(err)?;
    fs::create_dir(root.join("vendor")).map_err(err)?;
    let manifest = serde_json::json!({"format": 1, "gui": gui});
    fs::write(root.join("astra.json"), manifest.to_string()).map_err(err)?;
    fs::write(root.join("astra.lock"), "{}\n").map_err(err)?;
    fs::write(
        root.join(".gitignore"),
        ".astra-packages/\nastra.lock.busy\n.astra-lock-*.tmp\n*.astc\ndist/\n",
    )
    .map_err(err)?;
    let code = if gui {
        include_str!("../../../examples/dialogos/cadastro.astra")
    } else {
        "print(\"Olá, Astra!\")\n"
    };
    fs::write(root.join("main.astra"), code).map_err(err)?;
    fs::write(
        root.join("test_main.astra"),
        "if 2 + 2 != 4:\n    raise ValueError(\"sum\")\n",
    )
    .map_err(err)?;
    println!("cd {name}\nastra run");
    Ok(())
}

pub fn gui() -> Result<bool, String> {
    let spec: serde_json::Value =
        serde_json::from_slice(&fs::read("astra.json").map_err(err)?).map_err(err)?;
    if spec["format"] != 1 {
        return Err("unsupported astra.json format".into());
    }
    spec["gui"]
        .as_bool()
        .ok_or_else(|| "expected boolean gui in astra.json".into())
}

pub fn test() -> Result<(), String> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(".").map_err(err)? {
        let file = entry.map_err(err)?;
        let name = file.file_name();
        let text = name.to_string_lossy();
        if text.starts_with("test_")
            && text.ends_with(".astra")
            && file.file_type().map_err(err)?.is_file()
        {
            paths.push(file.path());
        }
    }
    if paths.is_empty() {
        return Err("no test_*.astra files".into());
    }
    paths.sort();
    let exe = env::current_exe().map_err(err)?;
    let mut failed = 0;
    for path in &paths {
        let ok = Command::new(&exe)
            .arg("run")
            .arg(path)
            .status()
            .map_err(err)?
            .success();
        println!("{} {}", if ok { "PASS" } else { "FAIL" }, path.display());
        if !ok {
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} tests failed", paths.len()));
    }
    Ok(())
}

fn notices(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir(to).map_err(err)?;
    for item in fs::read_dir(from).map_err(err)? {
        let item = item.map_err(err)?;
        let dest = to.join(item.file_name());
        let kind = item.file_type().map_err(err)?;
        if kind.is_dir() {
            notices(&item.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(item.path(), dest).map_err(err)?;
        }
    }
    Ok(())
}

pub fn package(destination: &str) -> Result<(), String> {
    let gui = gui()?;
    packages::inspect(false)?;
    let source = fs::read_to_string("main.astra").map_err(err)?;
    let pages = astra_syntax::parse_pages(&source).map_err(err)?;
    let modules = super::load_modules(Path::new("main.astra"), &pages)?;
    let program = astra_compiler::compile_pages(pages, &modules, false).map_err(err)?;
    astra_bytecode::verify(&program).map_err(err)?;
    let bytes = astra_bytecode::encode(&program)?;
    let dest = Path::new(destination);
    fs::create_dir(dest).map_err(err)?;
    let exe = env::current_exe().map_err(err)?;
    let base = exe.parent().ok_or("missing runtime directory")?;
    let runtime = if cfg!(windows) { "astra.exe" } else { "astra" };
    fs::copy(&exe, dest.join(runtime)).map_err(err)?;
    fs::write(dest.join("main.astc"), bytes).map_err(err)?;
    let licenses = base.join("licenses");
    if licenses.is_dir() {
        let path = dest.canonicalize().map_err(err)?;
        if path.starts_with(licenses.canonicalize().map_err(err)?) {
            return Err("destination inside notices".into());
        }
        notices(&licenses, &dest.join("licenses"))?;
    } else {
        eprintln!("Development runtime: include third-party notices before distribution");
    }
    let flags = if gui { " --gui" } else { "" };
    #[cfg(windows)]
    fs::write(dest.join("Start.cmd"), format!("@echo off\r\ncd /d \"%~dp0\" || exit /b 1\r\n\"%~dp0astra.exe\" run main.astc{flags}\r\nif errorlevel 1 pause\r\n")).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dest.join("Start.command");
        fs::write(&path, format!("#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\nexec ./astra run main.astc{flags}\n")).map_err(err)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(err)?;
    }
    println!("{}: {runtime} run main.astc{flags}", dest.display());
    Ok(())
}
