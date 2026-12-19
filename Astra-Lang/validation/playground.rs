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

mod native {
//! Immutable native module/function identities shared by compiler, verifier and VM.
use super::{Builtin, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeModule { Math, Statistics, Random, Time, Json }

macro_rules! native_functions {
    ($( $variant:ident => ($module:ident, $name:literal) ),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum NativeFunction { $($variant),+ }
        impl NativeFunction {
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => concat!(stringify!($module), ".", $name)),+ }
            }
        }
        impl NativeModule {
            pub fn attribute(self, name: &str) -> Option<Value> {
                let function = match (self, name) {
                    (Self::Math, "pi") => return Some(Value::Float(std::f64::consts::PI)),
                    (Self::Math, "e") => return Some(Value::Float(std::f64::consts::E)),
                    (Self::Math, "tau") => return Some(Value::Float(std::f64::consts::TAU)),
                    $((Self::$module, $name) => NativeFunction::$variant,)+
                    _ => return None,
                };
                Some(Value::Builtin(Builtin::Native(function)))
            }
        }
    }
}

native_functions! {
    Sqrt => (Math, "sqrt"), Exp => (Math, "exp"), Log => (Math, "log"),
    Log2 => (Math, "log2"), Log10 => (Math, "log10"), Pow => (Math, "pow"),
    Sin => (Math, "sin"), Cos => (Math, "cos"), Tan => (Math, "tan"),
    Asin => (Math, "asin"), Acos => (Math, "acos"), Atan => (Math, "atan"),
    Atan2 => (Math, "atan2"), Sinh => (Math, "sinh"), Cosh => (Math, "cosh"), Tanh => (Math, "tanh"),
    Degrees => (Math, "degrees"), Radians => (Math, "radians"),
    Ceil => (Math, "ceil"), Floor => (Math, "floor"), Trunc => (Math, "trunc"),
    Fabs => (Math, "fabs"), Hypot => (Math, "hypot"),
    Factorial => (Math, "factorial"), Gcd => (Math, "gcd"), Lcm => (Math, "lcm"),
    Isqrt => (Math, "isqrt"), Isfinite => (Math, "isfinite"), Isclose => (Math, "isclose"),
    Fsum => (Math, "fsum"),
    Mean => (Statistics, "mean"), Fmean => (Statistics, "fmean"), Median => (Statistics, "median"),
    Variance => (Statistics, "variance"), Pvariance => (Statistics, "pvariance"),
    Stdev => (Statistics, "stdev"), Pstdev => (Statistics, "pstdev"),
    Seed => (Random, "seed"), Random => (Random, "random"), Randint => (Random, "randint"),
    Randrange => (Random, "randrange"), Uniform => (Random, "uniform"),
    Choice => (Random, "choice"), Shuffle => (Random, "shuffle"),
    JsonLoads => (Json, "loads"), JsonDumps => (Json, "dumps"),
    Time => (Time, "time"), Monotonic => (Time, "monotonic"), PerfCounter => (Time, "perf_counter"),
}

impl NativeModule {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "math" => Some(Self::Math), "statistics" => Some(Self::Statistics),
            "random" => Some(Self::Random), "time" => Some(Self::Time), "json" => Some(Self::Json),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self { Self::Math => "math", Self::Statistics => "statistics", Self::Random => "random", Self::Time => "time", Self::Json => "json" }
    }
}

}

