//! VM-owned collection heap with stable handles and iterative mark/sweep.
use super::errors::{Exception, Fault};
use super::operations;
use crate::limits::Budget;
use astra_bytecode::{Builtin, IteratorValue, RangeIterator, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub(super) enum Key {
    None,
    Bool(bool),
    Int(i64),
    Str(String),
}
impl Key {
    fn new(value: Value) -> Result<Self, String> {
        match value {
            Value::None => Ok(Self::None),
            Value::Bool(v) => Ok(Self::Bool(v)),
            Value::Int(v) => Ok(Self::Int(v)),
            Value::Str(v) => Ok(Self::Str(v)),
            v => Err(format!(
                "{} is not a supported dictionary key",
                v.type_name()
            )),
        }
    }
    fn value(&self) -> Value {
        match self {
            Self::None => Value::None,
            Self::Bool(v) => Value::Bool(*v),
            Self::Int(v) => Value::Int(*v),
            Self::Str(v) => Value::Str(v.clone()),
        }
    }
}
#[derive(Default, Clone)]
struct Dictionary {
    entries: Vec<(Key, Value)>,
    index: HashMap<Key, usize>,
}
impl Dictionary {
    // A short ordered scan avoids hashing and a second copy of each tiny map's keys.
    const INLINE: usize = 4;
    fn position(&self, key: &Key) -> Option<usize> {
        if self.entries.len() <= Self::INLINE {
            self.entries.iter().position(|(k, _)| k == key)
        } else {
            self.index.get(key).copied()
        }
    }
    fn set(&mut self, key: Key, value: Value) {
        if let Some(index) = self.position(&key) {
            self.entries[index].1 = value;
        } else {
            if self.entries.len() == Self::INLINE {
                self.index.extend(
                    self.entries
                        .iter()
                        .enumerate()
                        .map(|(i, (k, _))| (k.clone(), i)),
                );
            }
            if self.entries.len() >= Self::INLINE {
                self.index.insert(key.clone(), self.entries.len());
            }
            self.entries.push((key, value));
        }
    }
    fn get(&self, key: &Key) -> Option<&Value> {
        self.position(key).map(|i| &self.entries[i].1)
    }
}
mod astradata;
pub(super) mod astranum;
mod extras;
mod query;
mod sequences;
pub(super) struct Suspension {
    pub function: usize,
    pub ip: usize,
    pub locals: Vec<Option<Value>>,
    pub stack: Vec<Value>,
    pub handlers: Vec<(usize, usize)>,
}
enum State {
    Ready(Box<Suspension>),
    Running,
    Done,
}
// Use canonical constant indices, never per-instance copies of field names.
// The common one-field case fits inside the arena slot without a second allocation.
#[derive(Default)]
enum Fields {
    #[default]
    Empty,
    One(usize, Value),
    Small(Vec<(usize, Value)>),
    Large(HashMap<usize, Value>),
}
impl Fields {
    fn get(&self, key: usize) -> Option<&Value> {
        match self {
            Self::One(k, v) if *k == key => Some(v),
            Self::Small(entries) => entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v),
            Self::Large(map) => map.get(&key),
            _ => None,
        }
    }
    fn set(&mut self, key: usize, value: Value) {
        match self {
            Self::Empty => *self = Self::One(key, value),
            Self::One(k, v) if *k == key => *v = value,
            Self::One(..) => {
                let Self::One(k, v) = std::mem::take(self) else {
                    unreachable!()
                };
                *self = Self::Small(vec![(k, v), (key, value)]);
            }
            Self::Small(entries) => {
                if let Some((_, v)) = entries.iter_mut().find(|(k, _)| *k == key) {
                    *v = value;
                } else if entries.len() < 4 {
                    entries.push((key, value));
                } else {
                    let mut map: HashMap<_, _> = std::mem::take(entries).into_iter().collect();
                    map.insert(key, value);
                    *self = Self::Large(map);
                }
            }
            Self::Large(map) => {
                map.insert(key, value);
            }
        }
    }
}
enum Object {
    Array(astranum::Array),
    Generator(State),
    List(Vec<Value>),
    Dict(Dictionary),
    Instance { class: usize, fields: Fields },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapStats {
    pub array_bytes: usize,
    pub peak_array_bytes: usize,
    pub allocations: usize,
    pub collections: usize,
    pub minor_collections: usize,
    pub reclaimed: usize,
    pub live_objects: usize,
    pub peak_live_objects: usize,
    pub arena_slots: usize,
}
impl Object {
    fn payload(&self) -> usize {
        match self {
            Self::List(v) => v.capacity() * std::mem::size_of::<Value>(),
            Self::Array(a) => a.capacity_bytes(),
            _ => 0,
        }
    }
}

#[derive(Default)]
struct Nursery {
    young: Vec<usize>,
    dirty: HashSet<usize>,
    rounds: u8,
}

pub struct Heap {
    nursery: Option<Nursery>,
    pub(super) array_limit: usize,
    field_offsets: [u8; 32],
    // Only one reclaimed, pointer-free numeric buffer. Never holds VM roots.
    spare_array: std::sync::Mutex<Option<astranum::Array>>,
    objects: Vec<Option<Object>>,
    free: Vec<usize>,
    marks: Vec<bool>,
    work: Vec<usize>,
    stats: HeapStats,
    payload_growth: usize,
    payload_threshold: usize,
    since_collection: usize,
    min_threshold: usize,
    next_threshold: usize,
}
impl Default for Heap {
    fn default() -> Self {
        Self {
            nursery: None,
            array_limit: crate::limits::ARRAY_BYTES,
            spare_array: Default::default(),
            field_offsets: [0; 32],
            objects: Vec::new(),
            free: Vec::new(),
            marks: vec![],
            work: vec![],
            stats: HeapStats::default(),
            payload_growth: 0,
            payload_threshold: 4 << 20,
            since_collection: 0,
            min_threshold: 256,
            next_threshold: 256,
        }
    }
}
fn handle(value: &Value) -> Option<usize> {
    match value {
        Value::Array(id, _)
        | Value::Tuple(id)
        | Value::Bytes(id)
        | Value::Set(id)
        | Value::List(id)
        | Value::Dict(id)
        | Value::Instance(id) => Some(*id),
        Value::Generator(id) | Value::Method { env: id, .. } | Value::Closure { env: id, .. } => {
            Some(*id)
        }
        Value::BoundMethod { receiver, .. } => Some(*receiver),
        Value::Iterator(IteratorValue::List { id, .. } | IteratorValue::Dict { id, .. }) => {
            Some(*id)
        }
        _ => None,
    }
}

fn index(value: &Value, len: usize) -> Result<usize, Fault> {
    if let Value::Int(i) = value {
        if *i >= 0 && (*i as u64) < len as u64 {
            return Ok(*i as usize);
        }
    }
    let i = match value {
        Value::Int(i) => i128::from(*i),
        _ => return Err("sequence index must be an integer".to_owned().into()),
    };
    let len = len as i128;
    let i = if i < 0 { i + len } else { i };
    if i < 0 || i >= len {
        let message = "sequence index out of bounds";
        return Err(Fault::raised(Exception::Index, message));
    }
    Ok(i as usize)
}
impl Heap {
    pub(super) fn list(&self, id: usize) -> Result<&Vec<Value>, String> {
        match self.objects.get(id) {
            Some(Some(Object::List(items))) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    pub(super) fn list_mut(&mut self, id: usize) -> Result<&mut Vec<Value>, String> {
        self.remember(id);
        match self.objects.get_mut(id) {
            Some(Some(Object::List(items))) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    fn dict(&self, id: usize) -> Result<&Dictionary, String> {
        match self.objects.get(id) {
            Some(Some(Object::Dict(dict))) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    fn dict_mut(&mut self, id: usize) -> Result<&mut Dictionary, String> {
        self.remember(id);
        match self.objects.get_mut(id) {
            Some(Some(Object::Dict(dict))) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    pub fn set_threshold(&mut self, threshold: usize) {
        self.min_threshold = threshold.max(1);
        self.next_threshold = self.min_threshold;
    }
    pub fn should_collect(&self) -> bool {
        self.since_collection >= self.next_threshold
            || self.payload_growth >= self.payload_threshold
    }
    pub fn stats(&self) -> HeapStats {
        self.stats
    }
    pub fn environment(&mut self, items: Vec<Value>) -> usize {
        self.allocate(Object::List(items))
    }
    pub fn generator(&mut self, function: usize, locals: Vec<Option<Value>>) -> Value {
        Value::Generator(
            self.allocate(Object::Generator(State::Ready(Box::new(Suspension {
                function,
                locals,
                ip: 0,
                stack: vec![],
                handlers: vec![],
            })))),
        )
    }
    pub fn resume(&mut self, id: usize) -> Result<Option<Box<Suspension>>, String> {
        let Some(Object::Generator(state)) = &mut self.objects[id] else {
            return Err("invalid generator".into());
        };
        match state {
            State::Done => Ok(None),
            State::Running => Err("generator already executing".into()),
            State::Ready(_) => {
                let State::Ready(s) = std::mem::replace(state, State::Running) else {
                    unreachable!()
                };
                Ok(Some(s))
            }
        }
    }
    pub fn suspend(&mut self, id: usize, s: Option<Suspension>) {
        self.remember(id);
        self.objects[id] = Some(Object::Generator(
            s.map_or(State::Done, |v| State::Ready(Box::new(v))),
        ));
    }
    fn allocate(&mut self, object: Object) -> usize {
        // Track the backing allocations most likely to dominate a small heap.
        self.payload_growth = self.payload_growth.saturating_add(object.payload());
        let id = if let Some(id) = self.free.pop() {
            self.objects[id] = Some(object);
            id
        } else {
            let id = self.objects.len();
            self.objects.push(Some(object));
            id
        };
        self.stats.allocations = self.stats.allocations.saturating_add(1);
        self.stats.live_objects += 1;
        self.stats.peak_live_objects = self.stats.peak_live_objects.max(self.stats.live_objects);
        if let Some(n) = &mut self.nursery {
            n.young.push(id);
        }
        self.stats.arena_slots = self.objects.len();
        self.since_collection = self.since_collection.saturating_add(1);
        id
    }
    pub(super) fn enable_nursery(&mut self) {
        self.nursery = Some(Nursery {
            rounds: 7,
            ..Nursery::default()
        });
    }

    // A set mark between collections denotes an old slot. Re-scan the
    // owner on the next minor cycle, even when it is not a direct root.
    fn remember(&mut self, id: usize) {
        if let Some(n) = &mut self.nursery {
            if self.marks.get(id) == Some(&true) {
                n.dirty.insert(id);
            }
        }
    }

    // Called only at instruction boundaries, with all VM roots present.
    pub fn collect<'a>(&mut self, roots: impl IntoIterator<Item = &'a Value>) {
        self.trace(roots, false);
    }

    pub(super) fn collect_auto<'a>(&mut self, roots: impl IntoIterator<Item = &'a Value>) {
        let minor = self.nursery.as_ref().is_some_and(|n| n.rounds < 7)
            && self.payload_growth < self.payload_threshold;
        self.trace(roots, minor);
    }

    fn trace<'a>(&mut self, roots: impl IntoIterator<Item = &'a Value>, minor: bool) {
        let marked = &mut self.marks;
        if !minor {
            marked.clear();
        }
        marked.resize(self.objects.len(), false);
        let pending = &mut self.work;
        fn enqueue(
            marked: &mut [bool],
            pending: &mut Vec<usize>,
            ids: impl IntoIterator<Item = usize>,
        ) {
            for id in ids {
                if id < marked.len() && !marked[id] {
                    marked[id] = true;
                    pending.push(id);
                }
            }
        }
        if let Some(n) = &mut self.nursery {
            if minor {
                pending.extend(n.dirty.drain());
                n.rounds += 1;
            } else {
                n.dirty.clear();
                n.rounds = 0;
            }
        }
        enqueue(marked, pending, roots.into_iter().filter_map(handle));
        while let Some(id) = pending.pop() {
            if let Some(object) = &self.objects[id] {
                match object {
                    Object::Generator(State::Ready(s)) => enqueue(
                        marked,
                        pending,
                        s.stack
                            .iter()
                            .chain(s.locals.iter().flatten())
                            .filter_map(handle),
                    ),
                    Object::Array(_) | Object::Generator(_) => {}
                    Object::List(items) => {
                        enqueue(marked, pending, items.iter().filter_map(handle))
                    }
                    Object::Dict(dict) => enqueue(
                        marked,
                        pending,
                        dict.entries.iter().filter_map(|(_, v)| handle(v)),
                    ),
                    Object::Instance { fields, .. } => match fields {
                        Fields::Empty => {}
                        Fields::One(_, v) => enqueue(marked, pending, handle(v)),
                        Fields::Small(entries) => enqueue(
                            marked,
                            pending,
                            entries.iter().filter_map(|(_, v)| handle(v)),
                        ),
                        Fields::Large(map) => {
                            enqueue(marked, pending, map.values().filter_map(handle))
                        }
                    },
                }
            }
        }
        let mut retained = 0usize;
        let young = self
            .nursery
            .as_ref()
            .map(|n| n.young.as_slice())
            .unwrap_or_default();
        let count = if minor {
            young.len()
        } else {
            self.objects.len()
        };
        for id in (0..count).map(|pos| if minor { young[pos] } else { pos }) {
            let slot = &mut self.objects[id];
            if marked[id] {
                if let Some(obj) = slot {
                    retained = retained.saturating_add(obj.payload());
                }
                continue;
            }
            if let Some(object) = slot.take() {
                if let Object::Array(a) = object {
                    self.stats.array_bytes -= a.bytes();
                    if a.bytes() > 0 && a.capacity_bytes() <= 512 * 1024 {
                        *self.spare_array.get_mut().expect("private heap") = Some(a);
                    }
                }
                self.free.push(id);
                self.stats.live_objects -= 1;
                self.stats.reclaimed = self.stats.reclaimed.saturating_add(1);
            }
        }
        self.stats.collections = self.stats.collections.saturating_add(1);
        if let Some(n) = &mut self.nursery {
            n.young.clear();
        }
        self.since_collection = 0;
        if minor {
            self.stats.minor_collections += 1;
            return;
        }
        self.payload_growth = 0;
        self.payload_threshold = retained.clamp(4 << 20, 32 << 20);
        // Release high-water storage without moving any live handle.
        let live = self.stats.live_objects;
        if self.objects.len() > 4096 && live < self.objects.len() / 4 {
            while matches!(self.objects.last(), Some(None)) {
                self.objects.pop();
            }
            let end = self.objects.len();
            self.free.retain(|&id| id < end);
            self.stats.arena_slots = end;
            self.objects.shrink_to(end.saturating_mul(2));
            self.free.shrink_to(end.max(256));
            marked.truncate(end);
            marked.shrink_to(end.saturating_mul(2));
        }
        if pending.capacity() > 4096 && pending.capacity() / 4 > live {
            pending.shrink_to(live.max(256));
        }
        self.next_threshold = self.min_threshold.max(self.stats.live_objects);
    }
    pub(super) fn dict_entries(&self, id: usize) -> Result<&[(Key, Value)], String> {
        Ok(&self.dict(id)?.entries)
    }
    // Validate the key on every hit: removal, insertion or a different receiver
    // can change the offset even when the same bytecode site is executed.
    pub(super) fn cached_entry(
        &mut self,
        id: usize,
        key: &str,
        cache: &mut Option<usize>,
    ) -> Option<&mut Value> {
        let dict = self.dict_mut(id).ok()?;
        let i = if let Some(i) =
            cache.filter(|&i| matches!(dict.entries.get(i),Some((Key::Str(s),_)) if s==key))
        {
            i
        } else {
            let i = dict.position(&Key::Str(key.to_owned()))?;
            *cache = Some(i);
            i
        };
        Some(&mut dict.entries[i].1)
    }
    pub fn new_instance(&mut self, class: usize) -> Value {
        Value::Instance(self.allocate(Object::Instance {
            class,
            fields: Fields::Empty,
        }))
    }
    pub fn instance_class(&self, id: usize) -> Result<usize, String> {
        match self.objects.get(id) {
            Some(Some(Object::Instance { class, .. })) => Ok(*class),
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn instance_attr(&self, id: usize, name: usize) -> Result<(usize, Option<Value>), String> {
        match self.objects.get(id) {
            Some(Some(Object::Instance { class, fields })) => {
                Ok((*class, fields.get(name).cloned()))
            }
            _ => Err("invalid instance handle".into()),
        }
    }
    // Existing fields only. The caller must check descriptors before access.
    #[inline]
    pub(super) fn field_mut(&mut self, id: usize, key: usize) -> Option<&mut Value> {
        self.remember(id);
        self.field_slot(id, key)
    }

    #[inline]
    pub(super) fn read_integer(&mut self, id: usize, key: usize) -> Option<i64> {
        match self.field_slot(id, key)? {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    #[inline]
    fn field_slot(&mut self, id: usize, key: usize) -> Option<&mut Value> {
        let Object::Instance { fields, .. } = self.objects.get_mut(id)?.as_mut()? else {
            return None;
        };
        match fields {
            Fields::One(k, value) if *k == key => Some(value),
            Fields::Small(entries) => {
                // The same class may initialize fields in different orders.
                // Cache offsets, never values, and check the key on every hit.
                let hint = &mut self.field_offsets[key % 32];
                let mut i = usize::from(*hint);
                if entries.get(i).map(|entry| entry.0) != Some(key) {
                    i = entries.iter().position(|entry| entry.0 == key)?;
                    *hint = i as u8;
                }
                Some(&mut entries[i].1)
            }
            Fields::Large(map) => map.get_mut(&key),
            _ => None,
        }
    }
    pub fn set_instance_attr(
        &mut self,
        id: usize,
        name: usize,
        value: Value,
    ) -> Result<(), String> {
        self.remember(id);
        match self.objects.get_mut(id) {
            Some(Some(Object::Instance { fields, .. })) => {
                fields.set(name, value);
                Ok(())
            }
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn convert(
        &mut self,
        kind: Builtin,
        args: &[Value],
        remaining: &mut Budget,
    ) -> Result<Value, String> {
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        match args {
            [] => {}
            [source] => {
                let Value::Iterator(mut iter) = self.iterator(source.clone())? else {
                    unreachable!()
                };
                let mut count = 0;
                while let Some(v) = self.next_item(&mut iter)? {
                    count += 1;
                    if count > astra_stdlib::MAX_SEQUENCE_ITEMS {
                        return Err("sequence item limit exceeded".into());
                    }
                    if let Some(left) = &mut remaining.left {
                        *left = left.checked_sub(1).ok_or("VM step limit exceeded")?;
                    }
                    match kind {
                        Builtin::Bytes if !matches!(v, Value::Int(0..=255)) => {
                            return Err("bytes expects integers in 0..255".into())
                        }
                        Builtin::Set if !seen.insert(Key::new(v.clone())?) => continue,
                        _ => items.push(v),
                    }
                }
            }
            _ => return Err("expected zero or one iterable".into()),
        }
        let id = self.allocate(Object::List(items));
        Ok(match kind {
            Builtin::Tuple => Value::Tuple(id),
            Builtin::Bytes => Value::Bytes(id),
            Builtin::Set => Value::Set(id),
            _ => unreachable!(),
        })
    }
    pub fn new_bytes(&mut self, bytes: &[u8]) -> Value {
        Value::Bytes(self.allocate(Object::List(
            bytes.iter().map(|b| Value::Int(*b as i64)).collect(),
        )))
    }
    pub fn new_list(&mut self, items: Vec<Value>) -> Value {
        Value::List(self.allocate(Object::List(items)))
    }
    pub fn new_dict(&mut self, items: Vec<Value>) -> Result<Value, String> {
        if items.len() % 2 != 0 {
            return Err("dictionary expects key/value pairs".into());
        }
        let mut dict = Dictionary {
            entries: Vec::with_capacity((items.len() / 2).min(Dictionary::INLINE)),
            ..Default::default()
        };
        let mut values = items.into_iter();
        while let Some(key) = values.next() {
            let value = values
                .next()
                .ok_or_else(|| "missing dictionary value".to_owned())?;
            dict.set(Key::new(key)?, value);
        }
        Ok(Value::Dict(self.allocate(Object::Dict(dict))))
    }
    pub fn truthy(&self, value: &Value) -> Result<bool, String> {
        match value {
            Value::Tuple(id) | Value::Bytes(id) | Value::Set(id) | Value::List(id) => {
                Ok(!self.list(*id)?.is_empty())
            }
            Value::Dict(id) => Ok(!self.dict(*id)?.entries.is_empty()),
            v => Ok(v.truthy()),
        }
    }
    pub fn get_index(&self, value: Value, key: Value) -> Result<Value, Fault> {
        match value {
            Value::Tuple(id) | Value::Bytes(id) | Value::List(id) => {
                let items = self.list(id)?;
                Ok(items[index(&key, items.len())?].clone())
            }
            Value::Dict(id) => self
                .dict(id)?
                .get(&Key::new(key)?)
                .cloned()
                .ok_or_else(|| Fault::raised(Exception::Key, "dictionary key not found")),
            Value::Str(s) => {
                let n = index(&key, s.chars().count())?;
                Ok(Value::Str(
                    s.chars()
                        .nth(n)
                        .expect("validated character index")
                        .to_string(),
                ))
            }
            v => Err(format!("{} is not indexable", v.type_name()).into()),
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
            v => Err(format!(
                "{} does not support indexed assignment",
                v.type_name()
            )),
        }
    }
    pub fn append(&mut self, args: &[Value]) -> Result<Value, String> {
        match args {
            [Value::List(id), value] => {
                let items = self.list_mut(*id)?;
                let old = items.capacity();
                items.push(value.clone());
                let extra = (items.capacity() - old) * std::mem::size_of::<Value>();
                self.payload_growth = self.payload_growth.saturating_add(extra);
                Ok(Value::None)
            }
            [_, _] => Err("append expects a list as its first argument".into()),
            _ => Err("append expects 2 arguments".into()),
        }
    }
    pub fn len(&self, args: &[Value]) -> Result<Value, String> {
        let n: i128 = match args {
            [Value::Tuple(id) | Value::Set(id) | Value::Bytes(id) | Value::List(id)] => {
                self.list(*id)?.len() as i128
            }
            [v @ Value::Array(..)] => self.array_len(v)? as i128,
            [Value::Dict(id)] => self.dict(*id)?.entries.len() as i128,
            [Value::Str(s)] => s.chars().count() as i128,
            [Value::Range(range)] => {
                if !range.contains_first() {
                    0
                } else {
                    let distance = (i128::from(range.stop) - i128::from(range.start)).abs();
                    let step = i128::from(range.step).abs();
                    (distance + step - 1) / step
                }
            }
            [_] => return Err("len expects a list, dict, str or range".into()),
            _ => return Err("len expects 1 argument".into()),
        };
        i64::try_from(n)
            .map(Value::Int)
            .map_err(|_| "length out of range (i64)".into())
    }
    pub fn keys(&mut self, args: &[Value]) -> Result<Value, String> {
        match args {
            [Value::Dict(id)] => {
                let keys = self
                    .dict(*id)?
                    .entries
                    .iter()
                    .map(|(key, _)| key.value())
                    .collect();
                Ok(self.new_list(keys))
            }
            [_] => Err("keys expects a dictionary".into()),
            _ => Err("keys expects 1 argument".into()),
        }
    }
    pub fn iterator(&self, value: Value) -> Result<Value, String> {
        let iterator = match value {
            Value::Range(range) if range.step != 0 => {
                IteratorValue::Range(RangeIterator::new(range))
            }
            Value::Tuple(id) | Value::Bytes(id) | Value::Set(id) | Value::List(id) => {
                self.list(id)?;
                IteratorValue::List { id, index: 0 }
            }
            Value::Dict(id) => IteratorValue::Dict {
                id,
                index: 0,
                initial_len: self.dict(id)?.entries.len(),
            },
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
                if item.is_some() {
                    *index += 1;
                }
                Ok(item)
            }
            IteratorValue::Dict {
                id,
                index,
                initial_len,
            } => {
                let dict = self.dict(*id)?;
                if dict.entries.len() != *initial_len {
                    return Err("dictionary changed size during iteration".into());
                }
                let item = dict.entries.get(*index).map(|(key, _)| key.value());
                if item.is_some() {
                    *index += 1;
                }
                Ok(item)
            }
            IteratorValue::Str { value, byte } => {
                let ch = value
                    .get(*byte..)
                    .ok_or_else(|| "invalid string iterator position".to_owned())?
                    .chars()
                    .next();
                if let Some(ch) = ch {
                    *byte += ch.len_utf8();
                }
                Ok(ch.map(|ch| Value::Str(ch.to_string())))
            }
        }
    }
    pub fn equals(&self, a: Value, b: Value) -> Result<bool, String> {
        let mut pending = vec![(a, b)];
        let mut seen = HashSet::new();
        while let Some((a, b)) = pending.pop() {
            match (a, b) {
                (Value::Set(a), Value::Set(b)) => {
                    let keys = |id| {
                        self.list(id)?
                            .iter()
                            .cloned()
                            .map(Key::new)
                            .collect::<Result<HashSet<_>, String>>()
                    };
                    if keys(a)? != keys(b)? {
                        return Ok(false);
                    }
                }
                (Value::Tuple(a), Value::Tuple(b))
                | (Value::Bytes(a), Value::Bytes(b))
                | (Value::List(a), Value::List(b)) => {
                    let left = self.list(a)?;
                    let right = self.list(b)?;
                    if a == b || !seen.insert((a, b)) {
                        continue;
                    }
                    if left.len() != right.len() {
                        return Ok(false);
                    }
                    pending.extend(left.iter().cloned().zip(right.iter().cloned()));
                }
                (Value::Dict(a), Value::Dict(b)) => {
                    let left = self.dict(a)?;
                    let right = self.dict(b)?;
                    if a == b || !seen.insert((a, b)) {
                        continue;
                    }
                    if left.entries.len() != right.entries.len() {
                        return Ok(false);
                    }
                    for (key, value) in &left.entries {
                        let other = match right.get(key) {
                            Some(v) => v,
                            None => return Ok(false),
                        };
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
        self.format_value(value, false, 0, &mut HashSet::new(), &mut 8_388_608)
    }
    fn format_value(
        &self,
        value: &Value,
        nested: bool,
        depth: usize,
        path: &mut HashSet<usize>,
        remaining: &mut usize,
    ) -> Result<String, String> {
        // Account for each visit, including repeated edges of acyclic shared graphs.
        let cost = match value {
            Value::Str(s) => s.len().saturating_add(4),
            _ => 32,
        };
        *remaining = remaining
            .checked_sub(cost)
            .ok_or("formatted value exceeds work limit")?;
        if depth > 64 {
            return Ok("...".into());
        }
        match value {
            v @ Value::Array(..) => self.array_display(v, remaining),
            Value::Tuple(id) | Value::Bytes(id) | Value::Set(id) | Value::List(id) => {
                if !path.insert(*id) {
                    return Ok("[...]".into());
                }
                let mut items = Vec::new();
                for item in self.list(*id)? {
                    items.push(self.format_value(item, true, depth + 1, path, remaining)?);
                }
                path.remove(id);
                let content = items.join(", ");
                Ok(match value {
                    Value::Tuple(_) => {
                        format!("({content}{})", if items.len() == 1 { "," } else { "" })
                    }
                    Value::Set(_) if items.is_empty() => "set()".into(),
                    Value::Set(_) => format!("{{{content}}}"),
                    Value::Bytes(_) => format!("bytes([{content}])"),
                    _ => format!("[{content}]"),
                })
            }
            Value::Dict(id) => {
                if !path.insert(*id) {
                    return Ok("{...}".into());
                }
                let mut items = Vec::new();
                for (key, value) in &self.dict(*id)?.entries {
                    let key = self.format_value(&key.value(), true, depth + 1, path, remaining)?;
                    let value = self.format_value(value, true, depth + 1, path, remaining)?;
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

impl Heap {
    pub(super) fn check_collection(
        &self,
        value: &Value,
        expected: &str,
        budget: &mut Budget,
    ) -> Result<(), String> {
        if let Some(msg) = self.mismatch(value, expected, budget, 0)? {
            return Err(msg);
        }
        Ok(())
    }
    fn mismatch(
        &self,
        v: &Value,
        t: &str,
        budget: &mut Budget,
        depth: u8,
    ) -> Result<Option<String>, String> {
        if depth > 8 {
            return Err("type nesting exceeds 8".into());
        }
        super::native::charge(budget, 1)?;
        if t == "Any" || t == v.type_name() {
            return Ok(None);
        }
        let mismatch = || Some(format!("expected {t}, got {}", v.type_name()));
        let Some((name, inner)) = t.strip_suffix(']').and_then(|x| x.split_once('[')) else {
            return Ok(mismatch());
        };
        let split = || {
            let mut level = 0i32;
            for (i, c) in inner.char_indices() {
                match c {
                    '[' => level += 1,
                    ']' => level -= 1,
                    ',' if level == 0 => return Ok((&inner[..i], &inner[i + 1..])),
                    _ => {}
                }
            }
            Err("invalid binary type annotation")
        };
        match (name, v) {
            ("Optional", Value::None) => return Ok(None),
            ("Optional", _) => return self.mismatch(v, inner, budget, depth + 1),
            ("Union", _) => {
                let (a, b) = split()?;
                if self.mismatch(v, a, budget, depth + 1)?.is_some()
                    && self.mismatch(v, b, budget, depth + 1)?.is_some()
                {
                    return Ok(mismatch());
                }
            }
            ("list", Value::List(id)) | ("tuple", Value::Tuple(id)) | ("set", Value::Set(id)) => {
                for (i, item) in self.list(*id)?.iter().enumerate() {
                    if let Some(msg) = self.mismatch(item, inner, budget, depth + 1)? {
                        return Ok(Some(format!("{t} entry {i}: {msg}")));
                    }
                }
            }
            ("dict", Value::Dict(id)) => {
                let (kt, vt) = split()?;
                for (i, (key, item)) in self.dict(*id)?.entries.iter().enumerate() {
                    let actual = match key {
                        Key::None => "None",
                        Key::Bool(_) => "bool",
                        Key::Int(_) => "int",
                        Key::Str(_) => "str",
                    };
                    super::native::charge(budget, 1)?;
                    if kt != "Any" && kt != actual {
                        return Ok(Some(format!("{t} entry {i}: expected {kt}, got {actual}")));
                    }
                    if let Some(msg) = self.mismatch(item, vt, budget, depth + 1)? {
                        return Ok(Some(format!("{t} entry {i}: {msg}")));
                    }
                }
            }
            _ => return Ok(mismatch()),
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remembered_owner_keeps_young_children_alive() {
        let mut h = Heap::default();
        h.enable_nursery();
        let owner = h.new_list(vec![]);
        let root = h.new_list(vec![owner.clone()]);
        h.collect_auto([&root]);
        let child = h.new_list(vec![]);
        h.append(&[owner.clone(), child]).unwrap();
        h.new_list(vec![]);
        h.collect_auto([&root]);
        assert_eq!(h.stats().live_objects, 3);
        assert_eq!(h.stats().minor_collections, 1);
        let other = h.new_list(vec![]);
        h.append(&[owner, other]).unwrap();
        h.collect_auto([&root]);
        assert_eq!(h.stats().live_objects, 4);
        h.collect(std::iter::empty());
        assert_eq!(h.stats().live_objects, 0);
    }

    #[test]
    fn reclaim_peak_and_deduplicate_shared_edges() {
        let mut heap = Heap::default();
        let child = heap.new_list(vec![]);
        let root = heap.new_list(vec![child; 8192]);
        for _ in 0..5000 {
            heap.new_list(vec![]);
        }
        heap.collect([&root]);
        assert_eq!(heap.stats().live_objects, 2);
        assert_eq!(heap.stats().arena_slots, 2);
        assert!(heap.work.capacity() < 100);
        assert!(heap.free.is_empty());
        heap.new_list(vec![]);
        heap.collect([&root]);
        assert_eq!(heap.stats().live_objects, 2);
    }

    #[test]
    fn large_list_triggers_early_collection() {
        let mut heap = Heap::default();
        let count = (4 << 20) / std::mem::size_of::<Value>() + 1;
        heap.new_list(Vec::with_capacity(count));
        assert!(heap.should_collect());
        heap.collect(std::iter::empty());
        assert!(!heap.should_collect());
    }

    #[test]
    fn field_cache_rechecks_order_and_collisions() {
        let mut heap = Heap::default();
        for keys in [[1, 2, 33], [2, 33, 1], [33, 1, 2]] {
            let Value::Instance(id) = heap.new_instance(0) else {
                unreachable!()
            };
            for key in keys {
                heap.set_instance_attr(id, key, Value::Int(key as i64))
                    .unwrap();
            }
            for key in [1, 33, 1, 2, 2] {
                assert_eq!(
                    heap.field_mut(id, key).cloned(),
                    Some(Value::Int(key as i64))
                );
            }
            assert!(heap.field_mut(id, 65).is_none());
        }
    }

    #[test]
    fn mark_sweep_reclaims_cycles_and_reuses_slots() {
        let mut heap = Heap::default();
        let a = heap.new_list(vec![]);
        let b = heap.new_list(vec![a.clone()]);
        heap.append(&[a.clone(), b]).unwrap();
        heap.collect([&a]);
        assert_eq!(heap.stats().live_objects, 2);
        heap.collect(std::iter::empty());
        assert_eq!(heap.stats().live_objects, 0);
        assert_eq!(heap.stats().reclaimed, 2);
        let _new = heap.new_list(vec![]);
        assert_eq!(heap.stats().arena_slots, 2);
    }
    #[test]
    fn iterative_mark_walk_preserves_deep_graph_and_iterator_root() {
        let mut heap = Heap::default();
        let mut root = heap.new_list(vec![]);
        for _ in 0..300 {
            root = heap.new_list(vec![root]);
        }
        let iterator = heap.iterator(root).unwrap();
        heap.collect([&iterator]);
        assert_eq!(heap.stats().live_objects, 301);
        heap.collect(std::iter::empty());
        assert_eq!(heap.stats().live_objects, 0);
    }
}
