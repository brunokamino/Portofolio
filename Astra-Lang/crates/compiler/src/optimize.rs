//! Local optimizations that preserve runtime failures and evaluation order.
use astra_bytecode::{Instruction, Op};
use astra_syntax::{Binary, Expr, ExprKind, Literal, Unary};

pub fn integer(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Literal(Literal::Int(n)) => Some(*n),
        ExprKind::Unary(Unary::Neg, v) => integer(v)?.checked_neg(),
        ExprKind::Binary(op, l, r) => {
            let a = integer(l)?;
            let b = integer(r)?;
            match op {
                Binary::Add => a.checked_add(b),
                Binary::Sub => a.checked_sub(b),
                Binary::Mul => a.checked_mul(b),
                _ => None,
            }
        }
        _ => None,
    }
}

// Exclude module code: REPL submissions must retain their previous prefix.
pub fn reachable(code: &mut Vec<Instruction>) {
    let mut live = vec![false; code.len()];
    let mut work = vec![0];
    while let Some(i) = work.pop() {
        if i >= code.len() || live[i] {
            continue;
        }
        live[i] = true;
        match code[i].op {
            Op::Return | Op::Raise | Op::Halt => continue,
            Op::Jump(to) => {
                work.push(to);
                continue;
            }
            Op::Try(to)
            | Op::JumpIfTrue(to)
            | Op::JumpIfFalse(to)
            | Op::ForGlobal(_, to)
            | Op::ForLocal(_, to) => work.push(to),
            _ => {}
        }
        work.push(i + 1);
    }
    let mut offsets = Vec::with_capacity(code.len());
    let mut count = 0;
    for &keep in &live {
        offsets.push(count);
        count += usize::from(keep);
    }
    let mut pos = 0;
    code.retain_mut(|inst| {
        let keep = live[pos];
        pos += 1;
        if keep {
            match &mut inst.op {
                Op::Jump(to)
                | Op::Try(to)
                | Op::JumpIfTrue(to)
                | Op::JumpIfFalse(to)
                | Op::ForGlobal(_, to)
                | Op::ForLocal(_, to) => *to = offsets[*to],
                _ => {}
            }
        }
        keep
    });
}
