//! Optional gradual typing. Prove simple mismatches here and guard dynamic values in the VM.
use super::*;

#[derive(Default)]
pub(super) struct Scope {
    pub declared: HashMap<String, String>,
    pub inferred: HashMap<String, &'static str>,
    pub result: Option<String>,
}
type Facts = HashMap<String, &'static str>;

/// Each arm starts without assumptions. Keep only facts re-established by
/// every arm, and move the first map instead of cloning the enclosing scope.
#[derive(Default)]
pub(super) struct Branches(Option<Facts>);

impl Branches {
    pub fn finish_arm(&mut self, scope: &mut Scope) {
        let facts = std::mem::take(&mut scope.inferred);
        if let Some(common) = &mut self.0 {
            common.retain(|name, ty| facts.get(name) == Some(ty));
        } else {
            self.0 = Some(facts);
        }
    }

    pub fn join(self, scope: &mut Scope) {
        scope.inferred = self.0.unwrap_or_default();
    }
}

fn primitive(t: &str) -> Option<&'static str> {
    const TYPES: &[&str] = &[
        "None", "int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "range",
        "function",
    ];
    TYPES.iter().copied().find(|&name| name == t)
}

fn literal_type(lit: &Literal) -> &'static str {
    match lit {
        Literal::None => "None",
        Literal::Bool(_) => "bool",
        Literal::Int(_) => "int",
        Literal::Float(_) => "float",
        Literal::Str(_) => "str",
    }
}
impl Scope {
    pub fn declare(&mut self, n: &str, t: &str, span: Span) -> Result<(), Diagnostic> {
        if self
            .declared
            .insert(n.to_owned(), t.to_owned())
            .is_some_and(|old| old != t)
        {
            return Err(Diagnostic::new(
                span,
                format!("conflicting annotations for {n}"),
            ));
        }
        Ok(())
    }
    pub fn parameter(
        &mut self,
        name: &str,
        ty: &str,
        default: Option<&Literal>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.declare(name, ty, span)?;
        if let Some(t) = primitive(ty) {
            if let Some(value) = default {
                let actual = literal_type(value);
                if actual != t {
                    return Err(Diagnostic::new(
                        span,
                        format!("default for {name}: expected {t}, inferred {actual}"),
                    ));
                }
            }
            self.inferred.insert(name.to_owned(), t);
        }
        Ok(())
    }
    fn infer(&self, e: &Expr) -> Option<&'static str> {
        use ExprKind as E;
        Some(match &e.kind {
            E::Literal(v) => literal_type(v),
            E::Format(_) => "str",
            E::List(_) | E::Comprehension { .. } => "list",
            E::Dict(_) => "dict",
            E::Lambda(..) => "function",
            E::Name(n) => return self.inferred.get(n).copied(),
            E::Unary(Unary::Not, _) => "bool",
            E::Unary(_, v) => return self.infer(v).filter(|t| matches!(*t, "int" | "float")),
            E::Binary(op, a, b) => match op {
                Binary::Eq
                | Binary::Ne
                | Binary::Gt
                | Binary::Lt
                | Binary::Ge
                | Binary::Le
                | Binary::In
                | Binary::NotIn => "bool",
                Binary::Add | Binary::Sub | Binary::Mul | Binary::Div => {
                    match (self.infer(a)?, self.infer(b)?) {
                        ("int", "int") if *op != Binary::Div => "int",
                        ("int" | "float", "int" | "float") => "float",
                        ("str", "str") if *op == Binary::Add => "str",
                        _ => return None,
                    }
                }
                _ => return None,
            },
            _ => return None,
        })
    }
    fn compare(
        expected: Option<&String>,
        actual: Option<&str>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if let (Some(t), Some(v)) = (expected, actual) {
            if primitive(t).is_some() && t != v {
                return Err(Diagnostic::new(span, format!("expected {t}, inferred {v}")));
            }
        }
        Ok(())
    }
    pub fn assign(&mut self, n: &str, e: &Expr) -> Result<(), Diagnostic> {
        let t = self.infer(e);
        Self::compare(self.declared.get(n), t, e.span)?;
        if let Some(t) = t {
            self.inferred.insert(n.to_owned(), t);
        } else {
            self.inferred.remove(n);
        }
        Ok(())
    }
    pub fn check_return(&self, e: Option<&Expr>, span: Span) -> Result<(), Diagnostic> {
        Self::compare(
            self.result.as_ref(),
            e.map_or(Some("None"), |v| self.infer(v)),
            span,
        )
    }
}
impl Compiler {
    fn guard(&mut self, t: String, span: Span) {
        if t == "Any" {
            return;
        }
        let t = if primitive(&t).is_none() {
            self.namespace
                .as_ref()
                .map(|ns| format!("{ns}::{t}"))
                .unwrap_or(t)
        } else {
            t
        };
        let k = self.string_constant(&t);
        self.emit(Op::CheckType(k), span);
    }
    pub fn guard_name(&mut self, n: &str, span: Span) {
        if let Some(t) = self.types.declared.get(n) {
            self.guard(t.clone(), span);
        }
    }
    pub fn guard_result(&mut self, span: Span) {
        if let Some(t) = self.types.result.clone() {
            self.guard(t, span);
        }
    }
}
