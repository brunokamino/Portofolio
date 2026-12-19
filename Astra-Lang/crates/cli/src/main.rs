use astra_compiler::compile_with_modules;
use astra_syntax::{parse, Stmt, StmtKind};
use astra_vm::Vm;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use std::{env, fs, io, process::ExitCode};

const HELP: &str = "Astra 0.6.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--max-steps N] [--stats] [--allow-io] [--gui] [-- ARGS]\n  astra check FILE.astra\n  astra disassemble FILE.astra\n  astra --version\n  astra --help";

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astra: {error}");
            ExitCode::FAILURE
        }
    }
}
fn launch() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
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
    if args.len() < 2 || !matches!(args[0].as_str(), "run" | "check" | "disassemble") {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut budget = None;
    let mut stats = false;
    let mut allow_io = false;
    let mut gui = false;
    let mut argv = Vec::new();
    let mut i = 2;
    while i < args.len() {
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
            "--allow-io" => allow_io = true,
            "--gui" => gui = true,
            "--" => {
                argv = args[i + 1..].to_vec();
                break;
            }
            "--stats" if !stats => stats = true,
            _ => return Err(format!("invalid arguments\n{HELP}")),
        }
        i += 1;
    }
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let ast = parse(&source).map_err(|e| format!("{path}:{e}"))?;
    let modules = load_modules(Path::new(path), &ast)?;
    let program = compile_with_modules(&ast, &modules).map_err(|e| format!("{path}:{e}"))?;
    if command != "run" {
        astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "check" => println!("{path}: syntax and bytecode OK"),
        "disassemble" => print!("{}", program.disassemble()),
        "run" => {
            let mut vm = Vm::new(&program).with_host(allow_io, gui, argv);
            if let Some(limit) = budget {
                vm = vm.with_step_limit(limit);
            }
            let result = vm
                .run_with_stats(&mut io::stdout().lock())
                .map_err(|e| format!("{path}:{e}"))?;
            if stats {
                eprintln!("instructions={} allocations={} collections={} reclaimed={} live={} peak_live={} arena_slots={}",
                    result.instructions, result.heap.allocations, result.heap.collections,
                    result.heap.reclaimed, result.heap.live_objects, result.heap.peak_live_objects, result.heap.arena_slots);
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
            StmtKind::Try {
                body: then_body,
                handler: else_body,
                ..
            }
            | StmtKind::If {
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
        let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let body = parse(&source).map_err(|e| format!("{}:{e}", path.display()))?;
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
