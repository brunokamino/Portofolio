//! Per-execution specialization for verified straight-line bytecode.
//! Misses leave the failing instruction untouched for the ordinary dispatcher.
mod batches;
use super::*;
use astra_bytecode::{Instruction, IteratorValue};

// Plans are indexed by the resolved function, never by spelling or receiver.
// Only exact verified bytecode without user callbacks is eligible.
#[derive(Clone, Copy)]
enum Method {
    Read(usize),
    Computed(usize, Op, i64),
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
        (1, [LoadLocal(0), GetAttr(k), Constant(c), op @ (Add | Sub | Mul | Mod), Return]) => {
            let Value::Int(rhs) = p.constants[*c] else {
                return None;
            };
            Some(Method::Computed(*k, *op, rhs))
        }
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
    site: Option<Site>,
    registers: Vec<std::sync::OnceLock<Option<registers::Plan>>>,
    scratch: [i64; registers::SIZE],
    #[cfg(feature = "jit")]
    pub engine: jit::Engine,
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

// Reduce a verified, straight-line range loop without constructing stack
// temporaries on every iteration. Never cross a call, branch or heap access.
// Keep the current item unconsumed on overflow or an unsupported remainder.
struct RangePlan {
    index: usize,
    dst: usize,
    combine: Op,
    terms: [(Op, i64); 4],
    count: usize,
}

type Site = (Option<usize>, usize, Option<RangePlan>);

fn lower_range(code: &[Instruction], ip: usize, constants: &[Value]) -> Option<RangePlan> {
    use Op::*;
    let local = matches!(code[ip].op, ForLocal(..));
    let (ForLocal(index, _) | ForGlobal(index, _)) = code[ip].op else {
        return None;
    };
    let load = |op| match op {
        LoadLocal(i) if local => Some(i),
        LoadGlobal(i) if !local => Some(i),
        _ => None,
    };
    let body = &code[ip + 1..];
    let dst = body.first().and_then(|ins| load(ins.op))?;
    if dst == index || body.get(1).and_then(|ins| load(ins.op)) != Some(index) {
        return None;
    }
    let mut terms = [(Add, 0i64); 4];
    let mut count = 0;
    let mut tail = &body[2..];
    while let [value, op, rest @ ..] = tail {
        let Constant(k) = value.op else { break };
        let Value::Int(rhs) = constants[k] else {
            return None;
        };
        if count == terms.len() || !matches!(op.op, Add | Sub | Mul | Mod) {
            return None;
        }
        terms[count] = (op.op, rhs);
        count += 1;
        tail = rest;
    }
    let [combine, store, jump, ..] = tail else {
        return None;
    };
    let target = if local {
        StoreLocal(dst)
    } else {
        StoreGlobal(dst)
    };
    if !matches!(combine.op, Add | Sub) || store.op != target || jump.op != Jump(ip) {
        return None;
    }
    Some(RangePlan {
        index,
        dst,
        combine: combine.op,
        terms,
        count,
    })
}

// For consecutive nonnegative inputs compute one remainder per batch.
// Any overflow discards the speculative batch and replays the checked path.
fn consecutive(
    iter: &mut astra_bytecode::RangeIterator,
    mut total: i64,
    terms: &[(Op, i64)],
    combine: Op,
) -> Option<(u64, i64, i64)> {
    use Op::*;
    let start = iter.next?;
    if iter.range.step != 1 || start < 0 || start >= iter.range.stop {
        return None;
    }
    let (m, scale, bias) = match terms {
        [(Mod, m)] => (*m, 1, 0),
        [(Mod, m), (Mul, k)] => (*m, *k, 0),
        [(Mod, m), (Mul, k), (Add, b)] => (*m, *k, *b),
        [(Mod, m), (Mul, k), (Sub, b)] => (*m, *k, b.checked_neg()?),
        _ => return None,
    };
    if m <= 0 {
        return None;
    }
    let n = (iter.range.stop - start).min(128);
    // The affine term reaches its extrema at the endpoints. Bound the
    // absolute movement of every partial sum before omitting inner checks.
    let endpoint = (m - 1).checked_mul(scale)?.checked_add(bias)?;
    let bound = endpoint.checked_abs()?.max(bias.checked_abs()?);
    let movement = bound.checked_mul(n)?;
    total.checked_add(movement)?;
    total.checked_sub(movement)?;
    let mut r = start % m;
    let mut left = n;
    // Split at remainder wrap points so the inner loop has no data-dependent
    // branch. Tiny periods use the original counter instead.
    while left > 0 {
        let width = if m < 8 { left } else { left.min(m - r) };
        for _ in 0..width {
            let v = r.wrapping_mul(scale).wrapping_add(bias);
            total = if combine == Add {
                total.wrapping_add(v)
            } else {
                total.wrapping_sub(v)
            };
            r += 1;
            if m < 8 && r == m {
                r = 0;
            }
        }
        left -= width;
        r = 0;
    }
    iter.next = Some(start + n);
    Some((n as u64, start + n - 1, total))
}

fn reduce_range(
    plan: &RangePlan,
    slots: &mut [Option<Value>],
    iter: &mut astra_bytecode::RangeIterator,
) -> u64 {
    let &RangePlan {
        index,
        dst,
        combine,
        ref terms,
        count,
    } = plan;
    let Some(Value::Int(mut total)) = slots[dst] else {
        return 0;
    };
    let cost = 6 + 2 * count as u64;
    if let Some((n, last, sum)) = consecutive(iter, total, &terms[..count], combine) {
        slots[index] = Some(Value::Int(last));
        slots[dst] = Some(Value::Int(sum));
        return n * cost;
    }
    let mut completed = 0;
    let mut last = 0;
    let mut cursor = *iter;
    for _ in 0..128 {
        let Some(i) = cursor.next_item() else { break };
        let Some(n) = terms[..count]
            .iter()
            .try_fold(i, |v, &(op, rhs)| calc(op, v, rhs))
            .and_then(|v| calc(combine, total, v))
        else {
            break;
        };
        total = n;
        last = i;
        *iter = cursor;
        completed += 1;
    }
    if completed != 0 {
        slots[index] = Some(Value::Int(last));
        slots[dst] = Some(Value::Int(total));
    }
    completed * cost
}

// Consume a checked arithmetic result directly into a global only when both
// following instructions match. On a miss the call still completes once.
#[inline]
fn store_result(
    tail: &[Instruction],
    stack: &mut Vec<Value>,
    first: usize,
    globals: &mut [Option<Value>],
    result: i64,
) -> bool {
    let [op, store, ..] = tail else {
        return false;
    };
    let Op::StoreGlobal(dst) = store.op else {
        return false;
    };
    let Some(Value::Int(lhs)) = stack[..first].last() else {
        return false;
    };
    let Some(value) = calc(op.op, *lhs, result) else {
        return false;
    };
    globals[dst] = Some(Value::Int(value));
    stack.truncate(first - 1);
    true
}

fn float_eval(plan: &registers::Plan, args: &[Value]) -> Option<f64> {
    if args.len() != plan.arity {
        return None;
    }
    let mut regs = [0.0; registers::SIZE];
    for (slot, arg) in regs.iter_mut().zip(args) {
        let Value::Float(x) = arg else { return None };
        *slot = *x;
    }
    for (i, step) in plan.steps.iter().enumerate() {
        let registers::Step::Binary(op, x, y) = *step else {
            return None;
        };
        let z = match op {
            Op::Add => regs[x] + regs[y],
            Op::Sub => regs[x] - regs[y],
            Op::Mul => regs[x] * regs[y],
            _ => return None,
        };
        if !z.is_finite() {
            return None;
        }
        regs[args.len() + i] = z;
    }
    Some(regs[plan.result])
}

fn evaluate(plan: &registers::Plan, args: &[Value], regs: &mut [i64]) -> Option<i64> {
    if plan.arity != args.len() {
        return None;
    }
    for (dst, arg) in regs.iter_mut().zip(args) {
        let Value::Int(n) = arg else { return None };
        *dst = *n;
    }
    for (i, step) in plan.steps.iter().enumerate() {
        regs[plan.arity + i] = match *step {
            registers::Step::Literal(n) => n,
            registers::Step::Binary(op, x, y) => calc(op, regs[x], regs[y])?,
        };
    }
    Some(regs[plan.result])
}

impl Cache {
    pub fn warm(p: &Program) -> Self {
        let functions = p
            .functions
            .iter()
            .take(1024)
            .map(|f| {
                if f.generator
                    || f.arity != 1
                    || f.code.len() > 16
                    || !f.parameter_types.is_empty()
                    || f.result_type.is_some()
                    || !f.defaults.is_empty()
                {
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
            site: None,
            scratch: [0; registers::SIZE],
            registers: p
                .functions
                .iter()
                .take(1024)
                .map(|_| std::sync::OnceLock::new())
                .collect(),
            plans: if p.classes.is_empty() {
                vec![]
            } else {
                p.functions.iter().take(1024).map(|f| plan(f, p)).collect()
            },
            #[cfg(feature = "jit")]
            engine: jit::Engine::default(),
            hits: 0,
        }
    }

    pub fn init_field(&self, id: usize) -> Option<usize> {
        match self.plans.get(id)? {
            Some(Method::Init(k)) => Some(*k),
            _ => None,
        }
    }
    // Native compilation and plan creation may allocate host memory. No user callbacks.
    // A bounded batch returns regularly to the ordinary VM safe point.
    #[inline(never)]
    pub fn batch(&mut self, vm: &mut Vm<'_>, instructions: &mut u64, methods: &[MethodCache]) {
        let can_call = vm.frames.len() <= vm.call_limit;
        let frame = vm.frames.last_mut().unwrap();
        let code = frame
            .function
            .map_or(&vm.program.code, |i| &vm.program.functions[i].code);
        let stack = &mut vm.stack;
        // Resolve fields and methods in one heap lookup, even for local receivers.
        // Guarded names may require a property getter in the ordinary dispatcher.
        let read_attr = |heap: &Heap, id: usize, k: usize| {
            if vm.guarded_writes.get(k) == Some(&true) {
                return None;
            }
            let (class, field) = heap.instance_attr(id, vm.field_keys[k]).ok()?;
            field.or_else(|| {
                let function = MethodCache::get(methods, k, class)?;
                Some(vm.program.classes[class].bind(class, id, function))
            })
        };
        let mut ip = frame.ip;
        let mut cost = 0u64;
        // A failed shape need only be tried once per batch. This is a hint,
        // not an assumption about later types or values.
        let mut miss = usize::MAX;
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
                    } else if let Value::Function(id) = v {
                        // Reuse the existing verified unary plan for f(global).
                        // On failure, keep the ordinary call and its diagnostics.
                        if can_call {
                            if let [arg, call, ..] = &code[ip + 1..] {
                                if let (Op::LoadGlobal(j), Op::Call(1)) = (arg.op, call.op) {
                                    if let (Some(Value::Int(x)), Some(Some(ops))) =
                                        (&vm.globals[j], self.functions.get(*id))
                                    {
                                        if let Some(n) =
                                            ops.iter().try_fold(*x, |v, &(op, b)| calc(op, v, b))
                                        {
                                            cost += 3 + vm.program.functions[*id].code.len() as u64;
                                            ip += 3;
                                            if store_result(
                                                &code[ip..],
                                                stack,
                                                len,
                                                &mut vm.globals,
                                                n,
                                            ) {
                                                ip += 2;
                                                cost += 2;
                                            } else {
                                                stack.push(Value::Int(n));
                                            }
                                            continue;
                                        }
                                    }
                                }
                            }
                        }
                        stack.push(v.clone());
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
                        let Some(value) = read_attr(&vm.heap, *id, k) else {
                            // Resume at GetAttr without repeating the variable load.
                            stack.push(v.clone());
                            ip += 1;
                            cost += 1;
                            break;
                        };
                        stack.push(value);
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
                        let Some(value) = read_attr(&vm.heap, *id, k) else {
                            // Resume at GetAttr without repeating the variable load.
                            stack.push(v.clone());
                            ip += 1;
                            cost += 1;
                            break;
                        };
                        // Resolve the actual bound method first, including field shadowing.
                        // Only pure integer reads can skip materializing the bound value.
                        if can_call && code[ip + 2].op == Op::Call(0) {
                            if let Value::BoundMethod { receiver, function } = value {
                                let mut read = || {
                                    let (field, action) = match self.plans.get(function)? {
                                        Some(Method::Read(k)) => (*k, None),
                                        Some(Method::Computed(k, op, rhs)) => {
                                            (*k, Some((*op, *rhs)))
                                        }
                                        _ => return None,
                                    };
                                    if vm.guarded_writes.get(field) == Some(&true) {
                                        return None;
                                    }
                                    let key = vm.field_keys[field];
                                    let x = vm.heap.read_integer(receiver, key)?;
                                    match action {
                                        Some((op, rhs)) => calc(op, x, rhs),
                                        None => Some(x),
                                    }
                                };
                                if let Some(n) = read() {
                                    cost += 3 + vm.program.functions[function].code.len() as u64;
                                    ip += 3;
                                    if let (Some(Value::Int(x)), Some(Op::StoreLocal(dst))) =
                                        (stack.last(), code.get(ip + 1).map(|ins| ins.op))
                                    {
                                        if let Some(v) = calc(code[ip].op, *x, n) {
                                            frame.locals[dst] = Some(Value::Int(v));
                                            stack.pop();
                                            cost += 2;
                                            ip += 2;
                                            continue;
                                        }
                                    }
                                    stack.push(Value::Int(n));
                                    continue;
                                }
                            }
                        }
                        stack.push(value);
                        ip += 2;
                        cost += 2;
                        continue;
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
                    // Same list and index; no callback or effect between read and write.
                    if let [rhs, arithmetic, dst, index, store, ..] = &code[ip + 1..] {
                        if let Op::Constant(k) = rhs.op {
                            if dst.op == Op::LoadGlobal(a)
                                && index.op == Op::LoadGlobal(b)
                                && store.op == Op::StoreIndex
                            {
                                if let (Value::Int(n), Some(Value::Int(slot))) = (
                                    &vm.program.constants[k],
                                    usize::try_from(*i)
                                        .ok()
                                        .and_then(|j| vm.heap.list_mut(*id).ok()?.get_mut(j)),
                                ) {
                                    if let Some(next) = calc(arithmetic.op, *slot, *n) {
                                        *slot = next;
                                        ip += 6;
                                        cost += 6;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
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
                    let Some(value) = read_attr(&vm.heap, *id, k) else {
                        break;
                    };
                    stack[len - 1] = value;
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
                    let Some(field) = vm.heap.field_mut(receiver, key) else {
                        break;
                    };
                    let result = if let Some((op, update)) = action {
                        let (Value::Int(a), Value::Int(b)) = (&*field, &stack[first + 1]) else {
                            break;
                        };
                        let Some(n) = calc(op, *a, *b) else {
                            break;
                        };
                        // All guards have passed. A miss must never repeat a write.
                        if update {
                            *field = Value::Int(n);
                        }
                        stack.pop();
                        Value::Int(n)
                    } else {
                        field.clone()
                    };
                    cost += vm.program.functions[function].code.len() as u64;
                    if let Value::Int(n) = result {
                        if store_result(&code[ip + 1..], stack, first, &mut vm.globals, n) {
                            cost += 3;
                            ip += 3;
                            continue;
                        }
                    }
                    stack[first] = result;
                }
                Op::Call(argc @ 2..=8) if can_call => {
                    let first = len - argc - 1;
                    let Value::Function(id) = stack[first] else {
                        break;
                    };
                    let Some(entry) = self.registers.get(id) else {
                        break;
                    };
                    let Some(plan) = entry.get_or_init(|| {
                        registers::Plan::lower(&vm.program.functions[id], vm.program)
                    }) else {
                        break;
                    };
                    if matches!(stack[first + 1], Value::Float(_)) {
                        let Some(v) = float_eval(plan, &stack[first + 1..]) else {
                            break;
                        };
                        stack.truncate(first);
                        stack.push(Value::Float(v));
                        cost += vm.program.functions[id].code.len() as u64;
                        ip += 1;
                        cost += 1;
                        continue;
                    }
                    let Some(value) = evaluate(plan, &stack[first + 1..], &mut self.scratch) else {
                        break;
                    };
                    cost += vm.program.functions[id].code.len() as u64;
                    if store_result(&code[ip + 1..], stack, first, &mut vm.globals, value) {
                        cost += 3;
                        ip += 3;
                        continue;
                    }
                    stack.truncate(first);
                    stack.push(Value::Int(value));
                }
                // C(value).field cannot escape if the verified constructor only
                // writes that field. Keep the value on the operand stack.
                Op::Call(1)
                    if can_call
                        && vm.object_limit.is_none()
                        && matches!(stack[len - 2], Value::Class(_)) =>
                {
                    let Value::Class(class) = stack[len - 2] else {
                        unreachable!()
                    };
                    let Op::GetAttr(read) = code[ip + 1].op else {
                        break;
                    };
                    let meta = &vm.program.classes[class];
                    if meta.interface || meta.rules.abstract_class || !meta.variants.is_empty() {
                        break;
                    }
                    let Some((_, init)) = meta.methods.iter().find(|(name, _)| name == "__init__")
                    else {
                        break;
                    };
                    if self.init_field(*init) != Some(read)
                        || vm.guarded_writes.get(read) == Some(&true)
                    {
                        break;
                    }
                    let value = stack.pop().unwrap();
                    stack[len - 2] = value;
                    cost += vm.program.functions[*init].code.len() as u64 + 2;
                    ip += 2;
                    continue;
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
                    // Keep list iteration in the dispatcher batch, re-reading the
                    // current length and item after every possible mutation.
                    if let Some(Value::Iterator(it @ IteratorValue::List { .. })) = stack.last_mut()
                    {
                        match vm.heap.next_item(it) {
                            Ok(Some(v)) => {
                                if matches!(op, Op::ForGlobal(..)) {
                                    vm.globals[slot] = Some(v);
                                } else {
                                    frame.locals[slot] = Some(v);
                                }
                                cost += 1;
                                ip += 1;
                                continue;
                            }
                            Ok(None) => {
                                ip = exit;
                                cost += 1;
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    let Some(Value::Iterator(IteratorValue::Range(it))) = stack.last_mut() else {
                        break;
                    };
                    if miss != ip {
                        let slots = if matches!(op, Op::ForGlobal(..)) {
                            &mut vm.globals
                        } else {
                            &mut frame.locals
                        };
                        if !matches!(&self.site, Some((func, pos, _)) if *func == frame.function && *pos == ip)
                        {
                            self.site = Some((
                                frame.function,
                                ip,
                                lower_range(code, ip, &vm.program.constants),
                            ));
                        }
                        let consumed = match &self.site {
                            Some((_, _, Some(plan))) => reduce_range(plan, slots, it),
                            _ => 0,
                        };
                        if consumed != 0 {
                            cost += consumed;
                            // Return to the VM safe point with ip still at For.
                            break;
                        }
                        #[cfg(feature = "jit")]
                        if vm.jit
                            && can_call
                            && matches!(
                                code.get(ip + 3).map(|ins| ins.op),
                                Some(Op::LoadGlobal(_) | Op::LoadLocal(_) | Op::GetAttr(_))
                            )
                        {
                            if let Some(n) =
                                self.engine
                                    .reduce(vm.program, ip, &mut vm.globals, frame, it,jit::Context { heap: &vm.heap, fields:&vm.field_keys, guards:&vm.guarded_writes,methods })
                            {
                                cost += n;
                                break;
                            }
                        }
                        if frame.function.is_none()
                            && matches!(
                                code.get(ip + 3).map(|ins| ins.op),
                                Some(Op::GetAttr(_) | Op::Mod)
                            )
                        {
                            let access = batches::Access {
                                methods,
                                plans: &self.plans,
                                keys: &vm.field_keys,
                                guarded: &vm.guarded_writes,
                            };
                            let n = if code[ip + 3].op == Op::Mod {
                                batches::list(vm.program, ip, &mut vm.globals, &mut vm.heap, it)
                            } else if can_call {
                                access.object(vm.program, ip, &mut vm.globals, &mut vm.heap, it)
                            } else {
                                None
                            };
                            if let Some(used) = n {
                                cost += used;
                                break;
                            }
                        }
                        miss = ip;
                    }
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
