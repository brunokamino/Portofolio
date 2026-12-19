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
        let values = self.heap.snapshot(&source, &mut self.remaining)?;
        if !values.iter().all(scalar) {
            return Err("parallel inputs must be scalars".into());
        }
        if values.is_empty() {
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
        let chunks = values.chunks(values.len().div_ceil(workers));
        let budget = self.remaining.map(|n| n / chunks.len() as u64);
        let results = thread::scope(|scope| {
            let mut jobs = vec![];
            for chunk in chunks {
                let mut vm = Vm::new(&program);
                vm.globals[..base].clone_from_slice(&globals);
                vm.globals[base] = Some(vm.heap.new_list(chunk.to_vec()));
                vm.remaining = budget;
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
                            Ok::<_, String>((out.0, stats.instructions, vm.remaining))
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
            if let (Some(left), Some(start), Some(end)) = (&mut self.remaining, budget, remaining) {
                *left -= start - end;
            }
            executed += n;
            output.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        Ok(executed)
    }
}
