use super::errors::{Exception, Fault};
use astra_bytecode::{Op, Value};
use std::cmp::Ordering;

pub fn unary(op: Op, value: Value) -> Result<Value, Fault> {
    match (op, value) {
        (Op::Not, v) => Ok(Value::Bool(!v.truthy())),
        (Op::Pos, v @ (Value::Int(_) | Value::Float(_) | Value::Decimal(_))) => Ok(v),
        (Op::Neg, Value::Decimal(v)) => Ok(Value::Decimal(-v)),
        (Op::Neg, Value::Int(v)) => v.checked_neg().map(Value::Int).ok_or_else(overflow),
        (Op::Neg, Value::Float(v)) => finite(-v),
        (_, v) => Err(format!("invalid unary operation for {}", v.type_name()).into()),
    }
}
fn overflow() -> Fault {
    Fault::raised(Exception::Overflow, "integer overflow (i64)")
}
fn finite(v: f64) -> Result<Value, Fault> {
    if v.is_finite() {
        Ok(Value::Float(v))
    } else {
        Err(Fault::raised(
            Exception::Overflow,
            "non-finite floating-point result",
        ))
    }
}
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(v) => Some(*v as f64),
        Value::Float(v) => Some(*v),
        _ => None,
    }
}
// Preserve exact ordering for mixed integer and floating values even above 2^53.
fn compare_int_float(i: i64, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    if f >= 9223372036854775808.0 {
        return Some(Ordering::Less);
    }
    if f < -9223372036854775808.0 {
        return Some(Ordering::Greater);
    }
    let truncated = f as i64;
    match i.cmp(&truncated) {
        Ordering::Equal if f.fract() > 0.0 => Some(Ordering::Less),
        Ordering::Equal if f.fract() < 0.0 => Some(Ordering::Greater),
        ord => Some(ord),
    }
}
fn decimal(v: &Value) -> Option<rust_decimal::Decimal> {
    match v {
        Value::Int(n) => Some((*n).into()),
        Value::Decimal(d) => Some(*d),
        _ => None,
    }
}
/// An integer compares with both numeric families, but cannot bridge them.
#[derive(Default)]
pub(crate) struct ComparisonDomain {
    float: bool,
    decimal: bool,
}

impl ComparisonDomain {
    pub(crate) fn accept(&mut self, value: &Value) -> bool {
        self.float |= matches!(value, Value::Float(_));
        self.decimal |= matches!(value, Value::Decimal(_));
        !(self.float && self.decimal)
    }
}

pub(crate) fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Decimal(_), _) | (_, Value::Decimal(_)) => Some(decimal(a)?.cmp(&decimal(b)?)),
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
pub fn binary(op: Op, a: Value, b: Value) -> Result<Value, Fault> {
    let bad = || {
        format!(
            "operation {op:?} is not supported for {} and {}",
            a.type_name(),
            b.type_name()
        )
    };
    match op {
        Op::Eq | Op::Ne => {
            let equal = equal(&a, &b);
            return Ok(Value::Bool(if op == Op::Eq { equal } else { !equal }));
        }
        Op::Lt | Op::Le | Op::Gt | Op::Ge => {
            let ord = compare(&a, &b).ok_or_else(bad)?;
            return Ok(Value::Bool(match op {
                Op::Lt => ord == Ordering::Less,
                Op::Le => ord != Ordering::Greater,
                Op::Gt => ord == Ordering::Greater,
                Op::Ge => ord != Ordering::Less,
                _ => unreachable!(),
            }));
        }
        _ => {}
    }
    if matches!(a, Value::Decimal(_)) || matches!(b, Value::Decimal(_)) {
        let (x, y) = (decimal(&a).ok_or_else(bad)?, decimal(&b).ok_or_else(bad)?);
        return match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            Op::Div if y.is_zero() => return Err(Fault::division()),
            Op::Div => x.checked_div(y),
            _ => return Err(bad().into()),
        }
        .map(Value::Decimal)
        .ok_or_else(|| Fault::raised(Exception::Overflow, "decimal overflow"));
    }
    if let (Value::Str(a), Value::Str(b)) = (&a, &b) {
        if op == Op::Add {
            if a.len().saturating_add(b.len()) > 8 * 1024 * 1024 {
                return Err("string exceeds 8 MiB".to_owned().into());
            }
            return Ok(Value::Str(format!("{a}{b}")));
        }
    }
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        let checked = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            Op::Pow if y >= 0 => match x {
                0 if y > 0 => Some(0),
                1 => Some(1),
                -1 => Some(if y % 2 == 0 { 1 } else { -1 }),
                _ => u32::try_from(y).ok().and_then(|n| x.checked_pow(n)),
            },
            Op::Pow if x == 0 => return Err(Fault::division()),
            Op::Pow => {
                let v = (x.unsigned_abs() as f64).powf(y as f64);
                return finite(if x < 0 && y % 2 != 0 { -v } else { v });
            }
            Op::FloorDiv | Op::Mod => {
                if y == 0 {
                    return Err(Fault::division());
                }
                if x == i64::MIN && y == -1 {
                    if op == Op::Mod {
                        return Ok(Value::Int(0));
                    }
                    return Err(overflow());
                }
                let q = x / y;
                let r = x % y;
                let adjust = r != 0 && (r < 0) != (y < 0);
                if op == Op::FloorDiv {
                    Some(if adjust { q - 1 } else { q })
                } else {
                    Some(if adjust { r + y } else { r })
                }
            }
            Op::Div => {
                if y == 0 {
                    return Err(Fault::division());
                }
                return finite(x as f64 / y as f64);
            }
            _ => return Err(bad().into()),
        };
        return checked.map(Value::Int).ok_or_else(overflow);
    }
    let (x, y) = match (number(&a), number(&b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(bad().into()),
    };
    if matches!(op, Op::Div | Op::FloorDiv | Op::Mod) && y == 0.0 {
        return Err(Fault::division());
    }
    finite(match op {
        Op::Add => x + y,
        Op::Sub => x - y,
        Op::Mul => x * y,
        Op::Pow if x == 0.0 && y < 0.0 => return Err(Fault::division()),
        Op::Pow => x.powf(y),
        Op::Div => x / y,
        Op::FloorDiv => (x / y).floor(),
        Op::Mod => {
            let r = x % y;
            if r != 0.0 && r.is_sign_negative() != y.is_sign_negative() {
                r + y
            } else {
                r
            }
        }
        _ => return Err(bad().into()),
    })
}
