//! Independent implementations of Astra's Python-inspired native modules.
//! No host I/O, unsafe code, or third-party crates; VM owns the collection heap.
pub mod json;
use astra_bytecode::{NativeFunction as F, Value};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const MAX_SEQUENCE_ITEMS: usize = 100_000;
const I64_UPPER: f64 = 9223372036854775808.0;
const I64_LOWER: f64 = -9223372036854775808.0;

#[derive(Default)]
pub struct State {
    random: u64,
    clock: Option<Instant>,
}
impl State {
    pub fn seed(&mut self, value: i64) {
        self.random = value as u64;
    }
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
        if count == 0 || count > (1u128 << 64) {
            return Err("empty or invalid random range".into());
        }
        let limit = (1u128 << 64) - ((1u128 << 64) % count);
        // Cap retries to bound native work (probability of 128 rejections <= 2^-128).
        for _ in 0..128 {
            let v = u128::from(self.word());
            if v < limit {
                return Ok((v % count) as u64);
            }
        }
        Err("random sampling retry limit".into())
    }
    pub fn index(&mut self, length: usize) -> Result<usize, String> {
        self.below(length as u128).map(|i| i as usize)
    }
}
// Keep the scalar conversion inside tight VM loops even with one codegen unit.
#[inline(always)]
pub fn number(value: &Value) -> Result<f64, String> {
    let v = match value {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        _ => return Err("expected a real number (int or float)".into()),
    };
    if !v.is_finite() {
        return Err("expected a finite number".into());
    }
    Ok(v)
}
fn int(value: &Value) -> Result<i64, String> {
    if let Value::Int(i) = value {
        Ok(*i)
    } else {
        Err("expected an integer".into())
    }
}
fn finite(v: f64) -> Result<Value, String> {
    if v.is_finite() {
        Ok(Value::Float(v))
    } else {
        Err("math domain error or non-finite result".into())
    }
}
fn checked_integer(value: i128) -> Result<Value, String> {
    i64::try_from(value)
        .map(Value::Int)
        .map_err(|_| "integer overflow (i64)".into())
}
fn float_integer(v: f64) -> Result<Value, String> {
    if v.is_finite() && (I64_LOWER..I64_UPPER).contains(&v) {
        Ok(Value::Int(v as i64))
    } else {
        Err("integer overflow (i64)".into())
    }
}
fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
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
    if step == 0 {
        return Err("randrange step must not be zero".into());
    }
    let distance = if step > 0 { stop - start } else { start - stop };
    if distance <= 0 {
        return Err("empty random range".into());
    }
    let count = (distance + step.abs() - 1) / step.abs();
    let index = i128::from(state.below(count as u128)?);
    checked_integer(start + index * step)
}

