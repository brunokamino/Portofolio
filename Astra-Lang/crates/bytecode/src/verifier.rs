//! Verify structural operands and stack heights before interpreting bytecode.
use crate::{Location, Op, Program};
use std::{collections::VecDeque, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationError {
    pub location: Location,
    pub message: String,
}
impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: invalid bytecode: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for VerificationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verified {
    pub max_stack: usize,
}

pub fn verify(program: &Program) -> Result<Verified, VerificationError> {
    let code = &program.code;
    if code.is_empty() {
        return Err(VerificationError {
            location: Location { line: 1, column: 1 },
            message: "empty program".to_owned(),
        });
    }
    // Check operand ranges even for unreachable instructions.
    for instruction in code {
        let op = instruction.op;
        let message = match op {
            Op::Constant(i) if i >= program.constants.len() => Some("invalid constant index"),
            Op::LoadGlobal(i) | Op::StoreGlobal(i) if i >= program.globals.len() => Some("invalid global index"),
            Op::Jump(i) | Op::JumpIfFalse(i) | Op::JumpIfTrue(i) if i >= code.len() => Some("invalid jump target"),
            _ => None,
        };
        if let Some(message) = message {
            return Err(VerificationError { location: instruction.location, message: message.to_owned() });
        }
    }

    // Visit every reachable control-flow point once, checking all incoming heights.
    let mut heights = vec![None; code.len()];
    heights[0] = Some(0usize);
    let mut work = VecDeque::from([0usize]);
    let mut max_stack = 0;
    while let Some(ip) = work.pop_front() {
        let instruction = code[ip];
        let height = heights[ip].expect("queued instructions have a stack height");
        let fail = |message: &str| VerificationError { location: instruction.location, message: message.to_owned() };
        // (number required, number removed, number added)
        let (required, pop, push) = match instruction.op {
            Op::Constant(_) | Op::LoadGlobal(_) => (0, 0, 1),
            Op::StoreGlobal(_) | Op::Pop => (1, 1, 0),
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod
                | Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => (2, 2, 1),
            Op::Neg | Op::Pos | Op::Not => (1, 1, 1),
            Op::Print(n) => (n, n, 0),
            Op::JumpIfFalse(_) | Op::JumpIfTrue(_) => (1, 0, 0),
            Op::Jump(_) | Op::Halt => (0, 0, 0),
        };
        if height < required { return Err(fail("stack underflow")); }
        let next_height = (height - pop).checked_add(push).ok_or_else(|| fail("stack height overflow"))?;
        max_stack = max_stack.max(height).max(next_height);
        let mut visit = |target: usize| -> Result<(), VerificationError> {
            if target >= code.len() { return Err(fail("control flow falls past end of program")); }
            match heights[target] {
                Some(existing) if existing != next_height => {
                    return Err(fail("inconsistent stack height at control-flow join"));
                }
                Some(_) => {}
                None => { heights[target] = Some(next_height); work.push_back(target); }
            }
            Ok(())
        };
        match instruction.op {
            Op::Halt => {
                if height != 0 { return Err(fail("Halt requires an empty operand stack")); }
            }
            Op::Jump(target) => visit(target)?,
            Op::JumpIfFalse(target) | Op::JumpIfTrue(target) => {
                visit(target)?;
                visit(ip + 1)?;
            }
            _ => visit(ip + 1)?,
        }
    }
    Ok(Verified { max_stack })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Instruction, Value};

    fn program(ops: &[Op]) -> Program {
        Program {
            constants: vec![Value::Int(1)],
            globals: vec!["x".into()],
            code: ops.iter().copied().map(|op| Instruction { op, location: Location { line: 1, column: 1 } }).collect(),
        }
    }
    #[test]
    fn validates_stack_and_reports_maximum() {
        let p = program(&[Op::Constant(0), Op::Constant(0), Op::Add, Op::Print(1), Op::Halt]);
        assert_eq!(verify(&p).unwrap().max_stack, 2);
    }
    #[test]
    fn rejects_bad_operands_and_stack() {
        for ops in [
            vec![], vec![Op::Constant(1), Op::Halt], vec![Op::LoadGlobal(1), Op::Halt],
            vec![Op::Jump(3)], vec![Op::Pop, Op::Halt], vec![Op::Print(usize::MAX), Op::Halt],
            vec![Op::Constant(0), Op::Halt], vec![Op::Constant(0), Op::Pop],
            vec![Op::Halt, Op::Constant(1)],
        ] {
            assert!(verify(&program(&ops)).is_err(), "{ops:?}");
        }
    }
    #[test]
    fn rejects_inconsistent_join_and_growing_loop() {
        let join = [Op::Constant(0), Op::JumpIfFalse(3), Op::Pop, Op::Halt];
        assert!(verify(&program(&join)).is_err());
        let loop_ops = [Op::Constant(0), Op::Jump(0)];
        assert!(verify(&program(&loop_ops)).unwrap_err().message.contains("inconsistent stack"));
    }
    #[test]
    fn accepts_infinite_balanced_loop() {
        assert!(verify(&program(&[Op::Jump(0)])).is_ok());
    }
}
