use crate::{lex, Binary, Diagnostic, Expr, ExprKind, Kind, Literal, Stmt, StmtKind, Token, Unary};
use std::mem::discriminant;

pub fn parse(source: &str) -> Result<Vec<Stmt>, Diagnostic> {
    Parser {
        tokens: lex(source)?,
        pos: 0,
        expr_depth: 0,
        expr_nodes: 0,
        block_depth: 0,
    }
    .program()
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
    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }
    fn at(&self, kind: &Kind) -> bool {
        discriminant(&self.current().kind) == discriminant(kind)
    }
    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !self.at(&Kind::Eof) {
            self.pos += 1;
        }
        token
    }
    fn accept(&mut self, kind: &Kind) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, kind: &Kind, label: &str) -> Result<Token, Diagnostic> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            Err(Diagnostic::new(
                self.current().span,
                format!("expected {label}"),
            ))
        }
    }
    fn program(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        while !self.at(&Kind::Eof) {
            body.push(self.statement()?);
        }
        Ok(body)
    }
    fn suite(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        if self.block_depth >= MAX_BLOCK_DEPTH {
            return Err(Diagnostic::new(
                self.current().span,
                "block nesting limit exceeded",
            ));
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
        if body.is_empty() {
            return Err(Diagnostic::new(
                self.current().span,
                "empty block; use pass",
            ));
        }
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
            return Ok(Stmt {
                span,
                kind: StmtKind::Class { name, body },
            });
        } else if self.accept(&Kind::With) {
            let manager = self.expression(0)?;
            self.expect(&Kind::As, "as")?;
            let alias = self.identifier("context name")?;
            let body = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::With {
                    manager,
                    alias,
                    body,
                },
            });
        } else if self.at(&Kind::Import) || self.at(&Kind::From) {
            let from = matches!(self.advance().kind, Kind::From);
            let mut module = self.identifier("module name")?;
            while self.accept(&Kind::Dot) {
                module.push('.');
                module.push_str(&self.identifier("package component")?);
            }
            let member = if from {
                self.expect(&Kind::Import, "import")?;
                Some(self.identifier("export name")?)
            } else {
                None
            };
            let alias = if self.accept(&Kind::As) {
                self.identifier("module alias")?
            } else {
                member
                    .clone()
                    .unwrap_or_else(|| module.rsplit('.').next().unwrap().to_owned())
            };
            StmtKind::Import {
                module,
                alias,
                member,
            }
        } else if self.accept(&Kind::Def) {
            let name = self.identifier("function name")?;
            self.expect(&Kind::LParen, "'('")?;
            let mut params = Vec::new();
            let mut defaults = Vec::new();
            if !self.at(&Kind::RParen) {
                loop {
                    params.push(self.identifier("parameter name")?);
                    if self.accept(&Kind::Equal) {
                        let expr = self.expression(0)?;
                        defaults.push(match expr.kind {
                            ExprKind::Literal(v) => v,
                            ExprKind::Unary(Unary::Neg, inner) => match inner.kind {
                                ExprKind::Literal(Literal::Int(n)) if n != i64::MIN => {
                                    Literal::Int(-n)
                                }
                                ExprKind::Literal(Literal::Float(n)) => Literal::Float(-n),
                                _ => {
                                    return Err(Diagnostic::new(
                                        expr.span,
                                        "expected numeric literal",
                                    ))
                                }
                            },
                            _ => {
                                return Err(Diagnostic::new(
                                    expr.span,
                                    "default must be a scalar literal",
                                ))
                            }
                        });
                    } else if !defaults.is_empty() {
                        return Err(Diagnostic::new(span, "required parameter follows default"));
                    }
                    if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) {
                        break;
                    }
                }
            }
            self.expect(&Kind::RParen, "')'")?;
            let body = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::Def {
                    name,
                    params,
                    defaults,
                    body,
                },
            });
        } else if self.accept(&Kind::Try) {
            let body = self.suite()?;
            self.expect(&Kind::Except, "'except'")?;
            let alias = if self.at(&Kind::Colon) {
                None
            } else {
                let position = self.current().span;
                if self.identifier("Exception")? != "Exception" {
                    return Err(Diagnostic::new(position, "only Exception is supported"));
                }
                if self.accept(&Kind::As) {
                    Some(self.identifier("exception alias")?)
                } else {
                    None
                }
            };
            let handler = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::Try {
                    body,
                    alias,
                    handler,
                },
            });
        } else if self.accept(&Kind::Raise) {
            StmtKind::Raise(self.expression(0)?)
        } else if self.accept(&Kind::Return) {
            let value = if self.at(&Kind::Newline) {
                None
            } else {
                Some(self.expression(0)?)
            };
            StmtKind::Return(value)
        } else if self.accept(&Kind::If) {
            let condition = self.expression(0)?;
            let then_body = self.suite()?;
            let else_body = if self.accept(&Kind::Else) {
                self.suite()?
            } else {
                Vec::new()
            };
            return Ok(Stmt {
                span,
                kind: StmtKind::If {
                    condition,
                    then_body,
                    else_body,
                },
            });
        } else if self.accept(&Kind::For) {
            let name = self.identifier("iteration variable")?;
            self.expect(&Kind::In, "'in'")?;
            let iterable = self.expression(0)?;
            let body = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::For {
                    name,
                    iterable,
                    body,
                },
            });
        } else if self.accept(&Kind::Break) {
            StmtKind::Break
        } else if self.accept(&Kind::Continue) {
            StmtKind::Continue
        } else if self.accept(&Kind::While) {
            let condition = self.expression(0)?;
            let body = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::While { condition, body },
            });
        } else if self.accept(&Kind::Print) {
            self.expect(&Kind::LParen, "'('")?;
            let mut args = Vec::new();
            if !self.at(&Kind::RParen) {
                loop {
                    args.push(self.expression(0)?);
                    if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) {
                        break;
                    }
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
                    ExprKind::Index(collection, index) => StmtKind::SetIndex {
                        collection: *collection,
                        index: *index,
                        value,
                    },
                    ExprKind::Attr(object, name) => StmtKind::SetAttr {
                        object: *object,
                        name,
                        value,
                    },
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
            return Err(Diagnostic::new(
                self.current().span,
                "expression size limit exceeded",
            ));
        }
        Ok(())
    }
    fn expression(&mut self, min_prec: u8) -> Result<Expr, Diagnostic> {
        if self.expr_depth == 0 {
            self.expr_nodes = 0;
        }
        if self.expr_depth >= MAX_EXPRESSION_DEPTH {
            return Err(Diagnostic::new(
                self.current().span,
                "expression nesting limit exceeded",
            ));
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
            Kind::Int(v) => Expr {
                span,
                kind: ExprKind::Literal(Literal::Int(v)),
            },
            Kind::IntBoundary => {
                return Err(Diagnostic::new(
                    span,
                    "integer out of range (i64); only its negative form is allowed",
                ))
            }
            Kind::Minus if self.at(&Kind::IntBoundary) => {
                self.advance();
                Expr {
                    span,
                    kind: ExprKind::Literal(Literal::Int(i64::MIN)),
                }
            }
            Kind::Not if min_prec > 3 => {
                return Err(Diagnostic::new(span, "'not' must be parenthesized here"))
            }
            Kind::Float(v) => Expr {
                span,
                kind: ExprKind::Literal(Literal::Float(v)),
            },
            Kind::Str(v) => Expr {
                span,
                kind: ExprKind::Literal(Literal::Str(v)),
            },
            Kind::True => Expr {
                span,
                kind: ExprKind::Literal(Literal::Bool(true)),
            },
            Kind::False => Expr {
                span,
                kind: ExprKind::Literal(Literal::Bool(false)),
            },
            Kind::None => Expr {
                span,
                kind: ExprKind::Literal(Literal::None),
            },
            Kind::Name(v) => Expr {
                span,
                kind: ExprKind::Name(v),
            },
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
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RBracket) {
                            break;
                        }
                    }
                }
                self.expect(&Kind::RBracket, "']'")?;
                Expr {
                    span,
                    kind: ExprKind::List(items),
                }
            }
            Kind::LBrace => {
                let mut entries = Vec::new();
                if !self.at(&Kind::RBrace) {
                    loop {
                        let key = self.expression(0)?;
                        self.expect(&Kind::Colon, "':' between dictionary key and value")?;
                        let value = self.expression(0)?;
                        entries.push((key, value));
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RBrace) {
                            break;
                        }
                    }
                }
                self.expect(&Kind::RBrace, "'}'")?;
                Expr {
                    span,
                    kind: ExprKind::Dict(entries),
                }
            }
            Kind::Minus | Kind::Plus | Kind::Not => {
                let (op, prec) = match t.kind {
                    Kind::Minus => (Unary::Neg, 7),
                    Kind::Plus => (Unary::Pos, 7),
                    _ => (Unary::Not, 3),
                };
                Expr {
                    span,
                    kind: ExprKind::Unary(op, Box::new(self.expression(prec)?)),
                }
            }
            _ => return Err(Diagnostic::new(span, "expected an expression")),
        };
        let mut compared = false;
        loop {
            if min_prec <= 8 && self.at(&Kind::Dot) {
                self.count_expr_node()?;
                let attr_span = self.advance().span;
                let name = self.identifier("attribute name")?;
                lhs = Expr {
                    span: attr_span,
                    kind: ExprKind::Attr(Box::new(lhs), name),
                };
                continue;
            }
            if min_prec <= 8 && self.at(&Kind::LBracket) {
                self.count_expr_node()?;
                let index_span = self.advance().span;
                let index = self.expression(0)?;
                self.expect(&Kind::RBracket, "']'")?;
                lhs = Expr {
                    span: index_span,
                    kind: ExprKind::Index(Box::new(lhs), Box::new(index)),
                };
                continue;
            }
            // Call binds more tightly than unary operators.
            if min_prec <= 8 && self.at(&Kind::LParen) {
                self.count_expr_node()?;
                let call_span = self.advance().span;
                let mut keywords = Vec::new();
                let mut args = Vec::new();
                if !self.at(&Kind::RParen) {
                    loop {
                        if matches!(self.current().kind, Kind::Name(_))
                            && matches!(
                                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                                Some(Kind::Equal)
                            )
                        {
                            let key = self.identifier("keyword")?;
                            self.advance();
                            if keywords.contains(&key) {
                                return Err(Diagnostic::new(call_span, "repeated keyword"));
                            }
                            keywords.push(key);
                        } else if !keywords.is_empty() {
                            return Err(Diagnostic::new(
                                call_span,
                                "positional argument after keyword",
                            ));
                        }
                        args.push(self.expression(0)?);
                        if !self.accept(&Kind::Comma) || self.at(&Kind::RParen) {
                            break;
                        }
                    }
                }
                self.expect(&Kind::RParen, "')'")?;
                lhs = Expr {
                    span: call_span,
                    kind: ExprKind::Call(Box::new(lhs), args, keywords),
                };
                continue;
            }
            let (op, prec) = match self.current().kind {
                Kind::Or => (Binary::Or, 1),
                Kind::And => (Binary::And, 2),
                Kind::EqEq => (Binary::Eq, 4),
                Kind::Ne => (Binary::Ne, 4),
                Kind::Lt => (Binary::Lt, 4),
                Kind::Le => (Binary::Le, 4),
                Kind::Gt => (Binary::Gt, 4),
                Kind::Ge => (Binary::Ge, 4),
                Kind::Plus => (Binary::Add, 5),
                Kind::Minus => (Binary::Sub, 5),
                Kind::Star => (Binary::Mul, 6),
                Kind::Slash => (Binary::Div, 6),
                Kind::FloorDiv => (Binary::FloorDiv, 6),
                Kind::Percent => (Binary::Mod, 6),
                _ => break,
            };
            if prec < min_prec {
                break;
            }
            if prec == 4 && compared {
                return Err(Diagnostic::new(
                    self.current().span,
                    "chained comparisons are not supported yet",
                ));
            }
            if prec == 4 {
                compared = true;
            }
            self.count_expr_node()?;
            let operator = self.advance().span;
            let rhs = self.expression(prec + 1)?;
            lhs = Expr {
                span: operator,
                kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)),
            };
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
