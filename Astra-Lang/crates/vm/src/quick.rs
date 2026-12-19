//! Per-execution specialization for verified straight-line bytecode.
//! Misses leave the failing instruction untouched for the ordinary dispatcher.
use super::*;
use astra_bytecode::{Instruction, IteratorValue};

// Plans are indexed by the resolved function, never by spelling or receiver.
// Only exact verified bytecode without user callbacks is eligible.
#[derive(Clone, Copy)]
enum Method {
    Read(usize),
    Arithmetic(usize, Op, bool),
    Init(usize),
}
fn plan(f: &astra_bytecode::Function, p: &Program) -> Option<Method> {
    use Op::*;
    if f.generator
        || !f.defaults.is_empty()
        || !f.parameter_types.is_empty()
        || f.result_type.is_some()
        || f.code.len() > 9
    {
        return None;
    }
    let mut ops = [Return; 9];
    for (slot, ins) in ops.iter_mut().zip(&f.code) {
        *slot = ins.op;
    }
    match (f.arity, &ops[..f.code.len()]) {
        (1, [LoadLocal(0), GetAttr(k), Return]) => Some(Method::Read(*k)),
        (2, [LoadLocal(0), GetAttr(k), LoadLocal(1), op @ (Add | Sub | Mul | Mod), Return]) => {
            Some(Method::Arithmetic(*k, *op, false))
        }
        (
            2,
            [LoadLocal(0), GetAttr(k), LoadLocal(1), op @ (Add | Sub | Mul | Mod), LoadLocal(0), StoreAttr(w), LoadLocal(0), GetAttr(r), Return],
        ) if k == w && k == r => Some(Method::Arithmetic(*k, *op, true)),
        (2, [LoadLocal(1), LoadLocal(0), StoreAttr(k), Constant(c), Return])
            if matches!(p.constants[*c], Value::None) =>
        {
            Some(Method::Init(*k))
        }
        _ => None,
    }
}
#[derive(Default)]
pub(super) struct Cache {
    // Only offsets and integer expressions, never live heap handles.
    fields: Vec<Option<usize>>,
    functions: Vec<Option<Vec<(Op, i64)>>>,
    plans: Vec<Option<Method>>,
    pub hits: u64,
}
fn calc(op: Op, a: i64, b: i64) -> Option<i64> {
    match op {
        Op::Add => a.checked_add(b),
        Op::Sub => a.checked_sub(b),
        Op::Mul => a.checked_mul(b),
        Op::Mod if a >= 0 && b > 0 => Some(a % b),
        _ => None,
    }
}
// Fuse d[k] = d[k] op literal only for the same global receiver and key.
// Unsupported operations and overflow fall back to the source-level dispatcher.
#[inline]
fn writeback(
    tail: &[Instruction],
    constants: &[Value],
    receiver: usize,
    key: usize,
    slot: &Value,
) -> Option<i64> {
    let Value::Int(lhs) = slot else { return None };
    let ops = tail.get(..5)?;
    let (Op::Constant(rhs), Op::LoadGlobal(dst), Op::Constant(key2), Op::StoreIndex) =
        (ops[0].op, ops[2].op, ops[3].op, ops[4].op)
    else {
        return None;
    };
    if dst != receiver || key2 != key {
        return None;
    }
    let Value::Int(n) = constants[rhs] else {
        return None;
    };
    calc(ops[1].op, *lhs, n)
}

