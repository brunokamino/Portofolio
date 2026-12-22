//! Translate native failures into Astra exceptions without inspecting user text.
use super::{automation::Host, limits::Trap, FrameExit, Handler, Location, Op, Value, Vm};
use astra_bytecode::{Builtin, NativeFunction as F, NativeModule as M, Utility};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub location: Location,
    pub message: String,
}
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.location.line, self.location.column, self.message
        )
    }
}
impl std::error::Error for RuntimeError {}

#[derive(Clone, Copy, Debug)]
pub(super) enum Exception {
    Value,
    Database,
    Network,
    Os,
    Overflow,
    ZeroDivision,
    Key,
    Index,
}

impl Exception {
    fn name(self) -> &'static str {
        match self {
            Self::Value => "ValueError",
            Self::Database => "DatabaseError",
            Self::Network => "NetworkError",
            Self::Os => "OSError",
            Self::Overflow => "OverflowError",
            Self::ZeroDivision => "ZeroDivisionError",
            Self::Key => "KeyError",
            Self::Index => "IndexError",
        }
    }
}

#[derive(Debug)]
pub(super) struct Fault {
    pub(super) message: String,
    exception: Option<Exception>,
    fallback: bool,
}

impl From<Fault> for String {
    fn from(error: Fault) -> Self {
        error.message
    }
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Self {
            message,
            exception: None,
            fallback: false,
        }
    }
}

impl Fault {
    pub(super) fn raised(kind: Exception, message: &str) -> Self {
        Self {
            message: message.into(),
            exception: Some(kind),
            fallback: false,
        }
    }

    pub(super) fn division() -> Self {
        Self::raised(Exception::ZeroDivision, "division by zero")
    }

    pub(super) fn new(builtin: Builtin, host: &Host, trap: Option<Trap>, message: String) -> Self {
        let fatal = matches!(
            trap,
            Some(Trap::Steps | Trap::Permission | Trap::ArrayMemory)
        );
        let fallback = trap.is_none()
            && (matches!(builtin, Builtin::Native(F::JsonLoads | F::CsvLoads))
                || (host.io && matches!(builtin, Builtin::Native(F::IoReadText))));
        let exception = if fatal {
            None
        } else {
            match builtin {
                Builtin::Utility(Utility::Query | Utility::Sorted) => Some(Exception::Value),
                Builtin::Native(fun) => match fun.module() {
                    M::Sqlite3 if host.db => Some(Exception::Database),
                    M::Http if host.net => Some(Exception::Network),
                    M::Io | M::Csv | M::Pathlib if host.io => Some(Exception::Os),
                    M::Decimal | M::Base64 | M::Ipaddress | M::AstraData => Some(Exception::Value),
                    _ => None,
                },
                _ => None,
            }
        };
        Self {
            message,
            exception,
            fallback,
        }
    }
}

impl Vm<'_> {
    #[cold]
    pub(super) fn handle_builtin(
        &mut self,
        handlers: &mut Vec<Handler>,
        frame: usize,
        error: &Fault,
    ) -> bool {
        if error.fallback {
            if let Some(h) = handlers.last() {
                let code = self.frames[frame]
                    .function
                    .map_or(&self.program.code, |id| &self.program.functions[id].code);
                if h.frame == frame && code[h.target].op == Op::Recover {
                    let h = handlers.pop().unwrap();
                    self.stack.truncate(h.stack_len);
                    self.stack.push(Value::None);
                    self.frames[frame].ip = h.target;
                    return true;
                }
            }
        }
        self.recover(handlers, error)
    }

    #[cold]
    pub(super) fn recover(&mut self, handlers: &mut Vec<Handler>, error: &Fault) -> bool {
        error
            .exception
            .is_some_and(|kind| self.catch_error(handlers, kind, &error.message))
    }

    fn catch_error(&mut self, handlers: &mut Vec<Handler>, kind: Exception, message: &str) -> bool {
        while let Some(h) = handlers.pop() {
            let code = self.frames[h.frame]
                .function
                .map_or(&self.program.code, |id| &self.program.functions[id].code);
            if code[h.target].op != Op::Recover {
                self.unwind(
                    h,
                    Value::Exception(
                        astra_bytecode::exception_tag(kind.name()).unwrap(),
                        message.into(),
                    ),
                );
                return true;
            }
        }
        false
    }
    pub(super) fn unwind(&mut self, handler: Handler, value: Value) {
        // No allocation or GC between popping the payload and rooting it again.
        for frame in self.frames.drain(handler.frame + 1..) {
            if let FrameExit::Generator { id, .. } = frame.exit {
                self.heap.suspend(id, None);
            }
            if let FrameExit::Module(id) = frame.exit {
                self.module_states[id] = 0;
                for (_, slot) in &self.program.modules[id].exports {
                    self.globals[*slot] = None;
                }
            }
        }
        self.stack.truncate(handler.stack_len);
        self.stack.push(value);
        self.frames[handler.frame].ip = handler.target;
    }
    pub(super) fn trace(&self, mut error: RuntimeError) -> RuntimeError {
        for frame in self.frames.iter().rev().take(16) {
            if let Some(f) = frame.function.and_then(|id| self.program.functions.get(id)) {
                if let Some(ins) = f.code.get(frame.ip.saturating_sub(1)) {
                    error.message.push_str(&format!(
                        "\n  at {} ({}:{})",
                        f.name, ins.location.line, ins.location.column
                    ));
                }
            }
        }
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trap_survives_added_sqlite_context() {
        let mut host = Host::default();
        host.db = true;
        let call = Builtin::Native(F::Sqlite3ExecuteMany);
        let message = "rollback added more context".to_owned();
        let error = Fault::new(call, &host, Some(Trap::Steps), message.clone());
        assert!(error.exception.is_none());
        assert!(!error.fallback);
        let ordinary = Fault::new(call, &host, None, message);
        assert!(matches!(ordinary.exception, Some(Exception::Database)));
    }
}
