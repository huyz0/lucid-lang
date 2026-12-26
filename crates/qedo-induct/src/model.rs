//! The declarations of a model, with names resolved.

use crate::value::Ty;
use qedo_core::ast::{
    self, ActionDecl, ActorItem, CheckItem, DefDecl, Expr, ExprKind, Handler, Init, ItemKind,
    Multiplicity, Stmt, TypeDef, TypeExpr, TypeKind, VarDecl,
};
use qedo_core::modules::can_list;
use qedo_core::{LineIndex, Span};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Why a model, or one of its rules, is out of reach.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub why: String,
    pub line: usize,
}

pub struct Actor<'a> {
    pub name: &'a str,
    pub copies: &'a Multiplicity,
    /// With the timers, which are `none` or the time that is left.
    pub vars: Vec<Cow<'a, VarDecl>>,
    pub timers: Vec<&'a str>,
    pub defs: BTreeMap<&'a str, &'a DefDecl>,
    pub actions: Vec<&'a ActionDecl>,
    pub process: Option<&'a [Stmt]>,
    pub crash: bool,
    /// The variables a restart gives their initial value.
    pub restart: Option<Vec<&'a str>>,
    pub handlers: Vec<&'a Handler>,
    /// The messages that the actor drops from the channels its handlers read.
    pub ignored: Vec<&'a Expr>,
}

pub struct Channel<'a> {
    pub name: &'a str,
    /// The actor that has a queue for each copy.
    pub per: Option<usize>,
    pub message: &'a TypeExpr,
    pub capacity: &'a Expr,
    pub reorder: bool,
    pub lossy: bool,
    pub duplicate: bool,
    pub drop_when_full: bool,
}

