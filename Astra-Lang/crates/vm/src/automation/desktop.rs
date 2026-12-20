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

fn number(v: &Value, default: u64, min: u64, max: u64) -> Result<u64, String> {
    if v.is_null() {
        return Ok(default);
    }
    v.as_u64()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("expected UI integer in {min}..={max}"))
}

pub(super) fn show(slot: &mut Option<Box<Session>>, spec: &str) -> Result<String, String> {
    let form: Value = serde_json::from_str(spec).map_err(err)?;
    let fields = form["fields"].as_array().ok_or("expected fields")?;
    check(fields.len(), 64)?;
    let mut request = format!(
        "{} {} {}",
        encode(string(&form["title"])?),
        encode(string(&form["ok"])?),
        encode(string(&form["cancel"])?)
    );
    let width = number(&form["width"], 460, 320, 1920)?;
    let padding = number(&form["padding"], 18, 0, 64)?;
    request.push_str(&format!(" {width} {padding}\n"));
    let mut keys = Vec::new();
    for field in fields {
        let kind = string(&field["kind"])?;
        if kind == "tab" {
            let title = string(&field["label"])?;
            if title.trim().is_empty() {
                return Err("expected tab title".into());
            }
            request.push_str(&format!("tab {}\n", encode(title)));
            continue;
        }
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
        let hint = match field.get("placeholder") {
            Some(value) => string(value)?,
            None => "",
        };
        let color = field["hint_color"].as_str().unwrap_or("#637589");
        if color.len() != 7
            || !color.starts_with('#')
            || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("expected #RRGGBB for hint_color".into());
        }
        let size = number(&field["page_size"], 0, 0, 200)?;
        request.push_str(&format!(" {} {color} {size}", encode(hint)));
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
