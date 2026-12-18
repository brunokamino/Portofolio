use astra_bytecode::{Function, Instruction, Location, Op, Program, Value};
use astra_syntax::{Binary, Diagnostic, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::HashMap;

pub fn compile(statements: &[Stmt]) -> Result<Program, Diagnostic> {
    let mut compiler = Compiler { program: Program::default(), slots: HashMap::new(), locals: None, loops: Vec::new() };
    for stmt in statements { compiler.statement(stmt, true)?; }
    let end = statements.last().map(|s| s.span).unwrap_or(Span { line: 1, column: 1 });
    compiler.emit(Op::Halt, end);
    Ok(compiler.program)
}

#[derive(Default)]
struct LocalScope {
    names: Vec<String>,
    slots: HashMap<String, usize>,
}
impl LocalScope {
    fn add(&mut self, name: &str) {
        if !self.slots.contains_key(name) {
            self.slots.insert(name.to_owned(), self.names.len());
            self.names.push(name.to_owned());
        }
    }
    fn collect(&mut self, body: &[Stmt]) {
        for stmt in body {
            match &stmt.kind {
                StmtKind::Assign(name, _) => self.add(name),
                StmtKind::If { then_body, else_body, .. } => {
                    self.collect(then_body);
                    self.collect(else_body);
                }
                StmtKind::While { body, .. } => self.collect(body),
                StmtKind::For { name, body, .. } => { self.add(name); self.collect(body); }
                _ => {}
            }
        }
    }
}
struct LoopScope {
    continue_target: usize,
    breaks: Vec<usize>,
    owns_iterator: bool,
}

struct Compiler {
    program: Program,
    slots: HashMap<String, usize>,
    locals: Option<LocalScope>,
    loops: Vec<LoopScope>,
}
impl Compiler {
    fn emit(&mut self, op: Op, span: Span) -> usize {
        let index = self.program.code.len();
        self.program.code.push(Instruction { op, location: Location { line: span.line, column: span.column } });
        index
    }
    fn patch(&mut self, index: usize) {
        let target = self.program.code.len();
        let instruction = &mut self.program.code[index];
        instruction.op = match instruction.op {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
            _ => unreachable!("only jumps can be patched"),
        };
    }
    fn global_slot(&mut self, name: &str) -> usize {
        if let Some(&slot) = self.slots.get(name) { return slot; }
        let slot = self.program.globals.len();
        self.program.globals.push(name.to_owned());
        self.slots.insert(name.to_owned(), slot);
        slot
    }
    fn local_slot(&self, name: &str) -> Option<usize> {
        self.locals.as_ref().and_then(|scope| scope.slots.get(name).copied())
    }
    fn emit_constant(&mut self, value: Value, span: Span) {
        let index = self.program.constants.len();
        self.program.constants.push(value);
        self.emit(Op::Constant(index), span);
    }
    fn store_name(&mut self, name: &str, span: Span) {
        if let Some(slot) = self.local_slot(name) {
            self.emit(Op::StoreLocal(slot), span);
        } else {
            let slot = self.global_slot(name);
            self.emit(Op::StoreGlobal(slot), span);
        }
    }
    fn patch_breaks(&mut self) {
        let scope = self.loops.pop().expect("loop scope active");
        for jump in scope.breaks { self.patch(jump); }
    }
    fn statement(&mut self, stmt: &Stmt, module_level: bool) -> Result<(), Diagnostic> {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Assign(name, value) => {
                self.expression(value);
                self.store_name(name, span);
            }
            StmtKind::SetIndex { collection, index, value } => {
                // As in Python, evaluate assignment RHS before the target.
                self.expression(value);
                self.expression(collection);
                self.expression(index);
                self.emit(Op::StoreIndex, span);
            }
            StmtKind::Print(args) => {
                for arg in args { self.expression(arg); }
                self.emit(Op::Print(args.len()), span);
            }
            StmtKind::Expr(expr) => { self.expression(expr); self.emit(Op::Pop, span); }
            StmtKind::Pass => {}
            StmtKind::If { condition, then_body, else_body } => {
                self.expression(condition);
                let otherwise = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                for child in then_body { self.statement(child, false)?; }
                let finish = self.emit(Op::Jump(0), span);
                self.patch(otherwise);
                self.emit(Op::Pop, span);
                for child in else_body { self.statement(child, false)?; }
                self.patch(finish);
            }
            StmtKind::While { condition, body } => {
                let begin = self.program.code.len();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                self.loops.push(LoopScope { continue_target: begin, breaks: Vec::new(), owns_iterator: false });
                for child in body { self.statement(child, false)?; }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span);
                // Break jumps past the false-condition cleanup.
                self.patch_breaks();
            }
            StmtKind::For { name, iterable, body } => {
                self.expression(iterable);
                self.emit(Op::GetIter, span);
                let begin = self.program.code.len();
                self.emit(Op::IterNext, span); // iterator, value-or-None, has_item
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span); // has_item
                self.store_name(name, span); // value
                self.loops.push(LoopScope { continue_target: begin, breaks: Vec::new(), owns_iterator: true });
                for child in body { self.statement(child, false)?; }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span); // false flag
                self.emit(Op::Pop, span); // None sentinel
                self.patch_breaks(); // break owns iterator but no flag/sentinel
                self.emit(Op::Pop, span); // iterator
            }
            StmtKind::Break => {
                if self.loops.is_empty() { return Err(Diagnostic::new(span, "break outside loop")); }
                let jump = self.emit(Op::Jump(0), span);
                self.loops.last_mut().expect("loop scope active").breaks.push(jump);
            }
            StmtKind::Continue => {
                let begin = self.loops.last().ok_or_else(|| Diagnostic::new(span, "continue outside loop"))?.continue_target;
                self.emit(Op::Jump(begin), span);
            }
            StmtKind::Def { name, params, body } => {
                if !module_level || self.locals.is_some() {
                    return Err(Diagnostic::new(span, "function definitions must be at module level"));
                }
                self.function(name, params, body, span)?;
            }
            StmtKind::Return(value) => {
                if self.locals.is_none() {
                    return Err(Diagnostic::new(span, "return outside function"));
                }
                if let Some(expr) = value { self.expression(expr); }
                else { self.emit_constant(Value::None, span); }
                let iterators = self.loops.iter().filter(|scope| scope.owns_iterator).count();
                if iterators > 0 { self.emit(Op::DropBelowTop(iterators), span); }
                self.emit(Op::Return, span);
            }
        }
        Ok(())
    }
    fn function(&mut self, name: &str, params: &[String], body: &[Stmt], span: Span) -> Result<(), Diagnostic> {
        let mut locals = LocalScope::default();
        for param in params {
            if locals.slots.contains_key(param) {
                return Err(Diagnostic::new(span, format!("duplicate parameter '{param}'")));
            }
            locals.add(param);
        }
        locals.collect(body);
        // Reserve the global before compiling to support recursion and mutual references.
        let global = self.global_slot(name);
        let module_code = std::mem::take(&mut self.program.code);
        self.locals = Some(locals);
        for stmt in body { self.statement(stmt, false)?; }
        // Falling off the end of any function returns None.
        self.emit_constant(Value::None, span);
        self.emit(Op::Return, span);
        let code = std::mem::replace(&mut self.program.code, module_code);
        let local_names = self.locals.take().expect("function has a local scope").names;
        let id = self.program.functions.len();
        self.program.functions.push(Function { name: name.to_owned(), arity: params.len(), locals: local_names, code });
        self.emit_constant(Value::Function(id), span);
        self.emit(Op::StoreGlobal(global), span);
        Ok(())
    }
    fn expression(&mut self, expr: &Expr) {
        let span = expr.span;
        match &expr.kind {
            ExprKind::Literal(lit) => {
                let value = match lit {
                    Literal::None => Value::None, Literal::Bool(v) => Value::Bool(*v),
                    Literal::Int(v) => Value::Int(*v), Literal::Float(v) => Value::Float(*v),
                    Literal::Str(v) => Value::Str(v.clone()),
                };
                self.emit_constant(value, span);
            }
            ExprKind::Name(name) => {
                if let Some(slot) = self.local_slot(name) {
                    self.emit(Op::LoadLocal(slot), span);
                } else {
                    let slot = self.global_slot(name);
                    self.emit(Op::LoadGlobal(slot), span);
                }
            }
            ExprKind::List(items) => {
                for item in items { self.expression(item); }
                self.emit(Op::BuildList(items.len()), span);
            }
            ExprKind::Dict(entries) => {
                for (key, value) in entries {
                    self.expression(key);
                    self.expression(value);
                }
                self.emit(Op::BuildDict(entries.len()), span);
            }
            ExprKind::Index(collection, index) => {
                self.expression(collection);
                self.expression(index);
                self.emit(Op::GetIndex, span);
            }
            ExprKind::Call(callee, args) => {
                self.expression(callee);
                for arg in args { self.expression(arg); }
                self.emit(Op::Call(args.len()), span);
            }
            ExprKind::Unary(operator, value) => {
                self.expression(value);
                self.emit(match operator { Unary::Neg => Op::Neg, Unary::Pos => Op::Pos, Unary::Not => Op::Not }, span);
            }
            ExprKind::Binary(operator, left, right) => {
                self.expression(left);
                if matches!(operator, Binary::And | Binary::Or) {
                    let jump = self.emit(if *operator == Binary::And { Op::JumpIfFalse(0) } else { Op::JumpIfTrue(0) }, span);
                    self.emit(Op::Pop, span);
                    self.expression(right);
                    self.patch(jump);
                } else {
                    self.expression(right);
                    self.emit(match operator {
                        Binary::Add => Op::Add, Binary::Sub => Op::Sub, Binary::Mul => Op::Mul,
                        Binary::Div => Op::Div, Binary::FloorDiv => Op::FloorDiv, Binary::Mod => Op::Mod,
                        Binary::Eq => Op::Eq, Binary::Ne => Op::Ne, Binary::Lt => Op::Lt,
                        Binary::Le => Op::Le, Binary::Gt => Op::Gt, Binary::Ge => Op::Ge,
                        Binary::And | Binary::Or => unreachable!(),
                    }, span);
                }
            }
        }
    }
}
