// GENERATED validation bundle; see tools/bundle_for_playground.py.
mod astra_syntax {
mod lexer {
use super::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Int(i64), IntBoundary, Float(f64), Str(String), Name(String),
    True, False, None, If, Else, While, Print, Pass, And, Or, Not,
    Plus, Minus, Star, Slash, FloorDiv, Percent,
    Equal, EqEq, Ne, Lt, Le, Gt, Ge,
    LParen, RParen, Comma, Colon,
    Newline, Indent, Dedent, Eof,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut levels = vec![0usize];
    for (li, line) in source.lines().enumerate() {
        let line_num = li + 1;
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len && chars[i] == ' ' { i += 1; }
        let make = |column| Span { line: line_num, column };
        if i == len || chars[i] == '#' { continue; }
        if chars[i] == '\t' {
            return Err(Diagnostic::new(make(i+1), "tabs are not supported; use spaces"));
        }
        let level = *levels.last().unwrap();
        if i > level {
            levels.push(i);
            tokens.push(Token { kind: Kind::Indent, span: make(1) });
        } else if i < level {
            while i < *levels.last().unwrap() {
                levels.pop();
                tokens.push(Token { kind: Kind::Dedent, span: make(i+1) });
            }
            if i != *levels.last().unwrap() {
                return Err(Diagnostic::new(make(i+1), "inconsistent indentation"));
            }
        }
        while i < len {
            let start = i;
            let span = make(start + 1);
            let ch = chars[i];
            i += 1;
            let kind = match ch {
                ' ' => continue,
                '#' => break,
                '\t' => return Err(Diagnostic::new(span, "tabs are not supported")),
                '0'..='9' => {
                    while i < len && chars[i].is_ascii_digit() { i += 1; }
                    let is_float = i+1 < len && chars[i] == '.' && chars[i+1].is_ascii_digit();
                    if is_float {
                        i += 1;
                        while i < len && chars[i].is_ascii_digit() { i += 1; }
                    }
                    let text: String = chars[start..i].iter().collect();
                    if is_float {
                        let number: f64 = text.parse().map_err(|_| Diagnostic::new(span, "invalid float"))?;
                        if !number.is_finite() {
                            return Err(Diagnostic::new(span, "float out of range"));
                        }
                        Kind::Float(number)
                    } else {
                        match text.parse::<u64>() {
                            Ok(n) if n <= i64::MAX as u64 => Kind::Int(n as i64),
                            Ok(n) if n == (i64::MAX as u64) + 1 => Kind::IntBoundary,
                            _ => return Err(Diagnostic::new(span, "integer out of range (i64)")),
                        }
                    }
                }
                'a'..='z' | 'A'..='Z' | '_' => {
                    while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') { i += 1; }
                    let text: String = chars[start..i].iter().collect();
                    match text.as_str() {
                        "True" => Kind::True, "False" => Kind::False, "None" => Kind::None,
                        "if" => Kind::If, "else" => Kind::Else, "while" => Kind::While,
                        "print" => Kind::Print, "pass" => Kind::Pass, "and" => Kind::And,
                        "or" => Kind::Or, "not" => Kind::Not,
                        _ => Kind::Name(text),
                    }
                }
                '\'' | '"' => {
                    let mut value = String::new();
                    let mut closed = false;
                    while i < len {
                        let c = chars[i];
                        i += 1;
                        if c == ch { closed = true; break; }
                        if c == '\\' {
                            if i == len { break; }
                            let escaped = chars[i];
                            i += 1;
                            value.push(match escaped {
                                'n' => '\n', 't' => '\t', 'r' => '\r',
                                '\\' => '\\', '\'' => '\'', '"' => '"',
                                _ => return Err(Diagnostic::new(span, "unsupported string escape")),
                            });
                        } else { value.push(c); }
                    }
                    if !closed { return Err(Diagnostic::new(span, "unterminated string")); }
                    Kind::Str(value)
                }
                '+' => Kind::Plus, '-' => Kind::Minus, '*' => Kind::Star,
                '%' => Kind::Percent, '(' => Kind::LParen, ')' => Kind::RParen,
                ',' => Kind::Comma, ':' => Kind::Colon,
                '/' if chars.get(i) == Some(&'/') => { i += 1; Kind::FloorDiv }
                '/' => Kind::Slash,
                '=' if chars.get(i) == Some(&'=') => { i += 1; Kind::EqEq }
                '=' => Kind::Equal,
                '!' if chars.get(i) == Some(&'=') => { i += 1; Kind::Ne }
                '<' if chars.get(i) == Some(&'=') => { i += 1; Kind::Le }
                '<' => Kind::Lt,
                '>' if chars.get(i) == Some(&'=') => { i += 1; Kind::Ge }
                '>' => Kind::Gt,
                _ => return Err(Diagnostic::new(span, format!("unexpected character {ch:?}"))),
            };
            tokens.push(Token { kind, span });
        }
        tokens.push(Token { kind: Kind::Newline, span: make(len+1) });
    }
    let end = Span { line: source.lines().count() + 1, column: 1 };
    while levels.len() > 1 {
        levels.pop();
        tokens.push(Token { kind: Kind::Dedent, span: end });
    }
    tokens.push(Token { kind: Kind::Eof, span: end });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation_and_comments() {
        let tokens = lex("if True:\n    # comment\n    print(1)\nprint(2)").unwrap();
        assert_eq!(tokens.iter().filter(|t| t.kind == Kind::Indent).count(), 1);
        assert_eq!(tokens.iter().filter(|t| t.kind == Kind::Dedent).count(), 1);
        assert!(lex("if True:\n    pass\n  pass").is_err());
        assert!(lex("if True:\n\tpass").is_err());
    }
}

}

