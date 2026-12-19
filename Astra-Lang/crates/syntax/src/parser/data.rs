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
        if params.contains(&name) || name.starts_with("__") || name == "to_record" {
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
