pub mod aot;
mod automation;
mod session;
pub use session::Session;
mod heap;
#[cfg(feature = "jit")]
mod jit;
mod native;
mod operations;
mod parallel;
mod quick;
mod registers;
use heap::Heap;
pub use heap::HeapStats;

use astra_bytecode::{verify, Builtin, Location, Op, Program, RangeValue, Value};
use std::{fmt, io::Write};

// Cache function indices only. A class index into a Vec cannot be usize::MAX.
#[derive(Clone, Copy)]
struct MethodCache {
    entries: [(usize, usize); 4],
}

impl MethodCache {
    const EMPTY: Self = Self {
        entries: [(usize::MAX, 0); 4],
    };

    fn get(cache: &[Self], key: usize, class: usize) -> Option<usize> {
        let entry = cache.get(key)?;
        for &(owner, function) in &entry.entries {
            if owner == class {
                return Some(function);
            }
        }
        None
    }

    fn insert(&mut self, class: usize, function: usize) {
        // Three stable slots plus a rolling tail for more than four classes.
        let slot = self
            .entries
            .iter()
            .position(|e| e.0 == class || e.0 == usize::MAX)
            .unwrap_or(self.entries.len() - 1);
        self.entries[slot] = (class, function);
    }
}

const DEFAULT_CALL_LIMIT: usize = 256;
// Bound retained memory; larger/deeper frames are freed normally.
const LOCAL_POOL_LIMIT: usize = 32;
const LOCAL_POOL_MAX_SLOTS: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub location: Location,
    pub message: String,
}
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.location.line, self.location.column, self.message
        )
    }
}
impl std::error::Error for RuntimeError {}

enum FrameExit {
    Generator {
        id: usize,
        slot: usize,
        local: bool,
        exit: usize,
    },
    Normal,
    Setter,
    Construct(Value),
    Module(usize),
}
impl FrameExit {
    fn root(&self) -> Option<&Value> {
        match self {
            Self::Construct(value) => Some(value),
            _ => None,
        }
    }
}
struct Handler {
    frame: usize,
    stack_len: usize,
    target: usize,
}
struct Frame {
    function: Option<usize>,
    ip: usize,
    stack_base: usize,
    locals: Vec<Option<Value>>,
    exit: FrameExit,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecutionStats {
    pub instructions: u64,
    pub specialized: u64,
    pub jit_iterations: u64,
    pub heap: HeapStats,
}
pub struct Vm<'a> {
    program: &'a Program,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    frames: Vec<Frame>,
    local_pool: Vec<Vec<Option<Value>>>,
    host: automation::Host,
    native_state: astra_stdlib::State,
    heap: Heap,
    field_keys: Vec<usize>,
    guarded_writes: Vec<bool>,
    module_states: Vec<u8>,
    object_limit: Option<usize>,
    call_limit: usize,
    remaining: Option<u64>,
    specialize: bool,
    #[cfg(feature = "jit")]
    jit: bool,
}
impl<'a> Vm<'a> {
    pub fn new(program: &'a Program) -> Self {
        let globals = program
            .globals
            .iter()
            .map(
                |name| match name.rsplit("::").next().unwrap_or(name.as_str()) {
                    "tuple" => Some(Value::Builtin(Builtin::Tuple)),
                    "bytes" => Some(Value::Builtin(Builtin::Bytes)),
                    "set" => Some(Value::Builtin(Builtin::Set)),
                    "range" => Some(Value::Builtin(Builtin::Range)),
                    "len" => Some(Value::Builtin(Builtin::Len)),
                    "append" => Some(Value::Builtin(Builtin::Append)),
                    "keys" => Some(Value::Builtin(Builtin::Keys)),
                    name if astra_bytecode::Utility::lookup(name).is_some() => {
                        Some(Value::Builtin(Builtin::Utility(
                            astra_bytecode::Utility::lookup(name).unwrap(),
                        )))
                    }
                    name => astra_bytecode::exception_tag(name)
                        .map(|tag| Value::Builtin(Builtin::Exception(tag))),
                },
            )
            .collect();
        Self {
            program,
            stack: Vec::new(),
            globals,
            frames: vec![Frame {
                function: None,
                ip: 0,
                stack_base: 0,
                locals: Vec::new(),
                exit: FrameExit::Normal,
            }],
            local_pool: Vec::new(),
            host: Default::default(),
            native_state: astra_stdlib::State::default(),
            object_limit: None,
            call_limit: DEFAULT_CALL_LIMIT,
            remaining: None,
            specialize: true,
            #[cfg(feature = "jit")]
            jit: false,
            heap: Heap::default(),
            // First occurrence remains stable when the REPL appends constants.
            // A write may invoke a setter or violate a contract. Keep these names on
            // the ordinary dispatcher even when the receiver changes at a hot site.
            guarded_writes: {
                let mut names = std::collections::HashSet::new();
                for c in &program.classes {
                    names.extend(c.rules.finals.iter().map(String::as_str));
                    names.extend(c.properties.iter().map(|p| p.name.as_str()));
                    if c.interface {
                        names.extend(c.methods.iter().map(|(n, _)| n.as_str()));
                    }
                }
                if names.is_empty() {
                    vec![]
                } else {
                    program
                        .constants
                        .iter()
                        .map(|v| matches!(v,Value::Str(s) if names.contains(s.as_str())))
                        .collect()
                }
            },
            field_keys: if program.classes.is_empty() {
                Vec::new()
            } else {
                let mut names = std::collections::HashMap::new();
                program
                    .constants
                    .iter()
                    .enumerate()
                    .map(|(i, v)| match v {
                        Value::Str(s) => *names.entry(s.as_str()).or_insert(i),
                        _ => i,
                    })
                    .collect()
            },
            module_states: vec![0; program.modules.len()],
        }
    }
    pub fn with_services(mut self, net: bool, db: bool, max_file: Option<usize>) -> Self {
        self.host.net = net;
        self.host.db = db;
        self.host.max_file = max_file;
        self
    }
    pub fn with_host(mut self, io: bool, gui: bool, args: Vec<String>) -> Self {
        self.host.io = io;
        self.host.gui = gui;
        self.host.args = args;
        self
    }
    #[cfg(feature = "jit")]
    pub fn with_jit(mut self, enabled: bool) -> Self {
        self.jit = enabled;
        self
    }

    pub fn with_generational_gc(mut self) -> Self {
        self.heap.enable_nursery();
        self
    }