pub fn scalar(function: F, args: &[Value], state: &mut State) -> Result<Value, String> {
    use F::*;
    let arity = || format!("{}: invalid argument count", function.name());
    let one = || {
        if let [v] = args {
            number(v)
        } else {
            Err(arity())
        }
    };
    let two = || {
        if let [a, b] = args {
            Ok((number(a)?, number(b)?))
        } else {
            Err(arity())
        }
    };
    match function {
        Seed => {
            if let [v] = args {
                state.seed(int(v)?);
                Ok(Value::None)
            } else {
                Err(arity())
            }
        }
        Random => {
            if args.is_empty() {
                Ok(Value::Float(state.unit()))
            } else {
                Err(arity())
            }
        }
        Randint => {
            if let [a, b] = args {
                let a = i128::from(int(a)?);
                let b = i128::from(int(b)?);
                if b < a {
                    return Err("empty random range".into());
                }
                checked_integer(a + i128::from(state.below((b - a + 1) as u128)?))
            } else {
                Err(arity())
            }
        }
        Randrange => random_range(state, args),
        Uniform => {
            let (a, b) = two()?;
            let t = state.unit();
            finite(a * (1.0 - t) + b * t)
        }
        Time => {
            if !args.is_empty() {
                return Err(arity());
            }
            let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(d) => d.as_secs_f64(),
                Err(e) => -e.duration().as_secs_f64(),
            };
            finite(seconds)
        }
        Monotonic | PerfCounter => {
            if !args.is_empty() {
                return Err(arity());
            }
            let origin = state.clock.get_or_insert_with(Instant::now);
            finite(origin.elapsed().as_secs_f64())
        }
        Copysign | Fmod => {
            let (x, y) = two()?;
            finite(if function == Copysign {
                x.copysign(y)
            } else {
                x % y
            })
        }
        Factorial => {
            let [v] = args else {
                return Err(arity());
            };
            let n = int(v)?;
            if n < 0 {
                return Err("factorial domain error".into());
            }
            if n > 20 {
                return Err("factorial integer overflow (i64)".into());
            }
            Ok(Value::Int((1..=n).product()))
        }
        Gcd | Lcm => {
            let [x, y] = args else {
                return Err(arity());
            };
            let a = i128::from(int(x)?);
            let b = i128::from(int(y)?);
            let d = gcd(a, b);
            if function == Gcd {
                checked_integer(d)
            } else if d == 0 {
                Ok(Value::Int(0))
            } else {
                checked_integer((a / d * b).abs())
            }
        }
        Isqrt => {
            let [v] = args else {
                return Err(arity());
            };
            let n = int(v)?;
            if n < 0 {
                return Err("isqrt domain error".into());
            }
            let (mut low, mut high) = (0i64, 3037000500i64);
            while low < high {
                let middle = low + (high - low + 1) / 2;
                if i128::from(middle) * i128::from(middle) <= i128::from(n) {
                    low = middle;
                } else {
                    high = middle - 1;
                }
            }
            Ok(Value::Int(low))
        }
        Ceil | Floor | Trunc => {
            if let [Value::Int(v)] = args {
                return Ok(Value::Int(*v));
            }
            let x = one()?;
            float_integer(match function {
                Ceil => x.ceil(),
                Floor => x.floor(),
                _ => x.trunc(),
            })
        }
        Isfinite => {
            one()?;
            Ok(Value::Bool(true))
        }
        Isclose => {
            if !(2..=4).contains(&args.len()) {
                return Err(arity());
            }
            let a = number(&args[0])?;
            let b = number(&args[1])?;
            let rel = if args.len() > 2 {
                number(&args[2])?
            } else {
                1e-9
            };
            let abs = if args.len() > 3 {
                number(&args[3])?
            } else {
                0.0
            };
            if rel < 0.0 || abs < 0.0 {
                return Err("isclose tolerances must be nonnegative".into());
            }
            let distance = (a - b).abs();
            let scale = a.abs().max(b.abs());
            // Divide rather than multiply to avoid treating infinity <= infinity as true.
            let relative = if scale == 0.0 {
                0.0
            } else if distance.is_finite() {
                distance / scale
            } else {
                (a / scale - b / scale).abs()
            };
            Ok(Value::Bool(distance <= abs || relative <= rel))
        }
        Pow | Atan2 | Hypot => {
            let (a, b) = two()?;
            finite(match function {
                Pow => a.powf(b),
                Atan2 => a.atan2(b),
                _ => a.hypot(b),
            })
        }
        Log => {
            let result = match args {
                [x] => number(x)?.ln(),
                [x, base] => {
                    let b = number(base)?;
                    if b <= 0.0 || b == 1.0 {
                        return Err("log base domain error".into());
                    }
                    number(x)?.ln() / b.ln()
                }
                _ => return Err(arity()),
            };
            finite(result)
        }
        Prod | MedianLow | MedianHigh | Fsum | Mean | Fmean | Median | Variance | Pvariance
        | Stdev | Pstdev | Choice | Shuffle | JsonLoads | JsonDumps => {
            Err("native sequence operation requires VM collection access".into())
        }
        f => {
            let x = one()?;
            finite(match f {
                Sqrt => x.sqrt(),
                Exp => x.exp(),
                Expm1 => x.exp_m1(),
                Log1p => x.ln_1p(),
                Log2 => x.log2(),
                Log10 => x.log10(),
                Sin => x.sin(),
                Cos => x.cos(),
                Tan => x.tan(),
                Asin => x.asin(),
                Acos => x.acos(),
                Atan => x.atan(),
                Sinh => x.sinh(),
                Cosh => x.cosh(),
                Tanh => x.tanh(),
                Degrees => x.to_degrees(),
                Radians => x.to_radians(),
                Fabs => x.abs(),
                _ => return Err("unsupported native function".into()),
            })
        }
    }
}

// Neumaier compensated sum. Extreme intermediate overflow is a diagnosed
// limitation of finite f64 rather than silently returning NaN/Infinity.
#[derive(Default)]
pub struct Compensated {
    sum: f64,
    correction: f64,
}
impl Compensated {
    #[inline]
    pub fn push(&mut self, v: f64) {
        let next = self.sum + v;
        self.correction += if self.sum.abs() >= v.abs() {
            (self.sum - next) + v
        } else {
            (v - next) + self.sum
        };
        self.sum = next;
    }
    pub fn finish(self) -> Result<Value, String> {
        finite(self.sum + self.correction)
    }
}
fn compensated(values: impl Iterator<Item = f64>) -> f64 {
    let mut acc = Compensated::default();
    for v in values {
        acc.push(v);
    }
    acc.sum + acc.correction
}
pub fn sequence(function: F, data: &mut [f64]) -> Result<Value, String> {
    use F::*;
    if data.len() > MAX_SEQUENCE_ITEMS {
        return Err("native sequence item limit exceeded".into());
    }
    if data.iter().any(|x| !x.is_finite()) {
        return Err("expected finite values".into());
    }
    if function == Fsum {
        return finite(compensated(data.iter().copied()));
    }
    if data.is_empty() {
        return Err("statistics requires nonempty data".into());
    }
    let n = data.len() as f64;
    let mean = || compensated(data.iter().map(|x| x / n));
    match function {
        Mean | Fmean => finite(mean()),
        Median | MedianLow | MedianHigh => {
            // Partition a private scratch slice, never the caller's collection.
            let middle = data.len() / 2;
            let even = data.len() % 2 == 0;
            let (left, upper, _) = data.select_nth_unstable_by(middle, f64::total_cmp);
            if !even || function == MedianHigh {
                return finite(*upper);
            }
            let lower = *left
                .iter()
                .max_by(|a, b| a.total_cmp(b))
                .ok_or("missing lower median")?;
            finite(if function == MedianLow {
                lower
            } else {
                lower / 2.0 + *upper / 2.0
            })
        }
        Variance | Pvariance | Stdev | Pstdev => {
            let sample = matches!(function, Variance | Stdev);
            if sample && data.len() < 2 {
                return Err("sample statistics requires at least two items".into());
            }
            let average = mean();
            let denominator = if sample { n - 1.0 } else { n };
            let value = compensated(data.iter().map(|x| {
                let d = (x - average) / denominator.sqrt();
                d * d
            }));
            finite(if matches!(function, Stdev | Pstdev) {
                value.sqrt()
            } else {
                value
            })
        }
        _ => Err("unsupported numeric sequence operation".into()),
    }
}
