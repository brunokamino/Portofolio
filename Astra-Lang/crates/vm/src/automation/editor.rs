//! One editor process per VM. Messages are single-line JSON, never Python source.
use super::{err, CAP};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

pub(super) struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Session {
    pub(super) fn start(bin: &str, db: bool) -> Result<Self, String> {
        // Keep the Windows command line small. Only this compiled-in,
        // fixed-size prefix is code. All subsequent messages are JSON.
        let code = include_bytes!("editor.py");
        let bootstrap = format!(
            "import sys;exec(compile(sys.stdin.buffer.read({}),'<AstraPad>','exec'))",
            code.len()
        );
        let mut child = Command::new(bin)
            .args(["-I", "-X", "utf8", "-u", "-c", &bootstrap])
            .arg(std::env::current_exe().map_err(err)?)
            .arg(db.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(err)?;
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut session = Self { child, output };
        let input = session.child.stdin.as_mut().ok_or("editor closed")?;
        input.write_all(code).map_err(err)?;
        Ok(session)
    }

    pub(super) fn exchange(&mut self, msg: &str) -> Result<Option<String>, String> {
        if msg.contains(['\n', '\r']) {
            return Err("expected one editor message".into());
        }
        let input = self.child.stdin.as_mut().ok_or("editor closed")?;
        writeln!(input, "{msg}").map_err(err)?;
        input.flush().map_err(err)?;
        let mut event = String::new();
        let n = self
            .output
            .by_ref()
            .take(CAP as u64 + 2)
            .read_line(&mut event)
            .map_err(err)?;
        if n == 0 {
            if self.child.wait().map_err(err)?.success() {
                return Ok(None);
            }
            return Err("editor exited unexpectedly".into());
        }
        if !event.ends_with('\n') || event.trim_end().len() > CAP {
            return Err("invalid or oversized editor event".into());
        }
        event.truncate(event.trim_end().len());
        Ok(Some(event))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
