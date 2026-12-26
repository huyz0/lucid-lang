//! From syntax tree to [`Model`]: name resolution, types, layout of state,
//! and desugaring of processes, channels, faults, timers and pools.
//!
//! Type checking is mostly dynamic: names are resolved and declared types are
//! enforced here and on every assignment, while operator misuse (adding a set
//! to a number, say) is reported when a step first evaluates it.

mod expr;
mod props;
pub mod references;
mod stmt;

use crate::eval;
use crate::ir::*;
use crate::ty::Ty;
use crate::value::{Names, Sym, Value};
use qedo_core::ast::{self, ExprKind, ItemKind, Multiplicity, TypeDef, TypeKind};
use qedo_core::modules::{can_list, Sources};
use qedo_core::{Diagnostic, LineIndex, Span};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Interned names.
#[derive(Clone, Debug, Default)]
pub struct Interner {
    names: Vec<String>,
    ids: HashMap<String, Sym>,
}

impl Interner {
    pub fn intern(&mut self, s: &str) -> Sym {
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let id = self.names.len() as Sym;
        self.names.push(s.to_string());
        self.ids.insert(s.to_string(), id);
        id
    }

    pub fn get(&self, s: &str) -> Option<Sym> {
        self.ids.get(s).copied()
    }

    pub fn name(&self, s: Sym) -> &str {
        &self.names[s as usize]
    }

    /// The name of every symbol, in order.
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

impl Names for Model {
    fn sym(&self, s: Sym) -> &str {
        self.syms.name(s)
    }

    fn actor_copy(&self, actor: u32, copy: u32) -> String {
        let a = &self.actors[actor as usize];
        if a.single {
            a.name.clone()
        } else if let Some(keys) = &a.keys {
            format!(
                "{}[{}]",
                a.name,
                crate::value::show(&keys[copy as usize], self)
            )
        } else {
            format!("{}[{}]", a.name, copy + 1)
        }
    }

    fn variant_fields(&self, variant: Sym) -> Option<&[Sym]> {
        self.variant_fields.get(&variant).map(|v| v.as_slice())
    }

    fn actor_name(&self, actor: u32) -> &str {
        &self.actors[actor as usize].name
    }
}

impl Model {
    fn note(&mut self, span: Span, message: String) {
        self.note_spans.push(span);
        self.notes.push(message);
    }

    /// A model with nothing in it, used to evaluate constants while compiling.
    pub fn empty(syms: Interner) -> Model {
        Model {
            name: String::new(),
            syms,
            slots: vec![],
            assumes: vec![],
            actors: vec![],
            channels: vec![],
            programs: vec![],
            defs: vec![],
            units: vec![],
            promises: vec![],
            in_promises: vec![],
            done_when: None,
            has_processes: false,
            monitors: vec![],
            properties: vec![],
            state_colours: vec![],
            view_shows: vec![],
            view_types: vec![],
            view_groups: vec![],
            settings: Settings::default(),
            notes: vec![],
            note_spans: vec![],
            sweep: vec![],
            variant_fields: HashMap::new(),
            refined: vec![],
            constants: HashSet::new(),
            symmetry: None,
            sources: Default::default(),
        }
    }

    /// Moves what a module declares to where `ast` names the module, for
    /// reports about the model's own file.
    fn place(&mut self, ast: &ast::Model) {
        for p in &mut self.programs {
            p.spans = p.code.iter().map(|ins| ins.span).collect();
        }
        let programs = self.programs.iter_mut();
        let code = programs.flat_map(|p| p.code.iter_mut().map(|ins| &mut ins.span));
        let properties = self.properties.iter_mut().map(|p| &mut p.span);
        for span in code.chain(properties).chain(&mut self.note_spans) {
            *span = ast.locate(*span).0;
        }
    }

    /// Writes a value as it appears in a model.
    pub fn show(&self, v: &Value) -> String {
        crate::value::show(v, self)
    }
}

/// Compiles a parsed model. A `check:` block that sweeps constants (`N in 2..4`)
/// gives one model per combination of values.
pub fn compile(src: &str, model: &ast::Model) -> Result<Vec<Model>, Vec<Diagnostic>> {
    let mut models = compile_unplaced(src, model)?;
    if !model.files.is_empty() {
        for m in &mut models {
            m.place(model);
        }
    }
    Ok(models)
}

/// Like `compile`, but what comes from a module keeps its place there, which
/// `ast::Model::place` understands.
pub fn compile_unplaced(src: &str, model: &ast::Model) -> Result<Vec<Model>, Vec<Diagnostic>> {
    let mut models = compile_all(src, model).map_err(|errors| {
        let placed = errors.into_iter().map(|e| model.place(e));
        placed.collect::<Vec<_>>()
    })?;
    let sources = Arc::new(Sources::new(src, model));
    for m in &mut models {
        m.sources = sources.clone();
    }
    Ok(models)
}

fn compile_all(src: &str, model: &ast::Model) -> Result<Vec<Model>, Vec<Diagnostic>> {
    // Without the module every use of its names would be an error too.
    let missing: Vec<_> = model
        .items
        .iter()
        .filter_map(|item| match &item.kind {
            ItemKind::Use { path, .. } => Some(Diagnostic::error(
                path.span,
                format!("cannot read the module {} here", path.value),
            )),
            _ => None,
        })
        .collect();
    if !missing.is_empty() {
        return Err(missing);
    }
    // Sweeps are read from the syntax tree first: each needs its own compile.
    let mut sweeps: Vec<(ast::Ident, ast::Expr)> = Vec::new();
    for item in &model.items {
        if let ItemKind::Check(items) = &item.kind {
            for ci in items {
                if let ast::CheckItem::Sweep { name, domain, .. } = ci {
                    if name.name != "int" {
                        if sweeps.iter().any(|(n, _)| n.name == name.name) {
                            return Err(vec![Diagnostic::error(
                                name.span,
                                format!("`{}` is swept more than once", name.name),
                            )]);
                        }
                        sweeps.push((name.clone(), domain.clone()));
                    }
                }
            }
        }
    }
    let mut combos: Vec<HashMap<String, Swept>> = vec![HashMap::new()];
    for (name, domain) in &sweeps {
        // Evaluate the domain with a compile that has no overrides.
        let mut c = Compiler::new(src, model, HashMap::new());
        c.collect();
        // The values may be copies of actors.
        c.declare_actors();
        let values = match c.const_expr_value(domain) {
            Some(Value::Set(s)) => s.iter().cloned().collect::<Vec<_>>(),
            Some(Value::List(l)) => l.iter().cloned().collect(),
            Some(v) => vec![v],
            None => return Err(c.diags),
        };
        if !model
            .items
            .iter()
            .any(|i| matches!(&i.kind, ItemKind::Const { name: n, .. } if n.name == name.name))
        {
            return Err(vec![Diagnostic::error(
                name.span,
                format!("`{}` is not a constant, so it cannot be swept", name.name),
            )]);
        }
        if values.is_empty() {
            return Err(vec![Diagnostic::error(
                domain.span,
                format!("there are no values of `{}` to check", name.name),
            )]);
        }
        let from = Rc::new(c);
        let mut next = Vec::new();
        for combo in &combos {
            for v in &values {
                let mut c2 = combo.clone();
                let (value, from) = (v.clone(), from.clone());
                let span = domain.span;
                c2.insert(name.name.clone(), Swept { value, span, from });
                next.push(c2);
            }
        }
        combos = next;
    }
    let names: Vec<_> = sweeps.into_iter().map(|(name, _)| name).collect();
    let compiled = combos
        .into_iter()
        .map(|c| compile_one(src, model, &names, c));
    compiled.collect()
}

/// Compiles a model with these values of its constants, which `check:` need not
/// name.
pub fn compile_at(
    src: &str,
    model: &ast::Model,
    sizes: &BTreeMap<String, i64>,
) -> Result<Model, Vec<Diagnostic>> {
    let span = Span::default();
    let from = Rc::new(Compiler::new(src, model, HashMap::new()));
    let names = sizes.keys().map(|name| ast::Ident {
        name: name.clone(),
        span,
    });
    let values = sizes.iter().map(|(name, n)| {
        let (value, from) = (Value::Int(*n), from.clone());
        (name.clone(), Swept { value, span, from })
    });
    compile_one(src, model, &names.collect::<Vec<_>>(), values.collect())
}

fn compile_one(
    src: &str,
    model: &ast::Model,
    names: &[ast::Ident],
    values: HashMap<String, Swept>,
) -> Result<Model, Vec<Diagnostic>> {
    let mut c = Compiler::new(src, model, values);
    c.run();
    let mut errors: Vec<Diagnostic> = c
        .diags
        .iter()
        .filter(|d| d.severity == qedo_core::Severity::Error)
        .cloned()
        .collect();
    if c.lost {
        // The errors after the first one only follow from it.
        errors.truncate(1);
    }
    if !errors.is_empty() {
        return Err(dedup(errors));
    }
    let values = names.iter().map(|name| {
        let Some(G::Const(i)) = c.globals.get(&name.name).cloned() else {
            unreachable!("only constants are swept")
        };
        let value = c.const_value(i, name.span);
        (
            name.name.clone(),
            value.expect("a constant without an error"),
        )
    });
    let sweep = values.collect();
    let mut m = c.finish();
    m.sweep = sweep;
    Ok(m)
}

/// A value that a sweep gives to a constant.
#[derive(Clone)]
pub(crate) struct Swept<'a> {
    value: Value,
    span: Span,
    /// Where it was evaluated, which says what its copies of actors are.
    from: Rc<Compiler<'a>>,
}

fn dedup(mut ds: Vec<Diagnostic>) -> Vec<Diagnostic> {
    ds.sort_by_key(|d| (d.span.start, d.message.clone()));
    ds.dedup_by(|a, b| a.span == b.span && a.message == b.message);
    ds
}