    pub fn with_specialization(mut self, enabled: bool) -> Self {
        self.specialize = enabled;
        self
    }
    pub fn with_step_limit(mut self, limit: u64) -> Self {
        self.remaining = Some(limit);
        self
    }
    pub fn with_array_limit(mut self, n: usize) -> Self {
        self.heap.array_limit = n;
        self
    }
    pub fn with_object_limit(mut self, n: usize) -> Self {
        self.object_limit = Some(n);
        self
    }
    pub fn with_call_limit(mut self, limit: usize) -> Self {
        self.call_limit = limit;
        self
    }
    pub fn with_gc_threshold(mut self, threshold: usize) -> Self {
        self.heap.set_threshold(threshold);
        self
    }
    // Keep attempt/fallback restricted to its documented failures.
    #[cold]
    fn recover(&mut self, handlers: &mut Vec<Handler>, message: &str) -> bool {
        let name = match message {
            "integer overflow (i64)" | "decimal overflow" | "non-finite floating-point result" => {
                "OverflowError"
            }
            "division by zero" => "ZeroDivisionError",
            "dictionary key not found" => "KeyError",
            "sequence index out of bounds" => "IndexError",
            _ => return false,
        };
        self.catch_error(handlers, name, message)
    }
    fn catch_error(&mut self, handlers: &mut Vec<Handler>, name: &str, message: &str) -> bool {
        while let Some(h) = handlers.pop() {
            let code = self.frames[h.frame]
                .function
                .map_or(&self.program.code, |id| &self.program.functions[id].code);
            if code[h.target].op != Op::Recover {
                self.unwind(
                    h,
                    Value::Exception(astra_bytecode::exception_tag(name).unwrap(), message.into()),
                );
                return true;
            }
        }
        false
    }
    fn unwind(&mut self, handler: Handler, value: Value) {
        // No allocation or GC between popping the payload and rooting it again.
        for frame in self.frames.drain(handler.frame + 1..) {
            if let FrameExit::Generator { id, .. } = frame.exit {
                self.heap.suspend(id, None);
            }
            if let FrameExit::Module(id) = frame.exit {
                self.module_states[id] = 0;
                for (_, slot) in &self.program.modules[id].exports {
                    self.globals[*slot] = None;
                }
            }
        }
        self.stack.truncate(handler.stack_len);
        self.stack.push(value);
        self.frames[handler.frame].ip = handler.target;
    }
    fn trace(&self, mut error: RuntimeError) -> RuntimeError {
        for frame in self.frames.iter().rev().take(16) {
            if let Some(f) = frame.function.and_then(|id| self.program.functions.get(id)) {
                if let Some(ins) = f.code.get(frame.ip.saturating_sub(1)) {
                    error.message.push_str(&format!(
                        "\n  at {} ({}:{})",
                        f.name, ins.location.line, ins.location.column
                    ));
                }
            }
        }
        error
    }
    pub fn run(self, output: &mut impl Write) -> Result<(), RuntimeError> {
        self.run_with_stats(output).map(|_| ())
    }
    pub fn run_with_stats(
        mut self,
        output: &mut impl Write,
    ) -> Result<ExecutionStats, RuntimeError> {
        self.execute(output, |_, _, _, _| Ok(()))
            .map_err(|e| self.trace(e))
    }
    pub fn run_observed(
        mut self,
        output: &mut impl Write,
        observer: impl FnMut(Location, Op, usize, &[Value]) -> Result<(), String>,
    ) -> Result<ExecutionStats, RuntimeError> {
        self.specialize = false;
        self.execute(output, observer).map_err(|e| self.trace(e))
    }
    fn accessor(
        &mut self,
        receiver: usize,
        function: usize,
        arg: Option<Value>,
        setter: bool,
    ) -> Result<(), &'static str> {
        if self.frames.len() > self.call_limit {
            return Err("VM call depth limit exceeded");
        }
        let mut locals = self.local_pool.pop().unwrap_or_default();
        locals.resize_with(self.program.functions[function].locals.len(), || None);
        locals[0] = Some(Value::Instance(receiver));
        let exit = if let Some(value) = arg {
            locals[1] = Some(value);
            if setter {
                FrameExit::Setter
            } else {
                FrameExit::Normal
            }
        } else {
            FrameExit::Normal
        };
        self.frames.push(Frame {
            function: Some(function),
            ip: 0,
            stack_base: self.stack.len(),
            locals,
            exit,
        });
        Ok(())
    }
    fn next_method(&self, object: &Value, key: &str) -> Result<Value, String> {
        let (owner, name) = key.split_once(':').ok_or("invalid super lookup")?;
        let owner = owner.parse::<usize>().map_err(|_| "invalid super owner")?;
        let class = match object {
            Value::Instance(i) => self.heap.instance_class(*i)?,
            Value::Class(i) => *i,
            _ => return Err("invalid super receiver".into()),
        };
        let order = &self.program.classes[class].rules.order;
        let start = if owner == class {
            0
        } else {
            order
                .iter()
                .position(|i| *i == owner)
                .ok_or("unrelated base")?
                + 1
        };
        for &i in &order[start..] {
            let base = &self.program.classes[i];
            let Some((_, f)) = base.methods.iter().find(|(n, _)| n == name) else {
                continue;
            };
            if base.rules.bases.iter().any(|&b| {
                self.program.classes[b]
                    .methods
                    .iter()
                    .any(|(_, id)| id == f)
            }) {
                continue;
            }
            if base.class_methods.contains(f) {
                return Ok(Value::ClassMethod {
                    class,
                    function: *f,
                });
            }
            if base.statics.contains(f) {
                return Ok(Value::Function(*f));
            }
            if let Value::Instance(receiver) = object {
                return Ok(base.bind(class, *receiver, *f));
            }
            return Err("super instance method needs an instance".into());
        }
        Err(format!("unknown super method '{name}'"))
    }

    fn operator(&mut self, op: Op, receiver: usize, rhs: &Value) -> Result<bool, String> {
        let name = match op {
            Op::Add => "__add__",
            Op::Sub => "__sub__",
            Op::Mul => "__mul__",
            Op::Div => "__truediv__",
            Op::FloorDiv => "__floordiv__",
            Op::Mod => "__mod__",
            Op::Pow => "__pow__",
            Op::Eq => "__eq__",
            Op::Ne => "__ne__",
            Op::Lt => "__lt__",
            Op::Le => "__le__",
            Op::Gt => "__gt__",
            Op::Ge => "__ge__",
            _ => return Ok(false),
        };
        let class = &self.program.classes[self.heap.instance_class(receiver)?];
        let Some(&(_, id)) = class.methods.iter().find(|(n, _)| n == name) else {
            return Ok(false);
        };
        let f = &self.program.functions[id];
        if f.arity != 2
            || f.generator
            || class.statics.contains(&id)
            || class.class_methods.contains(&id)
        {
            return Err("operator requires a binary instance method".into());
        }
        self.accessor(receiver, id, Some(rhs.clone()), false)?;
        Ok(true)
    }

    fn collect_roots(&mut self, force: bool) {
        let roots = self
            .stack
            .iter()
            .chain(self.globals.iter().flatten())
            .chain(
                self.frames
                    .iter()
                    .flat_map(|frame| frame.locals.iter().flatten().chain(frame.exit.root())),
            );
        if force {
            self.heap.collect(roots);
        } else {
            self.heap.collect_auto(roots);
        }
    }
    fn execute(
        &mut self,
        output: &mut impl Write,
        mut observer: impl FnMut(Location, Op, usize, &[Value]) -> Result<(), String>,
    ) -> Result<ExecutionStats, RuntimeError> {
        let verified = verify(self.program).map_err(|e| RuntimeError {
            location: e.location,
            message: format!("invalid bytecode: {}", e.message),
        })?;
        self.stack.reserve(verified.max_stack);
        let mut location = Location { line: 1, column: 1 };
        let mut instructions = 0u64;
        let mut fast = None;
        let mut warmup = if self.specialize && self.remaining.is_none() {
            64u64
        } else {
            u64::MAX
        };
        let mut handlers = Vec::new();
        // Cache metadata only. Instance fields always take priority over a method.
        let mut method_cache = if self.program.classes.is_empty() {
            Vec::new()
        } else {
            vec![MethodCache::EMPTY; self.program.constants.len().min(1024)]
        };
        loop {
            if self.heap.should_collect()
                || self
                    .object_limit
                    .is_some_and(|limit| self.heap.stats().live_objects > limit)
            {
                self.collect_roots(self.object_limit.is_some());
                if self
                    .object_limit
                    .is_some_and(|limit| self.heap.stats().live_objects > limit)
                {
                    return Err(RuntimeError {
                        location,
                        message: "VM live object limit exceeded".into(),
                    });
                }
            }
            if instructions >= warmup {
                let cache = fast.get_or_insert_with(|| quick::Cache::warm(self.program));
                cache.batch(self, &mut instructions, &method_cache);
                warmup = 0;
            }
            let frame_index = self.frames.len() - 1;
            let frame = &self.frames[frame_index];
            let code = match frame.function {
                Some(id) => &self.program.functions[id].code,
                None => &self.program.code,
            };
            let instruction = *code.get(frame.ip).ok_or_else(|| RuntimeError {
                location,
                message: "instruction pointer out of bounds".to_owned(),
            })?;
            let base = frame.stack_base;
            let code_len = code.len();
            location = instruction.location;
            let fail = |message: &str| RuntimeError {
                location,
                message: message.to_owned(),
            };
            observer(location, instruction.op, frame_index, &self.stack[base..])
                .map_err(|e| fail(&e))?;
            if let Some(remaining) = &mut self.remaining {
                if *remaining == 0 {
                    return Err(fail("VM step limit exceeded"));
                }
                *remaining -= 1;
            }
            self.frames[frame_index].ip += 1;
            instructions = instructions.saturating_add(1);
            match instruction.op {
                Op::CheckType(k) => {
                    let Value::Str(expected) = &self.program.constants[k] else {
                        return Err(fail("invalid type guard"));
                    };
                    let v = self
                        .stack
                        .last()
                        .ok_or_else(|| fail("missing typed value"))?;
                    if expected.ends_with(']') {
                        self.heap
                            .check_collection(v, expected, &mut self.remaining)
                            .map_err(|e| fail(&e))?;
                        continue;
                    }
                    if let Some(suffix) = expected.strip_prefix("$ClassT") {
                        let slot = match suffix {
                            "" => 0,
                            s => s
                                .parse::<usize>()
                                .ok()
                                .filter(|&i| i < 8)
                                .ok_or_else(|| fail("invalid type slot"))?,
                        };
                        let key = usize::MAX - slot;
                        let Some(Some(Value::Instance(receiver))) =
                            self.frames[frame_index].locals.first()
                        else {
                            return Err(fail("missing generic receiver"));
                        };
                        let token = match v {
                            Value::Instance(i) => {
                                Value::Class(self.heap.instance_class(*i).map_err(|e| fail(&e))?)
                            }
                            _ => Value::Str(v.type_name().into()),
                        };
                        let (_, binding) = self
                            .heap
                            .instance_attr(*receiver, key)
                            .map_err(|e| fail(&e))?;
                        if let Some(t) = binding {
                            if t != token {
                                return Err(fail("class T mismatch"));
                            }
                        } else {
                            self.heap
                                .set_instance_attr(*receiver, key, token)
                                .map_err(|e| fail(&e))?;
                        }
                        continue;
                    }
                    if expected == "$T" {
                        let frame = &self.frames[frame_index];
                        let id = frame
                            .function
                            .ok_or_else(|| fail("missing generic function"))?;
                        let original = frame
                            .locals
                            .get(self.program.functions[id].arity)
                            .and_then(Option::as_ref)
                            .ok_or_else(|| fail("missing type binding"))?;
                        let same = match (original, v) {
                            (Value::Instance(a), Value::Instance(b)) => {
                                self.heap.instance_class(*a).map_err(|e| fail(&e))?
                                    == self.heap.instance_class(*b).map_err(|e| fail(&e))?
                            }
                            _ => original.type_name() == v.type_name(),
                        };
                        if !same {
                            return Err(fail("generic T mismatch"));
                        }
                        continue;
                    }
                    let mut valid = v.type_name() == expected;
                    if !valid {
                        if let Value::Str(tag) = v {
                            if let Some((class, member)) = tag.rsplit_once('.') {
                                valid = class == expected
                                    && self.program.classes.iter().any(|c| {
                                        c.name == class && c.variants.iter().any(|m| m == member)
                                    });
                            }
                        }
                    }
                    let mut actual = v.type_name();
                    if let Value::Instance(i) = v {
                        let mut id = self.heap.instance_class(*i).map_err(|e| fail(&e))?;
                        actual = &self.program.classes[id].name;
                        loop {
                            let c = &self.program.classes[id];
                            if c.name == *expected
                                || c.rules
                                    .order
                                    .iter()
                                    .any(|&i| self.program.classes[i].name == *expected)
                                || c.contracts
                                    .iter()
                                    .any(|&i| self.program.classes[i].name == *expected)
                            {
                                valid = true;
                                break;
                            }
                            let Some(parent) = c.parent else { break };
                            id = parent;
                        }
                    }
                    if !valid {
                        return Err(fail(&format!("expected {expected}, got {actual}")));
                    }
                }
                Op::Unpack(n) => {
                    let v = pop(&mut self.stack, base, location)?;
                    let items = self
                        .heap
                        .snapshot(&v, &mut self.remaining)
                        .map_err(|e| fail(&e))?;
                    if items.len() != n {
                        return Err(fail("unpack length mismatch"));
                    }
                    self.stack.extend(items);
                }
                Op::Parallel(id) => {
                    let source = pop(&mut self.stack, base, location)?;
                    let cost = self
                        .parallel(id, source, location, output)
                        .map_err(|e| fail(&e))?;
                    instructions = instructions.saturating_add(cost);
                }
                Op::Dup => self.stack.push(self.stack.last().unwrap().clone()),
                Op::DupPair => {
                    let n = self.stack.len();
                    self.stack.extend_from_within(n - 2..);
                }
                Op::Rotate2 | Op::Rotate3 => {
                    let n = self.stack.len()
                        - if matches!(instruction.op, Op::Rotate2) {
                            2
                        } else {
                            3
                        };
                    self.stack[n..].rotate_right(1);
                }
                Op::Closure(function, n) => {
                    let items = self.stack.split_off(self.stack.len() - n);
                    let env = self.heap.environment(items);
                    self.stack.push(Value::Closure { function, env });
                }
                Op::IsException(tag) => {
                    let yes = matches!(self.stack.last(),Some(Value::Exception(t,_)) if tag==*t);
                    self.stack.push(Value::Bool(yes));
                }
                Op::Format(n) => {
                    let start = self.stack.len() - n;
                    let mut out = String::new();
                    for v in &self.stack[start..] {
                        let part = self.heap.format(v).map_err(|e| fail(&e))?;
                        Heap::extend_text(&mut out, &part).map_err(|e| fail(&e))?;
                    }
                    self.stack.truncate(start);
                    self.stack.push(Value::Str(out));
                }
                Op::Slice => {
                    let i = self.stack.len() - 4;
                    let v = self
                        .heap
                        .slice(&self.stack[i..], &mut self.remaining)
                        .map_err(|e| fail(&e))?;
                    self.stack.truncate(i);
                    self.stack.push(v);
                }
                Op::ListPush => {
                    let v = pop(&mut self.stack, base, location)?;
                    let Value::List(id) = self.stack[self.stack.len() - 2] else {
                        return Err(fail("expected comprehension list"));
                    };
                    let a = self.heap.list_mut(id).map_err(|e| fail(&e))?;
                    if a.len() >= astra_stdlib::MAX_SEQUENCE_ITEMS {
                        return Err(fail("comprehension limit exceeded"));
                    }
                    a.push(v);
                }
                Op::Yield => {
                    let v = pop(&mut self.stack, base, location)?;
                    let frame = self.frames.pop().unwrap();
                    let FrameExit::Generator {
                        id, slot, local, ..
                    } = frame.exit
                    else {
                        return Err(fail("yield outside generator"));
                    };
                    // Store relative offsets because a later loop can resume under a different caller.
                    let cut = handlers.partition_point(|h: &Handler| h.frame < frame_index);
                    let saved = handlers
                        .drain(cut..)
                        .map(|h| (h.stack_len - base, h.target))
                        .collect();
                    self.heap.suspend(
                        id,
                        Some(heap::Suspension {
                            function: frame.function.unwrap(),
                            ip: frame.ip,
                            locals: frame.locals,
                            stack: self.stack.split_off(base),
                            handlers: saved,
                        }),
                    );
                    if local {
                        self.frames[frame_index - 1].locals[slot] = Some(v)
                    } else {
                        self.globals[slot] = Some(v)
                    }
                }
                Op::Halt => {
                    return Ok(ExecutionStats {
                        instructions,
                        heap: self.heap.stats(),
                        #[cfg(feature = "jit")]
                        jit_iterations: fast.as_ref().map_or(0, |q| q.engine.iterations),
                        #[cfg(not(feature = "jit"))]
                        jit_iterations: 0,
                        specialized: fast.as_ref().map_or(0, |q| q.hits),
                    })
                }
                Op::Constant(i) => {
                    let v = self
                        .program
                        .constants
                        .get(i)
                        .ok_or_else(|| fail("invalid constant index"))?;
                    self.stack.push(v.clone());
                }
                Op::LoadGlobal(i) => {
                    let slot = self
                        .globals
                        .get(i)
                        .ok_or_else(|| fail("invalid global index"))?;
                    self.stack.push(slot.clone().ok_or_else(|| {
                        let name = &self.program.globals[i]; // verified with the global slot
                        fail(&format!("undefined name '{name}'"))
                    })?);
                }
                Op::StoreGlobal(i) => {
                    let value = pop(&mut self.stack, base, location)?;
                    *self
                        .globals
                        .get_mut(i)
                        .ok_or_else(|| fail("invalid global index"))? = Some(value);
                }
                Op::LoadLocal(i) => {
                    let frame = &self.frames[frame_index];
                    let slot = frame
                        .locals
                        .get(i)
                        .ok_or_else(|| fail("invalid local index"))?;
                    self.stack.push(slot.clone().ok_or_else(|| {
                        let function = frame.function.expect("verified local access");
                        let name = &self.program.functions[function].locals[i];
                        fail(&format!("unbound local '{name}'"))
                    })?);
                }
                Op::StoreLocal(i) => {
                    let value = pop(&mut self.stack, base, location)?;
                    *self.frames[frame_index]
                        .locals
                        .get_mut(i)
                        .ok_or_else(|| fail("invalid local index"))? = Some(value);
                }
                Op::Recover | Op::Pop => {
                    pop(&mut self.stack, base, location)?;
                }
                Op::Try(target) => handlers.push(Handler {
                    frame: frame_index,
                    stack_len: self.stack.len(),
                    target,
                }),
                Op::EndTry => {
                    handlers
                        .pop()
                        .ok_or_else(|| fail("missing exception handler"))?;
                }
                Op::Raise => {
                    let value = pop(&mut self.stack, base, location)?;
                    let Some(handler) = handlers.pop() else {
                        let message = self.heap.format(&value).map_err(|e| fail(&e))?;
                        return Err(fail(&format!("uncaught exception: {message}")));
                    };
                    self.unwind(handler, value);
                }
                Op::Jump(i) => self.frames[frame_index].ip = check_jump(i, code_len, location)?,
                Op::JumpIfFalse(i) | Op::JumpIfTrue(i) => {
                    if self.stack.len() <= base {
                        return Err(fail("stack underflow"));
                    }
                    let truth = self
                        .heap
                        .truthy(self.stack.last().ok_or_else(|| fail("stack underflow"))?)
                        .map_err(|e| fail(&e))?;
                    if truth == matches!(instruction.op, Op::JumpIfTrue(_)) {
                        self.frames[frame_index].ip = check_jump(i, code_len, location)?;
                    }
                }
                Op::Print(count) => {
                    let first = self
                        .stack
                        .len()
                        .checked_sub(count)
                        .filter(|n| *n >= base)
                        .ok_or_else(|| fail("stack underflow"))?;
                    for (index, value) in self.stack[first..].iter().enumerate() {
                        if index > 0 {
                            write!(output, " ").map_err(|e| fail(&e.to_string()))?;
                        }
                        let repr = self.heap.format(value).map_err(|e| fail(&e))?;
                        write!(output, "{repr}").map_err(|e| fail(&e.to_string()))?;
                    }
                    writeln!(output).map_err(|e| fail(&e.to_string()))?;
                    self.stack.truncate(first);
                }
                Op::Call(argc) | Op::CallKw(argc, _) => {
                    let keys: &[String] = match instruction.op {
                        Op::CallKw(_, id) => &self.program.keywords[id],
                        _ => &[],
                    };
                    let count = argc
                        .checked_add(1)
                        .ok_or_else(|| fail("call arity overflow"))?;
                    let first = self
                        .stack
                        .len()
                        .checked_sub(count)
                        .filter(|n| *n >= base)
                        .ok_or_else(|| fail("stack underflow"))?;
                    let mut callee = self.stack[first].clone();
                    let mut argc = argc;
                    if matches!(
                        callee,
                        Value::Builtin(Builtin::Native(
                            astra_bytecode::NativeFunction::TkinterButton
                        ))
                    ) {
                        if !keys.is_empty() {
                            return Err(fail("button expects positional arguments"));
                        }
                        let callback = self
                            .host
                            .button(&self.stack[first + 1..])
                            .map_err(|e| fail(&e))?;
                        self.stack.truncate(first);
                        let Some(cb) = callback else {
                            self.stack.push(Value::None);
                            continue;
                        };
                        callee = cb;
                        self.stack.push(callee.clone());
                        argc = 0;
                    }
                    let mut captured = None;
                    let (id, receiver, exit) = match callee {
                        Value::Closure { function, env } => {
                            captured = Some(env);
                            (function, None, FrameExit::Normal)
                        }
                        Value::Method { env, name } => {
                            if !keys.is_empty() {
                                return Err(fail("methods require positional arguments"));
                            }
                            let Value::Str(method) = &self.program.constants[name] else {
                                return Err(fail("invalid method"));
                            };
                            let receiver = self.heap.list(env).map_err(|e| fail(&e))?[0].clone();
                            let v = self
                                .heap
                                .method(
                                    receiver,
                                    method,
                                    &self.stack[first + 1..],
                                    &mut self.remaining,
                                )
                                .map_err(|e| fail(&e))?;
                            self.stack.truncate(first);
                            self.stack.push(v);
                            continue;
                        }
                        Value::Builtin(builtin) => {
                            if !keys.is_empty() {
                                return Err(fail("native functions require positional arguments"));
                            }
                            let original = self.remaining;
                            let mut retried = false;
                            let result = loop {
                                let args = &self.stack[first + 1..];
                                let result = match builtin {
                                    Builtin::Utility(op) => self.heap.utility(
                                        op,
                                        args,
                                        &mut self.remaining,
                                        self.program,
                                    ),
                                    Builtin::Tuple | Builtin::Bytes | Builtin::Set => {
                                        self.heap.convert(builtin, args, &mut self.remaining)
                                    }
                                    Builtin::Exception(tag) => match args {
                                        [] => Ok(Value::Exception(tag, String::new())),
                                        [Value::Str(s)] => Ok(Value::Exception(tag, s.clone())),
                                        _ => {
                                            Err("exception expects optional message string".into())
                                        }
                                    },
                                    Builtin::Range => build_range(args),
                                    Builtin::Len => self.heap.len(args),
                                    Builtin::Append => self.heap.append(args),
                                    Builtin::Keys => self.heap.keys(args),
                                    Builtin::Native(function) if automation::handles(function) => {
                                        self.host.call(
                                            function,
                                            args,
                                            &mut self.heap,
                                            &mut self.remaining,
                                        )
                                    }
                                    Builtin::Native(function) => native::call(
                                        function,
                                        args,
                                        &mut self.heap,
                                        &mut self.native_state,
                                        &mut self.remaining,
                                    ),
                                };
                                // A byte-budget miss occurs before publishing a buffer. Keep arguments
                                // on the stack and retry once after tracing every live view.
                                if !retried && matches!(&result,Err(e) if e==heap::astranum::MEMORY)
                                {
                                    self.collect_roots(true);
                                    self.remaining = original;
                                    retried = true;
                                    continue;
                                }
                                break result;
                            };
                            let value = match result {
                                Ok(v) => v,
                                Err(e) => {
                                    use astra_bytecode::NativeFunction as F;
                                    let recoverable = matches!(
                                        builtin,
                                        Builtin::Native(F::JsonLoads | F::CsvLoads)
                                    ) || (self.host.io
                                        && matches!(builtin, Builtin::Native(F::IoReadText)));
                                    if recoverable
                                        && !e.contains("limit")
                                        && !e.contains("exceeds")
                                        && !e.contains("budget")
                                    {
                                        if let Some(h) = handlers.last() {
                                            if h.frame == frame_index
                                                && code[h.target].op == Op::Recover
                                            {
                                                let h = handlers.pop().unwrap();
                                                self.stack.truncate(h.stack_len);
                                                self.stack.push(Value::None);
                                                self.frames[frame_index].ip = h.target;
                                                continue;
                                            }
                                        }
                                    }
                                    if matches!(
                                        builtin,
                                        Builtin::Utility(
                                            astra_bytecode::Utility::Query
                                                | astra_bytecode::Utility::Sorted
                                        )
                                    ) && !e.contains("VM step limit")
                                        && self.catch_error(&mut handlers, "ValueError", &e)
                                    {
                                        continue;
                                    }
                                    if let Builtin::Native(fun) = builtin {
                                        use astra_bytecode::NativeModule as M;
                                        let kind = match fun.module() {
                                            M::Sqlite3 if self.host.db => "DatabaseError",
                                            M::Http if self.host.net => "NetworkError",
                                            M::Io | M::Csv | M::Pathlib if self.host.io => {
                                                "OSError"
                                            }
                                            M::Decimal
                                            | M::Base64
                                            | M::Ipaddress
                                            | M::AstraData => "ValueError",
                                            _ => return Err(fail(&e)),
                                        };
                                        if !e.contains("VM step limit")
                                            && !e.contains("requires --allow-")
                                            && self.catch_error(&mut handlers, kind, &e)
                                        {
                                            continue;
                                        }
                                    }
                                    return Err(fail(&e));
                                }
                            };
                            self.stack.truncate(first);
                            self.stack.push(value);
                            continue;
                        }
                        Value::Function(id) => (id, None, FrameExit::Normal),
                        Value::ClassMethod { class, function } => {
                            (function, Some(Value::Class(class)), FrameExit::Normal)
                        }
                        Value::BoundMethod { receiver, function } => {
                            (function, Some(Value::Instance(receiver)), FrameExit::Normal)
                        }
                        Value::Class(class) => {
                            let meta = self
                                .program
                                .classes
                                .get(class)
                                .ok_or_else(|| fail("invalid class index"))?;
                            if !meta.variants.is_empty() {
                                return Err(fail("cannot instantiate enum"));
                            }
                            if meta.rules.abstract_class {
                                return Err(fail("cannot instantiate abstract class"));
                            }
                            if meta.interface {
                                return Err(fail("cannot instantiate an interface"));
                            }
                            if let Some((_, init)) =
                                meta.methods.iter().find(|(name, _)| name == "__init__")
                            {
                                let instance = self.heap.new_instance(class);
                                (
                                    *init,
                                    Some(instance.clone()),
                                    FrameExit::Construct(instance),
                                )
                            } else {
                                if argc != 0 {
                                    return Err(fail(
                                        "class without initializer expects 0 arguments",
                                    ));
                                }
                                let instance = self.heap.new_instance(class);
                                self.stack.truncate(first);
                                self.stack.push(instance);
                                continue;
                            }
                        }
                        v => return Err(fail(&format!("{} is not callable", v.type_name()))),
                    };
                    let function = self
                        .program
                        .functions
                        .get(id)
                        .ok_or_else(|| fail("invalid function index"))?;
                    let offset = usize::from(receiver.is_some());
                    if argc + offset > function.arity
                        || argc + offset + function.defaults.len() < function.arity
                    {
                        return Err(fail(&format!(
                            "{} expects {} arguments, got {argc}",
                            function.name,
                            function.arity.saturating_sub(offset)
                        )));
                    }
                    if self.frames.len() > self.call_limit {
                        return Err(fail("VM call depth limit exceeded"));
                    }
                    // Allocation stays in the main dispatcher so GC and live-object
                    // limits are checked again at the very next safe point.
                    if argc == 1 && keys.is_empty() && self.object_limit.is_none() {
                        if let (FrameExit::Construct(Value::Instance(receiver)), Some(cache)) =
                            (&exit, fast.as_mut())
                        {
                            if let Some(k) = cache.init_field(id) {
                                if self.guarded_writes.get(k) != Some(&true) {
                                    let value = self.stack.pop().unwrap();
                                    self.heap
                                        .set_instance_attr(*receiver, self.field_keys[k], value)
                                        .map_err(|e| fail(&e))?;
                                    self.stack[first] = Value::Instance(*receiver);
                                    let cost = function.code.len() as u64;
                                    instructions += cost;
                                    cache.hits += cost;
                                    continue;
                                }
                            }
                        }
                    }
                    // Move arguments directly from the caller stack into recycled
                    // slots. Never allocate an intermediate argument Vec.
                    let mut locals = self.local_pool.pop().unwrap_or_default();
                    locals.resize_with(function.locals.len(), || None);
                    if keys.is_empty() && argc <= 1 {
                        if let Some(v) = receiver {
                            locals[0] = Some(v);
                        }
                        if argc == 1 {
                            locals[offset] = self.stack.pop();
                        }
                    } else if keys.is_empty() {
                        for (slot, value) in locals
                            .iter_mut()
                            .zip(receiver.into_iter().chain(self.stack.drain(first + 1..)))
                        {
                            *slot = Some(value);
                        }
                    } else {
                        let positional = argc + offset - keys.len();
                        for (i, v) in receiver
                            .into_iter()
                            .chain(self.stack.drain(first + 1..))
                            .enumerate()
                        {
                            let slot = if i < positional {
                                i
                            } else {
                                let key = &keys[i - positional];
                                function.locals[..function.arity]
                                    .iter()
                                    .position(|s| s == key)
                                    .ok_or_else(|| fail(&format!("unknown keyword '{key}'")))?
                            };
                            if locals[slot].replace(v).is_some() {
                                return Err(fail("multiple values for parameter"));
                            }
                        }
                    }
                    if argc + offset < function.arity {
                        let required = function.arity - function.defaults.len();
                        for (i, slot) in locals[..function.arity].iter_mut().enumerate() {
                            if slot.is_none() {
                                if i < required {
                                    return Err(fail(&format!(
                                        "missing argument '{}'",
                                        function.locals[i]
                                    )));
                                }
                                *slot = Some(function.defaults[i - required].clone());
                            }
                        }
                    }
                    self.stack.pop();
                    if let Some(env) = captured {
                        for (slot, v) in locals[function.arity..]
                            .iter_mut()
                            .zip(self.heap.list(env).map_err(|e| fail(&e))?)
                        {
                            *slot = Some(v.clone());
                        }
                    }
                    if function.generator {
                        if !matches!(exit, FrameExit::Normal) {
                            return Err(fail("invalid generator constructor"));
                        }
                        self.stack.push(self.heap.generator(id, locals));
                        continue;
                    }
                    self.frames.push(Frame {
                        function: Some(id),
                        ip: 0,
                        stack_base: first,
                        locals,
                        exit,
                    });
                }
                Op::ImportModule(id) => {
                    let state = *self
                        .module_states
                        .get(id)
                        .ok_or_else(|| fail("invalid module index"))?;
                    if state == 2 {
                        self.stack.push(Value::Module(id));
                    } else if state == 1 {
                        return Err(fail(&format!(
                            "circular import of '{}'",
                            self.program.modules[id].name
                        )));
                    } else {
                        if self.frames.len() > self.call_limit {
                            return Err(fail("VM call depth limit exceeded"));
                        }
                        self.module_states[id] = 1;
                        let init = self.program.modules[id].init;
                        let mut locals = self.local_pool.pop().unwrap_or_default();
                        locals.resize_with(self.program.functions[init].locals.len(), || None);
                        let stack_base = self.stack.len();
                        self.frames.push(Frame {
                            function: Some(init),
                            ip: 0,
                            stack_base,
                            locals,
                            exit: FrameExit::Module(id),
                        });
                    }
                }
                Op::GetAttr(index) => {
                    let name = match &self.program.constants[index] {
                        Value::Str(name) => name,
                        _ => return Err(fail("invalid attribute name")),
                    };
                    let object = pop(&mut self.stack, base, location)?;
                    if let Some(key) = name.strip_prefix("$super:") {
                        let method = self.next_method(&object, key).map_err(|e| fail(&e))?;
                        self.stack.push(method);
                        continue;
                    }
                    let value = match object {
                        Value::Builtin(Builtin::Utility(astra_bytecode::Utility::Dict))
                            if name == "fromkeys" =>
                        {
                            Value::Builtin(Builtin::Utility(astra_bytecode::Utility::FromKeys))
                        }
                        Value::Instance(receiver) => {
                            let (class, field) = self
                                .heap
                                .instance_attr(receiver, self.field_keys[index])
                                .map_err(|e| fail(&e))?;
                            if let Some(prop) = self.program.classes[class].property(name) {
                                self.accessor(receiver, prop.get, None, false)
                                    .map_err(fail)?;
                                continue;
                            }
                            if let Some(value) = field {
                                value
                            } else {
                                let cached = MethodCache::get(&method_cache, index, class);
                                let function = match cached {
                                    Some(id) => id,
                                    _ => {
                                        let id = self.program.classes[class]
                                            .methods
                                            .iter()
                                            .find(|(n, _)| n == name)
                                            .map(|(_, id)| *id)
                                            .ok_or_else(|| {
                                                fail(&format!("unknown attribute '{name}'"))
                                            })?;
                                        if let Some(entry) = method_cache.get_mut(index) {
                                            entry.insert(class, id);
                                        }
                                        id
                                    }
                                };
                                self.program.classes[class].bind(class, receiver, function)
                            }
                        }
                        Value::Class(class) => {
                            let meta = &self.program.classes[class];
                            if !meta.variants.is_empty() {
                                if !meta.variants.contains(name) {
                                    return Err(fail("unknown enum member"));
                                }
                                Value::Str(format!("{}.{name}", meta.name))
                            } else {
                                if self.program.classes[class].interface {
                                    return Err(fail("cannot call an interface stub"));
                                }
                                let (_, id) = self.program.classes[class]
                                    .methods
                                    .iter()
                                    .find(|(n, _)| n == name)
                                    .ok_or_else(|| {
                                        fail(&format!("unknown class attribute '{name}'"))
                                    })?;
                                if self.program.classes[class].class_methods.contains(id) {
                                    Value::ClassMethod {
                                        class,
                                        function: *id,
                                    }
                                } else {
                                    Value::Function(*id)
                                }
                            }
                        }
                        Value::NativeModule(module) => module.attribute(name).ok_or_else(|| {
                            fail(&format!("unknown attribute '{}.{}'", module.name(), name))
                        })?,
                        Value::Module(id) => {
                            let (_, slot) = self.program.modules[id]
                                .exports
                                .iter()
                                .find(|(n, _)| n == name)
                                .ok_or_else(|| {
                                    fail(&format!("unknown module attribute '{name}'"))
                                })?;
                            self.globals[*slot].clone().ok_or_else(|| {
                                fail(&format!("uninitialized module attribute '{name}'"))
                            })?
                        }
                        v if Heap::supports(&v, name) => Value::Method {
                            env: self.heap.environment(vec![v]),
                            name: index,
                        },
                        v => return Err(fail(&format!("{} has no attributes", v.type_name()))),
                    };
                    self.stack.push(value);
                }
                Op::StoreAttr(index) => {
                    let Value::Str(name) = &self.program.constants[index] else {
                        return Err(fail("invalid attribute name"));
                    };
                    let object = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    if let Value::Instance(id) = object {
                        if self.guarded_writes.get(index) == Some(&true) {
                            let class = self.heap.instance_class(id).map_err(|e| fail(&e))?;
                            if self.program.classes[class].rules.finals.contains(name) {
                                return Err(fail("cannot shadow final method"));
                            }
                            if self.program.classes[class].contracts.iter().any(|&i| {
                                self.program.classes[i]
                                    .methods
                                    .iter()
                                    .any(|(n, _)| n == name)
                            }) {
                                return Err(fail(&format!(
                                    "cannot shadow interface method '{name}'"
                                )));
                            }
                            if let Some(prop) = self.program.classes[class].property(name) {
                                let setter = prop
                                    .set
                                    .ok_or_else(|| fail(&format!("read-only property '{name}'")))?;
                                self.accessor(id, setter, Some(value), true).map_err(fail)?;
                                continue;
                            }
                        }
                        self.heap
                            .set_instance_attr(id, self.field_keys[index], value)
                            .map_err(|e| fail(&e))?;
                    } else {
                        return Err(fail("attribute assignment requires instance"));
                    }
                }
                Op::GetIter => {
                    if matches!(self.stack.last(), Some(Value::Generator(_))) {
                        continue;
                    }
                    let value = pop(&mut self.stack, base, location)?;
                    self.stack
                        .push(self.heap.iterator(value).map_err(|e| fail(&e))?);
                }
                Op::ForGlobal(slot, exit) | Op::ForLocal(slot, exit) => {
                    if let Some(Value::Generator(id)) = self.stack.last() {
                        let id = *id;
                        if self.frames.len() > self.call_limit {
                            return Err(fail("VM call depth limit exceeded"));
                        }
                        if let Some(s) = self.heap.resume(id).map_err(|e| fail(&e))? {
                            let stack_base = self.stack.len();
                            self.stack.extend(s.stack);
                            for (offset, target) in s.handlers {
                                handlers.push(Handler {
                                    frame: self.frames.len(),
                                    stack_len: stack_base + offset,
                                    target,
                                });
                            }
                            self.frames.push(Frame {
                                function: Some(s.function),
                                ip: s.ip,
                                stack_base,
                                locals: s.locals,
                                exit: FrameExit::Generator {
                                    id,
                                    slot,
                                    exit,
                                    local: matches!(instruction.op, Op::ForLocal(..)),
                                },
                            });
                        } else {
                            self.frames[frame_index].ip = exit;
                        }
                        continue;
                    }
                    let Some(Value::Iterator(it)) = self.stack.last_mut() else {
                        return Err(fail("expected loop iterator"));
                    };
                    match self.heap.next_item(it).map_err(|e| fail(&e))? {
                        Some(value) => {
                            if matches!(instruction.op, Op::ForLocal(..)) {
                                self.frames[frame_index].locals[slot] = Some(value);
                            } else {
                                self.globals[slot] = Some(value);
                            }
                        }
                        None => self.frames[frame_index].ip = exit,
                    }
                }
                Op::IterNext => {
                    if self.stack.len() <= base {
                        return Err(fail("stack underflow"));
                    }
                    let iterator = self
                        .stack
                        .last_mut()
                        .ok_or_else(|| fail("stack underflow"))?;
                    let item = match iterator {
                        Value::Iterator(iterator) => {
                            self.heap.next_item(iterator).map_err(|e| fail(&e))?
                        }
                        _ => return Err(fail("IterNext requires an iterator")),
                    };
                    let has_item = item.is_some();
                    self.stack.push(item.unwrap_or(Value::None));
                    self.stack.push(Value::Bool(has_item));
                }
                Op::DropBelowTop(count) => {
                    let value = pop(&mut self.stack, base, location)?;
                    let next_len = self
                        .stack
                        .len()
                        .checked_sub(count)
                        .filter(|n| *n >= base)
                        .ok_or_else(|| fail("stack underflow"))?;
                    self.stack.truncate(next_len);
                    self.stack.push(value);
                }
                Op::BuildList(count) | Op::BuildDict(count) => {
                    let is_dict = matches!(instruction.op, Op::BuildDict(_));
                    let count = if is_dict {
                        count
                            .checked_mul(2)
                            .ok_or_else(|| fail("dictionary operand count overflow"))?
                    } else {
                        count
                    };
                    let first = self
                        .stack
                        .len()
                        .checked_sub(count)
                        .filter(|n| *n >= base)
                        .ok_or_else(|| fail("stack underflow"))?;
                    let args = self.stack.split_off(first);
                    let collection = if is_dict {
                        self.heap.new_dict(args).map_err(|e| fail(&e))?
                    } else {
                        self.heap.new_list(args)
                    };
                    self.stack.push(collection);
                }
                Op::IndexGlobals(a, b) => {
                    let read = |slot: usize| {
                        self.globals[slot].as_ref().ok_or_else(|| {
                            fail(&format!("undefined name '{}'", self.program.globals[slot]))
                        })
                    };
                    let (object, key) = (read(a)?, read(b)?);
                    match self.heap.get_index(object.clone(), key.clone()) {
                        Ok(v) => self.stack.push(v),
                        Err(e) if self.recover(&mut handlers, &e) => {}
                        Err(e) => return Err(fail(&e)),
                    }
                }
                Op::GetIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    match self.heap.get_index(collection, index) {
                        Ok(v) => self.stack.push(v),
                        Err(e) if self.recover(&mut handlers, &e) => {}
                        Err(e) => return Err(fail(&e)),
                    }
                }
                Op::StoreIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    self.heap
                        .set_index(collection, index, value)
                        .map_err(|e| fail(&e))?;
                }
                Op::Eq | Op::Ne => {
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    if let Value::Instance(id) = left {
                        if self
                            .operator(instruction.op, id, &right)
                            .map_err(|e| fail(&e))?
                        {
                            continue;
                        }
                    }
                    let equal = self.heap.equals(left, right).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(if instruction.op == Op::Eq {
                        equal
                    } else {
                        !equal
                    }));
                }
                Op::Not => {
                    let value = pop(&mut self.stack, base, location)?;
                    let truth = self.heap.truthy(&value).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(!truth));
                }
                Op::Return => {
                    if frame_index == 0 {
                        return Err(fail("return outside function"));
                    }
                    if self.stack.len() != base + 1 {
                        return Err(fail("unbalanced operand stack on return"));
                    }
                    let result = pop(&mut self.stack, base, location)?;
                    let mut frame = self.frames.pop().expect("function frame");
                    // Drop all references before pooling; cached slots are not GC roots.
                    frame.locals.clear();
                    if self.local_pool.len() < LOCAL_POOL_LIMIT
                        && frame.locals.capacity() <= LOCAL_POOL_MAX_SLOTS
                    {
                        self.local_pool.push(frame.locals);
                    }
                    let result = match frame.exit {
                        FrameExit::Generator { id, exit, .. } => {
                            self.heap.suspend(id, None);
                            self.frames[frame_index - 1].ip = exit;
                            continue;
                        }
                        FrameExit::Normal => result,
                        FrameExit::Setter => {
                            if result != Value::None {
                                return Err(fail("setter must return None"));
                            }
                            continue;
                        }
                        FrameExit::Construct(instance) => {
                            if result != Value::None {
                                return Err(fail("__init__ must return None"));
                            }
                            instance
                        }
                        FrameExit::Module(id) => {
                            self.module_states[id] = 2;
                            Value::Module(id)
                        }
                    };
                    self.stack.push(result);
                }
                Op::Fixed(n) => {
                    let v = pop(&mut self.stack, base, location)?;
                    let text = match v {
                        Value::Float(x) => format!("{:.*}", n as usize, x),
                        Value::Int(x) if n == 0 => x.to_string(),
                        Value::Int(x) => format!("{x}.{}", "0".repeat(n as usize)),
                        _ => return Err(fail("fixed format requires a number")),
                    };
                    self.stack.push(Value::Str(text));
                }
                Op::Neg | Op::Pos => {
                    let value = pop(&mut self.stack, base, location)?;
                    match operations::unary(instruction.op, value) {
                        Ok(value) => self.stack.push(value),
                        Err(e) if self.recover(&mut handlers, &e) => {}
                        Err(e) => return Err(fail(&e)),
                    }
                }
                _ => {
                    // For hot integer arithmetic, resolve checked operations on
                    // borrowed operands without cloning/moving the full Value enum.
                    let len = self.stack.len();
                    if len.saturating_sub(base) >= 2 {
                        if let (Value::Int(a), Value::Int(b)) =
                            (&self.stack[len - 2], &self.stack[len - 1])
                        {
                            let result = match instruction.op {
                                Op::Mod if *a >= 0 && *b > 0 => Some(Some(a % b)),
                                Op::Add => Some(a.checked_add(*b)),
                                Op::Sub => Some(a.checked_sub(*b)),
                                Op::Mul => Some(a.checked_mul(*b)),
                                _ => None,
                            };
                            if let Some(Some(value)) = result {
                                self.stack.pop();
                                self.stack[len - 2] = Value::Int(value);
                                continue;
                            }
                        }
                    }
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    if let Value::Instance(id) = left {
                        if self
                            .operator(instruction.op, id, &right)
                            .map_err(|e| fail(&e))?
                        {
                            continue;
                        }
                    }
                    match operations::binary(instruction.op, left, right) {
                        Ok(value) => self.stack.push(value),
                        Err(e) if self.recover(&mut handlers, &e) => {}
                        Err(e) => return Err(fail(&e)),
                    }
                }
            }
        }
    }
}
fn pop(stack: &mut Vec<Value>, base: usize, location: Location) -> Result<Value, RuntimeError> {
    if stack.len() <= base {
        return Err(RuntimeError {
            location,
            message: "stack underflow".to_owned(),
        });
    }
    stack.pop().ok_or_else(|| RuntimeError {
        location,
        message: "stack underflow".to_owned(),
    })
}
fn check_jump(target: usize, code_len: usize, location: Location) -> Result<usize, RuntimeError> {
    if target < code_len {
        Ok(target)
    } else {
        Err(RuntimeError {
            location,
            message: "invalid jump target".to_owned(),
        })
    }
}

