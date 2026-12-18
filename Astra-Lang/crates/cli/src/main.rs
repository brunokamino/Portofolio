use std::{env, fs, io, process::ExitCode};
use astra_compiler::compile;
use astra_syntax::parse;
use astra_vm::Vm;

const HELP: &str = "Astra 0.4.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--max-steps N] [--stats]\n  astra check FILE.astra\n  astra disassemble FILE.astra\n  astra --version\n  astra --help";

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
        [] => { println!("{HELP}"); return Ok(()); }
        [flag] if flag == "--help" || flag == "-h" => { println!("{HELP}"); return Ok(()); }
        [flag] if flag == "--version" || flag == "-V" => { println!("astra {}", env!("CARGO_PKG_VERSION")); return Ok(()); }
        _ => {}
    }
    if args.len() < 2 || !matches!(args[0].as_str(), "run" | "check" | "disassemble") {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut budget = None;
    let mut stats = false;
    let mut i = 2;
    while i < args.len() {
        if command != "run" { return Err(format!("invalid arguments\n{HELP}")); }
        match args[i].as_str() {
            "--max-steps" if budget.is_none() => {
                i += 1;
                budget = Some(args.get(i).ok_or_else(|| "missing step limit".to_string())?
                    .parse::<u64>().map_err(|_| "invalid step limit".to_string())?);
            }
            "--stats" if !stats => stats = true,
            _ => return Err(format!("invalid arguments\n{HELP}")),
        }
        i += 1;
    }
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let ast = parse(&source).map_err(|e| format!("{path}:{e}"))?;
    let program = compile(&ast).map_err(|e| format!("{path}:{e}"))?;
    if command != "run" {
        astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "check" => println!("{path}: syntax and bytecode OK"),
        "disassemble" => print!("{}", program.disassemble()),
        "run" => {
            let mut vm = Vm::new(&program);
            if let Some(limit) = budget { vm = vm.with_step_limit(limit); }
            let result = vm.run_with_stats(&mut io::stdout().lock()).map_err(|e| format!("{path}:{e}"))?;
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
