//! Isolated JIT laboratory, not linked by the Astra CLI.
//! The input defines one pure function. No module body is executed.
#[path = "../../../crates/vm/src/registers.rs"]
mod registers;
use astra_bytecode::Op;
use cranelift::prelude::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Linkage, Module};
use registers::{Plan, Step};
use std::{env, fs, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: astra-jit-lab FILE ITERATIONS".into());
    }
    let n: i64 = args[2].parse()?;
    if !(1..=100_000_000).contains(&n) {
        return Err("invalid iteration count".into());
    }
    let src = fs::read_to_string(&args[1])?;
    let ast = astra_syntax::parse(&src).map_err(|e| format!("{e:?}"))?;
    let p = astra_compiler::compile(&ast).map_err(|e| format!("{e:?}"))?;
    astra_bytecode::verify(&p).map_err(|_| "invalid bytecode")?;
    let [f] = p.functions.as_slice() else {
        return Err("expected one function".into());
    };
    let plan = Plan::lower(f, &p).ok_or("unsupported function")?;
    if plan.arity > 4 {
        return Err("unsupported arity".into());
    }
    let start = Instant::now();
    let mut module = JITModule::new(JITBuilder::new(default_libcall_names())?);
    let mut ctx = module.make_context();
    let ptr = module.target_config().pointer_type();
    for ty in [types::I64, types::I64, types::I64, types::I64, ptr] {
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
    let out = b.block_params(block)[4];
    let args = b.block_params(block).to_vec();
    let body = b.create_block();
    let done = b.create_block();
    for ty in [types::I64, types::I64] {
        b.append_block_param(body, ty);
    }
    b.append_block_param(done, types::I64);
    b.append_block_param(done, types::I8);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().jump(body, &[zero, zero]);
    b.switch_to_block(body);
    let index = b.block_params(body)[0];
    let sum = b.block_params(body)[1];
    let mut regs = Vec::with_capacity(registers::SIZE);
    regs.push(index);
    regs.extend_from_slice(&args[1..plan.arity]);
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
    let end = b.ins().icmp(IntCC::Equal, next, args[0]);
    let stop = b.ins().bor(error, end);
    b.ins().brif(stop, done, &[total, error], body, &[next, total]);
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
    // SAFETY: the signature above uses the host C ABI, four i64 arguments,
    // one native pointer and an i64 return. Only this fixed wrapper can
    // address memory. The pointer is a live stack slot for every call.
    // The code remains owned by module until after the final invocation.
    let eval: unsafe extern "C" fn(i64, i64, i64, i64, *mut i64) -> i64 =
        unsafe { std::mem::transmute(module.get_finalized_function(id)) };
    eprintln!("compile_us={}", start.elapsed().as_micros());
    let mut total = 0i64;
    // SAFETY: same ABI and lifetime contract as above. The loop bound is
    // positive and at most 100 million, checked before code generation.
    if unsafe { eval(n, 3, 7, 1, &mut total) } != 0 {
        return Err("integer overflow".into());
    }
    println!("{total}");
    Ok(())
}
