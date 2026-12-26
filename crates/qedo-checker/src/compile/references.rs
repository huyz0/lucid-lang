//! Editor reference index. Run the declaration pass, then visit the original
//! AST with compiler scopes. No lowering, sweep expansion or state exploration.
use super::{stmt::ends_step, Bind, BindKind, Compiler, Cx, G};
use qedo_core::{ast::*, Span};
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
pub struct Symbol {
    pub kind: &'static str,
    pub declaration: Span,
    pub uses: Vec<Span>,
    pub ambiguous: bool,
    ty: Option<String>,
}
#[path = "completion.rs"]
mod completion;
pub use completion::{complete, Completions};
type Id = usize;
type Ty = Option<String>;
#[derive(Default)]
struct Index {
    symbols: Vec<Symbol>,
    names: HashMap<String, HashMap<String, Id>>,
    fields: HashMap<String, Vec<(String, Ty)>>,
    aliases: HashMap<String, String>,
    literals: HashSet<String>,
    /// Inside `enabled`, where names in patterns are values.
    asks: bool,
    /// Inside the message of `A receives M` or `A sends M`.
    message: bool,
    /// The name `p` of the event around this message, `A[p] receives M`.
    copy: Option<String>,
    /// Inside the event of a monitor's `on`.
    on: bool,
    locals: Vec<Id>,
    owner: String,
    unknown: HashSet<String>,
    probe: Option<completion::Probe>,
}

pub fn resolve(src: &str) -> Option<Vec<Symbol>> {
    let parsed = qedo_core::parse(src);
    if parsed.has_errors() {
        return None;
    }
    let mut r = index(src, &parsed.model, None);
    // A dynamically selected member may belong to more than one actor.
    // Don't offer a partial edit when the receiver type is unknown.
    for (owner, table) in &r.names {
        if owner.is_empty() {
            continue;
        }
        for name in &r.unknown {
            if let Some(&id) = table.get(name) {
                r.symbols[id].ambiguous = true;
            }
        }
    }
    Some(r.symbols)
}

fn index(src: &str, model: &Model, probe: Option<completion::Probe>) -> Index {
    let mut compiler = Compiler::new(src, model, HashMap::new());
    compiler.collect();
    let mut r = Index {
        probe,
        ..Index::default()
    };
    for (key, g) in compiler.globals {
        if matches!(g, G::Const(_) | G::EnumConst(_) | G::Variant(..)) {
            r.literals.insert(key);
        }
    }
    for item in &model.items {
        r.collect(&item.kind);
    }
    let mut cx = Cx::new(None);
    for item in &model.items {
        cx.push();
        r.item(&mut cx, &item.kind);
        cx.pop();
    }
    r
}

fn ty(t: &TypeExpr) -> Ty {
    match &t.kind {
        TypeKind::Named(n) => Some(n.name.clone()),
        TypeKind::Optional(t)
        | TypeKind::List { elem: t, .. }
        | TypeKind::Set(t)
        | TypeKind::Map { value: t, .. } => ty(t),
        _ => None,
    }
}

