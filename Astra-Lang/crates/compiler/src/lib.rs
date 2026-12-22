mod expressions;
mod types;
use astra_syntax::Signature;
mod optimize;
use astra_bytecode::{
    Class, Function, Instruction, Location, Module, NativeModule, Op, Program, Value,
};
use astra_syntax::{Binary, Diagnostic, Expr, ExprKind, Literal, Span, Stmt, StmtKind, Unary};
use std::collections::{BTreeMap, HashMap};

pub fn compile(statements: &[Stmt]) -> Result<Program, Diagnostic> {
    compile_with_modules(statements, &BTreeMap::new())
}

pub fn compile_with_modules(
    statements: &[Stmt],
    sources: &BTreeMap<String, Vec<Stmt>>,
) -> Result<Program, Diagnostic> {
    compile_mode(statements, sources, false)
}
pub fn compile_mode(
    statements: &[Stmt],
    sources: &BTreeMap<String, Vec<Stmt>>,
    typed: bool,
) -> Result<Program, Diagnostic> {
    compile_pages([statements], sources, typed)
}

pub fn compile_pages<B: AsRef<[Stmt]>>(
    pages: impl IntoIterator<Item = B>,
    sources: &BTreeMap<String, Vec<Stmt>>,
    typed: bool,
) -> Result<Program, Diagnostic> {
    let mut compiler = initialized(sources, typed)?;
    let mut end = Span { line: 1, column: 1 };
    for page in pages {
        for stmt in page.as_ref() {
            compiler.statement(stmt, true)?;
            end = stmt.span;
        }
    }
    compiler.emit(Op::Halt, end);
    Ok(compiler.program)
}

/// Emit each page while its arena is borrowed. Module metadata must be ready.
pub fn compile_stream(
    source: &str,
    sources: &BTreeMap<String, Vec<Stmt>>,
    typed: bool,
) -> Result<Program, Diagnostic> {
    let mut compiler = initialized(sources, typed)?;
    let mut end = Span { line: 1, column: 1 };
    astra_syntax::visit_pages(source, |page| {
        for stmt in page {
            compiler.statement(stmt, true)?;
            end = stmt.span;
        }
        Ok(())
    })?;
    compiler.emit(Op::Halt, end);
    Ok(compiler.program)
}

fn initialized(sources: &BTreeMap<String, Vec<Stmt>>, typed: bool) -> Result<Compiler, Diagnostic> {
    let mut compiler = Compiler {
        typed,
        types: Default::default(),
        program: Program::default(),
        strings: HashMap::new(),
        slots: HashMap::new(),
        locals: None,
        base_class: None,
        owner: None,
        loops: Vec::new(),
        try_depth: 0,
        contexts: BTreeMap::new(),
        finalizers: BTreeMap::new(),
        cleaning: false,
        namespace: None,
        module_ids: HashMap::new(),
        imported_types: HashMap::new(),
        protected: HashMap::new(),
    };
    for name in sources.keys() {
        if NativeModule::from_name(name).is_some() {
            return Err(Diagnostic::new(
                Span { line: 1, column: 1 },
                format!("reserved standard module name '{name}'"),
            ));
        }
        compiler
            .module_ids
            .insert(name.clone(), compiler.program.modules.len());
        compiler.program.modules.push(Module {
            name: name.clone(),
            init: 0,
            exports: Vec::new(),
        });
    }
    // Emit class metadata before consumers. The VM still initializes on import.
    let mut pending = sources.iter().collect::<BTreeMap<_, _>>();
    while !pending.is_empty() {
        let ready = pending.iter().find(|(_, body)| {
            !body.iter().any(|stmt| match &stmt.kind {
                StmtKind::Import {
                    module,
                    member: Some(_),
                    ..
                } => pending.contains_key(module),
                _ => false,
            })
        });
        // Ordinary import cycles retain runtime diagnostics. A cyclic base
        // cannot be resolved until its definition exists.
        let (&name, &body) = ready.unwrap_or_else(|| pending.first_key_value().unwrap());
        compiler.compile_module(name, body)?;
        pending.remove(name);
    }
    compiler.types = Default::default();
    compiler.imported_types.clear();
    Ok(compiler)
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
                StmtKind::Typed(name, ..) | StmtKind::Assign(name, _) => self.add(name),
                StmtKind::Unpack(names, _) => {
                    for n in names {
                        self.add(n)
                    }
                }
                StmtKind::With { alias, body, .. } => {
                    self.add(alias);
                    self.add(&format!("$ctx{}:{}", stmt.span.line, stmt.span.column));
                    self.collect(body);
                }
                StmtKind::Import { alias, .. } => self.add(alias),
                StmtKind::Class { name, .. } | StmtKind::Def { name, .. } => self.add(name),
                StmtKind::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    self.collect(then_body);
                    self.collect(else_body);
                }
                StmtKind::Update(target, ..) => {
                    if let ExprKind::Name(n) = &target.kind {
                        self.add(n);
                    }
                }
                StmtKind::Match(_, cases) => {
                    for (_, body) in cases {
                        self.collect(body);
                    }
                }
                StmtKind::Finally { body, cleanup } => {
                    self.collect(body);
                    self.collect(cleanup);
                }
                StmtKind::Try { body, handlers } => {
                    self.collect(body);
                    for h in handlers {
                        if let Some(name) = &h.alias {
                            self.add(name);
                        }
                        self.collect(&h.body);
                    }
                }
                StmtKind::While { body, .. } => self.collect(body),
                StmtKind::For { name, body, .. } => {
                    self.add(name);
                    self.collect(body);
                }
                _ => {}
            }
        }
    }
}
struct LoopScope {
    continue_target: usize,
    breaks: Vec<usize>,
    owns_iterator: bool,
    try_depth: usize,
}