mod parser {
use super::{lex, Binary, Diagnostic, Expr, ExprKind, Kind, Literal, Stmt, StmtKind, Token, Unary};
use std::mem::discriminant;

pub fn parse(source: &str) -> Result<Vec<Stmt>, Diagnostic> {
    Parser { tokens: lex(source)?, pos: 0, expr_depth: 0, expr_nodes: 0, block_depth: 0 }.program()
}

const MAX_EXPRESSION_DEPTH: usize = 64;
const MAX_EXPRESSION_NODES: usize = 256;
const MAX_BLOCK_DEPTH: usize = 64;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    expr_depth: usize,
    expr_nodes: usize,
    block_depth: usize,
}
impl Parser {
    fn current(&self) -> &Token { &self.tokens[self.pos] }
    fn at(&self, kind: &Kind) -> bool { discriminant(&self.current().kind) == discriminant(kind) }
    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !self.at(&Kind::Eof) { self.pos += 1; }
        token
    }
    fn accept(&mut self, kind: &Kind) -> bool {
        if self.at(kind) { self.advance(); true } else { false }
    }
    fn expect(&mut self, kind: &Kind, label: &str) -> Result<Token, Diagnostic> {
        if self.at(kind) { Ok(self.advance()) } else {
            Err(Diagnostic::new(self.current().span, format!("expected {label}")))
        }
    }
    fn program(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        while !self.at(&Kind::Eof) { body.push(self.statement()?); }
        Ok(body)
    }
    fn suite(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        if self.block_depth >= MAX_BLOCK_DEPTH {
            return Err(Diagnostic::new(self.current().span, "block nesting limit exceeded"));
        }
        self.block_depth += 1;
        let result = self.suite_inner();
        self.block_depth -= 1;
        result
    }
    fn suite_inner(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        self.expect(&Kind::Colon, "':'")?;
        self.expect(&Kind::Newline, "a new line")?;
        self.expect(&Kind::Indent, "an indented block")?;
        let mut body = Vec::new();
        while !self.at(&Kind::Dedent) && !self.at(&Kind::Eof) {
            body.push(self.statement()?);
        }
        self.expect(&Kind::Dedent, "end of block")?;
        if body.is_empty() { return Err(Diagnostic::new(self.current().span, "empty block; use pass")); }
        Ok(body)
    }
    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.current().span;
        let kind = if self.accept(&Kind::If) {
            let condition = self.expression(0)?;
            let then_body = self.suite()?;
            let else_body = if self.accept(&Kind::Else) { self.suite()? } else { Vec::new() };
            return Ok(Stmt { span, kind: StmtKind::If { condition, then_body, else_body } });
        } else if self.accept(&Kind::While) {
            let condition = self.expression(0)?;
            let body = self.suite()?;
            return Ok(Stmt { span, kind: StmtKind::While { condition, body } });
        } else if self.accept(&Kind::Print) {
            self.expect(&Kind::LParen, "'('")?;
            let mut args = Vec::new();
            if !self.at(&Kind::RParen) {
                loop {
                    args.push(self.expression(0)?);
                    if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) { break; }
                }
            }
            self.expect(&Kind::RParen, "')'")?;
            StmtKind::Print(args)
        } else if self.accept(&Kind::Pass) {
            StmtKind::Pass
        } else if matches!(&self.current().kind, Kind::Name(_))
            && matches!(self.tokens.get(self.pos+1).map(|t| &t.kind), Some(Kind::Equal)) {
            let name = match self.advance().kind { Kind::Name(n) => n, _ => unreachable!() };
            self.advance();
            StmtKind::Assign(name, self.expression(0)?)
        } else {
            StmtKind::Expr(self.expression(0)?)
        };
        self.expect(&Kind::Newline, "end of line")?;
        Ok(Stmt { span, kind })
    }
    fn count_expr_node(&mut self) -> Result<(), Diagnostic> {
        self.expr_nodes += 1;
        if self.expr_nodes > MAX_EXPRESSION_NODES {
            return Err(Diagnostic::new(self.current().span, "expression size limit exceeded"));
        }
        Ok(())
    }
    fn expression(&mut self, min_prec: u8) -> Result<Expr, Diagnostic> {
        if self.expr_depth == 0 { self.expr_nodes = 0; }
        if self.expr_depth >= MAX_EXPRESSION_DEPTH {
            return Err(Diagnostic::new(self.current().span, "expression nesting limit exceeded"));
        }
        self.count_expr_node()?;
        self.expr_depth += 1;
        let result = self.expression_inner(min_prec);
        self.expr_depth -= 1;
        result
    }
    fn expression_inner(&mut self, min_prec: u8) -> Result<Expr, Diagnostic> {
        let t = self.advance();
        let span = t.span;
        let mut lhs = match t.kind {
            Kind::Int(v) => Expr { span, kind: ExprKind::Literal(Literal::Int(v)) },
            Kind::IntBoundary => return Err(Diagnostic::new(span, "integer out of range (i64); only its negative form is allowed")),
            Kind::Minus if self.at(&Kind::IntBoundary) => {
                self.advance();
                Expr { span, kind: ExprKind::Literal(Literal::Int(i64::MIN)) }
            }
            Kind::Not if min_prec > 3 => return Err(Diagnostic::new(span, "'not' must be parenthesized here")),
            Kind::Float(v) => Expr { span, kind: ExprKind::Literal(Literal::Float(v)) },
            Kind::Str(v) => Expr { span, kind: ExprKind::Literal(Literal::Str(v)) },
            Kind::True => Expr { span, kind: ExprKind::Literal(Literal::Bool(true)) },
            Kind::False => Expr { span, kind: ExprKind::Literal(Literal::Bool(false)) },
            Kind::None => Expr { span, kind: ExprKind::Literal(Literal::None) },
            Kind::Name(v) => Expr { span, kind: ExprKind::Name(v) },
            Kind::LParen => {
                let e = self.expression(0)?;
                self.expect(&Kind::RParen, "')'")?;
                e
            }
            Kind::Minus | Kind::Plus | Kind::Not => {
                let (op, prec) = match t.kind {
                    Kind::Minus => (Unary::Neg, 7),
                    Kind::Plus => (Unary::Pos, 7),
                    _ => (Unary::Not, 3),
                };
                Expr { span, kind: ExprKind::Unary(op, Box::new(self.expression(prec)?)) }
            }
            _ => return Err(Diagnostic::new(span, "expected an expression")),
        };
        let mut compared = false;
        loop {
            let (op, prec) = match self.current().kind {
                Kind::Or => (Binary::Or, 1), Kind::And => (Binary::And, 2),
                Kind::EqEq => (Binary::Eq, 4), Kind::Ne => (Binary::Ne, 4),
                Kind::Lt => (Binary::Lt, 4), Kind::Le => (Binary::Le, 4),
                Kind::Gt => (Binary::Gt, 4), Kind::Ge => (Binary::Ge, 4),
                Kind::Plus => (Binary::Add, 5), Kind::Minus => (Binary::Sub, 5),
                Kind::Star => (Binary::Mul, 6), Kind::Slash => (Binary::Div, 6),
                Kind::FloorDiv => (Binary::FloorDiv, 6), Kind::Percent => (Binary::Mod, 6),
                _ => break,
            };
            if prec < min_prec { break; }
            if prec == 4 && compared {
                return Err(Diagnostic::new(self.current().span, "chained comparisons are not supported yet"));
            }
            if prec == 4 { compared = true; }
            self.count_expr_node()?;
            let operator = self.advance().span;
            let rhs = self.expression(prec + 1)?;
            lhs = Expr { span: operator, kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)) };
        }
        Ok(lhs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_syntax() {
        assert!(parse("if True:\nprint(1)").is_err());
        assert!(parse("print(1 +)").is_err());
        assert!(parse("print(1 < 2 < 3)").is_err());
    }
}

}