/// What a top-level name refers to.
#[derive(Clone, Debug)]
pub(crate) enum G {
    Const(usize),
    Type(usize),
    /// An enum constant or a variant without fields.
    EnumConst(Sym),
    /// A variant with fields, declared in the type item.
    Variant(Sym, usize),
    Var(Slot),
    Def(u32),
    Action,
    Actor(u32),
    Channel(u32),
}

#[derive(Clone, Debug)]
enum Lazy<T> {
    Busy,
    Done(Option<T>),
}

/// How a local name was introduced, for scoping across `then`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BindKind {
    /// `let` or `pick`: lasts until the end of the step.
    Step,
    /// A loop variable, parameter or quantifier variable.
    Scoped,
    /// A `let` or `pick` from an earlier step: using it is an error.
    Expired,
    /// A name from another event of the same pattern: using it is an error.
    OtherEvent,
}

#[derive(Clone, Debug)]
pub(crate) enum Bind {
    Local(Local, BindKind),
    Value(Value),
}

/// Building a process: where `then`s are and what they name.
#[derive(Default)]
pub(crate) struct ProcBuild {
    /// Instruction index of each `then`, the label and progress flag of the
    /// step it starts, and the loop locals alive across it.
    pub thens: Vec<(usize, Option<Sym>, bool, Vec<Local>)>,
}

/// The scope an expression or statement is compiled in.
pub(crate) struct Cx {
    pub actor: Option<u32>,
    pub monitor: Option<usize>,
    pub scopes: Vec<Vec<(String, Bind)>>,
    pub frame: u32,
    /// The names of the locals, as written in the model.
    pub names: Vec<String>,
    /// May read state (false for constants and types).
    pub state: bool,
    /// Inside a property: `is at`, `last step is` and `was` are allowed.
    pub property: bool,
    /// Process being built, if any.
    pub proc: Option<ProcBuild>,
    /// Loop locals of enclosing `for` statements (kept across `then`).
    pub for_locals: Vec<Local>,
    /// A change has been made earlier in this step (so `when` is too late).
    pub effect: bool,
    /// Unresolved names in patterns become bindings.
    pub pattern: bool,
    /// Whether this is a message in a pattern of events. All local names come
    /// from the pattern then.
    pub event: bool,
    /// Inside the message of `A receives M` or `A sends M`.
    pub message: bool,
    /// The name `p` of the event around this message, `A[p] receives M`.
    pub copy: Option<String>,
    /// Inside `enabled`, where names in patterns are values.
    pub asks: bool,
    /// Nothing has run yet in the current process step.
    pub fresh: bool,
    /// The types of locals, where known.
    pub local_tys: HashMap<Local, Ty>,
    /// The types of parameters and of names of a `for` or `pick`. A call does
    /// not check them, and a constant may leave out values for one size, so they
    /// are kept apart: most mistakes are not reported from them.
    pub loose_tys: HashMap<Local, Ty>,
}

impl Cx {
    pub fn new(actor: Option<u32>) -> Cx {
        Cx {
            actor,
            monitor: None,
            scopes: vec![vec![]],
            frame: 0,
            names: vec![],
            state: true,
            property: false,
            proc: None,
            for_locals: vec![],
            effect: false,
            pattern: false,
            event: false,
            message: false,
            copy: None,
            asks: false,
            fresh: true,
            local_tys: HashMap::new(),
            loose_tys: HashMap::new(),
        }
    }

    pub fn constant() -> Cx {
        Cx {
            state: false,
            ..Cx::new(None)
        }
    }

    pub fn local(&mut self, name: &str, kind: BindKind) -> Local {
        let l = self.frame;
        self.frame += 1;
        self.names.push(name.to_string());
        self.scopes
            .last_mut()
            .expect("a scope")
            .push((name.to_string(), Bind::Local(l, kind)));
        l
    }

    /// Records the type of `locals`, when they go through a collection of
    /// type `domain`.
    pub fn go_through(&mut self, locals: &[Local], domain: Option<Ty>) {
        if let Some(t) = domain.and_then(crate::infer::element_ty) {
            for l in locals {
                self.local_tys.insert(*l, t.clone());
            }
        }
    }

    /// Records the types of parameters or of names of a `for` or `pick`.
    pub fn know(&mut self, locals: &[Local], types: impl IntoIterator<Item = Ty>) {
        self.loose_tys.extend(locals.iter().copied().zip(types));
    }

    pub fn bind_value(&mut self, name: &str, v: Value) {
        self.scopes
            .last_mut()
            .expect("a scope")
            .push((name.to_string(), Bind::Value(v)));
    }

    pub fn push(&mut self) {
        self.scopes.push(vec![]);
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    pub fn lookup(&self, name: &str) -> Option<&Bind> {
        for s in self.scopes.iter().rev() {
            for (n, b) in s.iter().rev() {
                if n == name {
                    return Some(b);
                }
            }
        }
        None
    }

    /// `then` ends the scope of every `let` and `pick`.
    pub fn expire_step_locals(&mut self) {
        for s in &mut self.scopes {
            for (_, b) in s.iter_mut() {
                if let Bind::Local(_, k) = b {
                    if *k == BindKind::Step {
                        *k = BindKind::Expired;
                    }
                }
            }
        }
    }

    /// The events of a pattern happen in different steps, so a name in one
    /// has no value in the others. Only events have such names in there.
    pub fn end_event(&mut self) {
        for (_, b) in self.scopes.iter_mut().flatten() {
            if let Bind::Local(_, k) = b {
                *k = BindKind::OtherEvent;
            }
        }
    }
}

/// Facts about an actor gathered before its body is compiled.
#[derive(Clone, Debug)]
pub(crate) struct ActorScope {
    pub item: usize,
    pub vars: HashMap<String, u32>,
    pub defs: HashMap<String, u32>,
    pub actions: HashSet<String>,
    pub labels: HashSet<String>,
}

pub(crate) struct Compiler<'a> {
    pub src: &'a str,
    pub ast: &'a ast::Model,
    pub lines: LineIndex,
    pub syms: Interner,
    pub diags: Vec<Diagnostic>,
    ignore_spans: HashMap<Slot, Span>,
    pub overrides: HashMap<String, Swept<'a>>,
    /// Whether one of them has a copy of an actor that is not here.
    lost: bool,
    pub globals: HashMap<String, G>,
    consts: HashMap<usize, Lazy<Value>>,
    types: HashMap<usize, Lazy<Ty>>,
    /// Fields of each variant with fields: name and type.
    pub variants: HashMap<Sym, Vec<(Sym, Ty)>>,
    pub actor_scopes: Vec<ActorScope>,
    pub monitor_vars: Vec<HashMap<String, Slot>>,
    /// Every step label of every process, for `is at` checks.
    pub all_labels: HashSet<String>,
    /// Every action name of every actor, for events.
    pub all_actions: HashSet<String>,
    pub m: Model,
    /// Top-level action items in order, for units.
    pub top_actions: Vec<usize>,
    /// Definitions are compiled, so constant expressions may call them.
    defs_ready: bool,
    /// The actors whose copies are known, or false while they are worked out.
    sized: HashMap<u32, bool>,
}

impl<'a> Compiler<'a> {
    fn new(src: &'a str, ast: &'a ast::Model, overrides: HashMap<String, Swept<'a>>) -> Self {
        Compiler {
            src,
            ast,
            lines: LineIndex::new(src),
            syms: Interner::default(),
            diags: vec![],
            ignore_spans: HashMap::new(),
            overrides,
            lost: false,
            globals: HashMap::new(),
            consts: HashMap::new(),
            types: HashMap::new(),
            variants: HashMap::new(),
            actor_scopes: vec![],
            monitor_vars: vec![],
            all_labels: HashSet::new(),
            all_actions: HashSet::new(),
            m: Model::empty(Interner::default()),
            top_actions: vec![],
            defs_ready: false,
            sized: HashMap::new(),
        }
    }

