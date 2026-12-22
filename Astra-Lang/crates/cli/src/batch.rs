//! Explicit, ordered batch runner. The host owns all process creation.
#[cfg(target_os = "linux")]
mod shared;

use astra_bytecode::{decode, encode, MAX_IMAGE};
use astra_vm::Vm;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const OUTPUT: usize = 1024 * 1024;
const RETAIN: usize = 256 * 1024;
const MAGIC: &[u8; 4] = b"AVM1";
const MAX_WORKERS: usize = 4;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn recycle(buf: &mut Vec<u8>) {
    buf.clear();
    if buf.capacity() > RETAIN {
        *buf = Vec::new();
    }
}

fn number(input: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn run_image(image: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
    let program = decode(image)?;
    let mut sink = Limited(output);
    Vm::new(&program)
        .with_step_limit(50_000_000)
        .with_object_limit(100_000)
        .with_array_limit(16 * 1024 * 1024)
        .with_call_limit(128)
        .run(&mut sink)
        .map_err(err)
}

struct Limited<'a>(&'a mut Vec<u8>);

impl Write for Limited<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() > OUTPUT - self.0.len() {
            return Err(io::Error::other("batch output limit"));
        }
        self.0.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn worker() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut image = Vec::new();
    let mut result = Vec::new();
    loop {
        let mut magic = [0; 4];
        if input.read(&mut magic[..1])? == 0 {
            return Ok(());
        }
        input.read_exact(&mut magic[1..])?;
        if &magic != MAGIC {
            return Err(io::Error::other("invalid worker protocol"));
        }
        let len = number(&mut input)? as usize;
        if len == 0 || len > MAX_IMAGE {
            return Err(io::Error::other("invalid image size"));
        }
        let descriptor = number(&mut input)?;
        recycle(&mut result);
        #[cfg(target_os = "linux")]
        let mapping = if descriptor == u32::MAX {
            None
        } else {
            shared::Mapping::open(descriptor, len)
        };
        #[cfg(target_os = "linux")]
        let mapped = mapping.as_ref().map(shared::Mapping::bytes);
        #[cfg(not(target_os = "linux"))]
        let mapped: Option<&[u8]> = None;
        if descriptor != u32::MAX {
            output.write_all(&[u8::from(mapped.is_some())])?;
            output.flush()?;
        }
        let bytes = if let Some(slice) = mapped {
            slice
        } else {
            recycle(&mut image);
            image.resize(len, 0);
            input.read_exact(&mut image)?;
            &image
        };
        let failed = run_image(bytes, &mut result);
        if let Err(message) = &failed {
            result.clear();
            result.extend_from_slice(&message.as_bytes()[..message.len().min(OUTPUT)]);
        }
        output.write_all(&[u8::from(failed.is_err())])?;
        output.write_all(&(result.len() as u32).to_le_bytes())?;
        output.write_all(&result)?;
        output.flush()?;
    }
}

