// GENERATED validation bundle; see tools/bundle_for_playground.py.
mod astra_syntax {
mod lexer {
use super::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Int(i64), IntBoundary, Float(f64), Str(String), Name(String),
    True, False, None, If, Else, While, Print, Pass, And, Or, Not, Def, Return, For, In, Break, Continue, Class, Import, As,
    Plus, Minus, Star, Slash, FloorDiv, Percent,
    Equal, EqEq, Ne, Lt, Le, Gt, Ge,
    LParen, RParen, LBracket, RBracket, LBrace, RBrace, Comma, Colon, Dot,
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
                        "def" => Kind::Def, "return" => Kind::Return,
                        "class" => Kind::Class, "import" => Kind::Import, "as" => Kind::As,
                        "for" => Kind::For, "in" => Kind::In, "break" => Kind::Break, "continue" => Kind::Continue,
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
                ',' => Kind::Comma, ':' => Kind::Colon, '.' => Kind::Dot,
                '[' => Kind::LBracket, ']' => Kind::RBracket,
                '{' => Kind::LBrace, '}' => Kind::RBrace,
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
    fn identifier(&mut self, label: &str) -> Result<String, Diagnostic> {
        let token = self.expect(&Kind::Name(String::new()), label)?;
        match token.kind {
            Kind::Name(name) => Ok(name),
            _ => unreachable!("expect checked the identifier token"),
        }
    }
    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.current().span;
        let kind = if self.accept(&Kind::Class) {
            let name = self.identifier("class name")?;
            let body = self.suite()?;
            return Ok(Stmt { span, kind: StmtKind::Class { name, body } });
        } else if self.accept(&Kind::Import) {
            let module = self.identifier("module name")?;
            let alias = if self.accept(&Kind::As) { self.identifier("module alias")? } else { module.clone() };
            StmtKind::Import { module, alias }
        } else if self.accept(&Kind::Def) {
            let name = self.identifier("function name")?;
            self.expect(&Kind::LParen, "'('")?;
            let mut params = Vec::new();
            if !self.at(&Kind::RParen) {
                loop {
                    params.push(self.identifier("parameter name")?);
                    if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) { break; }
                }
            }
            self.expect(&Kind::RParen, "')'")?;
            let body = self.suite()?;
            return Ok(Stmt { span, kind: StmtKind::Def { name, params, body } });
        } else if self.accept(&Kind::Return) {
            let value = if self.at(&Kind::Newline) { None } else { Some(self.expression(0)?) };
            StmtKind::Return(value)
        } else if self.accept(&Kind::If) {
            let condition = self.expression(0)?;
            let then_body = self.suite()?;
            let else_body = if self.accept(&Kind::Else) { self.suite()? } else { Vec::new() };
            return Ok(Stmt { span, kind: StmtKind::If { condition, then_body, else_body } });
        } else if self.accept(&Kind::For) {
            let name = self.identifier("iteration variable")?;
            self.expect(&Kind::In, "'in'")?;
            let iterable = self.expression(0)?;
            let body = self.suite()?;
            return Ok(Stmt { span, kind: StmtKind::For { name, iterable, body } });
        } else if self.accept(&Kind::Break) {
            StmtKind::Break
        } else if self.accept(&Kind::Continue) {
            StmtKind::Continue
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
        } else {
            let target = self.expression(0)?;
            if self.accept(&Kind::Equal) {
                let value = self.expression(0)?;
                match target.kind {
                    ExprKind::Name(name) => StmtKind::Assign(name, value),
                    ExprKind::Index(collection, index) => StmtKind::SetIndex { collection: *collection, index: *index, value },
                    ExprKind::Attr(object, name) => StmtKind::SetAttr { object: *object, name, value },
                    _ => return Err(Diagnostic::new(target.span, "invalid assignment target")),
                }
            } else {
                StmtKind::Expr(target)
            }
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
            Kind::LBracket => {
                let mut items = Vec::new();
                if !self.at(&Kind::RBracket) {
                    loop {
                        items.push(self.expression(0)?);
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RBracket) { break; }
                    }
                }
                self.expect(&Kind::RBracket, "']'")?;
                Expr { span, kind: ExprKind::List(items) }
            }
            Kind::LBrace => {
                let mut entries = Vec::new();
                if !self.at(&Kind::RBrace) {
                    loop {
                        let key = self.expression(0)?;
                        self.expect(&Kind::Colon, "':' between dictionary key and value")?;
                        let value = self.expression(0)?;
                        entries.push((key, value));
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RBrace) { break; }
                    }
                }
                self.expect(&Kind::RBrace, "'}'")?;
                Expr { span, kind: ExprKind::Dict(entries) }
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
            if min_prec <= 8 && self.at(&Kind::Dot) {
                self.count_expr_node()?;
                let attr_span = self.advance().span;
                let name = self.identifier("attribute name")?;
                lhs = Expr { span: attr_span, kind: ExprKind::Attr(Box::new(lhs), name) };
                continue;
            }
            if min_prec <= 8 && self.at(&Kind::LBracket) {
                self.count_expr_node()?;
                let index_span = self.advance().span;
                let index = self.expression(0)?;
                self.expect(&Kind::RBracket, "']'")?;
                lhs = Expr { span: index_span, kind: ExprKind::Index(Box::new(lhs), Box::new(index)) };
                continue;
            }
            // Call binds more tightly than unary operators.
            if min_prec <= 8 && self.at(&Kind::LParen) {
                self.count_expr_node()?;
                let call_span = self.advance().span;
                let mut args = Vec::new();
                if !self.at(&Kind::RParen) {
                    loop {
                        args.push(self.expression(0)?);
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) { break; }
                    }
                }
                self.expect(&Kind::RParen, "')'")?;
                lhs = Expr { span: call_span, kind: ExprKind::Call(Box::new(lhs), args) };
                continue;
            }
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

