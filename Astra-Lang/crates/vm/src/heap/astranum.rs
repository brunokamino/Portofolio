//! Immutable rank-one and rank-two numeric buffers. Only the heap owns storage.
mod kernel;
use super::{index, operations, Heap, Object};
use crate::limits::Budget;
use crate::native::charge;
use astra_bytecode::{NativeFunction as F, Op, Value as V};
use astra_stdlib::MAX_SEQUENCE_ITEMS as LIMIT;
type Result<T> = std::result::Result<T, String>;
pub(crate) const MEMORY: &str = "AstraNum array byte limit exceeded";
const SIZE: &str = "invalid AstraNum dimensions";
const NUM: &str = "AstraNum expects finite int or float values";
const OVERFLOW: &str = "integer overflow (i64)";
const FINITE: &str = "nonfinite AstraNum result";

#[derive(Clone, Copy)]
struct Shape {
    rows: usize,
    cols: usize,
    matrix: bool,
}
impl Shape {
    fn len(self) -> usize {
        self.rows * self.cols
    }
    fn validate(self) -> Result<usize> {
        if self.rows > LIMIT || self.cols > LIMIT {
            return Err(SIZE.into());
        }
        self.rows
            .checked_mul(self.cols)
            .and_then(|n| n.checked_mul(8))
            .ok_or_else(|| SIZE.into())
    }
}
enum Data {
    Int(Vec<i64>),
    Float(Vec<f64>),
}
pub(super) struct Array {
    shape: Shape,
    data: Data,
}
impl Array {
    pub(super) fn capacity_bytes(&self) -> usize {
        match &self.data {
            Data::Int(v) => v.capacity() * 8,
            Data::Float(v) => v.capacity() * 8,
        }
    }
    pub(super) fn bytes(&self) -> usize {
        self.shape.len() * 8
    }
    fn put(&mut self, i: usize, x: V) -> Result<()> {
        match (&mut self.data, x) {
            (Data::Int(v), V::Int(n)) => v[i] = n,
            (Data::Float(v), V::Int(n)) => v[i] = n as f64,
            (Data::Float(v), V::Float(n)) if n.is_finite() => v[i] = n,
            _ => return Err(NUM.into()),
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct View<'a> {
    shape: Shape,
    data: &'a Data,
    rs: usize,
    cs: usize,
}
impl View<'_> {
    fn get(self, i: usize, j: usize) -> V {
        let k = i * self.rs + j * self.cs;
        match self.data {
            Data::Int(x) => V::Int(x[k]),
            Data::Float(x) => V::Float(x[k]),
        }
    }
    fn float(self) -> bool {
        matches!(self.data, Data::Float(_))
    }
}
fn number(v: &V) -> Result<bool> {
    match v {
        V::Int(_) => Ok(false),
        V::Float(x) if x.is_finite() => Ok(true),
        _ => Err(NUM.into()),
    }
}
fn dim(a: usize, b: usize) -> Result<usize> {
    if a == b || b == 1 {
        Ok(a)
    } else if a == 1 {
        Ok(b)
    } else {
        Err("incompatible broadcast dimensions".into())
    }
}
fn buffer<T: Default + Clone>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| "AstraNum allocation failed")?;
    v.resize(n, T::default());
    Ok(v)
}
// Separate dispatch from the dense loop so LLVM can vectorize independent
// lanes. Keep reduction order, signed zeros and overflow checks unchanged.
#[inline]
fn all_finite(values: &[f64]) -> bool {
    // A reduction with no early exit lets LLVM check several lanes at once.
    values.iter().fold(true, |ok, x| ok & x.is_finite())
}

#[inline(never)]
fn dense_float(op: Op, a: &[f64], b: &[f64], dst: &mut [f64]) -> Result<()> {
    if dst.len() >= 262144 {
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        if workers > 1 {
            let width = dst.len().div_ceil(workers);
            return std::thread::scope(|scope| {
                let mut jobs = Vec::new();
                for ((part, x), y) in dst
                    .chunks_mut(width)
                    .zip(a.chunks(width))
                    .zip(b.chunks(width))
                {
                    jobs.push(
                        std::thread::Builder::new()
                            .spawn_scoped(scope, move || lanes(op, x, y, part))
                            .map_err(|_| "AstraNum worker unavailable")?,
                    );
                }
                for job in jobs {
                    job.join().map_err(|_| "AstraNum worker failed")??;
                }
                Ok(())
            });
        }
    }
    lanes(op, a, b, dst)
}

