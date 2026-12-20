// Native reference. Keep operators, ordering, data and printed checksums in sync.
use std::env;

struct Counter {
    value: i64,
}
impl Counter {
    fn add(&mut self, amount: i64) -> i64 {
        self.value += amount;
        self.value
    }
}

fn calculate(x: i64) -> i64 {
    x * 3 + 7
}

fn mix(x: i64, y: i64, z: i64) -> i64 {
    x * y + z
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let n: i64 = args[2].parse().unwrap();
    let mut total = 0i64;
    match args[1].as_str() {
        "arithmetic" => {
            for i in 0..n {
                total += (i % 97) * 3;
            }
            println!("{total}");
        }
        "local" => {
            for i in 0..n {
                total -= (i % 71) * 5 - 2;
            }
            println!("{total}");
        }
        "collections" => {
            let mut data = [1i64, 2, 3, 4, 5];
            for i in 0..n {
                let idx = (i % 5) as usize;
                data[idx] += 1;
                total += data[idx];
            }
            println!("{total} {} {}", data[0], data[4]);
        }
        "calls" => {
            for i in 0..n {
                total += calculate(i);
            }
            println!("{total}");
        }
        "multi" => {
            for i in 0..n {
                total += mix(i, 3, 7);
            }
            println!("{total}");
        }
        "dense" => {
            let mut a = vec![0.0_f64; 1000];
            let b = vec![1.0_f64; 1000];
            for _ in 0..n / 1000 {
                a = a.iter().zip(&b).map(|(x, y)| x + y).collect();
            }
            println!("{:.1}", a.iter().sum::<f64>());
        }
        "objects" => {
            let mut counter = Counter { value: 0 };
            for i in 0..n {
                total += counter.add(i % 5);
            }
            println!("{total} {}", counter.value);
        }
        _ => panic!("unknown workload"),
    }
}
