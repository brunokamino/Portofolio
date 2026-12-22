//! Isolated worker VMs. Only immutable scalar inputs and static metadata cross threads.
use super::*;
use astra_bytecode::Instruction;
use std::thread;
struct Buffer(Vec<u8>);
impl Write for Buffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > 1024 * 1024 - self.0.len() {
            return Err(std::io::Error::other("parallel output limit"));
        }
        self.0.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn scalar(v: &Value) -> bool {
    matches!(
        v,
        Value::None
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Str(_)
            | Value::Range(_)
    )
}
impl Vm<'_> {
    pub(super) fn parallel(
        &mut self,
        id: usize,
        source: Value,
        location: Location,
        output: &mut impl Write,
    ) -> Result<u64, String> {
        // A range is immutable. Split it by index, without building a parent
        // list or transferring heap references between worker VMs.
        let (count, range, mut values) = if let Value::Range(r) = &source {
            let Value::Int(n) = self.heap.len(std::slice::from_ref(&source))? else {
                return Err("invalid range length".into());
            };
            if n > astra_stdlib::MAX_SEQUENCE_ITEMS as i64 {
                return Err("sequence limit exceeded".into());
            }
            native::charge(&mut self.remaining, n as usize)?;
            (n as usize, Some(*r), Vec::new().into_iter())
        } else {
            let values = self.heap.snapshot(&source, &mut self.remaining)?;
            if !values.iter().all(scalar) {
                return Err("parallel inputs must be scalars".into());
            }
            (values.len(), None, values.into_iter())
        };
        if count == 0 {
            return Ok(0);
        }
        let mut program = self.program.clone();
        let base = program.globals.len();
        program.globals.extend(["$input".into(), "$item".into()]);
        let f = program.constants.len();
        program.constants.push(Value::Function(id));
        program.code = [
            Op::LoadGlobal(base),
            Op::GetIter,
            Op::ForGlobal(base + 1, 8),
            Op::Constant(f),
            Op::LoadGlobal(base + 1),
            Op::Call(1),
            Op::Pop,
            Op::Jump(2),
            Op::Pop,
            Op::Halt,
        ]
        .into_iter()
        .map(|op| Instruction { op, location })
        .collect();
        // No heap IDs from the parent are valid in a child.
        let globals: Vec<_> = self
            .globals
            .iter()
            .map(|slot| {
                slot.clone().filter(|v| {
                    scalar(v)
                        || matches!(
                            v,
                            Value::Function(_)
                                | Value::Class(_)
                                | Value::ClassMethod { .. }
                                | Value::NativeModule(_)
                                | Value::Builtin(_)
                        )
                })
            })
            .collect();
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        let width = count.div_ceil(workers);
        let chunks = (0..count).step_by(width);
        let budget = self.remaining.left.map(|n| n / chunks.len() as u64);
        let results = thread::scope(|scope| {
            let mut jobs = vec![];
            for offset in chunks {
                let mut vm = Vm::new(&program);
                vm.globals[..base].clone_from_slice(&globals);
                vm.globals[base] = Some(if let Some(r) = range {
                    let at = |i: usize| {
                        i64::try_from(r.start as i128 + i as i128 * r.step as i128)
                            .map_err(|_| "parallel range overflow".to_string())
                    };
                    Value::Range(RangeValue {
                        start: at(offset)?,
                        stop: if offset + width >= count {
                            r.stop
                        } else {
                            at(offset + width)?
                        },
                        step: r.step,
                    })
                } else {
                    vm.heap.new_list(values.by_ref().take(width).collect())
                });
                vm.heap.array_limit = self
                    .heap
                    .array_limit
                    .saturating_sub(self.heap.stats().array_bytes)
                    / workers;
                vm.remaining = crate::limits::Budget::new(budget);
                vm.specialize = self.specialize;
                vm.call_limit = self.call_limit;
                vm.object_limit = self.object_limit;
                jobs.push(
                    thread::Builder::new()
                        .spawn_scoped(scope, move || {
                            let mut out = Buffer(vec![]);
                            let stats = vm
                                .execute(&mut out, |_, _, _, _| Ok(()))
                                .map_err(|e| e.to_string())?;
                            Ok::<_, String>((out.0, stats.instructions, vm.remaining.left))
                        })
                        .map_err(|e| e.to_string())?,
                );
            }
            jobs.into_iter()
                .map(|j| j.join().map_err(|_| "worker failed")?)
                .collect::<Result<Vec<_>, String>>()
        })?;
        let mut executed = 0;
        for (bytes, n, remaining) in results {
            if let (Some(left), Some(start), Some(end)) =
                (&mut self.remaining.left, budget, remaining)
            {
                *left -= start - end;
            }
            executed += n;
            output.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        Ok(executed)
    }
}
