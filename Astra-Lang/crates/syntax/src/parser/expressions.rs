use super::*;

impl Parser {
    pub(super) fn count_expr_node(&mut self) -> Result<(), Diagnostic> {
        self.expr_nodes += 1;
        if self.expr_nodes > MAX_EXPRESSION_NODES {
            return Err(Diagnostic::new(
                self.current().span,
                "expression size limit exceeded",
            ));
        }
        Ok(())
    }
    pub(super) fn expression(&mut self, min_prec: u8) -> Result<Expr, Diagnostic> {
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
        let lhs = 'primary: {
            match t.kind {
                Kind::From => self.query(span)?,
                Kind::Name(ref n) if n == "attempt" && self.has_fallback() => {
                    let value = self.expression(0)?;
                    self.require_word("fallback")?;
                    Expr {
                        span,
                        kind: ExprKind::Binary(
                            Binary::Attempt,
                            Box::new(value),
                            Box::new(self.expression(0)?),
                        ),
                    }
                }
                Kind::Lambda => {
                    let mut params = Vec::new();
                    if !self.at(&Kind::Colon) {
                        loop {
                            let n = self.identifier("lambda parameter")?;
                            if params.contains(&n) {
                                return Err(Diagnostic::new(span, "duplicate lambda parameter"));
                            }
                            params.push(n);
                            if !self.accept(&Kind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&Kind::Colon, ":")?;
                    Expr {
                        span,
                        kind: ExprKind::Lambda(params, Box::new(self.expression(0)?)),
                    }
                }
                Kind::FString(text) => self.interpolation(&text, span)?,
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
                Kind::Not if min_prec > 4 => {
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
                            if items.len() == 1 && self.accept(&Kind::For) {
                                break;
                            }
                            if !self.accept(&Kind::Comma) || self.at(&Kind::RBracket) {
                                break;
                            }
                        }
                    }
                    if self.pos > 0 && self.tokens[self.pos - 1].kind == Kind::For {
                        let names = self.bindings()?;
                        self.expect(&Kind::In, "in")?;
                        let source = Box::new(self.expression(0)?);
                        let filter = if self.accept(&Kind::If) {
                            Some(Box::new(self.expression(0)?))
                        } else {
                            None
                        };
                        self.expect(&Kind::RBracket, "]")?;
                        Expr {
                            span,
                            kind: ExprKind::Comprehension {
                                item: Box::new(items.remove(0)),
                                names,
                                source,
                                filter,
                            },
                        }
                    } else {
                        self.expect(&Kind::RBracket, "]")?;
                        Expr {
                            span,
                            kind: ExprKind::List(items),
                        }
                    }
                }
                Kind::LBrace => {
                    let mut entries = Vec::new();
                    if !self.at(&Kind::RBrace) {
                        loop {
                            let key = self.expression(0)?;
                            if entries.is_empty() && self.accept(&Kind::For) {
                                break 'primary self.brace_comprehension(span, key, "$set")?;
                            }
                            self.expect(&Kind::Colon, "':' between dictionary key and value")?;
                            let value = self.expression(0)?;
                            if entries.is_empty() && self.accept(&Kind::For) {
                                let pair = Expr {
                                    span,
                                    kind: ExprKind::List(vec![key, value]),
                                };
                                break 'primary self.brace_comprehension(span, pair, "$dict")?;
                            }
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
                        Kind::Minus => (Unary::Neg, 8),
                        Kind::Plus => (Unary::Pos, 8),
                        _ => (Unary::Not, 4),
                    };
                    Expr {
                        span,
                        kind: ExprKind::Unary(op, Box::new(self.expression(prec)?)),
                    }
                }
                _ => return Err(Diagnostic::new(span, "expected an expression")),
            }
        };
        self.infix(lhs, min_prec)
    }
    fn infix(&mut self, mut lhs: Expr, min_prec: u8) -> Result<Expr, Diagnostic> {
        let mut compared = false;
        loop {
            if min_prec <= 9 && self.at(&Kind::Dot) {
                self.count_expr_node()?;
                let attr_span = self.advance().span;
                let name = self.identifier("attribute name")?;
                lhs = Expr {
                    span: attr_span,
                    kind: ExprKind::Attr(Box::new(lhs), name),
                };
                continue;
            }
            if min_prec <= 9 && self.at(&Kind::LBracket) {
                self.count_expr_node()?;
                let index_span = self.advance().span;
                let omitted = || Expr {
                    span: index_span,
                    kind: ExprKind::Literal(Literal::None),
                };
                let index = if self.at(&Kind::Colon) {
                    omitted()
                } else {
                    self.expression(0)?
                };
                if self.accept(&Kind::Colon) {
                    let end = if self.at(&Kind::Colon) || self.at(&Kind::RBracket) {
                        omitted()
                    } else {
                        self.expression(0)?
                    };
                    let step = if self.accept(&Kind::Colon) && !self.at(&Kind::RBracket) {
                        self.expression(0)?
                    } else {
                        omitted()
                    };
                    self.expect(&Kind::RBracket, "]")?;
                    lhs = Expr {
                        span: index_span,
                        kind: ExprKind::Slice(Box::new(lhs), Box::new([index, end, step])),
                    };
                    continue;
                }
                self.expect(&Kind::RBracket, "']'")?;
                lhs = Expr {
                    span: index_span,
                    kind: ExprKind::Index(Box::new(lhs), Box::new(index)),
                };
                continue;
            }
            // Call binds more tightly than unary operators.
            if min_prec <= 9 && self.at(&Kind::LParen) {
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
                Kind::Pipe => (Binary::Pipe, 0),
                Kind::Coalesce => (Binary::Coalesce, 1),
                Kind::Or => (Binary::Or, 2),
                Kind::And => (Binary::And, 3),
                Kind::In => (Binary::In, 5),
                Kind::Not
                    if self
                        .tokens
                        .get(self.pos + 1)
                        .is_some_and(|t| t.kind == Kind::In) =>
                {
                    (Binary::NotIn, 5)
                }
                Kind::VectorAdd => (Binary::VectorAdd, 6),
                Kind::VectorSub => (Binary::VectorSub, 6),
                Kind::VectorMul => (Binary::VectorMul, 7),
                Kind::VectorDiv => (Binary::VectorDiv, 7),
                Kind::EqEq => (Binary::Eq, 5),
                Kind::Ne => (Binary::Ne, 5),
                Kind::Lt => (Binary::Lt, 5),
                Kind::Le => (Binary::Le, 5),
                Kind::Gt => (Binary::Gt, 5),
                Kind::Ge => (Binary::Ge, 5),
                Kind::Plus => (Binary::Add, 6),
                Kind::Minus => (Binary::Sub, 6),
                Kind::Star => (Binary::Mul, 7),
                Kind::Power => (Binary::Pow, 8),
                Kind::Slash => (Binary::Div, 7),
                Kind::FloorDiv => (Binary::FloorDiv, 7),
                Kind::Percent => (Binary::Mod, 7),
                _ => break,
            };
            if prec < min_prec {
                break;
            }
            let chain = prec == 5 && compared;
            if prec == 5 {
                compared = true;
            }
            self.count_expr_node()?;
            let operator = self.advance().span;
            if op == Binary::NotIn {
                self.advance();
            }
            let rhs = self.expression(if op == Binary::Pow { prec } else { prec + 1 })?;
            if chain {
                match &mut lhs.kind {
                    ExprKind::Chain(_, rest) => rest.push((op, rhs)),
                    _ => {
                        let ExprKind::Binary(first, a, b) = lhs.kind else {
                            unreachable!()
                        };
                        lhs.kind = ExprKind::Chain(a, vec![(first, *b), (op, rhs)]);
                    }
                }
                continue;
            }
            if op == Binary::Pipe
                && !matches!(
                    rhs.kind,
                    ExprKind::Name(_)
                        | ExprKind::Attr(..)
                        | ExprKind::Call(..)
                        | ExprKind::Lambda(..)
                )
            {
                return Err(Diagnostic::new(
                    rhs.span,
                    "expected a function or call after pipeline operator",
                ));
            }
            lhs = Expr {
                span: operator,
                kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }
}