pub use lexer::{lex, Kind, Token};
pub use parser::parse;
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
        Self { span, message: message.into() }
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.span.line, self.span.column, self.message)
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
    Add, Sub, Mul, Div, FloorDiv, Mod,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or,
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
    Binary(Binary, Box<Expr>, Box<Expr>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub span: Span,
    pub kind: StmtKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Assign(String, Expr),
    Print(Vec<Expr>),
    Expr(Expr),
    If { condition: Expr, then_body: Vec<Stmt>, else_body: Vec<Stmt> },
    While { condition: Expr, body: Vec<Stmt> },
    Pass,
}

}
mod astra_bytecode {
mod verifier {
//! Verify structural operands and stack heights before interpreting bytecode.
use crate::astra_bytecode::{Location, Op, Program};
use std::{collections::VecDeque, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationError {
    pub location: Location,
    pub message: String,
}
impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: invalid bytecode: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for VerificationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verified {
    pub max_stack: usize,
}

pub fn verify(program: &Program) -> Result<Verified, VerificationError> {
    let code = &program.code;
    if code.is_empty() {
        return Err(VerificationError {
            location: Location { line: 1, column: 1 },
            message: "empty program".to_owned(),
        });
    }
    // Check operand ranges even for unreachable instructions.
    for instruction in code {
        let op = instruction.op;
        let message = match op {
            Op::Constant(i) if i >= program.constants.len() => Some("invalid constant index"),
            Op::LoadGlobal(i) | Op::StoreGlobal(i) if i >= program.globals.len() => Some("invalid global index"),
            Op::Jump(i) | Op::JumpIfFalse(i) | Op::JumpIfTrue(i) if i >= code.len() => Some("invalid jump target"),
            _ => None,
        };
        if let Some(message) = message {
            return Err(VerificationError { location: instruction.location, message: message.to_owned() });
        }
    }

    // Visit every reachable control-flow point once, checking all incoming heights.
    let mut heights = vec![None; code.len()];
    heights[0] = Some(0usize);
    let mut work = VecDeque::from([0usize]);
    let mut max_stack = 0;
    while let Some(ip) = work.pop_front() {
        let instruction = code[ip];
        let height = heights[ip].expect("queued instructions have a stack height");
        let fail = |message: &str| VerificationError { location: instruction.location, message: message.to_owned() };
        // (number required, number removed, number added)
        let (required, pop, push) = match instruction.op {
            Op::Constant(_) | Op::LoadGlobal(_) => (0, 0, 1),
            Op::StoreGlobal(_) | Op::Pop => (1, 1, 0),
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod
                | Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => (2, 2, 1),
            Op::Neg | Op::Pos | Op::Not => (1, 1, 1),
            Op::Print(n) => (n, n, 0),
            Op::JumpIfFalse(_) | Op::JumpIfTrue(_) => (1, 0, 0),
            Op::Jump(_) | Op::Halt => (0, 0, 0),
        };
        if height < required { return Err(fail("stack underflow")); }
        let next_height = (height - pop).checked_add(push).ok_or_else(|| fail("stack height overflow"))?;
        max_stack = max_stack.max(height).max(next_height);
        let mut visit = |target: usize| -> Result<(), VerificationError> {
            if target >= code.len() { return Err(fail("control flow falls past end of program")); }
            match heights[target] {
                Some(existing) if existing != next_height => {
                    return Err(fail("inconsistent stack height at control-flow join"));
                }
                Some(_) => {}
                None => { heights[target] = Some(next_height); work.push_back(target); }
            }
            Ok(())
        };
        match instruction.op {
            Op::Halt => {
                if height != 0 { return Err(fail("Halt requires an empty operand stack")); }
            }
            Op::Jump(target) => visit(target)?,
            Op::JumpIfFalse(target) | Op::JumpIfTrue(target) => {
                visit(target)?;
                visit(ip + 1)?;
            }
            _ => visit(ip + 1)?,
        }
    }
    Ok(Verified { max_stack })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astra_bytecode::{Instruction, Value};

    fn program(ops: &[Op]) -> Program {
        Program {
            constants: vec![Value::Int(1)],
            globals: vec!["x".into()],
            code: ops.iter().copied().map(|op| Instruction { op, location: Location { line: 1, column: 1 } }).collect(),
        }
    }
    #[test]
    fn validates_stack_and_reports_maximum() {
        let p = program(&[Op::Constant(0), Op::Constant(0), Op::Add, Op::Print(1), Op::Halt]);
        assert_eq!(verify(&p).unwrap().max_stack, 2);
    }
    #[test]
    fn rejects_bad_operands_and_stack() {
        for ops in [
            vec![], vec![Op::Constant(1), Op::Halt], vec![Op::LoadGlobal(1), Op::Halt],
            vec![Op::Jump(3)], vec![Op::Pop, Op::Halt], vec![Op::Print(usize::MAX), Op::Halt],
            vec![Op::Constant(0), Op::Halt], vec![Op::Constant(0), Op::Pop],
            vec![Op::Halt, Op::Constant(1)],
        ] {
            assert!(verify(&program(&ops)).is_err(), "{ops:?}");
        }
    }
    #[test]
    fn rejects_inconsistent_join_and_growing_loop() {
        let join = [Op::Constant(0), Op::JumpIfFalse(3), Op::Pop, Op::Halt];
        assert!(verify(&program(&join)).is_err());
        let loop_ops = [Op::Constant(0), Op::Jump(0)];
        assert!(verify(&program(&loop_ops)).unwrap_err().message.contains("inconsistent stack"));
    }
    #[test]
    fn accepts_infinite_balanced_loop() {
        assert!(verify(&program(&[Op::Jump(0)])).is_ok());
    }
}

}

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

}
mod astra_compiler {
use crate::astra_bytecode::{Instruction, Location, Op, Program, Value};
use crate::astra_syntax::{Binary, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::HashMap;

pub fn compile(statements: &[Stmt]) -> Program {
    let mut compiler = Compiler { program: Program::default(), slots: HashMap::new() };
    for stmt in statements { compiler.statement(stmt); }
    let end = statements.last().map(|s| s.span).unwrap_or(Span { line: 1, column: 1 });
    compiler.emit(Op::Halt, end);
    compiler.program
}

struct Compiler { program: Program, slots: HashMap<String, usize> }
impl Compiler {
    fn emit(&mut self, op: Op, span: Span) -> usize {
        let index = self.program.code.len();
        self.program.code.push(Instruction { op, location: Location { line: span.line, column: span.column } });
        index
    }
    fn patch(&mut self, index: usize) {
        let target = self.program.code.len();
        let instruction = &mut self.program.code[index];
        instruction.op = match instruction.op {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
            _ => unreachable!("only jumps can be patched"),
        };
    }
    fn slot(&mut self, name: &str) -> usize {
        if let Some(&slot) = self.slots.get(name) { return slot; }
        let slot = self.program.globals.len();
        self.program.globals.push(name.to_owned());
        self.slots.insert(name.to_owned(), slot);
        slot
    }
    fn statement(&mut self, stmt: &Stmt) {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Assign(name, value) => {
                self.expression(value);
                let slot = self.slot(name);
                self.emit(Op::StoreGlobal(slot), span);
            }
            StmtKind::Print(args) => {
                for arg in args { self.expression(arg); }
                self.emit(Op::Print(args.len()), span);
            }
            StmtKind::Expr(expr) => { self.expression(expr); self.emit(Op::Pop, span); }
            StmtKind::Pass => {}
            StmtKind::If { condition, then_body, else_body } => {
                self.expression(condition);
                let otherwise = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                for child in then_body { self.statement(child); }
                let finish = self.emit(Op::Jump(0), span);
                self.patch(otherwise);
                self.emit(Op::Pop, span);
                for child in else_body { self.statement(child); }
                self.patch(finish);
            }
            StmtKind::While { condition, body } => {
                let begin = self.program.code.len();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                for child in body { self.statement(child); }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span);
            }
        }
    }
    fn expression(&mut self, expr: &Expr) {
        let span = expr.span;
        match &expr.kind {
            ExprKind::Literal(lit) => {
                let value = match lit {
                    Literal::None => Value::None, Literal::Bool(v) => Value::Bool(*v),
                    Literal::Int(v) => Value::Int(*v), Literal::Float(v) => Value::Float(*v),
                    Literal::Str(v) => Value::Str(v.clone()),
                };
                let index = self.program.constants.len();
                self.program.constants.push(value);
                self.emit(Op::Constant(index), span);
            }
            ExprKind::Name(name) => {
                let slot = self.slot(name);
                self.emit(Op::LoadGlobal(slot), span);
            }
            ExprKind::Unary(operator, value) => {
                self.expression(value);
                self.emit(match operator { Unary::Neg => Op::Neg, Unary::Pos => Op::Pos, Unary::Not => Op::Not }, span);
            }
            ExprKind::Binary(operator, left, right) => {
                self.expression(left);
                if matches!(operator, Binary::And | Binary::Or) {
                    let jump = self.emit(if *operator == Binary::And { Op::JumpIfFalse(0) } else { Op::JumpIfTrue(0) }, span);
                    self.emit(Op::Pop, span);
                    self.expression(right);
                    self.patch(jump);
                } else {
                    self.expression(right);
                    self.emit(match operator {
                        Binary::Add => Op::Add, Binary::Sub => Op::Sub, Binary::Mul => Op::Mul,
                        Binary::Div => Op::Div, Binary::FloorDiv => Op::FloorDiv, Binary::Mod => Op::Mod,
                        Binary::Eq => Op::Eq, Binary::Ne => Op::Ne, Binary::Lt => Op::Lt,
                        Binary::Le => Op::Le, Binary::Gt => Op::Gt, Binary::Ge => Op::Ge,
                        Binary::And | Binary::Or => unreachable!(),
                    }, span);
                }
            }
        }
    }
}

}
mod astra_vm {
mod operations {
use crate::astra_bytecode::{Op, Value};
use std::cmp::Ordering;

pub fn unary(op: Op, value: Value) -> Result<Value, String> {
    match (op, value) {
        (Op::Not, v) => Ok(Value::Bool(!v.truthy())),
        (Op::Pos, v @ (Value::Int(_) | Value::Float(_))) => Ok(v),
        (Op::Neg, Value::Int(v)) => v.checked_neg().map(Value::Int).ok_or_else(overflow),
        (Op::Neg, Value::Float(v)) => finite(-v),
        (_, v) => Err(format!("invalid unary operation for {}", v.type_name())),
    }
}
fn overflow() -> String { "integer overflow (i64)".to_owned() }
fn finite(v: f64) -> Result<Value, String> {
    if v.is_finite() { Ok(Value::Float(v)) } else { Err("non-finite floating-point result".to_owned()) }
}
fn number(v: &Value) -> Option<f64> {
    match v { Value::Int(v) => Some(*v as f64), Value::Float(v) => Some(*v), _ => None }
}
// Preserve exact ordering for mixed integer and floating values even above 2^53.
fn compare_int_float(i: i64, f: f64) -> Option<Ordering> {
    if f.is_nan() { return None; }
    if f >= 9223372036854775808.0 { return Some(Ordering::Less); }
    if f < -9223372036854775808.0 { return Some(Ordering::Greater); }
    let truncated = f as i64;
    match i.cmp(&truncated) {
        Ordering::Equal if f.fract() > 0.0 => Some(Ordering::Less),
        Ordering::Equal if f.fract() < 0.0 => Some(Ordering::Greater),
        ord => Some(ord),
    }
}
fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Int(a), Value::Float(b)) => compare_int_float(*a, *b),
        (Value::Float(a), Value::Int(b)) => compare_int_float(*b, *a).map(Ordering::reverse),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        _ => None,
    }
}
pub fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    let bad = || format!("operation {op:?} is not supported for {} and {}", a.type_name(), b.type_name());
    match op {
        Op::Eq | Op::Ne => {
            let equal = compare(&a, &b) == Some(Ordering::Equal) || a == b;
            return Ok(Value::Bool(if op == Op::Eq { equal } else { !equal }));
        }
        Op::Lt | Op::Le | Op::Gt | Op::Ge => {
            let ord = compare(&a, &b).ok_or_else(bad)?;
            return Ok(Value::Bool(match op {
                Op::Lt => ord == Ordering::Less, Op::Le => ord != Ordering::Greater,
                Op::Gt => ord == Ordering::Greater, Op::Ge => ord != Ordering::Less,
                _ => unreachable!(),
            }));
        }
        _ => {}
    }
    if let (Value::Str(a), Value::Str(b)) = (&a, &b) {
        if op == Op::Add { return Ok(Value::Str(format!("{a}{b}"))); }
    }
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        let checked = match op {
            Op::Add => x.checked_add(y), Op::Sub => x.checked_sub(y), Op::Mul => x.checked_mul(y),
            Op::FloorDiv | Op::Mod => {
                if y == 0 { return Err("division by zero".to_owned()); }
                if x == i64::MIN && y == -1 {
                    if op == Op::Mod { return Ok(Value::Int(0)); }
                    return Err(overflow());
                }
                let q = x / y;
                let r = x % y;
                let adjust = r != 0 && (r < 0) != (y < 0);
                if op == Op::FloorDiv { Some(if adjust { q - 1 } else { q }) }
                else { Some(if adjust { r + y } else { r }) }
            }
            Op::Div => {
                if y == 0 { return Err("division by zero".to_owned()); }
                return finite(x as f64 / y as f64);
            }
            _ => return Err(bad()),
        };
        return checked.map(Value::Int).ok_or_else(overflow);
    }
    let (x, y) = match (number(&a), number(&b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(bad()),
    };
    if matches!(op, Op::Div | Op::FloorDiv | Op::Mod) && y == 0.0 { return Err("division by zero".to_owned()); }
    finite(match op {
        Op::Add => x+y, Op::Sub => x-y, Op::Mul => x*y, Op::Div => x/y,
        Op::FloorDiv => (x/y).floor(),
        Op::Mod => {
            let r = x % y;
            if r != 0.0 && r.is_sign_negative() != y.is_sign_negative() { r + y } else { r }
        }
        _ => return Err(bad()),
    })
}

}