struct Slot {
    child: Arc<Mutex<Child>>,
    input: ChildStdin,
    output: ChildStdout,
    response: Vec<u8>,
    image: Vec<u8>,
    jobs: usize,
    bytes: u64,
    mapped: usize,
    pid: u32,
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Slot {
    fn start() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("__astra_worker_v1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            pid: child.id(),
            input: child.stdin.take().expect("piped stdin"),
            output: child.stdout.take().expect("piped stdout"),
            child: Arc::new(Mutex::new(child)),
            image: Vec::new(),
            response: Vec::new(),
            jobs: 0,
            bytes: 0,
            mapped: 0,
        })
    }

    fn exchange(&mut self) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        use std::os::fd::AsRawFd;
        #[cfg(target_os = "linux")]
        let file = (self.image.len() >= 65536)
            .then(|| shared::publish(&self.image))
            .flatten();
        #[cfg(target_os = "linux")]
        let fd = file.as_ref().map_or(u32::MAX, |f| f.as_raw_fd() as u32);
        #[cfg(not(target_os = "linux"))]
        let fd = u32::MAX;
        self.input.write_all(MAGIC)?;
        self.input
            .write_all(&(self.image.len() as u32).to_le_bytes())?;
        self.input.write_all(&fd.to_le_bytes())?;
        self.input.flush()?;
        let mut flag = [0];
        if fd != u32::MAX {
            self.output.read_exact(&mut flag)?;
        }
        if flag[0] == 1 {
            self.mapped += 1;
        } else {
            self.input.write_all(&self.image)?;
            self.input.flush()?;
        }
        self.output.read_exact(&mut flag)?;
        let len = number(&mut self.output)? as usize;
        if len > OUTPUT || flag[0] > 1 {
            return Err(io::Error::other("invalid worker response"));
        }
        recycle(&mut self.response);
        self.response.resize(len, 0);
        self.output.read_exact(&mut self.response)?;
        if flag[0] != 0 {
            return Err(io::Error::other(
                String::from_utf8_lossy(&self.response).into_owned(),
            ));
        }
        self.jobs += 1;
        self.bytes += (len + self.image.len()) as u64;
        Ok(())
    }

    fn submit(&mut self, path: &str) -> Result<(), String> {
        recycle(&mut self.image);
        if path.ends_with(".astc") {
            std::fs::File::open(path)
                .and_then(|f| f.take(MAX_IMAGE as u64 + 1).read_to_end(&mut self.image))
                .map_err(err)?;
        } else {
            let program = super::stream_source(path, false, false)?;
            self.image = encode(&program)?;
        }
        if self.image.is_empty() || self.image.len() > MAX_IMAGE {
            return Err("invalid batch image size".into());
        }
        let child = Arc::clone(&self.child);
        let (stop, wait) = mpsc::channel::<()>();
        let timer = thread::Builder::new()
            .spawn(move || {
                if let Err(mpsc::RecvTimeoutError::Timeout) =
                    wait.recv_timeout(Duration::from_secs(60))
                {
                    let _ = child.lock().unwrap().kill();
                    return true;
                }
                false
            })
            .map_err(err)?;
        let result = self.exchange();
        drop(stop);
        if timer.join().map_err(|_| "worker timer failed")? {
            return Err("worker timeout".into());
        }
        result.map_err(err)
    }
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let mut jobs = args;
    let mut stats = false;
    let mut workers = None;
    while let Some(arg) = jobs.first() {
        match arg.as_str() {
            "--stats" if !stats => stats = true,
            "--workers" if workers.is_none() => {
                let n = jobs.get(1).and_then(|s| s.parse::<usize>().ok());
                workers = Some(
                    n.filter(|n| (1..=MAX_WORKERS).contains(n))
                        .ok_or("workers must be 1..4")?,
                );
                jobs = &jobs[1..];
            }
            _ => break,
        }
        jobs = &jobs[1..];
    }
    if jobs.is_empty()
        || jobs
            .iter()
            .any(|p| !p.ends_with(".astra") && !p.ends_with(".astc"))
    {
        return Err("expected batch [--workers 1..4] [--stats] FILE.astra|FILE.astc ...".into());
    }
    let available = thread::available_parallelism().map_or(1, usize::from);
    let width = workers
        .unwrap_or(available.min(MAX_WORKERS))
        .min(jobs.len());
    let start = Instant::now();
    let mut pool = (0..width)
        .map(|_| Slot::start())
        .collect::<io::Result<Vec<_>>>()
        .map_err(err)?;
    let mut out = io::stdout().lock();
    let mut windows = 0;
    let mut remaining = jobs;
    while !remaining.is_empty() {
        // Bound concurrent input bytes as well as worker count. Always let
        // one oversized input make progress, then widen again for small jobs.
        let lengths = remaining
            .iter()
            .take(width)
            .map(|path| std::fs::metadata(path).map_or(u64::MAX, |m| m.len()));
        let count = window(lengths);
        let (chunk, tail) = remaining.split_at(count);
        remaining = tail;
        windows += 1;
        thread::scope(|scope| {
            let mut pending = Vec::new();
            for (slot, path) in pool.iter_mut().zip(chunk) {
                pending.push(
                    thread::Builder::new()
                        .spawn_scoped(scope, move || {
                            slot.submit(path).map_err(|e| format!("{path}: {e}"))
                        })
                        .map_err(err)?,
                );
            }
            for job in pending {
                job.join().map_err(|_| "batch host failed")??;
            }
            Ok::<_, String>(())
        })?;
        for slot in pool.iter().take(chunk.len()) {
            out.write_all(&slot.response).map_err(err)?;
        }
    }
    out.flush().map_err(err)?;
    if stats {
        let bytes: u64 = pool.iter().map(|s| s.bytes).sum();
        let elapsed = start.elapsed().as_secs_f64().max(1e-9);
        let rate = bytes as f64 / elapsed / 1048576.0;
        eprintln!("batch workers={width} windows={windows} payload_bytes={bytes} effective_mib_s={rate:.3}");
        for slot in &pool {
            eprintln!("pid={} jobs={} mapped={}", slot.pid, slot.jobs, slot.mapped);
        }
    }
    Ok(())
}

fn window(lengths: impl Iterator<Item = u64>) -> usize {
    let mut left: u64 = 16 * 1024 * 1024;
    let mut count = 0;
    for len in lengths {
        if count > 0 && len > left {
            break;
        }
        count += 1;
        left = left.saturating_sub(len);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapt_to_payload_pressure() {
        let mib = 1024 * 1024;
        assert_eq!(window([17 * mib, 1].into_iter()), 1);
        assert_eq!(window([8 * mib, 8 * mib, 1].into_iter()), 2);
        assert_eq!(window([1, 2, 3, 4].into_iter()), 4);
        let mut buf = Vec::with_capacity(RETAIN + 1);
        recycle(&mut buf);
        assert_eq!(buf.capacity(), 0);
    }
}
