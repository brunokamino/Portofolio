//! VM-owned collection heap with stable handles. No tracing GC yet.
use astra_bytecode::{IteratorValue, RangeIterator, Value};
use std::collections::{HashMap, HashSet};
use super::operations;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
enum Key { None, Bool(bool), Int(i64), Str(String) }
impl Key {
    fn new(value: Value) -> Result<Self, String> {
        match value {
            Value::None => Ok(Self::None), Value::Bool(v) => Ok(Self::Bool(v)),
            Value::Int(v) => Ok(Self::Int(v)), Value::Str(v) => Ok(Self::Str(v)),
            v => Err(format!("{} is not a supported dictionary key", v.type_name())),
        }
    }
    fn value(&self) -> Value {
        match self {
            Self::None => Value::None, Self::Bool(v) => Value::Bool(*v),
            Self::Int(v) => Value::Int(*v), Self::Str(v) => Value::Str(v.clone()),
        }
    }
}
#[derive(Default)]
struct Dictionary {
    entries: Vec<(Key, Value)>,
    index: HashMap<Key, usize>,
}
impl Dictionary {
    fn set(&mut self, key: Key, value: Value) {
        if let Some(&index) = self.index.get(&key) {
            self.entries[index].1 = value;
        } else {
            self.index.insert(key.clone(), self.entries.len());
            self.entries.push((key, value));
        }
    }
    fn get(&self, key: &Key) -> Option<&Value> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }
}
enum Object { List(Vec<Value>), Dict(Dictionary) }

#[derive(Default)]
pub struct Heap { objects: Vec<Object> }