impl Index {
    fn add(&mut self, span: Span, kind: &'static str, ty: Ty) -> Id {
        let id = self.symbols.len();
        self.symbols.push(Symbol {
            kind,
            declaration: span,
            uses: vec![],
            ambiguous: false,
            ty,
        });
        id
    }
    fn declare(&mut self, n: &Ident, kind: &'static str, t: Ty) {
        let id = self.add(n.span, kind, t);
        if let Some(prev) = self
            .names
            .entry(self.owner.clone())
            .or_default()
            .insert(n.name.clone(), id)
        {
            self.symbols[prev].ambiguous = true;
            self.symbols[id].ambiguous = true;
        }
    }
    fn collect(&mut self, item: &ItemKind) {
        use ItemKind as I;
        match item {
            I::Const { name, .. } => self.declare(name, "const", None),
            // Its names are not in this file.
            I::Use {
                alias: Some(name), ..
            } => self.declare(name, "module", Some(format!("{}.", name.name))),
            I::Type { name, def } => {
                self.declare(name, "type", None);
                let fields = |fs: &[Field]| {
                    fs.iter()
                        .map(|f| (f.name.name.clone(), ty(&f.ty)))
                        .collect()
                };
                match def {
                    TypeDef::Union(vs) => {
                        for v in vs {
                            self.declare(&v.name, "state", Some(name.name.clone()));
                            self.fields.insert(v.name.name.clone(), fields(&v.fields));
                        }
                    }
                    TypeDef::Record(fs) => {
                        self.fields.insert(name.name.clone(), fields(fs));
                    }
                    TypeDef::Alias(t) => {
                        if let Some(to) = ty(t) {
                            self.aliases.insert(name.name.clone(), to);
                        }
                    }
                }
            }
            I::Var(v) => self.declare(&v.name, "var", ty(&v.ty)),
            I::Def(d) => self.declare(&d.name, "def", None),
            I::Action(a) => self.declare(&a.name, "action", None),
            I::Channel(c) => self.declare(&c.name, "channel", None),
            I::Expect { name, .. } => {
                self.add(name.span, "property", None);
            }
            I::Actor(a) => {
                self.declare(&a.name, "actor", Some(a.name.name.clone()));
                self.owner = a.name.name.clone();
                for it in &a.items {
                    match it {
                        ActorItem::Var(v) => self.declare(&v.name, "var", ty(&v.ty)),
                        ActorItem::Def(d) => self.declare(&d.name, "def", None),
                        ActorItem::Action(a) => self.declare(&a.name, "action", None),
                        ActorItem::Process { body, .. } => self.labels(body),
                        ActorItem::Timer { name, .. } => self.declare(name, "timer", None),
                        _ => {}
                    }
                }
                self.owner.clear();
            }
            I::Monitor(m) => {
                self.owner = format!("#{}", m.name.span.start);
                for it in &m.items {
                    if let MonitorItem::Var(v) = it {
                        self.declare(&v.name, "var", ty(&v.ty));
                    }
                }
                self.owner.clear();
            }
            _ => {}
        }
    }

