//! Incremental execution of append-only, module-free program images.
use super::{Heap, Op, Program, Value, Vm, Write};
#[derive(Default)]
pub struct Session {
    previous: Program,
    globals: Vec<Option<Value>>,
    heap: Heap,
    native: astra_stdlib::State,
}
impl Session {
    pub fn submit(&mut self, p: Program, output: &mut impl Write) -> Result<(), String> {
        let old = &self.previous;
        let ip = old.code.len().saturating_sub(1);
        // Preserve all indices held by live function, class and collection values.
        if !p.modules.is_empty()
            || !p.code.starts_with(&old.code[..ip])
            || !p.functions.starts_with(&old.functions)
            || !p.classes.starts_with(&old.classes)
            || !p.constants.starts_with(&old.constants)
            || !p.keywords.starts_with(&old.keywords)
            || !p.globals.starts_with(&old.globals)
            || !matches!(p.code.last().map(|i| i.op), Some(Op::Halt))
        {
            return Err("session needs append-only code without local imports".into());
        }
        let mut vm = Vm::new(&p)
            .with_step_limit(1_000_000)
            .with_object_limit(100_000);
        vm.frames[0].ip = ip;
        vm.globals[..self.globals.len()].clone_from_slice(&self.globals);
        vm.heap = std::mem::take(&mut self.heap);
        vm.native_state = std::mem::take(&mut self.native);
        if let Err(e) = vm.execute(output, |_, _, _, _| Ok(())) {
            *self = Self::default();
            return Err(format!("{e} (session reset)"));
        }
        self.globals = vm.globals;
        self.heap = vm.heap;
        self.native = vm.native_state;
        self.previous = p;
        Ok(())
    }
}
