mod codec;
pub use codec::{decode, encode, MAX_IMAGE};
mod native;
mod verifier;
pub use native::{NativeFunction, NativeModule};
pub use verifier::{verify, VerificationError, Verified};

use std::fmt;
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Utility {
    FromKeys,
    Sum,
    Min,
    Max,
    Sorted,
    Zip,
    Enumerate,
    Dict,
    IsInstance,
    IsSubclass,
    TypeName,
    ClassOf,
    Delete,
    BuildDict,
    BuildSet,
    Query,
    Contains,
    NotIn,
    VectorAdd,
    VectorSub,
    VectorMul,
    VectorDiv,
    InspectClass,
}
impl Utility {
    pub fn name(self) -> &'static str {
        match self {
            Self::FromKeys => "dict.fromkeys",
            Self::Sum => "sum",
            Self::Min => "min",
            Self::Max => "max",
            Self::Sorted => "sorted",
            Self::Zip => "zip",
            Self::Enumerate => "enumerate",
            Self::Dict => "dict",
            Self::IsInstance => "isinstance",
            Self::IsSubclass => "issubclass",
            Self::TypeName => "type_name",
            Self::ClassOf => "classof",
            Self::Delete => "$delete",
            Self::BuildDict => "$dict",
            Self::BuildSet => "$set",
            Self::Query => "$query",
            Self::Contains => "$in",
            Self::NotIn => "$notin",
            Self::VectorAdd => "$add",
            Self::VectorSub => "$sub",
            Self::VectorMul => "$mul",
            Self::VectorDiv => "$div",
            Self::InspectClass => "inspect_class",
        }
    }
    pub fn lookup(name: &str) -> Option<Self> {
        match name {
            "sum" => Some(Self::Sum),
            "min" => Some(Self::Min),
            "max" => Some(Self::Max),
            "sorted" => Some(Self::Sorted),
            "zip" => Some(Self::Zip),
            "enumerate" => Some(Self::Enumerate),
            "dict" => Some(Self::Dict),
            "isinstance" => Some(Self::IsInstance),
            "issubclass" => Some(Self::IsSubclass),
            "type_name" => Some(Self::TypeName),
            "classof" => Some(Self::ClassOf),
            "$delete" => Some(Self::Delete),
            "$dict" => Some(Self::BuildDict),
            "$set" => Some(Self::BuildSet),
            "$query" => Some(Self::Query),
            "$in" => Some(Self::Contains),
            "$notin" => Some(Self::NotIn),
            "$add" => Some(Self::VectorAdd),
            "$sub" => Some(Self::VectorSub),
            "$mul" => Some(Self::VectorMul),
            "$div" => Some(Self::VectorDiv),
            "inspect_class" => Some(Self::InspectClass),
            _ => None,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Utility(Utility),
    Exception(u8),
    Tuple,
    Bytes,
    Set,
    Range,
    Len,
    Append,
    Keys,
    Native(NativeFunction),
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeValue {
    pub start: i64,
    pub stop: i64,
    pub step: i64,
}
impl RangeValue {
    pub fn contains_first(&self) -> bool {
        if self.step > 0 {
            self.start < self.stop
        } else {
            self.step < 0 && self.start > self.stop
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeIterator {
    pub range: RangeValue,
    pub next: Option<i64>,
}
impl RangeIterator {
    pub fn new(range: RangeValue) -> Self {
        Self {
            next: Some(range.start),
            range,
        }
    }
    pub fn next_item(&mut self) -> Option<i64> {
        let value = self.next?;
        let in_range = if self.range.step > 0 {
            value < self.range.stop
        } else {
            self.range.step < 0 && value > self.range.stop
        };
        if !in_range {
            self.next = None;
            return None;
        }
        self.next = value.checked_add(self.range.step);
        Some(value)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub enum IteratorValue {
    Range(RangeIterator),
    List {
        id: usize,
        index: usize,
    },
    Dict {
        id: usize,
        index: usize,
        initial_len: usize,
    },
    Str {
        value: String,
        byte: usize,
    },
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    #[serde(skip)]
    Decimal(rust_decimal::Decimal),
    #[serde(skip)]
    Connection(u64),
    #[serde(skip)]
    Reader(u64),
    Str(String),
    Function(usize),
    Closure {
        function: usize,
        env: usize,
    },
    Generator(usize),
    Method {
        env: usize,
        name: usize,
    },
    Exception(u8, String),
    Builtin(Builtin),
    Range(RangeValue),
    List(usize),
    Tuple(usize),
    Bytes(usize),
    Set(usize),
    Dict(usize),
    Iterator(IteratorValue),
    Class(usize),
    Instance(usize),
    ClassMethod {
        class: usize,
        function: usize,
    },
    BoundMethod {
        receiver: usize,
        function: usize,
    },
    Module(usize),
    NativeModule(NativeModule),
    /// Heap id and transpose flag. Views share their immutable buffer.
    Array(usize, bool),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::None => false,
            Self::Bool(v) => *v,
            Self::Int(v) => *v != 0,
            Self::Decimal(v) => !v.is_zero(),
            Self::Reader(_) | Self::Connection(_) => true,
            Self::Float(v) => *v != 0.0,
            Self::Str(v) => !v.is_empty(),
            Self::Closure { .. }
            | Self::Generator(_)
            | Self::Method { .. }
            | Self::Exception(..)
            | Self::Function(_)
            | Self::Builtin(_)
            | Self::Iterator(_)
            | Self::Tuple(_)
            | Self::Bytes(_)
            | Self::Set(_)
            | Self::Array(..)
            | Self::List(_)
            | Self::Dict(_)
            | Self::Class(_)
            | Self::Instance(_)
            | Self::ClassMethod { .. }
            | Self::BoundMethod { .. }
            | Self::Module(_)
            | Self::NativeModule(_) => true,
            Self::Range(v) => v.contains_first(),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Decimal(_) => "Decimal",
            Self::Connection(_) => "connection",
            Self::Reader(_) => "reader",
            Self::Float(_) => "float",
            Self::Str(_) => "str",
            Self::Closure { .. } | Self::Function(_) => "function",
            Self::Generator(_) => "generator",
            Self::Method { .. } => "method",
            Self::Exception(..) => "exception",
            Self::Builtin(_) => "builtin",
            Self::Range(_) => "range",
            Self::Tuple(_) => "tuple",
            Self::Bytes(_) => "bytes",
            Self::Set(_) => "set",
            Self::Array(..) => "array",
            Self::List(_) => "list",
            Self::Dict(_) => "dict",
            Self::Iterator(_) => "iterator",
            Self::Class(_) => "class",
            Self::Instance(_) => "instance",
            Self::ClassMethod { .. } | Self::BoundMethod { .. } => "method",
            Self::Module(_) | Self::NativeModule(_) => "module",
        }
    }
}
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "None"),
            Self::Bool(v) => write!(f, "{}", if *v { "True" } else { "False" }),
            Self::Int(v) => write!(f, "{v}"),
            Self::Decimal(v) => write!(f, "{v}"),
            Self::Connection(_) => write!(f, "<connection>"),
            Self::Reader(_) => write!(f, "<reader>"),
            Self::Float(v) => {
                let s = v.to_string();
                if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                    write!(f, "{s}.0")
                } else {
                    write!(f, "{s}")
                }
            }
            Self::Str(v) => write!(f, "{v}"),
            Self::Generator(_) => write!(f, "<generator>"),
            Self::Method { .. } => write!(f, "<method>"),
            Self::Exception(_, s) => write!(f, "{s}"),
            Self::Closure { function: id, .. } | Self::Function(id) => {
                write!(f, "<function #{id}>")
            }
            Self::Builtin(builtin) => write!(
                f,
                "<builtin {}>",
                match builtin {
                    Builtin::Tuple => "tuple",
                    Builtin::Bytes => "bytes",
                    Builtin::Set => "set",
                    Builtin::Exception(_) => "Exception",
                    Builtin::Range => "range",
                    Builtin::Len => "len",
                    Builtin::Append => "append",
                    Builtin::Keys => "keys",
                    Builtin::Utility(f) => f.name(),
                    Builtin::Native(function) => function.name(),
                }
            ),
            Self::Range(r) => write!(f, "range({}, {}, {})", r.start, r.stop, r.step),
            Self::Tuple(id) | Self::Bytes(id) | Self::Set(id) => {
                write!(f, "<{} #{id}>", self.type_name())
            }
            Self::Array(id, _) => write!(f, "<array #{id}>"),
            Self::List(id) => write!(f, "<list #{id}>"),
            Self::Dict(id) => write!(f, "<dict #{id}>"),
            Self::Iterator(_) => write!(f, "<iterator>"),
            Self::Class(i) => write!(f, "<class #{i}>"),
            Self::Instance(i) => write!(f, "<instance #{i}>"),
            Self::ClassMethod { function, .. } => write!(f, "<class method #{function}>"),
            Self::BoundMethod { function, .. } => write!(f, "<bound method #{function}>"),
            Self::Module(i) => write!(f, "<module #{i}>"),
            Self::NativeModule(module) => write!(f, "<module {}>", module.name()),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    CheckType(usize),
    Unpack(usize),
    Parallel(usize),
    Recover,
    Dup,
    DupPair,
    Rotate2,
    Rotate3,
    Slice,
    Format(usize),
    IsException(u8),
    Closure(usize, usize),
    ListPush,
    Yield,
    Constant(usize),
    LoadGlobal(usize),
    StoreGlobal(usize),
    LoadLocal(usize),
    StoreLocal(usize),
    Pop,
    Add,
    Sub,
    Mul,
    Pow,
    Fixed(u8),
    Div,
    FloorDiv,
    Mod,
    Neg,
    Pos,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Try(usize),
    EndTry,
    Raise,
    Jump(usize),
    JumpIfFalse(usize),
    JumpIfTrue(usize),
    Print(usize),
    Call(usize),
    CallKw(usize, usize),
    GetIter,
    IterNext,
    ForGlobal(usize, usize),
    ForLocal(usize, usize),
    DropBelowTop(usize),
    BuildList(usize),
    BuildDict(usize),
    IndexGlobals(usize, usize),
    GetIndex,
    StoreIndex,
    GetAttr(usize),
    StoreAttr(usize),
    ImportModule(usize),
    Return,
    Halt,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction {
    pub op: Op,
    pub location: Location,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Function {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameter_types: Vec<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_type: Option<String>,
    #[serde(default)]
    pub generator: bool,
    pub name: String,
    pub defaults: Vec<Value>,
    pub arity: usize,
    pub locals: Vec<String>,
    pub code: Vec<Instruction>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Class {
    #[serde(default)]
    pub rules: ClassRules,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
    #[serde(default)]
    pub interface: bool,
    #[serde(default)]
    pub contracts: Vec<usize>,
    #[serde(default)]
    pub properties: Vec<Property>,
    #[serde(default)]
    pub statics: Vec<usize>,
    #[serde(default)]
    pub class_methods: Vec<usize>,
    #[serde(default)]
    pub parent: Option<usize>,
    pub name: String,
    pub methods: Vec<(String, usize)>,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    pub get: usize,
    pub set: Option<usize>,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ClassRules {
    pub bases: Vec<usize>,
    pub order: Vec<usize>,
    pub protected: Vec<(String, usize)>,
    pub sealed: bool,
    pub abstract_class: bool,
    pub required: Vec<String>,
    pub finals: Vec<String>,
    pub fields: Vec<String>,
    pub generic: bool,
}

impl ClassRules {
    pub fn linearize(classes: &[Class], bases: &[usize]) -> Result<Vec<usize>, String> {
        if bases.len() > 32 || bases.iter().any(|&i| i >= classes.len()) {
            return Err("invalid or excessive base list".into());
        }
        let mut lists = vec![bases.to_vec()];
        for &i in bases {
            let c = &classes[i];
            if !c.variants.is_empty() {
                return Err("cannot extend enum".into());
            }
            if c.rules.sealed || c.interface {
                return Err("cannot extend final class or interface".into());
            }
            let mut line = vec![i];
            line.extend_from_slice(&c.rules.order);
            if bases.len() == 1 {
                return Ok(line);
            }
            lists.push(line);
        }
        let mut result = vec![];
        while lists.iter().any(|l| !l.is_empty()) {
            let head = lists
                .iter()
                .filter_map(|l| l.first().copied())
                .find(|h| {
                    lists
                        .iter()
                        .all(|l| !l.get(1..).unwrap_or_default().contains(h))
                })
                .ok_or("inconsistent inheritance order or duplicate base")?;
            result.push(head);
            for line in &mut lists {
                if line.first() == Some(&head) {
                    line.remove(0);
                }
            }
        }
        Ok(result)
    }
}

impl Class {
    pub fn property(&self, n: &str) -> Option<&Property> {
        self.properties.iter().find(|p| p.name == n)
    }

    pub fn bind(&self, class: usize, receiver: usize, function: usize) -> Value {
        if self.class_methods.contains(&function) {
            Value::ClassMethod { class, function }
        } else if self.statics.contains(&function) {
            Value::Function(function)
        } else {
            Value::BoundMethod { receiver, function }
        }
    }
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Module {
    pub name: String,
    pub init: usize,
    pub exports: Vec<(String, usize)>,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Program {
    pub keywords: Vec<Vec<String>>,
    pub constants: Vec<Value>,
    pub globals: Vec<String>,
    pub code: Vec<Instruction>,
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub modules: Vec<Module>,
}
impl Program {
    pub fn disassemble(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "== module ==");
        self.disassemble_chunk(&mut out, &self.code, &[]);
        for (id, function) in self.functions.iter().enumerate() {
            let _ = writeln!(
                out,
                "== function #{} {} / {} args ==",
                id, function.name, function.arity
            );
            self.disassemble_chunk(&mut out, &function.code, &function.locals);
        }
        out
    }
    fn disassemble_chunk(&self, out: &mut String, code: &[Instruction], locals: &[String]) {
        use std::fmt::Write;
        for (index, instruction) in code.iter().enumerate() {
            let loc = instruction.location;
            let detail = match instruction.op {
                Op::Constant(i) => format!(" {:?}", self.constants.get(i)),
                Op::LoadGlobal(i) | Op::StoreGlobal(i) => format!(" {:?}", self.globals.get(i)),
                Op::LoadLocal(i) | Op::StoreLocal(i) => format!(" {:?}", locals.get(i)),
                _ => String::new(),
            };
            let _ = writeln!(
                out,
                "{index:04} {:>4}:{:<3} {:?}{detail}",
                loc.line, loc.column, instruction.op
            );
        }
    }
}

pub fn exception_tag(name: &str) -> Option<u8> {
    [
        "Exception",
        "ValueError",
        "TypeError",
        "IndexError",
        "KeyError",
        "RuntimeError",
        "ZeroDivisionError",
        "OverflowError",
        "DatabaseError",
        "NetworkError",
        "OSError",
    ]
    .iter()
    .position(|&n| n == name)
    .map(|i| i as u8)
}
