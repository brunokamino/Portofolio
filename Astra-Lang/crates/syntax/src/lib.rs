mod lexer;
mod parser;

pub use lexer::{lex, needs_more_input, Kind, Token};
pub use parser::{parse, parse_pages, visit_pages, PageStats};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}
impl Diagnostic {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}
impl std::error::Error for Diagnostic {}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Neg,
    Pos,
    Not,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    Pow,
    Div,
    FloorDiv,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Pipe,
    Coalesce,
    In,
    NotIn,
    VectorAdd,
    VectorSub,
    VectorMul,
    VectorDiv,
    Attempt,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub span: Span,
    pub kind: ExprKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Literal(Literal),
    Name(String),
    Unary(Unary, Box<Expr>),
    Fixed(Box<Expr>, u8),
    Chain(Box<Expr>, Vec<(Binary, Expr)>),
    Binary(Binary, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>, Vec<String>),
    List(Vec<Expr>),
    Lambda(Vec<String>, Box<Expr>),
    Comprehension {
        item: Box<Expr>,
        names: Vec<String>,
        source: Box<Expr>,
        filter: Option<Box<Expr>>,
    },
    Format(Vec<Expr>),
    Slice(Box<Expr>, Box<[Expr; 3]>),
    Dict(Vec<(Expr, Expr)>),
    Index(Box<Expr>, Box<Expr>),
    Attr(Box<Expr>, String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub span: Span,
    pub kind: StmtKind,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Catch {
    pub name: Option<String>,
    pub alias: Option<String>,
    pub body: Vec<Stmt>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Assign(String, Expr),
    Typed(String, String, Option<Expr>),
    Unpack(Vec<String>, Expr),
    Parallel(String, Expr, Vec<Stmt>),
    Update(Box<Expr>, Binary, Box<Expr>),
    Yield(Expr),
    Match(Expr, Vec<(Option<Expr>, Vec<Stmt>)>),
    SetIndex {
        collection: Expr,
        index: Expr,
        value: Expr,
    },
    SetAttr {
        object: Expr,
        name: String,
        value: Expr,
    },
    Import {
        module: String,
        member: Option<String>,
        alias: String,
    },
    Class {
        variants: Vec<String>,
        interface: bool,
        implements: Vec<String>,
        name: String,
        parent: Option<String>,
        mixins: Vec<String>,
        modifiers: Vec<String>,
        body: Vec<Stmt>,
    },
    Print(Vec<Expr>),
    Expr(Expr),
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        name: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    Finally {
        body: Vec<Stmt>,
        cleanup: Vec<Stmt>,
    },
    Try {
        body: Vec<Stmt>,
        handlers: Vec<Catch>,
    },
    With {
        manager: Expr,
        alias: String,
        body: Vec<Stmt>,
    },
    Raise(Expr),
    Break,
    Continue,
    Def {
        name: String,
        decorators: Vec<String>,
        hints: Signature,
        params: Vec<String>,
        defaults: Vec<Literal>,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Pass,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Signature {
    pub params: Vec<Option<String>>,
    pub result: Option<String>,
}
