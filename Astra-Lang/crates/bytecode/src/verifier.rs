//! Verify structural operands and stack heights before interpreting bytecode.
use crate::{Instruction, Location, Op, Program, Value};
use std::{collections::VecDeque, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationError {
    pub location: Location,
    pub message: String,
}
impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: invalid bytecode: {}",
            self.location.line, self.location.column, self.message
        )
    }
}
impl std::error::Error for VerificationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verified {
    pub max_stack: usize,
}

pub fn verify(program: &Program) -> Result<Verified, VerificationError> {
    let default_location = Location { line: 1, column: 1 };
    for value in &program.constants {
        let invalid = match value {
            Value::Float(v) if !v.is_finite() => Some("nonfinite float"),
            Value::Function(id) if *id >= program.functions.len() => {
                Some("invalid function constant")
            }
            Value::Range(range) if range.step == 0 => Some("invalid zero-step range constant"),
            Value::Class(id) if *id >= program.classes.len() => Some("invalid class constant"),
            Value::Connection(_)
            | Value::Reader(_)
            | Value::Decimal(_)
            | Value::Generator(_)
            | Value::Method { .. }
            | Value::Exception(..)
            | Value::Closure { .. }
            | Value::Module(_)
            | Value::Instance(_)
            | Value::ClassMethod { .. }
            | Value::BoundMethod { .. }
            | Value::Iterator(_)
            | Value::Tuple(_)
            | Value::Bytes(_)
            | Value::Set(_)
            | Value::Array(..)
            | Value::List(_)
            | Value::Dict(_) => Some("heap reference or iterator is not a valid constant"),
            _ => None,
        };
        if let Some(message) = invalid {
            return Err(VerificationError {
                location: default_location,
                message: message.into(),
            });
        }
    }
    for (id, class) in program.classes.iter().enumerate() {
        if class.parent.is_some_and(|p| p >= id) {
            return Err(VerificationError {
                location: default_location,
                message: "invalid class hierarchy".into(),
            });
        }

        class
            .validate_members(program, id)
            .map_err(|message| VerificationError {
                location: default_location,
                message,
            })?;
        let mut tagged = std::collections::HashSet::new();
        let mut owned = std::collections::HashSet::new();
        for (name, id) in &class.methods {
            if !owned.insert(*id) || !tagged.insert(name) {
                return Err(VerificationError {
                    location: default_location,
                    message: "duplicate method".into(),
                });
            }
        }
        let mut decorated = std::collections::HashSet::new();
        if class
            .statics
            .iter()
            .chain(&class.class_methods)
            .any(|id| !owned.contains(id) || !decorated.insert(*id))
        {
            return Err(VerificationError {
                location: default_location,
                message: "invalid method metadata".into(),
            });
        }
        for (name, id) in &class.methods {
            let is_static = class.statics.contains(id);
            if !program.functions.get(*id).is_some_and(|f| {
                (f.arity > 0 || is_static)
                    && (name != "__init__" || (!decorated.contains(id) && !f.generator))
            }) {
                return Err(VerificationError {
                    location: default_location,
                    message: "invalid method function".into(),
                });
            }
        }
    }
    for module in &program.modules {
        if !program
            .functions
            .get(module.init)
            .is_some_and(|f| !f.generator && f.arity == 0)
            || module
                .exports
                .iter()
                .any(|(_, slot)| *slot >= program.globals.len())
        {
            return Err(VerificationError {
                location: default_location,
                message: "invalid module metadata".into(),
            });
        }
    }
    let mut max_stack = verify_chunk(program, &program.code, None)?;
    for function in &program.functions {
        if (!function.generator && function.code.iter().any(|i| matches!(i.op, Op::Yield)))
            || (!function.parameter_types.is_empty()
                && function.parameter_types.len() != function.arity)
            || function.defaults.len() > function.arity
            || function.defaults.iter().any(|v| {
                !matches!(
                    v,
                    Value::Bool(_) | Value::None | Value::Str(_) | Value::Int(_) | Value::Float(_)
                )
            })
            || function.arity > function.locals.len()
        {
            return Err(VerificationError {
                location: function
                    .code
                    .first()
                    .map(|i| i.location)
                    .unwrap_or(default_location),
                message: "function arity exceeds local slot count".into(),
            });
        }
        max_stack = max_stack.max(verify_chunk(
            program,
            &function.code,
            Some(function.locals.len()),
        )?);
    }
    Ok(Verified { max_stack })
}

