//! Repeatable smoke measurements. Never require a particular machine speed.
use astra_bytecode::encode;
use astra_compiler::{compile_mode, compile_stream};
use astra_syntax::{parse, visit_pages};
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

#[test]
fn streaming_profile() {
    let source = "total = 1 + 2\n".repeat(4096);
    let modules = Default::default();
    let start = Instant::now();
    let direct = compile_mode(&parse(&source).unwrap(), &modules, false).unwrap();
    let direct_us = start.elapsed().as_micros();
    let start = Instant::now();
    let stats = visit_pages(&source, |_| Ok(())).unwrap();
    let streamed = compile_stream(&source, &modules, false).unwrap();
    let discovery_us = start.elapsed().as_micros();
    let start = Instant::now();
    let single = compile_stream(&source, &modules, false).unwrap();
    let stream_us = start.elapsed().as_micros();
    assert_eq!(encode(&single).unwrap(), encode(&streamed).unwrap());
    assert_eq!(encode(&direct).unwrap(), encode(&streamed).unwrap());
    assert_eq!(stats.pages, 16);
    assert_eq!(stats.peak_statements, 256);
    writeln!(
        std::io::stdout(),
        "BASE_FRONTEND direct_us={direct_us} stream_us={stream_us} discovery_us={discovery_us} \
         pages={} peak_tokens={}",
        stats.pages,
        stats.peak_tokens
    )
    .unwrap();
}

#[test]
fn useful_copy_bandwidth() {
    for size in [65536, 262144, 1048576, 4194304] {
        let input = vec![73u8; size];
        let mut output = vec![0u8; size];
        let repeats = 8388608 / size;
        let mut times = [0u128; 5];
        for time in &mut times {
            let start = Instant::now();
            for _ in 0..repeats {
                black_box(&mut output).copy_from_slice(black_box(&input));
            }
            *time = start.elapsed().as_nanos().max(1);
        }
        assert_eq!(output, input);
        times.sort_unstable();
        let rate = 8e9 / times[2] as f64;
        writeln!(
            std::io::stdout(),
            "BASE_COPY bytes={size} median_mib_s={rate:.2}"
        )
        .unwrap();
    }
}
