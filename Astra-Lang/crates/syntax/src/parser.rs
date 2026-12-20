mod data;
mod extended;
use crate::Span;
use crate::{lex, Binary, Diagnostic, Expr, ExprKind, Kind, Literal, Stmt, StmtKind, Token, Unary};
use std::mem::discriminant;

pub fn parse(source: &str) -> Result<Vec<Stmt>, Diagnostic> {
    parser(source)?.program()
}

// The CLI can release complete top-level pages during compilation. Nested
// statements stay together and no token slice outlives its parser.
pub fn parse_pages(source: &str) -> Result<Vec<Vec<Stmt>>, Diagnostic> {
    let mut parser = parser(source)?;
    let mut pages = Vec::new();
    while !parser.at(&Kind::Eof) {
        let mut page = Vec::with_capacity((parser.tokens.len() / 5).clamp(1, 256));
        while page.len() < 256 && !parser.at(&Kind::Eof) {
            parser.append_statement(&mut page)?;
        }
        pages.push(page);
        // Geometric compaction keeps the aggregate copy cost linear.
        if parser.pos >= 4096 && parser.pos >= parser.tokens.len() / 2 {
            parser.tokens.drain(..parser.pos);
            parser.tokens.shrink_to_fit();
            parser.pos = 0;
        }
    }
    Ok(pages)
}

fn parser(source: &str) -> Result<Parser, Diagnostic> {
    Ok(Parser {
        tokens: lex(source)?,
        pos: 0,
        expr_depth: 0,
        expr_nodes: 0,
        block_depth: 0,
        data_depth: None,
    })
}

pub(super) const MAX_EXPRESSION_DEPTH: usize = 64;
const MAX_EXPRESSION_NODES: usize = 256;
pub(super) const MAX_BLOCK_DEPTH: usize = 64;

