use astra_bytecode::Program;
use astra_syntax::{lex, parse, Kind, StmtKind};
use astra_vm::{Session, Vm};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, IsTerminal, Write},
};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn repl() -> Result<(), String> {
    let mut history = Vec::new();
    let mut session = Session::default();
    let mut block = String::new();
    loop {
        if io::stdin().is_terminal() {
            print!("{}", if block.is_empty() { ">>> " } else { "... " });
            io::stdout().flush().map_err(err)?;
        }
        let mut line = String::new();
        let eof = io::stdin().read_line(&mut line).map_err(err)? == 0;
        if block.is_empty() && (eof || line.trim() == ":quit") {
            break;
        }
        if block.is_empty() && line.trim() == ":reset" {
            history.clear();
            session = Session::default();
            continue;
        }
        block.push_str(&line);
        if !eof && astra_syntax::needs_more_input(&block, line.trim().is_empty()) {
            continue;
        }
        let source = std::mem::take(&mut block);
        let mut stmts = match parse(&source) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        if stmts.is_empty() {
            continue;
        }
        if let [stmt] = stmts.as_mut_slice() {
            if let StmtKind::Expr(expr) = &stmt.kind {
                stmt.kind = StmtKind::Print(vec![expr.clone()]);
            }
        }
        let before = history.len();
        history.extend(stmts);
        match astra_compiler::compile(&history) {
            Ok(p) => {
                if let Err(e) = session.submit(p, &mut io::stdout().lock()) {
                    eprintln!("{e}");
                    session = Session::default();
                    history.clear();
                }
            }
            Err(e) => {
                history.truncate(before);
                eprintln!("{e}");
            }
        }
    }
    Ok(())
}
pub fn formatted(s: &str) -> Result<String, String> {
    parse(s).map_err(err)?;
    let tokens = lex(s).map_err(err)?;
    let mut levels = vec![0usize; s.lines().count() + 1];
    let mut depth = 0;
    let mut brackets = 0usize;
    let mut previous = None;
    let mut continued = false;
    for t in &tokens {
        match t.kind {
            Kind::Indent => depth += 1,
            Kind::Dedent => depth -= 1,
            Kind::Eof => {}
            Kind::Newline => {
                previous = None;
                continued = false;
            }
            _ => {
                let line = t.span.line;
                let close = matches!(t.kind, Kind::RBrace | Kind::RBracket | Kind::RParen);
                if previous != Some(line) {
                    if previous.is_some() && brackets == 0 {
                        continued = true;
                    }
                    levels[line] = depth + usize::from(continued) + brackets - usize::from(close);
                    previous = Some(line);
                }
                if close {
                    brackets -= 1;
                } else if matches!(t.kind, Kind::LBrace | Kind::LBracket | Kind::LParen) {
                    brackets += 1;
                }
            }
        }
    }
    let mut out = String::new();
    for (i, line) in s.lines().enumerate() {
        let t = line.trim_end_matches([' ', '\t', '\r']);
        if t.trim_start().starts_with('#') {
            out.push_str(t);
        } else if !t.is_empty() {
            out.push_str(&"    ".repeat(levels[i + 1]));
            out.push_str(t.trim_start_matches(' '));
        }
        out.push('\n');
    }
    // Preserve the project's newline convention on Windows checkouts.
    if s.contains("\r\n") && s.matches('\n').count() == s.matches("\r\n").count() {
        out = out.replace('\n', "\r\n");
    }
    let after = lex(&out).map_err(err)?;
    if tokens
        .iter()
        .map(|t| &t.kind)
        .ne(after.iter().map(|t| &t.kind))
    {
        return Err("formatting would change tokens".into());
    }
    Ok(out)
}
pub fn format_file(path: &str) -> Result<(), String> {
    if !path.ends_with(".astra") {
        return Err("fmt expects .astra".into());
    }
    let source = fs::read_to_string(path).map_err(err)?;
    let result = formatted(&source)?;
    if source != result {
        fs::write(path, result).map_err(err)?;
    }
    Ok(())
}
pub fn observe(program: &Program, debug: bool) -> Result<(), String> {
    let mut counts = BTreeMap::new();
    let mut stop = Some(0usize);
    let result = Vm::new(program)
        .run_observed(&mut io::stdout().lock(), |loc, op, depth, stack| {
            if !debug {
                *counts.entry((depth, loc.line)).or_insert(0u64) += 1;
                return Ok(());
            }
            if stop.is_some_and(|l| l == 0 || l == loc.line) {
                eprintln!("line {} depth {} {op:?} stack={stack:?}", loc.line, depth);
                loop {
                    eprint!("[s]tep [c]ontinue [b LINE] [q]uit > ");
                    let mut line = String::new();
                    io::stdin().read_line(&mut line).map_err(err)?;
                    match line.split_whitespace().collect::<Vec<_>>().as_slice() {
                        ["q"] => return Err("debug session stopped".into()),
                        ["c"] | [] => stop = None,
                        ["s"] => stop = Some(0),
                        ["b", n] => stop = Some(n.parse().map_err(err)?),
                        _ => continue,
                    }
                    break;
                }
            }
            Ok(())
        })
        .map_err(err)?;
    if !debug {
        let mut rows = counts.into_iter().collect::<Vec<_>>();
        rows.sort_by_key(|x| std::cmp::Reverse(x.1));
        eprintln!(
            "instructions={} peak_objects={}",
            result.instructions, result.heap.peak_live_objects
        );
        for ((d, l), n) in rows.iter().take(10) {
            eprintln!("depth={d} line={l} instructions={n}");
        }
    }
    Ok(())
}
