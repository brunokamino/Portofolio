//! Keep one Tcl interpreter per VM. Only the fixed script is executable.
//! Requests consist of base64 data records, never Tcl source.
use super::{check, err, CAP};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

pub(super) struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Session {
    fn open() -> Result<Box<Self>, String> {
        let mut child = Command::new("tclsh")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("AstraUI requires tclsh and Tk 8.6: {e}"))?;
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut session = Box::new(Self { child, output });
        session.send(include_bytes!("desktop.tcl"))?;
        Ok(session)
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(bytes)
            .map_err(err)
    }

    fn receive(&mut self) -> Result<String, String> {
        let mut line = String::new();
        (&mut self.output)
            .take(2 * CAP as u64)
            .read_line(&mut line)
            .map_err(err)?;
        if !line.ends_with('\n') {
            return Err("AstraUI unavailable: check Tk, display and form size".into());
        }
        Ok(line.trim_end().to_owned())
    }
}

fn string(v: &Value) -> Result<&str, String> {
    v.as_str()
        .filter(|s| !s.contains('\0'))
        .ok_or_else(|| "expected UI text".into())
}
fn encode(s: &str) -> String {
    format!(":{}", STANDARD.encode(s))
}
fn decode(s: &str) -> Result<String, String> {
    let data = STANDARD
        .decode(s.strip_prefix(':').ok_or("invalid UI response")?)
        .map_err(err)?;
    String::from_utf8(data).map_err(err)
}

pub(super) fn show(slot: &mut Option<Box<Session>>, spec: &str) -> Result<String, String> {
    let form: Value = serde_json::from_str(spec).map_err(err)?;
    let fields = form["fields"].as_array().ok_or("expected fields")?;
    check(fields.len(), 64)?;
    let mut request = format!(
        "{} {} {}\n",
        encode(string(&form["title"])?),
        encode(string(&form["ok"])?),
        encode(string(&form["cancel"])?)
    );
    let mut keys = Vec::new();
    for field in fields {
        let kind = string(&field["kind"])?;
        if !matches!(
            kind,
            "label" | "input" | "text" | "check" | "select" | "password" | "table"
        ) {
            return Err("unknown UI control".into());
        }
        if kind != "label" {
            let key = string(&field["key"])?;
            if key.is_empty() || keys.iter().any(|(k, _)| *k == key) {
                return Err("empty or duplicate field key".into());
            }
            keys.push((key, kind));
        }
        request.push_str(&format!(
            "{} {} {}",
            kind,
            encode(string(&field["label"])?),
            encode(string(&field["value"])?)
        ));
        if kind == "table" {
            let headers = field["headers"].as_array().ok_or("expected headers")?;
            let rows = field["rows"].as_array().ok_or("expected rows")?;
            if headers.is_empty() || headers.len() > 16 || rows.len() > 2000 {
                return Err("table expects 1..16 columns and up to 2000 rows".into());
            }
            request.push_str(&format!(" {}", headers.len()));
            for header in headers {
                request.push(' ');
                request.push_str(&encode(string(header)?));
            }
            for row in rows {
                let cells = row.as_array().ok_or("expected row")?;
                if cells.len() != headers.len() {
                    return Err("row width differs from header".into());
                }
                for cell in cells {
                    request.push(' ');
                    if cell.is_string() {
                        request.push_str(&encode(string(cell)?));
                    } else if cell.is_number() || cell.is_boolean() || cell.is_null() {
                        request.push_str(&encode(&cell.to_string()));
                    } else {
                        return Err("expected scalar table cell".into());
                    }
                }
            }
        }
        if kind == "select" {
            let options = field["options"].as_array().ok_or("expected choices")?;
            if options.is_empty() || options.len() > 500 || !options.contains(&field["value"]) {
                return Err("expected 1..500 choices including initial value".into());
            }
            for option in options {
                request.push(' ');
                request.push_str(&encode(string(option)?));
            }
        }
        request.push('\n');
    }
    request.push_str(".\n");
    let mut session = match slot.take() {
        Some(session) => session,
        None => Session::open()?,
    };
    session.send(request.as_bytes())?;
    let line = session.receive()?;
    let mut parts = line.split_ascii_whitespace();
    let result = match parts.next() {
        Some("cancel") => Value::Null,
        Some("ok") => {
            let mut values = serde_json::Map::new();
            for (key, kind) in keys {
                let v = decode(parts.next().ok_or("missing UI value")?)?;
                values.insert(
                    key.to_owned(),
                    if kind == "check" {
                        json!(v == "1")
                    } else if kind == "table" {
                        json!(v.parse::<usize>().ok())
                    } else {
                        Value::String(v)
                    },
                );
            }
            Value::Object(values)
        }
        _ => return Err("unexpected UI reply".into()),
    };
    if parts.next().is_some() {
        return Err("extra UI data".into());
    }
    *slot = Some(session);
    let text = result.to_string();
    check(text.len(), CAP)?;
    Ok(text)
}