    fn labels(&mut self, b: &Block) {
        use StmtKind as S;
        for s in b {
            match &s.kind {
                S::Then { label: Some(n), .. } => self.declare(n, "then", None),
                S::For { body, .. } | S::Loop(body) => self.labels(body),
                S::If {
                    branches,
                    otherwise,
                } => {
                    for (_, b) in branches {
                        self.labels(b);
                    }
                    if let Some(b) = otherwise {
                        self.labels(b);
                    }
                }
                S::Match { cases, .. } => {
                    for c in cases {
                        self.labels(&c.body);
                    }
                }
                _ => {}
            }
        }
    }
    fn bind(&mut self, cx: &mut Cx, n: &Ident, t: Ty, k: BindKind) {
        let id = self.add(n.span, "local", t);
        let slot = cx.local(&n.name, k);
        debug_assert_eq!(slot as usize, self.locals.len());
        self.locals.push(id);
    }
    fn get(&self, owner: &str, n: &Ident) -> Option<Id> {
        self.names.get(owner)?.get(&n.name).copied()
    }
    fn hit(&mut self, id: Option<Id>, n: &Ident) -> Ty {
        let s = &mut self.symbols[id?];
        s.uses.push(n.span);
        s.ty.clone()
    }
    fn global(&mut self, n: &Ident) -> Ty {
        // `Lock.Phase` as a type.
        if let Some((module, _)) = n.name.split_once('.') {
            let start = n.span.start as usize;
            let module = Ident {
                name: module.into(),
                span: Span::new(start, start + module.len()),
            };
            self.hit(self.get("", &module), &module);
            return Some(n.name.clone());
        }
        self.hit(self.get("", n), n)
    }
    fn member(&mut self, t: Ty, n: &Ident) -> Ty {
        let Some(mut owner) = t else {
            self.unknown.insert(n.name.clone());
            return None;
        };
        for _ in 0..self.aliases.len() {
            let Some(next) = self.aliases.get(&owner) else {
                break;
            };
            owner = next.clone();
        }
        if let Some(fs) = self.fields.get(&owner) {
            return fs.iter().find(|(k, _)| k == &n.name)?.1.clone();
        }
        self.hit(self.get(&owner, n), n)
    }
    fn name(&mut self, cx: &Cx, n: &Ident) -> Ty {
        if let Some(Bind::Local(slot, k)) = cx.lookup(&n.name) {
            if *k == BindKind::Expired {
                return None;
            }
            return self.hit(Some(self.locals[*slot as usize]), n);
        }
        if n.name == "me" {
            return Some(self.owner.clone());
        }
        self.hit(self.get(&self.owner, n).or_else(|| self.get("", n)), n)
    }
    /// The actor and the name in `A[p]`.
    fn copy_of<'e>(&self, cx: &Cx, e: &'e Expr) -> Option<(&'e Expr, &'e Ident)> {
        let ExprKind::Index { base, index } = &e.kind else {
            return None;
        };
        let ExprKind::Name(i) = &index.kind else {
            return None;
        };
        let (b, kind) = match &base.kind {
            // A monitor's own variable hides an actor.
            ExprKind::Name(b) if self.owner.is_empty() || self.get(&self.owner, b).is_none() => {
                (b, "actor")
            }
            // What a module has is not known here: `Lock.A[p]`.
            ExprKind::Field { base, .. } => match &base.kind {
                ExprKind::Name(b) => (b, "module"),
                _ => return None,
            },
            _ => return None,
        };
        let is = self.symbols[self.get("", b)?].kind == kind;
        (is && cx.lookup(&b.name).is_none()).then_some((base, i))
    }
    /// The actor of an event. In `A[p]`, an unknown `p` is set by the event.
    fn who(&mut self, cx: &mut Cx, e: &Expr) -> Ty {
        if let Some((actor, n)) = self.copy_of(cx, e) {
            let known = cx.lookup(&n.name).is_some()
                // `on A[p]` sets a new name, also where a variable has it.
                || !self.on && self.get(&self.owner, n).is_some()
                || self.get("", n).is_some()
                // `red` of `const Names = {red, green}` is only known here.
                || self.literals.contains(&n.name);
            if !self.asks && !known {
                self.bind(cx, n, None, BindKind::Step);
                return self.expr(cx, actor);
            }
        }
        self.expr(cx, e)
    }
    /// `A.Step` or `A[p].Step` as an event, or any other event.
    fn event(&mut self, cx: &mut Cx, e: &Expr) {
        match &e.kind {
            ExprKind::Field { base, field } => {
                let t = self.who(cx, base);
                self.capture(cx, field, t.clone());
                self.member(t, field);
            }
            _ => drop(self.expr(cx, e)),
        }
    }
    fn pattern(&mut self, cx: &mut Cx, e: &Expr, t: Ty) {
        match &e.kind {
            ExprKind::Name(n) if n.name == "_" => {}
            ExprKind::Name(_) if self.asks => drop(self.expr(cx, e)),
            // The message is compared with the value of `v` in `for each v`.
            ExprKind::Name(n)
                if self.message
                    && (matches!(cx.lookup(&n.name), Some(Bind::Local(_, BindKind::Scoped)))
                        || self.copy.as_ref() == Some(&n.name)) =>
            {
                drop(self.name(cx, n))
            }
            ExprKind::Name(n) if !self.literals.contains(&n.name) => {
                // Capture the surrounding scope before the pattern introduces a binding.
                self.capture(cx, n, None);
                self.bind(cx, n, t, BindKind::Step)
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Name(n) = &callee.kind {
                    self.global(n);
                    for (i, a) in args.iter().enumerate() {
                        let ty = self
                            .fields
                            .get(&n.name)
                            .and_then(|fs| match &a.name {
                                Some(k) => fs.iter().find(|(s, _)| s == &k.name),
                                None => fs.get(i),
                            })
                            .and_then(|(_, ty)| ty.clone());
                        self.pattern(cx, &a.value, ty);
                    }
                }
            }
            ExprKind::Tuple(es) => {
                for e in es {
                    self.pattern(cx, e, None);
                }
            }
            _ => {
                self.expr(cx, e);
            }
        }
    }
    fn expr(&mut self, cx: &mut Cx, e: &Expr) -> Ty {
        use ExprKind as E;
        match &e.kind {
            E::Name(n) => {
                self.capture(cx, n, None);
                return self.name(cx, n);
            }
            E::Field { base, field }
            | E::IsAt {
                subject: base,
                step: field,
            } => {
                let t = self.expr(cx, base);
                self.capture(cx, field, t.clone());
                return self.member(t, field);
            }
            E::Index { base, index } => {
                self.expr(cx, index);
                return self.expr(cx, base);
            }
            E::Call { callee, args } => {
                let t = self.expr(cx, callee);
                for a in args {
                    self.expr(cx, &a.value);
                }
                return t;
            }
            E::Record { name, fields } => {
                self.global(name);
                for (_, v) in fields {
                    self.expr(cx, v);
                }
                return Some(name.name.clone());
            }
            E::Quantifier {
                names,
                domain,
                filter,
                body,
                ..
            }
            | E::Comprehension {
                names,
                domain,
                filter,
                element: body,
                ..
            } => {
                let t = self.expr(cx, domain);
                cx.push();
                for n in names {
                    self.bind(cx, n, t.clone(), BindKind::Scoped);
                }
                if let Some(f) = filter {
                    self.expr(cx, f);
                }
                let result = self.expr(cx, body);
                if let E::Comprehension { value: Some(v), .. } = &e.kind {
                    self.expr(cx, v);
                }
                cx.pop();
                if let E::Quantifier {
                    kind: QuantKind::Choose,
                    ..
                } = &e.kind
                {
                    return t;
                }
                return result;
            }
            E::Fold {
                result,
                first,
                names,
                domain,
                filter,
                body,
            } => {
                let start = self.expr(cx, first);
                let t = self.expr(cx, domain);
                cx.push();
                self.bind(cx, result, start.clone(), BindKind::Scoped);
                for n in names {
                    self.bind(cx, n, t.clone(), BindKind::Scoped);
                }
                if let Some(f) = filter {
                    self.expr(cx, f);
                }
                self.expr(cx, body);
                cx.pop();
                return start;
            }
            E::Unary {
                op: UnaryOp::Enabled,
                operand,
            } => {
                let asks = std::mem::replace(&mut self.asks, true);
                self.expr(cx, operand);
                self.asks = asks;
            }
            E::LastStep(event) => self.event(cx, event),
            E::Unary { operand, .. } | E::Expired(operand) | E::IsDone(operand) => {
                self.expr(cx, operand);
            }
            E::Seq { kind, lhs, rhs } => {
                let without = match kind {
                    SeqKind::Without(w) => Some(&**w),
                    _ => None,
                };
                // Names in one event are not for the others.
                for event in [Some(&**lhs), without, Some(&**rhs)].into_iter().flatten() {
                    cx.push();
                    self.event(cx, event);
                    cx.pop();
                }
            }
            E::Binary { lhs, rhs, .. } => {
                let t = self.expr(cx, lhs);
                if matches!(
                    e.kind,
                    E::Binary {
                        op: BinaryOp::Eq | BinaryOp::Ne,
                        ..
                    }
                ) {
                    self.expect_at(rhs, t);
                }
                self.expr(cx, rhs);
            }
            E::Cond {
                then,
                cond,
                otherwise,
            } => {
                self.expr(cx, cond);
                let a = self.expr(cx, then);
                if a == self.expr(cx, otherwise) {
                    return a;
                }
            }
            E::Tuple(es) | E::List(es) | E::Set(es) => {
                for v in es {
                    self.expr(cx, v);
                }
            }
            E::MapLit(entries) => {
                for (k, v) in entries {
                    self.expr(cx, k);
                    self.expr(cx, v);
                }
            }
            E::Message {
                subject, message, ..
            } => {
                self.who(cx, subject);
                let copy = self.copy_of(cx, subject).map(|(_, n)| n.name.clone());
                let copy = std::mem::replace(&mut self.copy, copy);
                let was = std::mem::replace(&mut self.message, true);
                self.pattern(cx, message, None);
                (self.message, self.copy) = (was, copy);
            }
            E::EmptyBraces | E::Int(_) | E::Bool(_) | E::None | E::Str(_) => {}
        }
        None
    }

    fn block(&mut self, cx: &mut Cx, b: &Block) {
        use StmtKind as S;
        cx.push();
        for s in b {
            match &s.kind {
                S::Assign { target, value, .. }
                | S::StartTimer {
                    timer: target,
                    duration: value,
                } => {
                    let t = self.expr(cx, target);
                    self.expect_at(value, t);
                    self.expr(cx, value);
                }
                S::Let { names, value } => {
                    let t = self.expr(cx, value);
                    for n in names {
                        self.bind(cx, n, t.clone(), BindKind::Step);
                    }
                }
                S::When(e) | S::Spawn(e) | S::Assert { cond: e, .. } => {
                    self.expr(cx, e);
                }
                S::Pick {
                    name,
                    domain,
                    weights,
                } => {
                    let t = self.expr(cx, domain);
                    if let Some(w) = weights {
                        self.expr(cx, w);
                    }
                    self.bind(cx, name, t, BindKind::Step);
                }
                S::If {
                    branches,
                    otherwise,
                } => {
                    let names = cx.scopes.clone();
                    for (c, b) in branches {
                        cx.scopes.clone_from(&names);
                        self.expr(cx, c);
                        self.block(cx, b);
                    }
                    if let Some(b) = otherwise {
                        cx.scopes.clone_from(&names);
                        self.block(cx, b);
                    }
                    if ends_step(std::slice::from_ref(s)) {
                        cx.expire_step_locals();
                    }
                }
                S::Match { scrutinee, cases } => {
                    let t = self.expr(cx, scrutinee);
                    let names = cx.scopes.clone();
                    for c in cases {
                        cx.scopes.clone_from(&names);
                        cx.push();
                        self.pattern(cx, &c.pattern, t.clone());
                        self.block(cx, &c.body);
                        cx.pop();
                    }
                    if ends_step(std::slice::from_ref(s)) {
                        cx.expire_step_locals();
                    }
                }
                S::For {
                    names,
                    domain,
                    body,
                } => {
                    let t = self.expr(cx, domain);
                    cx.push();
                    for n in names {
                        self.bind(cx, n, t.clone(), BindKind::Scoped);
                    }
                    self.block(cx, body);
                    cx.pop();
                }
                S::Loop(b) => self.block(cx, b),
                S::Then { .. } => cx.expire_step_locals(),
                S::Send { message, channel } | S::Broadcast { message, channel } => {
                    self.expr(cx, message);
                    self.expr(cx, channel);
                }
                S::Receive { pattern, channel } => {
                    self.expr(cx, channel);
                    self.pattern(cx, pattern, None);
                }
                S::Stop | S::Fail(_) => {}
            }
        }
        cx.pop();
    }
    fn ty(&mut self, cx: &mut Cx, t: &TypeExpr) {
        use TypeKind as T;
        match &t.kind {
            T::Named(n) => {
                self.global(n);
            }
            T::Range { lo, hi } => {
                self.expr(cx, lo);
                self.expr(cx, hi);
            }
            T::Tuple(ts) => {
                for t in ts {
                    self.ty(cx, t);
                }
            }
            T::Set(t) | T::Optional(t) => self.ty(cx, t),
            T::List { elem, max } => {
                self.ty(cx, elem);
                self.expr(cx, max);
            }
            T::Map { key, value } => {
                self.ty(cx, key);
                self.ty(cx, value);
            }
        }
    }
    fn var(&mut self, cx: &mut Cx, v: &VarDecl) {
        self.ty(cx, &v.ty);
        if let Some(Init::Value(e) | Init::AnyOf(e)) = &v.init {
            self.expect_at(e, ty(&v.ty));
            self.expr(cx, e);
        }
    }
    fn params(&mut self, cx: &mut Cx, ps: &[Param]) {
        for p in ps {
            self.ty(cx, &p.ty);
            self.bind(cx, &p.name, ty(&p.ty), BindKind::Scoped);
        }
    }
    fn def(&mut self, cx: &mut Cx, d: &DefDecl) {
        self.params(cx, &d.params);
        let t = self.expr(cx, &d.body);
        if let Some(id) = self.get(&self.owner, &d.name) {
            self.symbols[id].ty = t;
        }
    }
    fn action(&mut self, cx: &mut Cx, a: &ActionDecl) {
        self.params(cx, &a.params);
        self.block(cx, &a.body);
    }
    fn handler(&mut self, cx: &mut Cx, h: &Handler) {
        cx.push();
        if let Some(c) = &h.channel {
            self.expr(cx, c);
            self.pattern(cx, &h.event, None);
        } else {
            self.on = true;
            self.event(cx, &h.event);
            self.on = false;
        }
        self.block(cx, &h.body);
        cx.pop();
    }
    fn item(&mut self, cx: &mut Cx, item: &ItemKind) {
        use ItemKind as I;
        match item {
            I::Model(_) => {}
            I::Const { value, .. }
            | I::Expect { formula: value, .. }
            | I::DoneWhen(value)
            | I::Assume(value) => {
                self.expr(cx, value);
            }
            I::Scenario { pattern, .. } => self.event(cx, pattern),
            I::Fair { steps, .. } => {
                let asks = std::mem::replace(&mut self.asks, true);
                self.expr(cx, steps);
                self.asks = asks;
            }
            I::Type { def, .. } => match def {
                TypeDef::Alias(t) => self.ty(cx, t),
                TypeDef::Record(fs) => {
                    for f in fs {
                        self.ty(cx, &f.ty);
                    }
                }
                TypeDef::Union(vs) => {
                    for v in vs {
                        for f in &v.fields {
                            self.ty(cx, &f.ty);
                        }
                    }
                }
            },
            I::Refines { means, .. } => {
                for (_, value) in means {
                    self.expr(cx, value);
                }
            }
            I::Var(v) => self.var(cx, v),
            I::Def(d) => self.def(cx, d),
            I::Action(a) => self.action(cx, a),
            I::Channel(c) => {
                if let Some(p) = &c.per {
                    self.global(p);
                }
                self.ty(cx, &c.message);
                self.expr(cx, &c.capacity);
            }
            I::Actor(a) => {
                if let Multiplicity::Count(e) | Multiplicity::In(e) | Multiplicity::Pool(e) =
                    &a.multiplicity
                {
                    self.expr(cx, e);
                }
                if let Some(e) = &a.is {
                    self.expr(cx, e);
                }
                self.owner = a.name.name.clone();
                for m in &a.modifiers {
                    if let Some(i) = m.words.iter().position(|w| w.name == "resetting") {
                        for n in &m.words[i + 1..] {
                            self.name(cx, n);
                        }
                    }
                }
                for member in &a.items {
                    cx.push();
                    match member {
                        ActorItem::Var(v) => self.var(cx, v),
                        ActorItem::Def(d) => self.def(cx, d),
                        ActorItem::Action(a) => self.action(cx, a),
                        ActorItem::Process { body, .. } => self.block(cx, body),
                        ActorItem::Handler(h) => self.handler(cx, h),
                        ActorItem::Timer { ty, .. } => self.ty(cx, ty),
                        ActorItem::Ignore { messages, .. } | ActorItem::Defer { messages, .. } => {
                            for e in messages {
                                self.expr(cx, e);
                            }
                        }
                    }
                    cx.pop();
                }
                self.owner.clear();
            }
            I::Monitor(m) => {
                self.owner = format!("#{}", m.name.span.start);
                for member in &m.items {
                    cx.push();
                    match member {
                        MonitorItem::Var(v) => self.var(cx, v),
                        MonitorItem::Handler(h) => self.handler(cx, h),
                        MonitorItem::Pending(e) | MonitorItem::Assert { cond: e, .. } => {
                            self.expr(cx, e);
                        }
                    }
                    cx.pop();
                }
                self.owner.clear();
            }
            I::View(items) => {
                for v in items {
                    match v {
                        ViewItem::Group { levels, .. } => {
                            for e in levels {
                                self.expr(cx, e);
                            }
                        }
                        ViewItem::StateColour { condition: e, .. }
                        | ViewItem::Show { value: e, .. } => {
                            self.expr(cx, e);
                        }
                        ViewItem::Layout {
                            targets,
                            widget,
                            options,
                            ..
                        } => {
                            for e in targets {
                                self.expr(cx, e);
                            }
                            if let Some(e) = options {
                                if widget.iter().any(|w| w.name == "colours") {
                                    self.expr(cx, e);
                                }
                            }
                        }
                    }
                }
            }
            I::Check(items) => {
                for c in items {
                    match c {
                        CheckItem::Sweep { name, domain, .. } => {
                            self.global(name);
                            self.expr(cx, domain);
                        }
                        CheckItem::Setting { value, .. } => {
                            if let Some(e) = value {
                                self.expr(cx, e);
                            }
                        }
                    }
                }
            }
            I::Use { with, .. } => {
                for (_, v) in with {
                    self.expr(cx, v);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn groups(src: &str, name: &str) -> Vec<Vec<u32>> {
        let mut result = resolve(src)
            .expect("valid source")
            .into_iter()
            .filter(|s| &src[s.declaration.start as usize..s.declaration.end as usize] == name)
            .map(|s| {
                assert!(!s.ambiguous);
                let mut lines = std::iter::once(s.declaration)
                    .chain(s.uses)
                    .map(|p| {
                        assert_eq!(&src[p.start as usize..p.end as usize], name);
                        src[..p.start as usize].lines().count() as u32
                    })
                    .collect::<Vec<_>>();
                lines.sort();
                lines
            })
            .collect::<Vec<_>>();
        result.sort();
        result
    }
    /// `v` in the weights is another name than the one that `pick` gives.
    #[test]
    fn weights_do_not_know_the_name_of_the_choice() {
        let src = "const v = 2\nvar x: 0..3 = 0\naction Step:\n    pick v from 1..3 weighted {v: 9}\n    x = v\n";
        assert_eq!(groups(src, "v"), vec![vec![1, 4], vec![4, 5]]);
    }
    #[test]
    fn nested_bindings_do_not_leak() {
        let src="var x: 0..3 = 0\ndef f(x: 0..3) = (all x in 1..2: x > 0) and x > 0\naction Step:\n    let x = x + 1\n    if true:\n        let x = x + 1\n        assert x > 0\n    assert x > 0\n";
        assert_eq!(
            groups(src, "x"),
            vec![
                vec![1, 4],
                vec![2, 2],
                vec![2, 2],
                vec![4, 6, 8],
                vec![6, 7]
            ]
        );
    }
    #[test]
    fn process_scopes_and_labels() {
        let src="actor Worker:\n    process:\n        for i in 1..2:\n            let n = i\n            then finish\n            assert i > 0\n            assert n > 0\nexpect \"done\": possible Worker is at finish";
        assert_eq!(groups(src, "i"), vec![vec![3, 4, 6]]);
        assert_eq!(groups(src, "n"), vec![vec![4]]);
        assert_eq!(groups(src, "finish"), vec![vec![5, 8]]);
    }
    #[test]
    fn typed_receivers_and_pattern_fields() {
        let src="type Msg = Ping(peer: Client)\nchannel net: Msg max 1\nactor Client:\n    var open: bool = true\nactor Server:\n    var open: bool = false\n    on Ping(peer: c) from net:\n        open = c.open\ndef inspect(c: Client) = c.open\nexpect \"open\": always (all c in Client: c.open)\nview:\n    show state = Server.open";
        assert_eq!(groups(src, "open"), vec![vec![4, 8, 9, 10], vec![6, 8, 12]]);
        assert_eq!(groups(src, "c"), vec![vec![7, 8], vec![9, 9], vec![10, 10]]);
        assert!(groups(src, "peer").is_empty());
    }
    #[test]
    fn modules() {
        let src = "use \"lock.qed\" as Lock with N = 2\nvar x: Lock.Phase = Lock.idle\nactor A is Lock.User:\n    var held: bool = true\nexpect \"x\": always Lock.held == A";
        assert_eq!(groups(src, "Lock"), vec![vec![1, 2, 2, 3, 5]]);
        // The `held` of the module is another one.
        assert_eq!(groups(src, "held"), vec![vec![4]]);
    }
    #[test]
    fn folds_and_choices() {
        let src = "var t: 0..9 = 0\ntype P = { at: 0..9 }\nvar ps: set of P = {}\nactor A:\n    action G:\n        t = 1\ndef a = fold t from t for x in ps where x.at > t: t + x.at\ndef b = (choose x in ps: x.at > t).at\ndef c = enabled (A sends t) and t == 1";
        // The variable and the result of the fold.
        assert_eq!(
            groups(src, "t").iter().map(Vec::len).collect::<Vec<_>>(),
            [6, 3]
        );
        assert_eq!(
            groups(src, "x").iter().map(Vec::len).collect::<Vec<_>>(),
            [3, 2]
        );
    }
    #[test]
    fn unstable_receiver_and_invalid_syntax() {
        assert!(resolve("var : bool").is_none());
        let src = "actor A:\n    var flag: bool = true\nexpect \"flag\": always unknown.flag";
        assert!(resolve(src)
            .unwrap()
            .iter()
            .any(|s| s.kind == "var" && s.ambiguous));
    }
}
