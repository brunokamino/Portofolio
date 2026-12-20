//! Bridge native standard-library calls to VM-owned collections and work limits.
use super::heap::{Heap, Key};
use astra_bytecode::{NativeFunction as F, RangeIterator, Value};
use astra_stdlib::json::{self, Json};
use astra_stdlib::{self as library, State, MAX_SEQUENCE_ITEMS};
use std::collections::HashSet;

pub(super) fn charge(remaining: &mut Option<u64>, work: usize) -> Result<(), String> {
    if let Some(left) = remaining {
        let work = u64::try_from(work).map_err(|_| "native work count overflow")?;
        if *left < work {
            return Err("VM step limit exceeded during native operation".into());
        }
        *left -= work;
    }
    Ok(())
}
fn length(heap: &Heap, v: &Value) -> Result<usize, String> {
    let n = match v {
        Value::List(id) => heap.list(*id)?.len(),
        Value::Range(_) => {
            let Value::Int(n) = heap.len(std::slice::from_ref(v))? else {
                return Err("invalid iterable length".into());
            };
            usize::try_from(n).map_err(|_| "native sequence item limit exceeded")?
        }
        _ => return Err("native operation expects a list or range".into()),
    };
    if n > MAX_SEQUENCE_ITEMS {
        return Err("native sequence item limit exceeded".into());
    }
    Ok(n)
}
pub fn call(
    function: F,
    args: &[Value],
    heap: &mut Heap,
    state: &mut State,
    remaining: &mut Option<u64>,
) -> Result<Value, String> {
    use F::*;
    if function.module() == astra_bytecode::NativeModule::AstraNum {
        return heap.astranum(function, args, remaining);
    }
    if function.module() == astra_bytecode::NativeModule::AstraData {
        return heap.astradata(function, args, remaining);
    }
    match function {
        Prod | Fsum | Mean | Fmean => {
            let [value] = args else {
                return Err(format!("{} expects one argument", function.name()));
            };
            let n = length(heap, value)?;
            charge(remaining, n.saturating_mul(4))?;
            if n == 0 && matches!(function, Mean | Fmean) {
                return Err("statistics requires nonempty data".into());
            }
            if function == Prod {
                let mut product = Value::Int(1);
                let mut multiply = |v: Value| -> Result<(), String> {
                    library::number(&v)?;
                    product =
                        super::operations::binary(astra_bytecode::Op::Mul, product.clone(), v)?;
                    Ok(())
                };
                match value {
                    Value::List(id) => {
                        for v in heap.list(*id)? {
                            multiply(v.clone())?;
                        }
                    }
                    Value::Range(r) => {
                        let mut it = RangeIterator::new(*r);
                        while let Some(i) = it.next_item() {
                            multiply(Value::Int(i))?;
                        }
                    }
                    _ => return Err("expected list or range".into()),
                }
                return Ok(product);
            }
            // Convert each number once, keeping range iteration in native integers.
            let mut acc = library::Compensated::default();
            let divisor = if function == Fsum { 1.0 } else { n as f64 };
            match value {
                Value::List(id) => {
                    for v in heap.list(*id)? {
                        acc.push(library::number(v)? / divisor);
                    }
                }
                Value::Range(r) => {
                    let mut x = r.start;
                    for _ in 0..n {
                        acc.push(x as f64 / divisor);
                        // length() bounds the number of iterations. The unused
                        // successor of the last representable value may wrap.
                        x = x.wrapping_add(r.step);
                    }
                }
                _ => return Err("native operation expects a list or range".into()),
            }
            acc.finish()
        }
        MedianLow | MedianHigh | Median | Variance | Pvariance | Stdev | Pstdev => {
            let [value] = args else {
                return Err(format!("{} expects one argument", function.name()));
            };
            let n = length(heap, value)?;
            // Account for conversion and selection, retaining the old sorting budget. This is an
            // estimated native-work budget, not a bytecode instruction count.
            let passes = if matches!(function, Median | MedianLow | MedianHigh) {
                2 + (usize::BITS - n.leading_zeros()) as usize
            } else {
                4
            };
            charge(remaining, n.saturating_mul(passes))?;
            if let Value::Range(r) = value {
                if n > 0 && matches!(function, Median | MedianLow | MedianHigh) {
                    let at = |rank: usize| {
                        let i = if r.step > 0 { rank } else { n - 1 - rank };
                        (r.start as i128 + i as i128 * r.step as i128) as f64
                    };
                    let lo = at((n - 1) / 2);
                    let hi = at(n / 2);
                    return Ok(Value::Float(match function {
                        MedianLow => lo,
                        MedianHigh => hi,
                        _ => lo / 2.0 + hi / 2.0,
                    }));
                }
            }
            let mut numbers = Vec::with_capacity(n);
            match value {
                Value::List(id) => {
                    for item in heap.list(*id)? {
                        numbers.push(library::number(item)?);
                    }
                }
                Value::Range(range) => {
                    let mut iterator = RangeIterator::new(*range);
                    while let Some(value) = iterator.next_item() {
                        numbers.push(value as f64);
                    }
                }
                _ => return Err("native operation expects a list or range".into()),
            }
            library::sequence(function, &mut numbers)
        }
        Choice => {
            let [value] = args else {
                return Err("random.choice expects one argument".into());
            };
            let n = length(heap, value)?;
            if n == 0 {
                return Err("cannot choose from empty sequence".into());
            }
            let index = state.index(n)?;
            match value {
                Value::List(id) => Ok(heap.list(*id)?[index].clone()),
                Value::Range(range) => {
                    let item = i128::from(range.start) + i128::from(range.step) * index as i128;
                    i64::try_from(item)
                        .map(Value::Int)
                        .map_err(|_| "random.choice range overflow".into())
                }
                _ => Err("random.choice expects list or range".into()),
            }
        }
        Shuffle => {
            let [Value::List(id)] = args else {
                return Err("random.shuffle expects one list".into());
            };
            let n = length(heap, &Value::List(*id))?;
            charge(remaining, n)?;
            let items = heap.list_mut(*id)?;
            for i in (1..n).rev() {
                items.swap(i, state.index(i + 1)?);
            }
            Ok(Value::None)
        }
        JsonLoads => {
            let [Value::Str(text)] = args else {
                return Err("json.loads expects one string".into());
            };
            if text.len() > json::MAX_BYTES {
                return Err("JSON byte limit exceeded".into());
            }
            charge(remaining, text.len())?;
            from_json(heap, json::loads(text)?)
        }
        JsonDumps => {
            let [value] = args else {
                return Err("json.dumps expects one value".into());
            };
            let mut exporter = Export {
                active: HashSet::new(),
                nodes: 0,
                bytes: 0,
                remaining,
            };
            let tree = exporter.value(heap, value, 0)?;
            let text = json::dumps(&tree)?;
            charge(exporter.remaining, text.len())?;
            Ok(Value::Str(text))
        }
        _ => library::scalar(function, args, state),
    }
}

