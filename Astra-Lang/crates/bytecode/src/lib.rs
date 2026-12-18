mod verifier;
pub use verifier::{verify, VerificationError, Verified};

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin { Range, Len, Append, Keys }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeValue { pub start: i64, pub stop: i64, pub step: i64 }
impl RangeValue {
    pub fn contains_first(&self) -> bool {
        if self.step > 0 { self.start < self.stop } else { self.step < 0 && self.start > self.stop }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeIterator { pub range: RangeValue, pub next: Option<i64> }
impl RangeIterator {
    pub fn new(range: RangeValue) -> Self { Self { next: Some(range.start), range } }
    pub fn next_item(&mut self) -> Option<i64> {
        let value = self.next?;
        let in_range = if self.range.step > 0 { value < self.range.stop }
            else { self.range.step < 0 && value > self.range.stop };
        if !in_range { self.next = None; return None; }
        self.next = value.checked_add(self.range.step);
        Some(value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum IteratorValue {
    Range(RangeIterator),
    List { id: usize, index: usize },
    Dict { id: usize, index: usize, initial_len: usize },
    Str { value: String, byte: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None, Bool(bool), Int(i64), Float(f64), Str(String), Function(usize), Builtin(Builtin), Range(RangeValue), List(usize), Dict(usize), Iterator(IteratorValue),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::None => false, Self::Bool(v) => *v, Self::Int(v) => *v != 0,
            Self::Float(v) => *v != 0.0, Self::Str(v) => !v.is_empty(), Self::Function(_) | Self::Builtin(_) | Self::Iterator(_) | Self::List(_) | Self::Dict(_) => true, Self::Range(v) => v.contains_first(),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::None => "None", Self::Bool(_) => "bool", Self::Int(_) => "int",
            Self::Float(_) => "float", Self::Str(_) => "str", Self::Function(_) => "function",
            Self::Builtin(_) => "builtin", Self::Range(_) => "range", Self::List(_) => "list", Self::Dict(_) => "dict", Self::Iterator(_) => "iterator",
        }
    }
}
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "None"),
            Self::Bool(v) => write!(f, "{}", if *v { "True" } else { "False" }),
            Self::Int(v) => write!(f, "{v}"),
            Self::Float(v) => {
                let s = v.to_string();
                if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                    write!(f, "{s}.0")
                } else { write!(f, "{s}") }
            }
            Self::Str(v) => write!(f, "{v}"),
            Self::Function(id) => write!(f, "<function #{id}>"),
            Self::Builtin(builtin) => write!(f, "<builtin {}>", match builtin { Builtin::Range => "range", Builtin::Len => "len", Builtin::Append => "append", Builtin::Keys => "keys" }),
            Self::Range(r) => write!(f, "range({}, {}, {})", r.start, r.stop, r.step),
            Self::List(id) => write!(f, "<list #{id}>"),
            Self::Dict(id) => write!(f, "<dict #{id}>"),
            Self::Iterator(_) => write!(f, "<iterator>"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Constant(usize), LoadGlobal(usize), StoreGlobal(usize), LoadLocal(usize), StoreLocal(usize),
    Pop, Add, Sub, Mul, Div, FloorDiv, Mod, Neg, Pos, Not,
    Eq, Ne, Lt, Le, Gt, Ge,
    Jump(usize), JumpIfFalse(usize), JumpIfTrue(usize),
    Print(usize), Call(usize), GetIter, IterNext, DropBelowTop(usize), BuildList(usize), BuildDict(usize), GetIndex, StoreIndex, Return, Halt,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location { pub line: usize, pub column: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction { pub op: Op, pub location: Location }

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub arity: usize,
    pub locals: Vec<String>,
    pub code: Vec<Instruction>,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub constants: Vec<Value>,
    pub globals: Vec<String>,
    pub code: Vec<Instruction>,
    pub functions: Vec<Function>,
}
impl Program {
    pub fn disassemble(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "== module ==");
        self.disassemble_chunk(&mut out, &self.code, &[]);
        for (id, function) in self.functions.iter().enumerate() {
            let _ = writeln!(out, "== function #{} {} / {} args ==", id, function.name, function.arity);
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
            let _ = writeln!(out, "{index:04} {:>4}:{:<3} {:?}{detail}", loc.line, loc.column, instruction.op);
        }
    }
}
