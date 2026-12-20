//! Speculative batches. Every temporary stays on the stack until commit.
use super::*;
use astra_bytecode::RangeIterator;

fn bounds(it: &RangeIterator) -> Option<(i64, i64)> {
    let start = it.next?;
    if it.range.step != 1 || start < 0 || start >= it.range.stop {
        return None;
    }
    Some((start, it.range.stop.min(start.saturating_add(256))))
}

pub(super) fn list(
    p: &Program,
    ip: usize,
    globals: &mut [Option<Value>],
    heap: &mut Heap,
    it: &mut RangeIterator,
) -> Option<u64> {
    use Op::*;
    let code = p.code.get(ip..)?.get(..16)?;
    let (
        ForGlobal(i, _),
        LoadGlobal(src),
        Constant(m),
        StoreGlobal(j),
        IndexGlobals(a, b),
        Constant(k),
        LoadGlobal(t),
    ) = (
        code[0].op,
        code[1].op,
        code[2].op,
        code[4].op,
        code[5].op,
        code[6].op,
        code[11].op,
    )
    else {
        return None;
    };
    if i != src
        || b != j
        || i == j
        || i == a
        || i == t
        || j == a
        || j == t
        || a == t
        || code[3].op != Mod
        || code[8].op != LoadGlobal(a)
        || code[9].op != LoadGlobal(b)
        || code[10].op != StoreIndex
        || code[12].op != IndexGlobals(a, b)
        || code[14].op != StoreGlobal(t)
        || code[15].op != Jump(ip)
    {
        return None;
    }
    let (Value::Int(divisor), Value::Int(delta)) = (&p.constants[m], &p.constants[k]) else {
        return None;
    };
    let (Some(Value::List(id)), Some(Value::Int(mut total))) = (&globals[a], globals[t].clone())
    else {
        return None;
    };
    let len = usize::try_from(*divisor).ok()?;
    if !(1..=64).contains(&len) {
        return None;
    }
    let (start, end) = bounds(it)?;
    let items = heap.list_mut(*id).ok()?.get_mut(..len)?;
    let mut packed = [0i64; 64];
    for (slot, item) in packed.iter_mut().zip(items.iter()) {
        let Value::Int(x) = item else { return None };
        *slot = *x;
    }
    let mut pos = (start % divisor) as usize;
    let mut last = pos;
    if code[7].op == Add && code[13].op == Add {
        for _ in start..end {
            let x = packed[pos].checked_add(*delta)?;
            packed[pos] = x;
            total = total.checked_add(x)?;
            last = pos;
            pos += 1;
            if pos == len {
                pos = 0;
            }
        }
    } else {
        for _ in start..end {
            let x = calc(code[7].op, packed[pos], *delta)?;
            packed[pos] = x;
            total = calc(code[13].op, total, x)?;
            last = pos;
            pos += 1;
            if pos == len {
                pos = 0;
            }
        }
    }
    for (item, &x) in items.iter_mut().zip(&packed) {
        *item = Value::Int(x);
    }
    globals[t] = Some(Value::Int(total));
    globals[j] = Some(Value::Int(last as i64));
    globals[i] = Some(Value::Int(end - 1));
    it.next = Some(end);
    Some(16 * (end - start) as u64)
}

pub(super) struct Access<'a> {
    pub methods: &'a [MethodCache],
    pub plans: &'a [Option<Method>],
    pub keys: &'a [usize],
    pub guarded: &'a [bool],
}

impl Access<'_> {
    pub fn object(
        &self,
        p: &Program,
        ip: usize,
        globals: &mut [Option<Value>],
        heap: &mut Heap,
        it: &mut RangeIterator,
    ) -> Option<u64> {
        use Op::*;
        let code = p.code.get(ip..)?.get(..11)?;
        let (ForGlobal(i, _), LoadGlobal(t), LoadGlobal(a), GetAttr(method), Constant(k)) =
            (code[0].op, code[1].op, code[2].op, code[3].op, code[5].op)
        else {
            return None;
        };
        if i == a
            || t == a
            || i == t
            || code[4].op != LoadGlobal(i)
            || code[6].op != Mod
            || code[7].op != Call(1)
            || code[9].op != StoreGlobal(t)
            || code[10].op != Jump(ip)
            || self.guarded.get(method) == Some(&true)
        {
            return None;
        }
        let Some(Value::Instance(id)) = globals[a] else {
            return None;
        };
        let Some(Value::Int(mut total)) = globals[t] else {
            return None;
        };
        let Value::Int(m) = p.constants[k] else {
            return None;
        };
        if m <= 0 {
            return None;
        }
        let (class, shadow) = heap.instance_attr(id, self.keys[method]).ok()?;
        if shadow.is_some() {
            return None;
        }
        let function = MethodCache::get(self.methods, method, class)?;
        let Some(Method::Arithmetic(field, op, true)) = *self.plans.get(function)? else {
            return None;
        };
        if self.guarded.get(field) == Some(&true) {
            return None;
        }
        let (start, end) = bounds(it)?;
        let Value::Int(slot) = heap.field_mut(id, self.keys[field])? else {
            return None;
        };
        let mut x = *slot;
        let mut r = start % m;
        if op == Add && code[8].op == Add {
            for _ in start..end {
                x = x.checked_add(r)?;
                total = total.checked_add(x)?;
                r += 1;
                if r == m {
                    r = 0;
                }
            }
        } else {
            for _ in start..end {
                x = calc(op, x, r)?;
                total = calc(code[8].op, total, x)?;
                r += 1;
                if r == m {
                    r = 0;
                }
            }
        }
        *slot = x;
        globals[t] = Some(Value::Int(total));
        globals[i] = Some(Value::Int(end - 1));
        it.next = Some(end);
        Some((11 + p.functions[function].code.len() as u64) * (end - start) as u64)
    }
}
