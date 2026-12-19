use super::*;

// Names read from the enclosing local scope are captured at creation time.
pub(super) fn reads(expr: &Expr, name: &str) -> bool {
    use ExprKind::*;
    let has = |e: &Expr| reads(e, name);
    match &expr.kind {
        Name(n) => n == name,
        Literal(_) => false,
        Chain(x, rest) => has(x) || rest.iter().any(|(_, e)| has(e)),
        Fixed(x, _) | Unary(_, x) | Attr(x, _) => has(x),
        Index(x, y) | Binary(_, x, y) => has(x) || has(y),
        Lambda(params, body) => !params.iter().any(|n| n == name) && has(body),
        Comprehension {
            source,
            names: n,
            item,
            filter,
        } => {
            has(source)
                || (!n.iter().any(|v| v == name)
                    && (has(item) || filter.as_deref().is_some_and(has)))
        }
        List(items) | Format(items) => items.iter().any(has),
        Slice(x, parts) => has(x) || parts.iter().any(has),
        Call(callee, args, _) => has(callee) || args.iter().any(has),
        Dict(items) => items.iter().any(|(a, b)| has(a) || has(b)),
    }
}
impl Compiler {
    pub(super) fn anonymous(
        &mut self,
        params: &[String],
        body: &Expr,
        iteration: Option<(&[String], Option<&Expr>)>,
    ) {
        let span = body.span;
        let mut scope = LocalScope::default();
        for n in params {
            scope.add(n);
        }
        let mut captures = 0;
        if let Some(outer) = &self.locals {
            for (slot, n) in outer.names.iter().enumerate() {
                if scope.slots.contains_key(n)
                    || iteration.is_some_and(|(target, _)| target.contains(n))
                {
                    continue;
                }
                if reads(body, n)
                    || iteration
                        .and_then(|(_, test)| test)
                        .is_some_and(|cond| reads(cond, n))
                {
                    scope.add(n);
                    captures += 1;
                    self.program.code.push(Instruction {
                        op: Op::LoadLocal(slot),
                        location: Location {
                            line: span.line,
                            column: span.column,
                        },
                    });
                }
            }
        }
        if let Some((names, _)) = iteration {
            for n in names {
                scope.add(n);
            }
            if names.len() > 1 {
                scope.add("$row");
            }
        }
        let outer = self.locals.replace(scope);
        let outer_types = std::mem::take(&mut self.types);
        let previous = std::mem::take(&mut self.program.code);
        let base = self.base_class.take();
        if let Some((names, test)) = iteration {
            let target = if names.len() == 1 { &names[0] } else { "$row" };
            self.emit(Op::BuildList(0), span);
            self.emit(Op::LoadLocal(0), span);
            self.emit(Op::GetIter, span);
            let head = self.emit(
                Op::ForLocal(self.local_slot(target).expect("iteration slot"), 0),
                span,
            );
            if names.len() > 1 {
                self.emit(Op::LoadLocal(self.local_slot(target).unwrap()), span);
                self.unpack(names, span);
            }
            let skip = test.map(|cond| {
                self.expression(cond);
                let j = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                j
            });
            self.expression(body);
            self.emit(Op::ListPush, span);
            self.emit(Op::Jump(head), span);
            if let Some(j) = skip {
                self.patch(j);
                self.emit(Op::Pop, span);
                self.emit(Op::Jump(head), span);
            }
            self.patch(head);
            self.emit(Op::Pop, span);
        } else {
            self.expression(body);
        }
        self.emit(Op::Return, span);
        self.base_class = base;
        self.types = outer_types;
        let code = std::mem::replace(&mut self.program.code, previous);
        let locals = std::mem::replace(&mut self.locals, outer)
            .expect("anonymous scope")
            .names;
        let id = self.program.functions.len();
        self.program.functions.push(Function {
            parameter_types: vec![],
            result_type: None,
            name: if iteration.is_some() {
                "<listcomp>"
            } else {
                "<lambda>"
            }
            .into(),
            locals,
            arity: params.len(),
            defaults: vec![],
            generator: false,
            code,
        });
        if captures == 0 {
            self.emit_constant(Value::Function(id), span);
        } else {
            self.emit(Op::Closure(id, captures), span);
        }
    }

    pub(super) fn update(&mut self, target: &Expr, op: Binary, rhs: &Expr) {
        let span = target.span;
        // Keep the evaluated receiver and index below the read-modify-write operands.
        let attr = match &target.kind {
            ExprKind::Name(_) => {
                self.expression(target);
                None
            }
            ExprKind::Attr(obj, n) => {
                self.expression(obj);
                self.emit(Op::Dup, span);
                let index = self.attribute(n);
                self.emit(Op::GetAttr(index), span);
                Some(index)
            }
            ExprKind::Index(obj, key) => {
                self.expression(obj);
                self.expression(key);
                self.emit(Op::DupPair, span);
                self.emit(Op::GetIndex, span);
                None
            }
            _ => unreachable!("parser checked update target"),
        };
        self.expression(rhs);
        self.emit(
            match op {
                Binary::Add => Op::Add,
                Binary::Sub => Op::Sub,
                Binary::Mul => Op::Mul,
                _ => unreachable!(),
            },
            span,
        );
        if let ExprKind::Name(n) = &target.kind {
            self.store_name(n, span);
        } else if let Some(index) = attr {
            self.emit(Op::Rotate2, span);
            self.emit(Op::StoreAttr(index), span);
        } else {
            self.emit(Op::Rotate3, span);
            self.emit(Op::StoreIndex, span);
        }
    }
}