fn verify_chunk(
    program: &Program,
    code: &[Instruction],
    local_count: Option<usize>,
) -> Result<usize, VerificationError> {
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
            Op::Fixed(n) if n > 18 => Some("invalid fixed precision"),
            Op::Unpack(n) if !(2..=256).contains(&n) => Some("invalid binding count"),
            Op::Parallel(id)
                if local_count.is_some()
                    || !program
                        .functions
                        .get(id)
                        .is_some_and(|f| f.arity == 1 && !f.generator) =>
            {
                Some("invalid parallel function")
            }
            Op::CallKw(n, i)
                if !program
                    .keywords
                    .get(i)
                    .is_some_and(|k| !k.is_empty() && k.len() <= n) =>
            {
                Some("invalid keyword arguments")
            }
            Op::ForGlobal(slot, target)
                if slot >= program.globals.len() || target >= code.len() =>
            {
                Some("invalid global loop operand")
            }
            Op::ForLocal(slot, target)
                if !local_count.is_some_and(|size| slot < size) || target >= code.len() =>
            {
                Some("invalid local loop operand")
            }
            Op::IndexGlobals(a, b) if a >= program.globals.len() || b >= program.globals.len() => {
                Some("invalid indexed global slot")
            }
            Op::Yield if local_count.is_none() => Some("yield outside function"),
            Op::Closure(id, n)
                if !program
                    .functions
                    .get(id)
                    .is_some_and(|f| n <= f.locals.len().saturating_sub(f.arity)) =>
            {
                Some("invalid closure layout")
            }
            Op::Constant(i) if i >= program.constants.len() => Some("invalid constant index"),
            Op::CheckType(i) | Op::GetAttr(i) | Op::StoreAttr(i)
                if !matches!(program.constants.get(i), Some(Value::Str(_))) =>
            {
                Some("invalid attribute name operand")
            }
            Op::ImportModule(i) if i >= program.modules.len() => Some("invalid module index"),
            Op::LoadGlobal(i) | Op::StoreGlobal(i) if i >= program.globals.len() => {
                Some("invalid global index")
            }
            Op::Try(i) | Op::Jump(i) | Op::JumpIfFalse(i) | Op::JumpIfTrue(i)
                if i >= code.len() =>
            {
                Some("invalid jump target")
            }
            Op::LoadLocal(i) | Op::StoreLocal(i)
                if local_count.map_or(true, |count| i >= count) =>
            {
                Some("invalid local index")
            }
            Op::Return if local_count.is_none() => Some("return outside function chunk"),
            Op::Halt if local_count.is_some() => Some("Halt inside function chunk"),
            Op::CallKw(n, _) | Op::Call(n) | Op::DropBelowTop(n) if n == usize::MAX => {
                Some("operand count overflow")
            }
            Op::BuildDict(n) if n > usize::MAX / 2 => Some("dictionary operand count overflow"),
            _ => None,
        };
        if let Some(message) = message {
            return Err(VerificationError {
                location: instruction.location,
                message: message.to_owned(),
            });
        }
    }

    // Visit every reachable control-flow point once, checking all incoming heights.
    // The active Try instruction links to its parent via its own entry state.
    // This keeps nested handler verification linear without copying scope stacks.
    let mut states: Vec<Option<(usize, Option<usize>)>> = vec![None; code.len()];
    states[0] = Some((0, None));
    let mut work = VecDeque::from([0usize]);
    let mut max_stack = 0;
    while let Some(ip) = work.pop_front() {
        let instruction = code[ip];
        let (height, active) = states[ip].expect("queued instructions have a stack height");
        let fail = |message: &str| VerificationError {
            location: instruction.location,
            message: message.to_owned(),
        };
        // (number required, number removed, number added)
        let (required, pop, push) = match instruction.op {
            Op::IndexGlobals(..)
            | Op::Constant(_)
            | Op::LoadGlobal(_)
            | Op::LoadLocal(_)
            | Op::ImportModule(_) => (0, 0, 1),
            Op::Dup | Op::IsException(_) => (1, 0, 1),
            Op::DupPair => (2, 0, 2),
            Op::Unpack(n) => (1, 1, n),
            Op::Parallel(_) | Op::Recover => (1, 1, 0),
            Op::Rotate2 => (2, 2, 2),
            Op::Rotate3 => (3, 3, 3),
            Op::Slice => (4, 4, 1),
            Op::Format(n) | Op::Closure(_, n) => (n, n, 1),
            Op::ListPush => (3, 1, 0),
            Op::Yield => (1, 1, 0),
            Op::CheckType(_) | Op::GetAttr(_) => (1, 1, 1),
            Op::StoreAttr(_) => (2, 2, 0),
            Op::StoreGlobal(_) | Op::StoreLocal(_) | Op::Pop => (1, 1, 0),
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Pow
            | Op::Div
            | Op::FloorDiv
            | Op::Mod
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge => (2, 2, 1),
            Op::Fixed(_) | Op::Neg | Op::Pos | Op::Not => (1, 1, 1),
            Op::Print(n) => (n, n, 0),
            Op::ForGlobal(..) | Op::ForLocal(..) | Op::JumpIfFalse(_) | Op::JumpIfTrue(_) => {
                (1, 0, 0)
            }
            Op::CallKw(n, _) | Op::Call(n) | Op::DropBelowTop(n) => (n + 1, n + 1, 1),
            Op::GetIter => (1, 1, 1),
            Op::IterNext => (1, 0, 2),
            Op::BuildList(n) => (n, n, 1),
            Op::BuildDict(n) => (2 * n, 2 * n, 1),
            Op::GetIndex => (2, 2, 1),
            Op::StoreIndex => (3, 3, 0),
            Op::Raise | Op::Return => (1, 1, 0),
            Op::Try(_) | Op::EndTry | Op::Jump(_) | Op::Halt => (0, 0, 0),
        };
        if height < required {
            return Err(fail("stack underflow"));
        }
        let (floor, parent) = active
            .map(|id| states[id].expect("verified Try"))
            .unwrap_or((0, None));
        if height - pop < floor {
            return Err(fail("operand crosses protected stack boundary"));
        }
        if active.is_some() && matches!(instruction.op, Op::Halt | Op::Return) {
            return Err(fail("unclosed exception handler"));
        }
        let next_height = (height - pop)
            .checked_add(push)
            .ok_or_else(|| fail("stack height overflow"))?;
        max_stack = max_stack.max(height).max(next_height);
        let mut visit = |target: usize,
                         depth: usize,
                         handler: Option<usize>|
         -> Result<(), VerificationError> {
            if target >= code.len() {
                return Err(fail("control flow falls past end of program"));
            }
            match states[target] {
                Some((existing, _)) if existing != depth => {
                    return Err(fail("inconsistent stack height at control-flow join"));
                }
                Some((_, scope)) if scope != handler => {
                    return Err(fail("inconsistent exception handlers at control-flow join"));
                }
                Some(_) => {}
                None => {
                    states[target] = Some((depth, handler));
                    work.push_back(target);
                }
            }
            Ok(())
        };
        match instruction.op {
            Op::Halt => {
                if height != 0 {
                    return Err(fail("Halt requires an empty operand stack"));
                }
            }
            Op::Return => {
                if height != 1 {
                    return Err(fail("Return requires exactly one operand"));
                }
            }
            Op::Raise => {}
            Op::Try(target) => {
                let caught = height
                    .checked_add(1)
                    .ok_or_else(|| fail("handler stack overflow"))?;
                visit(target, caught, active)?;
                visit(ip + 1, height, Some(ip))?;
            }
            Op::EndTry => {
                if active.is_none() {
                    return Err(fail("no active exception handler"));
                }
                visit(ip + 1, height, parent)?;
            }
            Op::Jump(target) => visit(target, next_height, active)?,
            Op::ForGlobal(_, target)
            | Op::ForLocal(_, target)
            | Op::JumpIfFalse(target)
            | Op::JumpIfTrue(target) => {
                visit(target, next_height, active)?;
                visit(ip + 1, next_height, active)?;
            }
            _ => visit(ip + 1, next_height, active)?,
        }
    }
    Ok(max_stack)
}