#[cfg(test)]
mod fuzz_smoke {
    use super::*;
    #[test]
    fn deterministic_small_malformed_sources_never_panic() {
        let alphabet = b"abc012 +-*/%=<>!()[]{}:,\"'#\n\t";
        let mut seed = 0x715a_39c2u64;
        for case in 0..1000 {
            let mut source = String::new();
            for _ in 0..(case % 90) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                source.push(alphabet[(seed >> 32) as usize % alphabet.len()] as char);
            }
            let result = std::panic::catch_unwind(|| parse(&source));
            assert!(result.is_ok(), "parser panicked on {source:?}");
        }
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
    Call(Box<Expr>, Vec<Expr>),
    List(Vec<Expr>),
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
pub enum StmtKind {
    Assign(String, Expr),
    SetIndex { collection: Expr, index: Expr, value: Expr },
    SetAttr { object: Expr, name: String, value: Expr },
    Import { module: String, alias: String },
    Class { name: String, body: Vec<Stmt> },
    Print(Vec<Expr>),
    Expr(Expr),
    If { condition: Expr, then_body: Vec<Stmt>, else_body: Vec<Stmt> },
    While { condition: Expr, body: Vec<Stmt> },
    For { name: String, iterable: Expr, body: Vec<Stmt> },
    Break,
    Continue,
    Def { name: String, params: Vec<String>, body: Vec<Stmt> },
    Return(Option<Expr>),
    Pass,
}

}
mod astra_bytecode {
mod verifier {
//! Verify structural operands and stack heights before interpreting bytecode.
use crate::astra_bytecode::{Instruction, Location, Op, Program, Value};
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
    let default_location = Location { line: 1, column: 1 };
    for value in &program.constants {
        let invalid = match value {
            Value::Function(id) if *id >= program.functions.len() => Some("invalid function constant"),
            Value::Range(range) if range.step == 0 => Some("invalid zero-step range constant"),
            Value::Class(id) if *id >= program.classes.len() => Some("invalid class constant"),
            Value::Module(_) | Value::Instance(_) | Value::BoundMethod { .. } | Value::Iterator(_) | Value::List(_) | Value::Dict(_) => Some("heap reference or iterator is not a valid constant"),
            _ => None,
        };
        if let Some(message) = invalid {
            return Err(VerificationError { location: default_location, message: message.into() });
        }
    }
    for class in &program.classes {
        for (_, id) in &class.methods {
            if !program.functions.get(*id).map_or(false, |f| f.arity > 0) {
                return Err(VerificationError { location: default_location, message: "invalid method function".into() });
            }
        }
    }
    for module in &program.modules {
        if !program.functions.get(module.init).map_or(false, |f| f.arity == 0)
            || module.exports.iter().any(|(_, slot)| *slot >= program.globals.len()) {
            return Err(VerificationError { location: default_location, message: "invalid module metadata".into() });
        }
    }
    let mut max_stack = verify_chunk(program, &program.code, None)?;
    for function in &program.functions {
        if function.arity > function.locals.len() {
            return Err(VerificationError {
                location: function.code.first().map(|i| i.location).unwrap_or(default_location),
                message: "function arity exceeds local slot count".into(),
            });
        }
        max_stack = max_stack.max(verify_chunk(program, &function.code, Some(function.locals.len()))?);
    }
    Ok(Verified { max_stack })
}

fn verify_chunk(program: &Program, code: &[Instruction], local_count: Option<usize>) -> Result<usize, VerificationError> {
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
            Op::GetAttr(i) | Op::StoreAttr(i) if !matches!(program.constants.get(i), Some(Value::Str(_))) => Some("invalid attribute name operand"),
            Op::ImportModule(i) if i >= program.modules.len() => Some("invalid module index"),
            Op::LoadGlobal(i) | Op::StoreGlobal(i) if i >= program.globals.len() => Some("invalid global index"),
            Op::Jump(i) | Op::JumpIfFalse(i) | Op::JumpIfTrue(i) if i >= code.len() => Some("invalid jump target"),
            Op::LoadLocal(i) | Op::StoreLocal(i) if local_count.map_or(true, |count| i >= count) => Some("invalid local index"),
            Op::Return if local_count.is_none() => Some("return outside function chunk"),
            Op::Halt if local_count.is_some() => Some("Halt inside function chunk"),
            Op::Call(n) | Op::DropBelowTop(n) if n == usize::MAX => Some("operand count overflow"),
            Op::BuildDict(n) if n > usize::MAX / 2 => Some("dictionary operand count overflow"),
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
            Op::Constant(_) | Op::LoadGlobal(_) | Op::LoadLocal(_) | Op::ImportModule(_) => (0, 0, 1),
            Op::GetAttr(_) => (1, 1, 1),
            Op::StoreAttr(_) => (2, 2, 0),
            Op::StoreGlobal(_) | Op::StoreLocal(_) | Op::Pop => (1, 1, 0),
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod
                | Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => (2, 2, 1),
            Op::Neg | Op::Pos | Op::Not => (1, 1, 1),
            Op::Print(n) => (n, n, 0),
            Op::JumpIfFalse(_) | Op::JumpIfTrue(_) => (1, 0, 0),
            Op::Call(n) | Op::DropBelowTop(n) => (n + 1, n + 1, 1),
            Op::GetIter => (1, 1, 1),
            Op::IterNext => (1, 0, 2),
            Op::BuildList(n) => (n, n, 1),
            Op::BuildDict(n) => (2*n, 2*n, 1),
            Op::GetIndex => (2, 2, 1),
            Op::StoreIndex => (3, 3, 0),
            Op::Return => (1, 1, 0),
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
            Op::Return => {
                if height != 1 { return Err(fail("Return requires exactly one operand")); }
            }
            Op::Jump(target) => visit(target)?,
            Op::JumpIfFalse(target) | Op::JumpIfTrue(target) => {
                visit(target)?;
                visit(ip + 1)?;
            }
            _ => visit(ip + 1)?,
        }
    }
    Ok(max_stack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astra_bytecode::Function;

    fn program(ops: &[Op]) -> Program {
        Program {
            constants: vec![Value::Int(1)],
            globals: vec!["x".into()],
            functions: Vec::new(),
            classes: Vec::new(),
            modules: Vec::new(),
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
    fn checks_function_metadata_and_chunk_context() {
        let mut p = program(&[Op::Halt]);
        p.functions.push(Function {
            name: "f".into(), arity: 0, locals: Vec::new(),
            code: program(&[Op::Constant(0), Op::Return]).code,
        });
        p.constants.push(Value::Function(0));
        assert!(verify(&p).is_ok());
        p.functions[0].arity = 1;
        assert!(verify(&p).is_err());
        p.functions[0].arity = 0;
        p.functions[0].code = program(&[Op::LoadLocal(0), Op::Return]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code = program(&[Op::Halt]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code = program(&[Op::Constant(0), Op::Constant(0), Op::Return]).code;
        assert!(verify(&p).is_err());
        assert!(verify(&program(&[Op::Constant(0), Op::Return])).is_err());
        p.functions[0].code = program(&[Op::Constant(0), Op::Return]).code;
        p.constants.push(Value::Function(99));
        assert!(verify(&p).is_err());
    }
    #[test]
    fn iterator_and_return_cleanup_stack_effects() {
        let mut p = program(&[Op::Halt]);
        p.functions.push(Function { name: "bad".into(), arity: 0, locals: vec![],
            code: program(&[Op::Constant(0), Op::GetIter, Op::IterNext, Op::Pop, Op::DropBelowTop(1), Op::Return]).code });
        // Stack heights are valid; runtime still checks iterable types.
        assert!(verify(&p).is_ok());
        p.functions[0].code = program(&[Op::IterNext, Op::Return]).code;
        assert!(verify(&p).is_err());
        p.functions[0].code = program(&[Op::Constant(0), Op::DropBelowTop(usize::MAX), Op::Return]).code;
        assert!(verify(&p).is_err());
    }
    #[test]
    fn rejects_invalid_collection_bytecode() {
        for ops in [
            vec![Op::BuildList(1), Op::Halt],
            vec![Op::BuildDict(usize::MAX), Op::Halt],
            vec![Op::Constant(0), Op::GetIndex, Op::Halt],
            vec![Op::Constant(0), Op::StoreIndex, Op::Halt],
        ] {
            assert!(verify(&program(&ops)).is_err(), "{ops:?}");
        }
        let mut p = program(&[Op::Halt]);
        p.constants.push(Value::List(0));
        assert!(verify(&p).is_err());
    }
    #[test]
    fn accepts_infinite_balanced_loop() {
        assert!(verify(&program(&[Op::Jump(0)])).is_ok());
    }
}

}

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
    None, Bool(bool), Int(i64), Float(f64), Str(String), Function(usize), Builtin(Builtin), Range(RangeValue), List(usize), Dict(usize), Iterator(IteratorValue), Class(usize), Instance(usize), BoundMethod { receiver: usize, function: usize }, Module(usize),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::None => false, Self::Bool(v) => *v, Self::Int(v) => *v != 0,
            Self::Float(v) => *v != 0.0, Self::Str(v) => !v.is_empty(), Self::Function(_) | Self::Builtin(_) | Self::Iterator(_) | Self::List(_) | Self::Dict(_) | Self::Class(_) | Self::Instance(_) | Self::BoundMethod { .. } | Self::Module(_) => true, Self::Range(v) => v.contains_first(),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::None => "None", Self::Bool(_) => "bool", Self::Int(_) => "int",
            Self::Float(_) => "float", Self::Str(_) => "str", Self::Function(_) => "function",
            Self::Builtin(_) => "builtin", Self::Range(_) => "range", Self::List(_) => "list", Self::Dict(_) => "dict", Self::Iterator(_) => "iterator",
            Self::Class(_) => "class", Self::Instance(_) => "instance", Self::BoundMethod { .. } => "method", Self::Module(_) => "module",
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
            Self::Class(i) => write!(f, "<class #{i}>"), Self::Instance(i) => write!(f, "<instance #{i}>"),
            Self::BoundMethod { function, .. } => write!(f, "<bound method #{function}>"), Self::Module(i) => write!(f, "<module #{i}>"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Constant(usize), LoadGlobal(usize), StoreGlobal(usize), LoadLocal(usize), StoreLocal(usize),
    Pop, Add, Sub, Mul, Div, FloorDiv, Mod, Neg, Pos, Not,
    Eq, Ne, Lt, Le, Gt, Ge,
    Jump(usize), JumpIfFalse(usize), JumpIfTrue(usize),
    Print(usize), Call(usize), GetIter, IterNext, DropBelowTop(usize), BuildList(usize), BuildDict(usize), GetIndex, StoreIndex, GetAttr(usize), StoreAttr(usize), ImportModule(usize), Return, Halt,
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

#[derive(Clone, Debug)]
pub struct Class {
    pub name: String,
    pub methods: Vec<(String, usize)>,
}
#[derive(Clone, Debug)]
pub struct Module {
    pub name: String,
    pub init: usize,
    pub exports: Vec<(String, usize)>,
}
#[derive(Clone, Debug, Default)]
pub struct Program {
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

}
mod astra_compiler {
use crate::astra_bytecode::{Class, Module, Function, Instruction, Location, Op, Program, Value};
use crate::astra_syntax::{Binary, Diagnostic, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::{BTreeMap, HashMap};

pub fn compile(statements: &[Stmt]) -> Result<Program, Diagnostic> {
    compile_with_modules(statements, &BTreeMap::new())
}

pub fn compile_with_modules(statements: &[Stmt], sources: &BTreeMap<String, Vec<Stmt>>) -> Result<Program, Diagnostic> {
    let mut compiler = Compiler { program: Program::default(), slots: HashMap::new(), locals: None, loops: Vec::new(), namespace: None, module_ids: HashMap::new() };
    for name in sources.keys() {
        compiler.module_ids.insert(name.clone(), compiler.program.modules.len());
        compiler.program.modules.push(Module { name: name.clone(), init: 0, exports: Vec::new() });
    }
    for stmt in statements { compiler.statement(stmt, true)?; }
    let end = statements.last().map(|s| s.span).unwrap_or(Span { line: 1, column: 1 });
    compiler.emit(Op::Halt, end);
    for (name, body) in sources {
        compiler.compile_module(name, body)?;
    }
    Ok(compiler.program)
}

#[derive(Default)]
struct LocalScope {
    names: Vec<String>,
    slots: HashMap<String, usize>,
}
impl LocalScope {
    fn add(&mut self, name: &str) {
        if !self.slots.contains_key(name) {
            self.slots.insert(name.to_owned(), self.names.len());
            self.names.push(name.to_owned());
        }
    }
    fn collect(&mut self, body: &[Stmt]) {
        for stmt in body {
            match &stmt.kind {
                StmtKind::Assign(name, _) => self.add(name),
                StmtKind::Import { alias, .. } => self.add(alias),
                StmtKind::Class { name, .. } | StmtKind::Def { name, .. } => self.add(name),
                StmtKind::If { then_body, else_body, .. } => {
                    self.collect(then_body);
                    self.collect(else_body);
                }
                StmtKind::While { body, .. } => self.collect(body),
                StmtKind::For { name, body, .. } => { self.add(name); self.collect(body); }
                _ => {}
            }
        }
    }
}
struct LoopScope {
    continue_target: usize,
    breaks: Vec<usize>,
    owns_iterator: bool,
}

struct Compiler {
    program: Program,
    slots: HashMap<String, usize>,
    locals: Option<LocalScope>,
    loops: Vec<LoopScope>,
    namespace: Option<String>,
    module_ids: HashMap<String, usize>,
}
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
    fn global_slot(&mut self, name: &str) -> usize {
        let qualified = match &self.namespace {
            Some(namespace) => format!("{namespace}::{name}"),
            None => name.to_owned(),
        };
        if let Some(&slot) = self.slots.get(&qualified) { return slot; }
        let slot = self.program.globals.len();
        self.program.globals.push(qualified.clone());
        self.slots.insert(qualified, slot);
        slot
    }
    fn local_slot(&self, name: &str) -> Option<usize> {
        self.locals.as_ref().and_then(|scope| scope.slots.get(name).copied())
    }
    fn constant(&mut self, value: Value) -> usize {
        let index = self.program.constants.len();
        self.program.constants.push(value);
        index
    }
    fn emit_constant(&mut self, value: Value, span: Span) {
        let index = self.constant(value);
        self.emit(Op::Constant(index), span);
    }
    fn compile_module(&mut self, name: &str, body: &[Stmt]) -> Result<(), Diagnostic> {
        let root = std::mem::take(&mut self.program.code);
        self.namespace = Some(name.to_owned());
        let mut bindings = LocalScope::default();
        bindings.collect(body);
        let exports = bindings.names.into_iter().map(|name| {
            let slot = self.global_slot(&name);
            (name, slot)
        }).collect();
        for stmt in body { self.statement(stmt, true)?; }
        let span = Span { line: 1, column: 1 };
        self.emit_constant(Value::None, span);
        self.emit(Op::Return, span);
        let code = std::mem::replace(&mut self.program.code, root);
        let init = self.program.functions.len();
        self.program.functions.push(Function { name: format!("<module {name}>"), arity: 0, locals: vec![], code });
        let id = self.module_ids[name];
        self.program.modules[id].exports = exports;
        self.program.modules[id].init = init;
        self.namespace = None;
        Ok(())
    }
    fn store_name(&mut self, name: &str, span: Span) {
        if let Some(slot) = self.local_slot(name) {
            self.emit(Op::StoreLocal(slot), span);
        } else {
            let slot = self.global_slot(name);
            self.emit(Op::StoreGlobal(slot), span);
        }
    }
    fn patch_breaks(&mut self) {
        let scope = self.loops.pop().expect("loop scope active");
        for jump in scope.breaks { self.patch(jump); }
    }
    fn statement(&mut self, stmt: &Stmt, module_level: bool) -> Result<(), Diagnostic> {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Assign(name, value) => {
                self.expression(value);
                self.store_name(name, span);
            }
            StmtKind::SetIndex { collection, index, value } => {
                // As in Python, evaluate assignment RHS before the target.
                self.expression(value);
                self.expression(collection);
                self.expression(index);
                self.emit(Op::StoreIndex, span);
            }
            StmtKind::SetAttr { object, name, value } => {
                self.expression(value);
                self.expression(object);
                let attr = self.constant(Value::Str(name.clone()));
                self.emit(Op::StoreAttr(attr), span);
            }
            StmtKind::Import { module, alias } => {
                let id = *self.module_ids.get(module).ok_or_else(|| Diagnostic::new(span, format!("module '{module}' not found")))?;
                self.emit(Op::ImportModule(id), span);
                self.store_name(alias, span);
            }
            StmtKind::Class { name, body } => {
                if !module_level { return Err(Diagnostic::new(span, "classes must be at module level")); }
                let mut methods: Vec<(String, usize)> = Vec::new();
                for stmt in body {
                    match &stmt.kind {
                        StmtKind::Def { name: method, params, body } => {
                            if params.is_empty() { return Err(Diagnostic::new(stmt.span, "method requires a receiver parameter")); }
                            if methods.iter().any(|(n, _)| n == method) { return Err(Diagnostic::new(stmt.span, "duplicate method")); }
                            let id = self.function_body(&format!("{name}.{method}"), params, body, stmt.span)?;
                            methods.push((method.clone(), id));
                        }
                        StmtKind::Pass => {}
                        _ => return Err(Diagnostic::new(stmt.span, "class supports methods and pass only")),
                    }
                }
                let id = self.program.classes.len();
                self.program.classes.push(Class { name: name.clone(), methods });
                self.emit_constant(Value::Class(id), span);
                self.store_name(name, span);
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
                for child in then_body { self.statement(child, false)?; }
                let finish = self.emit(Op::Jump(0), span);
                self.patch(otherwise);
                self.emit(Op::Pop, span);
                for child in else_body { self.statement(child, false)?; }
                self.patch(finish);
            }
            StmtKind::While { condition, body } => {
                let begin = self.program.code.len();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                self.loops.push(LoopScope { continue_target: begin, breaks: Vec::new(), owns_iterator: false });
                for child in body { self.statement(child, false)?; }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span);
                // Break jumps past the false-condition cleanup.
                self.patch_breaks();
            }
            StmtKind::For { name, iterable, body } => {
                self.expression(iterable);
                self.emit(Op::GetIter, span);
                let begin = self.program.code.len();
                self.emit(Op::IterNext, span); // iterator, value-or-None, has_item
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span); // has_item
                self.store_name(name, span); // value
                self.loops.push(LoopScope { continue_target: begin, breaks: Vec::new(), owns_iterator: true });
                for child in body { self.statement(child, false)?; }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span); // false flag
                self.emit(Op::Pop, span); // None sentinel
                self.patch_breaks(); // break owns iterator but no flag/sentinel
                self.emit(Op::Pop, span); // iterator
            }
            StmtKind::Break => {
                if self.loops.is_empty() { return Err(Diagnostic::new(span, "break outside loop")); }
                let jump = self.emit(Op::Jump(0), span);
                self.loops.last_mut().expect("loop scope active").breaks.push(jump);
            }
            StmtKind::Continue => {
                let begin = self.loops.last().ok_or_else(|| Diagnostic::new(span, "continue outside loop"))?.continue_target;
                self.emit(Op::Jump(begin), span);
            }
            StmtKind::Def { name, params, body } => {
                if !module_level || self.locals.is_some() {
                    return Err(Diagnostic::new(span, "function definitions must be at module level"));
                }
                self.function(name, params, body, span)?;
            }
            StmtKind::Return(value) => {
                if self.locals.is_none() {
                    return Err(Diagnostic::new(span, "return outside function"));
                }
                if let Some(expr) = value { self.expression(expr); }
                else { self.emit_constant(Value::None, span); }
                let iterators = self.loops.iter().filter(|scope| scope.owns_iterator).count();
                if iterators > 0 { self.emit(Op::DropBelowTop(iterators), span); }
                self.emit(Op::Return, span);
            }
        }
        Ok(())
    }
    fn function(&mut self, name: &str, params: &[String], body: &[Stmt], span: Span) -> Result<(), Diagnostic> {
        let global = self.global_slot(name);
        let id = self.function_body(name, params, body, span)?;
        self.emit_constant(Value::Function(id), span);
        self.emit(Op::StoreGlobal(global), span);
        Ok(())
    }
    fn function_body(&mut self, name: &str, params: &[String], body: &[Stmt], span: Span) -> Result<usize, Diagnostic> {
        let mut locals = LocalScope::default();
        for param in params {
            if locals.slots.contains_key(param) {
                return Err(Diagnostic::new(span, format!("duplicate parameter '{param}'")));
            }
            locals.add(param);
        }
        locals.collect(body);
        let module_code = std::mem::take(&mut self.program.code);
        self.locals = Some(locals);
        for stmt in body { self.statement(stmt, false)?; }
        // Falling off the end of any function returns None.
        self.emit_constant(Value::None, span);
        self.emit(Op::Return, span);
        let code = std::mem::replace(&mut self.program.code, module_code);
        let local_names = self.locals.take().expect("function has a local scope").names;
        let id = self.program.functions.len();
        self.program.functions.push(Function { name: name.to_owned(), arity: params.len(), locals: local_names, code });
        Ok(id)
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
                self.emit_constant(value, span);
            }
            ExprKind::Name(name) => {
                if let Some(slot) = self.local_slot(name) {
                    self.emit(Op::LoadLocal(slot), span);
                } else {
                    let slot = self.global_slot(name);
                    self.emit(Op::LoadGlobal(slot), span);
                }
            }
            ExprKind::List(items) => {
                for item in items { self.expression(item); }
                self.emit(Op::BuildList(items.len()), span);
            }
            ExprKind::Dict(entries) => {
                for (key, value) in entries {
                    self.expression(key);
                    self.expression(value);
                }
                self.emit(Op::BuildDict(entries.len()), span);
            }
            ExprKind::Index(collection, index) => {
                self.expression(collection);
                self.expression(index);
                self.emit(Op::GetIndex, span);
            }
            ExprKind::Attr(object, name) => {
                self.expression(object);
                let attr = self.constant(Value::Str(name.clone()));
                self.emit(Op::GetAttr(attr), span);
            }
            ExprKind::Call(callee, args) => {
                self.expression(callee);
                for arg in args { self.expression(arg); }
                self.emit(Op::Call(args.len()), span);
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
pub fn equal(a: &Value, b: &Value) -> bool {
    compare(a, b) == Some(Ordering::Equal) || a == b
}
pub fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    let bad = || format!("operation {op:?} is not supported for {} and {}", a.type_name(), b.type_name());
    match op {
        Op::Eq | Op::Ne => {
            let equal = equal(&a, &b);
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

mod heap {
//! VM-owned collection heap with stable handles and iterative mark/sweep.
use crate::astra_bytecode::{IteratorValue, RangeIterator, Value};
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
enum Object { List(Vec<Value>), Dict(Dictionary), Instance { class: usize, fields: HashMap<String, Value> } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapStats {
    pub allocations: usize,
    pub collections: usize,
    pub reclaimed: usize,
    pub live_objects: usize,
    pub peak_live_objects: usize,
    pub arena_slots: usize,
}
pub struct Heap {
    objects: Vec<Option<Object>>,
    free: Vec<usize>,
    stats: HeapStats,
    since_collection: usize,
    min_threshold: usize,
    next_threshold: usize,
}
impl Default for Heap {
    fn default() -> Self {
        Self {
            objects: Vec::new(), free: Vec::new(), stats: HeapStats::default(),
            since_collection: 0, min_threshold: 256, next_threshold: 256,
        }
    }
}
fn handle(value: &Value) -> Option<usize> {
    match value {
        Value::List(id) | Value::Dict(id) | Value::Instance(id) => Some(*id),
        Value::BoundMethod { receiver, .. } => Some(*receiver),
        Value::Iterator(IteratorValue::List { id, .. } | IteratorValue::Dict { id, .. }) => Some(*id),
        _ => None,
    }
}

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
            Some(Some(Object::List(items))) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    fn list_mut(&mut self, id: usize) -> Result<&mut Vec<Value>, String> {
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
        match self.objects.get_mut(id) {
            Some(Some(Object::Dict(dict))) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    pub fn set_threshold(&mut self, threshold: usize) {
        self.min_threshold = threshold.max(1);
        self.next_threshold = self.min_threshold;
    }
    pub fn should_collect(&self) -> bool { self.since_collection >= self.next_threshold }
    pub fn stats(&self) -> HeapStats { self.stats }
    fn allocate(&mut self, object: Object) -> usize {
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
        self.stats.arena_slots = self.objects.len();
        self.since_collection = self.since_collection.saturating_add(1);
        id
    }
    // Called only at instruction boundaries, with all VM roots present.
    pub fn collect<'a>(&mut self, roots: impl IntoIterator<Item = &'a Value>) {
        let mut marked = vec![false; self.objects.len()];
        let mut pending: Vec<usize> = roots.into_iter().filter_map(handle).collect();
        while let Some(id) = pending.pop() {
            if id >= marked.len() || marked[id] { continue; }
            if let Some(object) = &self.objects[id] {
                marked[id] = true;
                match object {
                    Object::List(items) => pending.extend(items.iter().filter_map(handle)),
                    Object::Dict(dict) => pending.extend(dict.entries.iter().filter_map(|(_, v)| handle(v))),
                    Object::Instance { fields, .. } => pending.extend(fields.values().filter_map(handle)),
                }
            }
        }
        for (id, slot) in self.objects.iter_mut().enumerate() {
            if !marked[id] && slot.take().is_some() {
                self.free.push(id);
                self.stats.live_objects -= 1;
                self.stats.reclaimed = self.stats.reclaimed.saturating_add(1);
            }
        }
        self.stats.collections = self.stats.collections.saturating_add(1);
        self.since_collection = 0;
        self.next_threshold = self.min_threshold.max(self.stats.live_objects);
    }
    pub fn new_instance(&mut self, class: usize) -> Value {
        Value::Instance(self.allocate(Object::Instance { class, fields: HashMap::new() }))
    }
    pub fn instance_attr(&self, id: usize, name: &str) -> Result<(usize, Option<Value>), String> {
        match self.objects.get(id) {
            Some(Some(Object::Instance { class, fields })) => Ok((*class, fields.get(name).cloned())),
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn set_instance_attr(&mut self, id: usize, name: String, value: Value) -> Result<(), String> {
        match self.objects.get_mut(id) {
            Some(Some(Object::Instance { fields, .. })) => { fields.insert(name, value); Ok(()) }
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn new_list(&mut self, items: Vec<Value>) -> Value {
        Value::List(self.allocate(Object::List(items)))
    }
    pub fn new_dict(&mut self, items: Vec<Value>) -> Result<Value, String> {
        if items.len() % 2 != 0 { return Err("dictionary expects key/value pairs".into()); }
        let mut dict = Dictionary::default();
        let mut values = items.into_iter();
        while let Some(key) = values.next() {
            let value = values.next().ok_or_else(|| "missing dictionary value".to_owned())?;
            dict.set(Key::new(key)?, value);
        }
        Ok(Value::Dict(self.allocate(Object::Dict(dict))))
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

#[cfg(test)]
mod tests {
    use super::*;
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

}

use heap::Heap;
pub use heap::HeapStats;

use crate::astra_bytecode::{verify, Builtin, Location, Op, Program, RangeValue, Value};
use std::{fmt, io::Write};

const DEFAULT_CALL_LIMIT: usize = 256;
// Bound retained memory; larger/deeper frames are freed normally.
const LOCAL_POOL_LIMIT: usize = 32;
const LOCAL_POOL_MAX_SLOTS: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError { pub location: Location, pub message: String }
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for RuntimeError {}

enum FrameExit {
    Normal,
    Construct(Value),
    Module(usize),
}
impl FrameExit {
    fn root(&self) -> Option<&Value> {
        match self { Self::Construct(value) => Some(value), _ => None }
    }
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
    pub heap: HeapStats,
}
pub struct Vm<'a> {
    program: &'a Program,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    frames: Vec<Frame>,
    local_pool: Vec<Vec<Option<Value>>>,
    heap: Heap,
    module_states: Vec<u8>,
    call_limit: usize,
    remaining: Option<u64>,
}
impl<'a> Vm<'a> {
    pub fn new(program: &'a Program) -> Self {
        let globals = program.globals.iter().map(|name| match name.rsplit("::").next().unwrap_or(name.as_str()) {
            "range" => Some(Value::Builtin(Builtin::Range)),
            "len" => Some(Value::Builtin(Builtin::Len)),
            "append" => Some(Value::Builtin(Builtin::Append)),
            "keys" => Some(Value::Builtin(Builtin::Keys)),
            _ => None,
        }).collect();
        Self {
            program, stack: Vec::new(), globals,
            frames: vec![Frame { function: None, ip: 0, stack_base: 0, locals: Vec::new(), exit: FrameExit::Normal }],
            local_pool: Vec::new(), call_limit: DEFAULT_CALL_LIMIT, remaining: None, heap: Heap::default(), module_states: vec![0; program.modules.len()],
        }
    }
    pub fn with_step_limit(mut self, limit: u64) -> Self {
        self.remaining = Some(limit);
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
    pub fn run(self, output: &mut impl Write) -> Result<(), RuntimeError> {
        self.run_with_stats(output).map(|_| ())
    }
    pub fn run_with_stats(mut self, output: &mut impl Write) -> Result<ExecutionStats, RuntimeError> {
        let verified = verify(self.program).map_err(|e| RuntimeError { location: e.location, message: format!("invalid bytecode: {}", e.message) })?;
        self.stack.reserve(verified.max_stack);
        let mut location = Location { line: 1, column: 1 };
        let mut instructions = 0u64;
        loop {
            if self.heap.should_collect() {
                let roots = self.stack.iter()
                    .chain(self.globals.iter().flatten())
                    .chain(self.frames.iter().flat_map(|frame| frame.locals.iter().flatten().chain(frame.exit.root())));
                self.heap.collect(roots);
            }
            let frame_index = self.frames.len() - 1;
            let frame = &self.frames[frame_index];
            let code = match frame.function {
                Some(id) => &self.program.functions[id].code,
                None => &self.program.code,
            };
            let instruction = *code.get(frame.ip).ok_or_else(|| RuntimeError { location, message: "instruction pointer out of bounds".to_owned() })?;
            let base = frame.stack_base;
            let code_len = code.len();
            location = instruction.location;
            let fail = |message: &str| RuntimeError { location, message: message.to_owned() };
            if let Some(remaining) = &mut self.remaining {
                if *remaining == 0 { return Err(fail("VM step limit exceeded")); }
                *remaining -= 1;
            }
            self.frames[frame_index].ip += 1;
            instructions = instructions.saturating_add(1);
            match instruction.op {
                Op::Halt => return Ok(ExecutionStats { instructions, heap: self.heap.stats() }),
                Op::Constant(i) => {
                    let v = self.program.constants.get(i).ok_or_else(|| fail("invalid constant index"))?;
                    self.stack.push(v.clone());
                }
                Op::LoadGlobal(i) => {
                    let slot = self.globals.get(i).ok_or_else(|| fail("invalid global index"))?;
                    self.stack.push(slot.clone().ok_or_else(|| {
                        let name = &self.program.globals[i]; // verified with the global slot
                        fail(&format!("undefined name '{name}'"))
                    })?);
                }
                Op::StoreGlobal(i) => {
                    let value = pop(&mut self.stack, base, location)?;
                    *self.globals.get_mut(i).ok_or_else(|| fail("invalid global index"))? = Some(value);
                }
                Op::LoadLocal(i) => {
                    let frame = &self.frames[frame_index];
                    let slot = frame.locals.get(i).ok_or_else(|| fail("invalid local index"))?;
                    self.stack.push(slot.clone().ok_or_else(|| {
                        let function = frame.function.expect("verified local access");
                        let name = &self.program.functions[function].locals[i];
                        fail(&format!("unbound local '{name}'"))
                    })?);
                }
                Op::StoreLocal(i) => {
                    let value = pop(&mut self.stack, base, location)?;
                    *self.frames[frame_index].locals.get_mut(i).ok_or_else(|| fail("invalid local index"))? = Some(value);
                }
                Op::Pop => { pop(&mut self.stack, base, location)?; }
                Op::Jump(i) => self.frames[frame_index].ip = check_jump(i, code_len, location)?,
                Op::JumpIfFalse(i) | Op::JumpIfTrue(i) => {
                    if self.stack.len() <= base { return Err(fail("stack underflow")); }
                    let truth = self.heap.truthy(self.stack.last().ok_or_else(|| fail("stack underflow"))?).map_err(|e| fail(&e))?;
                    if truth == matches!(instruction.op, Op::JumpIfTrue(_)) {
                        self.frames[frame_index].ip = check_jump(i, code_len, location)?;
                    }
                }
                Op::Print(count) => {
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    for (index, value) in self.stack[first..].iter().enumerate() {
                        if index > 0 { write!(output, " ").map_err(|e| fail(&e.to_string()))?; }
                        let repr = self.heap.format(value).map_err(|e| fail(&e))?;
                        write!(output, "{repr}").map_err(|e| fail(&e.to_string()))?;
                    }
                    writeln!(output).map_err(|e| fail(&e.to_string()))?;
                    self.stack.truncate(first);
                }
                Op::Call(argc) => {
                    let count = argc.checked_add(1).ok_or_else(|| fail("call arity overflow"))?;
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    let callee = self.stack[first].clone();
                    let (id, receiver, exit) = match callee {
                        Value::Builtin(builtin) => {
                            let args = &self.stack[first + 1..];
                            let value = match builtin {
                                Builtin::Range => build_range(args),
                                Builtin::Len => self.heap.len(args),
                                Builtin::Append => self.heap.append(args),
                                Builtin::Keys => self.heap.keys(args),
                            }.map_err(|e| fail(&e))?;
                            self.stack.truncate(first);
                            self.stack.push(value);
                            continue;
                        }
                        Value::Function(id) => (id, None, FrameExit::Normal),
                        Value::BoundMethod { receiver, function } => (function, Some(Value::Instance(receiver)), FrameExit::Normal),
                        Value::Class(class) => {
                            let meta = self.program.classes.get(class).ok_or_else(|| fail("invalid class index"))?;
                            if let Some((_, init)) = meta.methods.iter().find(|(name, _)| name == "__init__") {
                                let instance = self.heap.new_instance(class);
                                (*init, Some(instance.clone()), FrameExit::Construct(instance))
                            } else {
                                if argc != 0 { return Err(fail("class without initializer expects 0 arguments")); }
                                let instance = self.heap.new_instance(class);
                                self.stack.truncate(first);
                                self.stack.push(instance);
                                continue;
                            }
                        }
                        v => return Err(fail(&format!("{} is not callable", v.type_name()))),
                    };
                    let function = self.program.functions.get(id).ok_or_else(|| fail("invalid function index"))?;
                    let offset = usize::from(receiver.is_some());
                    if argc.checked_add(offset) != Some(function.arity) {
                        return Err(fail(&format!("{} expects {} arguments, got {argc}", function.name, function.arity.saturating_sub(offset))));
                    }
                    if self.frames.len() > self.call_limit { return Err(fail("VM call depth limit exceeded")); }
                    // Move arguments directly from the caller stack into recycled
                    // slots. Never allocate an intermediate argument Vec.
                    let mut locals = self.local_pool.pop().unwrap_or_default();
                    locals.resize_with(function.locals.len(), || None);
                    for (slot, value) in locals.iter_mut().zip(receiver.into_iter().chain(self.stack.drain(first + 1..))) {
                        *slot = Some(value);
                    }
                    self.stack.pop();
                    self.frames.push(Frame { function: Some(id), ip: 0, stack_base: first, locals, exit });
                }
                Op::ImportModule(id) => {
                    let state = *self.module_states.get(id).ok_or_else(|| fail("invalid module index"))?;
                    if state == 2 {
                        self.stack.push(Value::Module(id));
                    } else if state == 1 {
                        return Err(fail(&format!("circular import of '{}'", self.program.modules[id].name)));
                    } else {
                        if self.frames.len() > self.call_limit { return Err(fail("VM call depth limit exceeded")); }
                        self.module_states[id] = 1;
                        let init = self.program.modules[id].init;
                        let mut locals = self.local_pool.pop().unwrap_or_default();
                        locals.resize_with(self.program.functions[init].locals.len(), || None);
                        let stack_base = self.stack.len();
                        self.frames.push(Frame { function: Some(init), ip: 0, stack_base, locals, exit: FrameExit::Module(id) });
                    }
                }
                Op::GetAttr(index) => {
                    let name = match &self.program.constants[index] { Value::Str(name) => name, _ => return Err(fail("invalid attribute name")) };
                    let object = pop(&mut self.stack, base, location)?;
                    let value = match object {
                        Value::Instance(receiver) => {
                            let (class, field) = self.heap.instance_attr(receiver, name).map_err(|e| fail(&e))?;
                            if let Some(value) = field { value }
                            else if let Some((_, function)) = self.program.classes[class].methods.iter().find(|(n, _)| n == name) {
                                Value::BoundMethod { receiver, function: *function }
                            } else { return Err(fail(&format!("unknown attribute '{name}'"))); }
                        }
                        Value::Class(class) => {
                            let (_, id) = self.program.classes[class].methods.iter().find(|(n, _)| n == name).ok_or_else(|| fail(&format!("unknown class attribute '{name}'")))?;
                            Value::Function(*id)
                        }
                        Value::Module(id) => {
                            let (_, slot) = self.program.modules[id].exports.iter().find(|(n, _)| n == name).ok_or_else(|| fail(&format!("unknown module attribute '{name}'")))?;
                            self.globals[*slot].clone().ok_or_else(|| fail(&format!("uninitialized module attribute '{name}'")))?
                        }
                        v => return Err(fail(&format!("{} has no attributes", v.type_name()))),
                    };
                    self.stack.push(value);
                }
                Op::StoreAttr(index) => {
                    let name = match &self.program.constants[index] { Value::Str(name) => name.clone(), _ => return Err(fail("invalid attribute name")) };
                    let object = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    if let Value::Instance(id) = object {
                        self.heap.set_instance_attr(id, name, value).map_err(|e| fail(&e))?;
                    } else { return Err(fail("attribute assignment requires instance")); }
                }
                Op::GetIter => {
                    let value = pop(&mut self.stack, base, location)?;
                    self.stack.push(self.heap.iterator(value).map_err(|e| fail(&e))?);
                }
                Op::IterNext => {
                    if self.stack.len() <= base { return Err(fail("stack underflow")); }
                    let iterator = self.stack.last_mut().ok_or_else(|| fail("stack underflow"))?;
                    let item = match iterator {
                        Value::Iterator(iterator) => self.heap.next_item(iterator).map_err(|e| fail(&e))?,
                        _ => return Err(fail("IterNext requires an iterator")),
                    };
                    let has_item = item.is_some();
                    self.stack.push(item.unwrap_or(Value::None));
                    self.stack.push(Value::Bool(has_item));
                }
                Op::DropBelowTop(count) => {
                    let value = pop(&mut self.stack, base, location)?;
                    let next_len = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    self.stack.truncate(next_len);
                    self.stack.push(value);
                }
                Op::BuildList(count) | Op::BuildDict(count) => {
                    let is_dict = matches!(instruction.op, Op::BuildDict(_));
                    let count = if is_dict { count.checked_mul(2).ok_or_else(|| fail("dictionary operand count overflow"))? } else { count };
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    let args = self.stack.split_off(first);
                    let collection = if is_dict { self.heap.new_dict(args).map_err(|e| fail(&e))? } else { self.heap.new_list(args) };
                    self.stack.push(collection);
                }
                Op::GetIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    self.stack.push(self.heap.get_index(collection, index).map_err(|e| fail(&e))?);
                }
                Op::StoreIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    self.heap.set_index(collection, index, value).map_err(|e| fail(&e))?;
                }
                Op::Eq | Op::Ne => {
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    let equal = self.heap.equals(left, right).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(if instruction.op == Op::Eq { equal } else { !equal }));
                }
                Op::Not => {
                    let value = pop(&mut self.stack, base, location)?;
                    let truth = self.heap.truthy(&value).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(!truth));
                }
                Op::Return => {
                    if frame_index == 0 { return Err(fail("return outside function")); }
                    if self.stack.len() != base + 1 { return Err(fail("unbalanced operand stack on return")); }
                    let result = pop(&mut self.stack, base, location)?;
                    let mut frame = self.frames.pop().expect("function frame");
                    // Drop all references before pooling; cached slots are not GC roots.
                    frame.locals.clear();
                    if self.local_pool.len() < LOCAL_POOL_LIMIT && frame.locals.capacity() <= LOCAL_POOL_MAX_SLOTS {
                        self.local_pool.push(frame.locals);
                    }
                    let result = match frame.exit {
                        FrameExit::Normal => result,
                        FrameExit::Construct(instance) => {
                            if result != Value::None { return Err(fail("__init__ must return None")); }
                            instance
                        }
                        FrameExit::Module(id) => {
                            self.module_states[id] = 2;
                            Value::Module(id)
                        }
                    };
                    self.stack.push(result);
                }
                Op::Neg | Op::Pos => {
                    let value = pop(&mut self.stack, base, location)?;
                    self.stack.push(operations::unary(instruction.op, value).map_err(|e| fail(&e))?);
                }
                _ => {
                    // For hot integer arithmetic, resolve checked operations on
                    // borrowed operands without cloning/moving the full Value enum.
                    let len = self.stack.len();
                    if len.saturating_sub(base) >= 2 {
                        if let (Value::Int(a), Value::Int(b)) = (&self.stack[len - 2], &self.stack[len - 1]) {
                            let result = match instruction.op {
                                Op::Add => Some(a.checked_add(*b)),
                                Op::Sub => Some(a.checked_sub(*b)),
                                Op::Mul => Some(a.checked_mul(*b)),
                                _ => None,
                            };
                            if let Some(result) = result {
                                let value = result.ok_or_else(|| fail("integer overflow (i64)"))?;
                                self.stack.pop();
                                self.stack[len - 2] = Value::Int(value);
                                continue;
                            }
                        }
                    }
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    self.stack.push(operations::binary(instruction.op, left, right).map_err(|e| fail(&e))?);
                }
            }
        }
    }
}
fn pop(stack: &mut Vec<Value>, base: usize, location: Location) -> Result<Value, RuntimeError> {
    if stack.len() <= base {
        return Err(RuntimeError { location, message: "stack underflow".to_owned() });
    }
    stack.pop().ok_or_else(|| RuntimeError { location, message: "stack underflow".to_owned() })
}
fn check_jump(target: usize, code_len: usize, location: Location) -> Result<usize, RuntimeError> {
    if target < code_len { Ok(target) } else {
        Err(RuntimeError { location, message: "invalid jump target".to_owned() })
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
    if step == 0 { return Err("range step must not be zero".to_owned()); }
    Ok(Value::Range(RangeValue { start, stop, step }))
}

}
mod astra_vm_baseline {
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
pub fn equal(a: &Value, b: &Value) -> bool {
    compare(a, b) == Some(Ordering::Equal) || a == b
}
pub fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    let bad = || format!("operation {op:?} is not supported for {} and {}", a.type_name(), b.type_name());
    match op {
        Op::Eq | Op::Ne => {
            let equal = equal(&a, &b);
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

mod heap {
//! VM-owned collection heap with stable handles and iterative mark/sweep.
use crate::astra_bytecode::{IteratorValue, RangeIterator, Value};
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
enum Object { List(Vec<Value>), Dict(Dictionary), Instance { class: usize, fields: HashMap<String, Value> } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapStats {
    pub allocations: usize,
    pub collections: usize,
    pub reclaimed: usize,
    pub live_objects: usize,
    pub peak_live_objects: usize,
    pub arena_slots: usize,
}
pub struct Heap {
    objects: Vec<Option<Object>>,
    free: Vec<usize>,
    stats: HeapStats,
    since_collection: usize,
    min_threshold: usize,
    next_threshold: usize,
}
impl Default for Heap {
    fn default() -> Self {
        Self {
            objects: Vec::new(), free: Vec::new(), stats: HeapStats::default(),
            since_collection: 0, min_threshold: 256, next_threshold: 256,
        }
    }
}
fn handle(value: &Value) -> Option<usize> {
    match value {
        Value::List(id) | Value::Dict(id) | Value::Instance(id) => Some(*id),
        Value::BoundMethod { receiver, .. } => Some(*receiver),
        Value::Iterator(IteratorValue::List { id, .. } | IteratorValue::Dict { id, .. }) => Some(*id),
        _ => None,
    }
}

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
            Some(Some(Object::List(items))) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    fn list_mut(&mut self, id: usize) -> Result<&mut Vec<Value>, String> {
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
        match self.objects.get_mut(id) {
            Some(Some(Object::Dict(dict))) => Ok(dict),
            _ => Err("invalid dictionary handle".into()),
        }
    }
    pub fn set_threshold(&mut self, threshold: usize) {
        self.min_threshold = threshold.max(1);
        self.next_threshold = self.min_threshold;
    }
    pub fn should_collect(&self) -> bool { self.since_collection >= self.next_threshold }
    pub fn stats(&self) -> HeapStats { self.stats }
    fn allocate(&mut self, object: Object) -> usize {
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
        self.stats.arena_slots = self.objects.len();
        self.since_collection = self.since_collection.saturating_add(1);
        id
    }
    // Called only at instruction boundaries, with all VM roots present.
    pub fn collect<'a>(&mut self, roots: impl IntoIterator<Item = &'a Value>) {
        let mut marked = vec![false; self.objects.len()];
        let mut pending: Vec<usize> = roots.into_iter().filter_map(handle).collect();
        while let Some(id) = pending.pop() {
            if id >= marked.len() || marked[id] { continue; }
            if let Some(object) = &self.objects[id] {
                marked[id] = true;
                match object {
                    Object::List(items) => pending.extend(items.iter().filter_map(handle)),
                    Object::Dict(dict) => pending.extend(dict.entries.iter().filter_map(|(_, v)| handle(v))),
                    Object::Instance { fields, .. } => pending.extend(fields.values().filter_map(handle)),
                }
            }
        }
        for (id, slot) in self.objects.iter_mut().enumerate() {
            if !marked[id] && slot.take().is_some() {
                self.free.push(id);
                self.stats.live_objects -= 1;
                self.stats.reclaimed = self.stats.reclaimed.saturating_add(1);
            }
        }
        self.stats.collections = self.stats.collections.saturating_add(1);
        self.since_collection = 0;
        self.next_threshold = self.min_threshold.max(self.stats.live_objects);
    }
    pub fn new_instance(&mut self, class: usize) -> Value {
        Value::Instance(self.allocate(Object::Instance { class, fields: HashMap::new() }))
    }
    pub fn instance_attr(&self, id: usize, name: &str) -> Result<(usize, Option<Value>), String> {
        match self.objects.get(id) {
            Some(Some(Object::Instance { class, fields })) => Ok((*class, fields.get(name).cloned())),
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn set_instance_attr(&mut self, id: usize, name: String, value: Value) -> Result<(), String> {
        match self.objects.get_mut(id) {
            Some(Some(Object::Instance { fields, .. })) => { fields.insert(name, value); Ok(()) }
            _ => Err("invalid instance handle".into()),
        }
    }
    pub fn new_list(&mut self, items: Vec<Value>) -> Value {
        Value::List(self.allocate(Object::List(items)))
    }
    pub fn new_dict(&mut self, items: Vec<Value>) -> Result<Value, String> {
        if items.len() % 2 != 0 { return Err("dictionary expects key/value pairs".into()); }
        let mut dict = Dictionary::default();
        let mut values = items.into_iter();
        while let Some(key) = values.next() {
            let value = values.next().ok_or_else(|| "missing dictionary value".to_owned())?;
            dict.set(Key::new(key)?, value);
        }
        Ok(Value::Dict(self.allocate(Object::Dict(dict))))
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

#[cfg(test)]
mod tests {
    use super::*;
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

}

use heap::Heap;
pub use heap::HeapStats;

use crate::astra_bytecode::{verify, Builtin, Location, Op, Program, RangeValue, Value};
use std::{fmt, io::Write};

const DEFAULT_CALL_LIMIT: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError { pub location: Location, pub message: String }
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.location.line, self.location.column, self.message)
    }
}
impl std::error::Error for RuntimeError {}

enum FrameExit {
    Normal,
    Construct(Value),
    Module(usize),
}
impl FrameExit {
    fn root(&self) -> Option<&Value> {
        match self { Self::Construct(value) => Some(value), _ => None }
    }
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
    pub heap: HeapStats,
}
pub struct Vm<'a> {
    program: &'a Program,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    frames: Vec<Frame>,
    heap: Heap,
    module_states: Vec<u8>,
    call_limit: usize,
    remaining: Option<u64>,
}
impl<'a> Vm<'a> {
    pub fn new(program: &'a Program) -> Self {
        let globals = program.globals.iter().map(|name| match name.rsplit("::").next().unwrap_or(name.as_str()) {
            "range" => Some(Value::Builtin(Builtin::Range)),
            "len" => Some(Value::Builtin(Builtin::Len)),
            "append" => Some(Value::Builtin(Builtin::Append)),
            "keys" => Some(Value::Builtin(Builtin::Keys)),
            _ => None,
        }).collect();
        Self {
            program, stack: Vec::new(), globals,
            frames: vec![Frame { function: None, ip: 0, stack_base: 0, locals: Vec::new(), exit: FrameExit::Normal }],
            call_limit: DEFAULT_CALL_LIMIT, remaining: None, heap: Heap::default(), module_states: vec![0; program.modules.len()],
        }
    }
    pub fn with_step_limit(mut self, limit: u64) -> Self {
        self.remaining = Some(limit);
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
    pub fn run(self, output: &mut impl Write) -> Result<(), RuntimeError> {
        self.run_with_stats(output).map(|_| ())
    }
    pub fn run_with_stats(mut self, output: &mut impl Write) -> Result<ExecutionStats, RuntimeError> {
        let verified = verify(self.program).map_err(|e| RuntimeError { location: e.location, message: format!("invalid bytecode: {}", e.message) })?;
        self.stack.reserve(verified.max_stack);
        let mut location = Location { line: 1, column: 1 };
        let mut instructions = 0u64;
        loop {
            if self.heap.should_collect() {
                let roots = self.stack.iter()
                    .chain(self.globals.iter().flatten())
                    .chain(self.frames.iter().flat_map(|frame| frame.locals.iter().flatten().chain(frame.exit.root())));
                self.heap.collect(roots);
            }
            let frame_index = self.frames.len() - 1;
            let frame = &self.frames[frame_index];
            let code = match frame.function {
                Some(id) => &self.program.functions[id].code,
                None => &self.program.code,
            };
            let instruction = *code.get(frame.ip).ok_or_else(|| RuntimeError { location, message: "instruction pointer out of bounds".to_owned() })?;
            let base = frame.stack_base;
            let code_len = code.len();
            location = instruction.location;
            let fail = |message: &str| RuntimeError { location, message: message.to_owned() };
            if let Some(remaining) = &mut self.remaining {
                if *remaining == 0 { return Err(fail("VM step limit exceeded")); }
                *remaining -= 1;
            }
            self.frames[frame_index].ip += 1;
            instructions = instructions.saturating_add(1);
            match instruction.op {
                Op::Halt => return Ok(ExecutionStats { instructions, heap: self.heap.stats() }),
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
                    let value = pop(&mut self.stack, base, location)?;
                    *self.globals.get_mut(i).ok_or_else(|| fail("invalid global index"))? = Some(value);
                }
                Op::LoadLocal(i) => {
                    let frame = &self.frames[frame_index];
                    let slot = frame.locals.get(i).ok_or_else(|| fail("invalid local index"))?;
                    let function = frame.function.ok_or_else(|| fail("local access outside function"))?;
                    let name = &self.program.functions[function].locals[i];
                    self.stack.push(slot.clone().ok_or_else(|| fail(&format!("unbound local '{name}'")))?);
                }
                Op::StoreLocal(i) => {
                    let value = pop(&mut self.stack, base, location)?;
                    *self.frames[frame_index].locals.get_mut(i).ok_or_else(|| fail("invalid local index"))? = Some(value);
                }
                Op::Pop => { pop(&mut self.stack, base, location)?; }
                Op::Jump(i) => self.frames[frame_index].ip = check_jump(i, code_len, location)?,
                Op::JumpIfFalse(i) | Op::JumpIfTrue(i) => {
                    if self.stack.len() <= base { return Err(fail("stack underflow")); }
                    let truth = self.heap.truthy(self.stack.last().ok_or_else(|| fail("stack underflow"))?).map_err(|e| fail(&e))?;
                    if truth == matches!(instruction.op, Op::JumpIfTrue(_)) {
                        self.frames[frame_index].ip = check_jump(i, code_len, location)?;
                    }
                }
                Op::Print(count) => {
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    for (index, value) in self.stack[first..].iter().enumerate() {
                        if index > 0 { write!(output, " ").map_err(|e| fail(&e.to_string()))?; }
                        let repr = self.heap.format(value).map_err(|e| fail(&e))?;
                        write!(output, "{repr}").map_err(|e| fail(&e.to_string()))?;
                    }
                    writeln!(output).map_err(|e| fail(&e.to_string()))?;
                    self.stack.truncate(first);
                }
                Op::Call(argc) => {
                    let count = argc.checked_add(1).ok_or_else(|| fail("call arity overflow"))?;
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    let callee = self.stack[first].clone();
                    let (id, receiver, exit) = match callee {
                        Value::Builtin(builtin) => {
                            let args = &self.stack[first + 1..];
                            let value = match builtin {
                                Builtin::Range => build_range(args),
                                Builtin::Len => self.heap.len(args),
                                Builtin::Append => self.heap.append(args),
                                Builtin::Keys => self.heap.keys(args),
                            }.map_err(|e| fail(&e))?;
                            self.stack.truncate(first);
                            self.stack.push(value);
                            continue;
                        }
                        Value::Function(id) => (id, None, FrameExit::Normal),
                        Value::BoundMethod { receiver, function } => (function, Some(Value::Instance(receiver)), FrameExit::Normal),
                        Value::Class(class) => {
                            let meta = self.program.classes.get(class).ok_or_else(|| fail("invalid class index"))?;
                            if let Some((_, init)) = meta.methods.iter().find(|(name, _)| name == "__init__") {
                                let instance = self.heap.new_instance(class);
                                (*init, Some(instance.clone()), FrameExit::Construct(instance))
                            } else {
                                if argc != 0 { return Err(fail("class without initializer expects 0 arguments")); }
                                let instance = self.heap.new_instance(class);
                                self.stack.truncate(first);
                                self.stack.push(instance);
                                continue;
                            }
                        }
                        v => return Err(fail(&format!("{} is not callable", v.type_name()))),
                    };
                    let function = self.program.functions.get(id).ok_or_else(|| fail("invalid function index"))?;
                    let offset = usize::from(receiver.is_some());
                    if argc.checked_add(offset) != Some(function.arity) {
                        return Err(fail(&format!("{} expects {} arguments, got {argc}", function.name, function.arity.saturating_sub(offset))));
                    }
                    if self.frames.len() > self.call_limit { return Err(fail("VM call depth limit exceeded")); }
                    let args = self.stack.split_off(first + 1);
                    self.stack.pop();
                    let mut locals = vec![None; function.locals.len()];
                    for (slot, value) in locals.iter_mut().zip(receiver.into_iter().chain(args)) { *slot = Some(value); }
                    self.frames.push(Frame { function: Some(id), ip: 0, stack_base: first, locals, exit });
                }
                Op::ImportModule(id) => {
                    let state = *self.module_states.get(id).ok_or_else(|| fail("invalid module index"))?;
                    if state == 2 {
                        self.stack.push(Value::Module(id));
                    } else if state == 1 {
                        return Err(fail(&format!("circular import of '{}'", self.program.modules[id].name)));
                    } else {
                        if self.frames.len() > self.call_limit { return Err(fail("VM call depth limit exceeded")); }
                        self.module_states[id] = 1;
                        let init = self.program.modules[id].init;
                        let locals = vec![None; self.program.functions[init].locals.len()];
                        let stack_base = self.stack.len();
                        self.frames.push(Frame { function: Some(init), ip: 0, stack_base, locals, exit: FrameExit::Module(id) });
                    }
                }
                Op::GetAttr(index) => {
                    let name = match &self.program.constants[index] { Value::Str(name) => name, _ => return Err(fail("invalid attribute name")) };
                    let object = pop(&mut self.stack, base, location)?;
                    let value = match object {
                        Value::Instance(receiver) => {
                            let (class, field) = self.heap.instance_attr(receiver, name).map_err(|e| fail(&e))?;
                            if let Some(value) = field { value }
                            else if let Some((_, function)) = self.program.classes[class].methods.iter().find(|(n, _)| n == name) {
                                Value::BoundMethod { receiver, function: *function }
                            } else { return Err(fail(&format!("unknown attribute '{name}'"))); }
                        }
                        Value::Class(class) => {
                            let (_, id) = self.program.classes[class].methods.iter().find(|(n, _)| n == name).ok_or_else(|| fail(&format!("unknown class attribute '{name}'")))?;
                            Value::Function(*id)
                        }
                        Value::Module(id) => {
                            let (_, slot) = self.program.modules[id].exports.iter().find(|(n, _)| n == name).ok_or_else(|| fail(&format!("unknown module attribute '{name}'")))?;
                            self.globals[*slot].clone().ok_or_else(|| fail(&format!("uninitialized module attribute '{name}'")))?
                        }
                        v => return Err(fail(&format!("{} has no attributes", v.type_name()))),
                    };
                    self.stack.push(value);
                }
                Op::StoreAttr(index) => {
                    let name = match &self.program.constants[index] { Value::Str(name) => name.clone(), _ => return Err(fail("invalid attribute name")) };
                    let object = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    if let Value::Instance(id) = object {
                        self.heap.set_instance_attr(id, name, value).map_err(|e| fail(&e))?;
                    } else { return Err(fail("attribute assignment requires instance")); }
                }
                Op::GetIter => {
                    let value = pop(&mut self.stack, base, location)?;
                    self.stack.push(self.heap.iterator(value).map_err(|e| fail(&e))?);
                }
                Op::IterNext => {
                    if self.stack.len() <= base { return Err(fail("stack underflow")); }
                    let iterator = self.stack.last_mut().ok_or_else(|| fail("stack underflow"))?;
                    let item = match iterator {
                        Value::Iterator(iterator) => self.heap.next_item(iterator).map_err(|e| fail(&e))?,
                        _ => return Err(fail("IterNext requires an iterator")),
                    };
                    let has_item = item.is_some();
                    self.stack.push(item.unwrap_or(Value::None));
                    self.stack.push(Value::Bool(has_item));
                }
                Op::DropBelowTop(count) => {
                    let value = pop(&mut self.stack, base, location)?;
                    let next_len = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    self.stack.truncate(next_len);
                    self.stack.push(value);
                }
                Op::BuildList(count) | Op::BuildDict(count) => {
                    let is_dict = matches!(instruction.op, Op::BuildDict(_));
                    let count = if is_dict { count.checked_mul(2).ok_or_else(|| fail("dictionary operand count overflow"))? } else { count };
                    let first = self.stack.len().checked_sub(count).filter(|n| *n >= base).ok_or_else(|| fail("stack underflow"))?;
                    let args = self.stack.split_off(first);
                    let collection = if is_dict { self.heap.new_dict(args).map_err(|e| fail(&e))? } else { self.heap.new_list(args) };
                    self.stack.push(collection);
                }
                Op::GetIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    self.stack.push(self.heap.get_index(collection, index).map_err(|e| fail(&e))?);
                }
                Op::StoreIndex => {
                    let index = pop(&mut self.stack, base, location)?;
                    let collection = pop(&mut self.stack, base, location)?;
                    let value = pop(&mut self.stack, base, location)?;
                    self.heap.set_index(collection, index, value).map_err(|e| fail(&e))?;
                }
                Op::Eq | Op::Ne => {
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    let equal = self.heap.equals(left, right).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(if instruction.op == Op::Eq { equal } else { !equal }));
                }
                Op::Not => {
                    let value = pop(&mut self.stack, base, location)?;
                    let truth = self.heap.truthy(&value).map_err(|e| fail(&e))?;
                    self.stack.push(Value::Bool(!truth));
                }
                Op::Return => {
                    if frame_index == 0 { return Err(fail("return outside function")); }
                    if self.stack.len() != base + 1 { return Err(fail("unbalanced operand stack on return")); }
                    let result = pop(&mut self.stack, base, location)?;
                    let frame = self.frames.pop().expect("function frame");
                    let result = match frame.exit {
                        FrameExit::Normal => result,
                        FrameExit::Construct(instance) => {
                            if result != Value::None { return Err(fail("__init__ must return None")); }
                            instance
                        }
                        FrameExit::Module(id) => {
                            self.module_states[id] = 2;
                            Value::Module(id)
                        }
                    };
                    self.stack.push(result);
                }
                Op::Neg | Op::Pos => {
                    let value = pop(&mut self.stack, base, location)?;
                    self.stack.push(operations::unary(instruction.op, value).map_err(|e| fail(&e))?);
                }
                _ => {
                    let right = pop(&mut self.stack, base, location)?;
                    let left = pop(&mut self.stack, base, location)?;
                    self.stack.push(operations::binary(instruction.op, left, right).map_err(|e| fail(&e))?);
                }
            }
        }
    }
}
fn pop(stack: &mut Vec<Value>, base: usize, location: Location) -> Result<Value, RuntimeError> {
    if stack.len() <= base {
        return Err(RuntimeError { location, message: "stack underflow".to_owned() });
    }
    stack.pop().ok_or_else(|| RuntimeError { location, message: "stack underflow".to_owned() })
}
fn check_jump(target: usize, code_len: usize, location: Location) -> Result<usize, RuntimeError> {
    if target < code_len { Ok(target) } else {
        Err(RuntimeError { location, message: "invalid jump target".to_owned() })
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
    if step == 0 { return Err("range step must not be zero".to_owned()); }
    Ok(Value::Range(RangeValue { start, stop, step }))
}

}
// Embedded by bundle_perf.py. Baseline and candidate share identical syntax,
// bytecode and compiler. No timing assertion: hosted runners can be noisy.
use std::{hint::black_box, time::Instant};
use astra_bytecode::Program;
use astra_compiler::compile;
use astra_syntax::parse;

const SAMPLES: usize = 7;
fn old(program: &Program) -> (Vec<u8>, u64) {
    let mut out = Vec::new();
    let stats = astra_vm_baseline::Vm::new(black_box(program)).with_step_limit(10_000_000).run_with_stats(&mut out).unwrap();
    (out, stats.instructions)
}
fn new(program: &Program) -> (Vec<u8>, u64) {
    let mut out = Vec::new();
    let stats = astra_vm::Vm::new(black_box(program)).with_step_limit(10_000_000).run_with_stats(&mut out).unwrap();
    (out, stats.instructions)
}
fn median(samples: &[u128]) -> u128 {
    let mut v = samples.to_vec();
    v.sort_unstable();
    v[v.len() / 2]
}
fn native_arithmetic(n: i64) -> String {
    let mut total = 0i64;
    for i in 0..n { total += (i % 97) * 3; }
    format!("{total}\n")
}
#[inline(never)]
fn calculate(x: i64) -> i64 { x * 3 + 7 }
fn native_calls(n: i64) -> String {
    let mut total = 0i64;
    for i in 0..n { total += calculate(i); }
    format!("{total}\n")
}
fn native_collections(n: i64) -> String {
    let mut data = vec![1i64, 2, 3, 4, 5];
    let mut total = 0i64;
    for i in 0..n {
        let idx = (i % 5) as usize;
        data[idx] += 1;
        total += data[idx];
    }
    format!("{} {} {}\n", total, data[0], data[4])
}
fn native_dictionaries(n: i64) -> String {
    let mut data = std::collections::HashMap::from([("value", 0i64), ("count", 0i64)]);
    for i in 0..n {
        *data.get_mut("value").unwrap() += i % 97;
        *data.get_mut("count").unwrap() += 1;
    }
    format!("{} {}\n", data["value"], data["count"])
}
struct NativeCounter { value: i64 }
impl NativeCounter {
    #[inline(never)]
    fn add(&mut self, amount: i64) -> i64 {
        self.value += amount;
        self.value
    }
}
fn native_objects(n: i64) -> String {
    let mut counter = NativeCounter { value: 0 };
    let mut total = 0i64;
    for i in 0..n { total += counter.add(i % 5); }
    format!("{} {}\n", total, counter.value)
}

fn main() {
    println!("ASTRA_PERF_V1 samples={SAMPLES} unit=ns vm_includes_verify_and_init excludes_parse_compile mode=release_required");
    let cases: &[(&str, &str, &str, i64, fn(i64) -> String)] = &[
        ("arithmetic", r#"total = 0
for i in range(100000):
    total = total + (i % 97) * 3
print(total)
"#, "14399055\n", 100000, native_arithmetic),
        ("calls", r#"def calculate(x):
    return x * 3 + 7
total = 0
for i in range(100000):
    total = total + calculate(i)
print(total)
"#, "15000550000\n", 100000, native_calls),
        ("collections", r#"data = [1, 2, 3, 4, 5]
total = 0
for i in range(100000):
    idx = i % 5
    data[idx] = data[idx] + 1
    total = total + data[idx]
print(total, data[0], data[4])
"#, "1000350000 20001 20005\n", 100000, native_collections),
        ("dictionaries", r#"data = {"value": 0, "count": 0}
for i in range(50000):
    data["value"] = data["value"] + i % 97
    data["count"] = data["count"] + 1
print(data["value"], data["count"])
"#, "2398830 50000\n", 50000, native_dictionaries),
        ("objects", r#"class Counter:
    def __init__(self, initial):
        self.value = initial
    def add(self, amount):
        self.value = self.value + amount
        return self.value

counter = Counter(0)
total = 0
for i in range(50000):
    total = total + counter.add(i % 5)
print(total, counter.value)
"#, "2499950000 100000\n", 50000, native_objects),
    ];
    for &(name, source, expected, n, native) in cases {
        let program = compile(&parse(source).unwrap()).unwrap();
        let (a, instructions) = old(&program);
        let (b, count) = new(&program);
        assert_eq!(a, expected.as_bytes());
        assert_eq!(b, a);
        assert_eq!(count, instructions);
        assert_eq!(native(black_box(n)), expected);
        let mut times = [Vec::new(), Vec::new(), Vec::new()];
        let orders = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
        for round in 0..SAMPLES {
            for which in orders[round % orders.len()] {
                let start = Instant::now();
                if which == 2 {
                    let result = black_box(native(black_box(n)));
                    let elapsed = start.elapsed().as_nanos();
                    assert_eq!(result, expected);
                    times[which].push(elapsed);
                } else {
                    let (output, executed) = if which == 0 { old(&program) } else { new(&program) };
                    let elapsed = start.elapsed().as_nanos();
                    assert_eq!(output, expected.as_bytes());
                    assert_eq!(executed, instructions);
                    times[which].push(elapsed);
                }
            }
        }
        println!("CASE {name} instructions={instructions} old_ns={} new_ns={} native_ns={} old_samples={:?} new_samples={:?} native_samples={:?}", median(&times[0]), median(&times[1]), median(&times[2]), times[0], times[1], times[2]);
    }
    println!("ASTRA_PERF_OK");
}