pub enum Name<'a> {
    Const(&'a Expr),
    /// A swept constant, which stands for any whole number.
    Any,
    Type(&'a TypeDef, usize),
    /// A name of an enumeration, as its number.
    Sym(i64),
    /// A variant of the union with this position.
    Variant(usize, usize),
    Var(&'a VarDecl),
    Def(&'a DefDecl),
    Actor(usize),
    Channel(usize),
}

pub struct Model<'a> {
    ast: &'a ast::Model,
    src: &'a str,
    lines: LineIndex,
    pub names: BTreeMap<&'a str, Name<'a>>,
    /// The name of each number that stands for one.
    pub syms: Vec<&'a str>,
    pub types: Vec<(&'a str, &'a TypeDef)>,
    pub vars: Vec<&'a VarDecl>,
    pub actors: Vec<Actor<'a>>,
    pub channels: Vec<Channel<'a>>,
    pub actions: Vec<&'a ActionDecl>,
    pub assumes: Vec<&'a Expr>,
    pub done: Vec<&'a Expr>,
    pub rules: Vec<(&'a str, &'a Expr)>,
    /// Where each `refines` is. Its rules look at the kinds of values that they
    /// compare in expressions at an empty place there.
    pub refined: Vec<Span>,
    /// The empty places after the names in these, where a rule says that a
    /// variable has a value.
    pub settled: Vec<Span>,
    pub monitors: Vec<&'a str>,
    /// Swept constants, in the order of the declarations.
    pub swept: Vec<&'a str>,
    pub deadlock: bool,
    /// The condition of `explore only where`: no steps from other states.
    pub within: Option<&'a Expr>,
}

impl<'a> Model<'a> {
    pub fn new(src: &'a str, ast: &'a ast::Model) -> Result<Self, Stop> {
        let mut m = Model {
            ast,
            src,
            lines: LineIndex::new(src),
            names: BTreeMap::new(),
            syms: vec![],
            types: vec![],
            vars: vec![],
            actors: vec![],
            channels: vec![],
            actions: vec![],
            assumes: vec![],
            done: vec![],
            rules: vec![],
            refined: vec![],
            settled: vec![],
            monitors: vec![],
            swept: vec![],
            deadlock: true,
            within: None,
        };
        let mut swept = vec![];
        for item in &ast.items {
            if let ItemKind::Check(items) = &item.kind {
                for item in items {
                    match item {
                        // `int in a..b` bounds the checker, not the model.
                        CheckItem::Sweep { name, .. } if name.name != "int" => {
                            swept.push(name.name.as_str())
                        }
                        CheckItem::Sweep { .. } => {}
                        CheckItem::Setting { words, value, .. } => {
                            let off = matches!(value.as_ref().map(|v| &v.kind),
                                Some(ExprKind::Name(n)) if n.name == "off");
                            if words[0].name == "deadlock" {
                                m.deadlock = !off;
                            }
                            if words
                                .iter()
                                .map(|w| &w.name)
                                .eq(["explore", "only", "where"])
                            {
                                m.within = value.as_ref();
                            }
                        }
                    }
                }
            }
        }
        for item in &ast.items {
            let stop = |why: &str| Err(m.stop(item.span, why));
            match &item.kind {
                ItemKind::Const { name, value } => {
                    m.names.insert(&name.name, Name::Const(value));
                }
                ItemKind::Type { name, def } => {
                    let at = m.types.len();
                    m.types.push((&name.name, def));
                    m.names.insert(&name.name, Name::Type(def, at));
                    if let TypeDef::Union(variants) = def {
                        let plain = variants.iter().all(|v| v.fields.is_empty());
                        for (i, v) in variants.iter().enumerate() {
                            let new = if plain {
                                m.sym(&v.name.name)
                            } else {
                                Name::Variant(at, i)
                            };
                            m.names.insert(&v.name.name, new);
                        }
                    }
                }
                ItemKind::Var(v) => {
                    m.vars.push(v);
                    m.names.insert(&v.name.name, Name::Var(v));
                }
                ItemKind::Def(d) => {
                    m.names.insert(&d.name.name, Name::Def(d));
                }
                ItemKind::Action(a) => m.actions.push(a),
                ItemKind::Actor(a) => {
                    m.names.insert(&a.name.name, Name::Actor(m.actors.len()));
                    let actor = m.actor(a)?;
                    m.actors.push(actor);
                }
                ItemKind::Channel(c) => {
                    m.names
                        .insert(&c.name.name, Name::Channel(m.channels.len()));
                    let channel = m.channel(c)?;
                    m.channels.push(channel);
                }
                ItemKind::Use { .. } => return stop("`use` without its file"),
                ItemKind::Refines { .. } => return stop("`refines` without its file"),
                ItemKind::Assume(e) => m.assumes.push(e),
                ItemKind::DoneWhen(e) => m.done.push(e),
                ItemKind::Expect { name, formula } => {
                    m.rules.push((&name.value, formula));
                    if qedo_core::refine::made(name.span, formula.span) {
                        m.refined.push(Span::at(name.span.start as usize));
                        m.settled.push(Span::at(name.span.end as usize));
                    }
                }
                ItemKind::Monitor(monitor) => m.monitors.push(&monitor.name.value),
                ItemKind::Model(_)
                | ItemKind::Scenario { .. }
                | ItemKind::Fair { .. }
                | ItemKind::View(_)
                | ItemKind::Check(_) => {}
            }
        }
        // The actor of a channel can come after it.
        let decls = ast.items.iter().filter_map(|i| match &i.kind {
            ItemKind::Channel(c) => Some(c),
            _ => None,
        });
        for (at, decl) in decls.enumerate() {
            m.channels[at].per = match &decl.per {
                None => None,
                Some(n) => match m.names.get(n.name.as_str()) {
                    Some(Name::Actor(a)) => Some(*a),
                    _ => return Err(m.stop(n.span, "a channel per something else than an actor")),
                },
            };
        }
        // `const Names = {ana, ben}` declares the names it lists.
        for item in &ast.items {
            let ItemKind::Const { name, value } = &item.kind else {
                continue;
            };
            let ExprKind::Set(items) = &value.kind else {
                continue;
            };
            let new: Vec<&str> = items
                .iter()
                .filter_map(|e| match &e.kind {
                    ExprKind::Name(n)
                        if can_list(&name.name, &n.name)
                            && !m.names.contains_key(n.name.as_str()) =>
                    {
                        Some(n.name.as_str())
                    }
                    _ => None,
                })
                .collect();
            if new.len() == items.len() {
                for name in new {
                    let sym = m.sym(name);
                    m.names.insert(name, sym);
                }
            }
        }
        for name in swept {
            if let Some(Name::Const(value)) = m.names.get(name) {
                if matches!(value.kind, ExprKind::Int(_)) {
                    m.swept.push(name);
                    m.names.insert(name, Name::Any);
                } else {
                    return Err(m.stop(value.span, "a constant with other values than numbers"));
                }
            }
        }
        Ok(m)
    }

    fn sym(&mut self, name: &'a str) -> Name<'a> {
        self.syms.push(name);
        Name::Sym(self.syms.len() as i64 - 1)
    }

    /// The line of the model's own file, also for a part of a module.
    pub fn line(&self, span: Span) -> usize {
        let (span, _) = self.ast.locate(span);
        self.lines.line_col(self.src, span.start).0
    }

    /// `line 3`, or `line 3 of lock.qed` in a module.
    pub fn place(&self, span: Span) -> String {
        match self.ast.locate(span).1 {
            Some((path, line)) => format!("line {line} of {path}"),
            None => format!("line {}", self.line(span)),
        }
    }

    pub fn stop(&self, span: Span, what: &str) -> Stop {
        let place = match self.ast.locate(span).1 {
            Some((path, line)) => format!(" ({path}, line {line})"),
            None => String::new(),
        };
        Stop {
            why: format!("induction does not support {what} yet{place}"),
            line: self.line(span),
        }
    }

    fn channel(&self, c: &'a ast::ChannelDecl) -> Result<Channel<'a>, Stop> {
        let mut channel = Channel {
            name: &c.name.name,
            per: None,
            message: &c.message,
            capacity: &c.capacity,
            reorder: false,
            lossy: false,
            duplicate: false,
            drop_when_full: false,
        };
        for m in &c.modifiers {
            match m.text().as_str() {
                "reorder" => channel.reorder = true,
                "fifo" => channel.reorder = false,
                "lossy" | "unfair loss" => channel.lossy = true,
                "duplicate" => channel.duplicate = true,
                "drop when full" => channel.drop_when_full = true,
                other => return Err(self.stop(m.span, &format!("`{other}` channels"))),
            }
        }
        Ok(channel)
    }

    fn actor(&self, a: &'a ast::ActorDecl) -> Result<Actor<'a>, Stop> {
        if let Multiplicity::Pool(e) = &a.multiplicity {
            return Err(self.stop(e.span, "pools"));
        }
        let mut actor = Actor {
            name: &a.name.name,
            copies: &a.multiplicity,
            vars: vec![],
            timers: vec![],
            defs: BTreeMap::new(),
            actions: vec![],
            process: None,
            crash: false,
            restart: None,
            handlers: vec![],
            ignored: vec![],
        };
        for m in &a.modifiers {
            let words: Vec<&str> = m.words.iter().map(|w| w.name.as_str()).collect();
            match words.as_slice() {
                ["may", "crash"] => actor.crash = true,
                ["restart", "resetting", names @ ..] => {
                    actor.restart.get_or_insert_default().extend(names)
                }
                _ => {}
            }
        }
        for item in &a.items {
            match item {
                ActorItem::Var(v) => actor.vars.push(Cow::Borrowed(v)),
                ActorItem::Def(d) => {
                    actor.defs.insert(&d.name.name, d);
                }
                ActorItem::Action(a) => actor.actions.push(a),
                ActorItem::Process { body, .. } => actor.process = Some(body),
                ActorItem::Timer { name, ty, span } => {
                    actor.timers.push(&name.name);
                    let none = Expr {
                        kind: ExprKind::None,
                        span: *span,
                    };
                    actor.vars.push(Cow::Owned(VarDecl {
                        name: name.clone(),
                        ty: TypeExpr {
                            kind: TypeKind::Optional(Box::new(ty.clone())),
                            span: *span,
                        },
                        init: Some(Init::Value(none)),
                        span: *span,
                    }));
                }
                ActorItem::Handler(h) => actor.handlers.push(h),
                ActorItem::Ignore { messages, .. } => actor.ignored.extend(messages),
                ActorItem::Defer { span, .. } => return Err(self.stop(*span, "`defer`")),
            }
        }
        Ok(actor)
    }

    /// The fields of a record, or of a variant of a union.
    pub fn fields(&self, at: usize, variant: usize) -> &'a [ast::Field] {
        match self.types[at].1 {
            TypeDef::Record(fields) => fields,
            TypeDef::Union(variants) => &variants[variant].fields,
            TypeDef::Alias(_) => &[],
        }
    }

    pub fn show_sym(&self, term: &str) -> String {
        let sym = crate::smt::number(term).and_then(|n| self.syms.get(n as usize));
        sym.map_or_else(|| term.into(), |s| (*s).into())
    }

    /// Whether numbers of this type stand for names.
    pub fn is_name(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::OneOf { names: true, .. })
    }
}
