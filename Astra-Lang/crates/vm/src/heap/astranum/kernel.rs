//! Row partitions are independent. Every output accumulates in increasing k order.
use super::*;
use std::thread;

trait Scalar: Copy + Send {
    fn read(v: View<'_>, i: usize, j: usize) -> Self;
    fn add_product(&mut self, a: Self, b: Self) -> Result<()>;
    fn accumulate(dst: &mut [Self], a: Self, y: View<'_>, k: usize) -> Result<()> {
        for (j, cell) in dst.iter_mut().enumerate() {
            cell.add_product(a, Self::read(y, k, j))?;
        }
        Ok(())
    }
}
impl Scalar for i64 {
    fn read(v: View<'_>, i: usize, j: usize) -> Self {
        let V::Int(x) = v.get(i, j) else {
            unreachable!()
        };
        x
    }
    fn add_product(&mut self, a: Self, b: Self) -> Result<()> {
        *self = self
            .checked_add(a.checked_mul(b).ok_or(OVERFLOW)?)
            .ok_or(OVERFLOW)?;
        Ok(())
    }
}
impl Scalar for f64 {
    fn read(v: View<'_>, i: usize, j: usize) -> Self {
        match v.get(i, j) {
            V::Float(x) => x,
            V::Int(x) => x as f64,
            _ => unreachable!(),
        }
    }
    fn add_product(&mut self, a: Self, b: Self) -> Result<()> {
        *self += a * b;
        Ok(())
    }
    fn accumulate(dst: &mut [Self], a: Self, y: View<'_>, k: usize) -> Result<()> {
        if let (Data::Float(src), 1) = (y.data, y.cs) {
            let start = k * y.rs;
            contiguous(dst, a, &src[start..start + dst.len()]);
        } else {
            for (j, cell) in dst.iter_mut().enumerate() {
                *cell += a * Self::read(y, k, j);
            }
        }
        Ok(())
    }
}
// Independent lanes allow LLVM to use packed multiply/add without reordering a dot.
#[inline(never)]
fn contiguous(dst: &mut [f64], scale: f64, src: &[f64]) {
    for (out, &v) in dst.iter_mut().zip(src) {
        *out += scale * v;
    }
}
fn rows<T: Scalar>(dst: &mut [T], offset: usize, x: View<'_>, y: View<'_>) -> Result<()> {
    let n = y.shape.cols;
    for (block, tile) in dst.chunks_mut(n * 16).enumerate() {
        for k0 in (0..x.shape.cols).step_by(64) {
            for (r, row) in tile.chunks_exact_mut(n).enumerate() {
                let i = offset + block * 16 + r;
                for k in k0..(k0 + 64).min(x.shape.cols) {
                    let a = T::read(x, i, k);
                    T::accumulate(row, a, y, k)?;
                }
            }
        }
    }
    Ok(())
}
fn multiply<T: Scalar>(out: &mut [T], x: View<'_>, y: View<'_>, workers: usize) -> Result<()> {
    if out.is_empty() || x.shape.cols == 0 {
        return Ok(());
    }
    if workers == 1 || x.shape.rows < 2 {
        return rows(out, 0, x, y);
    }
    let height = x.shape.rows.div_ceil(workers);
    thread::scope(|scope| {
        let mut jobs = Vec::new();
        for (i, slice) in out.chunks_mut(height * y.shape.cols).enumerate() {
            let handle = thread::Builder::new()
                .spawn_scoped(scope, move || rows(slice, i * height, x, y))
                .map_err(|e| e.to_string())?;
            jobs.push(handle);
        }
        for job in jobs {
            job.join().map_err(|_| "AstraNum worker failed")??;
        }
        Ok(())
    })
}
impl Heap {
    pub(super) fn matmul(
        &mut self,
        a: &V,
        b: &V,
        workers: usize,
        budget: &mut Option<u64>,
    ) -> Result<V> {
        let (x, y) = (self.view(a)?, self.view(b)?);
        if !x.shape.matrix || !y.shape.matrix || x.shape.cols != y.shape.rows {
            return Err("incompatible matmul dimensions".into());
        }
        let shape = Shape {
            rows: x.shape.rows,
            cols: y.shape.cols,
            matrix: true,
        };
        shape.validate()?;
        let work = shape
            .len()
            .checked_mul(x.shape.cols)
            .and_then(|n| n.checked_mul(2))
            .ok_or(SIZE)?;
        charge(budget, work)?;
        let mut result = self.reserve_array(shape, x.float() || y.float(), budget)?;
        match &mut result.data {
            Data::Int(dst) => multiply(dst, x, y, workers)?,
            Data::Float(dst) => {
                multiply(dst, x, y, workers)?;
                if !dst.iter().all(|v| v.is_finite()) {
                    return Err(FINITE.into());
                }
            }
        }
        Ok(self.store_array(result))
    }
}