fn lanes(op: Op, a: &[f64], b: &[f64], dst: &mut [f64]) -> Result<()> {
    #[cfg(target_arch = "x86_64")]
    let offset = if dst.len() >= 256 && std::is_x86_feature_detected!("avx") {
        // SAFETY: AVX was detected at runtime. The slices are disjoint from dst.
        unsafe { vector(op, a, b, dst)? }
    } else {
        0
    };
    #[cfg(not(target_arch = "x86_64"))]
    let offset = 0;
    let pairs = dst[offset..].iter_mut().zip(&a[offset..]).zip(&b[offset..]);
    match op {
        Op::Add => pairs.for_each(|((d, x), y)| *d = x + y),
        Op::Sub => pairs.for_each(|((d, x), y)| *d = x - y),
        Op::Mul => pairs.for_each(|((d, x), y)| *d = x * y),
        _ => unreachable!(),
    }
    if !all_finite(&dst[offset..]) {
        return Err("non-finite floating-point result".into());
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn vector(op: Op, a: &[f64], b: &[f64], dst: &mut [f64]) -> Result<usize> {
    use std::arch::x86_64::*;
    let n = a.len().min(b.len()).min(dst.len()) / 4 * 4;
    let mut invalid = _mm256_setzero_pd();
    let limit = _mm256_set1_pd(f64::MAX);
    let sign = _mm256_set1_pd(-0.0);
    for i in (0..n).step_by(4) {
        // SAFETY: i..i+4 is in bounds in all slices. No alignment required.
        unsafe {
            let x = _mm256_loadu_pd(a.as_ptr().add(i));
            let y = _mm256_loadu_pd(b.as_ptr().add(i));
            let z = match op {
                Op::Add => _mm256_add_pd(x, y),
                Op::Sub => _mm256_sub_pd(x, y),
                Op::Mul => _mm256_mul_pd(x, y),
                _ => unreachable!(),
            };
            // Unordered or greater than MAX covers NaN and both infinities.
            let abs = _mm256_andnot_pd(sign, z);
            invalid = _mm256_or_pd(invalid, _mm256_cmp_pd::<_CMP_NLE_UQ>(abs, limit));
            _mm256_storeu_pd(dst.as_mut_ptr().add(i), z);
        }
    }
    if _mm256_movemask_pd(invalid) != 0 {
        return Err("non-finite floating-point result".into());
    }
    Ok(n)
}

fn contiguous(view: View<'_>, s: Shape) -> bool {
    view.shape.rows == s.rows && view.shape.cols == s.cols && view.cs == 1 && view.rs == s.cols
}

impl Heap {
    fn view(&self, v: &V) -> Result<View<'_>> {
        let V::Array(id, t) = v else {
            return Err("expected AstraNum array".into());
        };
        let Some(Some(Object::Array(a))) = self.objects.get(*id) else {
            return Err("invalid array handle".into());
        };
        let mut shape = a.shape;
        let (mut rs, mut cs) = (shape.cols, 1);
        if *t && shape.matrix {
            std::mem::swap(&mut shape.rows, &mut shape.cols);
            std::mem::swap(&mut rs, &mut cs);
        }
        Ok(View {
            shape,
            data: &a.data,
            rs,
            cs,
        })
    }
    pub(super) fn array_len(&self, v: &V) -> Result<usize> {
        let s = self.view(v)?.shape;
        Ok(if s.matrix { s.rows } else { s.cols })
    }
    fn check_array_size(&self, s: Shape, budget: &mut Budget) -> Result<()> {
        if s.validate()? > self.array_limit.saturating_sub(self.stats.array_bytes) {
            return Err(budget.fail(crate::limits::Trap::ArrayMemory, MEMORY));
        }
        Ok(())
    }
    fn reserve_array(&self, s: Shape, float: bool, budget: &mut Budget) -> Result<Array> {
        self.check_array_size(s, budget)?;
        charge(budget, s.len())?;
        // Reuse only a matching, fully cleared allocation. The reservation
        // and step checks above also apply on a cache hit.
        if let Some(mut spare) = self.spare_array.lock().expect("private heap").take() {
            if spare.capacity_bytes() >= s.len() * 8
                && spare.capacity_bytes() <= s.len() * 16
                && matches!(spare.data, Data::Float(_)) == float
            {
                match &mut spare.data {
                    Data::Float(v) => {
                        v.clear();
                        v.resize(s.len(), 0.0);
                    }
                    Data::Int(v) => {
                        v.clear();
                        v.resize(s.len(), 0);
                    }
                }
                spare.shape = s;
                return Ok(spare);
            }
        }
        let data = if float {
            Data::Float(buffer(s.len())?)
        } else {
            Data::Int(buffer(s.len())?)
        };
        Ok(Array { shape: s, data })
    }
    fn store_array(&mut self, a: Array) -> V {
        self.stats.array_bytes += a.bytes();
        self.stats.peak_array_bytes = self.stats.peak_array_bytes.max(self.stats.array_bytes);
        V::Array(self.allocate(Object::Array(a)), false)
    }
    fn copy_values(&self, id: usize, budget: &mut Budget) -> Result<Array> {
        let items = self.list(id)?;
        let matrix = matches!(items.first(), Some(V::List(_)));
        let shape = if let Some(V::List(first)) = items.first() {
            Shape {
                rows: items.len(),
                cols: self.list(*first)?.len(),
                matrix,
            }
        } else {
            Shape {
                rows: 1,
                cols: items.len(),
                matrix,
            }
        };
        self.check_array_size(shape, budget)?;
        charge(budget, shape.rows + shape.len())?;
        let row = |i: usize| -> Result<&[V]> {
            if !matrix {
                return Ok(items);
            }
            let V::List(k) = items[i] else {
                return Err("expected rectangular matrix".into());
            };
            let values = self.list(k)?;
            if values.len() != shape.cols {
                return Err("expected rectangular matrix".into());
            }
            Ok(values)
        };
        let mut float = false;
        for i in 0..shape.rows {
            for v in row(i)? {
                float |= number(v)?;
            }
        }
        let mut out = self.reserve_array(shape, float, budget)?;
        for i in 0..shape.rows {
            for (j, v) in row(i)?.iter().enumerate() {
                out.put(i * shape.cols + j, v.clone())?;
            }
        }
        Ok(out)
    }
    pub(super) fn array_display(&self, v: &V, remaining: &mut usize) -> Result<String> {
        let x = self.view(v)?;
        let s = x.shape;
        *remaining = remaining
            .checked_sub((s.len() + s.rows).saturating_mul(32))
            .ok_or("formatted value exceeds work limit")?;
        let mut out = String::new();
        if s.matrix {
            out.push('[');
        }
        for i in 0..s.rows {
            if i > 0 {
                out.push_str(", ");
            }
            out.push('[');
            for j in 0..s.cols {
                if j > 0 {
                    out.push_str(", ");
                }
                out.push_str(&x.get(i, j).to_string());
            }
            out.push(']');
        }
        if s.matrix {
            out.push(']');
        }
        Ok(out)
    }
    fn array_list(&mut self, v: &V, budget: &mut Budget) -> Result<V> {
        let s = self.view(v)?.shape;
        if s.len() > LIMIT {
            return Err("tolist sequence limit exceeded".into());
        }
        charge(budget, s.len() + s.rows)?;
        let mut rows = Vec::with_capacity(s.rows);
        for i in 0..s.rows {
            let x = self.view(v)?;
            let row = self.new_list((0..s.cols).map(|j| x.get(i, j)).collect());
            if !s.matrix {
                return Ok(row);
            }
            rows.push(row);
        }
        Ok(self.new_list(rows))
    }
    pub(super) fn array_binary(&mut self, op: Op, a: &V, b: &V, budget: &mut Budget) -> Result<V> {
        let operand = |v: &V| -> Result<_> {
            if matches!(v, V::Array(..)) {
                let x = self.view(v)?;
                Ok((Some(x), x.shape, x.float()))
            } else {
                Ok((
                    None,
                    Shape {
                        rows: 1,
                        cols: 1,
                        matrix: false,
                    },
                    number(v)?,
                ))
            }
        };
        let (x, l, f) = operand(a)?;
        let (y, r, g) = operand(b)?;
        if x.is_none() && y.is_none() {
            return Err("expected at least one array".into());
        }
        let shape = Shape {
            rows: dim(l.rows, r.rows)?,
            cols: dim(l.cols, r.cols)?,
            matrix: l.matrix || r.matrix,
        };
        let mut out = self.reserve_array(shape, f || g || op == Op::Div, budget)?;
        if let (Some(view), None, V::Float(k)) = (x, y, b) {
            if contiguous(view, shape) && matches!(op, Op::Add | Op::Sub | Op::Mul) {
                if let (Data::Float(src), Data::Float(dst)) = (view.data, &mut out.data) {
                    let pairs = dst.iter_mut().zip(src);
                    match op {
                        Op::Add => pairs.for_each(|(d, v)| *d = v + k),
                        Op::Sub => pairs.for_each(|(d, v)| *d = v - k),
                        Op::Mul => pairs.for_each(|(d, v)| *d = v * k),
                        _ => unreachable!(),
                    }
                    if !all_finite(dst) {
                        return Err("non-finite floating-point result".into());
                    }
                    return Ok(self.store_array(out));
                }
            }
        }
        if let (Some(left), Some(right)) = (x, y) {
            if matches!(op, Op::Add | Op::Sub | Op::Mul)
                && contiguous(left, shape)
                && contiguous(right, shape)
            {
                match (left.data, right.data, &mut out.data) {
                    (Data::Float(a), Data::Float(b), Data::Float(dst)) => {
                        dense_float(op, a, b, dst)?;
                        return Ok(self.store_array(out));
                    }
                    (Data::Int(a), Data::Int(b), Data::Int(dst)) => {
                        for ((d, x), y) in dst.iter_mut().zip(a).zip(b) {
                            *d = match op {
                                Op::Add => x.checked_add(*y),
                                Op::Sub => x.checked_sub(*y),
                                Op::Mul => x.checked_mul(*y),
                                _ => unreachable!(),
                            }
                            .ok_or(OVERFLOW)?;
                        }
                        return Ok(self.store_array(out));
                    }
                    _ => {}
                }
            }
        }
        for i in 0..shape.rows {
            for j in 0..shape.cols {
                let at = |v: View<'_>| {
                    v.get(
                        if v.shape.rows == 1 { 0 } else { i },
                        if v.shape.cols == 1 { 0 } else { j },
                    )
                };
                let value = operations::binary(
                    op,
                    x.map_or_else(|| a.clone(), at),
                    y.map_or_else(|| b.clone(), at),
                )?;
                out.put(i * shape.cols + j, value)?;
            }
        }
        Ok(self.store_array(out))
    }
    fn dot(&self, a: &V, b: &V, budget: &mut Budget) -> Result<V> {
        // List operands are borrowed, without building a product list or converting buffers.
        let n = |v: &V| -> Result<usize> {
            match v {
                V::List(id) => Ok(self.list(*id)?.len()),
                V::Array(..) if !self.view(v)?.shape.matrix => self.array_len(v),
                _ => Err("dot requires vectors".into()),
            }
        };
        let len = n(a)?;
        if len != n(b)? || len > LIMIT {
            return Err("dot length mismatch or limit".into());
        }
        charge(budget, 2 * len)?;
        enum Source<'a> {
            List(&'a [V]),
            Buffer(View<'a>),
        }
        impl Source<'_> {
            fn at(&self, i: usize) -> Result<V> {
                match self {
                    Self::List(v) => match v[i] {
                        V::Int(n) => Ok(V::Int(n)),
                        V::Float(x) => Ok(V::Float(x)),
                        _ => Err(NUM.into()),
                    },
                    Self::Buffer(x) => Ok(x.get(0, i)),
                }
            }
        }
        let source = |v: &V| -> Result<_> {
            match v {
                V::List(id) => Ok(Source::List(self.list(*id)?)),
                _ => Ok(Source::Buffer(self.view(v)?)),
            }
        };
        let (left, right) = (source(a)?, source(b)?);
        let mut sum = V::Int(0);
        for i in 0..len {
            let (x, y) = (left.at(i)?, right.at(i)?);
            sum = match (sum, x, y) {
                (V::Int(s), V::Int(a), V::Int(b)) => V::Int(
                    s.checked_add(a.checked_mul(b).ok_or(OVERFLOW)?)
                        .ok_or(OVERFLOW)?,
                ),
                (V::Float(s), V::Float(a), V::Float(b)) => {
                    let v = s + a * b;
                    if !v.is_finite() {
                        return Err(FINITE.into());
                    }
                    V::Float(v)
                }
                (s, x, y) => operations::binary(Op::Add, s, operations::binary(Op::Mul, x, y)?)?,
            };
        }
        Ok(sum)
    }
    pub(crate) fn astranum(&mut self, f: F, args: &[V], budget: &mut Budget) -> Result<V> {
        use F::*;
        match (f, args) {
            (NumArray, [V::List(id)]) => {
                let a = self.copy_values(*id, budget)?;
                Ok(self.store_array(a))
            }
            (NumArray, [v @ V::Array(..)]) => Ok(v.clone()),
            (NumZeros, [V::Int(r), V::Int(c)]) => {
                let s = Shape {
                    rows: usize::try_from(*r).map_err(|_| SIZE)?,
                    cols: usize::try_from(*c).map_err(|_| SIZE)?,
                    matrix: true,
                };
                let a = self.reserve_array(s, true, budget)?;
                Ok(self.store_array(a))
            }
            (NumShape, [v]) => {
                let s = self.view(v)?.shape;
                let mut dims = vec![];
                if s.matrix {
                    dims.push(V::Int(s.rows as i64));
                }
                dims.push(V::Int(s.cols as i64));
                Ok(self.new_list(dims))
            }
            (NumDtype, [v]) => Ok(V::Str(
                if self.view(v)?.float() {
                    "float64"
                } else {
                    "int64"
                }
                .into(),
            )),
            (NumNbytes, [v]) => Ok(V::Int((self.view(v)?.shape.len() * 8) as i64)),
            (NumTranspose, [v @ V::Array(id, t)]) => {
                Ok(V::Array(*id, self.view(v)?.shape.matrix && !*t))
            }
            (NumGet, [v, i]) if !self.view(v)?.shape.matrix => {
                let x = self.view(v)?;
                Ok(x.get(0, index(i, x.shape.cols)?))
            }
            (NumGet, [v, i, j]) if self.view(v)?.shape.matrix => {
                let x = self.view(v)?;
                Ok(x.get(index(i, x.shape.rows)?, index(j, x.shape.cols)?))
            }
            (NumTolist, [v]) => self.array_list(v, budget),
            (NumSum, [v]) => {
                let x = self.view(v)?;
                charge(budget, x.shape.len() + x.shape.rows)?;
                if contiguous(x, x.shape) {
                    return match x.data {
                        Data::Int(v) => v
                            .iter()
                            .try_fold(0i64, |a, &b| a.checked_add(b))
                            .map(V::Int)
                            .ok_or_else(|| OVERFLOW.into()),
                        Data::Float(v) => {
                            let total = v.iter().fold(0.0, |a, b| a + b);
                            if !total.is_finite() {
                                return Err("non-finite floating-point result".into());
                            }
                            Ok(V::Float(total))
                        }
                    };
                }
                let mut total = if x.float() { V::Float(0.) } else { V::Int(0) };
                for i in 0..x.shape.rows {
                    for j in 0..x.shape.cols {
                        total = operations::binary(Op::Add, total, x.get(i, j))?;
                    }
                }
                Ok(total)
            }
            (NumDot, [a, b]) => self.dot(a, b, budget),
            (NumMatmul, [a, b]) => self.matmul(a, b, 1, budget),
            (NumMatmul, [a, b, V::Int(n @ 1..=8)]) => self.matmul(a, b, *n as usize, budget),
            (NumAdd | NumSubtract | NumMultiply | NumDivide, [a, b]) => self.array_binary(
                match f {
                    NumAdd => Op::Add,
                    NumSubtract => Op::Sub,
                    NumMultiply => Op::Mul,
                    _ => Op::Div,
                },
                a,
                b,
                budget,
            ),
            _ => Err(format!("invalid arguments for {}", f.name())),
        }
    }
}

