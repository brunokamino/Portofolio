mod batch;
mod developer;
mod lsp;
mod packages;
mod project;
use astra_syntax::{parse, Stmt, StmtKind};
use astra_vm::Vm;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use std::{env, fs, io, process::ExitCode};

const HELP: &str = "Astra 0.12.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--types] [--max-steps N] [--max-objects N] [--max-array-bytes N] [--stats] [--no-specialize] [--generational] [--jit (feature jit)] [--allow-io] [--allow-db] [--allow-net] [--max-file-bytes N] [--gui] [-- ARGS]\n  astra run|build|check FILE.astra --stream\n  astra batch [--workers 1..4] [--stats] FILE...\n  astra emit-kernel FILE.astra\n  astra build FILE.astra [--types]\n  astra check FILE.astra [--types]\n  astra disassemble FILE.astra\n  astra repl | lsp | fmt FILE | debug FILE | profile FILE\n  astra new NAME [--gui]\n  astra add vendor/NAME.astra | update NAME | remove NAME | list | verify\n  astra install [NAME | NAME==X.Y.Z | vendor/NAME.astra]\n  astra run | check | build | test | package FOLDER\n  astra --version\n  astra --help";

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
    let mut args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "__astra_worker_v1" => return batch::worker().map_err(|e| e.to_string()),
        [cmd, jobs @ ..] if cmd == "batch" => return batch::run(jobs),
        [cmd, name] if cmd == "new" => return project::new(name, false),
        [cmd, name, flag] if cmd == "new" && flag == "--gui" => return project::new(name, true),
        [cmd, path] if cmd == "add" => return packages::add(path),
        [cmd, name] if cmd == "remove" || cmd == "update" => {
            return packages::change(name, cmd == "remove")
        }
        [cmd] if cmd == "list" || cmd == "verify" => return packages::inspect(cmd == "list"),
        [cmd] if cmd == "test" => return project::test(),
        [cmd, destination] if cmd == "package" => return project::package(destination),
        [cmd] if matches!(cmd.as_str(), "run" | "check" | "build") => {
            let gui = project::gui()?;
            let run = cmd == "run";
            args.push("main.astra".into());
            if gui && run {
                args.push("--gui".into());
            }
        }
        _ => {}
    }
    match args.as_slice() {
        [cmd] if cmd == "repl" => return developer::repl(),
        [cmd] if cmd == "lsp" => return lsp::serve().map_err(|e| e.to_string()),
        [cmd] if cmd == "install" => return packages::restore(),
        [cmd, file] if cmd == "install" && file.ends_with(".astra") => {
            return packages::install(file)
        }
        [cmd, spec] if cmd == "install" => return packages::registry::install(spec, false),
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
            "debug" | "profile" | "emit-kernel" | "build" | "run" | "check" | "disassemble"
        )
    {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut typed = false;
    let mut stream = false;
    let mut budget = None;
    let mut heap_limit = None;
    let mut array_limit = None;
    let mut stats = false;
    #[cfg(feature = "jit")]
    let mut jit = false;
    let mut nursery = false;
    let mut specialize = true;
    let (mut net, mut db, mut max_file) = (false, false, None);
    let mut allow_io = false;
    let mut gui = false;
    let mut argv = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--stream" && !stream && matches!(command.as_str(), "check" | "build" | "run")
        {
            if path.ends_with(".astc") {
                return Err("--stream requires .astra source".into());
            }
            stream = true;
            i += 1;
            continue;
        }
        if args[i] == "--types" && !typed && matches!(command.as_str(), "check" | "build" | "run") {
            if path.ends_with(".astc") {
                return Err("--types requires .astra source".into());
            }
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
            #[cfg(feature = "jit")]
            "--jit" => jit = true,
            "--generational" => nursery = true,
            "--no-specialize" => specialize = false,
            _ => return Err(format!("invalid arguments\n{HELP}")),
        }
        i += 1;
    }
    let program = if path.ends_with(".astc") {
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
    } else if stream {
        stream_source(path, typed, true)?
    } else {
        let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let pages = astra_syntax::parse_pages(&source).map_err(|e| report(path, &source, e))?;
        drop(source);
        let modules = load_modules(Path::new(path), &pages)?;
        astra_compiler::compile_pages(pages, &modules, typed).map_err(|e| format!("{path}:{e}"))?
    };
    if command != "run" {
        astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "emit-kernel" => print!("{}", astra_vm::aot::emit(&program)?),
        "build" => {
            if !path.ends_with(".astra") {
                return Err("build requires .astra source".into());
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
                .with_specialization(specialize)
                .with_host(allow_io, gui, argv)
                .with_services(net, db, max_file);
            #[cfg(feature = "jit")]
            {
                vm = vm.with_jit(jit);
            }
            if nursery {
                vm = vm.with_generational_gc();
            }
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
                if nursery {
                    eprintln!("minor_collections={}", result.heap.minor_collections);
                }
                #[cfg(feature = "jit")]
                eprintln!("jit_iterations={}", result.jit_iterations);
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
fn load_modules(entry: &Path, pages: &[Vec<Stmt>]) -> Result<BTreeMap<String, Vec<Stmt>>, String> {
    let mut pending = BTreeSet::new();
    for page in pages {
        collect_imports(page, &mut pending);
    }
    resolve_modules(entry, pending, 1)
}

fn stream_source(
    path: &str,
    typed: bool,
    parallel: bool,
) -> Result<astra_bytecode::Program, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    // Both forms of module import require the literal keyword. False
    // positives in strings or comments only trigger the discovery pass.
    if !source.contains("import") {
        return astra_compiler::compile_stream(&source, &BTreeMap::new(), typed)
            .map_err(|e| report(path, &source, e));
    }
    let mut names = BTreeSet::new();
    astra_syntax::visit_pages(&source, |page| {
        collect_imports(page, &mut names);
        Ok(())
    })
    .map_err(|e| report(path, &source, e))?;
    let width = if parallel {
        std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4)
    } else {
        1
    };
    let modules = resolve_modules(Path::new(path), names, width)?;
    astra_compiler::compile_stream(&source, &modules, typed).map_err(|e| format!("{path}:{e}"))
}

fn resolve_modules(
    entry: &Path,
    mut pending: BTreeSet<String>,
    width: usize,
) -> Result<BTreeMap<String, Vec<Stmt>>, String> {
    let base = entry.parent().unwrap_or_else(|| Path::new("."));
    let mut loaded = BTreeMap::new();
    // Parse independent inputs concurrently but commit them in the same
    // sorted order as the serial resolver, including transitive imports.
    let mut ready = BTreeMap::new();
    while let Some(name) = pending.pop_first() {
        if loaded.contains_key(&name) || astra_bytecode::NativeModule::from_name(&name).is_some() {
            continue;
        }
        if loaded.len() >= 128 {
            return Err("module count limit exceeded".into());
        }
        if width > 1 && ready.is_empty() && !pending.is_empty() {
            let inputs = std::iter::once(&name).chain(pending.iter()).filter(|key| {
                !loaded.contains_key(*key) && astra_bytecode::NativeModule::from_name(key).is_none()
            });
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for key in inputs.take(width.min(128 - loaded.len())) {
                    let task = std::thread::Builder::new()
                        .spawn_scoped(scope, move || read_module(base, key));
                    if let Ok(job) = task {
                        handles.push((key, job));
                    }
                }
                for (key, job) in handles {
                    let result = job
                        .join()
                        .unwrap_or_else(|_| Err("module parser failed".into()));
                    ready.insert(key.clone(), result);
                }
            });
        }
        let body = ready
            .remove(&name)
            .unwrap_or_else(|| read_module(base, &name))?;
        collect_imports(&body, &mut pending);
        loaded.insert(name, body);
    }
    Ok(loaded)
}