fn build_range(args: &[Value]) -> Result<Value, String> {
    let int = |v: &Value| match v {
        Value::Int(i) => Ok(*i),
        _ => Err("range arguments must be integers".to_owned()),
    };
    let (start, stop, step) = match args {
        [stop] => (0, int(stop)?, 1),
        [start, stop] => (int(start)?, int(stop)?, 1),
        [start, stop, step] => (int(start)?, int(stop)?, int(step)?),
        _ => return Err("range expects 1, 2 or 3 arguments".to_owned()),
    };
    if step == 0 {
        return Err("range step must not be zero".to_owned());
    }
    Ok(Value::Range(RangeValue { start, stop, step }))
}

#[cfg(test)]
mod dispatch_tests {
    use super::MethodCache;

    #[test]
    fn alternating_classes_need_only_two_resolutions() {
        let mut cache = [MethodCache::EMPTY];
        let mut misses = 0;
        for i in 0..10000 {
            let class = i % 2;
            let function = MethodCache::get(&cache, 0, class).unwrap_or_else(|| {
                misses += 1;
                cache[0].insert(class, class + 10);
                class + 10
            });
            assert_eq!(function, class + 10);
        }
        assert_eq!(misses, 2);
        cache[0].insert(2, 42);
        assert_eq!(MethodCache::get(&cache, 0, 0), Some(10));
        cache[0].insert(3, 43);
        assert_eq!(MethodCache::get(&cache, 0, 0), Some(10));
        assert_eq!(MethodCache::get(&cache, 0, 1), Some(11));
        assert_eq!(MethodCache::get(&cache, 0, 2), Some(42));
        assert_eq!(MethodCache::get(&cache, 0, 3), Some(43));
        cache[0].insert(4, 44);
        assert_eq!(MethodCache::get(&cache, 0, 3), None);
        assert_eq!(MethodCache::get(&cache, 0, 4), Some(44));
        assert_eq!(MethodCache::get(&cache, 1, 2), None);
    }
}