struct Compiler {
    typed: bool,
    types: types::Scope,
    program: Program,
    strings: HashMap<String, usize>,
    slots: HashMap<String, usize>,
    locals: Option<LocalScope>,
    base_class: Option<usize>,
    owner: Option<usize>,
    loops: Vec<LoopScope>,
    try_depth: usize,
    contexts: BTreeMap<usize, String>,
    finalizers: BTreeMap<usize, std::rc::Rc<Vec<Stmt>>>,
    cleaning: bool,
    namespace: Option<String>,
    module_ids: HashMap<String, usize>,
    imported_types: HashMap<String, String>,
    protected: HashMap<String, usize>,
}
impl Compiler {
    fn emit(&mut self, op: Op, span: Span) -> usize {
        let index = self.program.code.len();
        self.program.code.push(Instruction {
            op,
            location: Location {
                line: span.line,
                column: span.column,
            },
        });
        index
    }
    fn patch(&mut self, index: usize) {
        let target = self.program.code.len();
        let instruction = &mut self.program.code[index];
        instruction.op = match instruction.op {
            Op::ForGlobal(slot, _) => Op::ForGlobal(slot, target),
            Op::ForLocal(slot, _) => Op::ForLocal(slot, target),
            Op::Try(_) => Op::Try(target),
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
            _ => unreachable!("only jumps can be patched"),
        };
    }
    fn global_slot(&mut self, name: &str) -> usize {
        if self.namespace.is_none() {
            if let Some(slot) = self.slots.get(name) {
                return *slot;
            }
        }
        let qualified = match &self.namespace {
            Some(namespace) => format!("{namespace}::{name}"),
            None => name.to_owned(),
        };
        if let Some(&slot) = self.slots.get(&qualified) {
            return slot;
        }
        let slot = self.program.globals.len();
        self.program.globals.push(qualified.clone());
        self.slots.insert(qualified, slot);
        slot
    }
    fn local_slot(&self, name: &str) -> Option<usize> {
        self.locals
            .as_ref()
            .and_then(|scope| scope.slots.get(name).copied())
    }
    fn member_name(&self, name: &str) -> String {
        if let Some(owner) = self.protected.get(name) {
            return format!("$protected{owner}:{name}");
        }
        if let Some(owner) = self.owner {
            if name.starts_with("__") && !name.ends_with("__") {
                return format!("$private{owner}:{name}");
            }
        }
        name.to_owned()
    }
    fn attribute(&mut self, name: &str) -> usize {
        if self.protected.contains_key(name) || (name.starts_with("__") && !name.ends_with("__")) {
            return self.string_constant(&self.member_name(name));
        }
        self.string_constant(name)
    }
    fn string_constant(&mut self, name: &str) -> usize {
        if let Some(i) = self.strings.get(name) {
            return *i;
        }
        let index = self.program.constants.len();
        self.program.constants.push(Value::Str(name.to_owned()));
        self.strings.insert(name.to_owned(), index);
        index
    }
    fn constant(&mut self, value: Value) -> usize {
        if let Value::Str(s) = &value {
            if s.len() <= 128 {
                return self.string_constant(s);
            }
        }
        let index = self.program.constants.len();
        self.program.constants.push(value);
        index
    }
    fn emit_constant(&mut self, value: Value, span: Span) {
        let index = self.constant(value);
        self.emit(Op::Constant(index), span);
    }
    fn compile_module(&mut self, name: &str, body: &[Stmt]) -> Result<(), Diagnostic> {
        let root = std::mem::take(&mut self.program.code);
        self.namespace = Some(name.to_owned());
        self.imported_types.clear();
        self.types = Default::default();
        let mut bindings = LocalScope::default();
        bindings.collect(body);
        let exports = bindings
            .names
            .into_iter()
            .map(|name| {
                let slot = self.global_slot(&name);
                (name, slot)
            })
            .collect();
        for stmt in body {
            self.statement(stmt, true)?;
        }
        let span = Span { line: 1, column: 1 };
        self.emit_constant(Value::None, span);
        self.emit(Op::Return, span);
        let code = std::mem::replace(&mut self.program.code, root);
        let init = self.program.functions.len();
        self.program.functions.push(Function {
            parameter_types: vec![],
            result_type: None,
            generator: false,
            name: format!("<module {name}>"),
            defaults: vec![],
            arity: 0,
            locals: vec![],
            code,
        });
        let id = self.module_ids[name];
        self.program.modules[id].exports = exports;
        self.program.modules[id].init = init;
        self.namespace = None;
        Ok(())
    }
    fn store_name(&mut self, name: &str, span: Span) {
        if self.typed {
            self.guard_name(name, span);
        }
        if let Some(slot) = self.local_slot(name) {
            self.emit(Op::StoreLocal(slot), span);
        } else {
            let slot = self.global_slot(name);
            self.emit(Op::StoreGlobal(slot), span);
        }
    }
    fn patch_breaks(&mut self) {
        let scope = self.loops.pop().expect("loop scope active");
        for jump in scope.breaks {
            self.patch(jump);
        }
    }
    fn context_call(&mut self, key: &str, method: &str, span: Span) {
        self.expression(&Expr {
            kind: ExprKind::Name(key.to_owned()),
            span,
        });
        let attr = self.string_constant(method);
        self.emit(Op::GetAttr(attr), span);
        self.emit(Op::Call(0), span);
        if method == "__exit__" {
            self.emit(Op::Pop, span);
            self.emit_constant(Value::None, span);
            self.store_name(key, span);
        }
    }
    fn cleanup(&mut self, block: &[Stmt]) -> Result<(), Diagnostic> {
        self.cleaning = true;
        for child in block {
            if self.program.code.len() > 250_000 {
                return Err(Diagnostic::new(child.span, "expanded finally too large"));
            }
            self.statement(child, false)?;
        }
        self.cleaning = false;
        Ok(())
    }
    fn leave_handlers(&mut self, depth: usize, span: Span) -> Result<(), Diagnostic> {
        let saved = self.try_depth;
        for level in (depth..self.try_depth).rev() {
            self.emit(Op::EndTry, span);
            if let Some(key) = self.contexts.get(&level).cloned() {
                self.context_call(&key, "__exit__", span);
            }
            if let Some(block) = self.finalizers.get(&level).cloned() {
                self.try_depth = level;
                self.cleanup(&block)?;
            }
        }
        self.try_depth = saved;
        Ok(())
    }
    fn unpack(&mut self, names: &[String], span: Span) {
        self.emit(Op::Unpack(names.len()), span);
        for n in names.iter().rev() {
            self.store_name(n, span);
        }
    }
    fn statement(&mut self, stmt: &Stmt, module_level: bool) -> Result<(), Diagnostic> {
        let span = stmt.span;
        if matches!(&stmt.kind, StmtKind::Typed(_, t, None) if t == "$protected") {
            return Err(Diagnostic::new(span, "protected requires class scope"));
        }
        if module_level && !self.imported_types.is_empty() {
            let mut bindings = LocalScope::default();
            bindings.collect(std::slice::from_ref(stmt));
            for name in bindings.names {
                self.imported_types.remove(&name);
            }
        }
        if self.cleaning
            && matches!(
                stmt.kind,
                StmtKind::Return(..)
                    | StmtKind::Yield(..)
                    | StmtKind::Break
                    | StmtKind::Continue
                    | StmtKind::Finally { .. }
            )
        {
            return Err(Diagnostic::new(
                span,
                "control transfer or nested finally inside cleanup is unsupported",
            ));
        }
        if !self.finalizers.is_empty() && matches!(stmt.kind, StmtKind::Yield(..)) {
            return Err(Diagnostic::new(
                span,
                "yield inside try-finally is unsupported",
            ));
        }
        if let StmtKind::SetAttr { name, .. } = &stmt.kind {
            if self.owner.is_none() && name.starts_with("__") && !name.ends_with("__") {
                return Err(Diagnostic::new(
                    span,
                    "private fields require a class scope",
                ));
            }
        }
        if self.typed && module_level && self.namespace.is_none() {
            self.check_calls(stmt)?;
        }
        // Branches rebuild facts independently. Other barriers discard them on exit.
        let barrier = self.typed
            && !matches!(
                stmt.kind,
                StmtKind::Assign(..)
                    | StmtKind::Typed(..)
                    | StmtKind::Return(..)
                    | StmtKind::Print(..)
                    | StmtKind::Pass
            );
        if barrier {
            self.types.inferred.clear();
        }
        match &stmt.kind {
            StmtKind::Unpack(names, e) => {
                self.expression(e);
                self.unpack(names, span);
            }
            StmtKind::Parallel(n, seq, body) => {
                if !module_level || self.namespace.is_some() {
                    return Err(Diagnostic::new(
                        span,
                        "parallel for requires entry module scope",
                    ));
                }
                let id = self.function_body(
                    "<parallel>",
                    std::slice::from_ref(n),
                    &[],
                    body,
                    span,
                    &Signature::default(),
                )?;
                if self.program.functions[id].generator {
                    return Err(Diagnostic::new(span, "parallel body cannot yield"));
                }
                self.expression(seq);
                self.emit(Op::Parallel(id), span);
            }
            StmtKind::Typed(name, ty, value) => {
                if self.typed {
                    self.types.declare(name, ty, span)?;
                }
                if let Some(e) = value {
                    if self.typed {
                        self.types.assign(name, e)?;
                    }
                    self.expression(e);
                    self.store_name(name, span);
                } else {
                    if self.typed {
                        self.types.inferred.remove(name);
                    }
                    self.emit_constant(Value::None, span);
                    if let Some(slot) = self.local_slot(name) {
                        self.emit(Op::StoreLocal(slot), span);
                    } else {
                        let slot = self.global_slot(name);
                        self.emit(Op::StoreGlobal(slot), span);
                    }
                }
            }
            StmtKind::Assign(name, value) => {
                if self.typed {
                    self.types.assign(name, value)?;
                }
                self.expression(value);
                self.store_name(name, span);
            }
            StmtKind::SetIndex {
                collection,
                index,
                value,
            } => {
                // As in Python, evaluate assignment RHS before the target.
                self.expression(value);
                self.expression(collection);
                self.expression(index);
                self.emit(Op::StoreIndex, span);
            }
            StmtKind::SetAttr {
                object,
                name,
                value,
            } => {
                self.expression(value);
                self.expression(object);
                let attr = self.attribute(name);
                self.emit(Op::StoreAttr(attr), span);
            }
            StmtKind::Import {
                module,
                alias,
                member,
            } => {
                if let Some(module) = NativeModule::from_name(module) {
                    self.emit_constant(Value::NativeModule(module), span);
                } else {
                    let id = *self.module_ids.get(module).ok_or_else(|| {
                        Diagnostic::new(span, format!("module '{module}' not found"))
                    })?;
                    self.emit(Op::ImportModule(id), span);
                }
                if let Some(name) = member {
                    let id = self.string_constant(name);
                    self.emit(Op::GetAttr(id), span);
                }
                if module_level {
                    if let Some(member) = member {
                        self.imported_types
                            .insert(alias.clone(), format!("{module}::{member}"));
                    }
                }
                self.store_name(alias, span);
            }
            StmtKind::Class {
                variants,
                interface,
                implements,
                name,
                parent,
                mixins,
                modifiers,
                body,
            } => {
                if !module_level {
                    return Err(Diagnostic::new(span, "classes must be at module level"));
                }
                let base_id = if let Some(base) = parent {
                    let key = self
                        .namespace
                        .as_ref()
                        .map(|n| format!("{n}::{base}"))
                        .unwrap_or_else(|| base.clone());
                    let key = self.imported_types.get(base).unwrap_or(&key);
                    let parent = self
                        .program
                        .classes
                        .iter()
                        .rposition(|c| &c.name == key)
                        .ok_or_else(|| {
                            Diagnostic::new(
                                span,
                                "base class must be declared earlier in this module or imported",
                            )
                        })?;
                    Some(parent)
                } else {
                    None
                };
                if *interface && (base_id.is_some() || !implements.is_empty()) {
                    return Err(Diagnostic::new(span, "interfaces cannot extend classes"));
                }
                if base_id.is_some_and(|i| self.program.classes[i].interface) {
                    return Err(Diagnostic::new(span, "use implements for an interface"));
                }
                let mut bases: Vec<_> = base_id.into_iter().collect();
                for n in mixins {
                    let key = self
                        .namespace
                        .as_ref()
                        .map(|ns| format!("{ns}::{n}"))
                        .unwrap_or_else(|| n.clone());
                    let key = self.imported_types.get(n).unwrap_or(&key);
                    let i = self
                        .program
                        .classes
                        .iter()
                        .rposition(|c| &c.name == key)
                        .ok_or_else(|| Diagnostic::new(span, "unknown additional base"))?;
                    bases.push(i);
                }
                let order = astra_bytecode::ClassRules::linearize(&self.program.classes, &bases)
                    .map_err(|e| Diagnostic::new(span, e))?;
                let mut rules = astra_bytecode::ClassRules {
                    bases,
                    order,
                    sealed: modifiers.iter().any(|m| m == "final"),
                    generic: modifiers.iter().any(|m| m == "generic"),
                    abstract_class: modifiers.iter().any(|m| m == "abstract"),
                    ..Default::default()
                };
                let mut contracts = vec![];
                for &i in &rules.bases {
                    for &contract in &self.program.classes[i].contracts {
                        if !contracts.contains(&contract) {
                            contracts.push(contract);
                        }
                    }
                }
                for n in implements {
                    let key = self
                        .namespace
                        .as_ref()
                        .map(|ns| format!("{ns}::{n}"))
                        .unwrap_or_else(|| n.clone());
                    let key = self.imported_types.get(n).unwrap_or(&key);
                    let i = self
                        .program
                        .classes
                        .iter()
                        .rposition(|c| &c.name == key && c.interface)
                        .ok_or_else(|| Diagnostic::new(span, format!("unknown interface {n}")))?;
                    if contracts.contains(&i) {
                        return Err(Diagnostic::new(span, "duplicate interface"));
                    }
                    contracts.push(i);
                }
                self.owner = Some(self.program.classes.len());
                self.protected.clear();
                for &i in &rules.bases {
                    for (field, owner) in &self.program.classes[i].rules.protected {
                        if self
                            .protected
                            .insert(field.clone(), *owner)
                            .is_some_and(|n| n != *owner)
                        {
                            return Err(Diagnostic::new(span, "ambiguous protected member"));
                        }
                    }
                }
                for child in body {
                    let key = match &child.kind {
                        StmtKind::Typed(n, t, None) if t == "$protected" => n,
                        StmtKind::Def {
                            name, decorators, ..
                        } if matches!(decorators.as_slice(), [d] if d == "protected") => name,
                        _ => continue,
                    };
                    if *interface || key.starts_with("__") {
                        return Err(Diagnostic::new(child.span, "invalid protected declaration"));
                    }
                    self.protected
                        .entry(key.clone())
                        .or_insert(self.program.classes.len());
                }
                rules.protected = self
                    .protected
                    .iter()
                    .map(|(k, v)| (k.clone(), *v))
                    .collect();
                rules.protected.sort();
                let mut properties: Vec<astra_bytecode::Property> = vec![];
                let mut statics = vec![];
                let mut class_methods = vec![];
                let mut methods: Vec<(String, usize)> = Vec::new();
                for stmt in body {
                    match &stmt.kind {
                        StmtKind::Def {
                            name: method,
                            hints,
                            decorators,
                            params,
                            defaults,
                            body,
                        } => {
                            if *interface
                                && (!decorators.is_empty()
                                    || !matches!(body.as_slice(),[s] if matches!(s.kind,StmtKind::Pass))
                                    || method.starts_with("__"))
                            {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "interface requires public instance method stubs with pass",
                                ));
                            }
                            let required =
                                matches!(decorators.as_slice(), [d] if d == "abstractmethod");
                            let sealed = matches!(decorators.as_slice(), [d] if d == "final");
                            if required {
                                if !matches!(body.as_slice(), [s] if matches!(s.kind, StmtKind::Pass))
                                {
                                    return Err(Diagnostic::new(
                                        stmt.span,
                                        "abstract method requires pass",
                                    ));
                                }
                                rules.required.push(self.member_name(method));
                            }
                            if sealed {
                                rules.finals.push(self.member_name(method));
                            }
                            if method == "__init__" && modifiers.iter().any(|m| m == "dataclass") {
                                rules.fields = params.iter().skip(1).cloned().collect();
                            }
                            let getter = matches!(decorators.as_slice(),[d] if d=="property");
                            let setter = matches!(decorators.as_slice(),[d] if d.strip_suffix(".setter")==Some(method));
                            if (getter || setter)
                                && (method == "__init__"
                                    || params.len() != if getter { 1 } else { 2 }
                                    || !defaults.is_empty())
                            {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "invalid property signature",
                                ));
                            }
                            let member = self.member_name(method);
                            let is_static =
                                matches!(decorators.as_slice(),[d] if d=="staticmethod");
                            let is_class = matches!(decorators.as_slice(),[d] if d=="classmethod");
                            if is_class && method == "__init__" {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "initializer cannot be a class method",
                                ));
                            }
                            if is_static && method == "__init__" {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "initializer cannot be static",
                                ));
                            }
                            self.base_class = if is_static { None } else { base_id };
                            if !decorators.is_empty()
                                && !is_static
                                && !is_class
                                && !matches!(decorators.as_slice(), [d] if d == "protected")
                                && !required
                                && !sealed
                                && !getter
                                && !setter
                            {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "method decorators are unsupported",
                                ));
                            }
                            if params.is_empty() && !is_static {
                                return Err(Diagnostic::new(
                                    stmt.span,
                                    "method requires a receiver parameter",
                                ));
                            }
                            if methods.iter().any(|(n, _)| *n == member)
                                || (!setter && properties.iter().any(|p| p.name == member))
                            {
                                return Err(Diagnostic::new(stmt.span, "duplicate method"));
                            }
                            let id = self.function_body(
                                &format!("{name}.{method}"),
                                params,
                                defaults,
                                body,
                                stmt.span,
                                hints,
                            )?;
                            if getter {
                                properties.push(astra_bytecode::Property {
                                    name: member,
                                    get: id,
                                    set: None,
                                });
                                continue;
                            }
                            if setter {
                                let prop = properties
                                    .iter_mut()
                                    .find(|p| p.name == member && p.set.is_none())
                                    .ok_or_else(|| {
                                        Diagnostic::new(
                                            stmt.span,
                                            "setter requires a preceding getter without setter",
                                        )
                                    })?;
                                prop.set = Some(id);
                                continue;
                            }
                            if is_static {
                                statics.push(id);
                            }
                            if is_class {
                                class_methods.push(id);
                            }
                            methods.push((member, id));
                        }
                        StmtKind::Pass => {}
                        StmtKind::Typed(_, t, None) if t == "$protected" => {}
                        _ => {
                            return Err(Diagnostic::new(
                                stmt.span,
                                "class supports methods and pass only",
                            ))
                        }
                    }
                }
                self.base_class = None;
                self.owner = None;
                self.protected.clear();
                for &index in &rules.order {
                    let parent = &self.program.classes[index];
                    let inherited = |id: usize| {
                        parent.rules.bases.iter().any(|&base| {
                            let b = &self.program.classes[base];
                            b.methods.iter().any(|(_, f)| *f == id)
                                || b.properties.iter().any(|p| p.get == id)
                        })
                    };
                    for prop in &parent.properties {
                        if inherited(prop.get) {
                            continue;
                        }
                        if !methods.iter().any(|(m, _)| m == &prop.name)
                            && !properties.iter().any(|p| p.name == prop.name)
                        {
                            properties.push(prop.clone());
                        }
                    }
                    for (n, id) in &parent.methods {
                        if inherited(*id) {
                            continue;
                        }
                        if parent.rules.finals.contains(n) {
                            if methods.iter().any(|(m, _)| m == n)
                                || properties.iter().any(|p| &p.name == n)
                            {
                                return Err(Diagnostic::new(span, "cannot override final method"));
                            }
                            rules.finals.push(n.clone());
                        }
                        if !methods.iter().any(|(m, _)| m == n)
                            && !properties.iter().any(|p| &p.name == n)
                        {
                            if parent.rules.required.contains(n) {
                                rules.required.push(n.clone());
                            }
                            if parent.statics.contains(id) {
                                statics.push(*id);
                            }
                            if parent.class_methods.contains(id) {
                                class_methods.push(*id);
                            }
                            methods.push((n.clone(), *id));
                        }
                    }
                }
                let id = self.program.classes.len();
                rules.abstract_class |= !rules.required.is_empty();
                if rules.sealed && rules.abstract_class {
                    return Err(Diagnostic::new(span, "abstract class cannot be final"));
                }
                self.program.classes.push(Class {
                    rules,
                    variants: variants.clone(),
                    interface: *interface,
                    contracts,
                    properties,
                    parent: base_id,
                    statics,
                    class_methods,
                    name: self
                        .namespace
                        .as_ref()
                        .map(|n| format!("{n}::{name}"))
                        .unwrap_or_else(|| name.clone()),
                    methods,
                });
                self.program.classes[id]
                    .validate_members(&self.program, id)
                    .map_err(|e| Diagnostic::new(span, e))?;
                for hook in modifiers.iter().filter_map(|m| m.strip_prefix("meta:")) {
                    self.expression(&Expr {
                        span,
                        kind: ExprKind::Name(hook.to_owned()),
                    });
                    let attr = self.string_constant("prepare");
                    self.emit(Op::GetAttr(attr), span);
                    self.emit_constant(Value::Class(id), span);
                    self.emit(Op::Call(1), span);
                    self.emit(Op::Pop, span);
                }
                self.emit_constant(Value::Class(id), span);
                self.store_name(name, span);
            }
            StmtKind::Print(args) => {
                for arg in args {
                    self.expression(arg);
                }
                self.emit(Op::Print(args.len()), span);
            }
            StmtKind::Expr(expr) => {
                self.expression(expr);
                self.emit(Op::Pop, span);
            }
            StmtKind::Pass => {}
            StmtKind::With {
                manager,
                alias,
                body,
            } => {
                let key = format!("$ctx{}:{}", span.line, span.column);
                self.expression(manager);
                self.store_name(&key, span);
                self.context_call(&key, "__enter__", span);
                self.store_name(alias, span);
                let catch = self.emit(Op::Try(0), span);
                self.contexts.insert(self.try_depth, key.clone());
                self.try_depth += 1;
                for child in body {
                    self.statement(child, false)?;
                }
                self.try_depth -= 1;
                self.contexts.remove(&self.try_depth);
                self.emit(Op::EndTry, span);
                self.context_call(&key, "__exit__", span);
                let finish = self.emit(Op::Jump(0), span);
                self.patch(catch);
                self.context_call(&key, "__exit__", span);
                self.emit(Op::Raise, span);
                self.patch(finish);
            }
            StmtKind::Raise(value) => {
                self.expression(value);
                self.emit(Op::Raise, span);
            }
            StmtKind::Yield(expr) => {
                if self.locals.is_none() {
                    return Err(Diagnostic::new(span, "yield outside function"));
                }
                self.expression(expr);
                self.emit(Op::Yield, span);
            }
            StmtKind::Update(target, op, rhs) => self.update(target, *op, rhs),
            StmtKind::Match(subject, cases) => {
                self.expression(subject);
                let mut ends = Vec::new();
                let mut fallback = false;
                let mut branches = types::Branches::default();
                for (pat, block) in cases {
                    let skip = if let Some(p) = pat {
                        self.emit(Op::Dup, span);
                        self.expression(p);
                        self.emit(Op::Eq, span);
                        let j = self.emit(Op::JumpIfFalse(0), span);
                        self.emit(Op::Pop, span);
                        Some(j)
                    } else {
                        fallback = true;
                        None
                    };
                    self.emit(Op::Pop, span);
                    for s in block {
                        self.statement(s, false)?;
                    }
                    if self.typed {
                        branches.finish_arm(&mut self.types);
                    }
                    ends.push(self.emit(Op::Jump(0), span));
                    if let Some(j) = skip {
                        self.patch(j);
                        self.emit(Op::Pop, span);
                    }
                }
                if !fallback {
                    self.emit(Op::Pop, span);
                } else if self.typed {
                    branches.join(&mut self.types);
                }
                for j in ends {
                    self.patch(j);
                }
            }
            StmtKind::Finally { body, cleanup } => {
                let catch = self.emit(Op::Try(0), span);
                self.finalizers
                    .insert(self.try_depth, std::rc::Rc::new(cleanup.clone()));
                self.try_depth += 1;
                for child in body {
                    self.statement(child, false)?;
                }
                self.try_depth -= 1;
                self.finalizers.remove(&self.try_depth);
                self.emit(Op::EndTry, span);
                self.cleanup(cleanup)?;
                let done = self.emit(Op::Jump(0), span);
                self.patch(catch);
                self.cleanup(cleanup)?;
                self.emit(Op::Raise, span);
                self.patch(done);
            }
            StmtKind::Try { body, handlers } => {
                let catch = self.emit(Op::Try(0), span);
                self.try_depth += 1;
                for child in body {
                    self.statement(child, false)?;
                }
                self.try_depth -= 1;
                self.emit(Op::EndTry, span);
                let mut finishes = vec![self.emit(Op::Jump(0), span)];
                self.patch(catch);
                for h in handlers {
                    if self.typed {
                        self.types.inferred.clear();
                    }
                    let skip =
                        if let Some(tag) = &h.name {
                            self.emit(
                                Op::IsException(astra_bytecode::exception_tag(tag).ok_or_else(
                                    || Diagnostic::new(span, "unknown exception type"),
                                )?),
                                span,
                            );
                            let j = self.emit(Op::JumpIfFalse(0), span);
                            self.emit(Op::Pop, span);
                            Some(j)
                        } else {
                            None
                        };
                    if let Some(n) = &h.alias {
                        self.store_name(n, span);
                    } else {
                        self.emit(Op::Pop, span);
                    }
                    for child in &h.body {
                        self.statement(child, false)?;
                    }
                    finishes.push(self.emit(Op::Jump(0), span));
                    if let Some(j) = skip {
                        self.patch(j);
                        self.emit(Op::Pop, span);
                    }
                }
                if handlers.last().is_some_and(|h| h.name.is_some()) {
                    self.emit(Op::Raise, span);
                }
                for j in finishes {
                    self.patch(j);
                }
            }
            StmtKind::If {
                condition,
                then_body,
                else_body,
            } => {
                self.expression(condition);
                let otherwise = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                for child in then_body {
                    self.statement(child, false)?;
                }
                let finish = self.emit(Op::Jump(0), span);
                self.patch(otherwise);
                self.emit(Op::Pop, span);
                let mut branches = types::Branches::default();
                if self.typed {
                    branches.finish_arm(&mut self.types);
                }
                for child in else_body {
                    self.statement(child, false)?;
                }
                if self.typed {
                    branches.finish_arm(&mut self.types);
                    branches.join(&mut self.types);
                }
                self.patch(finish);
            }
            StmtKind::While { condition, body } => {
                let begin = self.program.code.len();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0), span);
                self.emit(Op::Pop, span);
                self.loops.push(LoopScope {
                    try_depth: self.try_depth,
                    continue_target: begin,
                    breaks: Vec::new(),
                    owns_iterator: false,
                });
                for child in body {
                    self.statement(child, false)?;
                }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.emit(Op::Pop, span);
                // Break jumps past the false-condition cleanup.
                self.patch_breaks();
            }
            StmtKind::For {
                name,
                iterable,
                body,
            } => {
                self.expression(iterable);
                self.emit(Op::GetIter, span);
                let begin = self.program.code.len();
                // Keep the iterator on both edges so break and exhaustion share cleanup.
                let step = if let Some(slot) = self.local_slot(name) {
                    Op::ForLocal(slot, 0)
                } else {
                    Op::ForGlobal(self.global_slot(name), 0)
                };
                let exit = self.emit(step, span);
                if self.typed {
                    self.types.inferred.remove(name);
                    if self.types.declared.contains_key(name) {
                        let load = match step {
                            Op::ForLocal(i, _) => Op::LoadLocal(i),
                            Op::ForGlobal(i, _) => Op::LoadGlobal(i),
                            _ => unreachable!(),
                        };
                        self.emit(load, span);
                        self.guard_name(name, span);
                        self.emit(Op::Pop, span);
                    }
                }
                self.loops.push(LoopScope {
                    try_depth: self.try_depth,
                    continue_target: begin,
                    breaks: Vec::new(),
                    owns_iterator: true,
                });
                for child in body {
                    self.statement(child, false)?;
                }
                self.emit(Op::Jump(begin), span);
                self.patch(exit);
                self.patch_breaks();
                self.emit(Op::Pop, span); // iterator
            }
            StmtKind::Break => {
                let scope = self
                    .loops
                    .last()
                    .ok_or_else(|| Diagnostic::new(span, "break outside loop"))?;
                self.leave_handlers(scope.try_depth, span)?;
                let jump = self.emit(Op::Jump(0), span);
                self.loops
                    .last_mut()
                    .expect("loop scope active")
                    .breaks
                    .push(jump);
            }
            StmtKind::Continue => {
                let scope = self
                    .loops
                    .last()
                    .ok_or_else(|| Diagnostic::new(span, "continue outside loop"))?;
                let begin = scope.continue_target;
                self.leave_handlers(scope.try_depth, span)?;
                self.emit(Op::Jump(begin), span);
            }
            StmtKind::Def {
                name,
                hints,
                decorators,
                params,
                defaults,
                body,
            } => {
                if !module_level || self.locals.is_some() {
                    return Err(Diagnostic::new(
                        span,
                        "function definitions must be at module level",
                    ));
                }
                for d in decorators {
                    self.expression(&Expr {
                        span,
                        kind: ExprKind::Name(d.clone()),
                    });
                }
                let id = self.function_body(name, params, defaults, body, span, hints)?;
                if self.typed && decorators.is_empty() && self.namespace.is_none() {
                    self.types.calls.insert(name.clone(), id);
                }
                self.emit_constant(Value::Function(id), span);
                for _ in decorators {
                    self.emit(Op::Call(1), span);
                }
                self.store_name(name, span);
            }
            StmtKind::Return(value) => {
                if self.locals.is_none() {
                    return Err(Diagnostic::new(span, "return outside function"));
                }
                if let Some(expr) = value {
                    self.expression(expr);
                } else {
                    self.emit_constant(Value::None, span);
                }
                self.leave_handlers(0, span)?;
                let iterators = self
                    .loops
                    .iter()
                    .filter(|scope| scope.owns_iterator)
                    .count();
                if iterators > 0 {
                    self.emit(Op::DropBelowTop(iterators), span);
                }
                if self.typed {
                    self.types.check_return(value.as_ref(), span)?;
                    self.guard_result(span);
                }
                self.emit(Op::Return, span);
            }
        }
        if barrier && !matches!(stmt.kind, StmtKind::If { .. } | StmtKind::Match(..)) {
            self.types.inferred.clear();
        }
        Ok(())
    }
    fn function_body(
        &mut self,
        name: &str,
        params: &[String],
        defaults: &[Literal],
        body: &[Stmt],
        span: Span,
        hints: &Signature,
    ) -> Result<usize, Diagnostic> {
        let mut locals = LocalScope::default();
        for param in params {
            if locals.slots.contains_key(param) {
                return Err(Diagnostic::new(
                    span,
                    format!("duplicate parameter '{param}'"),
                ));
            }
            locals.add(param);
        }
        // Bind generic calls independently. A hidden local preserves the original
        // type even after the parameter is assigned or the generator is suspended.
        let binding = hints.params.iter().position(|t| t.as_deref() == Some("$T"));
        if self.typed && binding.is_some() {
            locals.add("$T");
        }
        locals.collect(body);
        let module_code = std::mem::take(&mut self.program.code);
        self.locals = Some(locals);
        let outer = std::mem::take(&mut self.types);
        if self.typed {
            self.types.result = hints.result.clone();
            if let Some(i) = binding {
                self.emit(Op::LoadLocal(i), span);
                self.emit(Op::StoreLocal(params.len()), span);
            }
            for (i, (param, hint)) in params.iter().zip(&hints.params).enumerate() {
                if let Some(t) = hint {
                    let default = i
                        .checked_sub(params.len().saturating_sub(defaults.len()))
                        .and_then(|j| defaults.get(j));
                    self.types.parameter(param, t, default, span)?;
                    self.emit(Op::LoadLocal(i), span);
                    self.guard_name(param, span);
                    self.emit(Op::Pop, span);
                }
            }
        }
        for stmt in body {
            self.statement(stmt, false)?;
        }
        // Falling off the end of any function returns None.
        self.emit_constant(Value::None, span);
        if self.typed {
            self.guard_result(span);
        }
        self.types = outer;
        self.emit(Op::Return, span);
        let mut code = std::mem::replace(&mut self.program.code, module_code);
        let generator = code.iter().any(|i| i.op == Op::Yield);
        if generator && name.ends_with(".__init__") {
            return Err(Diagnostic::new(span, "initializer cannot yield"));
        }
        optimize::reachable(&mut code);
        let local_names = self
            .locals
            .take()
            .expect("function has a local scope")
            .names;
        let id = self.program.functions.len();
        self.program.functions.push(Function {
            parameter_types: if hints.params.iter().any(Option::is_some) {
                hints.params.clone()
            } else {
                vec![]
            },
            result_type: hints.result.clone(),
            generator,
            name: name.to_owned(),
            defaults: defaults
                .iter()
                .map(|v| match v {
                    Literal::None => Value::None,
                    Literal::Bool(x) => Value::Bool(*x),
                    Literal::Int(x) => Value::Int(*x),
                    Literal::Float(x) => Value::Float(*x),
                    Literal::Str(x) => Value::Str(x.clone()),
                })
                .collect(),
            arity: params.len(),
            locals: local_names,
            code,
        });
        Ok(id)
    }
    fn call(&mut self, callee: &Expr, args: &[Expr], keywords: &[String], piped: bool, span: Span) {
        self.expression(callee);
        // The incoming value was evaluated before the stage and becomes argument zero.
        if piped {
            self.emit(Op::Rotate2, span);
        }
        self.arguments(args, keywords, piped, span);
    }
    fn arguments(&mut self, args: &[Expr], keywords: &[String], piped: bool, span: Span) {
        for arg in args {
            self.expression(arg);
        }
        let count = args.len() + usize::from(piped);
        if keywords.is_empty() {
            self.emit(Op::Call(count), span);
        } else {
            let id = self.program.keywords.len();
            self.program.keywords.push(keywords.to_vec());
            self.emit(Op::CallKw(count, id), span);
        }
    }
    fn expression(&mut self, expr: &Expr) {
        let span = expr.span;
        if matches!(expr.kind, ExprKind::Binary(..) | ExprKind::Unary(..)) {
            if let Some(n) = optimize::integer(expr) {
                self.emit_constant(Value::Int(n), span);
                return;
            }
        }
        match &expr.kind {
            ExprKind::Literal(lit) => {
                let value = match lit {
                    Literal::None => Value::None,
                    Literal::Bool(v) => Value::Bool(*v),
                    Literal::Int(v) => Value::Int(*v),
                    Literal::Float(v) => Value::Float(*v),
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
            ExprKind::Lambda(params, body) => self.anonymous(params, body, None),
            ExprKind::Comprehension {
                source,
                names,
                item,
                filter,
            } => {
                self.anonymous(&["$iter".into()], item, Some((names, filter.as_deref())));
                self.expression(source);
                self.emit(Op::Call(1), span);
            }
            ExprKind::Slice(obj, parts) => {
                self.expression(obj);
                for p in parts.iter() {
                    self.expression(p);
                }
                self.emit(Op::Slice, span);
            }
            ExprKind::Format(parts) => {
                for part in parts {
                    self.expression(part);
                }
                self.emit(Op::Format(parts.len()), span);
            }
            ExprKind::List(items) => {
                for item in items {
                    self.expression(item);
                }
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
                if let (ExprKind::Name(a), ExprKind::Name(b)) = (&collection.kind, &index.kind) {
                    if self.local_slot(a).is_none() && self.local_slot(b).is_none() {
                        let first = self.global_slot(a);
                        let second = self.global_slot(b);
                        self.emit(Op::IndexGlobals(first, second), span);
                        return;
                    }
                }
                self.expression(collection);
                self.expression(index);
                self.emit(Op::GetIndex, span);
            }
            ExprKind::Attr(object, name) => {
                self.expression(object);
                let attr = self.attribute(name);
                self.emit(Op::GetAttr(attr), span);
            }
            ExprKind::Call(callee, args, keywords) => {
                if let (Some(owner), ExprKind::Attr(receiver, n)) = (self.owner, &callee.kind) {
                    if self.base_class.is_some()
                        && matches!(&receiver.kind,ExprKind::Call(f,a,_) if a.is_empty() && matches!(&f.kind,ExprKind::Name(s) if s=="super"))
                    {
                        let member = self.member_name(n);
                        let index = self.string_constant(&format!("$super:{owner}:{member}"));
                        self.emit(Op::LoadLocal(0), span);
                        self.emit(Op::GetAttr(index), span);
                        self.arguments(args, keywords, false, span);
                        return;
                    }
                }
                self.call(callee, args, keywords, false, span);
            }
            ExprKind::Unary(operator, value) => {
                self.expression(value);
                self.emit(
                    match operator {
                        Unary::Neg => Op::Neg,
                        Unary::Pos => Op::Pos,
                        Unary::Not => Op::Not,
                    },
                    span,
                );
            }
            ExprKind::Fixed(x, n) => {
                self.expression(x);
                self.emit(Op::Fixed(*n), span);
            }
            ExprKind::Chain(first, rest) => {
                self.expression(first);
                let mut failed = Vec::new();
                for (i, (op, item)) in rest.iter().enumerate() {
                    self.expression(item);
                    let last = i + 1 == rest.len();
                    if !last {
                        // Keep the middle value below the operands for the next comparison.
                        self.emit(Op::Dup, span);
                        self.emit(Op::Rotate3, span);
                    }
                    let cmp = match op {
                        Binary::Eq => Op::Eq,
                        Binary::Ne => Op::Ne,
                        Binary::Lt => Op::Lt,
                        Binary::Le => Op::Le,
                        Binary::Gt => Op::Gt,
                        Binary::Ge => Op::Ge,
                        Binary::In | Binary::NotIn => {
                            let slot =
                                self.global_slot(if *op == Binary::In { "$in" } else { "$notin" });
                            self.emit(Op::LoadGlobal(slot), span);
                            self.emit(Op::Rotate3, span);
                            Op::Call(2)
                        }
                        _ => unreachable!(),
                    };
                    self.emit(cmp, item.span);
                    if !last {
                        failed.push(self.emit(Op::JumpIfFalse(0), span));
                        self.emit(Op::Pop, span);
                    }
                }
                let done = self.emit(Op::Jump(0), span);
                for j in failed {
                    self.patch(j);
                }
                self.emit(Op::Rotate2, span);
                self.emit(Op::Pop, span);
                self.patch(done);
            }
            ExprKind::Binary(Binary::Attempt, left, right) => {
                let catch = self.emit(Op::Try(0), span);
                self.expression(left);
                self.emit(Op::EndTry, span);
                let done = self.emit(Op::Jump(0), span);
                self.patch(catch);
                self.emit(Op::Recover, span);
                self.expression(right);
                self.patch(done);
            }
            ExprKind::Binary(operator, left, right) => {
                let helper = match operator {
                    Binary::In => Some("$in"),
                    Binary::NotIn => Some("$notin"),
                    Binary::VectorAdd => Some("$add"),
                    Binary::VectorSub => Some("$sub"),
                    Binary::VectorMul => Some("$mul"),
                    Binary::VectorDiv => Some("$div"),
                    _ => None,
                };
                if let Some(name) = helper {
                    let slot = self.global_slot(name);
                    self.emit(Op::LoadGlobal(slot), span);
                    self.expression(left);
                    self.expression(right);
                    self.emit(Op::Call(2), span);
                    return;
                }
                self.expression(left);
                if *operator == Binary::Pipe {
                    if let ExprKind::Call(callee, args, keywords) = &right.kind {
                        self.call(callee, args, keywords, true, span);
                    } else {
                        self.call(right, &[], &[], true, span);
                    }
                } else if *operator == Binary::Coalesce {
                    // Preserve the original operand and test only for None.
                    self.emit(Op::Dup, span);
                    self.emit_constant(Value::None, span);
                    self.emit(Op::Eq, span);
                    let keep = self.emit(Op::JumpIfFalse(0), span);
                    self.emit(Op::Pop, span);
                    self.emit(Op::Pop, span);
                    self.expression(right);
                    let done = self.emit(Op::Jump(0), span);
                    self.patch(keep);
                    self.emit(Op::Pop, span);
                    self.patch(done);
                } else if matches!(operator, Binary::And | Binary::Or) {
                    let jump = self.emit(
                        if *operator == Binary::And {
                            Op::JumpIfFalse(0)
                        } else {
                            Op::JumpIfTrue(0)
                        },
                        span,
                    );
                    self.emit(Op::Pop, span);
                    self.expression(right);
                    self.patch(jump);
                } else {
                    self.expression(right);
                    self.emit(
                        match operator {
                            Binary::Add => Op::Add,
                            Binary::Sub => Op::Sub,
                            Binary::Mul => Op::Mul,
                            Binary::Pow => Op::Pow,
                            Binary::Div => Op::Div,
                            Binary::FloorDiv => Op::FloorDiv,
                            Binary::Mod => Op::Mod,
                            Binary::Eq => Op::Eq,
                            Binary::Ne => Op::Ne,
                            Binary::Lt => Op::Lt,
                            Binary::Le => Op::Le,
                            Binary::Gt => Op::Gt,
                            Binary::Ge => Op::Ge,
                            _ => {
                                unreachable!()
                            }
                        },
                        span,
                    );
                }
            }
        }
    }
}
