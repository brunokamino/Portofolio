use super::*;
fn text(span: Span, s: &str) -> Expr {
    Expr {
        span,
        kind: ExprKind::Literal(Literal::Str(s.into())),
    }
}
fn internal(span: Span, name: &str, args: Vec<Expr>) -> Expr {
    Expr {
        span,
        kind: ExprKind::Call(
            Box::new(Expr {
                span,
                kind: ExprKind::Name(name.into()),
            }),
            args,
            vec![],
        ),
    }
}
impl Parser {
    fn word(&mut self, name: &str) -> bool {
        if matches!(&self.current().kind, Kind::Name(n) if n==name) {
            self.advance();
            true
        } else {
            false
        }
    }
    pub(super) fn require_word(&mut self, name: &str) -> Result<(), Diagnostic> {
        if self.word(name) {
            Ok(())
        } else {
            Err(Diagnostic::new(
                self.current().span,
                format!("expected {name}"),
            ))
        }
    }
    pub(super) fn has_fallback(&self) -> bool {
        let mut depth = 0;
        for (index, t) in self.tokens[self.pos..].iter().enumerate() {
            match &t.kind {
                Kind::Newline | Kind::Eof => break,
                Kind::Comma | Kind::Equal if depth == 0 => break,
                Kind::LParen | Kind::LBrace | Kind::LBracket => depth += 1,
                Kind::RParen | Kind::RBrace | Kind::RBracket => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                Kind::Name(n) if n == "fallback" && depth == 0 && index > 0 => return true,
                _ => {}
            }
        }
        false
    }
    pub(super) fn bindings(&mut self) -> Result<Vec<String>, Diagnostic> {
        let mut names = vec![];
        loop {
            let span = self.current().span;
            let n = self.identifier("binding name")?;
            if names.len() >= 256 || names.contains(&n) {
                return Err(Diagnostic::new(span, "too many or duplicate bindings"));
            }
            names.push(n);
            if !self.accept(&Kind::Comma) {
                return Ok(names);
            }
        }
    }
    pub(super) fn special_statement(&mut self) -> Result<Option<Stmt>, Diagnostic> {
        let span = self.current().span;
        let Kind::Name(n) = &self.current().kind else {
            return Ok(None);
        };
        let next = &self.tokens[self.pos + 1].kind;
        let kind = if n == "parallel" && *next == Kind::For {
            self.advance();
            self.advance();
            let name = self.identifier("loop variable")?;
            self.expect(&Kind::In, "in")?;
            let seq = self.expression(0)?;
            StmtKind::Parallel(name, seq, self.suite()?)
        } else if n == "del" && matches!(next, Kind::Name(_)) {
            self.advance();
            let ExprKind::Index(obj, key) = self.expression(0)?.kind else {
                return Err(Diagnostic::new(span, "del expects a dictionary entry"));
            };
            self.expect(&Kind::Newline, "end of deletion")?;
            StmtKind::Expr(internal(span, "$delete", vec![*obj, *key]))
        } else if *next == Kind::Comma {
            let names = self.bindings()?;
            self.expect(&Kind::Equal, "=")?;
            let mut values = vec![self.expression(0)?];
            while self.accept(&Kind::Comma) {
                values.push(self.expression(0)?);
            }
            self.expect(&Kind::Newline, "end of assignment")?;
            StmtKind::Unpack(
                names,
                if values.len() == 1 {
                    values.pop().unwrap()
                } else {
                    Expr {
                        span,
                        kind: ExprKind::List(values),
                    }
                },
            )
        } else {
            return Ok(None);
        };
        Ok(Some(Stmt { span, kind }))
    }
    pub(super) fn brace_comprehension(
        &mut self,
        span: Span,
        item: Expr,
        kind: &str,
    ) -> Result<Expr, Diagnostic> {
        let names = self.bindings()?;
        self.expect(&Kind::In, "in")?;
        let source = Box::new(self.expression(0)?);
        let filter = if self.accept(&Kind::If) {
            Some(Box::new(self.expression(0)?))
        } else {
            None
        };
        self.expect(&Kind::RBrace, "}")?;
        Ok(internal(
            span,
            kind,
            vec![Expr {
                span,
                kind: ExprKind::Comprehension {
                    item: Box::new(item),
                    names,
                    source,
                    filter,
                },
            }],
        ))
    }
    // Query fields are names in a row, never free variables. Only the right-hand
    // side of a predicate is evaluated in the caller's scope.
    pub(super) fn query(&mut self, span: Span) -> Result<Expr, Diagnostic> {
        let source = self.expression(0)?;
        let mut args = vec![source];
        if self.word("where") {
            let field = self.identifier("filter field")?;
            let op = match self.advance().kind {
                Kind::EqEq | Kind::Equal => "eq",
                Kind::Ne => "ne",
                Kind::Lt => "lt",
                Kind::Le => "le",
                Kind::Gt => "gt",
                Kind::Ge => "ge",
                _ => return Err(Diagnostic::new(span, "expected comparison in where")),
            };
            args.extend([text(span, &field), text(span, op), self.expression(0)?]);
        } else {
            args.extend([text(span, ""), text(span, ""), text(span, "")]);
        }
        for clause in ["group", "order"] {
            let field = if self.word(clause) {
                self.require_word("by")?;
                self.identifier("field")?
            } else {
                String::new()
            };
            args.push(text(span, &field));
        }
        let desc = self.word("desc");
        if !desc {
            self.word("asc");
        }
        args.push(text(span, if desc { "desc" } else { "asc" }));
        self.require_word("select")?;
        let mut aliases = std::collections::HashSet::new();
        loop {
            self.count_expr_node()?;
            let name = self.identifier("selected field")?;
            let (op, field) = if self.accept(&Kind::LParen) {
                if !matches!(name.as_str(), "sum" | "avg" | "count" | "min" | "max") {
                    return Err(Diagnostic::new(span, "unknown aggregate"));
                }
                let field = if name == "count" && self.at(&Kind::RParen) {
                    String::new()
                } else {
                    self.identifier("aggregate field")?
                };
                self.expect(&Kind::RParen, ")")?;
                // Older runtimes reject an unknown aggregate instead of silently
                // treating count(field) as count() and counting null values.
                let op = if name == "count" && !field.is_empty() {
                    "count_nonnull".into()
                } else {
                    name
                };
                (op, field)
            } else {
                (String::new(), name)
            };
            let alias = if self.accept(&Kind::As) {
                self.identifier("alias")?
            } else if op.is_empty() {
                field.clone()
            } else if op == "count_nonnull" {
                "count".into()
            } else {
                op.clone()
            };
            if !aliases.insert(alias.clone()) {
                return Err(Diagnostic::new(span, "duplicate query alias"));
            }
            args.extend([text(span, &op), text(span, &field), text(span, &alias)]);
            if !self.accept(&Kind::Comma) {
                break;
            }
        }
        Ok(internal(span, "$query", args))
    }
}
