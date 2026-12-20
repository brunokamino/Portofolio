//! Lower short, pure integer expressions to a bounded register file.
//! The stack below is used only while compiling, never per invocation.
use astra_bytecode::{Function, Op, Program, Value};

pub const SIZE: usize = 20;

pub enum Step {
    Literal(i64),
    Binary(Op, usize, usize),
}

pub struct Plan {
    pub arity: usize,
    pub steps: Vec<Step>,
    pub result: usize,
}

impl Plan {
    pub fn lower(f: &Function, p: &Program) -> Option<Self> {
        if !(2..=4).contains(&f.arity)
            || f.generator
            || !f.defaults.is_empty()
            || !f.parameter_types.is_empty()
            || f.result_type.is_some()
            || f.code.len() > 16
        {
            return None;
        }
        let (last, body) = f.code.split_last()?;
        if last.op != Op::Return {
            return None;
        }
        let mut stack = Vec::new();
        let mut steps = Vec::new();
        for ins in body {
            let next = f.arity + steps.len();
            match ins.op {
                Op::LoadLocal(i) if i < f.arity => {
                    stack.push(i);
                    continue;
                }
                Op::Constant(k) => {
                    let Value::Int(n) = *p.constants.get(k)? else {
                        return None;
                    };
                    steps.push(Step::Literal(n));
                }
                op @ (Op::Add | Op::Sub | Op::Mul | Op::Mod) => {
                    let rhs = stack.pop()?;
                    let lhs = stack.pop()?;
                    steps.push(Step::Binary(op, lhs, rhs));
                }
                _ => return None,
            }
            stack.push(next);
        }
        if stack.len() != 1 || f.arity + steps.len() > SIZE {
            return None;
        }
        Some(Self {
            arity: f.arity,
            steps,
            result: stack[0],
        })
    }
}
