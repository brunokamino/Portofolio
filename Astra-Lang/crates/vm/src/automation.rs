use super::{heap::Heap, native::charge};
use crate::limits::{Budget, Trap, CAP, FILE_BYTES};
use astra_bytecode::{NativeFunction as F, Value};
use F::*;
mod desktop;
mod services;
mod storage;
fn extended(f: F) -> bool {
    use astra_bytecode::NativeModule as M;
    matches!(
        f.module(),
        M::Sqlite3
            | M::Http
            | M::Decimal
            | M::Hashlib
            | M::Hmac
            | M::Secrets
            | M::Base64
            | M::Ipaddress
            | M::Uuid
            | M::Calendar
    ) || matches!(
        f,
        IoOpenLines
            | IoReadLines
            | IoOpenBinary
            | IoReadBytes
            | IoWriteBytes
            | IoAppendBytes
            | IoClose
            | IoAppendText
            | CsvOpen
            | CsvReadBatch
            | CsvClose
            | CsvCount
            | PathlibSize
            | PathlibIsFile
            | PathlibIsDir
            | PathlibListdir
            | PathlibMkdir
            | PathlibMakedirs
    )
}
pub fn handles(f: F) -> bool {
    extended(f)
        || matches!(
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
                | TkinterForm
        )
}
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
#[derive(Default)]
pub struct Host {
    pub(super) net: bool,
    pub(super) db: bool,
    pub(super) max_file: Option<usize>,
    resources: Box<storage::Resources>,
    pub io: bool,
    pub gui: bool,
    desktop: Option<Box<desktop::Session>>,
    pub args: Vec<String>,
    pub(super) last_regex: Option<regex::Regex>,
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn check(n: usize, limit: usize) -> Result<(), String> {
    if n > limit {
        Err(format!("automation payload exceeds {limit} bytes"))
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
        left: &mut Budget,
    ) -> Result<Value, String> {
        use Value::{Bool, Int, List, Str};
        if matches!(f, IoReadText | IoWriteText | PathlibExists | OsGetcwd) && !self.io {
            return Err(left.fail(
                Trap::Permission,
                "host filesystem disabled (requires --allow-io)",
            ));
        }
        let limit = if matches!(
            f,
            IoReadText | IoWriteText | IoAppendText | CsvLoads | CsvDumps
        ) {
            self.max_file.unwrap_or(FILE_BYTES)
        } else {
            CAP
        };
        for (index, arg) in args.iter().enumerate() {
            if let Str(s) = arg {
                let path = index == 0 && matches!(f, IoReadText | IoWriteText | IoAppendText);
                check(s.len(), if path { CAP } else { limit })
                    .map_err(|e| left.fail(Trap::Payload, e))?;
                charge(left, s.len())?;
            }
        }
        if extended(f) {
            return self.service(f, args, heap, left);
        }
        Ok(match (f, args) {
            (TkinterForm, [Str(spec)]) => {
                if !self.gui {
                    return Err("desktop disabled (requires --gui)".into());
                }
                let result = desktop::show(&mut self.desktop, spec)?;
                charge(left, result.len())?;
                Str(result)
            }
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
                    .take(limit as u64 + 1)
                    .read_to_string(&mut s)
                    .map_err(err)?;
                check(s.len(), limit).map_err(|e| left.fail(Trap::Payload, e))?;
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
                    if fields > 1_000_000 {
                        return Err(left.fail(Trap::Payload, "CSV field limit"));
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
                        check(total, limit)?;
                        charge(left, s.len() + 1)?;
                        record.push(s.as_bytes());
                    }
                    if record.is_empty() {
                        return Err("empty CSV row".into());
                    }
                    writer.write_record(record).map_err(err)?;
                }
                let out = writer.into_inner().map_err(err)?;
                check(out.len(), limit)?;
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
        let [Value::Str(title), Value::Str(label), cb, rest @ ..] = args else {
            return Err("button expects title, label, callback".into());
        };
        let (secondary, alternate, message) = match rest {
            [] => ("", None, ""),
            [Value::Str(text), action] => (text.as_str(), Some(action), ""),
            [Value::Str(text), action, Value::Str(body)] => {
                (text.as_str(), Some(action), body.as_str())
            }
            _ => return Err("button expects a second label and callback".into()),
        };
        if alternate.is_some() && secondary.trim().is_empty() {
            return Err("button requires a nonempty second label".into());
        }
        for action in std::iter::once(cb).chain(alternate) {
            if !matches!(
                action,
                Value::Function(_) | Value::ClassMethod { .. } | Value::BoundMethod { .. }
            ) {
                return Err("button expects title, label, callback".into());
            }
        }
        let mut child = std::process::Command::new("tclsh")
            .env("ASTRA_WINDOW_TITLE", title)
            .env("ASTRA_WINDOW_LABEL", label)
            .env("ASTRA_WINDOW_SECONDARY", secondary)
            .env("ASTRA_WINDOW_MESSAGE", message)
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
            Some(11) if alternate.is_some() => Ok(alternate.cloned()),
            _ => Err("Tk window failed".into()),
        }
    }
}
fn timestamp(dt: time::OffsetDateTime) -> Result<String, String> {
    dt.format(&time::format_description::well_known::Rfc3339)
        .map_err(err)
}
