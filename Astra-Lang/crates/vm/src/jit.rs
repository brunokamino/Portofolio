//! Bounded per-execution JIT for verified pure numeric reductions.
use super::{Frame, Heap};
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


#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Integer(i64),
    Float(u64),
}
impl Scalar {
    fn read(v: &V) -> Option<Self> {
        match v {
            V::Int(x) => Some(Self::Integer(*x)),
            V::Float(x) if x.is_finite() => Some(Self::Float(x.to_bits())),
            _ => None,
        }
    }

    fn emit(self, b: &mut FunctionBuilder<'_>) -> Reg {
        match self {
            Self::Integer(x) => Reg(b.ins().iconst(types::I64,x),false),
            Self::Float(x) => Reg(b.ins().f64const(Ieee64::with_bits(x)),true),
        }
    }
}

#[derive(PartialEq, Eq)]
enum Input {
    Index,
    Literal(Scalar),
    Field(usize,Scalar),
    // Copy values into the plan. Generated code never dereferences a VM pointer.
    Table(Vec<Scalar>),
}

#[derive(Clone,Copy)]
struct Reg(Value,bool);

impl Reg {
    fn float(self, b: &mut FunctionBuilder<'_>) -> Value {
        if self.1 { self.0 } else { b.ins().fcvt_from_sint(types::F64, self.0) }
    }
}

fn binary(b: &mut FunctionBuilder<'_>, op: Op, x: Reg, y: Reg, failed: &mut Value) -> Option<Reg> {
    let (v,err,float) = if x.1 || y.1 {
        let (a,c) = (x.float(b),y.float(b));
        let z = match op {
            Op::Add => b.ins().fadd(a,c),
            Op::Sub => b.ins().fsub(a,c),
            Op::Mul => b.ins().fmul(a,c),
            _ => return None,
        };
        let abs = b.ins().fabs(z);
        let max = b.ins().f64const(Ieee64::with_bits(f64::MAX.to_bits()));
        let finite = b.ins().fcmp(FloatCC::LessThanOrEqual,abs,max);
        (z,b.ins().icmp_imm(IntCC::Equal,finite,0),true)
    } else {
        let (a,c)=(x.0,y.0);
        let (z, bad)=match op {
            Op::Add => b.ins().sadd_overflow(a,c),
            Op::Sub => b.ins().ssub_overflow(a,c),
            Op::Mul => b.ins().smul_overflow(a,c),
            _ => return None,
        };
        (z,bad,false)
    };
    *failed=b.ins().bor(*failed,err);
    Some(Reg(v,float))
}

// Only acyclic expressions with initialized numeric locals are accepted.
// A receiver can be read through its one guarded field, never as a number.
fn expression(b: &mut FunctionBuilder<'_>, p: &Program, key: &Key, index: Value, failed: &mut Value) -> Option<Reg> {
    let f = &p.functions[key.function];
    let mut locals = [None; 32];
    for (pos,arg) in key.inputs.iter().enumerate() {
        locals[pos] = Some(match arg {
            Input::Index => Reg(index,false),
            Input::Literal(k) => k.emit(b),
            Input::Field(..) => continue,
            Input::Table(values) => {
                let rem = b.ins().urem_imm(index, values.len() as i64);
                let mut x = values[0].emit(b);
                for (i,k) in values.iter().enumerate().skip(1) {
                    let test = b.ins().icmp_imm(IntCC::Equal,rem,i as i64);
                    let next = k.emit(b);
                    if next.1 != x.1 { return None; }
                    x.0=b.ins().select(test,next.0,x.0);
                }
                x
            }
        });
    }
    let (end,body)=f.code.split_last()?;
    if end.op != Op::Return {return None;}
    let mut stack=Vec::with_capacity(body.len());
    let mut ops=body.iter();
    while let Some(ins)=ops.next() {
        match ins.op {
            Op::LoadLocal(0) if matches!(key.inputs.first(),Some(Input::Field(..))) => {
                let Input::Field(field,value) = key.inputs.first()? else {return None};
                if ops.next()?.op != Op::GetAttr(*field) {return None;}
                stack.push(value.emit(b));
            }
            Op::LoadLocal(i) => stack.push((*locals.get(i)?)?),
            Op::StoreLocal(i) if i >= f.arity => *locals.get_mut(i)?=Some(stack.pop()?),
            Op::Constant(k) => stack.push(Scalar::read(&p.constants[k])?.emit(b)),
            op @ (Op::Add | Op::Sub | Op::Mul) => {
                let y=stack.pop()?;
                let x=stack.pop()?;
                stack.push(binary(b,op,x,y,failed)?);
            }
            _ => return None,
        }
    }
    if stack.len() == 1 {stack.pop()} else {None}
}