    pub fn error(&mut self, span: Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(span, msg));
    }

    pub fn error_help(&mut self, span: Span, msg: impl Into<String>, help: impl Into<String>) {
        self.diags
            .push(Diagnostic::error(span, msg).with_help(help));
    }

    /// `line 3`, or `line 3 of lock.qed` in a module.
    pub fn line_of(&self, span: Span) -> String {
        match self.ast.locate(span).1 {
            Some((path, line)) => format!("line {line} of {path}"),
            None => format!("line {}", self.lines.line_col(self.src, span.start).0),
        }
    }

    fn declare(&mut self, name: &ast::Ident, g: G) {
        if self.globals.contains_key(&name.name) {
            self.error(
                name.span,
                format!("`{}` is declared more than once", name.name),
            );
            return;
        }
        self.globals.insert(name.name.clone(), g);
    }

    /// Pass 1: every top-level name, enum constants and step labels.
    fn collect(&mut self) {
        let ast = self.ast;
        for (i, item) in ast.items.iter().enumerate() {
            match &item.kind {
                ItemKind::Model(name) => self.m.name = name.value.clone(),
                ItemKind::Const { name, .. } => self.declare(name, G::Const(i)),
                ItemKind::Type { name, def } => {
                    self.declare(name, G::Type(i));
                    if let TypeDef::Union(variants) = def {
                        for v in variants {
                            let sym = self.syms.intern(&v.name.name);
                            let g = if v.fields.is_empty() {
                                G::EnumConst(sym)
                            } else {
                                G::Variant(sym, i)
                            };
                            self.declare(&v.name, g);
                        }
                    }
                }
                ItemKind::Def(d) => {
                    let id = self.m.defs.len() as u32;
                    self.m.defs.push(Def {
                        name: d.name.name.clone(),
                        params: d.params.len(),
                        frame: 0,
                        names: vec![],
                        body: E::new(K::Lit(Value::None), d.span),
                    });
                    self.declare(&d.name, G::Def(id));
                }
                ItemKind::Action(a) => {
                    self.declare(&a.name, G::Action);
                    self.top_actions.push(i);
                }
                ItemKind::Actor(a) => {
                    let id = self.actor_scopes.len() as u32;
                    self.declare(&a.name, G::Actor(id));
                    let mut scope = ActorScope {
                        item: i,
                        vars: HashMap::new(),
                        defs: HashMap::new(),
                        actions: HashSet::new(),
                        labels: HashSet::new(),
                    };
                    scope.labels.insert("start".into());
                    for ai in &a.items {
                        match ai {
                            ast::ActorItem::Action(act) => {
                                scope.actions.insert(act.name.name.clone());
                                self.all_actions.insert(act.name.name.clone());
                            }
                            ast::ActorItem::Process { body, .. } => {
                                collect_labels(body, &mut scope.labels);
                            }
                            _ => {}
                        }
                    }
                    self.all_labels.extend(scope.labels.iter().cloned());
                    self.actor_scopes.push(scope);
                }
                ItemKind::Channel(c) => {
                    let id = self.m.channels.len() as u32;
                    self.declare(&c.name, G::Channel(id));
                    self.m.channels.push(Channel {
                        name: c.name.name.clone(),
                        per: None,
                        instances: 1,
                        capacity: 0,
                        base: 0,
                        msg_ty: Ty::Bool,
                        delivery: Delivery::Fifo,
                        lossy: false,
                        duplicate: false,
                        drop_when_full: false,
                        fair_loss: true,
                    });
                }
                _ => {}
            }
        }
        // `const Names = {ana, ben}` creates the names it lists, unless one of
        // them is already something else (variables are declared later).
        let vars: HashSet<&str> = ast
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ItemKind::Var(v) => Some(v.name.name.as_str()),
                _ => None,
            })
            .collect();
        for item in &ast.items {
            if let ItemKind::Const { name, value } = &item.kind {
                if let ExprKind::Set(elems) = &value.kind {
                    let fresh: Vec<&ast::Ident> = elems
                        .iter()
                        .filter_map(|e| match &e.kind {
                            ExprKind::Name(n) if can_list(&name.name, &n.name) => Some(n),
                            _ => None,
                        })
                        .collect();
                    if fresh.len() == elems.len()
                        && fresh.iter().all(|n| {
                            !self.globals.contains_key(&n.name) && !vars.contains(n.name.as_str())
                        })
                    {
                        for n in fresh {
                            let sym = self.syms.intern(&n.name);
                            self.globals.insert(n.name.clone(), G::EnumConst(sym));
                        }
                    }
                }
            }
        }
        // Records are ordered by the numbers of their fields. These are given
        // here, in the order of the types, whichever type is used first.
        for item in &ast.items {
            if let ItemKind::Type {
                def: TypeDef::Record(fields),
                ..
            } = &item.kind
            {
                for f in fields {
                    self.syms.intern(&f.name.name);
                }
            }
        }
    }

    /// The value of a constant expression, reporting errors.
    pub fn const_expr_value(&mut self, e: &ast::Expr) -> Option<Value> {
        let mut cx = Cx::constant();
        let n_errors = self.diags.len();
        let compiled = self.expr(&mut cx, e);
        if self.diags.len() > n_errors {
            return None;
        }
        if !self.defs_ready {
            let mut called = None;
            crate::visit::walk(&compiled, &mut |e| {
                if let K::Call(id, _) = e.k {
                    called = called.or(Some((id, e.span)));
                }
            });
            if let Some((id, span)) = called {
                let msg = format!(
                    "constants, types and sizes cannot use the definition `{}`",
                    self.m.defs[id as usize].name
                );
                self.error_help(span, msg, "write the value out here");
                return None;
            }
        }
        self.eval_const(&compiled, cx.frame as usize)
    }

    /// Evaluates a compiled expression that reads no state.
    pub fn eval_const(&mut self, e: &E, frame: usize) -> Option<Value> {
        self.sync_model();
        let mut frame = vec![Value::None; frame];
        match eval::eval_const(&self.m, e, &mut frame) {
            Ok(v) => Some(v),
            Err(err) => {
                self.error(err.span, err.message);
                None
            }
        }
    }

    /// Keeps the model's interner and variant table current for evaluation.
    fn sync_model(&mut self) {
        if self.m.syms.names.len() != self.syms.names.len() {
            self.m.syms = self.syms.clone();
        }
        if self.m.variant_fields.len() != self.variants.len() {
            self.m.variant_fields = self
                .variants
                .iter()
                .map(|(k, v)| (*k, v.iter().map(|(f, _)| *f).collect()))
                .collect();
        }
    }

    /// The model with every name known so far, for showing types and values.
    pub fn synced(&mut self) -> &Model {
        self.sync_model();
        &self.m
    }

    /// The value of the constant declared by item `i`.
    pub fn const_value(&mut self, i: usize, span: Span) -> Option<Value> {
        match self.consts.get(&i) {
            Some(Lazy::Done(v)) => return v.clone(),
            Some(Lazy::Busy) => {
                self.error(span, "this constant is defined in terms of itself");
                return None;
            }
            None => {}
        }
        let ItemKind::Const { name, value } = &self.ast.items[i].kind else {
            unreachable!("const_value on a non-constant item")
        };
        self.consts.insert(i, Lazy::Busy);
        let v = match self.overrides.get(&name.name).cloned() {
            // Another constant may have changed the copies that there are.
            Some(Swept { value, span, from }) => match self.same_here(&from, &value) {
                Ok(v) => Some(v),
                Err(a) => {
                    let actor = &self.m.actors[a as usize].name;
                    let message = format!("a value of `{}` has a copy of `{actor}` that is not there for every value of the other constants", name.name);
                    self.error(span, message);
                    self.lost = true;
                    None
                }
            },
            None => self.const_expr_value(value),
        };
        self.consts.insert(i, Lazy::Done(v.clone()));
        v
    }

    /// The type declared by item `i`.
    pub fn type_item(&mut self, i: usize, span: Span) -> Option<Ty> {
        match self.types.get(&i) {
            Some(Lazy::Done(t)) => return t.clone(),
            Some(Lazy::Busy) => {
                self.error(
                    span,
                    "this type is defined in terms of itself (recursive types are not supported)",
                );
                return None;
            }
            None => {}
        }
        let ItemKind::Type { def, .. } = &self.ast.items[i].kind else {
            unreachable!("type_item on a non-type item")
        };
        self.types.insert(i, Lazy::Busy);
        let t = match def {
            TypeDef::Alias(t) => self.ty(t),
            TypeDef::Union(variants) => {
                if variants.iter().all(|v| v.fields.is_empty()) {
                    Some(Ty::OneOf(Arc::new(
                        variants
                            .iter()
                            .map(|v| Value::Sym(self.syms.intern(&v.name.name)))
                            .collect(),
                    )))
                } else {
                    let mut out = Vec::new();
                    let mut ok = true;
                    for v in variants {
                        let sym = self.syms.intern(&v.name.name);
                        let mut fields = Vec::new();
                        for f in &v.fields {
                            match self.ty(&f.ty) {
                                Some(t) => fields.push((self.syms.intern(&f.name.name), t)),
                                None => ok = false,
                            }
                        }
                        if fields.is_empty() {
                            self.m.constants.insert(sym);
                        } else {
                            self.variants.insert(sym, fields.clone());
                        }
                        out.push((sym, fields));
                    }
                    ok.then(|| Ty::Union(Arc::new(out)))
                }
            }
            TypeDef::Record(fields) => {
                let mut out = Vec::new();
                let mut ok = true;
                for f in fields {
                    match self.ty(&f.ty) {
                        Some(t) => out.push((self.syms.intern(&f.name.name), t)),
                        None => ok = false,
                    }
                }
                out.sort_by_key(|(s, _)| *s);
                ok.then(|| Ty::Record(Arc::new(out)))
            }
        };
        self.types.insert(i, Lazy::Done(t.clone()));
        t
    }

    /// The fields of a variant with fields.
    pub fn variant_fields(&mut self, sym: Sym, item: usize, span: Span) -> Option<Vec<(Sym, Ty)>> {
        self.type_item(item, span)?;
        self.variants.get(&sym).cloned()
    }

    /// Resolves a type expression.
    pub fn ty(&mut self, t: &ast::TypeExpr) -> Option<Ty> {
        match &t.kind {
            TypeKind::Named(n) => match n.name.as_str() {
                "bool" => Some(Ty::Bool),
                "int" => Some(Ty::Int),
                _ => match self.globals.get(&n.name).cloned() {
                    Some(G::Type(i)) => self.type_item(i, n.span),
                    Some(G::Const(i)) => match self.const_value(i, n.span)? {
                        Value::Set(s) => Some(Ty::OneOf(s)),
                        _ => {
                            self.error(n.span, format!("`{}` is a constant, not a set of values, so it cannot be a type", n.name));
                            None
                        }
                    },
                    Some(G::Actor(a)) => {
                        self.size_actor(a);
                        let copies = self.m.actors.get(a as usize).map_or(0, |x| x.copies);
                        Some(Ty::Actor { actor: a, copies })
                    }
                    Some(_) => {
                        self.error(n.span, format!("`{}` is not a type", n.name));
                        None
                    }
                    None => {
                        let help = self.suggest(&n.name);
                        self.diags.push(
                            Diagnostic::error(
                                n.span,
                                format!("there is no type named `{}`", n.name),
                            )
                            .with_help(help.unwrap_or_else(|| "declare it with `type`".into())),
                        );
                        None
                    }
                },
            },
            TypeKind::Range { lo, hi } => {
                let lo = self.const_int(lo)?;
                let hi = self.const_int(hi)?;
                if lo > hi {
                    self.error(t.span, format!("the range {lo}..{hi} is empty"));
                    return None;
                }
                Some(Ty::Range(lo, hi))
            }
            TypeKind::Tuple(ts) => {
                let mut out = Vec::new();
                for t in ts {
                    out.push(self.ty(t)?);
                }
                Some(Ty::Tuple(out))
            }
            TypeKind::Set(t) => Some(Ty::Set(Box::new(self.ty(t)?))),
            TypeKind::List { elem, max } => {
                let e = self.ty(elem)?;
                let max = self.const_int(max)?;
                if max < 0 {
                    self.error(t.span, "a list's maximum length cannot be negative");
                    return None;
                }
                Some(Ty::List(Box::new(e), max as usize))
            }
            TypeKind::Map { key, value } => {
                let k = self.ty(key)?;
                let v = self.ty(value)?;
                if k.cardinality().is_none() {
                    self.error(key.span, "a map's keys must come from a finite type");
                    return None;
                }
                Some(Ty::Map(Box::new(k), Box::new(v)))
            }
            TypeKind::Optional(t) => Some(Ty::Optional(Box::new(self.ty(t)?))),
        }
    }

    pub fn const_int(&mut self, e: &ast::Expr) -> Option<i64> {
        match self.const_expr_value(e)? {
            Value::Int(i) => Some(i),
            v => {
                let shown = self.show(&v);
                self.error(
                    e.span,
                    format!("expected a whole number here, found {shown}"),
                );
                None
            }
        }
    }

    pub fn show(&mut self, v: &Value) -> String {
        self.sync_model();
        self.m.show(v)
    }

    /// "Did you mean …?" for an unknown name.
    pub fn suggest(&self, name: &str) -> Option<String> {
        let mut best: Option<(usize, String)> = None;
        let mut consider = |cand: &str| {
            let d = edit_distance(name, cand);
            if d <= 2 && d < name.len() && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best = Some((d, cand.to_string()));
            }
        };
        let mut all: Vec<&str> = self.globals.keys().map(|s| s.as_str()).collect();
        for a in &self.actor_scopes {
            all.extend(a.vars.keys().map(|s| s.as_str()));
            all.extend(a.defs.keys().map(|s| s.as_str()));
        }
        all.sort();
        for c in all {
            consider(c);
        }
        best.map(|(_, c)| format!("did you mean `{c}`?"))
    }

    /// Passes 2 and 3: layout, then bodies.
    fn run(&mut self) {
        self.collect();
        self.declare_actors();
        self.settings();
        self.layout_actors();
        self.layout_globals();
        self.layout_channels();
        self.layout_monitors();
        // Every constant and type is evaluated, used or not (after the actors,
        // whose sizes types may need), so its errors show.
        let ast = self.ast;
        for (i, item) in ast.items.iter().enumerate() {
            match item.kind {
                ItemKind::Const { .. } => {
                    self.const_value(i, item.span);
                }
                ItemKind::Type { .. } => {
                    self.type_item(i, item.span);
                }
                _ => {}
            }
        }
        self.compile_defs();
        self.defs_ready = true;
        self.compile_units();
        self.steps_read_no_queue();
        self.compile_rest();
    }

    /// Reports steps and initial values that look into a channel through a
    /// definition.
    fn steps_read_no_queue(&mut self) {
        let mut found = vec![];
        for ins in self.m.programs.iter().flat_map(|p| &p.code) {
            crate::visit::instruction(&ins.i, &mut |e, _| {
                if crate::explore::reads_queue(&self.m.defs, e) {
                    found.push(e.span);
                }
            });
        }
        for slot in &self.m.slots {
            if let SlotInit::Var(Init::Value(e) | Init::AnyOf(e), _) = &slot.init {
                // Each copy of an actor has the same initial value.
                if crate::explore::reads_queue(&self.m.defs, e) && !found.contains(&e.span) {
                    found.push(e.span);
                }
            }
        }
        for span in found {
            self.error(
                span,
                "only a rule or monitor can look into a channel; a step takes messages with `on` or `receive`",
            );
        }
    }

    fn settings(&mut self) {
        let ast = self.ast;
        for item in &ast.items {
            let ItemKind::Check(items) = &item.kind else {
                continue;
            };
            for ci in items {
                match ci {
                    ast::CheckItem::Sweep { name, domain, span } if name.name == "int" => {
                        match self.const_expr_value(domain) {
                            Some(Value::Set(s)) if !s.is_empty() => {
                                let lo = s.iter().next().cloned();
                                let hi = s.iter().next_back().cloned();
                                if let (Some(Value::Int(lo)), Some(Value::Int(hi))) = (lo, hi) {
                                    self.m.settings.int_bound = (lo, hi);
                                }
                            }
                            Some(_) => {
                                self.error(*span, "`int in` needs a range, like `int in -8..8`")
                            }
                            None => {}
                        }
                    }
                    ast::CheckItem::Sweep { .. } => {}
                    ast::CheckItem::Setting { words, value, span } => {
                        let key: Vec<&str> = words.iter().map(|w| w.name.as_str()).collect();
                        let word_value = match value.as_ref().map(|v| &v.kind) {
                            Some(ExprKind::Name(n)) => Some(n.name.clone()),
                            _ => None,
                        };
                        match (key.as_slice(), word_value.as_deref()) {
                            (["max", "depth"], _) => {
                                if let Some(v) = value {
                                    if let Some(d) = self.const_int(v) {
                                        self.m.settings.max_depth = Some(d.max(0) as usize);
                                    }
                                }
                            }
                            (["max", "states"], _) => {
                                if let Some(v) = value {
                                    if let Some(d) = self.const_int(v) {
                                        self.m.settings.max_states = d.max(1) as usize;
                                    }
                                }
                            }
                            // `on` is a keyword, so the parser keeps it as a word of the key.
                            (["deadlock", "on"], None) => self.m.settings.deadlock = true,
                            (["deadlock"], Some("off")) => self.m.settings.deadlock = false,
                            (["explore", "only", "where"], _) => {
                                // Compiled once actors are laid out.
                            }
                            (["symmetry"], Some("off")) => self.m.settings.symmetry = false,
                            (["symmetry"], Some("auto")) => self.m.settings.symmetry = true,
                            (["symmetry"], _) => {
                                self.error(*span, "`symmetry` is `auto` or `off`")
                            }
                            // `on` is a word of the key here too.
                            (["skip", "orders", "on"], None) => self.m.settings.skip_orders = true,
                            (["skip", "orders"], Some("off")) => self.m.settings.skip_orders = false,
                            (["engine"], Some("explore")) => self.m.settings.engine = Engine::Explore,
                            (["engine"], Some("simulate")) => {
                                self.m.settings.engine = Engine::Simulate
                            }
                            (["engine"], Some(e)) => self.m.note(*span, format!(
                                "The `{e}` engine is not available yet; the exhaustive `explore` engine was used."
                            )),
                            (["runs"], _) => {
                                if let Some(v) = value {
                                    if let Some(n) = self.const_int(v) {
                                        self.m.settings.runs = n.max(1) as usize;
                                    }
                                }
                            }
                            (["seed"], _) => {
                                if let Some(v) = value {
                                    if let Some(n) = self.const_int(v) {
                                        self.m.settings.seed = n as u64;
                                    }
                                }
                            }
                            (["strategy"], Some("random")) => {}
                            (["strategy"], _) => self.m.note(*span,
                                "Only the `random` simulation strategy is available yet; it was used.".into(),
                            ),
                            (["ignore"], _) => {
                                // Resolved once variables are laid out.
                            }
                            (["memory"], Some("exact")) => {}
                            (["memory"], _) => self.m.note(*span,
                                "Approximate memory is not implemented yet; states were stored exactly.".into(),
                            ),
                            _ => self.error_help(
                                *span,
                                format!("unknown check setting `{}`", key.join(" ")),
                                "settings are: max depth, max states, deadlock on/off, explore only where, ignore, symmetry, skip orders on/off, engine, runs, seed, strategy, memory, int in a..b",
                            ),
                        }
                    }
                }
            }
        }
    }

    /// Works out the copies of an actor, which `actor Z in Lock.User` can need
    /// before those of actors that are declared earlier.
    pub fn size_actor(&mut self, id: u32) {
        let ast = self.ast;
        let item = self.actor_scopes[id as usize].item;
        let ItemKind::Actor(a) = &ast.items[item].kind else {
            unreachable!()
        };
        match self.sized.insert(id, false) {
            None => {}
            Some(false) => {
                let message = format!("the copies of `{}` depend on themselves", a.name.name);
                self.error(a.name.span, message);
                return;
            }
            Some(true) => {
                self.sized.insert(id, true);
                return;
            }
        }
        let (copies, keys) = match &a.multiplicity {
            Multiplicity::Single => (1, None),
            Multiplicity::Count(e) | Multiplicity::Pool(e) => {
                let n = self.const_int(e).unwrap_or(1);
                if n < 1 {
                    self.error(e.span, format!("an actor needs at least one copy, not {n}"));
                }
                (n.max(1) as u32, None)
            }
            Multiplicity::In(e) => match self.const_expr_value(e) {
                Some(Value::Set(s)) if !s.is_empty() => {
                    (s.len() as u32, Some(s.iter().cloned().collect::<Vec<_>>()))
                }
                Some(_) => {
                    self.error(e.span, "`actor A in S` needs a non-empty set");
                    (1, Some(vec![Value::None]))
                }
                None => (1, Some(vec![Value::None])),
            },
        };
        let actor = &mut self.m.actors[id as usize];
        (actor.copies, actor.keys) = (copies, keys);
        self.sized.insert(id, true);
    }

    /// The value here that `v` is in `from`: a copy may have another place, by
    /// its key. Gives the actor of a copy that is not here.
    fn same_here(&mut self, from: &Compiler, v: &Value) -> Result<Value, u32> {
        let mut all = |xs: &[Value]| -> Result<Vec<Value>, u32> {
            xs.iter().map(|x| self.same_here(from, x)).collect()
        };
        Ok(match v {
            Value::Bool(_) | Value::Int(_) | Value::None | Value::Sym(_) => v.clone(),
            Value::Variant(name, xs) => Value::Variant(*name, Arc::new(all(xs)?)),
            Value::Tuple(xs) => Value::tuple(all(xs)?),
            Value::List(xs) => Value::list(all(xs)?),
            Value::Set(xs) => {
                let xs: Vec<_> = xs.iter().cloned().collect();
                Value::set(all(&xs)?)
            }
            Value::Record(fields) => {
                let (names, xs): (Vec<_>, Vec<_>) = fields.iter().cloned().unzip();
                Value::Record(Arc::new(names.into_iter().zip(all(&xs)?).collect()))
            }
            Value::Map(m) => {
                let (keys, xs): (Vec<_>, Vec<_>) = m.as_ref().clone().into_iter().unzip();
                let pairs = all(&keys)?.into_iter().zip(all(&xs)?);
                Value::Map(Arc::new(pairs.collect()))
            }
            Value::Actor(a, copy) => {
                let key = from.m.actors[*a as usize].keys.as_ref();
                let key = key.map(|keys| &keys[*copy as usize]);
                let key = key.map(|k| self.same_here(from, k)).transpose()?;
                self.size_actor(*a);
                let now = &self.m.actors[*a as usize];
                let copy = match (&now.keys, key) {
                    (Some(keys), Some(key)) => keys.iter().position(|k| *k == key),
                    _ => Some(*copy as usize).filter(|c| *c < now.copies as usize),
                };
                Value::Actor(*a, copy.ok_or(*a)? as u32)
            }
        })
    }

    /// Every actor, before its copies and variables are known.
    fn declare_actors(&mut self) {
        let ast = self.ast;
        for id in 0..self.actor_scopes.len() {
            let item = self.actor_scopes[id].item;
            let ItemKind::Actor(a) = &ast.items[item].kind else {
                unreachable!()
            };
            let mut crash = false;
            for m in &a.modifiers {
                let w: Vec<&str> = m.words.iter().map(|w| w.name.as_str()).collect();
                match w.as_slice() {
                    ["may", "crash"] => crash = true,
                    // Applied when the units get their fairness.
                    ["may", "pause"] | ["restart", "resetting", ..] => {}
                    _ => self.error(m.span, format!("unknown actor option `{}`", m.text())),
                }
            }
            self.m.actors.push(Actor {
                name: a.name.name.clone(),
                copies: 0,
                keys: None,
                single: a.multiplicity == Multiplicity::Single,
                pool: matches!(a.multiplicity, Multiplicity::Pool(_)),
                pauses: false,
                base: 0,
                stride: 0,
                vars: vec![],
                var_index: HashMap::new(),
                process: None,
                pc: None,
                frame: None,
                alive: None,
                crashed: crash.then_some(0),
                timers: vec![],
                step_names: vec![],
            });
        }
    }

    fn layout_actors(&mut self) {
        let ast = self.ast;
        let mut next_slot: u32 = 0;
        // Globals come first; count them so actor slots follow.
        for item in &ast.items {
            if let ItemKind::Var(_) = &item.kind {
                next_slot += 1;
            }
        }
        for id in 0..self.actor_scopes.len() {
            self.size_actor(id as u32);
        }
        // Variables need actor types (`var holder: Phil or none`), so resolve
        // them once every actor's number of copies is known.
        for id in 0..self.actor_scopes.len() {
            let item = self.actor_scopes[id].item;
            let ItemKind::Actor(a) = &ast.items[item].kind else {
                unreachable!()
            };
            let mut vars = Vec::new();
            let mut timers = Vec::new();
            for ai in &a.items {
                match ai {
                    ast::ActorItem::Var(v) => {
                        let ty = self.ty(&v.ty).unwrap_or(Ty::Bool);
                        let init = Init::Any;
                        if self.actor_scopes[id].vars.contains_key(&v.name.name) {
                            self.error(
                                v.name.span,
                                format!("`{}` is declared more than once", v.name.name),
                            );
                            continue;
                        }
                        self.actor_scopes[id]
                            .vars
                            .insert(v.name.name.clone(), vars.len() as u32);
                        vars.push((v.name.name.clone(), ty, init));
                    }
                    ast::ActorItem::Timer { name, ty, .. } => {
                        let t = self.ty(ty).unwrap_or(Ty::Range(0, 0));
                        if self.actor_scopes[id].vars.contains_key(&name.name) {
                            self.error(
                                name.span,
                                format!("`{}` is declared more than once", name.name),
                            );
                            continue;
                        }
                        if !counts_down(&t) {
                            self.error(
                                ty.span,
                                "a timer counts down to 0, so it needs a range with a 0, like `0..3`",
                            );
                        }
                        self.actor_scopes[id]
                            .vars
                            .insert(name.name.clone(), vars.len() as u32);
                        timers.push(vars.len() as u32);
                        vars.push((
                            name.name.clone(),
                            Ty::Optional(Box::new(t)),
                            Init::Value(E::new(K::Lit(Value::None), name.span)),
                        ));
                    }
                    _ => {}
                }
            }
            let actor = &mut self.m.actors[id];
            actor.base = next_slot;
            let mut stride = vars.len() as u32;
            let has_process = a
                .items
                .iter()
                .any(|i| matches!(i, ast::ActorItem::Process { .. }));
            if has_process {
                actor.pc = Some(stride);
                stride += 1;
            }
            if actor.pool {
                actor.alive = Some(stride);
                stride += 1;
            }
            if actor.crashed.is_some() {
                actor.crashed = Some(stride);
                stride += 1;
            }
            actor.stride = stride;
            actor.timers = timers;
            for (i, (name, ty, init)) in vars.into_iter().enumerate() {
                let sym = self.syms.intern(&name);
                actor.var_index.insert(sym, i as u32);
                actor.vars.push(ActorVar {
                    name: sym,
                    ty,
                    init,
                });
            }
            next_slot += actor.stride * actor.copies;
        }
        // Process frames go after everything else of the actor, so they are
        // added when processes are compiled (see `compile_units`).
        self.m.slots = vec![];
    }

    fn layout_globals(&mut self) {
        let ast = self.ast;
        let mut slot: Slot = 0;
        for item in &ast.items {
            if let ItemKind::Var(v) = &item.kind {
                let ty = self.ty(&v.ty).unwrap_or(Ty::Bool);
                if self.globals.contains_key(&v.name.name) {
                    self.error(
                        v.name.span,
                        format!("`{}` is declared more than once", v.name.name),
                    );
                } else {
                    self.globals.insert(v.name.name.clone(), G::Var(slot));
                }
                let init = self.init_expr(&mut Cx::new(None), v, &ty);
                self.m.slots.push(SlotInfo {
                    name: v.name.name.clone(),
                    ty,
                    init: SlotInit::Var(init, None),
                });
                slot += 1;
            }
        }
        // Actor slots (variables, then pc, alive, crashed).
        for a in 0..self.m.actors.len() {
            let actor = self.m.actors[a].clone();
            let item = self.actor_scopes[a].item;
            let ItemKind::Actor(decl) = &ast.items[item].kind else {
                unreachable!()
            };
            let decls: Vec<&ast::VarDecl> = decl
                .items
                .iter()
                .filter_map(|i| match i {
                    ast::ActorItem::Var(v) => Some(v),
                    _ => None,
                })
                .collect();
            // Initial values are compiled once per actor; `me` is bound per copy.
            let mut inits = Vec::new();
            for (vi, var) in actor.vars.iter().enumerate() {
                if actor.timers.contains(&(vi as u32)) {
                    inits.push(Init::Value(E::new(K::Lit(Value::None), decl.span)));
                    continue;
                }
                let d = decls
                    .iter()
                    .find(|d| self.syms.get(&d.name.name) == Some(var.name));
                let init = match d {
                    Some(d) => {
                        let mut cx = Cx::new(Some(a as u32));
                        self.init_expr(&mut cx, d, &var.ty)
                    }
                    None => Init::Any,
                };
                inits.push(init);
            }
            for (vi, init) in inits.iter().enumerate() {
                self.m.actors[a].vars[vi].init = init.clone();
            }
            for copy in 0..actor.copies {
                for (vi, var) in actor.vars.iter().enumerate() {
                    let name = format!(
                        "{}.{}",
                        self.m.actor_copy(a as u32, copy),
                        self.syms.name(var.name)
                    );
                    self.m.slots.push(SlotInfo {
                        name,
                        ty: var.ty.clone(),
                        init: SlotInit::Var(inits[vi].clone(), Some((a as u32, copy))),
                    });
                }
                if actor.pc.is_some() {
                    self.m.slots.push(SlotInfo {
                        name: format!("{} step", self.m.actor_copy(a as u32, copy)),
                        ty: Ty::Int,
                        init: SlotInit::Fixed(Value::Int(0)),
                    });
                }
                if actor.alive.is_some() {
                    self.m.slots.push(SlotInfo {
                        name: format!("{} alive", self.m.actor_copy(a as u32, copy)),
                        ty: Ty::Bool,
                        init: SlotInit::Fixed(Value::Bool(false)),
                    });
                }
                if actor.crashed.is_some() {
                    self.m.slots.push(SlotInfo {
                        name: format!("{} crashed", self.m.actor_copy(a as u32, copy)),
                        ty: Ty::Bool,
                        init: SlotInit::Fixed(Value::Bool(false)),
                    });
                }
            }
        }
    }

    /// Compiles a variable's initial value.
    fn init_expr(&mut self, cx: &mut Cx, v: &ast::VarDecl, ty: &Ty) -> Init {
        cx.state = false;
        match &v.init {
            None => {
                if cx.actor.is_none() {
                    self.error_help(
                        v.name.span,
                        format!("`{}` has no initial value", v.name.name),
                        "write `= value`, or `= any` to start from every value of its type",
                    );
                }
                Init::Any
            }
            Some(ast::Init::Any(span)) => {
                if let Err(e) = ty.count() {
                    self.error(*span, format!("`any` needs a type with a small, fixed set of values, but this type {e}"));
                }
                Init::Any
            }
            Some(ast::Init::AnyOf(e)) => Init::AnyOf(self.expr(cx, e)),
            Some(ast::Init::Value(e)) => Init::Value(self.expr(cx, e)),
        }
    }

    fn layout_channels(&mut self) {
        let ast = self.ast;
        let mut slot = self.m.slots.len() as Slot;
        let mut id = 0usize;
        for item in &ast.items {
            let ItemKind::Channel(c) = &item.kind else {
                continue;
            };
            let msg_ty = self.ty(&c.message).unwrap_or(Ty::Bool);
            let capacity = self.const_int(&c.capacity).unwrap_or(1);
            if capacity < 0 {
                let span = c.capacity.span;
                self.error(span, "a channel's maximum length cannot be negative");
            }
            let capacity = capacity.max(0) as usize;
            let per = match &c.per {
                None => None,
                Some(p) => match self.globals.get(&p.name) {
                    Some(G::Actor(a)) => Some(*a),
                    _ => {
                        self.error(
                            p.span,
                            format!("`per` needs an actor name, and `{}` is not one", p.name),
                        );
                        None
                    }
                },
            };
            let instances = per.map_or(1, |a| self.m.actors[a as usize].copies);
            let mut ch = self.m.channels[id].clone();
            ch.per = per;
            ch.instances = instances;
            ch.capacity = capacity;
            ch.base = slot;
            ch.msg_ty = msg_ty;
            for m in &c.modifiers {
                match m.text().as_str() {
                    "reorder" => ch.delivery = Delivery::Reorder,
                    "lossy" => ch.lossy = true,
                    "duplicate" => ch.duplicate = true,
                    "drop when full" => ch.drop_when_full = true,
                    "unfair loss" => {
                        ch.lossy = true;
                        ch.fair_loss = false;
                    }
                    "fifo" => ch.delivery = Delivery::Fifo,
                    "sync" => self.error(
                        m.span,
                        "`sync` channels are not supported by the checker yet",
                    ),
                    other => self.error(m.span, format!("unknown channel option `{other}`")),
                }
            }
            for i in 0..instances {
                let name = match per {
                    None => ch.name.clone(),
                    Some(a) => format!("{}[{}]", ch.name, self.m.actor_copy(a, i)),
                };
                self.m.slots.push(SlotInfo {
                    name,
                    ty: Ty::List(Box::new(ch.msg_ty.clone()), capacity),
                    init: SlotInit::Fixed(Value::list(vec![])),
                });
            }
            slot += instances;
            self.m.channels[id] = ch;
            id += 1;
        }
    }

    fn layout_monitors(&mut self) {
        let ast = self.ast;
        for item in &ast.items {
            let ItemKind::Monitor(mon) = &item.kind else {
                continue;
            };
            let idx = self.monitor_vars.len();
            self.monitor_vars.push(HashMap::new());
            for mi in &mon.items {
                if let ast::MonitorItem::Var(v) = mi {
                    let ty = self.ty(&v.ty).unwrap_or(Ty::Bool);
                    let mut cx = Cx::new(None);
                    let init = self.init_expr(&mut cx, v, &ty);
                    let slot = self.m.slots.len() as Slot;
                    self.monitor_vars[idx].insert(v.name.name.clone(), slot);
                    self.m.slots.push(SlotInfo {
                        name: format!("{} (monitor)", v.name.name),
                        ty,
                        init: SlotInit::Var(init, None),
                    });
                }
            }
        }
    }

    fn compile_defs(&mut self) {
        let ast = self.ast;
        // Actor defs are registered first so global defs can call them.
        for a in 0..self.actor_scopes.len() {
            let item = self.actor_scopes[a].item;
            let ItemKind::Actor(decl) = &ast.items[item].kind else {
                unreachable!()
            };
            for ai in &decl.items {
                if let ast::ActorItem::Def(d) = ai {
                    let id = self.m.defs.len() as u32;
                    self.m.defs.push(Def {
                        name: d.name.name.clone(),
                        params: d.params.len(),
                        frame: 0,
                        names: vec![],
                        body: E::new(K::Lit(Value::None), d.span),
                    });
                    self.actor_scopes[a].defs.insert(d.name.name.clone(), id);
                }
            }
        }
        for item in &ast.items {
            if let ItemKind::Def(d) = &item.kind {
                let Some(G::Def(id)) = self.globals.get(&d.name.name).cloned() else {
                    continue;
                };
                self.compile_def(None, d, id);
            }
        }
        for a in 0..self.actor_scopes.len() {
            let item = self.actor_scopes[a].item;
            let ItemKind::Actor(decl) = &ast.items[item].kind else {
                unreachable!()
            };
            for ai in &decl.items {
                if let ast::ActorItem::Def(d) = ai {
                    let id = self.actor_scopes[a].defs[&d.name.name];
                    self.compile_def(Some(a as u32), d, id);
                }
            }
        }
    }

    fn compile_def(&mut self, actor: Option<u32>, d: &ast::DefDecl, id: u32) {
        let mut cx = Cx::new(actor);
        cx.property = true;
        for p in &d.params {
            let l = cx.local(&p.name.name, BindKind::Scoped);
            // Its type may have no values for one of the checked sizes.
            let errors = self.diags.len();
            let ty = self.ty(&p.ty);
            self.diags.truncate(errors);
            cx.know(&[l], ty);
        }
        let body = self.expr(&mut cx, &d.body);
        self.m.defs[id as usize] = Def {
            name: d.name.name.clone(),
            params: d.params.len(),
            frame: cx.frame as usize,
            names: cx.names,
            body,
        };
    }

    fn compile_units(&mut self) {
        let ast = self.ast;
        // Top-level actions.
        for &i in &self.top_actions.clone() {
            let ItemKind::Action(a) = &ast.items[i].kind else {
                unreachable!()
            };
            let mut cx = Cx::new(None);
            let (prog, fairness, progress) = self.action(&mut cx, a);
            let event = self.syms.intern(&a.name.name);
            self.m.units.push(Unit {
                name: a.name.name.clone(),
                kind: UnitKind::Program {
                    prog,
                    event: Some(event),
                    progress,
                },
                owner: None,
                fairness,
            });
        }
        for a in 0..self.actor_scopes.len() {
            self.compile_actor(a as u32);
        }
        // Lossy and duplicating channels add steps.
        for (c, ch) in self.m.channels.clone().iter().enumerate() {
            for inst in 0..ch.instances {
                let at = match ch.per {
                    None => ch.name.clone(),
                    Some(a) => format!("{}[{}]", ch.name, self.m.actor_copy(a, inst)),
                };
                if ch.lossy {
                    self.m.units.push(Unit {
                        name: format!("lose a message from {at}"),
                        kind: UnitKind::Lose {
                            chan: c as u32,
                            instance: inst,
                        },
                        owner: None,
                        fairness: Fairness::Unfair,
                    });
                }
                if ch.duplicate {
                    self.m.units.push(Unit {
                        name: format!("duplicate a message in {at}"),
                        kind: UnitKind::Duplicate {
                            chan: c as u32,
                            instance: inst,
                        },
                        owner: None,
                        fairness: Fairness::Unfair,
                    });
                }
            }
        }
        if self.m.actors.iter().any(|a| !a.timers.is_empty()) {
            self.m.units.push(Unit {
                name: "time passes".into(),
                kind: UnitKind::Tick,
                owner: None,
                fairness: Fairness::Weak,
            });
        }
    }

    /// Compiles an action body (parameters become `pick`s). Returns the
    /// program, its fairness and whether it is marked `(progress)`.
    fn action(&mut self, cx: &mut Cx, a: &ast::ActionDecl) -> (u32, Fairness, bool) {
        let mut code = Vec::new();
        for p in &a.params {
            let ty = self.ty(&p.ty);
            let domain = match ty.as_ref().map(|t| t.values()) {
                Some(Ok(vals)) => Value::set(vals),
                Some(Err(e)) => {
                    self.error(p.ty.span, format!("a parameter needs a type with a small, fixed set of values, but this type {e}"));
                    Value::empty_set()
                }
                None => Value::empty_set(),
            };
            let l = cx.local(&p.name.name, BindKind::Scoped);
            cx.know(&[l], ty);
            code.push(Ins {
                i: I::Pick(l, E::new(K::Lit(domain), p.ty.span), None),
                span: p.name.span,
            });
        }
        self.block(cx, &a.body, &mut code);
        code.push(Ins {
            i: I::End,
            span: a.span,
        });
        let (fairness, progress) = self.unit_modifiers(&a.modifiers);
        let prog = self.m.programs.len() as u32;
        self.m.programs.push(Program {
            spans: vec![],
            code,
            frame: cx.frame as usize,
            names: std::mem::take(&mut cx.names),
            params: a.params.len(),
        });
        (prog, fairness, progress)
    }

    /// `(unfair)`, `(strongly fair)`, `(progress)`.
    pub fn unit_modifiers(&mut self, mods: &[ast::Modifier]) -> (Fairness, bool) {
        let mut fairness = Fairness::Weak;
        let mut progress = false;
        for m in mods {
            match m.text().as_str() {
                "unfair" => fairness = Fairness::Unfair,
                "strongly fair" => fairness = Fairness::Strong,
                "weakly fair" | "fair" => fairness = Fairness::Weak,
                "progress" => progress = true,
                other => self.error(
                    m.span,
                    format!("unknown option `{other}`; expected unfair, strongly fair or progress"),
                ),
            }
        }
        (fairness, progress)
    }

    fn compile_actor(&mut self, a: u32) {
        let ast = self.ast;
        let item = self.actor_scopes[a as usize].item;
        let ItemKind::Actor(decl) = &ast.items[item].kind else {
            unreachable!()
        };
        let actor = self.m.actors[a as usize].clone();
        let mut paused = false;
        let mut resets: Option<Vec<u32>> = None;
        for m in &decl.modifiers {
            let w: Vec<&str> = m.words.iter().map(|w| w.name.as_str()).collect();
            match w.as_slice() {
                ["may", "pause"] => {
                    paused = true;
                    self.m.actors[a as usize].pauses = true;
                }
                ["restart", "resetting", names @ ..] => {
                    // An actor that `is` another has the list of both.
                    let out = resets.get_or_insert_default();
                    for (k, n) in names.iter().enumerate() {
                        match self.actor_scopes[a as usize].vars.get(*n) {
                            Some(v) => out.push(*v),
                            None => self.error(
                                m.words[k + 2].span,
                                format!("`{n}` is not a variable of `{}`", actor.name),
                            ),
                        }
                    }
                }
                _ => {}
            }
        }
        if resets.is_some() && actor.crashed.is_none() {
            self.error(decl.name.span, "`restart` needs `may crash`");
        }
        let fair = |f: Fairness| if paused { Fairness::Unfair } else { f };
        let mut ignored: Vec<Sym> = Vec::new();
        let mut read_chans: Vec<(u32, bool)> = Vec::new();
        // A handler that reads a queue other than its own copy's.
        let mut others: Option<Span> = None;
        // Programs are shared by all copies; units are per copy.
        let mut programs: Vec<(u32, Fairness, bool, Option<Sym>, String)> = Vec::new();
        for ai in &decl.items {
            match ai {
                ast::ActorItem::Action(act) => {
                    let mut cx = Cx::new(Some(a));
                    let (prog, f, progress) = self.action(&mut cx, act);
                    let sym = self.syms.intern(&act.name.name);
                    programs.push((prog, f, progress, Some(sym), act.name.name.clone()));
                    self.m.actors[a as usize].step_names.push(sym);
                }
                ast::ActorItem::Handler(h) => {
                    let mut cx = Cx::new(Some(a));
                    let mut code = Vec::new();
                    let Some(chan) = &h.channel else {
                        self.error(h.span, "a message handler needs `from channel`");
                        continue;
                    };
                    let span = chan.span;
                    let chan = self.chan_ref(&mut cx, chan);
                    if let Some(c) = &chan {
                        let mine = match &c.index {
                            None => false,
                            Some(e) => matches!(e.k, K::Me),
                        };
                        if c.index.is_some() && !mine {
                            others = others.or(Some(span));
                        } else if c.index.is_none() && self.queue_per_copy(c) {
                            self.error_help(
                                span,
                                "this channel has one queue per actor copy; say which",
                                format!("write `{}[me]`", self.m.channels[c.chan as usize].name),
                            );
                        }
                        if !read_chans.contains(&(c.chan, mine)) {
                            read_chans.push((c.chan, mine));
                        }
                    }
                    cx.pattern = true;
                    let pat = self.pattern(&mut cx, &h.event);
                    cx.pattern = false;
                    if let Some(c) = &chan {
                        self.message_fits(c.chan, &pat, h.event.span);
                    }
                    let name = format!("on {}", pattern_name(&h.event));
                    if let Some(chan) = chan {
                        let lossy_fair = {
                            let ch = &self.m.channels[chan.chan as usize];
                            ch.lossy && ch.fair_loss
                        };
                        code.push(Ins {
                            i: I::Receive { chan, pat },
                            span: h.event.span,
                        });
                        self.block(&mut cx, &h.body, &mut code);
                        code.push(Ins {
                            i: I::End,
                            span: h.span,
                        });
                        let prog = self.m.programs.len() as u32;
                        self.m.programs.push(Program {
                            spans: vec![],
                            code,
                            frame: cx.frame as usize,
                            names: cx.names,
                            params: 0,
                        });
                        let f = if lossy_fair {
                            Fairness::Strong
                        } else {
                            Fairness::Weak
                        };
                        programs.push((prog, f, false, None, name));
                    }
                }
                ast::ActorItem::Process {
                    modifiers,
                    body,
                    span,
                } => {
                    self.process(a, modifiers, body, *span);
                }
                ast::ActorItem::Ignore { messages, .. } => {
                    for m in messages {
                        match &m.kind {
                            ExprKind::Name(n) => ignored.push(self.syms.intern(&n.name)),
                            _ => self.error(
                                m.span,
                                "`ignore` lists message names, like `ignore Ping, Pong`",
                            ),
                        }
                    }
                }
                ast::ActorItem::Defer { span, .. } => {
                    self.error(*span, "`defer` is not supported by the checker yet");
                }
                _ => {}
            }
        }
        if let (Some(span), false) = (others, ignored.is_empty()) {
            self.error_help(
                span,
                "`ignore` only works with handlers that read their own queue",
                "write `[me]` here, or a handler for each message instead of `ignore`",
            );
        }
        // Units for each copy.
        let actor = self.m.actors[a as usize].clone();
        for copy in 0..actor.copies {
            let who = self.m.actor_copy(a, copy);
            if let Some(p) = &actor.process {
                self.m.units.push(Unit {
                    name: format!("{who} process"),
                    kind: UnitKind::Process,
                    owner: Some((a, copy)),
                    fairness: fair(p.fairness),
                });
            }
            for (prog, f, progress, event, name) in &programs {
                self.m.units.push(Unit {
                    name: format!("{who}.{name}"),
                    kind: UnitKind::Program {
                        prog: *prog,
                        event: *event,
                        progress: *progress,
                    },
                    owner: Some((a, copy)),
                    fairness: fair(*f),
                });
            }
            if !ignored.is_empty() {
                for &(chan, mine) in &read_chans {
                    let ch = &self.m.channels[chan as usize];
                    let instance = if mine { copy } else { 0 };
                    if instance >= ch.instances {
                        continue;
                    }
                    self.m.units.push(Unit {
                        name: format!("{who} ignores a message"),
                        kind: UnitKind::Ignore {
                            chan,
                            instance,
                            names: ignored.clone(),
                        },
                        owner: Some((a, copy)),
                        fairness: fair(Fairness::Weak),
                    });
                }
            }
            if actor.crashed.is_some() {
                self.m.units.push(Unit {
                    name: format!("{who} crashes"),
                    kind: UnitKind::Crash,
                    owner: Some((a, copy)),
                    fairness: Fairness::Unfair,
                });
                if let Some(reset) = &resets {
                    self.m.units.push(Unit {
                        name: format!("{who} restarts"),
                        kind: UnitKind::Restart {
                            reset: reset.clone(),
                        },
                        owner: Some((a, copy)),
                        fairness: Fairness::Unfair,
                    });
                }
            }
        }
    }

    /// The rest: `done when`, `assume`, the exploration constraint, monitors
    /// and properties.
    fn compile_rest(&mut self) {
        let ast = self.ast;
        for item in &ast.items {
            match &item.kind {
                ItemKind::View(items) => {
                    for view in items {
                        if let ast::ViewItem::Group {
                            name,
                            levels,
                            actor,
                            ..
                        } = view
                        {
                            if self.m.view_groups.iter().any(|(n, _)| n == &name.name) {
                                self.error(
                                    name.span,
                                    format!("duplicate view group `{}`", name.name),
                                );
                                continue;
                            }
                            let mut actors = self.m.actors.iter();
                            let actor = actors.position(|a| Some(&a.name) == actor.as_ref());
                            let actor = actor.map(|a| a as u32);
                            let key = levels
                                .iter()
                                .map(|v| self.expr(&mut Cx::new(actor), v))
                                .collect();
                            self.m.view_groups.push((name.name.clone(), key));
                        }
                        if let ast::ViewItem::StateColour {
                            condition, colour, ..
                        } = view
                        {
                            let predicate = self.expr(&mut Cx::new(None), condition);
                            self.state_only(&predicate, "`state when`");
                            self.m.state_colours.push((predicate, colour.value.clone()));
                        }
                        if let ast::ViewItem::Show { name, value, .. } = view {
                            if self.m.view_shows.iter().any(|s| s.name == name.name) {
                                self.error(name.span, format!("`{}` is already shown", name.name));
                                continue;
                            }
                            if let Some(G::Var(_)) = self.globals.get(&name.name) {
                                self.error(
                                    name.span,
                                    format!("`{}` is already a variable", name.name),
                                );
                                continue;
                            }
                            let cx = &mut Cx::new(None);
                            cx.property = true;
                            let value = self.expr(cx, value);
                            self.state_only(&value, "`show`");
                            let ty = self.ty_of(cx, &value);
                            let name = name.name.clone();
                            self.m.view_shows.push(ViewShow { name, value, ty });
                        }
                        if let ast::ViewItem::Layout { targets, .. } = view {
                            for target in targets {
                                let ExprKind::Name(n) = &target.kind else {
                                    continue;
                                };
                                let Some(G::Type(i)) = self.globals.get(&n.name).cloned() else {
                                    continue;
                                };
                                let ty = self.type_item(i, n.span);
                                if matches!(&ty, Some(Ty::OneOf(vs)) if vs.iter().all(|v| matches!(v, Value::Sym(_))))
                                {
                                    self.m.view_types.extend(ty.map(|ty| (n.name.clone(), ty)));
                                }
                            }
                        }
                    }
                }
                ItemKind::DoneWhen(e) => {
                    let mut cx = Cx::new(None);
                    cx.property = true;
                    let c = self.expr(&mut cx, e);
                    self.state_only(&c, "`done when`");
                    if self.m.done_when.is_some() {
                        self.error(item.span, "only one `done when` is allowed");
                    }
                    self.m.done_when = Some(c);
                }
                ItemKind::Assume(e) => {
                    let mut cx = Cx::new(None);
                    cx.property = true;
                    let c = self.expr(&mut cx, e);
                    self.state_only(&c, "`assume`");
                    self.m.assumes.push(c);
                }
                ItemKind::Check(items) => {
                    for ci in items {
                        if let ast::CheckItem::Setting {
                            words,
                            value: Some(v),
                            ..
                        } = ci
                        {
                            let key: Vec<&str> = words.iter().map(|w| w.name.as_str()).collect();
                            if key == ["explore", "only", "where"] {
                                let mut cx = Cx::new(None);
                                cx.property = true;
                                let c = self.expr(&mut cx, v);
                                self.state_only(&c, "`explore only where`");
                                self.m.settings.constraint = Some(c);
                            } else if key == ["ignore"] {
                                let mut cx = Cx::new(None);
                                cx.property = true;
                                let c = self.expr(&mut cx, v);
                                match c.k {
                                    K::Global(slot) => {
                                        if !self.m.settings.ignore.contains(&slot) {
                                            self.m.settings.ignore.push(slot);
                                            self.ignore_spans.insert(slot, v.span);
                                        }
                                    }
                                    _ => self.error_help(
                                        v.span,
                                        "`ignore` takes a global variable",
                                        "write `ignore x` with one variable per line",
                                    ),
                                }
                            }
                        }
                    }
                }
                ItemKind::Refines { path, .. } => self.m.note(
                    path.span,
                    format!("`refines` is not checked here: cannot read {}", path.value),
                ),
                _ => {}
            }
        }
        self.promises();
        self.monitors();
        self.properties();
        self.progress_property();
        self.enabled_in_steps();
        self.m.has_processes = self.m.actors.iter().any(|a| a.process.is_some());
    }

    /// Reports a condition that looks at the last step, itself or through a
    /// definition, where only the state is known.
    pub fn state_only(&mut self, e: &E, place: &str) {
        if crate::explore::step_sensitive(&self.m.defs, e) {
            self.error(
                e.span,
                format!("{place} is about one state, so it cannot use `was` or `last step is`"),
            );
        }
    }

    /// Reports a step that asks, through a definition, what is `enabled`: the
    /// answer could depend on the step itself.
    fn enabled_in_steps(&mut self) {
        let mut found = vec![];
        for ins in self.m.programs.iter().flat_map(|p| &p.code) {
            crate::visit::instruction(&ins.i, &mut |e, _| {
                if crate::explore::asks_enabled(&self.m.defs, e) {
                    found.push(e.span);
                }
            });
        }
        for span in found {
            self.error(
                span,
                "`enabled` is only allowed in properties, not in a step",
            );
        }
    }

    /// Notes processes that a fair run may leave waiting on a lossy channel.
    fn note_lossy_receives(&mut self) {
        let about_runs = self
            .m
            .properties
            .iter()
            .any(|p| p.instances.iter().any(|i| matches!(i.check, Check::Ltl(_))));
        if !about_runs {
            return;
        }
        for a in 0..self.m.actors.len() {
            let Some(p) = &self.m.actors[a].process else {
                continue;
            };
            // The units say how fair it really is: `may pause` overrides
            // what the process asks for.
            let weak = self.m.units.iter().any(|u| {
                matches!(u.kind, UnitKind::Process)
                    && u.owner.is_some_and(|(owner, _)| owner as usize == a)
                    && u.fairness == Fairness::Weak
            });
            if !weak {
                continue;
            }
            let lossy = self.m.programs[p.prog as usize]
                .code
                .iter()
                .find_map(|ins| match &ins.i {
                    I::Receive { chan, .. } => {
                        let ch = &self.m.channels[chan.chan as usize];
                        (ch.lossy && ch.fair_loss).then(|| (ins.span, ch.name.clone()))
                    }
                    _ => None,
                });
            if let Some((span, chan)) = lossy {
                let name = &self.m.actors[a].name;
                let note = format!(
                    "The process of `{name}` receives from the lossy channel `{chan}`, and a message that is lost again and again may keep it waiting forever. Write `process (strongly fair):` if a message sent often enough must get through, as it does for `on … from {chan}`."
                );
                self.m.note(span, note);
            }
        }
    }

    /// When any action or step is marked `(progress)`, every fair run must
    /// take progress steps again and again: no livelock (§4.6).
    fn progress_property(&mut self) {
        let marked = self.m.units.iter().any(|u| match &u.kind {
            UnitKind::Program { progress, .. } => *progress,
            _ => false,
        }) || self
            .m
            .actors
            .iter()
            .any(|a| a.process.as_ref().is_some_and(|p| !p.progress.is_empty()));
        if !marked {
            return;
        }
        let atom = E::new(K::LastStep(Box::new(EventPat::Progress)), Span::default());
        let f = Formula::Always(Box::new(Formula::Eventually(Box::new(Formula::Atom(atom)))));
        self.m.properties.push(Property {
            name: "progress: no cycle without a progress step".into(),
            span: Span::default(),
            instances: vec![Instance {
                binding: String::new(),
                check: Check::Ltl(f),
                frame: 0,
                names: vec![],
            }],
        });
    }

    fn finish(mut self) -> Model {
        self.sync_model();
        self.fold_constant_defs();
        self.note_lossy_receives();
        for slot in self.m.settings.ignore.clone() {
            if crate::visit::steers(&self.m, slot) {
                let name = &self.m.slots[slot as usize].name;
                self.m.note(self.ignore_spans[&slot], format!(
                    "`ignore {name}`: something other than `{name}` itself reads `{name}`, so states that differ only in it may behave differently; treating them as the same, as every check but `engine simulate` does, can hide or invent failures."
                ));
            } else if crate::visit::asked(&self.m, slot) {
                let name = &self.m.slots[slot as usize].name;
                self.m.note(self.ignore_spans[&slot], format!(
                    "`ignore {name}`: a rule uses `enabled`, and whether a step can happen may depend on `{name}`, so treating states that differ only in it as the same can hide or invent failures."
                ));
            }
        }
        self.m.syms = self.syms;
        self.m
    }

    /// Definitions without parameters that read no state are computed once.
    fn fold_constant_defs(&mut self) {
        for i in 0..self.m.defs.len() {
            if self.m.defs[i].params > 0 {
                continue;
            }
            let body = self.m.defs[i].body.clone();
            if !crate::explore::state_free(&self.m.defs, &body) {
                continue;
            }
            let mut frame = vec![Value::None; self.m.defs[i].frame];
            if let Ok(v) = eval::eval_const(&self.m, &body, &mut frame) {
                self.m.defs[i].body = E::new(K::Lit(v), body.span);
            }
        }
    }

    /// Adds slots for the locals of actor `a`'s process, `n` per copy, after
    /// all other state.
    pub fn add_frame_slots(&mut self, a: u32, n: u32) {
        let base = self.m.slots.len() as u32;
        let copies = self.m.actors[a as usize].copies;
        for copy in 0..copies {
            for l in 0..n {
                self.m.slots.push(SlotInfo {
                    name: format!("{} local {l}", self.m.actor_copy(a, copy)),
                    ty: Ty::Int,
                    init: SlotInit::Fixed(Value::None),
                });
            }
        }
        self.m.actors[a as usize].frame = Some((base, n));
    }
}

