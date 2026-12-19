use super::{heap::Heap, native::charge};
use astra_bytecode::{NativeFunction as F, Value};
use F::*;
pub fn handles(f: F) -> bool {
    matches!(
        f,
        PathlibJoin
            | PathlibName
            | PathlibExists
            | IoReadText
            | IoWriteText
            | OsGetcwd
            | OsPlatform
            | CsvLoads
            | CsvDumps
            | DatetimeNow
            | DatetimeFromtimestamp
            | LoggingInfo
            | LoggingWarning
            | ArgparseGet
            | ArgparseFlag
            | ReSearch
            | ReFindall
            | TkinterButton
    )
}
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
const CAP: usize = 1024 * 1024;
#[derive(Default)]
pub struct Host {
    pub io: bool,
    pub gui: bool,
    pub args: Vec<String>,
    pub(super) last_regex: Option<regex::Regex>,
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn check(n: usize) -> Result<(), String> {
    if n > CAP {
        Err("automation payload exceeds 1 MiB".into())
    } else {
        Ok(())
    }
}
impl Host {
    pub fn call(
        &mut self,
        f: F,
        args: &[Value],
        heap: &mut Heap,
        left: &mut Option<u64>,
    ) -> Result<Value, String> {
        use Value::{Bool, Int, List, Str};
        if matches!(f, IoReadText | IoWriteText | PathlibExists | OsGetcwd) && !self.io {
            return Err("host filesystem disabled (requires --allow-io)".into());
        }
        for arg in args {
            if let Str(s) = arg {
                check(s.len())?;
                charge(left, s.len())?;
            }
        }
        Ok(match (f, args) {
            (PathlibJoin, [Str(a), Str(b)]) => {
                Str(Path::new(a).join(b).to_string_lossy().into_owned())
            }
            (PathlibName, [Str(s)]) => Str(Path::new(s)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()),
            (PathlibExists, [Str(s)]) => Bool(Path::new(s).try_exists().map_err(err)?),
            (OsPlatform, []) => Str(std::env::consts::OS.into()),
            (OsGetcwd, []) => Str(std::env::current_dir()
                .map_err(err)?
                .to_string_lossy()
                .into_owned()),
            (IoReadText, [Str(path)]) => {
                let mut s = String::new();
                File::open(path)
                    .map_err(err)?
                    .take(CAP as u64 + 1)
                    .read_to_string(&mut s)
                    .map_err(err)?;
                check(s.len())?;
                charge(left, s.len())?;
                Str(s)
            }
            (IoWriteText, [Str(path), Str(data)]) => {
                std::fs::write(path, data).map_err(err)?;
                Int(data.len() as i64)
            }
            (DatetimeNow, []) => Str(timestamp(time::OffsetDateTime::now_utc())?),
            (DatetimeFromtimestamp, [Int(t)]) => Str(timestamp(
                time::OffsetDateTime::from_unix_timestamp(*t).map_err(err)?,
            )?),
            (LoggingInfo | LoggingWarning, [Str(msg)]) => {
                writeln!(std::io::stderr(), "[{}] {}", f.name(), msg).map_err(err)?;
                Value::None
            }
            (ArgparseFlag, [Str(key)]) => Bool(self.args.contains(key)),
            (ArgparseGet, [Str(key)]) => self
                .args
                .windows(2)
                .find(|p| p[0] == *key)
                .map(|p| Str(p[1].clone()))
                .unwrap_or(Value::None),
            (ReSearch | ReFindall, [Str(pattern), Str(s)]) => {
                if pattern.len() > 4096 {
                    return Err("regex pattern too large".into());
                }
                // Keep just one successful pattern per VM. Charge input bytes even on hits.
                if self.last_regex.as_ref().map(regex::Regex::as_str) != Some(pattern.as_str()) {
                    self.last_regex = Some(
                        regex::RegexBuilder::new(pattern)
                            .size_limit(CAP)
                            .build()
                            .map_err(err)?,
                    );
                }
                let re = self.last_regex.as_ref().ok_or("missing regex")?;
                if f == ReSearch {
                    Bool(re.is_match(s))
                } else {
                    let mut values = Vec::new();
                    for m in re.find_iter(s) {
                        if values.len() >= 10000 {
                            return Err("regex match limit".into());
                        }
                        charge(left, 1)?;
                        values.push(Str(m.as_str().into()));
                    }
                    heap.new_list(values)
                }
            }
            (CsvLoads, [Str(s)]) => {
                let mut rows = Vec::new();
                let mut fields = 0;
                let mut reader = csv::ReaderBuilder::new()
                    .has_headers(false)
                    .from_reader(s.as_bytes());
                let mut row = csv::StringRecord::new();
                while reader.read_record(&mut row).map_err(err)? {
                    fields += row.len();
                    if fields > 100000 {
                        return Err("CSV field limit".into());
                    }
                    let values = row.iter().map(|s| Str(s.into())).collect();
                    rows.push(heap.new_list(values));
                }
                heap.new_list(rows)
            }
            (CsvDumps, [List(id)]) => {
                let mut writer = csv::Writer::from_writer(Vec::new());
                let mut total = 0;
                for row in heap.list(*id)? {
                    let List(r) = row else {
                        return Err("expected CSV rows".into());
                    };
                    let mut record = Vec::new();
                    for item in heap.list(*r)? {
                        let Str(s) = item else {
                            return Err("expected CSV text fields".into());
                        };
                        total += s.len() + 1;
                        check(total)?;
                        charge(left, s.len() + 1)?;
                        record.push(s.as_bytes());
                    }
                    if record.is_empty() {
                        return Err("empty CSV row".into());
                    }
                    writer.write_record(record).map_err(err)?;
                }
                let out = writer.into_inner().map_err(err)?;
                check(out.len())?;
                Str(String::from_utf8(out).map_err(err)?)
            }
            _ => return Err(format!("invalid arguments for {}", f.name())),
        })
    }
    // The VM retains the callback on its operand stack until the window closes.
    pub fn button(&self, args: &[Value]) -> Result<Option<Value>, String> {
        if !self.gui {
            return Err("desktop disabled (requires --gui)".into());
        }
        let [Value::Str(title), Value::Str(label), cb @ (Value::Function(_) | Value::ClassMethod { .. } | Value::BoundMethod { .. })] =
            args
        else {
            return Err("button expects title, label, callback".into());
        };
        let mut child = std::process::Command::new("tclsh")
            .env("ASTRA_WINDOW_TITLE", title)
            .env("ASTRA_WINDOW_LABEL", label)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start Tcl/Tk: {e}"))?;
        let sent = child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(include_bytes!("button.tcl"));
        let status = child.wait().map_err(err)?;
        sent.map_err(err)?;
        match status.code() {
            Some(0) => Ok(None),
            Some(10) => Ok(Some(cb.clone())),
            _ => Err("Tk window failed".into()),
        }
    }
}
fn timestamp(dt: time::OffsetDateTime) -> Result<String, String> {
    dt.format(&time::format_description::well_known::Rfc3339)
        .map_err(err)
}