fn index(value: &Value, len: usize) -> Result<usize, String> {
    let i = match value {
        Value::Int(i) => i128::from(*i),
        _ => return Err("sequence index must be an integer".to_owned()),
    };
    let len = len as i128;
    let i = if i < 0 { i + len } else { i };
    if i < 0 || i >= len { return Err("sequence index out of bounds".into()); }
    Ok(i as usize)
}
impl Heap {
    fn list(&self, id: usize) -> Result<&Vec<Value>, String> {
        match self.objects.get(id) {
            Some(Object::List(items)) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    fn list_mut(&mut self, id: usize) -> Result<&mut Vec<Value>, String> {
        match self.objects.get_mut(id) {
            Some(Object::List(items)) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    fn dict(&self, id: usize) -> Result<&Dictionary, String> {
        match self.objects.get(id) {
            Some(Object::Dict(dict)) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    fn dict_mut(&mut self, id: usize) -> Result<&mut Dictionary, String> {
        match self.objects.get_mut(id) {
            Some(Object::Dict(dict)) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    pub fn new_list(&mut self, items: Vec<Value>) -> Value {
        let id = self.objects.len();
        self.objects.push(Object::List(items));
        Value::List(id)
    }
    pub fn new_dict(&mut self, items: Vec<Value>) -> Result<Value, String> {
        if items.len() % 2 != 0 { return Err("dictionary expects key/value pairs".into()); }
        let mut dict = Dictionary::default();
        let mut values = items.into_iter();
        while let Some(key) = values.next() {
            let value = values.next().ok_or_else(|| "missing dictionary value".to_owned())?;
            dict.set(Key::new(key)?, value);
        }
        let id = self.objects.len();
        self.objects.push(Object::Dict(dict));
        Ok(Value::Dict(id))
    }
    pub fn truthy(&self, value: &Value) -> Result<bool, String> {
        match value {
            Value::List(id) => Ok(!self.list(*id)?.is_empty()),
            Value::Dict(id) => Ok(!self.dict(*id)?.entries.is_empty()),
            v => Ok(v.truthy()),
        }
    }
    pub fn get_index(&self, value: Value, key: Value) -> Result<Value, String> {
        match value {
            Value::List(id) => {
                let items = self.list(id)?;
                Ok(items[index(&key, items.len())?].clone())
            }
            Value::Dict(id) => self.dict(id)?.get(&Key::new(key)?).cloned().ok_or_else(|| "dictionary key not found".into()),
            Value::Str(s) => {
                let n = index(&key, s.chars().count())?;
                Ok(Value::Str(s.chars().nth(n).expect("validated character index").to_string()))
            }
            v => Err(format!("{} is not indexable", v.type_name())),
        }
    }
    pub fn set_index(&mut self, collection: Value, key: Value, value: Value) -> Result<(), String> {
        match collection {
            Value::List(id) => {
                let items = self.list_mut(id)?;
                let idx = index(&key, items.len())?;
                items[idx] = value;
                Ok(())
            }
            Value::Dict(id) => {
                self.dict_mut(id)?.set(Key::new(key)?, value);
                Ok(())
            }
            v => Err(format!("{} does not support indexed assignment", v.type_name())),
        }
    }
    pub fn append(&mut self, args: &[Value]) -> Result<Value, String> {
        match args {
            [Value::List(id), value] => { self.list_mut(*id)?.push(value.clone()); Ok(Value::None) }
            [_, _] => Err("append expects a list as its first argument".into()),
            _ => Err("append expects 2 arguments".into()),
        }
    }
    pub fn len(&self, args: &[Value]) -> Result<Value, String> {
        let n: i128 = match args {
            [Value::List(id)] => self.list(*id)?.len() as i128,
            [Value::Dict(id)] => self.dict(*id)?.entries.len() as i128,
            [Value::Str(s)] => s.chars().count() as i128,
            [Value::Range(range)] => {
                if !range.contains_first() { 0 }
                else {
                    let distance = (i128::from(range.stop) - i128::from(range.start)).abs();
                    let step = i128::from(range.step).abs();
                    (distance + step - 1) / step
                }
            }
            [_] => return Err("len expects a list, dict, str or range".into()),
            _ => return Err("len expects 1 argument".into()),
        };
        i64::try_from(n).map(Value::Int).map_err(|_| "length out of range (i64)".into())
    }
    pub fn keys(&mut self, args: &[Value]) -> Result<Value, String> {
        match args {
            [Value::Dict(id)] => {
                let keys = self.dict(*id)?.entries.iter().map(|(key, _)| key.value()).collect();
                Ok(self.new_list(keys))
            }
            [_] => Err("keys expects a dictionary".into()),
            _ => Err("keys expects 1 argument".into()),
        }
    }
    pub fn iterator(&self, value: Value) -> Result<Value, String> {
        let iterator = match value {
            Value::Range(range) if range.step != 0 => IteratorValue::Range(RangeIterator::new(range)),
            Value::List(id) => { self.list(id)?; IteratorValue::List { id, index: 0 } }
            Value::Dict(id) => IteratorValue::Dict { id, index: 0, initial_len: self.dict(id)?.entries.len() },
            Value::Str(value) => IteratorValue::Str { value, byte: 0 },
            v => return Err(format!("{} is not iterable", v.type_name())),
        };
        Ok(Value::Iterator(iterator))
    }
    pub fn next_item(&self, iterator: &mut IteratorValue) -> Result<Option<Value>, String> {
        match iterator {
            IteratorValue::Range(range) => Ok(range.next_item().map(Value::Int)),
            IteratorValue::List { id, index } => {
                let item = self.list(*id)?.get(*index).cloned();
                if item.is_some() { *index += 1; }
                Ok(item)
            }
            IteratorValue::Dict { id, index, initial_len } => {
                let dict = self.dict(*id)?;
                if dict.entries.len() != *initial_len { return Err("dictionary changed size during iteration".into()); }
                let item = dict.entries.get(*index).map(|(key, _)| key.value());
                if item.is_some() { *index += 1; }
                Ok(item)
            }
            IteratorValue::Str { value, byte } => {
                let ch = value.get(*byte..).ok_or_else(|| "invalid string iterator position".to_owned())?.chars().next();
                if let Some(ch) = ch { *byte += ch.len_utf8(); }
                Ok(ch.map(|ch| Value::Str(ch.to_string())))
            }
        }
    }
    pub fn equals(&self, a: Value, b: Value) -> Result<bool, String> {
        let mut pending = vec![(a, b)];
        let mut seen = HashSet::new();
        while let Some((a, b)) = pending.pop() {
            match (a, b) {
                (Value::List(a), Value::List(b)) => {
                    let left = self.list(a)?;
                    let right = self.list(b)?;
                    if a == b || !seen.insert((a, b)) { continue; }
                    if left.len() != right.len() { return Ok(false); }
                    pending.extend(left.iter().cloned().zip(right.iter().cloned()));
                }
                (Value::Dict(a), Value::Dict(b)) => {
                    let left = self.dict(a)?;
                    let right = self.dict(b)?;
                    if a == b || !seen.insert((a, b)) { continue; }
                    if left.entries.len() != right.entries.len() { return Ok(false); }
                    for (key, value) in &left.entries {
                        let other = match right.get(key) { Some(v) => v, None => return Ok(false) };
                        pending.push((value.clone(), other.clone()));
                    }
                }
                (a, b) if operations::equal(&a, &b) => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }
    pub fn format(&self, value: &Value) -> Result<String, String> {
        self.format_value(value, false, 0, &mut HashSet::new())
    }
    fn format_value(&self, value: &Value, nested: bool, depth: usize, path: &mut HashSet<usize>) -> Result<String, String> {
        if depth > 64 { return Ok("...".into()); }
        match value {
            Value::List(id) => {
                if !path.insert(*id) { return Ok("[...]".into()); }
                let mut items = Vec::new();
                for item in self.list(*id)? { items.push(self.format_value(item, true, depth+1, path)?); }
                path.remove(id);
                Ok(format!("[{}]", items.join(", ")))
            }
            Value::Dict(id) => {
                if !path.insert(*id) { return Ok("{...}".into()); }
                let mut items = Vec::new();
                for (key, value) in &self.dict(*id)?.entries {
                    let key = self.format_value(&key.value(), true, depth+1, path)?;
                    let value = self.format_value(value, true, depth+1, path)?;
                    items.push(format!("{key}: {value}"));
                }
                path.remove(id);
                Ok(format!("{{{}}}", items.join(", ")))
            }
            Value::Str(s) if nested => Ok(format!("{s:?}")),
            v => Ok(v.to_string()),
        }
    }
}
