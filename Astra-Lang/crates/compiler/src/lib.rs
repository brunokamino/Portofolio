use astra_bytecode::{Instruction, Location, Op, Program, Value};
use astra_syntax::{Binary, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::HashMap;

pub fn compile(statements: &[Stmt]) -> Program {
    let mut compiler = Compiler { program: Program::default(), slots: HashMap::new() };
    for stmt in statements { compiler.statement(stmt); }
    let end = statements.last().map(|s| s.span).unwrap_or(Span { line: 1, column: 1 });
    compiler.emit(Op::Halt, end);
    compiler.program
}

struct Compiler { program: Program, slots: HashMap<String, usize> }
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
    fn slot(&mut self, name: &str) -> usize {
        if let Some(&slot) = self.slots.get(name) { return slot; }
        let slot = self.program.globals.len();
        self.program.globals.push(name.to_owned());
        self.slots.insert(name.to_owned(), slot);
        slot
    }
    fn statement(&mut self, stmt: &Stmt) {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Assign(name, value) => {
                self.expression(value);
                let slot = self.slot(name);
                self.emit(Op::StoreGlobal(slot), span);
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
                for child in then_body { self.statement(child); }
                let finish = self.emit(Op::Jump(0), span);
                self.patch(otherwise);
                self.emit(Op::Pop, span);
                for child in else_body { self.statement(child); }
                self.patch(finish);
            }
            StmtKind::While { condition, body } => {
                let begin = self.program.code.len();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                for child in body { self.statement(child); }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span);
            }
        }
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
                let index = self.program.constants.len();
                self.program.constants.push(value);
                self.emit(Op::Constant(index), span);
            }
            ExprKind::Name(name) => {
                let slot = self.slot(name);
                self.emit(Op::LoadGlobal(slot), span);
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
