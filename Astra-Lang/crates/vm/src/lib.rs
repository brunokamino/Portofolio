mod operations;

use astra_bytecode::{verify, Location, Op, Program, Value};
use std::{fmt, io::Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError { pub location: Location, pub message: String }
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for RuntimeError {}

pub struct Vm<'a> {
    program: &'a Program,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    ip: usize,
    remaining: Option<u64>,
}
impl<'a> Vm<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self { program, stack: Vec::new(), globals: vec![None; program.globals.len()], ip: 0, remaining: None }
    }
    pub fn with_step_limit(mut self, limit: u64) -> Self {
        self.remaining = Some(limit);
        self
    }
    pub fn run(mut self, output: &mut impl Write) -> Result<(), RuntimeError> {
        let verified = verify(self.program).map_err(|e| RuntimeError { location: e.location, message: format!("invalid bytecode: {}", e.message) })?;
        self.stack.reserve(verified.max_stack);
        let mut location = Location { line: 1, column: 1 };
        loop {
            let instruction = *self.program.code.get(self.ip).ok_or_else(|| RuntimeError { location, message: "instruction pointer out of bounds".to_owned() })?;
            location = instruction.location;
            let fail = |message: &str| RuntimeError { location, message: message.to_owned() };
            if let Some(remaining) = &mut self.remaining {
                if *remaining == 0 { return Err(fail("VM step limit exceeded")); }
                *remaining -= 1;
            }
            self.ip += 1;
            match instruction.op {
                Op::Halt => return Ok(()),
                Op::Constant(i) => {
                    let v = self.program.constants.get(i).ok_or_else(|| fail("invalid constant index"))?;
                    self.stack.push(v.clone());
                }
                Op::LoadGlobal(i) => {
                    let slot = self.globals.get(i).ok_or_else(|| fail("invalid global index"))?;
                    let name = self.program.globals.get(i).ok_or_else(|| fail("invalid global name"))?;
                    self.stack.push(slot.clone().ok_or_else(|| fail(&format!("undefined name '{name}'")))?);
                }
                Op::StoreGlobal(i) => {
                    let value = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    *self.globals.get_mut(i).ok_or_else(|| fail("invalid global index"))? = Some(value);
                }
                Op::Pop => { self.stack.pop().ok_or_else(|| fail("stack underflow"))?; }
                Op::Jump(i) => self.ip = check_jump(i, self.program, location)?,
                Op::JumpIfFalse(i) | Op::JumpIfTrue(i) => {
                    let truth = self.stack.last().ok_or_else(|| fail("stack underflow"))?.truthy();
                    if truth == matches!(instruction.op, Op::JumpIfTrue(_)) {
                        self.ip = check_jump(i, self.program, location)?;
                    }
                }
                Op::Print(count) => {
                    let first = self.stack.len().checked_sub(count).ok_or_else(|| fail("stack underflow"))?;
                    for (index, value) in self.stack[first..].iter().enumerate() {
                        if index > 0 { write!(output, " ").map_err(|e| fail(&e.to_string()))?; }
                        write!(output, "{value}").map_err(|e| fail(&e.to_string()))?;
                    }
                    writeln!(output).map_err(|e| fail(&e.to_string()))?;
                    self.stack.truncate(first);
                }
                Op::Neg | Op::Pos | Op::Not => {
                    let value = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    self.stack.push(operations::unary(instruction.op, value).map_err(|e| fail(&e))?);
                }
                _ => {
                    let right = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    let left = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    self.stack.push(operations::binary(instruction.op, left, right).map_err(|e| fail(&e))?);
                }
            }
        }
    }
}
fn check_jump(target: usize, program: &Program, location: Location) -> Result<usize, RuntimeError> {
    if target < program.code.len() { Ok(target) } else {
        Err(RuntimeError { location, message: "invalid jump target".to_owned() })
    }
}