use crate::astra_bytecode::{verify, Location, Op, Program, Value};
use std::{fmt, io::Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError { pub location: Location, pub message: String }
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for RuntimeError {}

pub struct Vm<'a> {
    program: &'a Program,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    ip: usize,
    remaining: Option<u64>,
}
impl<'a> Vm<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self { program, stack: Vec::new(), globals: vec![None; program.globals.len()], ip: 0, remaining: None }
    }
    pub fn with_step_limit(mut self, limit: u64) -> Self {
        self.remaining = Some(limit);
        self
    }
    pub fn run(mut self, output: &mut impl Write) -> Result<(), RuntimeError> {
        let verified = verify(self.program).map_err(|e| RuntimeError { location: e.location, message: format!("invalid bytecode: {}", e.message) })?;
        self.stack.reserve(verified.max_stack);
        let mut location = Location { line: 1, column: 1 };
        loop {
            let instruction = *self.program.code.get(self.ip).ok_or_else(|| RuntimeError { location, message: "instruction pointer out of bounds".to_owned() })?;
            location = instruction.location;
            let fail = |message: &str| RuntimeError { location, message: message.to_owned() };
            if let Some(remaining) = &mut self.remaining {
                if *remaining == 0 { return Err(fail("VM step limit exceeded")); }
                *remaining -= 1;
            }
            self.ip += 1;
            match instruction.op {
                Op::Halt => return Ok(()),
                Op::Constant(i) => {
                    let v = self.program.constants.get(i).ok_or_else(|| fail("invalid constant index"))?;
                    self.stack.push(v.clone());
                }
                Op::LoadGlobal(i) => {
                    let slot = self.globals.get(i).ok_or_else(|| fail("invalid global index"))?;
                    let name = self.program.globals.get(i).ok_or_else(|| fail("invalid global name"))?;
                    self.stack.push(slot.clone().ok_or_else(|| fail(&format!("undefined name '{name}'")))?);
                }
                Op::StoreGlobal(i) => {
                    let value = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    *self.globals.get_mut(i).ok_or_else(|| fail("invalid global index"))? = Some(value);
                }
                Op::Pop => { self.stack.pop().ok_or_else(|| fail("stack underflow"))?; }
                Op::Jump(i) => self.ip = check_jump(i, self.program, location)?,
                Op::JumpIfFalse(i) | Op::JumpIfTrue(i) => {
                    let truth = self.stack.last().ok_or_else(|| fail("stack underflow"))?.truthy();
                    if truth == matches!(instruction.op, Op::JumpIfTrue(_)) {
                        self.ip = check_jump(i, self.program, location)?;
                    }
                }
                Op::Print(count) => {
                    let first = self.stack.len().checked_sub(count).ok_or_else(|| fail("stack underflow"))?;
                    for (index, value) in self.stack[first..].iter().enumerate() {
                        if index > 0 { write!(output, " ").map_err(|e| fail(&e.to_string()))?; }
                        write!(output, "{value}").map_err(|e| fail(&e.to_string()))?;
                    }
                    writeln!(output).map_err(|e| fail(&e.to_string()))?;
                    self.stack.truncate(first);
                }
                Op::Neg | Op::Pos | Op::Not => {
                    let value = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    self.stack.push(operations::unary(instruction.op, value).map_err(|e| fail(&e))?);
                }
                _ => {
                    let right = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    let left = self.stack.pop().ok_or_else(|| fail("stack underflow"))?;
                    self.stack.push(operations::binary(instruction.op, left, right).map_err(|e| fail(&e))?);
                }
            }
        }
    }
}
fn check_jump(target: usize, program: &Program, location: Location) -> Result<usize, RuntimeError> {
    if target < program.code.len() { Ok(target) } else {
        Err(RuntimeError { location, message: "invalid jump target".to_owned() })
    }
}

}
use std::{env, fs, io, process::ExitCode};
use crate::astra_compiler::compile;
use crate::astra_syntax::parse;
use crate::astra_vm::Vm;