/// Whether a timer with a value of type `t` keeps to it until it is 0.
fn counts_down(t: &Ty) -> bool {
    match t {
        Ty::Int => true,
        Ty::Range(lo, hi) => (*lo..=*hi).contains(&0),
        Ty::OneOf(s) => (0..).zip(s.iter()).all(|(n, v)| *v == Value::Int(n)),
        Ty::Optional(t) => counts_down(t),
        _ => false,
    }
}

fn collect_labels(body: &[ast::Stmt], out: &mut HashSet<String>) {
    for s in body {
        match &s.kind {
            ast::StmtKind::Then { label: Some(l), .. } => {
                out.insert(l.name.clone());
            }
            ast::StmtKind::If {
                branches,
                otherwise,
            } => {
                for (_, b) in branches {
                    collect_labels(b, out);
                }
                if let Some(b) = otherwise {
                    collect_labels(b, out);
                }
            }
            ast::StmtKind::Match { cases, .. } => {
                for c in cases {
                    collect_labels(&c.body, out);
                }
            }
            ast::StmtKind::For { body, .. } | ast::StmtKind::Loop(body) => {
                collect_labels(body, out)
            }
            _ => {}
        }
    }
}

/// A short name for a handler's pattern: `Request` for `Request(from: x)`.
fn pattern_name(e: &ast::Expr) -> String {
    match &e.kind {
        ExprKind::Name(n) => n.name.clone(),
        ExprKind::Call { callee, .. } => pattern_name(callee),
        _ => "message".into(),
    }
}

pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::{dedup, edit_distance, Interner};
    use qedo_core::{Diagnostic, Span};

    #[test]
    fn names_are_in_the_order_of_their_symbols() {
        let mut syms = Interner::default();
        for name in ["b", "a", "b"] {
            syms.intern(name);
        }
        assert_eq!(syms.names(), ["b", "a"]);
    }

    #[test]
    fn dedup_drops_only_exact_repeats() {
        let at = |start| Span {
            start,
            end: start + 1,
        };
        let ds = vec![
            Diagnostic::error(at(4), "b"),
            Diagnostic::error(at(4), "a"),
            Diagnostic::error(at(4), "a"),
            Diagnostic::error(at(9), "a"),
        ];
        let got: Vec<_> = dedup(ds)
            .into_iter()
            .map(|d| (d.span.start, d.message))
            .collect();
        let want = [(4, "a"), (4, "b"), (9, "a")].map(|(s, m)| (s, m.to_string()));
        assert_eq!(got, want);
    }

    #[test]
    fn edit_distances() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("abc", ""), 3);
        assert_eq!(edit_distance("", "ab"), 2);
        assert_eq!(edit_distance("ab", "ba"), 2);
        assert_eq!(edit_distance("colou", "colour"), 1);
        assert_eq!(edit_distance("same", "same"), 0);
    }
}