#[cfg(test)]
mod dense_tests {
    use super::*;

    #[test]
    fn recycled_storage_is_cleared_and_charged() {
        let mut heap = Heap::default();
        let shape = Shape {
            rows: 1,
            cols: 4,
            matrix: true,
        };
        let mut a = heap
            .reserve_array(shape, true, &mut Budget::default())
            .unwrap();
        a.put(2, V::Float(42.0)).unwrap();
        let Data::Float(old) = &a.data else {
            unreachable!()
        };
        let ptr = old.as_ptr();
        heap.store_array(a);
        heap.collect(std::iter::empty());
        assert_eq!(heap.stats().array_bytes, 0);
        assert!(heap
            .reserve_array(shape, true, &mut Budget::new(Some(3)))
            .is_err());
        let mut budget = Budget::new(Some(4));
        let b = heap.reserve_array(shape, true, &mut budget).unwrap();
        assert_eq!(budget.left, Some(0));
        let Data::Float(data) = &b.data else {
            unreachable!()
        };
        assert_eq!(data.as_ptr(), ptr);
        assert_eq!(data, &[0.0; 4]);
        heap.store_array(b);
        heap.collect(std::iter::empty());
        let smaller = Shape { cols: 2, ..shape };
        let mut c = heap
            .reserve_array(smaller, true, &mut Budget::default())
            .unwrap();
        c.put(1, V::Float(7.0)).unwrap();
        let Data::Float(short) = &c.data else {
            unreachable!()
        };
        assert_eq!(short.as_ptr(), ptr);
        assert_eq!(short.len(), 2);
        heap.store_array(c);
        heap.collect(std::iter::empty());
        let d = heap
            .reserve_array(shape, true, &mut Budget::default())
            .unwrap();
        let Data::Float(full) = &d.data else {
            unreachable!()
        };
        assert_eq!(full.as_ptr(), ptr);
        assert_eq!(full, &[0.0; 4]);
    }

    #[test]
    fn dense_float_checks_tail_and_non_finite_results() {
        for op in [Op::Add, Op::Sub, Op::Mul] {
            for n in [0, 1, 3, 17, 1025, 4097, 262147] {
                let mut dst = vec![0.0; n];
                let a: Vec<_> = (0..n).map(|i| i as f64 - 2.5).collect();
                dense_float(op, &a, &vec![2.0; n], &mut dst).unwrap();
                for (x, y) in a.into_iter().zip(dst) {
                    let expected = operations::binary(op, V::Float(x), V::Float(2.0)).unwrap();
                    assert_eq!(V::Float(y), expected);
                }
            }
        }
        for pos in [0, 1, 7, 8, 1024] {
            let mut v = vec![1.0; 1025];
            v[pos] = f64::NAN;
            assert!(!all_finite(&v));
            let mut dst = vec![0.0; v.len()];
            assert!(dense_float(Op::Add, &v, &v, &mut dst).is_err());
            v[pos] = f64::NEG_INFINITY;
            assert!(dense_float(Op::Add, &v, &v, &mut dst).is_err());
            assert!(!all_finite(&v));
        }
        assert!(dense_float(Op::Mul, &[f64::MAX], &[2.0], &mut [0.0]).is_err());
    }
}