pub use native::{NativeFunction, NativeModule};
pub use verifier::{verify, VerificationError, Verified};

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin { Range, Len, Append, Keys, Native(NativeFunction) }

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
    None, Bool(bool), Int(i64), Float(f64), Str(String), Function(usize), Builtin(Builtin), Range(RangeValue), List(usize), Dict(usize), Iterator(IteratorValue), Class(usize), Instance(usize), BoundMethod { receiver: usize, function: usize }, Module(usize), NativeModule(NativeModule),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::None => false, Self::Bool(v) => *v, Self::Int(v) => *v != 0,
            Self::Float(v) => *v != 0.0, Self::Str(v) => !v.is_empty(), Self::Function(_) | Self::Builtin(_) | Self::Iterator(_) | Self::List(_) | Self::Dict(_) | Self::Class(_) | Self::Instance(_) | Self::BoundMethod { .. } | Self::Module(_) | Self::NativeModule(_) => true, Self::Range(v) => v.contains_first(),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::None => "None", Self::Bool(_) => "bool", Self::Int(_) => "int",
            Self::Float(_) => "float", Self::Str(_) => "str", Self::Function(_) => "function",
            Self::Builtin(_) => "builtin", Self::Range(_) => "range", Self::List(_) => "list", Self::Dict(_) => "dict", Self::Iterator(_) => "iterator",
            Self::Class(_) => "class", Self::Instance(_) => "instance", Self::BoundMethod { .. } => "method", Self::Module(_) | Self::NativeModule(_) => "module",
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
            Self::Builtin(builtin) => write!(f, "<builtin {}>", match builtin { Builtin::Range => "range", Builtin::Len => "len", Builtin::Append => "append", Builtin::Keys => "keys", Builtin::Native(function) => function.name() }),
            Self::Range(r) => write!(f, "range({}, {}, {})", r.start, r.stop, r.step),
            Self::List(id) => write!(f, "<list #{id}>"),
            Self::Dict(id) => write!(f, "<dict #{id}>"),
            Self::Iterator(_) => write!(f, "<iterator>"),
            Self::Class(i) => write!(f, "<class #{i}>"), Self::Instance(i) => write!(f, "<instance #{i}>"),
            Self::BoundMethod { function, .. } => write!(f, "<bound method #{function}>"), Self::Module(i) => write!(f, "<module #{i}>"), Self::NativeModule(module) => write!(f, "<module {}>", module.name()),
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
use crate::astra_bytecode::{Class, Module, NativeModule, Function, Instruction, Location, Op, Program, Value};
use crate::astra_syntax::{Binary, Diagnostic, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::{BTreeMap, HashMap};

pub fn compile(statements: &[Stmt]) -> Result<Program, Diagnostic> {
    compile_with_modules(statements, &BTreeMap::new())
}

pub fn compile_with_modules(statements: &[Stmt], sources: &BTreeMap<String, Vec<Stmt>>) -> Result<Program, Diagnostic> {
    let mut compiler = Compiler { program: Program::default(), slots: HashMap::new(), locals: None, loops: Vec::new(), namespace: None, module_ids: HashMap::new() };
    for name in sources.keys() {
        if NativeModule::from_name(name).is_some() {
            return Err(Diagnostic::new(Span { line: 1, column: 1 }, format!("reserved standard module name '{name}'")));
        }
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
                if let Some(module) = NativeModule::from_name(module) {
                    self.emit_constant(Value::NativeModule(module), span);
                } else {
                    let id = *self.module_ids.get(module).ok_or_else(|| Diagnostic::new(span, format!("module '{module}' not found")))?;
                    self.emit(Op::ImportModule(id), span);
                }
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
mod astra_stdlib {
//! Independent implementations of Astra's Python-inspired native modules.
//! No host I/O, unsafe code, or third-party crates; VM owns the collection heap.
pub mod json {
//! Strict, bounded JSON codec. Original implementation; no external dependencies.
pub const MAX_BYTES: usize = 1_048_576;
pub const MAX_DEPTH: usize = 64;
pub const MAX_NODES: usize = 100_000;

#[derive(Debug, PartialEq)]
pub enum Json {
    Null, Bool(bool), Int(i64), Float(f64), String(String),
    Array(Vec<Json>), Object(Vec<(String, Json)>),
}

struct Parser<'a> { text: &'a str, at: usize, nodes: usize }
impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> { self.text.as_bytes().get(self.at).copied() }
    fn ws(&mut self) { while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) { self.at += 1; } }
    fn take(&mut self, ch: u8) -> bool { if self.peek() == Some(ch) { self.at += 1; true } else { false } }
    fn err(&self, what: &str) -> String { format!("JSON error at byte {}: {what}", self.at) }
    fn expect(&mut self, ch: u8) -> Result<(), String> {
        if self.take(ch) { Ok(()) } else { Err(self.err(&format!("expected '{}'", ch as char))) }
    }
    fn literal(&mut self, token: &str, value: Json) -> Result<Json, String> {
        if self.text[self.at..].starts_with(token) { self.at += token.len(); Ok(value) }
        else { Err(self.err("invalid literal")) }
    }
    fn hex4(&mut self) -> Result<u16, String> {
        let mut code = 0u16;
        for _ in 0..4 {
            let value = match self.peek() {
                Some(b @ b'0'..=b'9') => b-b'0',
                Some(b @ b'a'..=b'f') => b-b'a'+10,
                Some(b @ b'A'..=b'F') => b-b'A'+10,
                _ => return Err(self.err("invalid Unicode escape")),
            };
            self.at += 1; code = code * 16 + u16::from(value);
        }
        Ok(code)
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            match self.peek() {
                Some(b'"') => { self.at += 1; return Ok(out); }
                Some(b'\\') => {
                    self.at += 1;
                    let escape = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'), b'\\' => out.push('\\'), b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'), b'f' => out.push('\u{c}'), b'n' => out.push('\n'),
                        b'r' => out.push('\r'), b't' => out.push('\t'),
                        b'u' => {
                            let high = self.hex4()?;
                            let scalar = if (0xd800..=0xdbff).contains(&high) {
                                self.expect(b'\\')?; self.expect(b'u')?;
                                let low = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&low) { return Err(self.err("invalid surrogate pair")); }
                                0x10000 + ((u32::from(high) - 0xd800) << 10) + (u32::from(low) - 0xdc00)
                            } else { u32::from(high) };
                            out.push(char::from_u32(scalar).ok_or_else(|| self.err("invalid Unicode scalar"))?);
                        }
                        _ => return Err(self.err("invalid string escape")),
                    }
                }
                Some(0..=31) => return Err(self.err("unescaped control character")),
                Some(_) => {
                    let ch = self.text[self.at..].chars().next().ok_or_else(|| self.err("invalid UTF-8 boundary"))?;
                    self.at += ch.len_utf8(); out.push(ch);
                }
                None => return Err(self.err("unterminated string")),
            }
        }
    }
    fn digits(&mut self) -> Result<(), String> {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) { self.at += 1; }
        if self.at == start { Err(self.err("expected digit")) } else { Ok(()) }
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        self.take(b'-');
        if self.take(b'0') {
            if matches!(self.peek(), Some(b'0'..=b'9')) { return Err(self.err("leading zero")); }
        } else { self.digits()?; }
        let mut floating = false;
        if self.take(b'.') { floating = true; self.digits()?; }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1; floating = true;
            if matches!(self.peek(), Some(b'+' | b'-')) { self.at += 1; }
            self.digits()?;
        }
        let token = &self.text[start..self.at];
        if floating {
            let number: f64 = token.parse().map_err(|_| self.err("invalid float"))?;
            if !number.is_finite() { return Err(self.err("non-finite float")); }
            Ok(Json::Float(number))
        } else { token.parse::<i64>().map(Json::Int).map_err(|_| self.err("integer overflow (i64)")) }
    }
    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH { return Err(self.err("JSON nesting limit exceeded")); }
        self.nodes += 1;
        if self.nodes > MAX_NODES { return Err(self.err("JSON node limit exceeded")); }
        self.ws();
        match self.peek() {
            Some(b'n') => self.literal("null", Json::Null), Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)), Some(b'"') => self.string().map(Json::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[') => {
                self.at += 1; self.ws();
                let mut data = Vec::new();
                if self.take(b']') { return Ok(Json::Array(data)); }
                loop {
                    data.push(self.value(depth+1)?); self.ws();
                    if self.take(b']') { return Ok(Json::Array(data)); }
                    self.expect(b',')?;
                }
            }
            Some(b'{') => {
                self.at += 1; self.ws();
                let mut data = Vec::new();
                if self.take(b'}') { return Ok(Json::Object(data)); }
                loop {
                    self.ws(); let key = self.string()?; self.ws(); self.expect(b':')?;
                    let value = self.value(depth+1)?; data.push((key, value)); self.ws();
                    if self.take(b'}') { return Ok(Json::Object(data)); }
                    self.expect(b',')?;
                }
            }
            _ => Err(self.err("expected JSON value")),
        }
    }
}
pub fn loads(text: &str) -> Result<Json, String> {
    if text.len() > MAX_BYTES { return Err("JSON byte limit exceeded".into()); }
    let mut parser = Parser { text, at: 0, nodes: 0 };
    let value = parser.value(0)?;
    parser.ws();
    if parser.at == text.len() { Ok(value) } else { Err(parser.err("trailing data")) }
}
struct Encoder { out: String, nodes: usize }
impl Encoder {
    fn push(&mut self, s: &str) -> Result<(), String> {
        if self.out.len().saturating_add(s.len()) > MAX_BYTES { return Err("JSON byte limit exceeded".into()); }
        self.out.push_str(s); Ok(())
    }
    fn string(&mut self, s: &str) -> Result<(), String> {
        self.push("\"")?;
        for ch in s.chars() {
            match ch {
                '"' => self.push("\\\"")?, '\\' => self.push("\\\\")?, '\n' => self.push("\\n")?,
                '\r' => self.push("\\r")?, '\t' => self.push("\\t")?,
                '\u{8}' => self.push("\\b")?, '\u{c}' => self.push("\\f")?,
                ch if ch < '\u{20}' => self.push(&format!("\\u{:04x}", ch as u32))?,
                ch => self.push(ch.encode_utf8(&mut [0; 4]))?,
            }
        }
        self.push("\"")
    }
    fn value(&mut self, v: &Json, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH { return Err("JSON nesting limit exceeded".into()); }
        self.nodes += 1; if self.nodes > MAX_NODES { return Err("JSON node limit exceeded".into()); }
        match v {
            Json::Null => self.push("null"), Json::Bool(b) => self.push(if *b { "true" } else { "false" }),
            Json::Int(n) => self.push(&n.to_string()),
            Json::Float(f) => {
                if !f.is_finite() { return Err("JSON non-finite float".into()); }
                let mut s = f.to_string(); if !s.contains('.') && !s.contains('e') && !s.contains('E') { s.push_str(".0"); }
                self.push(&s)
            }
            Json::String(s) => self.string(s),
            Json::Array(values) => {
                self.push("[")?;
                for (i, value) in values.iter().enumerate() { if i > 0 { self.push(",")?; } self.value(value, depth+1)?; }
                self.push("]")
            }
            Json::Object(entries) => {
                self.push("{")?;
                for (i, (key, value)) in entries.iter().enumerate() {
                    if i > 0 { self.push(",")?; }
                    self.string(key)?; self.push(":")?; self.value(value, depth+1)?;
                }
                self.push("}")
            }
        }
    }
}
pub fn dumps(value: &Json) -> Result<String, String> {
    let mut writer = Encoder { out: String::new(), nodes: 0 };
    writer.value(value, 0)?; Ok(writer.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_json_grammar_and_unicode() {
        let value = loads(r#"{"emoji":"\uD83D\uDE03","x":[true,null,-2,1e2]}"#).unwrap();
        let text = dumps(&value).unwrap();
        assert_eq!(loads(&text).unwrap(), value);
        assert!(text.contains("😃"));
        for bad in ["01", "[1,]", "{\"x\":1,}", "NaN", "1e", "\"\\uD800\"", "9223372036854775808", "1e400", "null false"] {
            assert!(loads(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn json_limits() {
        assert!(loads(&"[".repeat(MAX_DEPTH+2)).unwrap_err().contains("nesting"));
        assert!(loads(&" ".repeat(MAX_BYTES+1)).unwrap_err().contains("byte limit"));
        assert!(dumps(&Json::String("a".repeat(MAX_BYTES))).unwrap_err().contains("byte limit"));
    }
}

}

use crate::astra_bytecode::{NativeFunction as F, Value};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const MAX_SEQUENCE_ITEMS: usize = 100_000;
const I64_UPPER: f64 = 9223372036854775808.0;
const I64_LOWER: f64 = -9223372036854775808.0;

pub struct State {
    random: u64,
    clock: Option<Instant>,
}
impl Default for State {
    fn default() -> Self { Self { random: 0, clock: None } }
}
impl State {
    pub fn seed(&mut self, value: i64) { self.random = value as u64; }
    // SplitMix64: deterministic, per VM, not cryptographic or Python-compatible.
    fn word(&mut self) -> u64 {
        self.random = self.random.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn unit(&mut self) -> f64 {
        ((self.word() >> 11) as f64) * (1.0 / 9007199254740992.0)
    }
    // Rejection avoids modulo bias; count may be 2^64 for the full i64 range.
    pub fn below(&mut self, count: u128) -> Result<u64, String> {
        if count == 0 || count > (1u128 << 64) { return Err("empty or invalid random range".into()); }
        let limit = (1u128 << 64) - ((1u128 << 64) % count);
        // Cap retries to bound native work (probability of 128 rejections <= 2^-128).
        for _ in 0..128 {
            let v = u128::from(self.word());
            if v < limit { return Ok((v % count) as u64); }
        }
        Err("random sampling retry limit".into())
    }
    pub fn index(&mut self, length: usize) -> Result<usize, String> {
        self.below(length as u128).map(|i| i as usize)
    }
}
pub fn number(value: &Value) -> Result<f64, String> {
    let v = match value { Value::Int(i) => *i as f64, Value::Float(f) => *f,
        _ => return Err("expected a real number (int or float)".into()) };
    if !v.is_finite() { return Err("expected a finite number".into()); }
    Ok(v)
}
fn int(value: &Value) -> Result<i64, String> {
    if let Value::Int(i) = value { Ok(*i) } else { Err("expected an integer".into()) }
}
fn finite(v: f64) -> Result<Value, String> {
    if v.is_finite() { Ok(Value::Float(v)) } else { Err("math domain error or non-finite result".into()) }
}
fn checked_integer(value: i128) -> Result<Value, String> {
    i64::try_from(value).map(Value::Int).map_err(|_| "integer overflow (i64)".into())
}
fn float_integer(v: f64) -> Result<Value, String> {
    if v.is_finite() && v >= I64_LOWER && v < I64_UPPER { Ok(Value::Int(v as i64)) }
    else { Err("integer overflow (i64)".into()) }
}
fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs(); b = b.abs();
    while b != 0 { let r = a % b; a = b; b = r; }
    a
}
fn random_range(state: &mut State, args: &[Value]) -> Result<Value, String> {
    let (start, stop, step) = match args {
        [stop] => (0, int(stop)?, 1),
        [start, stop] => (int(start)?, int(stop)?, 1),
        [start, stop, step] => (int(start)?, int(stop)?, int(step)?),
        _ => return Err("randrange expects 1, 2 or 3 integer arguments".into()),
    };
    let (start, stop, step) = (i128::from(start), i128::from(stop), i128::from(step));
    if step == 0 { return Err("randrange step must not be zero".into()); }
    let distance = if step > 0 { stop - start } else { start - stop };
    if distance <= 0 { return Err("empty random range".into()); }
    let count = (distance + step.abs() - 1) / step.abs();
    let index = i128::from(state.below(count as u128)?);
    checked_integer(start + index * step)
}

pub fn scalar(function: F, args: &[Value], state: &mut State) -> Result<Value, String> {
    use F::*;
    let arity = || format!("{}: invalid argument count", function.name());
    let one = || { if let [v] = args { number(v) } else { Err(arity()) } };
    let two = || { if let [a, b] = args { Ok((number(a)?, number(b)?)) } else { Err(arity()) } };
    match function {
        Seed => {
            if let [v] = args { state.seed(int(v)?); Ok(Value::None) } else { Err(arity()) }
        }
        Random => if args.is_empty() { Ok(Value::Float(state.unit())) } else { Err(arity()) },
        Randint => {
            if let [a, b] = args {
                let a = i128::from(int(a)?); let b = i128::from(int(b)?);
                if b < a { return Err("empty random range".into()); }
                checked_integer(a + i128::from(state.below((b - a + 1) as u128)?))
            } else { Err(arity()) }
        }
        Randrange => random_range(state, args),
        Uniform => { let (a, b) = two()?; let t = state.unit(); finite(a * (1.0 - t) + b * t) }
        Time => {
            if !args.is_empty() { return Err(arity()); }
            let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(d) => d.as_secs_f64(), Err(e) => -e.duration().as_secs_f64(),
            };
            finite(seconds)
        }
        Monotonic | PerfCounter => {
            if !args.is_empty() { return Err(arity()); }
            let origin = state.clock.get_or_insert_with(Instant::now);
            finite(origin.elapsed().as_secs_f64())
        }
        Factorial => {
            let [v] = args else { return Err(arity()); }; let n = int(v)?;
            if n < 0 { return Err("factorial domain error".into()); }
            if n > 20 { return Err("factorial integer overflow (i64)".into()); }
            Ok(Value::Int((1..=n).product()))
        }
        Gcd | Lcm => {
            let [x, y] = args else { return Err(arity()); };
            let a = i128::from(int(x)?); let b = i128::from(int(y)?);
            let d = gcd(a, b);
            if function == Gcd { checked_integer(d) }
            else if d == 0 { Ok(Value::Int(0)) } else { checked_integer((a / d * b).abs()) }
        }
        Isqrt => {
            let [v] = args else { return Err(arity()); }; let n = int(v)?;
            if n < 0 { return Err("isqrt domain error".into()); }
            let (mut low, mut high) = (0i64, 3037000500i64);
            while low < high {
                let middle = low + (high - low + 1) / 2;
                if i128::from(middle) * i128::from(middle) <= i128::from(n) { low = middle; }
                else { high = middle - 1; }
            }
            Ok(Value::Int(low))
        }
        Ceil | Floor | Trunc => {
            if let [Value::Int(v)] = args { return Ok(Value::Int(*v)); }
            let x = one()?;
            float_integer(match function { Ceil => x.ceil(), Floor => x.floor(), _ => x.trunc() })
        }
        Isfinite => { one()?; Ok(Value::Bool(true)) }
        Isclose => {
            if !(2..=4).contains(&args.len()) { return Err(arity()); }
            let a = number(&args[0])?; let b = number(&args[1])?;
            let rel = if args.len() > 2 { number(&args[2])? } else { 1e-9 };
            let abs = if args.len() > 3 { number(&args[3])? } else { 0.0 };
            if rel < 0.0 || abs < 0.0 { return Err("isclose tolerances must be nonnegative".into()); }
            let distance = (a-b).abs();
            let scale = a.abs().max(b.abs());
            // Divide rather than multiply to avoid treating infinity <= infinity as true.
            let relative = if scale == 0.0 { 0.0 } else if distance.is_finite() { distance / scale } else { (a / scale - b / scale).abs() };
            Ok(Value::Bool(distance <= abs || relative <= rel))
        }
        Pow | Atan2 | Hypot => {
            let (a, b) = two()?;
            finite(match function { Pow => a.powf(b), Atan2 => a.atan2(b), _ => a.hypot(b) })
        }
        Log => {
            let result = match args {
                [x] => number(x)?.ln(),
                [x, base] => { let b = number(base)?; if b <= 0.0 || b == 1.0 { return Err("log base domain error".into()); } number(x)?.ln() / b.ln() }
                _ => return Err(arity()),
            };
            finite(result)
        }
        Fsum | Mean | Fmean | Median | Variance | Pvariance | Stdev | Pstdev | Choice | Shuffle | JsonLoads | JsonDumps => Err("native sequence operation requires VM collection access".into()),
        f => {
            let x = one()?;
            finite(match f {
                Sqrt => x.sqrt(), Exp => x.exp(), Log2 => x.log2(), Log10 => x.log10(),
                Sin => x.sin(), Cos => x.cos(), Tan => x.tan(), Asin => x.asin(), Acos => x.acos(), Atan => x.atan(),
                Sinh => x.sinh(), Cosh => x.cosh(), Tanh => x.tanh(), Degrees => x.to_degrees(), Radians => x.to_radians(),
                Fabs => x.abs(),
                _ => return Err("unsupported native function".into()),
            })
        }
    }
}

// Neumaier compensated sum. Extreme intermediate overflow is a diagnosed
// limitation of finite f64 rather than silently returning NaN/Infinity.
fn compensated(values: impl Iterator<Item = f64>) -> f64 {
    let mut sum: f64 = 0.0;
    let mut correction = 0.0;
    for v in values {
        let next = sum + v;
        correction += if sum.abs() >= v.abs() { (sum - next) + v } else { (v - next) + sum };
        sum = next;
    }
    sum + correction
}
pub fn sequence(function: F, data: &mut [f64]) -> Result<Value, String> {
    use F::*;
    if data.len() > MAX_SEQUENCE_ITEMS { return Err("native sequence item limit exceeded".into()); }
    if data.iter().any(|x| !x.is_finite()) { return Err("expected finite values".into()); }
    if function == Fsum { return finite(compensated(data.iter().copied())); }
    if data.is_empty() { return Err("statistics requires nonempty data".into()); }
    let n = data.len() as f64;
    let mean = || compensated(data.iter().map(|x| x / n));
    match function {
        Mean | Fmean => finite(mean()),
        Median => {
            data.sort_unstable_by(f64::total_cmp);
            let middle = data.len() / 2;
            finite(if data.len() % 2 == 0 { data[middle - 1] / 2.0 + data[middle] / 2.0 } else { data[middle] })
        }
        Variance | Pvariance | Stdev | Pstdev => {
            let sample = matches!(function, Variance | Stdev);
            if sample && data.len() < 2 { return Err("sample statistics requires at least two items".into()); }
            let average = mean();
            let denominator = if sample { n-1.0 } else { n };
            let value = compensated(data.iter().map(|x| { let d = (x-average) / denominator.sqrt(); d*d }));
            finite(if matches!(function, Stdev | Pstdev) { value.sqrt() } else { value })
        }
        _ => Err("unsupported numeric sequence operation".into()),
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
pub(super) enum Key { None, Bool(bool), Int(i64), Str(String) }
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
    pub(super) fn list(&self, id: usize) -> Result<&Vec<Value>, String> {
        match self.objects.get(id) {
            Some(Some(Object::List(items))) => Ok(items),
            _ => Err("invalid list handle".into()),
        }
    }
    pub(super) fn list_mut(&mut self, id: usize) -> Result<&mut Vec<Value>, String> {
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
    pub(super) fn dict_entries(&self, id: usize) -> Result<&[(Key, Value)], String> {
        Ok(&self.dict(id)?.entries)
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

mod native {
//! Bridge native standard-library calls to VM-owned collections and work limits.
use crate::astra_bytecode::{NativeFunction as F, RangeIterator, Value};
use crate::astra_stdlib::{self as library, State, MAX_SEQUENCE_ITEMS};
use super::heap::{Heap, Key};
use crate::astra_stdlib::json::{self, Json};
use std::collections::HashSet;

fn charge(remaining: &mut Option<u64>, work: usize) -> Result<(), String> {
    if let Some(left) = remaining {
        let work = u64::try_from(work).map_err(|_| "native work count overflow")?;
        if *left < work { return Err("VM step limit exceeded during native operation".into()); }
        *left -= work;
    }
    Ok(())
}
fn length(heap: &Heap, v: &Value) -> Result<usize, String> {
    let n = match v {
        Value::List(id) => heap.list(*id)?.len(),
        Value::Range(_) => {
            let Value::Int(n) = heap.len(std::slice::from_ref(v))? else { return Err("invalid iterable length".into()); };
            usize::try_from(n).map_err(|_| "native sequence item limit exceeded")?
        }
        _ => return Err("native operation expects a list or range".into()),
    };
    if n > MAX_SEQUENCE_ITEMS { return Err("native sequence item limit exceeded".into()); }
    Ok(n)
}
pub fn call(function: F, args: &[Value], heap: &mut Heap, state: &mut State, remaining: &mut Option<u64>) -> Result<Value, String> {
    use F::*;
    match function {
        Fsum | Mean | Fmean | Median | Variance | Pvariance | Stdev | Pstdev => {
            let [value] = args else { return Err(format!("{} expects one argument", function.name())); };
            let n = length(heap, value)?;
            // Account for conversion/scanning passes and sorting. This is an
            // estimated native-work budget, not a bytecode instruction count.
            let passes = if function == Median { 2 + (usize::BITS - n.leading_zeros()) as usize } else { 4 };
            charge(remaining, n.saturating_mul(passes))?;
            let mut numbers = Vec::with_capacity(n);
            match value {
                Value::List(id) => {
                    for item in heap.list(*id)? { numbers.push(library::number(item)?); }
                }
                Value::Range(range) => {
                    let mut iterator = RangeIterator::new(*range);
                    while let Some(value) = iterator.next_item() { numbers.push(value as f64); }
                }
                _ => return Err("native operation expects a list or range".into()),
            }
            library::sequence(function, &mut numbers)
        }
        Choice => {
            let [value] = args else { return Err("random.choice expects one argument".into()); };
            let n = length(heap, value)?;
            if n == 0 { return Err("cannot choose from empty sequence".into()); }
            let index = state.index(n)?;
            match value {
                Value::List(id) => Ok(heap.list(*id)?[index].clone()),
                Value::Range(range) => {
                    let item = i128::from(range.start) + i128::from(range.step) * index as i128;
                    i64::try_from(item).map(Value::Int).map_err(|_| "random.choice range overflow".into())
                }
                _ => Err("random.choice expects list or range".into()),
            }
        }
        Shuffle => {
            let [Value::List(id)] = args else { return Err("random.shuffle expects one list".into()); };
            let n = length(heap, &Value::List(*id))?;
            charge(remaining, n)?;
            let items = heap.list_mut(*id)?;
            for i in (1..n).rev() { items.swap(i, state.index(i + 1)?); }
            Ok(Value::None)
        }
        JsonLoads => {
            let [Value::Str(text)] = args else { return Err("json.loads expects one string".into()); };
            if text.len() > json::MAX_BYTES { return Err("JSON byte limit exceeded".into()); }
            charge(remaining, text.len())?;
            from_json(heap, json::loads(text)?)
        }
        JsonDumps => {
            let [value] = args else { return Err("json.dumps expects one value".into()); };
            let mut exporter = Export { active: HashSet::new(), nodes: 0, bytes: 0, remaining };
            let tree = exporter.value(heap, value, 0)?;
            let text = json::dumps(&tree)?;
            charge(exporter.remaining, text.len())?;
            Ok(Value::Str(text))
        }
        _ => library::scalar(function, args, state),
    }
}

fn from_json(heap: &mut Heap, value: Json) -> Result<Value, String> {
    Ok(match value {
        Json::Null => Value::None, Json::Bool(v) => Value::Bool(v), Json::Int(v) => Value::Int(v),
        Json::Float(v) => Value::Float(v), Json::String(v) => Value::Str(v),
        Json::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items { out.push(from_json(heap, item)?); }
            heap.new_list(out)
        }
        Json::Object(entries) => {
            let mut out = Vec::with_capacity(entries.len()*2);
            for (key, value) in entries { out.push(Value::Str(key)); out.push(from_json(heap, value)?); }
            heap.new_dict(out)?
        }
    })
}
struct Export<'a> {
    active: HashSet<usize>,
    nodes: usize,
    bytes: usize,
    remaining: &'a mut Option<u64>,
}
impl Export<'_> {
    fn string(&mut self, s: &str) -> Result<String, String> {
        self.bytes = self.bytes.saturating_add(s.len());
        if self.bytes > json::MAX_BYTES { return Err("JSON byte limit exceeded".into()); }
        charge(self.remaining, s.len())?;
        Ok(s.to_owned())
    }
    fn value(&mut self, heap: &Heap, value: &Value, depth: usize) -> Result<Json, String> {
        if depth > json::MAX_DEPTH { return Err("JSON nesting limit exceeded".into()); }
        self.nodes += 1;
        if self.nodes > json::MAX_NODES { return Err("JSON node limit exceeded".into()); }
        charge(self.remaining, 1)?;
        Ok(match value {
            Value::None => Json::Null, Value::Bool(v) => Json::Bool(*v), Value::Int(v) => Json::Int(*v),
            Value::Float(v) => Json::Float(*v), Value::Str(s) => Json::String(self.string(s)?),
            Value::List(id) => {
                if !self.active.insert(*id) { return Err("JSON circular reference".into()); }
                let items = heap.list(*id)?;
                if items.len() > json::MAX_NODES - self.nodes { return Err("JSON node limit exceeded".into()); }
                let mut children = Vec::with_capacity(items.len());
                for child in items { children.push(self.value(heap, child, depth+1)?); }
                self.active.remove(id);
                Json::Array(children)
            }
            Value::Dict(id) => {
                if !self.active.insert(*id) { return Err("JSON circular reference".into()); }
                let items = heap.dict_entries(*id)?;
                if items.len() > json::MAX_NODES - self.nodes { return Err("JSON node limit exceeded".into()); }
                let mut entries = Vec::with_capacity(items.len());
                for (key, child) in items {
                    let Key::Str(name) = key else { return Err("JSON object keys must be strings".into()); };
                    entries.push((self.string(name)?, self.value(heap, child, depth+1)?));
                }
                self.active.remove(id);
                Json::Object(entries)
            }
            other => return Err(format!("{} is not JSON serializable", other.type_name())),
        })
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
    native_state: crate::astra_stdlib::State,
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
            local_pool: Vec::new(), native_state: crate::astra_stdlib::State::default(), call_limit: DEFAULT_CALL_LIMIT, remaining: None, heap: Heap::default(), module_states: vec![0; program.modules.len()],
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
                                Builtin::Native(function) => native::call(function, args, &mut self.heap, &mut self.native_state, &mut self.remaining),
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
                        Value::NativeModule(module) => module.attribute(name).ok_or_else(|| fail(&format!("unknown attribute '{}.{}'", module.name(), name)))?,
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
use std::{env, fs, io, process::ExitCode};
use crate::astra_compiler::compile_with_modules;
use crate::astra_syntax::{parse, Stmt, StmtKind};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};
use crate::astra_vm::Vm;

const HELP: &str = "Astra 0.6.0 — bytecode language prototype\n\nUsage:\n  astra run FILE.astra [--max-steps N] [--stats]\n  astra check FILE.astra\n  astra disassemble FILE.astra\n  astra --version\n  astra --help";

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
        [flag] if flag == "--version" || flag == "-V" => { println!("astra {}", "0.6.0"); return Ok(()); }
        _ => {}
    }
    if args.len() < 2 || !matches!(args[0].as_str(), "run" | "check" | "disassemble") {
        return Err(format!("invalid arguments\n{HELP}"));
    }
    let command = &args[0];
    let path = &args[1];
    let mut budget = None;
    let mut stats = false;
    let mut i = 2;
    while i < args.len() {
        if command != "run" { return Err(format!("invalid arguments\n{HELP}")); }
        match args[i].as_str() {
            "--max-steps" if budget.is_none() => {
                i += 1;
                budget = Some(args.get(i).ok_or_else(|| "missing step limit".to_string())?
                    .parse::<u64>().map_err(|_| "invalid step limit".to_string())?);
            }
            "--stats" if !stats => stats = true,
            _ => return Err(format!("invalid arguments\n{HELP}")),
        }
        i += 1;
    }
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let ast = parse(&source).map_err(|e| format!("{path}:{e}"))?;
    let modules = load_modules(Path::new(path), &ast)?;
    let program = compile_with_modules(&ast, &modules).map_err(|e| format!("{path}:{e}"))?;
    if command != "run" {
        crate::astra_bytecode::verify(&program).map_err(|e| format!("{path}:{e}"))?;
    }
    match command.as_str() {
        "check" => println!("{path}: syntax and bytecode OK"),
        "disassemble" => print!("{}", program.disassemble()),
        "run" => {
            let mut vm = Vm::new(&program);
            if let Some(limit) = budget { vm = vm.with_step_limit(limit); }
            let result = vm.run_with_stats(&mut io::stdout().lock()).map_err(|e| format!("{path}:{e}"))?;
            if stats {
                eprintln!("instructions={} allocations={} collections={} reclaimed={} live={} peak_live={} arena_slots={}",
                    result.instructions, result.heap.allocations, result.heap.collections,
                    result.heap.reclaimed, result.heap.live_objects, result.heap.peak_live_objects, result.heap.arena_slots);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn collect_imports(body: &[Stmt], names: &mut BTreeSet<String>) {
    for stmt in body {
        match &stmt.kind {
            StmtKind::Import { module, .. } => { names.insert(module.clone()); }
            StmtKind::If { then_body, else_body, .. } => { collect_imports(then_body, names); collect_imports(else_body, names); }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::Def { body, .. } | StmtKind::Class { body, .. } => collect_imports(body, names),
            _ => {}
        }
    }
}
fn load_modules(entry: &Path, ast: &[Stmt]) -> Result<BTreeMap<String, Vec<Stmt>>, String> {
    let base = entry.parent().unwrap_or_else(|| Path::new("."));
    let mut pending = BTreeSet::new();
    let mut loaded = BTreeMap::new();
    collect_imports(ast, &mut pending);
    while let Some(name) = pending.iter().next().cloned() {
        pending.remove(&name);
        if loaded.contains_key(&name) || crate::astra_bytecode::NativeModule::from_name(&name).is_some() { continue; }
        if loaded.len() >= 128 { return Err("module count limit exceeded".into()); }
        let path = base.join(format!("{name}.astra"));
        let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let body = parse(&source).map_err(|e| format!("{}:{e}", path.display()))?;
        collect_imports(&body, &mut pending);
        loaded.insert(name, body);
    }
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_imports_never_require_sibling_files() {
        let ast = parse("import math\nimport statistics\nimport random\nimport time\nimport json").unwrap();
        let modules = load_modules(Path::new("missing_native_module_test_dir/entry.astra"), &ast).unwrap();
        assert!(modules.is_empty());
        assert!(compile_with_modules(&ast, &modules).is_ok());
    }
}
#[cfg(test)]
mod integration_tests {
use crate::astra_compiler::compile;
use crate::astra_syntax::parse;
use crate::astra_vm::Vm;

fn run(source: &str) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let program = compile(&ast).map_err(|e| e.to_string())?;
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
    let program = compile(&ast).unwrap();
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

#[test]
fn functions_parameters_and_recursive_calls() {
    let source = "def fib(n):\n    if n <= 1:\n        return n\n    return fib(n - 1) + fib(n - 2)\ni = 0\nwhile i < 10:\n    print(fib(i))\n    i = i + 1";
    assert_eq!(run(source).unwrap(), "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
}
#[test]
fn nested_call_operands_and_evaluation_order() {
    let source = "def mark(x):\n    print(x)\n    return x\ndef add(a, b):\n    return a + b\nprint(1 + add(mark(2), add(mark(3), mark(4))))";
    assert_eq!(run(source).unwrap(), "2\n3\n4\n10\n");
}
#[test]
fn globals_locals_and_implicit_return() {
    let source = "x = 10\ndef f(x):\n    x = x + 2\n    return x\ndef g():\n    y = x + 3\n    return y\ndef noop():\n    pass\ndef empty():\n    return\nprint(f(5), x, g(), noop(), empty())";
    assert_eq!(run(source).unwrap(), "7 10 13 None None\n");
    assert!(run("x = 9\ndef f():\n    print(x)\n    x = 1\nf()").unwrap_err().contains("unbound local"));
}
#[test]
fn function_value_alias_and_mutual_recursion() {
    let source = "def even(n):\n    if n == 0:\n        return True\n    return odd(n - 1)\ndef odd(n):\n    if n == 0:\n        return False\n    return even(n - 1)\ncheck = even\nprint(check(4), check(5), check == even, -odd(0) if False else None)";
    // Conditional expressions are not implemented; reject them instead of silently misparsing.
    assert!(parse(source).is_err());
    let valid = source.replace(", -odd(0) if False else None", "");
    assert_eq!(run(&valid).unwrap(), "True False True\n");
}
#[test]
fn calls_and_short_circuit() {
    let source = "def one():\n    return 1\ndef get():\n    return one\nprint(-one(), get()(), False and missing(), True or missing())";
    assert_eq!(run(source).unwrap(), "-1 1 False True\n");
}
#[test]
fn arity_callability_and_semantic_errors() {
    assert!(run("def f(a):\n    return a\nf()").unwrap_err().contains("expects 1 arguments"));
    assert!(run("x = 3\nx()").unwrap_err().contains("not callable"));
    assert!(run("missing()\ndef missing():\n    pass").unwrap_err().contains("undefined name"));
    assert!(run("return 1").unwrap_err().contains("return outside function"));
    assert!(run("def f(a, a):\n    pass").unwrap_err().contains("duplicate parameter"));
    assert!(run("def f():\n    def g():\n        pass").unwrap_err().contains("module level"));
    assert!(run("if False:\n    def f():\n        pass").unwrap_err().contains("module level"));
}
#[test]
fn recursion_limit_and_early_return() {
    let source = "def f(n):\n    while n > 0:\n        if n == 2:\n            return n\n        n = n - 1\n    return 0\nprint(f(5), 100 + f(0))";
    assert_eq!(run(source).unwrap(), "2 100\n");
    assert!(run("def loop():\n    return loop()\nloop()").unwrap_err().contains("call depth limit"));
}
#[test]
fn function_disassembly_labels() {
    let program = compile(&parse("def f(a):\n    return a + 1\nprint(f(2))").unwrap()).unwrap();
    let listing = program.disassemble();
    assert!(listing.contains("function #0 f / 1 args"));
    assert!(listing.contains("LoadLocal(0)"));
    assert!(listing.contains("Call(1)"));
    assert!(listing.contains("Return"));
}

#[test]
fn functions_example_matches_expected_output() {
    assert_eq!(run(r#"# Functions, recursion, lexical locals, implicit return.
def factorial(n):
    if n <= 1:
        return 1
    return n * factorial(n - 1)

def square(x):
    return x * x

a = 5
operation = square
print(factorial(a), operation(a))
"#).unwrap(), "120 25\n");
}

#[test]
fn range_variants_and_empty_ranges() {
    let source = "for i in range(4):\n    print(i)\nfor i in range(5, 0, -2):\n    print(i)\nfor i in range(2, 5):\n    print(i)\nfor i in range(0, 3, -1):\n    print('bad')\nprint(i)";
    assert_eq!(run(source).unwrap(), "0\n1\n2\n3\n5\n3\n1\n2\n3\n4\n4\n");
}
#[test]
fn range_boundary_without_overflow() {
    let source = "for i in range(9223372036854775806, 9223372036854775807, 3):\n    print(i)\nfor i in range(-9223372036854775807, -9223372036854775808, -3):\n    print(i)";
    assert_eq!(run(source).unwrap(), "9223372036854775806\n-9223372036854775807\n");
}
#[test]
fn break_continue_nested_loops() {
    let source = "for i in range(3):\n    if i == 1:\n        continue\n    for j in range(5):\n        if j == 2:\n            break\n        print(i, j)\nprint('end')";
    assert_eq!(run(source).unwrap(), "0 0\n0 1\n2 0\n2 1\nend\n");
    let while_source = "i = 0\nwhile True:\n    i = i + 1\n    if i == 1:\n        continue\n    if i == 3:\n        break\n    print(i)\nprint(i)";
    assert_eq!(run(while_source).unwrap(), "2\n3\n");
}
#[test]
fn iterator_cleanup_when_returning_from_nested_loops() {
    let source = "def f():\n    for i in range(3):\n        while True:\n            for j in range(3):\n                if j == 1:\n                    return i + j + 10\nprint(100 + f(), f())";
    assert_eq!(run(source).unwrap(), "111 11\n");
    let no_item = "def f():\n    for i in range(0):\n        pass\n    return i\nf()";
    assert!(run(no_item).unwrap_err().contains("unbound local"));
}
#[test]
fn for_iterable_evaluated_once_and_builtin_aliasing() {
    let source = "def values():\n    print('once')\n    return range(2)\nfor x in values():\n    print(x)\nconstructor = range\nrange = 3\nfor x in constructor(2):\n    print(x)\nprint(not constructor(0))";
    assert_eq!(run(source).unwrap(), "once\n0\n1\n0\n1\nTrue\n");
}
#[test]
fn iteration_and_range_errors() {
    assert!(run("break").unwrap_err().contains("break outside loop"));
    assert!(run("continue").unwrap_err().contains("continue outside loop"));
    assert!(run("for x in 5:\n    pass").unwrap_err().contains("not iterable"));
    assert!(run("range(0, 3, 0)").unwrap_err().contains("step must not be zero"));
    assert!(run("range(True)").unwrap_err().contains("must be integers"));
    assert!(run("range()").unwrap_err().contains("expects 1, 2 or 3"));
    assert!(parse("for x range(3):\n    pass").is_err());
}

#[test]
fn iteration_example_matches_expected_output() {
    assert_eq!(run(r#"# range is lazy; break/continue clean up iterator state.
total = 0
for i in range(1, 11):
    if i % 2 == 0:
        continue
    total = total + i
    if total >= 16:
        break
print(total)

def find_multiple(limit, divisor):
    for number in range(1, limit):
        if number % divisor == 0:
            return number
    return None

print(find_multiple(10, 3))
"#).unwrap(), "16\n3\n");
}

#[test]
fn list_dictionary_indexing_and_aliases() {
    let source = "a = [1, 2, 3,]\nb = a\nb[-1] = 9\nappend(a, 4)\nd = {'name': 'Astra', 'scores': a,}\nd['name'] = 'VM'\nd['scores'][0] = 8\nprint(a, b, d['name'], len(d), len(a))";
    assert_eq!(run(source).unwrap(), "[8, 2, 9, 4] [8, 2, 9, 4] VM 2 4\n");
}
#[test]
fn dictionary_order_duplicates_and_structural_equality() {
    let source = "d = {'b': 1, 'a': 2, 'b': 3}\nprint(d, keys(d))\nprint(d == {'a': 2, 'b': 3}, [1, [2]] == [1.0, [2]], [] != [1])\nprint(not {}, not [], bool_like = 1)";
    assert!(parse(source).is_err());
    let valid = source.replace(", bool_like = 1", "");
    assert_eq!(run(&valid).unwrap(), "{\"b\": 3, \"a\": 2} [\"b\", \"a\"]\nTrue True True\nTrue True\n");
}
#[test]
fn collections_iterate_and_unicode_strings() {
    let source = "for x in [3, 4]:\n    print(x)\nfor k in {'a': 2, 'b': 3}:\n    print(k)\nfor ch in 'á猫':\n    print(ch)\nprint('á猫'[-1], len('á猫'), len(range(10, -1, -3)))";
    assert_eq!(run(source).unwrap(), "3\n4\na\nb\ná\n猫\n猫 2 4\n");
}
#[test]
fn collection_return_and_rhs_before_target() {
    let source = "def value():\n    print('right')\n    return 7\ndef idx():\n    print('left')\n    return 0\ndef create():\n    return [1]\na = create()\na[idx()] = value()\nprint(a)";
    assert_eq!(run(source).unwrap(), "right\nleft\n[7]\n");
}
#[test]
fn collection_errors_are_diagnostics() {
    assert!(run("print([1][1])").unwrap_err().contains("out of bounds"));
    assert!(run("print('a'[0.5])").unwrap_err().contains("index must be an integer"));
    assert!(run("print({}['missing'])").unwrap_err().contains("key not found"));
    assert!(run("d = {[]: 1}").unwrap_err().contains("dictionary key"));
    assert!(run("s = 'a'\ns[0] = 'b'").unwrap_err().contains("indexed assignment"));
    assert!(run("append(1, 2)").unwrap_err().contains("expects a list"));
    assert!(run("len(1)").unwrap_err().contains("len expects"));
    assert!(run("d = {'a': 1}\nfor key in d:\n    d['b'] = 2").unwrap_err().contains("changed size"));
    assert!(parse("1 = 2").unwrap_err().message.contains("assignment target"));
}
#[test]
fn cycles_format_and_compare_without_recursion_overflow() {
    let source = "a = []\nappend(a, a)\nb = []\nappend(b, b)\nprint(a, a == b)\nd = {}\nd['self'] = d\ne = {}\ne['self'] = e\nprint(d, d == e)\nappend(b, 1)\nprint(a == b)";
    assert_eq!(run(source).unwrap(), "[[...]] True\n{\"self\": {...}} True\nFalse\n");
}
#[test]
fn dictionary_pass_by_reference_and_loop_return() {
    let source = "def f(d):\n    for k in d:\n        d[k] = d[k] + 1\n        return d\nd = {'a': 1}\nresult = f(d)\nresult['b'] = 2\nprint(d, result)";
    assert_eq!(run(source).unwrap(), "{\"a\": 2, \"b\": 2} {\"a\": 2, \"b\": 2}\n");
}

#[test]
fn collections_example_matches_expected_output() {
    assert_eq!(run(r#"# Mutable lists and dictionaries share identity when assigned or passed.
scores = [12, 15, 18]
append(scores, 20)
student = {"name": "Astra", "scores": scores}
total = 0
for score in student["scores"]:
    total = total + score
student["average"] = total / len(scores)
print(student["name"], student["average"])
print(keys(student))
"#).unwrap(), "Astra 16.25\n[\"name\", \"scores\", \"average\"]\n");
}

#[test]
fn gc_reclaims_many_cyclic_temporaries() {
    let source = "i = 0\nwhile i < 500:\n    a = []\n    append(a, a)\n    i = i + 1\nprint(i, a)";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(4).with_step_limit(100_000).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "500 [[...]]\n");
    assert_eq!(stats.heap.allocations, 500);
    assert!(stats.heap.collections > 0);
    assert!(stats.heap.reclaimed > 490);
    assert!(stats.heap.arena_slots <= 10, "{stats:?}");
    assert!(stats.instructions > 500);
}
#[test]
fn gc_preserves_stack_iterator_globals_and_locals() {
    let source = "global_list = [10]\ndef collect(n):\n    local_list = [20]\n    for item in [1, 2, 3]:\n        tmp = []\n        tmp2 = {'x': tmp}\n        append(local_list, item)\n    return [global_list, local_list]\nprint(collect(0))";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(1).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "[[10], [20, 1, 2, 3]]\n");
    assert!(stats.heap.collections > 0);
}

#[test]
fn benchmark_fixtures_match_python_reference() {
    for (source, expected) in [
        (r#"total = 0
for i in range(100000):
    total = total + (i % 97) * 3
print(total)
"#, "14399055\n"),
        (r#"def calculate(x):
    return x * 3 + 7
total = 0
for i in range(100000):
    total = total + calculate(i)
print(total)
"#, "15000550000\n"),
        (r#"data = [1, 2, 3, 4, 5]
total = 0
for i in range(100000):
    idx = i % 5
    data[idx] = data[idx] + 1
    total = total + data[idx]
print(total, data[0], data[4])
"#, "1000350000 20001 20005\n"),
        (r#"print(42)
"#, "42\n"),
    ] {
        let program = compile(&parse(source).unwrap()).unwrap();
        let mut output = Vec::new();
        let stats = Vm::new(&program).with_step_limit(10_000_000).run_with_stats(&mut output).unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
        assert!(stats.instructions > 0);
    }
}

fn run_modules(source: &str, modules: &[(&str, &str)]) -> Result<String, String> {
    let ast = parse(source).map_err(|e| e.to_string())?;
    let mut dependencies = std::collections::BTreeMap::new();
    for (name, source) in modules {
        dependencies.insert(name.to_string(), parse(source).map_err(|e| e.to_string())?);
    }
    let program = crate::astra_compiler::compile_with_modules(&ast, &dependencies).map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    Vm::new(&program).with_gc_threshold(1).with_step_limit(100_000).run(&mut output).map_err(|e| e.to_string())?;
    String::from_utf8(output).map_err(|e| e.to_string())
}

#[test]
fn modules_initialize_once_and_use_separate_namespaces() {
    let module = "print('init')\nx = 7\ndef f(n):\n    if n == 0:\n        return x\n    return f(n - 1) + 1";
    assert_eq!(run_modules("x = 99\nimport util\nimport util as alias\nprint(util.x, alias.f(3), x)", &[("util", module)]).unwrap(), "init\n7 10 99\n");
}
#[test]
fn nested_module_import_and_local_alias() {
    let dependencies = [("outer", "import inner as other\ndef f():\n    import inner as local\n    return local.x + other.x"), ("inner", "print('once')\nx = len([1, 2, 3])")];
    assert_eq!(run_modules("import outer\nprint(outer.f(), outer.other.x)", &dependencies).unwrap(), "once\n6 3\n");
}
#[test]
fn modules_reject_missing_circular_and_readonly_exports() {
    assert!(run_modules("import absent", &[]).unwrap_err().contains("not found"));
    assert!(run_modules("import a", &[("a", "import b"), ("b", "import a")]).unwrap_err().contains("circular import"));
    assert!(run_modules("import a\nprint(a.missing)", &[("a", "x = 1")]).unwrap_err().contains("unknown module attribute"));
    assert!(run_modules("import a\na.x = 2", &[("a", "x = 1")]).unwrap_err().contains("requires instance"));
    assert!(run_modules("import a\nprint(a.x)", &[("a", "if False:\n    x = 1")]).unwrap_err().contains("uninitialized module attribute"));
}
#[test]
fn classes_constructor_methods_and_instance_fields() {
    let source = "class Counter:\n    def __init__(self, start):\n        self.value = start\n    def add(self, n):\n        self.value = self.value + n\n        return self.value\na = Counter(10)\nb = Counter(20)\nf = a.add\nprint(f(2), Counter.add(b, 3), a.value, b.value)\nalias = a\nalias.value = 5\nprint(a.value, a == alias, a == b)";
    assert_eq!(run_modules(source, &[]).unwrap(), "12 23 12 23\n5 True False\n");
}
#[test]
fn classes_in_modules_and_methods_see_module_globals() {
    let module = "scale = 5\nclass Box:\n    def __init__(self, n):\n        self.n = n\n    def value(self):\n        return self.n * scale";
    assert_eq!(run_modules("scale = 200\nimport model\nb = model.Box(3)\nprint(b.value())", &[("model", module)]).unwrap(), "15\n");
}
#[test]
fn class_bound_method_and_constructor_are_gc_roots() {
    let source = "class Box:\n    def __init__(self):\n        self.data = [5]\n        self = None\n        tmp = [9]\n    def value(self):\n        return self.data[0]\n    def cycle(self):\n        self.link = self\nb = Box()\nb.cycle()\nf = b.value\nb = None\ntmp = [0]\nprint(f())";
    assert_eq!(run_modules(source, &[]).unwrap(), "5\n");
}
#[test]
fn instance_cycles_are_reclaimed() {
    let program = compile(&parse("class Node:\n    pass\ni = 0\nwhile i < 100:\n    n = Node()\n    n.link = n\n    i = i + 1\nprint(i)").unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(1).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "100\n");
    assert!(stats.heap.reclaimed >= 98, "{stats:?}");
}
#[test]
fn class_diagnostics_and_field_shadowing() {
    assert_eq!(run("class A:\n    def f(self):\n        return 1\na = A()\na.f = 7\nprint(a.f)").unwrap(), "7\n");
    assert!(run("class A:\n    pass\nA(1)").unwrap_err().contains("expects 0"));
    assert!(run("class A:\n    def f():\n        pass").unwrap_err().contains("receiver"));
    assert!(run("class A:\n    def f(self):\n        pass\n    def f(self):\n        pass").unwrap_err().contains("duplicate method"));
    assert!(run("class A:\n    x = 2").unwrap_err().contains("methods and pass"));
    assert!(run("class A:\n    def __init__(self):\n        return 1\nA()").unwrap_err().contains("__init__ must return None"));
    assert!(run("class A:\n    pass\nprint(A().x)").unwrap_err().contains("unknown attribute"));
    assert!(run("class A:\n    def f(self, n):\n        pass\nA().f()").unwrap_err().contains("expects 1"));
}

#[test]
fn recycled_locals_never_leak_values_between_calls() {
    let source = "def f(flag):\n    if flag:\n        x = [1]\n    return x\nf(True)\nf(False)";
    assert!(run(source).unwrap_err().contains("unbound local 'x'"));
    let source = "def a(x, y, z):\n    return [x, y, z]\ndef b(x):\n    return x\nprint(a(1, 2, 3), b(4), a(5, 6, 7), b(8))";
    assert_eq!(run_modules(source, &[]).unwrap(), "[1, 2, 3] 4 [5, 6, 7] 8\n");
}
#[test]
fn pooled_frames_do_not_keep_collected_objects_alive() {
    let source = "def make(n):\n    x = []\n    append(x, x)\n    return n\ni = 0\nwhile i < 200:\n    i = make(i + 1)\nprint(i)";
    let program = compile(&parse(source).unwrap()).unwrap();
    let mut output = Vec::new();
    let stats = Vm::new(&program).with_gc_threshold(1).run_with_stats(&mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "200\n");
    assert!(stats.heap.reclaimed >= 198, "{stats:?}");
}
#[test]
fn fast_integer_ops_preserve_overflow_and_dynamic_fallback() {
    assert_eq!(run("print(3 + 4, 3 - 4, -3 * 4, 3 + 0.5, 'a' + 'b')").unwrap(), "7 -1 -12 3.5 ab\n");
    assert!(run("9223372036854775807 + 1").unwrap_err().contains("overflow"));
    assert!(run("-9223372036854775808 - 1").unwrap_err().contains("overflow"));
    assert!(run("9223372036854775807 * 2").unwrap_err().contains("overflow"));
}
#[test]
fn object_and_dictionary_benchmarks_match_python() {
    for (source, expected) in [
        (r#"class Counter:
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
"#, "2499950000 100000\n"),
        (r#"data = {"value": 0, "count": 0}
for i in range(50000):
    data["value"] = data["value"] + i % 97
    data["count"] = data["count"] + 1
print(data["value"], data["count"])
"#, "2398830 50000\n"),
    ] {
        let program = compile(&parse(source).unwrap()).unwrap();
        let mut output = Vec::new();
        Vm::new(&program).with_step_limit(10_000_000).run(&mut output).unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
    }
}

#[test]
fn math_module_constants_functions_and_aliases() {
    let source = "import math as m\nimport math\nf = m.sqrt\nprint(f(81), m.factorial(5), m.gcd(84, 18), m.lcm(12, 18), m.isqrt(9223372036854775807))\nprint(m.isclose(m.sin(m.pi / 2), 1), m.isclose(m.log(1024, 2), 10), m.isclose(m.tau, 2 * m.pi), m.ceil(-2.7), m.floor(-2.7), m.trunc(-2.7), m.hypot(3, 4), math == m)";
    assert_eq!(run(source).unwrap(), "9.0 120 6 36 3037000499\nTrue True True -2 -3 -2 5.0 True\n");
}
#[test]
fn mathematical_domain_arity_and_type_errors() {
    for expr in ["m.sqrt(-1)", "m.log(0)", "m.log(4, 1)", "m.exp(1000)", "m.factorial(21)", "m.factorial(-1)", "m.isqrt(-1)", "m.gcd(-9223372036854775808, 0)", "m.ceil(9223372036854775808.0)", "m.sqrt(True)", "m.sqrt()", "m.isclose(1, 2, -1)"] {
        assert!(run(&format!("import math as m\n{expr}")).is_err(), "{expr}");
    }
    assert_eq!(run("import math\nprint(math.ceil(9223372036854775807), math.isclose(1.0, 1.0))").unwrap(), "9223372036854775807 True\n");
}
#[test]
fn math_more_functions_and_precision_cases() {
    assert_eq!(run("import math as m\nprint(m.isclose(m.cos(0), 1), m.isclose(m.tan(0), 0), m.isclose(m.asin(1), m.pi/2), m.isclose(m.acos(0), m.pi/2), m.isclose(m.atan(1), m.pi/4), m.isclose(m.atan2(1, 1), m.pi/4), m.isclose(m.degrees(m.pi), 180), m.isclose(m.radians(180), m.pi), m.isclose(m.log2(16), 4), m.isclose(m.log10(1000), 3), m.isclose(m.exp(0), 1), m.isclose(m.pow(2, 5), 32), m.isclose(m.sinh(0), 0), m.isclose(m.cosh(0), 1), m.isclose(m.tanh(0), 0), m.fabs(-2), m.isfinite(10))").unwrap(),
        "True True True True True True True True True True True True True True True 2.0 True\n");
}
#[test]
fn statistics_list_range_and_fsum() {
    let source = "import statistics as s\nimport math as m\na = [1, 2, 3, 4, 5]\nprint(s.mean(a), s.fmean(range(1, 6)), s.median(a), s.median([4, 1, 3, 2]), s.variance(a), s.pvariance(a))\nprint(m.isclose(s.stdev(a), m.sqrt(2.5)), m.isclose(s.pstdev(a), m.sqrt(2)), m.fsum([10000000000000000.0, 1.0, -10000000000000000.0]), m.fsum([]))\nprint(a)";
    // Population/sample variance are floating point; assert tolerance rather than display precision.
    let source = source.replace("s.variance(a), s.pvariance(a)", "m.isclose(s.variance(a), 2.5), m.isclose(s.pvariance(a), 2.0)");
    assert_eq!(run(&source).unwrap(), "3.0 3.0 3.0 2.5 True True\nTrue True 1.0 0.0\n[1, 2, 3, 4, 5]\n");
}
#[test]
fn statistics_bounds_and_native_budget() {
    for expr in ["s.mean([])", "s.variance([1])", "s.mean([1, 'x'])", "s.median(range(100001))", "s.mean(5)"] {
        assert!(run(&format!("import statistics as s\n{expr}")).is_err(), "{expr}");
    }
    let program = compile(&parse("import statistics\nprint(statistics.mean(range(1000)))").unwrap()).unwrap();
    let err = Vm::new(&program).with_step_limit(100).run(&mut Vec::new()).unwrap_err();
    assert!(err.message.contains("step limit"));
}
#[test]
fn native_module_is_reserved_and_immutable() {
    assert!(run("import math\nmath.pi = 4").unwrap_err().contains("requires instance"));
    assert!(run("import math\nmath.no_such_function()").unwrap_err().contains("unknown attribute"));
    assert!(run_modules("import math", &[("math", "x = 1")]).unwrap_err().contains("reserved standard module"));
    assert_eq!(run_modules("import util\nprint(util.result)", &[("util", "import math\nresult = math.sqrt(16)")]).unwrap(), "4.0\n");
}
#[test]
fn random_seed_is_reproducible_and_state_is_vm_local() {
    let source = "import random as r\nr.seed(42)\na = [r.random(), r.randint(-9, 9), r.randrange(20, 0, -3), r.uniform(1, 7)]\nr.seed(42)\nb = [r.random(), r.randint(-9, 9), r.randrange(20, 0, -3), r.uniform(1, 7)]\nprint(a == b, a[0] >= 0 and a[0] < 1, a[1] >= -9 and a[1] <= 9, a[2] > 0 and a[2] <= 20, a[3] >= 1 and a[3] <= 7)\nprint(r.randint(3, 3), r.choice([42]), r.choice(range(5, 6)))";
    assert_eq!(run_modules(source, &[]).unwrap(), "True True True True True\n3 42 5\n");
    assert_eq!(run("import random\nprint(random.random())").unwrap(), run("import random\nprint(random.random())").unwrap());
}
#[test]
fn random_shuffle_and_random_errors() {
    assert_eq!(run("import random as r\nr.seed(7)\na = [1, 2, 3, 4, 5]\nb = a\nprint(r.shuffle(a))\ntotal = 0\nfor n in a:\n    total = total + n\nprint(total, len(a), a == b)").unwrap(), "None\n15 5 True\n");
    for expr in ["r.randint(3, 2)", "r.randrange(0)", "r.randrange(1, 10, 0)", "r.choice([])", "r.shuffle(1)", "r.seed('x')", "r.random(1)"] {
        assert!(run(&format!("import random as r\n{expr}")).is_err(), "{expr}");
    }
}
#[test]
fn time_clocks_no_sleep_or_external_io() {
    assert_eq!(run("import time\na = time.monotonic()\nb = time.perf_counter()\nprint(time.time() > 0, b >= a, time.monotonic() >= b)").unwrap(), "True True True\n");
    assert!(run("import time\ntime.time(1)").is_err());
}
#[test]
fn json_roundtrip_shared_references_and_gc() {
    let source = r#"import json
a = {"name": "Astra", "values": [1, 2.5, True, None], "unicode": "Olá 😃"}
b = json.loads(json.dumps(a))
print(a == b, b["values"][2], b["unicode"])
shared = [7]
print(json.dumps([shared, shared]))
print(json.loads('{"x":1,"x":2}')["x"])
"#;
    assert_eq!(run_modules(source, &[]).unwrap(), "True True Olá 😃\n[[7],[7]]\n2\n");
}
#[test]
fn json_rejects_cycles_invalid_values_and_limits() {
    let circular = "import json\na = []\nappend(a, a)\njson.dumps(a)";
    assert!(run(circular).unwrap_err().contains("circular"));
    assert!(run("import json\njson.dumps({1: 2})").unwrap_err().contains("keys must be strings"));
    for data in ["'[1,]'", "'NaN'", "'01'", "'null false'", "'9223372036854775808'"] {
        assert!(run(&format!("import json\njson.loads({data})")).is_err(), "{data}");
    }
    let program = compile(&parse("import json\njson.loads('[1,2,3,4,5,6,7]')").unwrap()).unwrap();
    assert!(Vm::new(&program).with_step_limit(10).run(&mut Vec::new()).unwrap_err().message.contains("step limit"));
}

}
#[cfg(test)]
mod differential_tests {
// Generated by tools/generate_differential.py; do not edit manually.
use crate::astra_compiler::compile;
use crate::astra_syntax::parse;
use crate::astra_vm::Vm;

fn check(source: &str, expected: &str) {
    let program = compile(&parse(source).expect("reference case parses")).expect("reference case compiles");
    let mut output = Vec::new();
    Vm::new(&program).with_step_limit(100_000).with_gc_threshold(1).run(&mut output).expect("reference case runs");
    assert_eq!(String::from_utf8(output).unwrap(), expected, "reference source:\n{source}");
}

#[test]
fn python_oracle_arithmetic() {
    check(r#"print((18 + -12) * 6, 18 - -12 * 6, 18 // -12, 18 % -12, 18 == -12, 18 < -12, 18 >= -12)
"#, r#"36 90 -2 -6 False False True
"#);
    check(r#"print((-12 + -4) * -11, -12 - -4 * -11, -12 // -4, -12 % -4, -12 == -4, -12 < -4, -12 >= -4)
"#, r#"176 -56 3 0 False True False
"#);
    check(r#"print((-7 + 3) * 9, -7 - 3 * 9, -7 // 3, -7 % 3, -7 == 3, -7 < 3, -7 >= 3)
"#, r#"-36 -34 -3 2 False True False
"#);
    check(r#"print((39 + 11) * -8, 39 - 11 * -8, 39 // 11, 39 % 11, 39 == 11, 39 < 11, 39 >= 11)
"#, r#"-400 127 3 6 False False True
"#);
    check(r#"print((-15 + 1) * 3, -15 - 1 * 3, -15 // 1, -15 % 1, -15 == 1, -15 < 1, -15 >= 1)
"#, r#"-42 -18 -15 0 False True False
"#);
    check(r#"print((25 + -6) * 5, 25 - -6 * 5, 25 // -6, 25 % -6, 25 == -6, 25 < -6, 25 >= -6)
"#, r#"95 55 -5 -5 False False True
"#);
    check(r#"print((-76 + -8) * -3, -76 - -8 * -3, -76 // -8, -76 % -8, -76 == -8, -76 < -8, -76 >= -8)
"#, r#"252 -100 9 -4 False True False
"#);
    check(r#"print((-4 + -7) * -3, -4 - -7 * -3, -4 // -7, -4 % -7, -4 == -7, -4 < -7, -4 >= -7)
"#, r#"33 -25 0 -4 False False True
"#);
    check(r#"print((23 + -4) * 2, 23 - -4 * 2, 23 // -4, 23 % -4, 23 == -4, 23 < -4, 23 >= -4)
"#, r#"38 31 -6 -1 False False True
"#);
    check(r#"print((70 + -2) * -6, 70 - -2 * -6, 70 // -2, 70 % -2, 70 == -2, 70 < -2, 70 >= -2)
"#, r#"-408 58 -35 0 False False True
"#);
    check(r#"print((-45 + 5) * 7, -45 - 5 * 7, -45 // 5, -45 % 5, -45 == 5, -45 < 5, -45 >= 5)
"#, r#"-280 -80 -9 0 False True False
"#);
    check(r#"print((-43 + -11) * 0, -43 - -11 * 0, -43 // -11, -43 % -11, -43 == -11, -43 < -11, -43 >= -11)
"#, r#"0 -43 3 -10 False True False
"#);
    check(r#"print((73 + 7) * 0, 73 - 7 * 0, 73 // 7, 73 % 7, 73 == 7, 73 < 7, 73 >= 7)
"#, r#"0 73 10 3 False False True
"#);
    check(r#"print((14 + 12) * -2, 14 - 12 * -2, 14 // 12, 14 % 12, 14 == 12, 14 < 12, 14 >= 12)
"#, r#"-52 38 1 2 False False True
"#);
    check(r#"print((72 + -6) * 0, 72 - -6 * 0, 72 // -6, 72 % -6, 72 == -6, 72 < -6, 72 >= -6)
"#, r#"0 72 -12 0 False False True
"#);
    check(r#"print((-66 + -1) * -8, -66 - -1 * -8, -66 // -1, -66 % -1, -66 == -1, -66 < -1, -66 >= -1)
"#, r#"536 -74 66 0 False True False
"#);
    check(r#"print((55 + -9) * 6, 55 - -9 * 6, 55 // -9, 55 % -9, 55 == -9, 55 < -9, 55 >= -9)
"#, r#"276 109 -7 -8 False False True
"#);
    check(r#"print((-75 + 11) * -8, -75 - 11 * -8, -75 // 11, -75 % 11, -75 == 11, -75 < 11, -75 >= 11)
"#, r#"512 13 -7 2 False True False
"#);
    check(r#"print((33 + 12) * 10, 33 - 12 * 10, 33 // 12, 33 % 12, 33 == 12, 33 < 12, 33 >= 12)
"#, r#"450 -87 2 9 False False True
"#);
    check(r#"print((68 + -12) * 10, 68 - -12 * 10, 68 // -12, 68 % -12, 68 == -12, 68 < -12, 68 >= -12)
"#, r#"560 188 -6 -4 False False True
"#);
    check(r#"print((-9 + 5) * 7, -9 - 5 * 7, -9 // 5, -9 % 5, -9 == 5, -9 < 5, -9 >= 5)
"#, r#"-28 -44 -2 1 False True False
"#);
    check(r#"print((77 + -9) * 12, 77 - -9 * 12, 77 // -9, 77 % -9, 77 == -9, 77 < -9, 77 >= -9)
"#, r#"816 185 -9 -4 False False True
"#);
    check(r#"print((-37 + 9) * 6, -37 - 9 * 6, -37 // 9, -37 % 9, -37 == 9, -37 < 9, -37 >= 9)
"#, r#"-168 -91 -5 8 False True False
"#);
    check(r#"print((-14 + 9) * 11, -14 - 9 * 11, -14 // 9, -14 % 9, -14 == 9, -14 < 9, -14 >= 9)
"#, r#"-55 -113 -2 4 False True False
"#);
    check(r#"print((42 + -10) * -4, 42 - -10 * -4, 42 // -10, 42 % -10, 42 == -10, 42 < -10, 42 >= -10)
"#, r#"-128 2 -5 -8 False False True
"#);
    check(r#"print((-78 + -8) * -1, -78 - -8 * -1, -78 // -8, -78 % -8, -78 == -8, -78 < -8, -78 >= -8)
"#, r#"86 -86 9 -6 False True False
"#);
    check(r#"print((76 + 7) * -11, 76 - 7 * -11, 76 // 7, 76 % 7, 76 == 7, 76 < 7, 76 >= 7)
"#, r#"-913 153 10 6 False False True
"#);
    check(r#"print((39 + 11) * -2, 39 - 11 * -2, 39 // 11, 39 % 11, 39 == 11, 39 < 11, 39 >= 11)
"#, r#"-100 61 3 6 False False True
"#);
    check(r#"print((-15 + 11) * 2, -15 - 11 * 2, -15 // 11, -15 % 11, -15 == 11, -15 < 11, -15 >= 11)
"#, r#"-8 -37 -2 7 False True False
"#);
    check(r#"print((7 + -5) * 8, 7 - -5 * 8, 7 // -5, 7 % -5, 7 == -5, 7 < -5, 7 >= -5)
"#, r#"16 47 -2 -3 False False True
"#);
    check(r#"print((38 + -12) * 7, 38 - -12 * 7, 38 // -12, 38 % -12, 38 == -12, 38 < -12, 38 >= -12)
"#, r#"182 122 -4 -10 False False True
"#);
    check(r#"print((52 + -1) * 2, 52 - -1 * 2, 52 // -1, 52 % -1, 52 == -1, 52 < -1, 52 >= -1)
"#, r#"102 54 -52 0 False False True
"#);
    check(r#"print((-70 + 7) * 4, -70 - 7 * 4, -70 // 7, -70 % 7, -70 == 7, -70 < 7, -70 >= 7)
"#, r#"-252 -98 -10 0 False True False
"#);
    check(r#"print((-18 + 5) * -9, -18 - 5 * -9, -18 // 5, -18 % 5, -18 == 5, -18 < 5, -18 >= 5)
"#, r#"117 27 -4 2 False True False
"#);
    check(r#"print((-66 + 1) * -10, -66 - 1 * -10, -66 // 1, -66 % 1, -66 == 1, -66 < 1, -66 >= 1)
"#, r#"650 -56 -66 0 False True False
"#);
    check(r#"print((-62 + -12) * 7, -62 - -12 * 7, -62 // -12, -62 % -12, -62 == -12, -62 < -12, -62 >= -12)
"#, r#"-518 22 5 -2 False True False
"#);
    check(r#"print((-69 + -3) * -9, -69 - -3 * -9, -69 // -3, -69 % -3, -69 == -3, -69 < -3, -69 >= -3)
"#, r#"648 -96 23 0 False True False
"#);
    check(r#"print((-61 + 4) * -7, -61 - 4 * -7, -61 // 4, -61 % 4, -61 == 4, -61 < 4, -61 >= 4)
"#, r#"399 -33 -16 3 False True False
"#);
    check(r#"print((25 + -2) * 8, 25 - -2 * 8, 25 // -2, 25 % -2, 25 == -2, 25 < -2, 25 >= -2)
"#, r#"184 41 -13 -1 False False True
"#);
    check(r#"print((-28 + -1) * 0, -28 - -1 * 0, -28 // -1, -28 % -1, -28 == -1, -28 < -1, -28 >= -1)
"#, r#"0 -28 28 0 False True False
"#);
}

#[test]
fn python_oracle_logic() {
    check(r#"print(False and True, False or True, not False, not True)
"#, r#"False True True False
"#);
    check(r#"print(0 and '', 0 or '', not 0, not '')
"#, r#"0  True True
"#);
    check(r#"print('' and True, '' or True, not '', not True)
"#, r#" True True False
"#);
    check(r#"print(False and None, False or None, not False, not None)
"#, r#"False None True True
"#);
    check(r#"print(True and '', True or '', not True, not '')
"#, r#" True False True
"#);
    check(r#"print(-2 and 'ok', -2 or 'ok', not -2, not 'ok')
"#, r#"ok -2 False False
"#);
    check(r#"print(1 and True, 1 or True, not 1, not True)
"#, r#"True 1 False False
"#);
    check(r#"print('' and '', '' or '', not '', not '')
"#, r#"  True True
"#);
    check(r#"print(0 and 1, 0 or 1, not 0, not 1)
"#, r#"0 1 True False
"#);
    check(r#"print(True and 0, True or 0, not True, not 0)
"#, r#"0 True False True
"#);
    check(r#"print(True and True, True or True, not True, not True)
"#, r#"True True False False
"#);
    check(r#"print(-2 and 1, -2 or 1, not -2, not 1)
"#, r#"1 -2 False False
"#);
    check(r#"print('ok' and 'ok', 'ok' or 'ok', not 'ok', not 'ok')
"#, r#"ok ok False False
"#);
    check(r#"print('' and None, '' or None, not '', not None)
"#, r#" None True True
"#);
    check(r#"print(True and 1, True or 1, not True, not 1)
"#, r#"1 True False False
"#);
    check(r#"print(None and False, None or False, not None, not False)
"#, r#"None False True True
"#);
    check(r#"print(False and True, False or True, not False, not True)
"#, r#"False True True False
"#);
    check(r#"print('ok' and True, 'ok' or True, not 'ok', not True)
"#, r#"True ok False False
"#);
    check(r#"print('ok' and 'ok', 'ok' or 'ok', not 'ok', not 'ok')
"#, r#"ok ok False False
"#);
    check(r#"print(0 and 'ok', 0 or 'ok', not 0, not 'ok')
"#, r#"0 ok True False
"#);
    check(r#"print(1 and True, 1 or True, not 1, not True)
"#, r#"True 1 False False
"#);
    check(r#"print(0 and 0, 0 or 0, not 0, not 0)
"#, r#"0 0 True True
"#);
    check(r#"print('ok' and 'ok', 'ok' or 'ok', not 'ok', not 'ok')
"#, r#"ok ok False False
"#);
    check(r#"print('' and '', '' or '', not '', not '')
"#, r#"  True True
"#);
    check(r#"print(True and '', True or '', not True, not '')
"#, r#" True False True
"#);
    check(r#"print('' and None, '' or None, not '', not None)
"#, r#" None True True
"#);
    check(r#"print(False and None, False or None, not False, not None)
"#, r#"False None True True
"#);
    check(r#"print(1 and -2, 1 or -2, not 1, not -2)
"#, r#"-2 1 False False
"#);
    check(r#"print(True and '', True or '', not True, not '')
"#, r#" True False True
"#);
    check(r#"print(1 and False, 1 or False, not 1, not False)
"#, r#"False 1 False True
"#);
}

#[test]
fn python_oracle_ranges() {
    check(r#"total = 0
for x in range(6, -1, 2):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-6, 2, -5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(8, 0, 1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-4, 2, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(6, 7, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(3, -2, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"3
"#);
    check(r#"total = 0
for x in range(7, -10, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-9
"#);
    check(r#"total = 0
for x in range(7, 0, 1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-3, -4, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-3
"#);
    check(r#"total = 0
for x in range(7, 6, 1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-8, -8, 5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(1, -1, 1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-8, 2, -5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-4, -1, 5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-8, 8, 5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"4
"#);
    check(r#"total = 0
for x in range(-6, -2, 5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(2, 1, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-3, -4, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-3
"#);
    check(r#"total = 0
for x in range(4, -2, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"1
"#);
    check(r#"total = 0
for x in range(5, 5, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-3, -1, 2):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-3
"#);
    check(r#"total = 0
for x in range(-6, 5, 5):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-1
"#);
    check(r#"total = 0
for x in range(1, 3, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(2, -5, -3):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"-1
"#);
    check(r#"total = 0
for x in range(0, 4, 2):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-3, 4, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(1, -6, 2):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-2, 9, 2):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(6, 7, 1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
    check(r#"total = 0
for x in range(-3, 1, -1):
    if x % 2 == 0:
        continue
    total = total + x
print(total)
"#, r#"0
"#);
}

#[test]
fn python_oracle_functions() {
    check(r#"def f(x, y):
    return x * y + 2
print(f(2, -9), f(f(2, 1), -9))
"#, r#"-16 -34
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(3, 5), f(f(3, 1), 5))
"#, r#"17 27
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(0, 7), f(f(0, 1), 7))
"#, r#"2 16
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(8, -3), f(f(8, 1), -3))
"#, r#"-22 -28
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(4, 2), f(f(4, 1), 2))
"#, r#"10 14
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(3, -5), f(f(3, 1), -5))
"#, r#"-13 -23
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(3, -4), f(f(3, 1), -4))
"#, r#"-10 -18
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(2, -3), f(f(2, 1), -3))
"#, r#"-4 -10
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-10, 8), f(f(-10, 1), 8))
"#, r#"-78 -62
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-3, -7), f(f(-3, 1), -7))
"#, r#"23 9
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(3, 6), f(f(3, 1), 6))
"#, r#"20 32
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-6, 5), f(f(-6, 1), 5))
"#, r#"-28 -18
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-6, -4), f(f(-6, 1), -4))
"#, r#"26 18
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-2, 10), f(f(-2, 1), 10))
"#, r#"-18 2
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(5, 6), f(f(5, 1), 6))
"#, r#"32 44
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(5, 3), f(f(5, 1), 3))
"#, r#"17 23
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-6, 7), f(f(-6, 1), 7))
"#, r#"-40 -26
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(0, -2), f(f(0, 1), -2))
"#, r#"2 -2
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(-9, -2), f(f(-9, 1), -2))
"#, r#"20 16
"#);
    check(r#"def f(x, y):
    return x * y + 2
print(f(5, -10), f(f(5, 1), -10))
"#, r#"-48 -68
"#);
}

#[test]
fn python_oracle_collections() {
    check(r#"a = [9, 7, -9]
b = a
b[-2] = 7
d = {'x': a, 'y': 7}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"9 7 -9 7 3 2 True
"#);
    check(r#"a = [-1, -5, 7]
b = a
b[1] = 1
d = {'x': a, 'y': -5}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-1 1 7 -5 3 2 True
"#);
    check(r#"a = [5, -9, -8]
b = a
b[2] = -12
d = {'x': a, 'y': -9}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"5 -9 -12 -9 3 2 True
"#);
    check(r#"a = [-3, 3, 10]
b = a
b[-2] = 10
d = {'x': a, 'y': 3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-3 10 10 3 3 2 True
"#);
    check(r#"a = [6, -8, 7]
b = a
b[-3] = 5
d = {'x': a, 'y': -8}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"5 -8 7 -8 3 2 True
"#);
    check(r#"a = [8, -10, 3]
b = a
b[0] = 1
d = {'x': a, 'y': -10}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"1 -10 3 -10 3 2 True
"#);
    check(r#"a = [-4, -5, -7]
b = a
b[0] = -16
d = {'x': a, 'y': -5}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-16 -5 -7 -5 3 2 True
"#);
    check(r#"a = [2, -2, 10]
b = a
b[-1] = 10
d = {'x': a, 'y': -2}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"2 -2 10 -2 3 2 True
"#);
    check(r#"a = [10, 4, 5]
b = a
b[0] = 19
d = {'x': a, 'y': 4}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"19 4 5 4 3 2 True
"#);
    check(r#"a = [-1, 3, 8]
b = a
b[1] = 10
d = {'x': a, 'y': 3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-1 10 8 3 3 2 True
"#);
    check(r#"a = [-4, -3, 7]
b = a
b[-3] = 0
d = {'x': a, 'y': -3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"0 -3 7 -3 3 2 True
"#);
    check(r#"a = [2, 6, -8]
b = a
b[-3] = 0
d = {'x': a, 'y': 6}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"0 6 -8 6 3 2 True
"#);
    check(r#"a = [6, 1, -2]
b = a
b[2] = 5
d = {'x': a, 'y': 1}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"6 1 5 1 3 2 True
"#);
    check(r#"a = [3, -7, -2]
b = a
b[1] = -6
d = {'x': a, 'y': -7}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"3 -6 -2 -7 3 2 True
"#);
    check(r#"a = [3, 1, -3]
b = a
b[1] = 1
d = {'x': a, 'y': 1}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"3 1 -3 1 3 2 True
"#);
    check(r#"a = [-4, -4, 6]
b = a
b[2] = -2
d = {'x': a, 'y': -4}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-4 -4 -2 -4 3 2 True
"#);
    check(r#"a = [5, 3, -4]
b = a
b[-2] = 4
d = {'x': a, 'y': 3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"5 4 -4 3 3 2 True
"#);
    check(r#"a = [8, -2, -7]
b = a
b[0] = -1
d = {'x': a, 'y': -2}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-1 -2 -7 -2 3 2 True
"#);
    check(r#"a = [4, 5, 4]
b = a
b[0] = 13
d = {'x': a, 'y': 5}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"13 5 4 5 3 2 True
"#);
    check(r#"a = [-9, -10, 4]
b = a
b[0] = -15
d = {'x': a, 'y': -10}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-15 -10 4 -10 3 2 True
"#);
    check(r#"a = [4, -5, -1]
b = a
b[-3] = -2
d = {'x': a, 'y': -5}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-2 -5 -1 -5 3 2 True
"#);
    check(r#"a = [-10, -4, 1]
b = a
b[0] = -13
d = {'x': a, 'y': -4}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-13 -4 1 -4 3 2 True
"#);
    check(r#"a = [10, -5, 6]
b = a
b[-3] = 11
d = {'x': a, 'y': -5}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"11 -5 6 -5 3 2 True
"#);
    check(r#"a = [-1, 0, -5]
b = a
b[2] = -6
d = {'x': a, 'y': 0}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-1 0 -6 0 3 2 True
"#);
    check(r#"a = [-7, 3, -1]
b = a
b[2] = -5
d = {'x': a, 'y': 3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-7 3 -5 3 3 2 True
"#);
    check(r#"a = [-3, 3, 3]
b = a
b[-1] = 3
d = {'x': a, 'y': 3}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-3 3 3 3 3 2 True
"#);
    check(r#"a = [3, 7, -7]
b = a
b[2] = 3
d = {'x': a, 'y': 7}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"3 7 3 7 3 2 True
"#);
    check(r#"a = [-7, -8, -7]
b = a
b[-3] = -22
d = {'x': a, 'y': -8}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-22 -8 -7 -8 3 2 True
"#);
    check(r#"a = [-4, -1, 8]
b = a
b[1] = 3
d = {'x': a, 'y': -1}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-4 3 8 -1 3 2 True
"#);
    check(r#"a = [-5, -10, 0]
b = a
b[-2] = -15
d = {'x': a, 'y': -10}
print(a[0], a[1], a[-1], d['y'], len(a), len(d), a == b)
"#, r#"-5 -15 0 -10 3 2 True
"#);
}

}
#[cfg(test)]
mod stdlib_differential_tests {
// Generated by tools/generate_stdlib_differential.py; do not edit manually.
use crate::astra_compiler::compile;
use crate::astra_syntax::parse;
use crate::astra_vm::Vm;

fn check(source: &str, expected: &str) {
    let program = compile(&parse(source).expect("reference case parses")).expect("reference case compiles");
    let mut output = Vec::new();
    Vm::new(&program).with_gc_threshold(1).with_step_limit(100_000).run(&mut output).expect("reference case executes");
    assert_eq!(String::from_utf8(output).unwrap(), expected, "reference source:\n{source}");
}

#[test]
fn python_stdlib_math() {
    check(r#"import math
print(math.gcd(172800, 565))
"#, r#"5
"#);
    check(r#"import math
print(math.isqrt(172800))
"#, r#"415
"#);
    check(r#"import math
print(math.isclose(math.sqrt(172800), 415.69219381653056189, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(565, 2), 9.14210705730255135, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(172800/100), 0.12372268789623811, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(596713, 333))
"#, r#"1
"#);
    check(r#"import math
print(math.isqrt(596713))
"#, r#"772
"#);
    check(r#"import math
print(math.isclose(math.sqrt(596713), 772.47200596526477057, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(333, 2), 8.37937836707126316, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(596713/100), -0.94757230952837757, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(467035, 9))
"#, r#"1
"#);
    check(r#"import math
print(math.isqrt(467035))
"#, r#"683
"#);
    check(r#"import math
print(math.isclose(math.sqrt(467035), 683.39959028375187700, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(9, 2), 3.16992500144231260, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(467035/100), 0.93141295566029969, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(606060, 674))
"#, r#"2
"#);
    check(r#"import math
print(math.isqrt(606060))
"#, r#"778
"#);
    check(r#"import math
print(math.isclose(math.sqrt(606060), 778.49855491195353352, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(674, 2), 9.39660478118185871, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(606060/100), -0.45089805732901478, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(546041, 782))
"#, r#"1
"#);
    check(r#"import math
print(math.isqrt(546041))
"#, r#"738
"#);
    check(r#"import math
print(math.isclose(math.sqrt(546041), 738.94587081869531175, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(782, 2), 9.61102479730735304, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(546041/100), 0.31643410335913313, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(49843, 757))
"#, r#"1
"#);
    check(r#"import math
print(math.isqrt(49843))
"#, r#"223
"#);
    check(r#"import math
print(math.isclose(math.sqrt(49843), 223.25545905979544159, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(757, 2), 9.56414948998573067, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(49843/100), 0.88347649400790096, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(81873, 468))
"#, r#"9
"#);
    check(r#"import math
print(math.isqrt(81873))
"#, r#"286
"#);
    check(r#"import math
print(math.isclose(math.sqrt(81873), 286.13458371892062360, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(468, 2), 8.87036471958340478, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(81873/100), 0.94103698007702075, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(64547, 544))
"#, r#"1
"#);
    check(r#"import math
print(math.isqrt(64547))
"#, r#"254
"#);
    check(r#"import math
print(math.isclose(math.sqrt(64547), 254.06101629333059577, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(544, 2), 9.08746284125033910, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(64547/100), -0.99190952105211072, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(705668, 648))
"#, r#"4
"#);
    check(r#"import math
print(math.isqrt(705668))
"#, r#"840
"#);
    check(r#"import math
print(math.isclose(math.sqrt(705668), 840.04047521533152576, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(648, 2), 9.33985000288462430, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(705668/100), 0.61540527749875118, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.gcd(489595, 675))
"#, r#"5
"#);
    check(r#"import math
print(math.isqrt(489595))
"#, r#"699
"#);
    check(r#"import math
print(math.isclose(math.sqrt(489595), 699.71065448512354124, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.log(675, 2), 9.39874369193819348, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
print(math.isclose(math.sin(489595/100), 0.97542586392488684, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
}

#[test]
fn python_stdlib_statistics() {
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-16.25, 1.0]), -7.62500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-16.25, 1.0]), -7.62500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-16.25, 1.0]), 148.78125000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-16.25, 1.0]), 74.39062500000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-16.25, 1.0]), 12.19759197546794560, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-16.25, 1.0]), 8.62500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-13.25, 22.0, -5.0]), 1.25000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-13.25, 22.0, -5.0]), -5.00000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-13.25, 22.0, -5.0]), 339.93750000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-13.25, 22.0, -5.0]), 226.62500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-13.25, 22.0, -5.0]), 18.43739406749229204, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-13.25, 22.0, -5.0]), 15.05406921732459757, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-19.25, -9.25, -13.75, 5.75]), -9.12500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-19.25, -9.25, -13.75, 5.75]), -11.50000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-19.25, -9.25, -13.75, 5.75]), 115.06250000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-19.25, -9.25, -13.75, 5.75]), 86.29687500000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-19.25, -9.25, -13.75, 5.75]), 10.72671897646246642, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-19.25, -9.25, -13.75, 5.75]), 9.28961113287310880, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-18.75, 18.75, 10.0, -24.25, -24.75]), -7.79999999999999982, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-18.75, 18.75, 10.0, -24.25, -24.75]), -18.75000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-18.75, 18.75, 10.0, -24.25, -24.75]), 424.88749999999998863, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-18.75, 18.75, 10.0, -24.25, -24.75]), 339.91000000000002501, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-18.75, 18.75, 10.0, -24.25, -24.75]), 20.61279942171853463, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-18.75, 18.75, 10.0, -24.25, -24.75]), 18.43664828541239942, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), -4.66666666666666696, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), -10.00000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), 251.24166666666667425, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), 209.36805555555554292, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), 15.85060461517688246, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-20.75, -13.5, -13.5, -6.5, 3.0, 23.25]), 14.46955616304645176, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), -3.85714285714285721, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), -5.25000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), 297.14285714285716722, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), 254.69387755102042092, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), 17.23783214742669401, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([16.25, -5.25, -6.25, -23.0, 19.75, -25.0, -3.5]), 15.95913147859307557, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), -2.87500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), -8.87500000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), 181.78571428571427759, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), 159.06250000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), 13.48279326718741444, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-11.0, 20.5, -8.25, -9.5, -19.5, 5.25, 10.5, -11.0]), 12.61199825562943921, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), -6.69444444444444464, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), -5.00000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), 76.41840277777777146, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), 67.92746913580246826, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), 8.74176199503153839, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([4.75, -10.75, -7.5, -5.0, -2.25, 3.75, -16.75, -21.75, -4.75]), 8.24181224827419001, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), -0.40000000000000002, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), 0.75000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), 148.16944444444445139, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), 133.35249999999999204, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), 12.17248719220703990, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-1.25, 18.25, 0.25, -9.0, 4.25, -19.25, 1.25, -18.0, 7.0, 12.5]), 11.54783529498061334, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.mean([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 4.84090909090909083, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.median([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 1.50000000000000000, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.variance([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 122.50340909090908781, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pvariance([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 111.36673553719008112, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.stdev([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 11.06812581654676997, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
    check(r#"import math
import statistics
print(math.isclose(statistics.pstdev([-3.0, 12.25, -4.5, 14.75, 22.5, -4.75, -10.75, 11.75, 1.5, 17.0, -3.5]), 10.55304389914066832, 0.000000000001, 0.000000000001))
"#, r#"True
"#);
}

#[test]
fn python_stdlib_json() {
    check(r#"import json
print(json.dumps({'index': 0, 'items': [97, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":0,"items":[97,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":0,"items":[97,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 0, 'items': [97, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 1, 'items': [77, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":1,"items":[77,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":1,"items":[77,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 1, 'items': [77, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 2, 'items': [-14, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":2,"items":[-14,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":2,"items":[-14,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 2, 'items': [-14, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 3, 'items': [76, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":3,"items":[76,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":3,"items":[76,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 3, 'items': [76, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 4, 'items': [39, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":4,"items":[39,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":4,"items":[39,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 4, 'items': [39, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 5, 'items': [44, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":5,"items":[44,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":5,"items":[44,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 5, 'items': [44, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 6, 'items': [-89, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":6,"items":[-89,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":6,"items":[-89,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 6, 'items': [-89, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 7, 'items': [-51, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":7,"items":[-51,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":7,"items":[-51,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 7, 'items': [-51, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 8, 'items': [-64, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":8,"items":[-64,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":8,"items":[-64,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 8, 'items': [-64, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 9, 'items': [63, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":9,"items":[63,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":9,"items":[63,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 9, 'items': [63, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 10, 'items': [5, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":10,"items":[5,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":10,"items":[5,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 10, 'items': [5, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 11, 'items': [-87, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":11,"items":[-87,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":11,"items":[-87,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 11, 'items': [-87, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 12, 'items': [-47, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":12,"items":[-47,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":12,"items":[-47,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 12, 'items': [-47, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 13, 'items': [21, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":13,"items":[21,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":13,"items":[21,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 13, 'items': [21, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 14, 'items': [-51, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":14,"items":[-51,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":14,"items":[-51,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 14, 'items': [-51, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 15, 'items': [29, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":15,"items":[29,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":15,"items":[29,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 15, 'items': [29, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 16, 'items': [38, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":16,"items":[38,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":16,"items":[38,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 16, 'items': [38, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 17, 'items': [38, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":17,"items":[38,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":17,"items":[38,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 17, 'items': [38, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 18, 'items': [84, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":18,"items":[84,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":18,"items":[84,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 18, 'items': [84, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
    check(r#"import json
print(json.dumps({'index': 19, 'items': [-18, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']}))
"#, r#"{"index":19,"items":[-18,true,null,"Olá 😃","quote \" and slash \\","line\nfeed"]}
"#);
    check(r#"import json
print(json.loads('{"index":19,"items":[-18,true,null,"Olá 😃","quote \\" and slash \\\\","line\\nfeed"]}') == {'index': 19, 'items': [-18, True, None, 'Olá 😃', 'quote " and slash \\', 'line\nfeed']})
"#, r#"True
"#);
}

}
