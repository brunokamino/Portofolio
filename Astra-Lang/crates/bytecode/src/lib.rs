mod verifier;
pub use verifier::{verify, VerificationError, Verified};

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None, Bool(bool), Int(i64), Float(f64), Str(String),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::None => false, Self::Bool(v) => *v, Self::Int(v) => *v != 0,
            Self::Float(v) => *v != 0.0, Self::Str(v) => !v.is_empty(),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::None => "None", Self::Bool(_) => "bool", Self::Int(_) => "int",
            Self::Float(_) => "float", Self::Str(_) => "str",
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Constant(usize), LoadGlobal(usize), StoreGlobal(usize),
    Pop, Add, Sub, Mul, Div, FloorDiv, Mod, Neg, Pos, Not,
    Eq, Ne, Lt, Le, Gt, Ge,
    Jump(usize), JumpIfFalse(usize), JumpIfTrue(usize),
    Print(usize), Halt,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location { pub line: usize, pub column: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction { pub op: Op, pub location: Location }

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub constants: Vec<Value>,
    pub globals: Vec<String>,
    pub code: Vec<Instruction>,
}
impl Program {
    pub fn disassemble(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        for (index, instruction) in self.code.iter().enumerate() {
            let loc = instruction.location;
            let detail = match instruction.op {
                Op::Constant(i) => format!(" {:?}", self.constants.get(i)),
                Op::LoadGlobal(i) | Op::StoreGlobal(i) => format!(" {:?}", self.globals.get(i)),
                _ => String::new(),
            };
            let _ = writeln!(out, "{index:04} {:>4}:{:<3} {:?}{detail}", loc.line, loc.column, instruction.op);
        }
        out
    }
}