const HELP: &str = "Astra 0.1.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--max-steps N]\n  astra check FILE.astra\n  astra disassemble FILE.astra\n  astra --version\n  astra --help";

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astra: {error}");
            ExitCode::FAILURE
        }
    }
}
fn launch() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => { println!("{HELP}"); return Ok(()); }
        [flag] if flag == "--help" || flag == "-h" => { println!("{HELP}"); return Ok(()); }
        [flag] if flag == "--version" || flag == "-V" => { println!("astra {}", "0.1.0"); return Ok(()); }
        _ => {}
    }
    if args.len() < 2 || !matches!(args[0].as_str(), "run" | "check" | "disassemble") {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut budget = None;
    if args.len() != 2 {
        if command != "run" || args.len() != 4 || args[2] != "--max-steps" {
            return Err(format!("invalid arguments\n{HELP}"));
        }
        budget = Some(args[3].parse::<u64>().map_err(|_| "invalid step limit".to_string())?);
    }
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let ast = parse(&source).map_err(|e| format!("{path}:{e}"))?;
    let program = compile(&ast);
    if command != "run" {
        crate::astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "check" => println!("{path}: syntax and bytecode OK"),
        "disassemble" => print!("{}", program.disassemble()),
        "run" => {
            let mut vm = Vm::new(&program);
            if let Some(limit) = budget { vm = vm.with_step_limit(limit); }
            vm.run(&mut io::stdout().lock()).map_err(|e| format!("{path}:{e}"))?;
        }
        _ => unreachable!(),
    }
    Ok(())
}
#[cfg(test)]
mod integration_tests {
use crate::astra_compiler::compile;
use crate::astra_syntax::parse;
use crate::astra_vm::Vm;

fn run(source: &str) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let program = compile(&ast);
    let mut output = Vec::new();
    Vm::new(&program).with_step_limit(100_000).run(&mut output).map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

#[test]
fn arithmetic_and_variables() {
    assert_eq!(run("x = 2 + 3 * 4\nprint(x, (2 + 3) * 4, 5 / 2, 5 // 2, -5 % 2)").unwrap(),
        "14 20 2.5 2 1\n");
}
#[test]
fn indentation_and_branching() {
    assert_eq!(run("x = 0\nwhile x < 3:\n    if x == 1:\n        print('middle')\n    else:\n        print(x)\n    x = x + 1\nprint('done')").unwrap(),
        "0\nmiddle\n2\ndone\n");
}
#[test]
fn short_circuit_and_truthiness() {
    assert_eq!(run("print(False and unknown, True or unknown, '' or 'fallback', 7 and 9, not 0)").unwrap(),
        "False True fallback 9 True\n");
}
#[test]
fn strings_and_comments() {
    assert_eq!(run("# initial comment\nname = 'Astra'\nprint('Olá, ' + name, None, True) # comment\nprint()").unwrap(),
        "Olá, Astra None True\n\n");
}
#[test]
fn exact_large_integer_comparison() {
    assert_eq!(run("print(9007199254740993 == 9007199254740992.0, 9007199254740993 > 9007199254740992.0)").unwrap(),
        "False True\n");
}
#[test]
fn runtime_diagnostics() {
    assert!(run("print(missing)").unwrap_err().contains("undefined name"));
    assert!(run("print(1 / 0)").unwrap_err().contains("division by zero"));
    assert!(run("print(9223372036854775807 + 1)").unwrap_err().contains("overflow"));
    assert!(run("print('a' - 'b')").unwrap_err().contains("not supported"));
    assert!(run("if False:\n    x = 2\nprint(x)").unwrap_err().contains("undefined name"));
    assert!(run("while True:\n    pass").unwrap_err().contains("step limit"));
}
#[test]
fn invalid_bytecode_is_reported() {
    use crate::astra_bytecode::{Instruction, Location, Op, Program};
    let mut program = Program::default();
    program.code.push(Instruction { op: Op::Jump(9), location: Location { line: 4, column: 1 } });
    let error = Vm::new(&program).run(&mut Vec::new()).unwrap_err();
    assert_eq!(error.location.line, 4);
    assert!(error.message.contains("jump target"));
}

#[test]
fn signed_integer_boundary_and_invalid_not() {
    assert_eq!(run("print(-9223372036854775808)").unwrap(), "-9223372036854775808\n");
    assert!(run("print(9223372036854775808)").unwrap_err().contains("integer out of range"));
    assert!(run("print(--9223372036854775808)").unwrap_err().contains("overflow"));
    assert!(parse("print(1 + not True)").is_err());
    assert_eq!(run("print(not 1 == 1, not not 1)").unwrap(), "False True\n");
}

#[test]
fn compiler_bytecode_passes_verifier() {
    let source = "x = 3\nwhile x:\n    if x == 2 or x == 1:\n        print(x)\n    else:\n        pass\n    x = x - 1\n";
    let ast = parse(source).unwrap();
    let program = compile(&ast);
    assert!(crate::astra_bytecode::verify(&program).is_ok());
    assert_eq!(run(source).unwrap(), "2\n1\n");
}

#[test]
fn parser_limits_large_expressions_and_blocks() {
    let nested = format!("print({}1{})", "(".repeat(100), ")".repeat(100));
    assert!(parse(&nested).unwrap_err().message.contains("nesting limit"));
    let long = (0..200).map(|_| "1").collect::<Vec<_>>().join("+");
    assert!(parse(&format!("print({long})")).unwrap_err().message.contains("size limit"));
    let mut source = String::new();
    for depth in 0..80 {
        source.push_str(&format!("{}if True:\n", " ".repeat(depth * 4)));
    }
    source.push_str(&format!("{}pass\n", " ".repeat(80 * 4)));
    assert!(parse(&source).unwrap_err().message.contains("block nesting limit"));
}

#[test]
fn examples_match_expected_output() {
    assert_eq!(run(r#"# Welcome to Astra.
name = "Astra"
version = 0.1
print("Olá,", name)
print("Versão:", version)
"#).unwrap(), "Olá, Astra\nVersão: 0.1\n");
    assert_eq!(run(r#"# Iterative Fibonacci; functions and for-loops are planned.
a = 0
b = 1
i = 0

while i < 10:
    print(a)
    next_value = a + b
    a = b
    b = next_value
    i = i + 1
"#).unwrap(), "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
    assert_eq!(run(r#"score = 82

if score >= 70 and score <= 100:
    print("Aprovado")
else:
    print("Revisar resultado")

print(False and (1 / 0))
print(7 // 3, -7 % 3)
"#).unwrap(), "Aprovado\nFalse\n2 2\n");
}

}