fn compile(p: &Program, key: &Key) -> Result<Kernel, Box<dyn std::error::Error>> {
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
    let mut error = b.ins().iconst(types::I8,0);
    let value = expression(&mut b,p,key,index,&mut error).ok_or("unsupported expression")?;
    let acc = if key.float {
        Reg(b.ins().bitcast(types::F64,MemFlags::new(),sum),true)
    } else { Reg(sum,false) };
    let result = binary(&mut b,key.combine,acc,value,&mut error).ok_or("unsupported reduction")?;
    if result.1 != key.float { return Err("accumulator changed type".into()); }
    let total = if result.1 { b.ins().bitcast(types::I64,MemFlags::new(),result.0) } else { result.0 };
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
    // User bytecode can only contribute numeric operands and checked operations.
    let entry =
        unsafe { std::mem::transmute::<*const u8, Entry>(module.get_finalized_function(id)) };
    Ok(Kernel {
        module: Some(module),
        entry,
    })
}

#[derive(PartialEq, Eq)]
struct Key {
    owner: Option<usize>,
    ip: usize,
    function: usize,
    inputs: Vec<Input>,
    combine: Op,
    float: bool,
}
struct Site {
    key: Key,
    kernel: Option<Kernel>,
}

#[derive(Default)]
pub(super) struct Engine {
    sites: Vec<Site>,
    pub iterations: u64,
}

pub(super) struct Context<'a> {
    pub heap: &'a Heap,
    pub fields: &'a [usize],
    pub guards: &'a [bool],
    pub methods: &'a [super::MethodCache],
}

impl Context<'_> {
    fn method(&self, p: &Program, id: usize, name: usize) -> Option<(usize,Input)> {
        if self.guards.get(name) == Some(&true) {return None;}
        let (class,shadow)=self.heap.instance_attr(id,*self.fields.get(name)?).ok()?;
        if shadow.is_some() {return None;}
        let function=super::MethodCache::get(self.methods,name,class)?;
        if !matches!(p.classes[class].bind(class,id,function),V::BoundMethod{..}) {return None;}
        let f=&p.functions[function];
        if f.code.len()>48 {return None;}
        let field=f.code.iter().find_map(|ins| match ins.op { Op::GetAttr(k)=>Some(k),_=>None })?;
        if self.guards.get(field)==Some(&true) {return None;}
        let (_,value)=self.heap.instance_attr(id,*self.fields.get(field)?).ok()?;
        Some((function,Input::Field(field,Scalar::read(&value?)?)))
    }
}