// Shared by source compilation and deserialization. Validate indices before dereferencing.
impl crate::Class {
    pub fn validate_members(&self, program: &Program, index: usize) -> Result<(), String> {
        let extended = !self.rules.bases.is_empty() || !self.rules.order.is_empty();
        if extended
            && (self.rules.bases.first().copied() != self.parent
                || self.rules.bases.iter().any(|&i| i >= index)
                || self.rules.order.iter().any(|&i| i >= index)
                || crate::ClassRules::linearize(&program.classes, &self.rules.bases)?
                    != self.rules.order)
        {
            return Err("invalid class linearization".into());
        }
        if (self.rules.abstract_class && self.rules.sealed)
            || (!self.rules.abstract_class && !self.rules.required.is_empty())
        {
            return Err("invalid abstract class metadata".into());
        }
        for &i in &self.rules.bases {
            let base = &program.classes[i];
            for name in &base.rules.finals {
                let method =
                    |c: &crate::Class| c.methods.iter().find(|(n, _)| n == name).map(|m| m.1);
                if !self.rules.finals.contains(name) || method(self) != method(base) {
                    return Err("invalid final override".into());
                }
            }
        }
        if !self.variants.is_empty() {
            let mut seen = std::collections::HashSet::new();
            if self.interface
                || self.parent.is_some()
                || !self.methods.is_empty()
                || !self.contracts.is_empty()
                || !self.properties.is_empty()
                || !self.statics.is_empty()
                || !self.class_methods.is_empty()
                || self
                    .variants
                    .iter()
                    .any(|v| v.is_empty() || !seen.insert(v))
            {
                return Err("invalid enum declaration".into());
            }
        }
        if self.interface
            && (self.parent.is_some()
                || !self.contracts.is_empty()
                || !self.properties.is_empty()
                || !self.class_methods.is_empty()
                || !self.statics.is_empty())
        {
            return Err("invalid interface declaration".into());
        }
        if let Some(base) = self.parent {
            let p = program.classes.get(base).ok_or("invalid parent")?;
            if !p.variants.is_empty() {
                return Err("cannot extend enum".into());
            }
            if p.interface || !p.contracts.iter().all(|c| self.contracts.contains(c)) {
                return Err("invalid inherited interface".into());
            }
        }
        let mut seen = std::collections::HashSet::new();
        for prop in &self.properties {
            if !seen.insert(&prop.name)
                || prop.name == "__init__"
                || self.methods.iter().any(|(n, _)| n == &prop.name)
            {
                return Err("invalid property name".into());
            }
            for (id, arity) in [(Some(prop.get), 1), (prop.set, 2)] {
                if let Some(i) = id {
                    if !program.functions.get(i).is_some_and(|f| {
                        !f.generator
                            && f.arity == arity
                            && f.defaults.is_empty()
                            && f.locals.len() >= arity
                    }) {
                        return Err(format!("invalid accessor for {}", prop.name));
                    }
                }
            }
        }
        let mut required = std::collections::HashSet::new();
        for &id in self.contracts.iter().chain(&self.rules.order) {
            let contract = program
                .classes
                .get(id)
                .filter(|c| {
                    id < index && c.interface == self.contracts.contains(&id) && required.insert(id)
                })
                .ok_or("invalid interface reference")?;
            for (name, want) in &contract.methods {
                if !contract.interface && !contract.rules.required.contains(name) {
                    continue;
                }
                let message = || {
                    format!(
                        "{} must implement {}.{} with compatible parameters",
                        self.name, contract.name, name
                    )
                };
                let (_, got) = self
                    .methods
                    .iter()
                    .find(|(n, _)| n == name)
                    .ok_or_else(message)?;
                let a = program.functions.get(*want).ok_or_else(message)?;
                let b = program.functions.get(*got).ok_or_else(message)?;
                let compatible = |want: Option<&String>, actual: Option<&String>| {
                    want.map_or(true, |t| t == "Any" || actual == Some(t))
                };
                if !compatible(a.result_type.as_ref(), b.result_type.as_ref())
                    || a.parameter_types
                        .iter()
                        .enumerate()
                        .skip(1)
                        .any(|(i, want)| {
                            !compatible(
                                want.as_ref(),
                                b.parameter_types.get(i).and_then(Option::as_ref),
                            )
                        })
                    || self.class_methods.contains(got)
                    || self.statics.contains(got)
                    || b.generator
                    || a.arity != b.arity
                    || b.defaults.len() < a.defaults.len()
                    || a.locals.get(1..a.arity) != b.locals.get(1..b.arity)
                {
                    return Err(message());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Function;

    fn program(ops: &[Op]) -> Program {
        Program {
            keywords: vec![],
            constants: vec![Value::Int(1)],
            globals: vec!["x".into()],
            functions: Vec::new(),
            classes: Vec::new(),
            modules: Vec::new(),
            code: ops
                .iter()
                .copied()
                .map(|op| Instruction {
                    op,
                    location: Location { line: 1, column: 1 },
                })
                .collect(),
        }
    }
    #[test]
    fn checks_exception_edges_and_protected_operands() {
        for ops in [
            vec![Op::Constant(0), Op::ForGlobal(1, 2), Op::Pop, Op::Halt],
            vec![Op::Constant(0), Op::ForGlobal(0, 4), Op::Pop, Op::Halt],
            vec![Op::Constant(0), Op::ForLocal(0, 2), Op::Pop, Op::Halt],
            vec![Op::Try(9), Op::Halt],
            vec![Op::Raise],
            vec![Op::EndTry, Op::Halt],
            vec![Op::Try(2), Op::Halt, Op::Pop, Op::Halt],
            vec![Op::Constant(0), Op::Try(3), Op::Pop, Op::Print(2), Op::Halt],
            vec![Op::Try(2), Op::Constant(0), Op::Pop, Op::Halt],
        ] {
            assert!(verify(&program(&ops)).is_err(), "{ops:?}");
        }
    }
    #[test]
    fn validates_stack_and_reports_maximum() {
        let p = program(&[
            Op::Constant(0),
            Op::Constant(0),
            Op::Add,
            Op::Print(1),
            Op::Halt,
        ]);
        assert_eq!(verify(&p).unwrap().max_stack, 2);
    }
    #[test]
    fn rejects_bad_operands_and_stack() {
        for ops in [
            vec![],
            vec![Op::Constant(1), Op::Halt],
            vec![Op::LoadGlobal(1), Op::Halt],
            vec![Op::Jump(3)],
            vec![Op::Pop, Op::Halt],
            vec![Op::Print(usize::MAX), Op::Halt],
            vec![Op::Constant(0), Op::Halt],
            vec![Op::Constant(0), Op::Pop],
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
        assert!(verify(&program(&loop_ops))
            .unwrap_err()
            .message
            .contains("inconsistent stack"));
    }
    #[test]
    fn checks_function_metadata_and_chunk_context() {
        let mut p = program(&[Op::Halt]);
        p.functions.push(Function {
            parameter_types: vec![],
            result_type: None,
            generator: false,
            defaults: vec![],
            name: "f".into(),
            arity: 0,
            locals: Vec::new(),
            code: program(&[Op::Constant(0), Op::Return]).code,
        });
        p.constants.push(Value::Function(0));
        assert!(verify(&p).is_ok());
        p.functions[0].arity = 1;
        assert!(verify(&p).is_err());
        p.functions[0].arity = 0;
        p.functions[0].code = program(&[Op::LoadLocal(0), Op::Return]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code = program(&[Op::Halt]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code = program(&[Op::Constant(0), Op::Constant(0), Op::Return]).code;
        assert!(verify(&p).is_err());
        assert!(verify(&program(&[Op::Constant(0), Op::Return])).is_err());
        p.functions[0].code = program(&[Op::Constant(0), Op::Return]).code;
        p.constants.push(Value::Function(99));
        assert!(verify(&p).is_err());
    }
    #[test]
    fn iterator_and_return_cleanup_stack_effects() {
        let mut p = program(&[Op::Halt]);
        p.functions.push(Function {
            parameter_types: vec![],
            result_type: None,
            generator: false,
            defaults: vec![],
            name: "bad".into(),
            arity: 0,
            locals: vec![],
            code: program(&[
                Op::Constant(0),
                Op::GetIter,
                Op::IterNext,
                Op::Pop,
                Op::DropBelowTop(1),
                Op::Return,
            ])
            .code,
        });
        // Stack heights are valid; runtime still checks iterable types.
        assert!(verify(&p).is_ok());
        p.functions[0].code = program(&[Op::IterNext, Op::Return]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code =
            program(&[Op::Constant(0), Op::DropBelowTop(usize::MAX), Op::Return]).code;
        assert!(verify(&p).is_err());
    }
    #[test]
    fn rejects_invalid_collection_bytecode() {
        for ops in [
            vec![Op::BuildList(1), Op::Halt],
            vec![Op::BuildDict(usize::MAX), Op::Halt],
            vec![Op::Constant(0), Op::GetIndex, Op::Halt],
            vec![Op::Constant(0), Op::StoreIndex, Op::Halt],
        ] {
            assert!(verify(&program(&ops)).is_err(), "{ops:?}");
        }
        let mut p = program(&[Op::Halt]);
        p.constants.push(Value::List(0));
        assert!(verify(&p).is_err());
    }
    #[test]
    fn accepts_infinite_balanced_loop() {
        assert!(verify(&program(&[Op::Jump(0)])).is_ok());
    }
}