fn from_json(heap: &mut Heap, value: Json) -> Result<Value, String> {
    Ok(match value {
        Json::Null => Value::None,
        Json::Bool(v) => Value::Bool(v),
        Json::Int(v) => Value::Int(v),
        Json::Float(v) => Value::Float(v),
        Json::String(v) => Value::Str(v),
        Json::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(from_json(heap, item)?);
            }
            heap.new_list(out)
        }
        Json::Object(entries) => {
            let mut out = Vec::with_capacity(entries.len() * 2);
            for (key, value) in entries {
                out.push(Value::Str(key));
                out.push(from_json(heap, value)?);
            }
            heap.new_dict(out)?
        }
    })
}
struct Export<'a> {
    active: HashSet<usize>,
    nodes: usize,
    bytes: usize,
    remaining: &'a mut Option<u64>,
}
impl Export<'_> {
    fn string(&mut self, s: &str) -> Result<String, String> {
        self.bytes = self.bytes.saturating_add(s.len());
        if self.bytes > json::MAX_BYTES {
            return Err("JSON byte limit exceeded".into());
        }
        charge(self.remaining, s.len())?;
        Ok(s.to_owned())
    }
    fn value(&mut self, heap: &Heap, value: &Value, depth: usize) -> Result<Json, String> {
        if depth > json::MAX_DEPTH {
            return Err("JSON nesting limit exceeded".into());
        }
        self.nodes += 1;
        if self.nodes > json::MAX_NODES {
            return Err("JSON node limit exceeded".into());
        }
        charge(self.remaining, 1)?;
        Ok(match value {
            Value::None => Json::Null,
            Value::Bool(v) => Json::Bool(*v),
            Value::Int(v) => Json::Int(*v),
            Value::Float(v) => Json::Float(*v),
            Value::Str(s) => Json::String(self.string(s)?),
            Value::List(id) => {
                if !self.active.insert(*id) {
                    return Err("JSON circular reference".into());
                }
                let items = heap.list(*id)?;
                if items.len() > json::MAX_NODES - self.nodes {
                    return Err("JSON node limit exceeded".into());
                }
                let mut children = Vec::with_capacity(items.len());
                for child in items {
                    children.push(self.value(heap, child, depth + 1)?);
                }
                self.active.remove(id);
                Json::Array(children)
            }
            Value::Dict(id) => {
                if !self.active.insert(*id) {
                    return Err("JSON circular reference".into());
                }
                let items = heap.dict_entries(*id)?;
                if items.len() > json::MAX_NODES - self.nodes {
                    return Err("JSON node limit exceeded".into());
                }
                let mut entries = Vec::with_capacity(items.len());
                for (key, child) in items {
                    let Key::Str(name) = key else {
                        return Err("JSON object keys must be strings".into());
                    };
                    entries.push((self.string(name)?, self.value(heap, child, depth + 1)?));
                }
                self.active.remove(id);
                Json::Object(entries)
            }
            other => return Err(format!("{} is not JSON serializable", other.type_name())),
        })
    }
}
