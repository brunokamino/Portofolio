//! Emit a standalone checked integer function. No user text enters Rust source.
use super::{
    registers::{Plan, Step},
    Op, Program,
};
use std::fmt::Write;

pub fn emit(p: &Program) -> Result<String, String> {
    astra_bytecode::verify(p).map_err(|_| "invalid bytecode")?;
    let [f] = p.functions.as_slice() else {
        return Err("expected one pure function".into());
    };
    let plan = Plan::lower(f, p).ok_or("unsupported function")?;
    let mut src = String::from("fn main() -> Result<(), Box<dyn std::error::Error>> {\nlet mut args = std::env::args().skip(1);\n");
    for i in 0..plan.arity {
        writeln!(
            src,
            "let r{i}: i64 = args.next().ok_or(\"missing integer\")?.parse()?;"
        )
        .unwrap();
    }
    src.push_str("if args.next().is_some() { return Err(\"too many arguments\".into()); }\n");
    for (i, step) in plan.steps.iter().enumerate() {
        let dst = plan.arity + i;
        match step {
            Step::Literal(n) => writeln!(src, "let r{dst}: i64 = {n};").unwrap(),
            Step::Binary(op, x, y) => {
                let name = match op {
                    Op::Add => "checked_add",
                    Op::Sub => "checked_sub",
                    Op::Mul => "checked_mul",
                    _ => return Err("unsupported AOT operator".into()),
                };
                writeln!(
                    src,
                    "let r{dst} = r{x}.{name}(r{y}).ok_or(\"integer overflow\")?;"
                )
                .unwrap();
            }
        }
    }
    writeln!(src, "println!(\"{{}}\", r{}); Ok(()) }}", plan.result).unwrap();
    Ok(src)
}