fn read_module(base: &Path, name: &str) -> Result<Vec<Stmt>, String> {
    let stem = base.join(name.split('.').collect::<std::path::PathBuf>());
    let path = if stem.is_dir() {
        stem.join("__init__.astra")
    } else {
        stem.with_extension("astra")
    };
    let source = if name == "astraui" {
        include_str!("../stdlib/astra_ui.astra").to_owned()
    } else if name == "astra.mvc" {
        include_str!("../stdlib/mvc.astra").to_owned()
    } else if name == "astra.dao" {
        include_str!("../stdlib/dao.astra").to_owned()
    } else if name == "astra.orm" {
        include_str!("../stdlib/orm.astra").to_owned()
    } else if name == "astra.data" {
        include_str!("../stdlib/data.astra").to_owned()
    } else if name == "astra.objects" {
        include_str!("../stdlib/objects.astra").to_owned()
    } else if path.exists() {
        fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        packages::load(base, name)?
    };
    parse(&source).map_err(|e| report(&path.to_string_lossy(), &source, e))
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
            std::slice::from_ref(&ast),
        )
        .unwrap();
        assert!(modules.is_empty());
        assert!(astra_compiler::compile_with_modules(&ast, &modules).is_ok());
    }

    #[test]
    fn module_frontends_keep_serial_order_and_errors() {
        let root = std::env::temp_dir().join(format!("astra-imports-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let main = root.join("main.astra");
        let load = |width| {
            let names = BTreeSet::from(["alpha".into(), "zulu".into()]);
            resolve_modules(&main, names, width)
        };
        fs::write(root.join("alpha.astra"), "import middle\nx = 1").unwrap();
        fs::write(root.join("middle.astra"), "m = 2").unwrap();
        fs::write(root.join("zulu.astra"), "z = 3").unwrap();
        let serial = load(1).unwrap();
        assert_eq!(serial.len(), 3);
        assert_eq!(serial, load(4).unwrap());
        fs::write(root.join("middle.astra"), "m = (").unwrap();
        fs::write(root.join("zulu.astra"), "z = (").unwrap();
        assert_eq!(load(1).unwrap_err(), load(4).unwrap_err());
        fs::remove_dir_all(root).unwrap();
    }
}
