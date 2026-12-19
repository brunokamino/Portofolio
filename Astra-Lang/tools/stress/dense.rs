// Standalone feasibility experiment. No changes to Astra's numeric semantics.
use std::time::Instant;
fn main() {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!((1..=1024).contains(&n));
    let a: Vec<f64> = (0..n * n)
        .map(|x| ((x / n * 3 + x % n * 7) % 17) as f64 - 8.)
        .collect();
    let b: Vec<f64> = (0..n * n)
        .map(|x| ((x / n * 5 + x % n * 2) % 19) as f64 - 9.)
        .collect();
    let mut c = vec![0.0; n * n];
    let start = Instant::now();
    for (row, dst) in a.chunks_exact(n).zip(c.chunks_exact_mut(n)) {
        for (&scale, src) in row.iter().zip(b.chunks_exact(n)) {
            for (out, &v) in dst.iter_mut().zip(src) {
                *out += scale * v;
            }
        }
    }
    eprintln!("kernel_us={}", start.elapsed().as_micros());
    for row in c.chunks_exact(n) {
        if std::env::var_os("CHECK_ALL").is_some() {
            println!("{row:?}");
        } else {
            println!("{}", row.iter().sum::<f64>());
        }
    }
}
