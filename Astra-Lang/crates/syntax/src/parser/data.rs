use super::*;
use crate::Signature;

pub(super) fn expand(body: &mut Vec<Stmt>, span: Span) -> Result<(), Diagnostic> {
    let mut params = vec!["self".to_string()];
    let mut hints = Signature {
        params: vec![None],
        result: None,
    };
    let mut defaults = vec![];
    let mut init = vec![];
    let mut fields = vec![];
    let mut methods = vec![];
    let expr = |kind| Expr { span, kind };
    let receiver = || expr(ExprKind::Name("self".into()));
    for stmt in std::mem::take(body) {
        let StmtKind::Typed(name, ty, value) = stmt.kind else {
            methods.push(stmt);
            continue;
        };
        if params.contains(&name)
            || name.starts_with("__")
            || matches!(name.as_str(), "to_record" | "from_row")
        {
            return Err(Diagnostic::new(
                stmt.span,
                "duplicate or reserved data field",
            ));
        }
        match value {
            Some(Expr {
                kind: ExprKind::Literal(v),
                ..
            }) => defaults.push(v),
            None if defaults.is_empty() => {}
            _ => {
                return Err(Diagnostic::new(
                    stmt.span,
                    "expected trailing scalar defaults",
                ))
            }
        }
        params.push(name.clone());
        hints.params.push(Some(ty));
        fields.push((
            expr(ExprKind::Literal(Literal::Str(name.clone()))),
            expr(ExprKind::Attr(Box::new(receiver()), name.clone())),
        ));
        init.push(Stmt {
            span: stmt.span,
            kind: StmtKind::SetAttr {
                object: receiver(),
                name: name.clone(),
                value: expr(ExprKind::Name(name)),
            },
        });
    }
    if init.is_empty() || init.len() > 128 {
        return Err(Diagnostic::new(span, "dataclass requires 1 to 128 fields"));
    }
    for stmt in &methods {
        if let StmtKind::Def { name, .. } = &stmt.kind {
            if params.contains(name) {
                return Err(Diagnostic::new(stmt.span, "method shadows data field"));
            }
        }
    }
    let args = (0..init.len())
        .map(|i| {
            expr(ExprKind::Index(
                Box::new(expr(ExprKind::Name("row".into()))),
                Box::new(expr(ExprKind::Literal(Literal::Int(i as i64)))),
            ))
        })
        .collect();
    let ctor = expr(ExprKind::Name("cls".into()));
    let call = expr(ExprKind::Call(Box::new(ctor), args, vec![]));
    body.push(Stmt {
        span,
        kind: StmtKind::Def {
            name: "from_row".into(),
            decorators: vec!["classmethod".into()],
            params: vec!["cls".into(), "row".into()],
            hints: Signature::default(),
            defaults: vec![],
            body: vec![Stmt {
                span,
                kind: StmtKind::Return(Some(call)),
            }],
        },
    });
    body.push(Stmt {
        span,
        kind: StmtKind::Def {
            name: "__init__".into(),
            decorators: vec![],
            params,
            hints,
            defaults,
            body: init,
        },
    });
    body.push(Stmt {
        span,
        kind: StmtKind::Def {
            name: "to_record".into(),
            decorators: vec![],
            params: vec!["self".into()],
            hints: Signature::default(),
            defaults: vec![],
            body: vec![Stmt {
                span,
                kind: StmtKind::Return(Some(expr(ExprKind::Dict(fields)))),
            }],
        },
    });
    body.extend(methods);
    Ok(())
}

pub(super) fn bind(body: &mut [Stmt], span: Span) -> Result<(), Diagnostic> {
    let mut bound = false;
    for stmt in body {
        if let StmtKind::Def {
            name,
            hints,
            decorators,
            ..
        } = &mut stmt.kind
        {
            for (i, hint) in hints.params.iter_mut().enumerate() {
                if hint.as_deref() == Some("T") {
                    if i == 0 || !decorators.is_empty() {
                        return Err(Diagnostic::new(span, "T requires an instance method"));
                    }
                    if name == "__init__" {
                        bound = true;
                    }
                    *hint = Some("$ClassT".into());
                }
            }
            if hints.result.as_deref() == Some("T") {
                if !decorators.is_empty() {
                    return Err(Diagnostic::new(span, "T requires an instance method"));
                }
                hints.result = Some("$ClassT".into());
            }
        }
    }
    if !bound {
        return Err(Diagnostic::new(span, "generic class needs T in __init__"));
    }
    Ok(())
}

pub(super) fn overloads(body: &mut Vec<Stmt>) -> Result<(), Diagnostic> {
    use std::collections::BTreeMap;
    let mut groups = BTreeMap::<String, (Span, Vec<String>, Vec<String>)>::new();
    for stmt in body.iter_mut() {
        let StmtKind::Def {
            name,
            params,
            hints,
            decorators,
            defaults,
            ..
        } = &mut stmt.kind
        else {
            continue;
        };
        if !matches!(decorators.as_slice(), [d] if d == "overload") {
            continue;
        }
        if params.len() < 2 || params.len() > 9 || !defaults.is_empty() || name.starts_with("__") {
            return Err(Diagnostic::new(stmt.span, "invalid overload signature"));
        }
        let (_, names, tests) = groups
            .entry(name.clone())
            .or_insert_with(|| (stmt.span, params.clone(), vec![]));
        if names != params {
            return Err(Diagnostic::new(
                stmt.span,
                "overloads need matching parameter names and arity",
            ));
        }
        let mut checks = vec![];
        for (n, hint) in params.iter().zip(&hints.params).skip(1) {
            let Some(t @ ("int" | "str" | "bool" | "float" | "list" | "dict" | "bytes")) =
                hint.as_deref()
            else {
                return Err(Diagnostic::new(
                    stmt.span,
                    "expected concrete overload type",
                ));
            };
            checks.push(format!("type_name({n}) == \"{t}\""));
        }
        let test = checks.join(" and ");
        if tests.contains(&test) || tests.len() >= 32 {
            return Err(Diagnostic::new(
                stmt.span,
                "duplicate or excessive overload",
            ));
        }
        *name = format!("__dispatch_{}_{}", name, tests.len());
        tests.push(test);
        decorators.clear();
    }
    for (name, (span, params, tests)) in groups {
        // Only lexer-validated identifiers and fixed type names enter this dispatcher.
        let mut src = format!("def {name}({}):\n", params.join(","));
        let args = params[1..].join(",");
        for (i, test) in tests.iter().enumerate() {
            let receiver = &params[0];
            src.push_str(&format!(
                "    if {test}:\n        return {receiver}.__dispatch_{name}_{i}({args})\n"
            ));
        }
        src.push_str("    raise TypeError(\"no matching overload\")\n");
        let mut dispatcher = parse(&src)?.remove(0);
        dispatcher.span = span;
        body.push(dispatcher);
    }
    Ok(())
}
