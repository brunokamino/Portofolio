//! Builtin calls retain stack roots until the VM has a result or unwinds.
use super::{automation, errors::BuiltinError, limits::Trap, native, Builtin, RangeValue, Value, Vm};

impl Vm<'_> {
    pub(super) fn invoke_builtin(
        &mut self,
        builtin: Builtin,
        first: usize,
    ) -> Result<Value, BuiltinError> {
        let original = self.remaining;
        let mut retried = false;
        let result = loop {
            let args = &self.stack[first + 1..];
            let result = match builtin {
                Builtin::Utility(op) => self.heap.utility(
                    op,
                    args,
                    &mut self.remaining,
                    self.program,
                ),
                Builtin::Tuple | Builtin::Bytes | Builtin::Set => {
                    self.heap.convert(builtin, args, &mut self.remaining)
                }
                Builtin::Exception(tag) => match args {
                    [] => Ok(Value::Exception(tag, String::new())),
                    [Value::Str(s)] => Ok(Value::Exception(tag, s.clone())),
                    _ => {
                        Err("exception expects optional message string".into())
                    }
                },
                Builtin::Range => build_range(args),
                Builtin::Len => self.heap.len(args),
                Builtin::Append => self.heap.append(args),
                Builtin::Keys => self.heap.keys(args),
                Builtin::Native(function) if automation::handles(function) => {
                    self.host.call(
                        function,
                        args,
                        &mut self.heap,
                        &mut self.remaining,
                    )
                }
                Builtin::Native(function) => native::call(
                    function,
                    args,
                    &mut self.heap,
                    &mut self.native_state,
                    &mut self.remaining,
                ),
            };
            // A byte-budget miss occurs before publishing a buffer. Keep arguments
            // on the stack and retry once after tracing every live view.
            if !retried && result.is_err() && self.remaining.trap == Some(Trap::ArrayMemory) {
                self.collect_roots(true);
                self.remaining = original;
                retried = true;
                continue;
            }
            break result;
        };
        result.map_err(|message| {
            let trap = self.remaining.trap.take();
            BuiltinError::new(builtin, &self.host, trap, message)
        })
    }
}

fn build_range(args: &[Value]) -> Result<Value, String> {
    let int = |v: &Value| match v {
        Value::Int(i) => Ok(*i),
        _ => Err("range arguments must be integers".to_owned()),
    };
    let (start, stop, step) = match args {
        [stop] => (0, int(stop)?, 1),
        [start, stop] => (int(start)?, int(stop)?, 1),
        [start, stop, step] => (int(start)?, int(stop)?, int(step)?),
        _ => return Err("range expects 1, 2 or 3 arguments".to_owned()),
    };
    if step == 0 {
        return Err("range step must not be zero".to_owned());
    }
    Ok(Value::Range(RangeValue { start, stop, step }))
}