struct Parameters {
    params: Vec<String>,
    hints: crate::Signature,
    defaults: Vec<Literal>,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    expr_depth: usize,
    expr_nodes: usize,
    block_depth: usize,
    data_depth: Option<usize>,
}
impl Parser {
    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }
    fn at(&self, kind: &Kind) -> bool {
        discriminant(&self.current().kind) == discriminant(kind)
    }
    fn advance(&mut self) -> Token {
        // Transfer owned text once. Keep punctuation available for lookbehind.
        let token = match &mut self.tokens[self.pos] {
            Token {
                kind: Kind::Name(s),
                span,
            } => Token {
                kind: Kind::Name(std::mem::take(s)),
                span: *span,
            },
            Token {
                kind: Kind::Str(s),
                span,
            } => Token {
                kind: Kind::Str(std::mem::take(s)),
                span: *span,
            },
            Token {
                kind: Kind::FString(s),
                span,
            } => Token {
                kind: Kind::FString(std::mem::take(s)),
                span: *span,
            },
            t => t.clone(),
        };
        if !self.at(&Kind::Eof) {
            self.pos += 1;
        }
        token
    }
    fn accept(&mut self, kind: &Kind) -> bool {
        if self.at(kind) {
            if !self.at(&Kind::Eof) {
                self.pos += 1;
            }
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
        let mut body = Vec::with_capacity((self.tokens.len() / 5).min(64));
        while !self.at(&Kind::Eof) {
            self.append_statement(&mut body)?;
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
            self.append_statement(&mut body)?;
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
    fn annotation(&mut self) -> Result<String, Diagnostic> {
        self.nested_type(0)
    }
    fn nested_type(&mut self, depth: usize) -> Result<String, Diagnostic> {
        let span = self.current().span;
        if depth > 8 {
            return Err(Diagnostic::new(span, "type nesting exceeds 8"));
        }
        if self.accept(&Kind::None) {
            return Ok("None".into());
        }
        let name = self.identifier("type name")?;
        if !self.accept(&Kind::LBracket) {
            if depth > 0
                && !matches!(
                    name.as_str(),
                    "int"
                        | "float"
                        | "str"
                        | "bool"
                        | "Any"
                        | "Decimal"
                        | "bytes"
                        | "range"
                        | "array"
                        | "connection"
                        | "reader"
                        | "tuple"
                        | "list"
                        | "dict"
                        | "set"
                        | "function"
                )
            {
                return Err(Diagnostic::new(span, "unknown nested type"));
            }
            return Ok(name);
        }
        let a = self.nested_type(depth + 1)?;
        let result = match name.as_str() {
            "dict" | "Union" => {
                if name == "dict" && !matches!(a.as_str(), "int" | "bool" | "str" | "None" | "Any")
                {
                    return Err(Diagnostic::new(span, "invalid dictionary key type"));
                }
                self.expect(&Kind::Comma, "second type")?;
                let b = self.nested_type(depth + 1)?;
                format!("{name}[{a},{b}]")
            }
            "list" | "tuple" | "set" | "Optional" => format!("{name}[{a}]"),
            _ => return Err(Diagnostic::new(span, "unsupported parameterized type")),
        };
        self.expect(&Kind::RBracket, "]")?;
        Ok(result)
    }
    // Expand a declaration group in place so locals and exports use normal assignment rules.
    fn append_statement(&mut self, body: &mut Vec<Stmt>) -> Result<(), Diagnostic> {
        if !matches!(&self.current().kind,Kind::Name(n) if n=="vars")
            || !matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(Kind::Colon)
            )
            || !matches!(
                self.tokens.get(self.pos + 2).map(|t| &t.kind),
                Some(Kind::Newline)
            )
        {
            body.push(self.statement()?);
            return Ok(());
        }
        self.pos += 3;
        self.expect(&Kind::Indent, "an indented declaration")?;
        let mut seen = std::collections::HashSet::new();
        while !self.at(&Kind::Dedent) && !self.at(&Kind::Eof) {
            let span = self.current().span;
            let name = self.identifier("variable name")?;
            if !seen.insert(name.clone()) {
                return Err(Diagnostic::new(span, "duplicate name in vars block"));
            }
            let hint = if self.accept(&Kind::Colon) {
                Some(self.annotation()?)
            } else {
                None
            };
            let initialized = self.at(&Kind::Equal);
            let value = if self.accept(&Kind::Equal) {
                self.expression(0)?
            } else {
                Expr {
                    span,
                    kind: ExprKind::Literal(Literal::None),
                }
            };
            self.expect(&Kind::Newline, "end of declaration")?;
            body.push(Stmt {
                span,
                kind: if let Some(t) = hint {
                    StmtKind::Typed(name, t, initialized.then_some(value))
                } else {
                    StmtKind::Assign(name, value)
                },
            });
        }
        self.expect(&Kind::Dedent, "end of vars block")?;
        Ok(())
    }
    fn enum_declaration(&mut self, span: Span) -> Result<Stmt, Diagnostic> {
        self.advance();
        let name = self.identifier("enum name")?;
        self.expect(&Kind::Colon, ":")?;
        self.expect(&Kind::Newline, "newline")?;
        self.expect(&Kind::Indent, "enum members")?;
        let mut variants = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while !self.at(&Kind::Dedent) {
            let member = self.identifier("enum member")?;
            if !seen.insert(member.clone()) {
                return Err(Diagnostic::new(span, "duplicate enum member"));
            }
            variants.push(member);
            self.expect(&Kind::Newline, "end of member")?;
        }
        self.advance();
        Ok(Stmt {
            span,
            kind: StmtKind::Class {
                name,
                variants,
                interface: false,
                parent: None,
                mixins: vec![],
                modifiers: vec![],
                implements: vec![],
                body: vec![],
            },
        })
    }
    fn signature(&mut self, span: Span) -> Result<Parameters, Diagnostic> {
        let generic = if self.accept(&Kind::LBracket) {
            let t = self.identifier("type parameter")?;
            if t != "T" {
                return Err(Diagnostic::new(span, "only [T] is supported"));
            }
            self.expect(&Kind::RBracket, "]")?;
            true
        } else {
            false
        };
        self.expect(&Kind::LParen, "'('")?;
        let mut params = Vec::new();
        let mut defaults = Vec::new();
        let mut hints = crate::Signature::default();
        if !self.at(&Kind::RParen) {
            loop {
                params.push(self.identifier("parameter name")?);
                hints.params.push(if self.accept(&Kind::Colon) {
                    Some(self.annotation()?)
                } else {
                    None
                });
                if self.accept(&Kind::Equal) {
                    let expr = self.expression(0)?;
                    defaults.push(match expr.kind {
                        ExprKind::Literal(v) => v,
                        ExprKind::Unary(Unary::Neg, inner) => match inner.kind {
                            ExprKind::Literal(Literal::Int(n)) if n != i64::MIN => Literal::Int(-n),
                            ExprKind::Literal(Literal::Float(n)) => Literal::Float(-n),
                            _ => {
                                return Err(Diagnostic::new(expr.span, "expected numeric literal"))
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
        if self.accept(&Kind::Arrow) {
            hints.result = Some(self.annotation()?);
        }
        if generic {
            let mut bound = false;
            for t in hints.params.iter_mut().flatten() {
                if t == "T" {
                    *t = "$T".into();
                    bound = true;
                }
            }
            if !bound {
                return Err(Diagnostic::new(span, "T requires an annotated input"));
            }
            if hints.result.as_deref() == Some("T") {
                hints.result = Some("$T".into());
            }
        }
        Ok(Parameters {
            params,
            hints,
            defaults,
        })
    }
    fn parse_try(&mut self, span: Span) -> Result<Stmt, Diagnostic> {
        let body = self.suite()?;
        let mut handlers = Vec::new();
        let mut any = false;
        while self.accept(&Kind::Except) {
            if any {
                return Err(Diagnostic::new(span, "catch-all handler must come last"));
            }
            let name = if self.at(&Kind::Colon) {
                None
            } else {
                let tag = self.identifier("exception type")?;
                match tag.as_str() {
                    "Exception" => None,
                    "ValueError" | "TypeError" | "IndexError" | "KeyError" | "RuntimeError"
                    | "ZeroDivisionError" | "OverflowError" | "DatabaseError" | "NetworkError"
                    | "OSError" => Some(tag),
                    _ => return Err(Diagnostic::new(span, "unknown exception type")),
                }
            };
            any = name.is_none();
            let alias = if self.accept(&Kind::As) {
                Some(self.identifier("exception alias")?)
            } else {
                None
            };
            handlers.push(crate::Catch {
                name,
                alias,
                body: self.suite()?,
            });
        }
        if self.accept(&Kind::Finally) {
            let cleanup = self.suite()?;
            let body = if handlers.is_empty() {
                body
            } else {
                vec![Stmt {
                    span,
                    kind: StmtKind::Try { body, handlers },
                }]
            };
            return Ok(Stmt {
                span,
                kind: StmtKind::Finally { body, cleanup },
            });
        }
        if handlers.is_empty() {
            return Err(Diagnostic::new(span, "try requires except or finally"));
        }
        Ok(Stmt {
            span,
            kind: StmtKind::Try { body, handlers },
        })
    }
    fn parse_if(&mut self, span: Span) -> Result<Stmt, Diagnostic> {
        let condition = self.expression(0)?;
        let then_body = self.suite()?;
        let mut branches = Vec::new();
        while self.at(&Kind::Elif) {
            let at = self.advance().span;
            if self.block_depth >= MAX_BLOCK_DEPTH {
                return Err(Diagnostic::new(at, "too many elif branches"));
            }
            self.block_depth += 1;
            branches.push((at, self.expression(0)?, self.suite()?));
        }
        let mut else_body = if self.accept(&Kind::Else) {
            self.suite()?
        } else {
            Vec::new()
        };
        self.block_depth -= branches.len();
        for (span, condition, then_body) in branches.into_iter().rev() {
            else_body = vec![Stmt {
                span,
                kind: StmtKind::If {
                    condition,
                    then_body,
                    else_body,
                },
            }];
        }
        Ok(Stmt {
            span,
            kind: StmtKind::If {
                condition,
                then_body,
                else_body,
            },
        })
    }
    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        if self.at(&Kind::If) {
            let span = self.advance().span;
            return self.parse_if(span);
        }
        if self.at(&Kind::Try) {
            let span = self.advance().span;
            return self.parse_try(span);
        }
        if matches!(&self.current().kind, Kind::Name(s) if s == "protected")
            && matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(Kind::Name(_))
            )
        {
            let span = self.advance().span;
            let field = self.identifier("protected field")?;
            self.expect(&Kind::Newline, "end of protected field")?;
            return Ok(Stmt {
                span,
                kind: StmtKind::Typed(field, "$protected".into(), None),
            });
        }
        if let Some(stmt) = self.special_statement()? {
            return Ok(stmt);
        }
        let mut decorators = Vec::new();
        while self.accept(&Kind::At) {
            let mut d = self.identifier("decorator")?;
            if self.accept(&Kind::Dot) {
                self.require_word("setter")?;
                d.push_str(".setter");
            }
            decorators.push(d);
            self.expect(&Kind::Newline, "end of decorator")?;
        }
        if !decorators.is_empty() && !self.at(&Kind::Def) && !self.at(&Kind::Class) {
            return Err(Diagnostic::new(
                self.current().span,
                "decorator requires def",
            ));
        }

        let span = self.current().span;
        let kind = if matches!(&self.current().kind,Kind::Name(s) if s=="match")
            && self.tokens[self.pos..]
                .iter()
                .take_while(|t| t.kind != Kind::Newline)
                .last()
                .is_some_and(|t| t.kind == Kind::Colon)
        {
            self.advance();
            let subject = self.expression(0)?;
            self.expect(&Kind::Colon, ":")?;
            self.expect(&Kind::Newline, "newline")?;
            self.expect(&Kind::Indent, "case block")?;
            let mut cases = Vec::new();
            let mut wildcard = false;
            while !self.at(&Kind::Dedent) {
                if wildcard || self.identifier("case")? != "case" {
                    return Err(Diagnostic::new(
                        span,
                        "expected case, wildcard must be last",
                    ));
                }
                let expr = self.expression(0)?;
                wildcard = matches!(&expr.kind,ExprKind::Name(s) if s=="_");
                let literal = match &expr.kind {
                    ExprKind::Literal(_) => true,
                    ExprKind::Attr(obj, _) => matches!(obj.kind, ExprKind::Name(_)),
                    ExprKind::Unary(Unary::Neg, inner) => matches!(
                        inner.kind,
                        ExprKind::Literal(Literal::Int(_) | Literal::Float(_))
                    ),
                    _ => false,
                };
                if !wildcard && !literal {
                    return Err(Diagnostic::new(expr.span, "expected literal pattern or _"));
                }
                cases.push((if wildcard { None } else { Some(expr) }, self.suite()?));
            }
            self.advance();
            return Ok(Stmt {
                span,
                kind: StmtKind::Match(subject, cases),
            });
        } else if matches!(&self.current().kind,Kind::Name(s) if s=="enum")
            && matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(Kind::Name(_))
            )
        {
            return self.enum_declaration(span);
        } else if self.at(&Kind::Class)
            || (matches!(&self.current().kind,Kind::Name(n) if n=="interface")
                && matches!(
                    self.tokens.get(self.pos + 1).map(|t| &t.kind),
                    Some(Kind::Name(_))
                ))
        {
            let interface = matches!(self.advance().kind, Kind::Name(_));
            let name = self.identifier("class name")?;
            for d in &decorators {
                if interface || !matches!(d.as_str(), "dataclass" | "abstract" | "final") {
                    return Err(Diagnostic::new(span, "unsupported class decorator"));
                }
            }
            let generic = self.accept(&Kind::LBracket);
            let mut parameters = Vec::new();
            if generic {
                loop {
                    let key = self.identifier("type parameter")?;
                    if parameters.contains(&key) || parameters.len() == 8 {
                        return Err(Diagnostic::new(span, "invalid generic parameter list"));
                    }
                    parameters.push(key);
                    if !self.accept(&Kind::Comma) {
                        break;
                    }
                }
                self.expect(&Kind::RBracket, "]")?;
                decorators.push("generic".into());
            }
            let mut mixins = Vec::new();
            let mut parent = None;
            if self.accept(&Kind::LParen) {
                loop {
                    let n = self.identifier("base class")?;
                    if n == "metaclass" && self.accept(&Kind::Equal) {
                        let hook = self.identifier("metaclass")?;
                        decorators.push(format!("meta:{hook}"));
                        break;
                    }
                    if parent.is_none() {
                        parent = Some(n);
                    } else {
                        mixins.push(n);
                    }
                    if !self.accept(&Kind::Comma) {
                        break;
                    }
                }
                self.expect(&Kind::RParen, ")")?;
            }
            let mut implements = Vec::new();
            if matches!(&self.current().kind,Kind::Name(n) if n=="implements") {
                self.advance();
                loop {
                    implements.push(self.identifier("interface name")?);
                    if !self.accept(&Kind::Comma) {
                        break;
                    }
                }
            }
            let saved = self.data_depth;
            if decorators.iter().any(|d| d == "dataclass") {
                self.data_depth = Some(self.block_depth + 1);
            }
            let mut body = self.suite()?;
            self.data_depth = saved;
            if decorators.iter().any(|d| d == "dataclass") {
                data::expand(&mut body, span)?;
            }
            data::overloads(&mut body)?;
            if generic {
                data::bind(&mut body, span, &parameters)?;
            }
            return Ok(Stmt {
                span,
                kind: StmtKind::Class {
                    variants: vec![],
                    interface,
                    implements,
                    name,
                    parent,
                    mixins,
                    modifiers: decorators,
                    body,
                },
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
            let Parameters {
                params,
                hints,
                defaults,
            } = self.signature(span)?;
            let body = self.suite()?;
            return Ok(Stmt {
                span,
                kind: StmtKind::Def {
                    decorators,
                    hints,
                    name,
                    params,
                    defaults,
                    body,
                },
            });
        } else if self.accept(&Kind::Yield) {
            StmtKind::Yield(if self.at(&Kind::Newline) {
                Expr {
                    span,
                    kind: ExprKind::Literal(Literal::None),
                }
            } else {
                self.expression(0)?
            })
        } else if self.accept(&Kind::Raise) {
            StmtKind::Raise(self.expression(0)?)
        } else if self.accept(&Kind::Return) {
            let value = if self.at(&Kind::Newline) {
                None
            } else {
                Some(self.expression(0)?)
            };
            StmtKind::Return(value)
        } else if self.accept(&Kind::For) {
            let mut names = self.bindings()?;
            self.expect(&Kind::In, "'in'")?;
            let iterable = self.expression(0)?;
            let mut body = self.suite()?;
            let name = if names.len() == 1 {
                names.pop().unwrap()
            } else {
                let temp = format!("$row{}:{}", span.line, span.column);
                body.insert(
                    0,
                    Stmt {
                        span,
                        kind: StmtKind::Unpack(
                            names,
                            Expr {
                                span,
                                kind: ExprKind::Name(temp.clone()),
                            },
                        ),
                    },
                );
                temp
            };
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
            let mut hint = None;
            if self.accept(&Kind::Colon) {
                if !matches!(target.kind, ExprKind::Name(_)) {
                    return Err(Diagnostic::new(span, "annotation requires a name"));
                }
                let ty = self.annotation()?;
                if self.data_depth == Some(self.block_depth) && self.accept(&Kind::Newline) {
                    let ExprKind::Name(name) = target.kind else {
                        unreachable!()
                    };
                    return Ok(Stmt {
                        span,
                        kind: StmtKind::Typed(name, ty, None),
                    });
                }
                hint = Some(ty);
                if !self.at(&Kind::Equal) {
                    return Err(Diagnostic::new(span, "annotation requires a value"));
                }
            }
            let update = match self.current().kind {
                Kind::PlusEq => Some(Binary::Add),
                Kind::MinusEq => Some(Binary::Sub),
                Kind::StarEq => Some(Binary::Mul),
                _ => None,
            };
            if let Some(op) = update {
                self.advance();
                if !matches!(
                    target.kind,
                    ExprKind::Name(_) | ExprKind::Attr(..) | ExprKind::Index(..)
                ) {
                    return Err(Diagnostic::new(span, "invalid update target"));
                }
                StmtKind::Update(Box::new(target), op, Box::new(self.expression(0)?))
            } else if self.accept(&Kind::Equal) {
                let value = self.expression(0)?;
                match target.kind {
                    ExprKind::Name(name) => {
                        if let Some(t) = hint {
                            StmtKind::Typed(name, t, Some(value))
                        } else {
                            StmtKind::Assign(name, value)
                        }
                    }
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

impl Parser {
    fn interpolation(&mut self, text: &str, span: Span) -> Result<Expr, Diagnostic> {
        let mut chars = text.chars().peekable();
        let mut parts = Vec::new();
        let mut literal = String::new();
        while let Some(c) = chars.next() {
            if (c == '{' || c == '}') && chars.peek() == Some(&c) {
                chars.next();
                literal.push(c);
                continue;
            }
            if c == '}' {
                return Err(Diagnostic::new(span, "unmatched } in f-string"));
            }
            if c != '{' {
                literal.push(c);
                continue;
            }
            if !literal.is_empty() {
                parts.push(Expr {
                    span,
                    kind: ExprKind::Literal(Literal::Str(std::mem::take(&mut literal))),
                });
            }
            let mut field = String::new();
            loop {
                match chars.next() {
                    Some('}') => break,
                    Some(ch) => field.push(ch),
                    None => return Err(Diagnostic::new(span, "unterminated f-string field")),
                }
            }
            // Nested format specifications and multiline fields are intentionally unsupported.
            if field.trim().is_empty() || field.contains(['{', '\n']) {
                return Err(Diagnostic::new(span, "invalid f-string field"));
            }
            let mut tokens = lex(field.trim()).map_err(|e| Diagnostic::new(span, e.message))?;
            for token in &mut tokens {
                if matches!(token.kind, Kind::FString(_)) {
                    return Err(Diagnostic::new(span, "nested f-string"));
                }
                token.span = span;
            }
            let mut parser = Parser {
                tokens,
                pos: 0,
                expr_depth: self.expr_depth,
                expr_nodes: self.expr_nodes,
                block_depth: self.block_depth,
                data_depth: None,
            };
            let mut field = parser.expression(0)?;
            if parser.accept(&Kind::Colon) {
                parser.expect(&Kind::Dot, "fixed precision .Nf")?;
                let Kind::Int(n) = parser.advance().kind else {
                    return Err(Diagnostic::new(span, "expected precision"));
                };
                if n > 18 || parser.identifier("format f")? != "f" {
                    return Err(Diagnostic::new(span, "expected .0f through .18f"));
                }
                field = Expr {
                    span,
                    kind: ExprKind::Fixed(Box::new(field), n as u8),
                };
            }
            parts.push(field);
            parser.expect(&Kind::Newline, "end of f-string field")?;
            self.expr_nodes = parser.expr_nodes;
        }
        if !literal.is_empty() {
            parts.push(Expr {
                span,
                kind: ExprKind::Literal(Literal::Str(literal)),
            });
        }
        Ok(Expr {
            span,
            kind: ExprKind::Format(parts),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_syntax() {
        assert!(parse("if True:\nprint(1)").is_err());
        assert!(parse("print(1 +)").is_err());
        assert!(parse("print(1 < 2 < 3)").is_ok());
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
