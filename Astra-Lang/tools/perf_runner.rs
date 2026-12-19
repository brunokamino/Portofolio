// Embedded by bundle_perf.py. Baseline and candidate share identical syntax,
// bytecode and compiler. No timing assertion: hosted runners can be noisy.
use std::{hint::black_box, time::Instant};
use astra_bytecode::Program;
use astra_compiler::compile;
use astra_syntax::parse;

const SAMPLES: usize = 7;
fn old(program: &Program) -> (Vec<u8>, u64) {
    let mut out = Vec::new();
    let stats = astra_vm_baseline::Vm::new(black_box(program)).with_step_limit(10_000_000).run_with_stats(&mut out).unwrap();
    (out, stats.instructions)
}
fn new(program: &Program) -> (Vec<u8>, u64) {
    let mut out = Vec::new();
    let stats = astra_vm::Vm::new(black_box(program)).with_step_limit(10_000_000).run_with_stats(&mut out).unwrap();
    (out, stats.instructions)
}
fn median(samples: &[u128]) -> u128 {
    let mut v = samples.to_vec();
    v.sort_unstable();
    v[v.len() / 2]
}
fn native_arithmetic(n: i64) -> String {
    let mut total = 0i64;
    for i in 0..n { total += (i % 97) * 3; }
    format!("{total}\n")
}
#[inline(never)]
fn calculate(x: i64) -> i64 { x * 3 + 7 }
fn native_calls(n: i64) -> String {
    let mut total = 0i64;
    for i in 0..n { total += calculate(i); }
    format!("{total}\n")
}
fn native_collections(n: i64) -> String {
    let mut data = vec![1i64, 2, 3, 4, 5];
    let mut total = 0i64;
    for i in 0..n {
        let idx = (i % 5) as usize;
        data[idx] += 1;
        total += data[idx];
    }
    format!("{} {} {}\n", total, data[0], data[4])
}
fn native_dictionaries(n: i64) -> String {
    let mut data = std::collections::HashMap::from([("value", 0i64), ("count", 0i64)]);
    for i in 0..n {
        *data.get_mut("value").unwrap() += i % 97;
        *data.get_mut("count").unwrap() += 1;
    }
    format!("{} {}\n", data["value"], data["count"])
}
struct NativeCounter { value: i64 }
impl NativeCounter {
    #[inline(never)]
    fn add(&mut self, amount: i64) -> i64 {
        self.value += amount;
        self.value
    }
}
fn native_objects(n: i64) -> String {
    let mut counter = NativeCounter { value: 0 };
    let mut total = 0i64;
    for i in 0..n { total += counter.add(i % 5); }
    format!("{} {}\n", total, counter.value)
}

fn main() {
    println!("ASTRA_PERF_V1 samples={SAMPLES} unit=ns vm_includes_verify_and_init excludes_parse_compile mode=release_required");
    let cases: &[(&str, &str, &str, i64, fn(i64) -> String)] = &[
        ("arithmetic", include_str!("../benchmarks/arithmetic.astra"), "14399055\n", 100000, native_arithmetic),
        ("calls", include_str!("../benchmarks/calls.astra"), "15000550000\n", 100000, native_calls),
        ("collections", include_str!("../benchmarks/collections.astra"), "1000350000 20001 20005\n", 100000, native_collections),
        ("dictionaries", include_str!("../benchmarks/dictionaries.astra"), "2398830 50000\n", 50000, native_dictionaries),
        ("objects", include_str!("../benchmarks/objects.astra"), "2499950000 100000\n", 50000, native_objects),
    ];
    for &(name, source, expected, n, native) in cases {
        let program = compile(&parse(source).unwrap()).unwrap();
        let (a, instructions) = old(&program);
        let (b, count) = new(&program);
        assert_eq!(a, expected.as_bytes());
        assert_eq!(b, a);
        assert_eq!(count, instructions);
        assert_eq!(native(black_box(n)), expected);
        let mut times = [Vec::new(), Vec::new(), Vec::new()];
        let orders = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
        for round in 0..SAMPLES {
            for which in orders[round % orders.len()] {
                let start = Instant::now();
                if which == 2 {
                    let result = black_box(native(black_box(n)));
                    let elapsed = start.elapsed().as_nanos();
                    assert_eq!(result, expected);
                    times[which].push(elapsed);
                } else {
                    let (output, executed) = if which == 0 { old(&program) } else { new(&program) };
                    let elapsed = start.elapsed().as_nanos();
                    assert_eq!(output, expected.as_bytes());
                    assert_eq!(executed, instructions);
                    times[which].push(elapsed);
                }
            }
        }
        println!("CASE {name} instructions={instructions} old_ns={} new_ns={} native_ns={} old_samples={:?} new_samples={:?} native_samples={:?}", median(&times[0]), median(&times[1]), median(&times[2]), times[0], times[1], times[2]);
    }
    println!("ASTRA_PERF_OK");
}
