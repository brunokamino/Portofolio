//! Test-only native host. No process creation is exposed to Astra programs.
use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_syntax::parse;
use astra_vm::Vm;
use std::io::{Read, Write};
use std::process::{self, Command, Stdio};
use std::time::Instant;

const WORKER: &str = "ASTRA_TEST_VM_CHILD";
const N: i64 = 120_000;

fn image(start: i64, end: i64) -> Vec<u8> {
    let source = format!("s = 0\nfor i in range({start}, {end}):\n    s = s + i * i\nprint(s)");
    let syntax = parse(&source).unwrap();
    let program = compile_mode(&syntax, &Default::default(), true).unwrap();
    encode(&program).unwrap()
}

fn execute(bytes: &[u8]) -> i64 {
    let program = decode(bytes).unwrap();
    let mut output = Vec::new();
    Vm::new(&program)
        .with_step_limit(4_000_000)
        .with_call_limit(32)
        .with_object_limit(1024)
        .with_array_limit(1024 * 1024)
        .run(&mut output)
        .unwrap();
    std::str::from_utf8(&output)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

fn processes(images: &[Vec<u8>]) -> (Vec<u32>, Vec<i64>) {
    let exe = std::env::current_exe().unwrap();
    let mut jobs = Vec::new();
    let mut ids = Vec::new();
    for _ in images {
        let child = Command::new(&exe)
            .args(["--exact", "compare_native_workers", "--nocapture"])
            .env(WORKER, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        ids.push(child.id());
        jobs.push(child);
    }
    // Start every process before sending any work. EOF terminates each message.
    for (child, bytes) in jobs.iter_mut().zip(images) {
        child.stdin.take().unwrap().write_all(bytes).unwrap();
    }
    let outputs: Vec<_> = jobs
        .into_iter()
        .map(process::Child::wait_with_output)
        .collect();
    let mut sums = Vec::new();
    for (output, id) in outputs.into_iter().zip(&ids) {
        let output = output.unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        let prefix = format!("ASTRA_RESULT {id} ");
        let value = text.lines().find_map(|line| line.strip_prefix(&prefix));
        sums.push(value.unwrap().parse().unwrap());
    }
    (ids, sums)
}

#[test]
fn compare_native_workers() {
    if std::env::var_os(WORKER).is_some() {
        let mut bytes = Vec::new();
        std::io::stdin()
            .take(65537)
            .read_to_end(&mut bytes)
            .unwrap();
        assert!(bytes.len() <= 65536);
        println!("\nASTRA_RESULT {} {}", process::id(), execute(&bytes));
        return;
    }
    let expected = (N - 1) * N * (2 * N - 1) / 6;
    for count in [1, 2, 4] {
        let images: Vec<_> = (0..count)
            .map(|i| image(i * N / count, (i + 1) * N / count))
            .collect();
        let start = Instant::now();
        let serial: Vec<_> = images.iter().map(|bytes| execute(bytes)).collect();
        let serial_us = start.elapsed().as_micros();
        assert_eq!(serial.iter().sum::<i64>(), expected);

        let start = Instant::now();
        let threaded: Vec<_> = std::thread::scope(|scope| {
            let jobs: Vec<_> = images
                .iter()
                .map(|bytes| scope.spawn(move || execute(bytes)))
                .collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        });
        let threads_us = start.elapsed().as_micros();
        assert_eq!(threaded, serial);

        let start = Instant::now();
        let (ids, results) = processes(&images);
        let processes_us = start.elapsed().as_micros();
        assert_eq!(results, serial);
        for (i, id) in ids.iter().enumerate() {
            assert_ne!(*id, process::id());
            assert!(!ids[..i].contains(id));
        }
        writeln!(
            std::io::stdout(),
            "ASTRA_LAB workers={count} serial_us={serial_us} threads_us={threads_us} \
             processes_us={processes_us} sum={expected} pids={ids:?}"
        )
        .unwrap();
    }
}
