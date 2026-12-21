use super::{Dictionary, Heap, Key, Object, Value};
use crate::{native::charge, operations};
use astra_bytecode::{Builtin, Op, Program, Utility};
use astra_stdlib::MAX_SEQUENCE_ITEMS as LIMIT;
use std::cmp::Ordering;

impl Heap {
    pub(crate) fn snapshot(
        &self,
        v: &Value,
        budget: &mut Option<u64>,
    ) -> Result<Vec<Value>, String> {
        let Value::Iterator(mut it) = self.iterator(v.clone())? else {
            return Err("expected collection".into());
        };
        let mut out = vec![];
        while let Some(item) = self.next_item(&mut it)? {
            if out.len() >= LIMIT {
                return Err("sequence limit exceeded".into());
            }
            charge(budget, 1)?;
            out.push(item);
        }
        Ok(out)
    }
    fn pair(&mut self, a: Value, b: Value) -> Value {
        Value::Tuple(self.environment(vec![a, b]))
    }
    fn contains(&self, key: &Value, obj: &Value, budget: &mut Option<u64>) -> Result<bool, String> {
        match obj {
            Value::Dict(id) => Ok(self.dict(*id)?.position(&Key::new(key.clone())?).is_some()),
            Value::Str(s) => {
                if let Value::Str(k) = key {
                    charge(budget, s.len())?;
                    Ok(s.contains(k))
                } else {
                    Err("text membership needs a string".into())
                }
            }
            Value::Range(r) => {
                let Value::Int(i) = key else { return Ok(false) };
                let within = if r.step > 0 {
                    *i >= r.start && *i < r.stop
                } else {
                    *i <= r.start && *i > r.stop
                };
                Ok(within && (*i as i128 - r.start as i128) % r.step as i128 == 0)
            }
            Value::List(id) | Value::Tuple(id) | Value::Bytes(id) | Value::Set(id) => {
                for x in self.list(*id)? {
                    charge(budget, 1)?;
                    if self.equals(key.clone(), x.clone())? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Err("membership requires a collection".into()),
        }
    }
    pub(super) fn mapping(
        &mut self,
        id: usize,
        name: &str,
        args: &[Value],
        budget: &mut Option<u64>,
    ) -> Result<Value, String> {
        use Value::{Dict, None as Null};
        let n = self.dict(id)?.entries.len();
        Ok(match (name, args) {
            ("copy", []) => {
                charge(budget, n)?;
                Dict(self.allocate(Object::Dict(self.dict(id)?.clone())))
            }
            ("clear", []) => {
                charge(budget, n)?;
                *self.dict_mut(id)? = Dictionary::default();
                Null
            }
            ("items", []) => {
                charge(budget, n)?;
                let entries = self.dict(id)?.entries.clone();
                let pairs = entries
                    .into_iter()
                    .map(|(k, v)| self.pair(k.value(), v))
                    .collect();
                self.new_list(pairs)
            }
            ("update", [Dict(other)]) => {
                charge(budget, self.dict(*other)?.entries.len())?;
                if *other != id {
                    let entries = self.dict(*other)?.entries.clone();
                    let target = self.dict_mut(id)?;
                    for (k, v) in entries {
                        target.set(k, v);
                    }
                }
                Null
            }
            ("setdefault", [k] | [k, _]) => {
                let key = Key::new(k.clone())?;
                let dict = self.dict_mut(id)?;
                if let Some(value) = dict.get(&key) {
                    value.clone()
                } else {
                    let v = args.get(1).cloned().unwrap_or(Null);
                    dict.set(key, v.clone());
                    v
                }
            }
            ("pop", [k] | [k, _]) => {
                let key = Key::new(k.clone())?;
                let d = self.dict_mut(id)?;
                let Some(i) = d.position(&key) else {
                    return args
                        .get(1)
                        .cloned()
                        .ok_or_else(|| "missing dictionary key".into());
                };
                charge(budget, n - i)?;
                let (_, value) = d.entries.remove(i);
                d.index.remove(&key);
                if d.entries.len() <= Dictionary::INLINE {
                    d.index.clear()
                } else {
                    for (j, (k, _)) in d.entries.iter().enumerate().skip(i) {
                        d.index.insert(k.clone(), j);
                    }
                }
                value
            }
            ("popitem", []) => {
                let d = self.dict_mut(id)?;
                let (k, v) = d.entries.pop().ok_or("empty dictionary")?;
                d.index.remove(&k);
                self.pair(k.value(), v)
            }
            _ => return Err(format!("invalid arguments for {name}")),
        })
    }
    fn vector(
        &mut self,
        op: Op,
        a: &Value,
        b: &Value,
        budget: &mut Option<u64>,
    ) -> Result<Value, String> {
        if matches!(a, Value::Array(..)) || matches!(b, Value::Array(..)) {
            return self.array_binary(op, a, b, budget);
        }
        let values = |v: &Value| match v {
            Value::List(id) => self.list(*id).map(Some),
            _ => Ok(None),
        };
        let (left, right) = (values(a)?, values(b)?);
        let size = left.or(right).ok_or("expected at least one vector")?.len();
        if size > LIMIT || left.zip(right).is_some_and(|(l, r)| l.len() != r.len()) {
            return Err("invalid vector length".into());
        }
        charge(budget, size)?;
        let mut out = Vec::with_capacity(size);
        for i in 0..size {
            let x = left.map_or(a, |l| &l[i]);
            let y = right.map_or(b, |r| &r[i]);
            if ![x, y]
                .iter()
                .all(|v| matches!(v, Value::Int(_) | Value::Float(_)))
            {
                return Err("numeric vectors required".into());
            }
            out.push(operations::binary(op, x.clone(), y.clone())?);
        }
        Ok(self.new_list(out))
    }
    pub(crate) fn utility(
        &mut self,
        op: Utility,
        args: &[Value],
        budget: &mut Option<u64>,
        p: &Program,
    ) -> Result<Value, String> {
        use Utility::*;
        use Value::{Bool, Int, Str};
        let invalid = || format!("invalid arguments for {}", op.name());
        match (op, args) {
            (Query, _) => self.query(args, budget),
            (BuildSet, _) => self.convert(Builtin::Set, args, budget),
            (FromKeys, [seq] | [seq, _]) => {
                let mut d = Dictionary::default();
                let default = args.get(1).cloned().unwrap_or(Value::None);
                for k in self.snapshot(seq, budget)? {
                    d.set(Key::new(k)?, default.clone());
                }
                Ok(Value::Dict(self.allocate(Object::Dict(d))))
            }
            (Dict, []) => self.new_dict(vec![]),
            (Dict, [Value::Dict(id)]) => self.mapping(*id, "copy", &[], budget),
            (Dict | BuildDict, [v]) => {
                let pairs = self.snapshot(v, budget)?;
                let mut d = Dictionary::default();
                for pair in pairs {
                    let (Value::List(id) | Value::Tuple(id)) = pair else {
                        return Err(invalid());
                    };
                    let [k, v] = self.list(id)?.as_slice() else {
                        return Err(invalid());
                    };
                    d.set(Key::new(k.clone())?, v.clone());
                }
                Ok(Value::Dict(self.allocate(Object::Dict(d))))
            }
            (Delete, [Value::Dict(id), k]) => {
                self.mapping(*id, "pop", std::slice::from_ref(k), budget)
            }
            (Contains | NotIn, [key, obj]) => {
                Ok(Bool(self.contains(key, obj, budget)? ^ (op == NotIn)))
            }
            (VectorAdd | VectorSub | VectorMul | VectorDiv, [a, b]) => self.vector(
                match op {
                    VectorAdd => Op::Add,
                    VectorSub => Op::Sub,
                    VectorMul => Op::Mul,
                    _ => Op::Div,
                },
                a,
                b,
                budget,
            ),
            (InspectClass, [v]) => {
                let id = match v {
                    Value::Instance(i) => self.instance_class(*i)?,
                    Value::Class(i) => *i,
                    _ => return Err(invalid()),
                };
                let c = &p.classes[id];
                charge(
                    budget,
                    c.methods.len() + c.properties.len() + c.rules.order.len() + 1,
                )?;
                let methods = self.new_list(
                    c.methods
                        .iter()
                        .filter(|(n, _)| !n.starts_with('$'))
                        .map(|(n, _)| Str(n.clone()))
                        .collect(),
                );
                let properties =
                    self.new_list(c.properties.iter().map(|x| Str(x.name.clone())).collect());
                let order = self.new_list(
                    c.rules
                        .order
                        .iter()
                        .map(|&i| Str(p.classes[i].name.clone()))
                        .collect(),
                );
                let mut entries = vec![];
                if let Value::Instance(receiver) = v {
                    for (n, f) in &c.methods {
                        if !n.starts_with('$') && !n.starts_with("__") {
                            entries.push(Str(n.clone()));
                            entries.push(c.bind(id, *receiver, *f));
                        }
                    }
                }
                let bindings = self.new_dict(entries)?;
                let fields = self.new_list(c.rules.fields.iter().cloned().map(Str).collect());
                self.new_dict(vec![
                    Str("name".into()),
                    Str(c.name.clone()),
                    Str("methods".into()),
                    methods,
                    Str("properties".into()),
                    properties,
                    Str("bases".into()),
                    order,
                    Str("bindings".into()),
                    bindings,
                    Str("fields".into()),
                    fields,
                    Str("abstract".into()),
                    Bool(c.rules.abstract_class),
                    Str("final".into()),
                    Bool(c.rules.sealed),
                    Str("generic".into()),
                    Bool(c.rules.generic),
                ])
            }
            (ClassOf, [Value::Instance(i)]) => Ok(Value::Class(self.instance_class(*i)?)),
            (ClassOf, [Value::Class(i)]) => Ok(Value::Class(*i)),
            (TypeName, [Value::Instance(i)]) => {
                Ok(Str(p.classes[self.instance_class(*i)?].name.clone()))
            }
            (TypeName, [v]) => Ok(Str(v.type_name().into())),
            (IsInstance | IsSubclass, [v, Value::Class(parent)]) => {
                let mut class = match (op, v) {
                    (IsInstance, Value::Instance(id)) => self.instance_class(*id)?,
                    (IsInstance, _) => return Ok(Bool(false)),
                    (IsSubclass, Value::Class(id)) => *id,
                    _ => return Err(invalid()),
                };
                loop {
                    charge(budget, 1)?;
                    if class == *parent
                        || p.classes[class].rules.order.contains(parent)
                        || p.classes[class].contracts.contains(parent)
                    {
                        return Ok(Bool(true));
                    }
                    let Some(base) = p.classes[class].parent else {
                        return Ok(Bool(false));
                    };
                    class = base;
                }
            }
            (Enumerate, [seq] | [seq, Int(_)]) => {
                let start = if let Some(Int(i)) = args.get(1) {
                    *i
                } else {
                    0
                };
                let mut pairs = vec![];
                for (i, v) in self.snapshot(seq, budget)?.into_iter().enumerate() {
                    pairs.push(self.pair(
                        Int(start.checked_add(i as i64).ok_or("enumerate overflow")?),
                        v,
                    ));
                }
                Ok(self.new_list(pairs))
            }
            (Zip, _) => {
                let mut iters = vec![];
                for v in args {
                    let Value::Iterator(it) = self.iterator(v.clone())? else {
                        return Err(invalid());
                    };
                    iters.push(it);
                }
                let mut rows = vec![];
                'rows: while !iters.is_empty() {
                    let mut row = vec![];
                    for it in &mut iters {
                        let Some(item) = self.next_item(it)? else {
                            break 'rows;
                        };
                        charge(budget, 1)?;
                        row.push(item);
                    }
                    if rows.len() >= LIMIT {
                        return Err("zip limit exceeded".into());
                    }
                    rows.push(Value::Tuple(self.environment(row)));
                }
                Ok(self.new_list(rows))
            }
            (Sum, [seq] | [seq, _]) => {
                let mut sum = args.get(1).cloned().unwrap_or(Int(0));
                if !matches!(sum, Int(_) | Value::Float(_)) {
                    return Err(invalid());
                }
                // Stream numeric values without materializing a second list.
                let Value::Iterator(mut iter) = self.iterator(seq.clone())? else {
                    return Err(invalid());
                };
                let mut count = 0;
                while let Some(x) = self.next_item(&mut iter)? {
                    count += 1;
                    if count > LIMIT {
                        return Err("sum sequence limit exceeded".into());
                    }
                    charge(budget, 1)?;
                    sum = match (sum, x) {
                        (Int(a), Int(b)) => {
                            Int(a.checked_add(b).ok_or("integer overflow (i64)")?)
                        }
                        (a, b @ (Int(_) | Value::Float(_))) => operations::binary(Op::Add, a, b)?,
                        _ => return Err(invalid()),
                    };
                }
                Ok(sum)
            }
            (Min | Max, [first, rest @ ..]) => {
                let wanted = if op == Min {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
                let owned;
                let items = match (first, rest) {
                    (_, [_, ..]) => args,
                    (Value::Range(r), []) => {
                        let Int(n) = self.len(args)? else {
                            return Err(invalid());
                        };
                        if n == 0 {
                            return Err("empty sequence".into());
                        }
                        if n > LIMIT as i64 {
                            return Err("sequence limit exceeded".into());
                        }
                        charge(budget, n as usize)?;
                        let end = (op == Max) == (r.step > 0);
                        let offset = if end { n - 1 } else { 0 };
                        let x = r.start as i128 + r.step as i128 * offset as i128;
                        return Ok(Int(i64::try_from(x).map_err(|_| "range overflow")?));
                    }
                    (
                        Value::List(id) | Value::Tuple(id) | Value::Set(id) | Value::Bytes(id),
                        [],
                    ) => {
                        let values = self.list(*id)?;
                        if values.len() > LIMIT {
                            return Err("sequence limit exceeded".into());
                        }
                        charge(budget, values.len())?;
                        values.as_slice()
                    }
                    _ => {
                        owned = self.snapshot(first, budget)?;
                        &owned
                    }
                };
                let (mut best, tail) = items.split_first().ok_or("empty sequence")?;
                for item in tail {
                    if operations::compare(item, best).ok_or("incomparable values")? == wanted {
                        best = item;
                    }
                }
                Ok(best.clone())
            }
            (Sorted, [seq] | [seq, Bool(_)]) => {
                let mut values = self.snapshot(seq, budget)?;
                let desc = args.get(1) == Some(&Bool(true));
                sort_by_value(&mut values, |v| v, desc, false, budget)?;
                Ok(self.new_list(values))
            }
            _ => Err(invalid()),
        }
    }
}
pub(super) fn sort_by_value<T>(
    rows: &mut [T],
    key: impl Fn(&T) -> &Value,
    desc: bool,
    allow_nulls: bool,
    budget: &mut Option<u64>,
) -> Result<(), String> {
    let mut representative = None;
    let (mut floats, mut decimals) = (false, false);
    for row in rows.iter() {
        let value = key(row);
        if allow_nulls && matches!(value, Value::None) {
            continue;
        }
        floats |= matches!(value, Value::Float(_));
        decimals |= matches!(value, Value::Decimal(_));
        // Integers compare with both types individually, but Decimal and float
        // do not form a common comparison family. A first-integer check alone
        // would allow an incomparable pair to reach the sorting callback.
        if floats && decimals
            || operations::compare(representative.get_or_insert(value), value).is_none()
        {
            return Err("incomparable sort keys".into());
        }
    }
    if !rows.is_empty() {
        charge(budget, rows.len() * rows.len().ilog2() as usize)?;
        let mut incomparable = false;
        rows.sort_by(|a, b| {
            let ord = match (key(a), key(b)) {
                (Value::None, Value::None) if allow_nulls => Ordering::Equal,
                (Value::None, _) if allow_nulls => Ordering::Less,
                (_, Value::None) if allow_nulls => Ordering::Greater,
                (a, b) => operations::compare(a, b).unwrap_or_else(|| {
                    incomparable = true;
                    Ordering::Equal
                }),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
        // Fail without publishing the local result if a future comparison type
        // introduces an incompatibility not covered by the validation above.
        if incomparable {
            return Err("incomparable sort keys".into());
        }
    }
    Ok(())
}