impl Engine {
    pub fn reduce(&mut self,p:&Program,ip:usize,globals:&mut [Option<V>],frame:&mut Frame,it:&mut RangeIterator,ctx:Context<'_>)->Option<u64>{
        use Op::*;
        let start=it.next?;
        let stop=it.range.stop;
        if it.range.step!=1 || stop.saturating_sub(start)<4096 {return None;}
        let owner=frame.function;
        let code=&owner.map_or(&p.code,|id| &p.functions[id].code)[ip..];
        let (index,dst,load,acc,store,local)=match (code[0].op,code.get(1)?.op) {
            (ForGlobal(i,_),LoadGlobal(t)) if i!=t => (i,t,LoadGlobal(i),LoadGlobal(t),StoreGlobal(t),false),
            (ForLocal(i,_),LoadLocal(t)) if i!=t => (i,t,LoadLocal(i),LoadLocal(t),StoreLocal(t),true),
            _=>return None,
        };
        let invariant=|op:Op| {
            if op==load || op==acc {return None;}
            match op {
                LoadGlobal(i)=>globals.get(i)?.as_ref(),
                LoadLocal(i)=>frame.locals.get(i)?.as_ref(),
                _=>None,
            }
        };
        let initial=if local {frame.locals[dst].as_ref()?}else{globals[dst].as_ref()?};
        let (initial,float)=match Scalar::read(initial)? {
            Scalar::Integer(v)=>(v,false),
            Scalar::Float(bits)=>(bits as i64,true),
        };
        let binding=invariant(code.get(2)?.op)?;
        let mut pos=3;
        let (function,receiver)=match binding {
            V::Function(id)=>(*id,None),
            V::Instance(id)=>{
                let GetAttr(k)=code.get(pos)?.op else {return None};
                if code.get(pos+1)?.op!=load {return None;}
                let (func,field)=ctx.method(p,*id,k)?;
                pos+=1;
                (func,Some(field))
            }
            _=>return None,
        };
        let f=p.functions.get(function)?;
        if f.generator || !f.defaults.is_empty() || !f.parameter_types.is_empty()
            || f.result_type.is_some() || f.code.len()>48 || !(1..=8).contains(&f.arity) {return None;}
        let offset=usize::from(receiver.is_some());
        let mut inputs=Vec::with_capacity(f.arity);
        inputs.extend(receiver);
        if code.get(pos)?.op==load {
            inputs.push(Input::Index);
            pos+=1;
        } else {
            let V::List(id)=invariant(code.get(pos)?.op)? else {return None};
            let Constant(k)=code.get(pos+2)?.op else {return None};
            let V::Int(n @ 1..=8)=p.constants[k] else {return None};
            if start<0 || code[pos+1].op!=load || code.get(pos+3)?.op!=Mod || code.get(pos+4)?.op!=GetIndex {return None;}
            let values=ctx.heap.list(*id).ok()?.get(..n as usize)?.iter().map(Scalar::read).collect::<Option<Vec<_>>>()?;
            inputs.push(Input::Table(values));
            pos+=5;
        }
        while inputs.len()<f.arity {
            let x=match code.get(pos)?.op {
                Constant(k)=>&p.constants[k],
                op=>invariant(op)?,
            };
            inputs.push(Input::Literal(Scalar::read(x)?));
            pos+=1;
        }
        let tail=code.get(pos..)?.get(..4)?;
        let combine=tail[1].op;
        if inputs.len()!=f.arity || tail[0].op!=Call(f.arity-offset) || !matches!(combine,Add|Sub)
            || tail[2].op!=store || tail[3].op!=Jump(ip) {return None;}
        let key=Key{owner,ip,function,inputs,combine,float};
        let site=match self.sites.iter().position(|s|s.key==key) {
            Some(i)=>&mut self.sites[i],
            None=>{
                if self.sites.len()>=32 {return None;}
                let kernel=compile(p,&key).ok();
                self.sites.push(Site{key,kernel});
                self.sites.last_mut()?
            }
        };
        let kernel=site.kernel.as_ref()?;
        let end=stop.min(start.saturating_add(65536));
        let mut sum=initial;
        // SAFETY: the private module is live, start < end, and the only
        // memory operand is an initialized stack slot. Inputs are snapshots.
        if unsafe {(kernel.entry)(start,end,initial,&mut sum)}!=0 {
            site.kernel=None;
            return None;
        }
        let n=(end-start) as u64;
        let slots=if local{frame.locals.as_mut_slice()}else{globals};
        it.next=Some(end);
        slots[index]=Some(V::Int(end-1));
        slots[dst]=Some(if float {V::Float(f64::from_bits(sum as u64))}else{V::Int(sum)});
        self.iterations+=n;
        Some(n*(pos+4+f.code.len()) as u64)
    }
}
