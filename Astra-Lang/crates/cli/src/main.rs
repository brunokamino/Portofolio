mod developer;
mod lsp;
mod packages;
mod project;
use astra_compiler::compile_with_modules;
use astra_syntax::{parse, Stmt, StmtKind};
use astra_vm::Vm;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use std::{env, fs, io, process::ExitCode};

const HELP: &str = "Astra 0.12.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--types] [--max-steps N] [--max-objects N] [--max-array-bytes N] [--stats] [--no-specialize] [--allow-io] [--allow-db] [--allow-net] [--max-file-bytes N] [--gui] [-- ARGS]\n  astra build FILE.astra [--types]\n  astra check FILE.astra [--types]\n  astra disassemble FILE.astra\n  astra repl | lsp | fmt FILE | debug FILE | profile FILE\n  astra pad --python ABSOLUTE_PATH [--allow-db]\n  astra new DIR | test | add vendor/NAME.astra | update\n  astra build [FILE.astra] --release [--exe]\n  astra run FILE.astra --python ABSOLUTE_PATH [--allow-io] [--allow-db] [--gui]\n  astra install [vendor/NAME.astra]\n  astra --version\n  astra --help";

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astra: {error}");
            ExitCode::FAILURE
        }
    }
}
fn report(path: &str, source: &str, d: astra_syntax::Diagnostic) -> String {
    let Some(line) = source.lines().nth(d.span.line.saturating_sub(1)) else {
        return format!("{path}:{d}");
    };
    let col = d.span.column.saturating_sub(1);
    let start = col.saturating_sub(72);
    let excerpt = line.chars().skip(start).take(144).collect::<String>();
    format!("{path}:{d}\n  {excerpt}\n  {}^", " ".repeat(col - start))
}
fn launch() -> Result<(), String> {
    let embedded = project::embedded().map_err(|e| e.to_string())?;
    let mut args: Vec<String> = env::args().skip(1).collect();
    let pad = embedded.is_none() && args.first().is_some_and(|s| s == "pad");
    if pad {
        args.splice(
            0..1,
            ["run", "pad.astra", "--gui", "--allow-io"].map(String::from),
        );
    }
    if embedded.is_some() {
        args.insert(0, "embedded.astc".into());
        args.insert(0, "run".into());
    } else if args.first().map(String::as_str) == Some("build")
        && args.get(1).map_or(true, |s| s.starts_with("--"))
    {
        args.insert(1, "main.astra".into());
    }
    match args.as_slice() {
        [cmd, dir] if cmd == "new" => return project::new(dir).map_err(|e| e.to_string()),
        [cmd] if cmd == "test" => return project::test(),
        [cmd] if cmd == "update" => return packages::update(),
        [cmd, path] if cmd == "add" => return packages::install(path),
        [cmd] if cmd == "repl" => return developer::repl(),
        [cmd] if cmd == "lsp" => return lsp::serve().map_err(|e| e.to_string()),
        [cmd] if cmd == "install" => return packages::restore(),
        [cmd, file] if cmd == "install" => return packages::install(file),
        [cmd, file] if cmd == "fmt" => return developer::format_file(file),
        [] => {
            println!("{HELP}");
            return Ok(());
        }
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        [flag] if flag == "--version" || flag == "-V" => {
            println!("astra {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    if args.len() < 2
        || !matches!(
            args[0].as_str(),
            "debug" | "profile" | "build" | "run" | "check" | "disassemble"
        )
    {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut typed = false;
    let mut bundle = false;
    let mut python = None;
    let mut budget = None;
    let mut heap_limit = None;
    let mut array_limit = None;
    let mut stats = false;
    let mut specialize = true;
    let (mut net, mut db, mut max_file) = (false, false, None);
    let mut allow_io = false;
    let mut gui = false;
    let mut argv = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--types" && !typed && matches!(command.as_str(), "check" | "build" | "run") {
            if path.ends_with(".astc") {
                return Err("--types requires .astra source".into());
            }
            typed = true;
            i += 1;
            continue;
        }
        if command == "build" && matches!(args[i].as_str(), "--exe" | "--release") {
            bundle |= args[i] == "--exe";
            typed = true;
            i += 1;
            continue;
        }
        if command != "run" {
            return Err(format!("invalid arguments\n{HELP}"));
        }
        match args[i].as_str() {
            "--max-steps" if budget.is_none() => {
                i += 1;
                budget = Some(
                    args.get(i)
                        .ok_or_else(|| "missing step limit".to_string())?
                        .parse::<u64>()
                        .map_err(|_| "invalid step limit".to_string())?,
                );
            }
            "--max-array-bytes" if array_limit.is_none() => {
                i += 1;
                array_limit = Some(
                    args.get(i)
                        .ok_or("missing array byte limit")?
                        .parse::<usize>()
                        .map_err(|_| "invalid array byte limit")?,
                );
            }
            "--max-objects" if heap_limit.is_none() => {
                i += 1;
                heap_limit = Some(
                    args.get(i)
                        .ok_or("missing object limit")?
                        .parse::<usize>()
                        .map_err(|_| "invalid object limit")?,
                );
            }
            "--allow-db" => db = true,
            "--python" if python.is_none() => {
                i += 1;
                let bin = args.get(i).ok_or("expected interpreter path")?;
                if !Path::new(bin).is_absolute() {
                    return Err("expected absolute interpreter path".into());
                }
                python = Some(bin.clone());
            }
            "--allow-net" => net = true,
            "--max-file-bytes" if max_file.is_none() => {
                i += 1;
                max_file = Some(
                    args.get(i)
                        .and_then(|x| x.parse::<usize>().ok())
                        .filter(|x| (1..=268435456).contains(x))
                        .ok_or("expected --max-file-bytes 1..268435456")?,
                );
            }
            "--allow-io" => allow_io = true,
            "--gui" => gui = true,
            "--" => {
                argv = args[i + 1..].to_vec();
                break;
            }
            "--stats" if !stats => stats = true,
            "--no-specialize" => specialize = false,
            _ => return Err(format!("invalid arguments\n{HELP}")),
        }
        i += 1;
    }
    let program = if let Some(bytes) = embedded {
        astra_bytecode::decode(&bytes)?
    } else if path.ends_with(".astc") {
        use std::io::Read;
        if command == "build" {
            return Err("expected .astra source".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| {
                f.take(astra_bytecode::MAX_IMAGE as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .map_err(|e| e.to_string())?;
        astra_bytecode::decode(&bytes)?
    } else {
        let source = if pad {
            include_str!("../apps/pad.astra").to_owned()
        } else {
            fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?
        };
        let ast = parse(&source).map_err(|e| report(path, &source, e))?;
        let modules = load_modules(Path::new(path), &ast)?;
        if typed {
            astra_compiler::compile_mode(&ast, &modules, true)
        } else {
            compile_with_modules(&ast, &modules)
        }
        .map_err(|e| format!("{path}:{e}"))?
    };
    if command != "run" {
        astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "build" => {
            if !path.ends_with(".astra") {
                return Err("build requires .astra source".into());
            }
            if bundle {
                return project::bundle(Path::new(path), &astra_bytecode::encode(&program)?)
                    .map_err(|e| e.to_string());
            }
            let target = Path::new(path).with_extension("astc");
            fs::write(&target, astra_bytecode::encode(&program)?).map_err(|e| e.to_string())?;
            println!("{}", target.display());
        }
        "debug" | "profile" => developer::observe(&program, command == "debug")?,
        "check" => println!("{path}: syntax and bytecode OK"),
        "disassemble" => print!("{}", program.disassemble()),
        "run" => {
            let mut vm = Vm::new(&program)
                .with_python(python)
                .with_specialization(specialize)
                .with_host(allow_io, gui, argv)
                .with_services(net, db, max_file);
            if let Some(n) = array_limit {
                vm = vm.with_array_limit(n);
            }
            if let Some(n) = heap_limit {
                vm = vm.with_object_limit(n);
            }
            if let Some(limit) = budget {
                vm = vm.with_step_limit(limit);
            }
            let result = vm
                .run_with_stats(&mut io::stdout().lock())
                .map_err(|e| format!("{path}:{e}"))?;
            if stats {
                eprintln!("instructions={} allocations={} collections={} reclaimed={} live={} peak_live={} arena_slots={} specialized={} array_bytes={} peak_array_bytes={}",
                    result.instructions, result.heap.allocations, result.heap.collections,
                    result.heap.reclaimed, result.heap.live_objects, result.heap.peak_live_objects, result.heap.arena_slots,result.specialized,result.heap.array_bytes,result.heap.peak_array_bytes);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn collect_imports(body: &[Stmt], names: &mut BTreeSet<String>) {
    for stmt in body {
        match &stmt.kind {
            StmtKind::Import { module, .. } => {
                names.insert(module.clone());
            }
            StmtKind::Match(_, cases) => {
                for (_, block) in cases {
                    collect_imports(block, names);
                }
            }
            StmtKind::Finally { body, cleanup } => {
                collect_imports(body, names);
                collect_imports(cleanup, names);
            }
            StmtKind::Try { body, handlers } => {
                collect_imports(body, names);
                for h in handlers {
                    collect_imports(&h.body, names);
                }
            }
            StmtKind::If {
                then_body,
                else_body,
                ..
            } => {
                collect_imports(then_body, names);
                collect_imports(else_body, names);
            }
            StmtKind::With { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Def { body, .. }
            | StmtKind::Parallel(_, _, body)
            | StmtKind::Class { body, .. } => collect_imports(body, names),
            _ => {}
        }
    }
}
fn load_modules(entry: &Path, ast: &[Stmt]) -> Result<BTreeMap<String, Vec<Stmt>>, String> {
    let base = entry.parent().unwrap_or_else(|| Path::new("."));
    let mut pending = BTreeSet::new();
    let mut loaded = BTreeMap::new();
    collect_imports(ast, &mut pending);
    while let Some(name) = pending.iter().next().cloned() {
        pending.remove(&name);
        if loaded.contains_key(&name) || astra_bytecode::NativeModule::from_name(&name).is_some() {
            continue;
        }
        if loaded.len() >= 128 {
            return Err("module count limit exceeded".into());
        }
        let stem = base.join(name.split('.').collect::<std::path::PathBuf>());
        let path = if stem.is_dir() {
            stem.join("__init__.astra")
        } else {
            stem.with_extension("astra")
        };
        let source = if name == "astra.mvc" {
            include_str!("../stdlib/mvc.astra").to_owned()
        } else if name == "astra.dao" {
            include_str!("../stdlib/dao.astra").to_owned()
        } else if name == "astra.orm" {
            include_str!("../stdlib/orm.astra").to_owned()
        } else if name == "astra.data" {
            include_str!("../stdlib/data.astra").to_owned()
        } else if name == "astra.objects" {
            include_str!("../stdlib/objects.astra").to_owned()
        } else if let Some(source) = project::library(&name) {
            source.to_owned()
        } else if path.exists() {
            fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
        } else {
            packages::load(base, &name)?
        };
        let body = parse(&source).map_err(|e| report(&path.to_string_lossy(), &source, e))?;
        collect_imports(&body, &mut pending);
        loaded.insert(name, body);
    }
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_imports_never_require_sibling_files() {
        let ast = parse("import math\nimport statistics\nimport random\nimport time\nimport json")
            .unwrap();
        let modules = load_modules(
            Path::new("missing_native_module_test_dir/entry.astra"),
            &ast,
        )
        .unwrap();
        assert!(modules.is_empty());
        assert!(compile_with_modules(&ast, &modules).is_ok());
    }
}