impl Cache {
    pub fn warm(p: &Program) -> Self {
        let functions = p
            .functions
            .iter()
            .take(1024)
            .map(|f| {
                if f.generator || f.arity != 1 || f.code.len() > 16 {
                    return None;
                }
                let [Instruction {
                    op: Op::LoadLocal(0),
                    ..
                }, ops @ .., Instruction { op: Op::Return, .. }] = &f.code[..]
                else {
                    return None;
                };
                if ops.len() % 2 != 0 {
                    return None;
                }
                ops.chunks_exact(2)
                    .map(|pair| {
                        let Op::Constant(k) = pair[0].op else {
                            return None;
                        };
                        let Value::Int(n) = p.constants[k] else {
                            return None;
                        };
                        let op = pair[1].op;
                        matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Mod).then_some((op, n))
                    })
                    .collect()
            })
            .collect();
        Self {
            fields: vec![None; p.constants.len().min(2048)],
            functions,
            plans: if p.classes.is_empty() {
                vec![]
            } else {
                p.functions.iter().take(1024).map(|f| plan(f, p)).collect()
            },
            hits: 0,
        }
    }

    pub fn init_field(&self, id: usize) -> Option<usize> {
        match self.plans.get(id)? {
            Some(Method::Init(k)) => Some(*k),
            _ => None,
        }
    }
    // No heap allocation, frame transfer or observable host work inside a batch.
    // A bounded batch returns regularly to the ordinary VM safe point.
    #[inline(never)]
    pub fn batch(
        &mut self,
        vm: &mut Vm<'_>,
        instructions: &mut u64,
        methods: &[Option<(usize, usize)>],
    ) {
        let can_call = vm.frames.len() <= vm.call_limit;
        let frame = vm.frames.last_mut().unwrap();
        let code = frame
            .function
            .map_or(&vm.program.code, |i| &vm.program.functions[i].code);
        let stack = &mut vm.stack;
        let mut ip = frame.ip;
        let mut cost = 0u64;
        for _ in 0..512 {
            let len = stack.len();
            let op = code[ip].op;
            match op {
                Op::LoadGlobal(i) => {
                    let Some(v) = &vm.globals[i] else { break };
                    // Fold a chain of checked integer operations before materializing
                    // the result. On a miss, resume at the first unconsumed opcode.
                    if let Value::Int(n) = v {
                        let mut acc = *n;
                        let start = ip;
                        while ip - start < 16 {
                            let Some(Instruction {
                                op: Op::Constant(k),
                                ..
                            }) = code.get(ip + 1)
                            else {
                                break;
                            };
                            let Value::Int(rhs) = vm.program.constants[*k] else {
                                break;
                            };
                            let Some(next) = calc(code[ip + 2].op, acc, rhs) else {
                                break;
                            };
                            acc = next;
                            ip += 2;
                        }
                        cost += (ip - start) as u64;
                        stack.push(Value::Int(acc));
                    } else if let Value::List(id) = v {
                        if let [Instruction {
                            op: Op::LoadGlobal(b),
                            ..
                        }, Instruction {
                            op: Op::StoreIndex, ..
                        }, ..] = &code[ip + 1..]
                        {
                            if let Some(Value::Int(i)) = &vm.globals[*b] {
                                if let Some(slot) = usize::try_from(*i)
                                    .ok()
                                    .and_then(|i| vm.heap.list_mut(*id).ok()?.get_mut(i))
                                {
                                    *slot = stack.pop().unwrap();
                                    cost += 3;
                                    ip += 3;
                                    continue;
                                }
                            }
                        }
                        stack.push(v.clone());
                    } else if let Value::Dict(id) = v {
                        if let [Instruction {
                            op: Op::Constant(k),
                            ..
                        }, next, ..] = &code[ip + 1..]
                        {
                            if let (Value::Str(key), Some(cache)) =
                                (&vm.program.constants[*k], self.fields.get_mut(*k))
                            {
                                if matches!(next.op, Op::GetIndex | Op::StoreIndex) {
                                    let Some(slot) = vm.heap.cached_entry(*id, key, cache) else {
                                        break;
                                    };
                                    if next.op == Op::GetIndex {
                                        if let Some(n) = writeback(
                                            &code[ip + 3..],
                                            &vm.program.constants,
                                            i,
                                            *k,
                                            slot,
                                        ) {
                                            *slot = Value::Int(n);
                                            cost += 8;
                                            ip += 8;
                                            continue;
                                        }
                                        stack.push(slot.clone())
                                    } else {
                                        *slot = stack.pop().unwrap();
                                    }
                                    cost += 3;
                                    ip += 3;
                                    continue;
                                }
                            }
                        }
                        stack.push(v.clone());
                    } else if let (Value::Instance(id), Op::GetAttr(k)) = (v, code[ip + 1].op) {
                        if vm.guarded_writes.get(k) == Some(&true) {
                            break;
                        }
                        let Ok((class, field)) = vm.heap.instance_attr(*id, vm.field_keys[k])
                        else {
                            break;
                        };
                        // Resolve the current receiver on every hit, including shadowing fields.
                        if let Some(value) = field {
                            stack.push(value);
                        } else {
                            let Some(Some((owner, function))) = methods.get(k) else {
                                break;
                            };
                            if *owner != class {
                                break;
                            }
                            stack.push(vm.program.classes[class].bind(class, *id, *function));
                        }
                        ip += 2;
                        cost += 2;
                        continue;
                    } else {
                        stack.push(v.clone());
                    }
                }
                Op::LoadLocal(i) => {
                    let Some(v) = &frame.locals[i] else { break };
                    if let (Value::Instance(id), Op::GetAttr(k)) = (v, code[ip + 1].op) {
                        if let Ok((_, Some(value))) = vm.heap.instance_attr(*id, vm.field_keys[k]) {
                            stack.push(value);
                            ip += 2;
                            cost += 2;
                            continue;
                        }
                    }
                    stack.push(v.clone());
                }
                Op::StoreGlobal(i) => vm.globals[i] = stack.pop(),
                Op::StoreLocal(i) => frame.locals[i] = stack.pop(),
                Op::Constant(k) => {
                    let Value::Int(v) = vm.program.constants[k] else {
                        break;
                    };
                    if let Some(Value::Int(x)) = stack.last_mut() {
                        if let Some(n) = calc(code[ip + 1].op, *x, v) {
                            *x = n;
                            ip += 2;
                            cost += 2;
                            continue;
                        }
                    }
                    stack.push(Value::Int(v))
                }
                Op::Add | Op::Mul | Op::Sub | Op::Mod => {
                    let (Value::Int(x), Value::Int(y)) = (&stack[len - 2], &stack[len - 1]) else {
                        break;
                    };
                    let Some(n) = calc(op, *x, *y) else { break };
                    if let Op::StoreGlobal(slot) = code[ip + 1].op {
                        stack.truncate(len - 2);
                        vm.globals[slot] = Some(Value::Int(n));
                        ip += 2;
                        cost += 2;
                        continue;
                    }
                    stack.pop();
                    stack[len - 2] = Value::Int(n);
                }
                Op::IndexGlobals(a, b) => {
                    let (Some(Value::List(id)), Some(Value::Int(i))) =
                        (&vm.globals[a], &vm.globals[b])
                    else {
                        break;
                    };
                    let Some(value) = vm
                        .heap
                        .list(*id)
                        .ok()
                        .and_then(|v| v.get(usize::try_from(*i).ok()?))
                    else {
                        break;
                    };
                    stack.push(value.clone());
                }
                Op::StoreIndex => {
                    let (Value::List(id), Value::Int(i)) = (&stack[len - 2], &stack[len - 1])
                    else {
                        break;
                    };
                    let Some(slot) = vm
                        .heap
                        .list_mut(*id)
                        .ok()
                        .and_then(|v| v.get_mut(usize::try_from(*i).ok()?))
                    else {
                        break;
                    };
                    stack.truncate(len - 2);
                    *slot = stack.pop().unwrap();
                }
                Op::GetAttr(k) => {
                    let (Some(Value::Instance(id)), Value::Str(_)) =
                        (stack.last(), &vm.program.constants[k])
                    else {
                        break;
                    };
                    let Ok((class, field)) = vm.heap.instance_attr(*id, vm.field_keys[k]) else {
                        break;
                    };
                    // Never reuse a bound receiver. Per-instance attributes shadow methods.
                    stack[len - 1] = if let Some(value) = field {
                        value
                    } else {
                        let Some(Some((owner, function))) = methods.get(k) else {
                            break;
                        };
                        if *owner != class {
                            break;
                        }
                        vm.program.classes[class].bind(class, *id, *function)
                    };
                }
                Op::StoreAttr(k) => {
                    let (Some(Value::Instance(id)), Value::Str(_)) =
                        (stack.last(), &vm.program.constants[k])
                    else {
                        break;
                    };
                    let id = *id;
                    if vm.guarded_writes.get(k) == Some(&true) {
                        break;
                    }
                    stack.pop();
                    vm.heap
                        .set_instance_attr(id, vm.field_keys[k], stack.pop().unwrap())
                        .expect("live instance");
                }
                Op::Call(argc @ (0 | 1))
                    if can_call && matches!(stack[len - argc - 1], Value::BoundMethod { .. }) =>
                {
                    let first = len - argc - 1;
                    let Value::BoundMethod { receiver, function } = stack[first] else {
                        unreachable!()
                    };
                    let (k, action) = match (argc, self.plans.get(function)) {
                        (0, Some(Some(Method::Read(k)))) => (*k, None),
                        (1, Some(Some(Method::Arithmetic(k, op, update)))) => {
                            (*k, Some((*op, *update)))
                        }
                        _ => break,
                    };
                    if vm.guarded_writes.get(k) == Some(&true) {
                        break;
                    }
                    let key = vm.field_keys[k];
                    let Ok((_, Some(field))) = vm.heap.instance_attr(receiver, key) else {
                        break;
                    };
                    let result = if let Some((op, update)) = action {
                        let (Value::Int(a), Value::Int(b)) = (field, &stack[first + 1]) else {
                            break;
                        };
                        let Some(n) = calc(op, a, *b) else {
                            break;
                        };
                        // All guards have passed. A miss must never repeat a write.
                        if update {
                            vm.heap
                                .set_instance_attr(receiver, key, Value::Int(n))
                                .expect("live instance");
                        }
                        stack.pop();
                        Value::Int(n)
                    } else {
                        field
                    };
                    stack[first] = result;
                    cost += vm.program.functions[function].code.len() as u64;
                }
                Op::Call(1) if can_call => {
                    let (Value::Function(id), Value::Int(x)) = (&stack[len - 2], &stack[len - 1])
                    else {
                        break;
                    };
                    let Some(Some(ops)) = self.functions.get(*id) else {
                        break;
                    };
                    let Some(n) = ops.iter().try_fold(*x, |v, &(op, b)| calc(op, v, b)) else {
                        break;
                    };
                    cost += vm.program.functions[*id].code.len() as u64;
                    stack.pop();
                    stack[len - 2] = Value::Int(n);
                }
                Op::ForGlobal(slot, exit) | Op::ForLocal(slot, exit) => {
                    let Some(Value::Iterator(IteratorValue::Range(it))) = stack.last_mut() else {
                        break;
                    };
                    if let Some(v) = it.next_item() {
                        if matches!(op, Op::ForGlobal(..)) {
                            vm.globals[slot] = Some(Value::Int(v))
                        } else {
                            frame.locals[slot] = Some(Value::Int(v))
                        }
                    } else {
                        ip = exit;
                        cost += 1;
                        break;
                    }
                }
                Op::Jump(to) => {
                    ip = to;
                    cost += 1;
                    continue;
                }
                _ => break,
            }
            cost += 1;
            ip += 1;
        }
        frame.ip = ip;
        self.hits += cost;
        *instructions = instructions.saturating_add(cost);
    }
}
