use super::{Heap, Key, Object, Value};
use crate::native::charge;
use astra_stdlib::MAX_SEQUENCE_ITEMS;
const MAX_TEXT: usize = 8 * 1024 * 1024;

impl Heap {
    pub fn extend_text(out: &mut String, s: &str) -> Result<(), String> {
        if out.len().saturating_add(s.len()) > MAX_TEXT {
            return Err("string size limit exceeded".into());
        }
        out.push_str(s);
        Ok(())
    }
    pub fn supports(v: &Value, name: &str) -> bool {
        match v {
            Value::Str(_) => matches!(
                name,
                "strip"
                    | "upper"
                    | "lower"
                    | "split"
                    | "startswith"
                    | "endswith"
                    | "join"
                    | "replace"
            ),
            Value::List(_) => matches!(name, "append" | "pop" | "reverse"),
            Value::Dict(_) => matches!(
                name,
                "get"
                    | "keys"
                    | "values"
                    | "pop"
                    | "popitem"
                    | "setdefault"
                    | "items"
                    | "update"
                    | "copy"
                    | "clear"
            ),
            _ => false,
        }
    }
    pub fn method(
        &mut self,
        v: Value,
        name: &str,
        args: &[Value],
        budget: &mut Option<u64>,
    ) -> Result<Value, String> {
        use Value::*;
        if let Str(s) = &v {
            charge(budget, s.len())?;
        }
        let result = match (v, name, args) {
            (Str(s), "strip", []) => Str(s.trim().into()),
            (Str(s), "upper", []) => Str(s.to_uppercase()),
            (Str(s), "lower", []) => Str(s.to_lowercase()),
            (Str(s), "startswith", [Str(p)]) => Bool(s.starts_with(p)),
            (Str(s), "endswith", [Str(p)]) => Bool(s.ends_with(p)),
            (Str(s), "replace", [Str(p), Str(r)]) => {
                let n = s.matches(p).count();
                if (s.len() - n * p.len()).saturating_add(n.saturating_mul(r.len())) > MAX_TEXT {
                    return Err("string size limit exceeded".into());
                }
                Str(s.replace(p, r))
            }
            (Str(s), "split", []) | (Str(s), "split", [Str(_)]) => {
                let parts: Box<dyn std::iter::Iterator<Item = &str>> = if let [Str(p)] = args {
                    if p.is_empty() {
                        return Err("empty separator".into());
                    }
                    Box::new(s.split(p))
                } else {
                    Box::new(s.split_whitespace())
                };
                let a: Vec<_> = parts
                    .take(MAX_SEQUENCE_ITEMS + 1)
                    .map(|p| Str(p.into()))
                    .collect();
                if a.len() > MAX_SEQUENCE_ITEMS {
                    return Err("split limit exceeded".into());
                }
                self.new_list(a)
            }
            (Str(s), "join", [List(id) | Tuple(id)]) => {
                let mut out = String::new();
                let items = self.list(*id)?;
                charge(budget, items.len())?;
                for (i, item) in items.iter().enumerate() {
                    let Str(part) = item else {
                        return Err("join expects strings".into());
                    };
                    if i > 0 {
                        Self::extend_text(&mut out, &s)?;
                    }
                    Self::extend_text(&mut out, part)?;
                }
                Str(out)
            }
            (List(id), "append", [x]) => self.append(&[List(id), x.clone()])?,
            (List(id), "pop", []) => self.list_mut(id)?.pop().ok_or("pop from empty list")?,
            (List(id), "reverse", []) => {
                let a = self.list_mut(id)?;
                charge(budget, a.len())?;
                a.reverse();
                None
            }
            (Dict(id), "get", [k] | [k, _]) => self
                .dict(id)?
                .get(&Key::new(k.clone())?)
                .or(args.get(1))
                .cloned()
                .unwrap_or(None),
            (Dict(id), "keys", []) => {
                charge(budget, self.dict(id)?.entries.len())?;
                self.keys(&[Dict(id)])?
            }
            (Dict(id), "values", []) => {
                let d = self.dict(id)?;
                charge(budget, d.entries.len())?;
                self.new_list(d.entries.iter().map(|(_, v)| v.clone()).collect())
            }
            (Dict(id), _, _) => self.mapping(id, name, args, budget)?,
            _ => return Err(format!("invalid arguments for {name}")),
        };
        if matches!(&result, Str(s) if s.len()>MAX_TEXT) {
            return Err("string size limit exceeded".into());
        }
        Ok(result)
    }

    pub fn slice(&mut self, args: &[Value], budget: &mut Option<u64>) -> Result<Value, String> {
        let [v, start, end, step] = args else {
            return Err("invalid slice".into());
        };
        let stride = match step {
            Value::None => 1,
            Value::Int(0) => return Err("slice step cannot be zero".into()),
            Value::Int(i) => *i as i128,
            _ => return Err("invalid slice step".into()),
        };
        let chars;
        let n = match v {
            Value::Str(s) => {
                charge(budget, s.len())?;
                chars = s.chars().collect::<Vec<_>>();
                chars.len()
            }
            Value::Bytes(i) => {
                chars = Vec::new();
                self.byte_slice(*i)?.len()
            }
            Value::List(i) | Value::Tuple(i) => {
                chars = Vec::new();
                self.list(*i)?.len()
            }
            _ => return Err("expected sliceable sequence".into()),
        } as i128;
        let (lo, hi) = if stride > 0 { (0, n) } else { (-1, n - 1) };
        let bound = |b: &Value, default| match b {
            Value::None => Ok(default),
            Value::Int(i) => Ok((*i as i128 + if *i < 0 { n } else { 0 }).clamp(lo, hi)),
            _ => Err("invalid slice bound"),
        };
        let mut pos = bound(start, if stride > 0 { lo } else { hi })?;
        let stop = bound(end, if stride > 0 { hi } else { lo })?;
        let indices = std::iter::from_fn(|| {
            if (stride > 0 && pos >= stop) || (stride < 0 && pos <= stop) {
                return None;
            }
            let i = pos as usize;
            pos += stride;
            Some(i)
        });
        if matches!(v, Value::Str(_)) {
            return Ok(Value::Str(indices.map(|i| chars[i]).collect()));
        }
        if let Value::Bytes(i) = v {
            let data = self.byte_slice(*i)?;
            let mut out = Vec::new();
            for k in indices {
                charge(budget, 1)?;
                if out.len() >= MAX_SEQUENCE_ITEMS {
                    return Err("slice item limit exceeded".into());
                }
                out.push(data[k]);
            }
            return Ok(self.packed(out));
        }
        let (Value::List(id) | Value::Tuple(id)) = v else {
            unreachable!()
        };
        let items = self.list(*id)?;
        let mut out = Vec::new();
        for i in indices {
            charge(budget, 1)?;
            if out.len() >= MAX_SEQUENCE_ITEMS {
                return Err("slice item limit exceeded".into());
            }
            out.push(items[i].clone());
        }
        let id = self.allocate(Object::List(out));
        Ok(match v {
            Value::Tuple(_) => Value::Tuple(id),
            _ => Value::List(id),
        })
    }
}
