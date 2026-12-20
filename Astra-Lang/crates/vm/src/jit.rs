//! Bounded per-execution JIT for verified pure integer reductions.
use super::registers::{Plan, Step};
use astra_bytecode::{Op, Program, RangeIterator, Value as V};
use cranelift::prelude::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Linkage, Module};

type Entry = unsafe extern "C" fn(i64, i64, i64, *mut i64) -> i64;

struct Kernel {
    module: Option<JITModule>,
    entry: Entry,
}

impl Drop for Kernel {
    fn drop(&mut self) {
        // SAFETY: the private entry is never returned to the caller. No invocation
        // can be active while the owning VM drops this kernel.
        if let Some(module) = self.module.take() {
            unsafe { module.free_memory() }
        }
    }
}

fn compile(plan: Plan, literals: &[i64]) -> Result<Kernel, Box<dyn std::error::Error>> {
    let mut module = JITModule::new(JITBuilder::new(default_libcall_names())?);
    let mut ctx = module.make_context();
    let ptr = module.target_config().pointer_type();
    for ty in [types::I64, types::I64, types::I64, ptr] {
        ctx.func.signature.params.push(AbiParam::new(ty));
    }
    ctx.func.signature.returns.push(AbiParam::new(types::I64));
    let id = module.declare_function("eval", Linkage::Local, &ctx.func.signature)?;
    let mut state = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut state);
    let block = b.create_block();
    b.append_block_params_for_function_params(block);
    b.switch_to_block(block);
    b.seal_block(block);
    let out = b.block_params(block)[3];
    let args = b.block_params(block).to_vec();
    let body = b.create_block();
    let done = b.create_block();
    for ty in [types::I64, types::I64] {
        b.append_block_param(body, ty);
    }
    b.append_block_param(done, types::I64);
    b.append_block_param(done, types::I8);
    b.ins().jump(body, &[args[0], args[2]]);
    b.switch_to_block(body);
    let index = b.block_params(body)[0];
    let sum = b.block_params(body)[1];
    let mut regs = Vec::with_capacity(super::registers::SIZE);
    regs.push(index);
    for &k in literals {
        regs.push(b.ins().iconst(types::I64, k));
    }
    let mut failed = b.ins().iconst(types::I8, 0);
    for step in plan.steps {
        let value = match step {
            Step::Literal(k) => b.ins().iconst(types::I64, k),
            Step::Binary(op, x, y) => {
                let (x, y) = (regs[x], regs[y]);
                let (v, overflow) = match op {
                    Op::Add => b.ins().sadd_overflow(x, y),
                    Op::Sub => b.ins().ssub_overflow(x, y),
                    Op::Mul => b.ins().smul_overflow(x, y),
                    _ => return Err("unsupported JIT operator".into()),
                };
                failed = b.ins().bor(failed, overflow);
                v
            }
        };
        regs.push(value);
    }
    let (total, overflow) = b.ins().sadd_overflow(sum, regs[plan.result]);
    let error = b.ins().bor(failed, overflow);
    let next = b.ins().iadd_imm(index, 1);
    let end = b.ins().icmp(IntCC::Equal, next, args[1]);
    let stop = b.ins().bor(error, end);
    b.ins()
        .brif(stop, done, &[total, error], body, &[next, total]);
    b.seal_block(body);
    b.switch_to_block(done);
    b.seal_block(done);
    let result = b.block_params(done)[0];
    let failed = b.block_params(done)[1];
    b.ins().store(MemFlags::new(), result, out, 0);
    let status = b.ins().uextend(types::I64, failed);
    b.ins().return_(&[status]);
    b.finalize();
    module.define_function(id, &mut ctx)?;
    module.finalize_definitions()?;
    // SAFETY: fixed host ABI (start, exclusive stop, initial sum, result pointer).
    // User bytecode can only contribute integer literals and checked operations.
    let entry =
        unsafe { std::mem::transmute::<*const u8, Entry>(module.get_finalized_function(id)) };
    Ok(Kernel {
        module: Some(module),
        entry,
    })
}

struct Site {
    owner: Option<usize>,
    ip: usize,
    function: usize,
    kernel: Option<Kernel>,
}

#[derive(Default)]
pub(super) struct Engine {
    sites: Vec<Site>,
    pub iterations: u64,
}

impl Engine {
    pub fn reduce(
        &mut self,
        p: &Program,
        ip: usize,
        globals: &mut [Option<V>],
        frame: &mut super::Frame,
        it: &mut RangeIterator,
    ) -> Option<u64> {
        use Op::*;
        let start = it.next?;
        let stop = it.range.stop;
        if it.range.step != 1 || stop.saturating_sub(start) < 4096 {
            return None;
        }
        let owner = frame.function;
        let code = &owner.map_or(&p.code, |id| &p.functions[id].code)[ip..];
        let LoadGlobal(binding) = code.get(2)?.op else {
            return None;
        };
        let Some(V::Function(function)) = globals[binding] else {
            return None;
        };
        let (index, dst, store, slots) = match (code[0].op, code[1].op, code.get(3)?.op) {
            (ForGlobal(i, _), LoadGlobal(t), LoadGlobal(x))
                if i == x && i != t && binding != i && binding != t =>
            {
                (i, t, StoreGlobal(t), globals)
            }
            (ForLocal(i, _), LoadLocal(t), LoadLocal(x)) if i == x && i != t => {
                (i, t, StoreLocal(t), frame.locals.as_mut_slice())
            }
            _ => return None,
        };
        let Some(V::Int(initial)) = slots[dst] else {
            return None;
        };
        let f = p.functions.get(function)?;
        let site = match self
            .sites
            .iter()
            .position(|s| s.owner == owner && s.ip == ip && s.function == function)
        {
            Some(i) => &mut self.sites[i],
            None => {
                if self.sites.len() >= 32 {
                    return None;
                }
                let kernel = (|| {
                    let plan = Plan::lower(f, p)?;
                    let mut constants = [0i64; 7];
                    let args = &mut constants[..plan.arity - 1];
                    for (k, ins) in args.iter_mut().zip(&code[4..]) {
                        let Constant(c) = ins.op else { return None };
                        let V::Int(n) = p.constants[c] else {
                            return None;
                        };
                        *k = n;
                    }
                    let end = code.get(4 + args.len()..)?.get(..4)?;
                    if [end[0].op, end[1].op, end[2].op, end[3].op]
                        != [Call(plan.arity), Add, store, Jump(ip)]
                        || plan
                            .steps
                            .iter()
                            .any(|s| matches!(s, Step::Binary(Mod, _, _)))
                    {
                        return None;
                    }
                    compile(plan, args).ok()
                })();
                self.sites.push(Site {
                    owner,
                    ip,
                    function,
                    kernel,
                });
                self.sites.last_mut()?
            }
        };
        let kernel = site.kernel.as_ref()?;
        let end = stop.min(start.saturating_add(65536));
        let mut sum = initial;
        // SAFETY: the matching module is live, start < end, and the only memory
        // operand is this initialized i64. Never commit speculative writes on error.
        if unsafe { (kernel.entry)(start, end, initial, &mut sum) } != 0 {
            site.kernel = None;
            return None;
        }
        let n = (end - start) as u64;
        it.next = Some(end);
        slots[index] = Some(V::Int(end - 1));
        slots[dst] = Some(V::Int(sum));
        self.iterations += n;
        Some(n * (7 + f.arity + f.code.len()) as u64)
    }
}
