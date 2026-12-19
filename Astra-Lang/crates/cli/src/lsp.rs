//! Full-document LSP diagnostics on stdio. No source is executed.
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
fn diagnostic(text: &str) -> Vec<Value> {
    match astra_syntax::parse(text) {
        Ok(_) => vec![],
        Err(d) => {
            let line = d.span.line.saturating_sub(1);
            let column = text
                .lines()
                .nth(line)
                .unwrap_or("")
                .chars()
                .take(d.span.column.saturating_sub(1))
                .map(char::len_utf16)
                .sum::<usize>();
            let pos = json!({"line":line,"character":column});
            vec![
                json!({"range":{"start":pos,"end":pos},"severity":1,"source":"astra","message":d.message}),
            ]
        }
    }
}
pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut len = None;
        loop {
            let mut header = String::new();
            if input.read_line(&mut header)? == 0 {
                return Ok(());
            }
            if header.trim().is_empty() {
                break;
            }
            if let Some((key, val)) = header.split_once(':') {
                if key.eq_ignore_ascii_case("content-length") {
                    len = val.trim().parse::<usize>().ok();
                }
            }
        }
        let size = len
            .filter(|n| *n <= 8 * 1024 * 1024)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid LSP size"))?;
        let mut data = vec![0; size];
        std::io::Read::read_exact(&mut input, &mut data)?;
        let msg: Value = serde_json::from_slice(&data)?;
        let id = &msg["id"];
        let reply = match msg["method"].as_str().unwrap_or_default() {
            "initialize" => {
                json!({"jsonrpc":"2.0","id":id,"result":{"capabilities":{"textDocumentSync":1,"completionProvider":{}}}})
            }
            "textDocument/completion" => {
                let names = "class def return if else for while try except finally import from where group select interface implements astra.query astra.dataframe astra.ui astra.python astra.excel astra.orm astra.sqlserver astra.test";
                let items: Vec<_> = names
                    .split_whitespace()
                    .map(|w| json!({"label":w}))
                    .collect();
                json!({"jsonrpc":"2.0","id":id,"result":items})
            }
            "shutdown" => json!({"jsonrpc":"2.0","id":id,"result":null}),
            "exit" => return Ok(()),
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
                let p = &msg["params"];
                let doc = &p["textDocument"];
                let text = doc["text"]
                    .as_str()
                    .or_else(|| p["contentChanges"][0]["text"].as_str())
                    .unwrap_or("");
                json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":doc["uri"],"diagnostics":diagnostic(text)}})
            }
            _ if !id.is_null() => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"unknown method"}})
            }
            _ => continue,
        };
        let body = reply.to_string();
        write!(output, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
        output.flush()?;
    }
}
