//! Symmetry reduction: copies of an actor that nothing in the model tells
//! apart are interchangeable, so states that differ only in which copy is
//! which behave the same. Each state is replaced by one representative of its
//! class (its canonical form), which can cut the number of states by up to
//! N! for N copies.
//!
//! The analysis is conservative. A group of copies is used only when:
//!
//! - the actor has two or more copies, written `A[i]` (not `actor A in S`,
//!   not a pool, not a single actor);
//! - nothing names one copy (`A[1]`, a literal copy, `for each p in A` in a
//!   property), reads a copy's `id`, or binds one in an event pattern;
//! - nothing depends on the order of copies: comparisons (`<`), `min`,
//!   `max`, `first`, `last`, `values`, list comprehensions and `for` loops
//!   are fine only where the values involved cannot hold copies;
//! - every copy has the same steps, and the initial states are closed under
//!   swapping copies;
//! - the model has no properties about runs (liveness or event patterns),
//!   whose fairness and event bindings are tied to particular copies.
//!
//! Safety results (invariants, `possible`, `always possible`, `conserved`,
//! deadlock, runtime errors) are the same with and without reduction, since
//! they hold of a state exactly when they hold of every state in its class.
//! Traces are turned back into real runs by replaying them (see
//! [`real_run`]).

use crate::exec::{successors, Outcome};
use crate::explore::{self, Hit, Trace, TraceStep};
use crate::infer;
use crate::ir::*;
use crate::ty::Ty;
use crate::value::Value;
use qedo_core::ast::{BinaryOp, QuantKind};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The most permutations tried when looking for the smallest form of a
/// state; beyond this the copies are only sorted, which still reduces (each
/// state stays in its class) but may keep more than one form of a class.
const MAX_CANDIDATES: usize = 720;

/// One set of interchangeable copies.
#[derive(Clone, Debug)]
pub struct Group {
    pub actor: u32,
    pub copies: u32,
    /// Runs of slots owned by each copy: copy `c` owns
    /// `base + c * stride .. base + c * stride + len`.
    segs: Vec<(u32, u32, u32)>,
    /// Units that are the same step of different copies.
    orbits: Vec<Vec<u32>>,
    /// Other slots that may name copies (e.g. a global `holder: A`).
    refs: Vec<u32>,
}

/// The symmetry used to reduce a model.
#[derive(Clone, Debug)]
pub struct Symmetry {
    pub groups: Vec<Group>,
    /// Slots that hold lists kept sorted (channels that reorder).
    sorted: Vec<bool>,
    /// Slots that are not part of a state's identity (`ignore x`).
    ignored: Vec<bool>,
}

/// What the analysis found: the symmetry to use, and what to tell the user.
pub struct Found {
    pub symmetry: Option<Symmetry>,
    pub note: Option<String>,
}

/// Finds the copies of actors that are interchangeable in `m`, given its
/// initial states.
pub fn detect(m: &Model, init: &[Vec<Value>]) -> Found {
    let mut cands: Vec<u32> = (0..m.actors.len() as u32)
        .filter(|&a| {
            let x = &m.actors[a as usize];
            x.copies >= 2 && x.keys.is_none() && !x.single && !x.pool
        })
        .collect();
    if cands.is_empty() {
        return Found {
            symmetry: None,
            note: None,
        };
    }
    let mut broken: HashSet<u32> = HashSet::new();
    let mut scan = Scan {
        m,
        broken: &mut broken,
        all: false,
        types: HashMap::new(),
    };
    scan.model();
    let all = scan.all;
    cands.retain(|a| !all && !broken.contains(a));
    let groups: Vec<Group> = cands.into_iter().map(|a| group(m, a)).collect();
    let sorted = (0..m.slots.len())
        .map(|s| {
            m.channels.iter().any(|ch| {
                ch.delivery == Delivery::Reorder
                    && (ch.base as usize..(ch.base + ch.instances) as usize).contains(&s)
            })
        })
        .collect();
    let ignored = m.settings.ignored();
    let ignored = (0..m.slots.len() as Slot).map(|s| ignored.contains(&s));
    let mut sym = Symmetry {
        groups,
        sorted,
        ignored: ignored.collect(),
    };
    // The initial states must be closed under swapping copies.
    let set: HashSet<&[Value]> = init.iter().map(|s| s.as_slice()).collect();
    let mut gi = 0;
    while gi < sym.groups.len() {
        let n = sym.groups[gi].copies;
        let swap: Vec<u32> = (0..n)
            .map(|c| [1, 0].get(c as usize).copied().unwrap_or(c))
            .collect();
        let rot: Vec<u32> = (0..n).map(|c| (c + 1) % n).collect();
        let closed = init.iter().all(|s| {
            [&swap, &rot]
                .iter()
                .all(|p| set.contains(sym.permute(gi, s, p).as_slice()))
        });
        if closed {
            gi += 1;
        } else {
            sym.groups.remove(gi);
        }
    }
    if sym.groups.is_empty() {
        return Found {
            symmetry: None,
            note: None,
        };
    }
    let names: Vec<String> = sym
        .groups
        .iter()
        .map(|g| format!("`{}`", m.actors[g.actor as usize].name))
        .collect();
    let names = names.join(", ");
    let about_runs = m.properties.iter().any(|p| {
        p.instances
            .iter()
            .any(|i| matches!(i.check, Check::Ltl(_) | Check::Never(_) | Check::Witness(_)))
    });
    if about_runs {
        return Found {
            symmetry: None,
            note: Some(format!(
                "symmetry: the copies of {names} are interchangeable, but symmetry reduction was not used because the model has properties about runs (liveness or event patterns). `symmetry off` checks the same and drops this note."
            )),
        };
    }
    Found {
        note: Some(format!(
            "symmetry: the copies of {names} are interchangeable, so states that differ only in which copy is which were checked once (`symmetry off` checks every one)."
        )),
        symmetry: Some(sym),
    }
}

/// The slots and steps of each copy of actor `a`.
fn group(m: &Model, a: u32) -> Group {
    let x = &m.actors[a as usize];
    let mut segs = vec![(x.base, x.stride, x.stride)];
    if let Some((base, n)) = x.frame {
        segs.push((base, n, n));
    }
    for ch in &m.channels {
        if ch.per == Some(a) {
            segs.push((ch.base, 1, 1));
        }
    }
    let per_copy: Vec<Vec<u32>> = (0..x.copies)
        .map(|c| {
            (0..m.units.len() as u32)
                .filter(|&u| m.units[u as usize].owner == Some((a, c)))
                .collect()
        })
        .collect();
    // Copies of one actor are compiled from the same declaration, so they
    // have the same steps in the same order.
    let k = per_copy[0].len();
    debug_assert!(per_copy.iter().all(|us| us.len() == k));
    let orbits = (0..k)
        .map(|i| per_copy.iter().map(|us| us[i]).collect())
        .collect();
    let owned: HashSet<u32> = (0..x.copies).flat_map(|c| copy_slots(&segs, c)).collect();
    let refs = (0..m.slots.len() as u32)
        .filter(|s| !owned.contains(s))
        .filter(|&s| {
            let mut out = HashSet::new();
            actors_of(&m.slots[s as usize].ty, &mut out);
            out.contains(&a)
        })
        .collect();
    Group {
        actor: a,
        copies: x.copies,
        segs,
        orbits,
        refs,
    }
}

/// The slots copy `c` owns, segment by segment, in the same order for
/// every copy.
fn copy_slots(segs: &[(u32, u32, u32)], c: u32) -> impl Iterator<Item = u32> + '_ {
    segs.iter()
        .flat_map(move |&(base, stride, len)| (0..len).map(move |k| base + c * stride + k))
}

/// Walks the model, marking actors whose copies it tells apart.
struct Scan<'a, 'b> {
    m: &'a Model,
    broken: &'b mut HashSet<u32>,
    /// Something tells copies of every actor apart (e.g. `.id`).
    all: bool,
    /// The types of locals, where they are plain to see.
    types: HashMap<Local, Ty>,
}

impl<'a> Scan<'a, '_> {
    fn model(&mut self) {
        let m = self.m;
        // Swapping the copies would need to swap those that they are keys of.
        for key in m.actors.iter().flat_map(|a| &a.keys).flatten() {
            actors_in(key, self.broken);
        }
        for p in &m.programs {
            self.types.clear();
            for ins in &p.code {
                match &ins.i {
                    I::ForInit(_, dom) => self.order(dom),
                    I::Send { chan, .. } | I::Receive { chan, .. } => {
                        self.queue(chan.chan, chan.index.as_ref())
                    }
                    _ => {}
                }
                self.binds(&ins.i);
                crate::visit::instruction(&ins.i, &mut |e, _| self.expr(e));
            }
        }
        for d in &m.defs {
            self.types.clear();
            self.expr(&d.body);
        }
        // Each expression from here on counts its locals from 0.
        self.types.clear();
        for slot in &m.slots {
            self.ty(&slot.ty);
            if let SlotInit::Var(Init::Value(e) | Init::AnyOf(e), _) = &slot.init {
                self.expr(e);
            }
        }
        for ch in &m.channels {
            self.ty(&ch.msg_ty);
        }
        for e in m
            .assumes
            .iter()
            .chain(&m.done_when)
            .chain(&m.settings.constraint)
        {
            self.expr(e);
        }
        for mon in &m.monitors {
            for h in &mon.handlers {
                self.event(&h.event);
            }
        }
        for p in &m.properties {
            for inst in &p.instances {
                crate::visit::check(&inst.check, &mut |e| self.expr(e));
                // Swapping copies keeps every condition true or false, but it
                // changes a value that names a copy.
                if let Check::Conserved(e) = &inst.check {
                    self.order(self.unfold(e));
                }
                if let Check::Never(p) | Check::Witness(p) = &inst.check {
                    for ev in &p.events {
                        self.event(ev);
                    }
                }
            }
        }
    }

    fn event(&mut self, p: &EventPat) {
        if let EventPat::Step { who, .. }
        | EventPat::Send { who, .. }
        | EventPat::Receive { who, .. } = p
        {
            if let Who::Bind(a, _) = who {
                self.broken.insert(*a);
            }
        }
        crate::visit::event_pat(p, &mut |e| self.expr(e));
    }

    /// Types that single out some copies (`one of {A[1], A[2]}`).
    fn ty(&mut self, t: &Ty) {
        match t {
            Ty::OneOf(s) => self.lit(&Value::Set(Arc::new(s.as_ref().clone()))),
            Ty::Union(vs) => vs
                .iter()
                .for_each(|(_, fs)| fs.iter().for_each(|(_, t)| self.ty(t))),
            Ty::Record(fs) => fs.iter().for_each(|(_, t)| self.ty(t)),
            Ty::Tuple(ts) => ts.iter().for_each(|t| self.ty(t)),
            Ty::Set(t) | Ty::List(t, _) | Ty::Optional(t) => self.ty(t),
            Ty::Map(k, v) => {
                self.ty(k);
                self.ty(v);
            }
            Ty::Bool | Ty::Int | Ty::Range(..) | Ty::Actor { .. } => {}
        }
    }

    /// A constant that names some copies but not all breaks their group.
    fn lit(&mut self, v: &Value) {
        let mut actors = HashSet::new();
        actors_in(v, &mut actors);
        for a in actors {
            let n = self.m.actors[a as usize].copies;
            if n < 2 {
                continue;
            }
            let swap: Vec<u32> = (0..n)
                .map(|c| [1, 0].get(c as usize).copied().unwrap_or(c))
                .collect();
            let rot: Vec<u32> = (0..n).map(|c| (c + 1) % n).collect();
            let same = |p: &[u32]| rename(v, a, p, false).is_none_or(|w| w == *v);
            if !(same(&swap) && same(&rot)) {
                self.broken.insert(a);
            }
        }
    }

    /// Something whose result depends on the order of the values of `e`.
    fn order(&mut self, e: &E) {
        if let Some(actors) = self.may_hold(e) {
            self.broken.extend(actors);
        }
    }

    /// The body behind a definition. Its parameters have no plain type there.
    fn unfold(&self, mut e: &'a E) -> &'a E {
        // No deeper than there are definitions: one may call itself.
        for _ in &self.m.defs {
            let K::Call(id, _) = &e.k else { break };
            e = &self.m.defs[*id as usize].body;
        }
        e
    }

    /// The actors whose copies the value of `e` may hold (`None`: none).
    fn may_hold(&self, e: &E) -> Option<Vec<u32>> {
        let mut out = HashSet::new();
        match &e.k {
            K::Lit(v) => actors_in(v, &mut out),
            _ => match self.ty_of(e) {
                Some(t) => actors_of(&t, &mut out),
                None => return Some((0..self.m.actors.len() as u32).collect()),
            },
        }
        (!out.is_empty()).then(|| out.into_iter().collect())
    }

    /// The type of `e`, where it is plain to see.
    fn ty_of(&self, e: &E) -> Option<Ty> {
        infer::wide_ty_of(self.m, e, &|l| self.types.get(&l).cloned())
    }

    /// Notes the types of the locals that an instruction binds. Each local
    /// has one place that binds it. A `for` over copies already tells them
    /// apart, by its order.
    fn binds(&mut self, i: &I) {
        let (local, ty) = match i {
            I::Let(l, e) => (*l, self.ty_of(e)),
            I::Pick(l, e) => (*l, self.ty_of(e).and_then(infer::element_ty)),
            I::LetTuple(vars, e) => {
                let parts = self.ty_of(e).and_then(infer::part_types);
                return self
                    .types
                    .extend(vars.iter().copied().zip(parts.unwrap_or_default()));
            }
            I::Receive { chan, pat } => {
                let message = self.m.channels[chan.chan as usize].msg_ty.clone();
                return self.pattern(pat, message);
            }
            I::Match { value, pat, .. } => {
                if let Some(t) = self.ty_of(value) {
                    self.pattern(pat, t);
                }
                return;
            }
            _ => return,
        };
        self.types.extend(ty.map(|t| (local, t)));
    }

    fn pattern(&mut self, p: &Pat, t: Ty) {
        match (p, t) {
            (Pat::Bind(l), t) => {
                self.types.insert(*l, t);
            }
            (Pat::Variant(..), Ty::Optional(t)) => self.pattern(p, *t),
            (Pat::Variant(name, parts), Ty::Union(variants)) => {
                let Some((_, fields)) = variants.iter().find(|(v, _)| v == name) else {
                    return;
                };
                for (i, p) in parts {
                    if let Some((_, t)) = fields.get(*i) {
                        self.pattern(p, t.clone());
                    }
                }
            }
            _ => {}
        }
    }

    /// A number for a copy (`inbox[1]`) means another copy after a swap.
    fn queue(&mut self, channel: u32, copy: Option<&E>) {
        let (Some(e), Some(a)) = (copy, self.m.channels[channel as usize].per) else {
            return;
        };
        let mut ty = self.ty_of(e);
        if let Some(Ty::Optional(t)) = ty {
            ty = Some(*t);
        }
        let is_copy = match ty {
            Some(Ty::Actor { .. }) => true,
            Some(Ty::OneOf(all)) => all.iter().all(|v| matches!(v, Value::Actor(..))),
            _ => matches!(self.unfold(e).k, K::Me),
        };
        if !is_copy {
            self.broken.insert(a);
        }
    }

    /// Notes the types of the names of a quantifier or comprehension; returns
    /// what was known of them before, to go back to when leaving their scope.
    fn go_through(&mut self, binds: &[Local], domain: &E) -> Vec<(Local, Option<Ty>)> {
        let numbers = self.may_hold(domain).is_none().then_some(Ty::Int);
        let ty = self.ty_of(domain).and_then(infer::element_ty).or(numbers);
        binds
            .iter()
            .map(|l| (*l, self.know(*l, ty.clone())))
            .collect()
    }

    /// Sets what is known of a local, and returns what was known before.
    fn know(&mut self, l: Local, ty: Option<Ty>) -> Option<Ty> {
        match ty {
            Some(ty) => self.types.insert(l, ty),
            None => self.types.remove(&l),
        }
    }

    fn expr(&mut self, e: &E) {
        match &e.k {
            K::Lit(v) => self.lit(v),
            K::ActorIndex(a, _) => {
                self.broken.insert(*a);
            }
            K::Field(_, f) if self.m.syms.name(*f) == "id" => self.all = true,
            K::Binary(BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge, a, b) => {
                // A copy compared with a number compares by kind of value,
                // the same for every copy.
                if self.may_hold(a).is_some() && self.may_hold(b).is_some() {
                    self.order(a);
                    self.order(b);
                }
            }
            K::Builtin(Builtin::Min | Builtin::Max, args) if args.len() == 2 => {
                if self.may_hold(&args[0]).is_some() && self.may_hold(&args[1]).is_some() {
                    self.order(&args[0]);
                    self.order(&args[1]);
                }
            }
            K::Builtin(
                Builtin::Min | Builtin::Max | Builtin::First | Builtin::Last | Builtin::Values,
                args,
            ) => {
                if let Some(x) = args.first() {
                    let listy = matches!(self.ty_of(x), Some(Ty::List(..)))
                        && matches!(e.k, K::Builtin(Builtin::First | Builtin::Last, _));
                    if !listy {
                        self.order(x);
                    }
                }
            }
            K::Comprehension {
                kind: Comp::List,
                domain,
                ..
            } => self.order(domain),
            // The last of several values for a key counts.
            K::Comprehension {
                kind: Comp::Map,
                element,
                binds,
                domain,
                ..
            } if !matches!((&element.k, &binds[..]), (K::Local(key), [l]) if key == l) => {
                self.order(domain)
            }
            K::Queue(c, copy) => self.queue(*c, copy.as_deref()),
            // The order of the copies decides the result.
            K::Quant {
                kind: QuantKind::Choose,
                domain,
                ..
            }
            | K::Fold { domain, .. } => self.order(domain),
            K::LastStep(p) | K::Enabled(p) => self.event(p),
            _ => {}
        }
        let scoped = match &e.k {
            K::Quant { binds, domain, .. }
            | K::Comprehension { binds, domain, .. }
            | K::Fold { binds, domain, .. } => self.go_through(binds, domain),
            _ => vec![],
        };
        // Subexpressions, without `visit::walk` so binders are seen first.
        let mut subs: Vec<&E> = Vec::new();
        match &e.k {
            K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me => {}
            K::LastStep(_) | K::Enabled(_) => {}
            K::Field(a, _)
            | K::Neg(a)
            | K::Not(a)
            | K::IsAt(a, _)
            | K::IsDone(a)
            | K::Expired(a)
            | K::Was(a)
            | K::ActorIndex(_, a) => subs.push(a),
            K::Index(a, b) | K::Binary(_, a, b) => subs.extend([&**a, &**b]),
            K::Queue(_, copy) => subs.extend(copy.as_deref()),
            K::Cond(a, b, c) => subs.extend([&**a, &**b, &**c]),
            K::Call(_, xs) | K::Builtin(_, xs) | K::Tuple(xs) | K::List(xs) | K::Set(xs) => {
                subs.extend(xs.iter())
            }
            K::Variant(_, xs) => {
                for (x, t) in xs {
                    subs.push(x);
                    self.ty(t);
                }
            }
            K::Record(xs) => {
                for (_, x, t) in xs {
                    subs.push(x);
                    self.ty(t);
                }
            }
            K::MapLit(kvs) => kvs.iter().for_each(|(k, v)| subs.extend([k, v])),
            K::Comprehension {
                element,
                value,
                domain,
                filter,
                ..
            } => {
                subs.extend([&**element, &**domain]);
                subs.extend(value.as_deref());
                subs.extend(filter.as_deref());
            }
            K::Quant {
                domain,
                filter,
                body,
                ..
            } => {
                subs.extend([&**domain, &**body]);
                subs.extend(filter.as_deref());
            }
            K::Fold {
                first,
                domain,
                filter,
                body,
                ..
            } => {
                subs.extend([&**first, &**domain, &**body]);
                subs.extend(filter.as_deref());
            }
        }
        for s in subs {
            self.expr(s);
        }
        for (l, before) in scoped {
            self.know(l, before);
        }
    }
}

/// The actors some of whose copies appear in `v`.
pub(crate) fn actors_in(v: &Value, out: &mut HashSet<u32>) {
    match v {
        Value::Actor(a, _) => {
            out.insert(*a);
        }
        Value::Variant(_, xs) | Value::Tuple(xs) | Value::List(xs) => {
            xs.iter().for_each(|x| actors_in(x, out))
        }
        Value::Record(fs) => fs.iter().for_each(|(_, x)| actors_in(x, out)),
        Value::Set(s) => s.iter().for_each(|x| actors_in(x, out)),
        Value::Map(m) => m.iter().for_each(|(k, x)| {
            actors_in(k, out);
            actors_in(x, out);
        }),
        Value::Bool(_) | Value::Int(_) | Value::None | Value::Sym(_) => {}
    }
}

/// The actors whose copies a value of type `t` may hold.
fn actors_of(t: &Ty, out: &mut HashSet<u32>) {
    match t {
        Ty::Actor { actor, .. } => {
            out.insert(*actor);
        }
        Ty::OneOf(s) => s.iter().for_each(|x| actors_in(x, out)),
        Ty::Union(vs) => vs
            .iter()
            .for_each(|(_, fs)| fs.iter().for_each(|(_, t)| actors_of(t, out))),
        Ty::Record(fs) => fs.iter().for_each(|(_, t)| actors_of(t, out)),
        Ty::Tuple(ts) => ts.iter().for_each(|t| actors_of(t, out)),
        Ty::Set(t) | Ty::List(t, _) | Ty::Optional(t) => actors_of(t, out),
        Ty::Map(k, v) => {
            actors_of(k, out);
            actors_of(v, out);
        }
        Ty::Bool | Ty::Int | Ty::Range(..) => {}
    }
}

/// `v` with copy `c` of actor `a` renamed to `p[c]`; `None` when nothing
/// changes. `sort` re-sorts a list (a channel that reorders).
fn rename(v: &Value, a: u32, p: &[u32], sort: bool) -> Option<Value> {
    match v {
        Value::Actor(b, c) if *b == a => {
            let n = p[*c as usize];
            (n != *c).then_some(Value::Actor(a, n))
        }
        Value::Bool(_) | Value::Int(_) | Value::None | Value::Sym(_) | Value::Actor(..) => None,
        Value::Variant(s, xs) => rename_all(xs, a, p).map(|xs| Value::Variant(*s, Arc::new(xs))),
        Value::Tuple(xs) => rename_all(xs, a, p).map(|xs| Value::Tuple(Arc::new(xs))),
        Value::List(xs) => rename_all(xs, a, p).map(|mut xs| {
            if sort {
                xs.sort();
            }
            Value::List(Arc::new(xs))
        }),
        Value::Record(fs) => {
            let i = fs
                .iter()
                .position(|(_, x)| rename(x, a, p, false).is_some())?;
            let mut out = fs.as_ref().clone();
            for (_, x) in &mut out[i..] {
                if let Some(y) = rename(x, a, p, false) {
                    *x = y;
                }
            }
            Some(Value::Record(Arc::new(out)))
        }
        Value::Set(s) => {
            let mut changed = false;
            let out: Vec<Value> = s
                .iter()
                .map(|x| match rename(x, a, p, false) {
                    Some(y) => {
                        changed = true;
                        y
                    }
                    None => x.clone(),
                })
                .collect();
            changed.then(|| Value::set(out))
        }
        Value::Map(m) => {
            let mut changed = false;
            let mut out: Vec<(Value, Value)> = m
                .iter()
                .map(|(k, x)| {
                    let k2 = rename(k, a, p, false);
                    let x2 = rename(x, a, p, false);
                    changed |= k2.is_some() || x2.is_some();
                    (
                        k2.unwrap_or_else(|| k.clone()),
                        x2.unwrap_or_else(|| x.clone()),
                    )
                })
                .collect();
            // A signature gives several copies one name. Which of their values
            // is kept must not depend on their order.
            out.sort();
            changed.then(|| Value::map(out))
        }
    }
}

fn rename_all(xs: &[Value], a: u32, p: &[u32]) -> Option<Vec<Value>> {
    let i = xs.iter().position(|x| rename(x, a, p, false).is_some())?;
    let mut out = xs.to_vec();
    for x in &mut out[i..] {
        if let Some(y) = rename(x, a, p, false) {
            *x = y;
        }
    }
    Some(out)
}

impl Symmetry {
    /// State `s` with the copies of group `gi` renamed: copy `c` becomes
    /// copy `p[c]`, taking its slots along.
    pub fn permute(&self, gi: usize, s: &[Value], p: &[u32]) -> Vec<Value> {
        let g = &self.groups[gi];
        let mut out: Vec<Value> = Vec::with_capacity(s.len());
        for (i, v) in s.iter().enumerate() {
            out.push(rename(v, g.actor, p, self.sorted[i]).unwrap_or_else(|| v.clone()));
        }
        for c in 0..g.copies {
            let to = p[c as usize];
            if to == c {
                continue;
            }
            for (from, into) in copy_slots(&g.segs, c).zip(copy_slots(&g.segs, to)) {
                let v = &s[from as usize];
                out[into as usize] =
                    rename(v, g.actor, p, self.sorted[from as usize]).unwrap_or_else(|| v.clone());
            }
        }
        out
    }

    /// What copy `c` of group `gi` looks like in `s`, with itself renamed
    /// to copy 0 and every other copy to copy 1: the same for a copy and
    /// its image under any renaming.
    fn signature(&self, gi: usize, s: &[Value], c: u32) -> Vec<Value> {
        let g = &self.groups[gi];
        let p: Vec<u32> = (0..g.copies).map(|x| u32::from(x != c)).collect();
        let mut out = Vec::new();
        let slots = copy_slots(&g.segs, c).chain(g.refs.iter().copied());
        for i in slots.filter(|&i| !self.ignored[i as usize]) {
            let v = &s[i as usize];
            out.push(rename(v, g.actor, &p, self.sorted[i as usize]).unwrap_or_else(|| v.clone()));
        }
        out
    }

    /// The values that are part of the identity of a state.
    fn seen<'a>(&'a self, s: &'a [Value]) -> impl Iterator<Item = &'a Value> {
        let all = s.iter().zip(&self.ignored);
        all.filter(|(_, &ignored)| !ignored).map(|(v, _)| v)
    }

    /// The representative of the class of `s`.
    pub fn canon(&self, mut s: Vec<Value>) -> Vec<Value> {
        for gi in 0..self.groups.len() {
            if let Some((_, t)) = self.canon_group(gi, &s) {
                s = t;
            }
        }
        s
    }

    /// The same, and what each copy of each group is called there.
    fn canon_names(&self, mut s: Vec<Value>) -> (Vec<Value>, Names) {
        let mut names = self.same_names();
        for (gi, own) in names.iter_mut().enumerate() {
            if let Some((p, t)) = self.canon_group(gi, &s) {
                (*own, s) = (p, t);
            }
        }
        (s, names)
    }

    fn same_names(&self) -> Names {
        self.groups
            .iter()
            .map(|g| (0..g.copies).collect())
            .collect()
    }

    /// The representative as far as group `gi` goes, and the names of its
    /// copies there. `None` if that is `s` itself.
    fn canon_group(&self, gi: usize, s: &[Value]) -> Option<(Vec<u32>, Vec<Value>)> {
        let n = self.groups[gi].copies;
        let sigs: Vec<Vec<Value>> = (0..n).map(|c| self.signature(gi, s, c)).collect();
        let mut order: Vec<u32> = (0..n).collect();
        order.sort_by(|&x, &y| sigs[x as usize].cmp(&sigs[y as usize]));
        // Runs of copies that look alike: every order of each run is tried.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut count = 1usize;
        let mut start = 0;
        for run in order.chunk_by(|&x, &y| sigs[x as usize] == sigs[y as usize]) {
            runs.push((start, start + run.len()));
            count = (2..=run.len()).fold(count, usize::saturating_mul);
            start += run.len();
        }
        let place = |order: &[u32]| -> Vec<u32> {
            let mut p = vec![0; order.len()];
            for (pos, &c) in order.iter().enumerate() {
                p[c as usize] = pos as u32;
            }
            p
        };
        if count == 1 || count > MAX_CANDIDATES {
            if order.iter().copied().eq(0..n) {
                return None;
            }
            let p = place(&order);
            let t = self.permute(gi, s, &p);
            return Some((p, t));
        }
        let mut best: Option<(Vec<u32>, Vec<Value>)> = None;
        let mut cand = order.clone();
        permutations_of_runs(&mut cand, &runs, 0, &mut |o| {
            let p = place(o);
            let t = self.permute(gi, s, &p);
            if best
                .as_ref()
                .is_none_or(|(_, b)| self.seen(&t).lt(self.seen(b)))
            {
                best = Some((p, t));
            }
        });
        best
    }

    /// Fired counts shared out over the copies of each step: a step taken by
    /// one copy stands for the same step of every copy, so each copy gets an
    /// equal share (at least one, if the step happened at all).
    pub fn share_fired(&self, fired: &mut [u64]) {
        for g in &self.groups {
            for orbit in &g.orbits {
                let total: u64 = orbit.iter().map(|&u| fired[u as usize]).sum();
                let n = orbit.len() as u64;
                for (i, &u) in orbit.iter().enumerate() {
                    let share = total / n + u64::from((i as u64) < total % n);
                    fired[u as usize] = if total > 0 { share.max(1) } else { 0 };
                }
            }
        }
    }
}

/// For each group, the new name of each copy.
type Names = Vec<Vec<u32>>;

/// Turns a trace through the states of the graph into a real run. Such a state
/// can stand for others: those with other names for the copies (symmetry), or
/// with other values of the variables that `ignore` names. Of the last steps
/// that lead to the same state, some may do nothing that `rule` is about, so it
/// is one that does.
///
/// An error if there is no such run, since a step is not possible with the
/// values that the ignored variables really have. It says why.
pub fn real_run(m: &Model, t: &Trace, rule: Option<&Instance>) -> Result<Trace, String> {
    let ignored = m.settings.ignored();
    if m.symmetry.is_none() && ignored.is_empty() {
        return Ok(t.clone());
    }
    let same = |a: &[Value], b: &[Value]| {
        let mut both = (0..).zip(a.iter().zip(b));
        both.all(|(i, (x, y))| x == y || ignored.contains(&i))
    };
    let canon = |s: Vec<Value>| match &m.symmetry {
        Some(sym) => sym.canon_names(s),
        None => (s, vec![]),
    };
    let rename = |names: &Names, s: &[Value]| match &m.symmetry {
        Some(sym) => {
            let all = names.iter().enumerate();
            all.fold(s.to_vec(), |s, (gi, p)| sym.permute(gi, &s, p))
        }
        None => s.to_vec(),
    };
    let watched = rule.and_then(|r| Some((explore::watched(&r.check)?, r.frame)));
    let mut steps: Vec<TraceStep> = Vec::with_capacity(t.steps.len());
    let mut failure = t.failure.clone();
    // The state of the graph, and the names of its copies in the real run.
    let mut at: Vec<Value> = vec![];
    let own_names = || -> Names { m.symmetry.iter().flat_map(|sym| sym.same_names()).collect() };
    let mut names = own_names();
    for (i, step) in t.steps.iter().enumerate() {
        if i == 0 {
            at = step.state.to_vec();
            steps.push(step.clone());
            continue;
        }
        // Nothing more happens.
        let Some(unit) = step.unit else {
            steps.push(TraceStep {
                state: steps[i - 1].state.clone(),
                ..step.clone()
            });
            continue;
        };
        let last = watched.filter(|_| i + 1 == t.steps.len());
        // The error that a step makes in the rule, if any. `None` if it is not
        // what was found.
        let found = |before: &[Value], after: &[Value], events: &[Event], progress| {
            let Some((cond, frame)) = last else {
                return Some(None);
            };
            match explore::hit(m, cond, frame, before, after.into(), events, progress)? {
                Hit::Error(why) if t.failure.is_some() => Some(Some(why)),
                Hit::Triggered if t.failure.is_none() => Some(None),
                _ => None,
            }
        };
        let steps_from = |state: &[Value], units: std::ops::Range<usize>| {
            let mut all = vec![];
            for u in units {
                for o in successors(m, state, u) {
                    let Outcome::Next {
                        state: after,
                        events,
                        progress,
                    } = o
                    else {
                        continue;
                    };
                    if let Some(why) = found(state, &after, &events, progress) {
                        let step = TraceStep {
                            unit: Some(u as u32),
                            events,
                            state: after.into(),
                        };
                        all.push((step, why));
                    }
                }
            }
            all
        };
        let mut real = steps_from(&steps[i - 1].state, 0..m.units.len());
        if m.symmetry.is_none() {
            // Each copy has its own name, and rules can ask what happened.
            let taken = (step.unit, &step.events);
            real.retain(|(x, _)| (x.unit, &x.events) == taken);
        }
        // The step that the search took, with the names here. It is needed
        // where the state of the graph depends on the names of the copies.
        let taken = || {
            let unit = unit as usize;
            let all = steps_from(&at, unit..unit + 1).into_iter();
            all.map(|(x, _)| (rename(&names, &x.state), x.state))
        };
        // The step, what its state is in the graph, and the names there before
        // and after it.
        let next = |same: &dyn Fn(&[Value], &[Value]) -> bool| {
            let leads = |state: &[Value]| {
                let (stored, new) = canon(state.to_vec());
                same(&stored, &step.state).then_some((stored, new))
            };
            let mut all = real.iter();
            let first = all.find_map(|x| Some((x.clone(), leads(&x.0.state)?, own_names())));
            first.or_else(|| {
                taken().find_map(|(here, there)| {
                    let x = real.iter().find(|x| *x.0.state == *here)?;
                    Some((x.clone(), leads(&there)?, names.clone()))
                })
            })
        };
        // The other values of ignored variables count where they can.
        let next = next(&|a, b| a == b).or_else(|| next(&same));
        let Some(((step, why), (stored, new), before)) = next else {
            let all = successors(m, &steps[i - 1].state, unit as usize).into_iter();
            let mut errors = all.filter_map(|o| match o {
                Outcome::Error(e) => Some(format!(": {}", e.message)),
                _ => None,
            });
            let why = errors.next().unwrap_or_default();
            return Err(format!("step {i} is not possible with their values{why}"));
        };
        failure = why.or(failure);
        steps.push(step);
        at = stored;
        for ((names, new), old) in names.iter_mut().zip(new).zip(before) {
            for (c, name) in new.into_iter().zip(old) {
                names[c as usize] = name;
            }
        }
    }
    Ok(Trace {
        steps,
        loop_start: t.loop_start,
        failure,
    })
}

/// Calls `f` with every order of `o` that keeps each copy within its run.
fn permutations_of_runs(
    o: &mut Vec<u32>,
    runs: &[(usize, usize)],
    r: usize,
    f: &mut dyn FnMut(&[u32]),
) {
    if r == runs.len() {
        f(o);
        return;
    }
    let (start, end) = runs[r];
    permute_range(o, end, start, &mut |o| {
        permutations_of_runs(o, runs, r + 1, f)
    });
}

fn permute_range(o: &mut Vec<u32>, end: usize, k: usize, f: &mut dyn FnMut(&mut Vec<u32>)) {
    if k == end {
        f(o);
        return;
    }
    for i in k..end {
        o.swap(k, i);
        permute_range(o, end, k + 1, f);
        o.swap(k, i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_core::ast::QuantKind;

    fn a(c: u32) -> Value {
        Value::Actor(0, c)
    }

    #[test]
    fn renaming_reaches_into_every_kind_of_value() {
        let p = [1, 0, 2];
        let other = Value::Actor(1, 0);
        let plain = [
            Value::Bool(true),
            Value::Int(3),
            Value::None,
            Value::Sym(4),
            other.clone(),
            a(2),
            Value::list(vec![a(2), other.clone()]),
            Value::set([a(2)]),
            Value::map([(a(2), Value::Int(1))]),
            Value::Record(Arc::new(vec![(1, a(2))])),
        ];
        for v in &plain {
            assert_eq!(rename(v, 0, &p, false), None, "{v:?}");
        }
        let cases = [
            (a(0), a(1)),
            (
                Value::Variant(7, Arc::new(vec![Value::Int(1), a(1)])),
                Value::Variant(7, Arc::new(vec![Value::Int(1), a(0)])),
            ),
            (
                Value::tuple(vec![a(2), a(0)]),
                Value::tuple(vec![a(2), a(1)]),
            ),
            (
                Value::Record(Arc::new(vec![(1, Value::Int(0)), (2, a(0)), (3, a(1))])),
                Value::Record(Arc::new(vec![(1, Value::Int(0)), (2, a(1)), (3, a(0))])),
            ),
            (Value::set([a(0), a(2)]), Value::set([a(1), a(2)])),
            (
                Value::map([(a(0), Value::Int(5)), (Value::Int(9), a(1))]),
                Value::map([(a(1), Value::Int(5)), (Value::Int(9), a(0))]),
            ),
        ];
        for (v, want) in cases {
            assert_eq!(rename(&v, 0, &p, false), Some(want.clone()), "{v:?}");
            let mut seen = HashSet::new();
            actors_in(&v, &mut seen);
            assert_eq!(seen, HashSet::from([0]));
        }
        // A channel that reorders stays sorted.
        let q = Value::list(vec![a(0), a(1), a(2)]);
        assert_eq!(
            rename(&q, 0, &p, false),
            Some(Value::list(vec![a(1), a(0), a(2)]))
        );
        assert_eq!(
            rename(&q, 0, &p, true),
            Some(Value::list(vec![a(0), a(1), a(2)]))
        );
    }

    #[test]
    fn types_that_may_hold_copies() {
        let actor = Ty::Actor {
            actor: 2,
            copies: 3,
        };
        let holds = |t: Ty| {
            let mut out = HashSet::new();
            actors_of(&t, &mut out);
            out.contains(&2)
        };
        assert!(holds(actor.clone()));
        assert!(holds(Ty::OneOf(Arc::new([Value::Actor(2, 0)].into()))));
        assert!(holds(Ty::Union(Arc::new(vec![(
            1,
            vec![(2, actor.clone())]
        )]))));
        assert!(holds(Ty::Record(Arc::new(vec![(1, actor.clone())]))));
        assert!(holds(Ty::Tuple(vec![Ty::Int, actor.clone()])));
        assert!(holds(Ty::Set(Box::new(actor.clone()))));
        assert!(holds(Ty::List(Box::new(actor.clone()), 2)));
        assert!(holds(Ty::Optional(Box::new(actor.clone()))));
        assert!(holds(Ty::Map(Box::new(actor.clone()), Box::new(Ty::Int))));
        assert!(holds(Ty::Map(Box::new(Ty::Int), Box::new(actor))));
        for t in [
            Ty::Bool,
            Ty::Int,
            Ty::Range(0, 3),
            Ty::Set(Box::new(Ty::Int)),
        ] {
            assert!(!holds(t));
        }
    }

    const BASE: &str = "type Pt = { x: 0..3, y: 0..3 }
var n: 0..3 = 0
var pt: Pt = Pt { x: 0, y: 0 }
var holder: Client or none = none
var order: list of Client max 3 = []
var votes: map Client to 0..3 = map c in Client: 0

actor Client count 3:
    var v: 0..3 = 0
    action Go:
        when holder == none
        holder = me
";

    fn base() -> Model {
        let parsed = qedo_core::parse(BASE);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        crate::compile::compile(BASE, &parsed.model)
            .expect("compiles")
            .remove(0)
    }

    fn e(k: K) -> E {
        E::new(k, qedo_core::Span { start: 0, end: 0 })
    }

    fn b(k: K) -> Box<E> {
        Box::new(e(k))
    }

    fn global(m: &Model, name: &str) -> K {
        K::Global(m.slots.iter().position(|s| s.name == name).expect("a slot") as Slot)
    }

    #[test]
    fn plain_types_of_expressions() {
        let m = base();
        let mut broken = HashSet::new();
        let mut scan = Scan {
            m: &m,
            broken: &mut broken,
            all: false,
            types: HashMap::from([(7, Ty::Int)]),
        };
        let int = Some(Ty::Int);
        let boolean = Some(Ty::Bool);
        let n = || global(&m, "n");
        let holder = || global(&m, "holder");
        let range = Some(Ty::Range(0, 3));
        let client = Some(Ty::Actor {
            actor: 0,
            copies: 3,
        });
        let bin = |op, x: K, y: K| K::Binary(op, b(x), b(y));
        let lit = |i| K::Lit(Value::Int(i));
        let cases: Vec<(K, Option<Ty>)> = vec![
            (n(), range.clone()),
            (K::Own { actor: 0, var: 0 }, range.clone()),
            (K::Local(7), int.clone()),
            (K::Local(8), None),
            (lit(1), Some(Ty::OneOf(Arc::new([Value::Int(1)].into())))),
            (K::Neg(b(holder())), int.clone()),
            (K::Not(b(holder())), boolean.clone()),
            (K::IsDone(b(holder())), boolean.clone()),
            (bin(BinaryOp::Mul, holder(), holder()), int.clone()),
            (bin(BinaryOp::Div, holder(), holder()), int.clone()),
            (bin(BinaryOp::Mod, holder(), holder()), int.clone()),
            (bin(BinaryOp::Sub, n(), holder()), int.clone()),
            (bin(BinaryOp::Sub, holder(), n()), int.clone()),
            // Taking the members of one set out of another.
            (bin(BinaryOp::Sub, holder(), holder()), None),
            (bin(BinaryOp::Add, n(), holder()), int.clone()),
            (bin(BinaryOp::Add, holder(), n()), int.clone()),
            (bin(BinaryOp::Add, holder(), holder()), None),
            (
                bin(BinaryOp::Range, holder(), holder()),
                Some(Ty::Set(Box::new(Ty::Int))),
            ),
            (bin(BinaryOp::Union, n(), n()), None),
            (bin(BinaryOp::Intersect, n(), n()), None),
            (bin(BinaryOp::Lt, holder(), holder()), boolean.clone()),
            (K::Builtin(Builtin::Len, vec![e(holder())]), int.clone()),
            (K::Builtin(Builtin::Abs, vec![e(holder())]), int.clone()),
            (
                K::Builtin(Builtin::Range, vec![e(n()), e(n())]),
                Some(Ty::List(Box::new(Ty::Int), usize::MAX)),
            ),
            (K::Builtin(Builtin::First, vec![e(n())]), None),
            (
                K::Field(b(global(&m, "pt")), m.syms.get("x").expect("x")),
                range.clone(),
            ),
            (
                K::Field(b(global(&m, "pt")), m.syms.get("v").expect("v")),
                None,
            ),
            (
                K::Field(b(holder()), m.syms.get("v").expect("v")),
                range.clone(),
            ),
            (K::ActorIndex(0, b(n())), client.clone()),
            (K::Index(b(global(&m, "votes")), b(holder())), range.clone()),
            (K::Index(b(global(&m, "order")), b(n())), client.clone()),
            (K::Index(b(n()), b(n())), None),
            (K::Was(b(n())), range.clone()),
            (K::Cond(b(holder()), b(n()), b(n())), range.clone()),
            (K::Cond(b(holder()), b(n()), b(lit(2))), int.clone()),
            (K::Cond(b(n()), b(holder()), b(n())), None),
            (K::Cond(b(n()), b(n()), b(K::Local(8))), None),
            (
                K::Quant {
                    kind: QuantKind::Count,
                    binds: vec![],
                    domain: b(holder()),
                    filter: None,
                    body: b(holder()),
                },
                int.clone(),
            ),
            (
                K::Quant {
                    kind: QuantKind::Sum,
                    binds: vec![],
                    domain: b(holder()),
                    filter: None,
                    body: b(holder()),
                },
                int.clone(),
            ),
            (
                K::Quant {
                    kind: QuantKind::Map,
                    binds: vec![],
                    domain: b(holder()),
                    filter: None,
                    body: b(holder()),
                },
                None,
            ),
            (
                K::Quant {
                    kind: QuantKind::All,
                    binds: vec![],
                    domain: b(holder()),
                    filter: None,
                    body: b(holder()),
                },
                boolean.clone(),
            ),
            (
                K::Quant {
                    kind: QuantKind::Choose,
                    binds: vec![],
                    domain: b(K::Binary(BinaryOp::Range, b(n()), b(n()))),
                    filter: None,
                    body: b(holder()),
                },
                int.clone(),
            ),
        ];
        for (k, want) in cases {
            let x = e(k);
            assert_eq!(scan.ty_of(&x), want, "{x:?}");
        }
        assert_eq!(scan.may_hold(&e(K::Lit(Value::Int(1)))), None);
        assert_eq!(scan.may_hold(&e(K::Lit(Value::set([Value::Int(1)])))), None);
        assert_eq!(scan.may_hold(&e(K::Lit(Value::Actor(0, 1)))), Some(vec![0]));
        assert_eq!(scan.may_hold(&e(K::Local(7))), None);
        assert_eq!(scan.may_hold(&e(holder())), Some(vec![0]));
        assert_eq!(scan.may_hold(&e(K::Local(8))).map(|v| v.len()), Some(1));
        // Nothing above names a copy.
        scan.expr(&e(n()));
        assert!(!scan.all && scan.broken.is_empty());
    }

    /// Runs the analysis on one expression of the base model.
    fn breaks(k: K) -> (bool, HashSet<u32>) {
        let m = base();
        let mut broken = HashSet::new();
        let mut scan = Scan {
            m: &m,
            broken: &mut broken,
            all: false,
            types: HashMap::new(),
        };
        scan.expr(&e(k));
        let all = scan.all;
        (all, broken)
    }

    #[test]
    fn what_tells_copies_apart() {
        let m = base();
        let holder = || global(&m, "holder");
        let n = || global(&m, "n");
        let two = |x: K, y: K| vec![e(x), e(y)];
        let none = (false, HashSet::new());
        let client = (false, HashSet::from([0]));
        assert_eq!(
            breaks(K::Builtin(Builtin::Max, two(holder(), holder()))),
            client
        );
        assert_eq!(breaks(K::Builtin(Builtin::Max, two(holder(), n()))), none);
        assert_eq!(breaks(K::Builtin(Builtin::Max, two(n(), holder()))), none);
        assert_eq!(
            breaks(K::Builtin(Builtin::Max, vec![e(global(&m, "order"))])),
            client
        );
        assert_eq!(
            breaks(K::Builtin(Builtin::First, vec![e(global(&m, "order"))])),
            none
        );
        assert_eq!(
            breaks(K::Builtin(Builtin::Min, vec![e(global(&m, "votes"))])),
            client
        );
        assert_eq!(
            breaks(K::Binary(BinaryOp::Lt, b(holder()), b(holder()))),
            client
        );
        assert_eq!(breaks(K::Binary(BinaryOp::Lt, b(holder()), b(n()))), none);
        assert_eq!(breaks(K::Binary(BinaryOp::Ge, b(n()), b(holder()))), none);
        let bind = EventPat::Step {
            who: Who::Bind(0, 3),
            name: 0,
        };
        assert_eq!(breaks(K::LastStep(Box::new(bind))), client);
        let any = EventPat::Step {
            who: Who::AnyCopy(0),
            name: 0,
        };
        assert_eq!(breaks(K::LastStep(Box::new(any))), none);
        let named = EventPat::Send {
            who: Who::Top,
            pat: Pat::Eq(e(K::ActorIndex(0, b(K::Lit(Value::Int(1)))))),
        };
        assert_eq!(breaks(K::Enabled(Box::new(named.clone()))), client);
        assert_eq!(breaks(K::LastStep(Box::new(named))), client);
        // The first copy that fits, and the order of a fold.
        let choose = |domain: E| K::Quant {
            kind: QuantKind::Choose,
            binds: vec![5],
            domain: b(domain.k),
            filter: None,
            body: b(K::Lit(Value::Bool(true))),
        };
        let fold = |first: K, domain: K, filter: K, body: K| K::Fold {
            result: 4,
            first: b(first),
            binds: vec![5],
            domain: b(domain),
            filter: Some(b(filter)),
            body: b(body),
        };
        let copies = || K::Set(vec![e(holder())]);
        let one = || K::ActorIndex(0, b(n()));
        assert_eq!(breaks(choose(e(copies()))), client);
        let numbers = K::Binary(BinaryOp::Range, b(n()), b(n()));
        assert_eq!(breaks(choose(e(numbers))), none);
        assert_eq!(breaks(fold(n(), copies(), n(), n())), client);
        assert_eq!(breaks(fold(n(), n(), n(), n())), none);
        assert_eq!(breaks(fold(one(), n(), n(), n())), client);
        assert_eq!(breaks(fold(n(), n(), one(), n())), client);
        assert_eq!(breaks(fold(n(), n(), n(), one())), client);
        // A binder over numbers is a number only inside its scope.
        let over_numbers = K::Quant {
            kind: QuantKind::All,
            binds: vec![5],
            domain: b(K::Builtin(Builtin::Range, vec![e(n()), e(n())])),
            filter: None,
            body: b(K::Binary(BinaryOp::Lt, b(K::Local(5)), b(K::Local(5)))),
        };
        assert_eq!(breaks(over_numbers.clone()), none);
        let after = K::Binary(
            BinaryOp::And,
            b(over_numbers),
            b(K::Binary(BinaryOp::Lt, b(K::Local(5)), b(K::Local(5)))),
        );
        assert_eq!(breaks(after).1.len(), 1);
    }

    #[test]
    fn types_and_constants_that_name_some_copies() {
        let m = base();
        let mut broken = HashSet::new();
        let mut scan = Scan {
            m: &m,
            broken: &mut broken,
            all: false,
            types: HashMap::new(),
        };
        let all3 = Value::set([Value::Actor(0, 0), Value::Actor(0, 1), Value::Actor(0, 2)]);
        scan.lit(&all3);
        scan.ty(&Ty::OneOf(Arc::new(
            [Value::Actor(0, 0), Value::Actor(0, 1), Value::Actor(0, 2)].into(),
        )));
        assert!(scan.broken.is_empty());
        // Swapping the first two copies keeps {1, 2}, but rotating does not.
        scan.lit(&Value::set([Value::Actor(0, 0), Value::Actor(0, 1)]));
        assert_eq!(*scan.broken, HashSet::from([0]));
        scan.broken.clear();
        // Rotating keeps a ring order, but swapping does not.
        let ring = Value::map([
            (Value::Actor(0, 0), Value::Actor(0, 1)),
            (Value::Actor(0, 1), Value::Actor(0, 2)),
            (Value::Actor(0, 2), Value::Actor(0, 0)),
        ]);
        scan.lit(&ring);
        assert_eq!(*scan.broken, HashSet::from([0]));
        scan.broken.clear();
        let one = Ty::OneOf(Arc::new([Value::Actor(0, 1)].into()));
        for t in [
            Ty::Union(Arc::new(vec![(1, vec![(2, one.clone())])])),
            Ty::Record(Arc::new(vec![(1, one.clone())])),
            Ty::Tuple(vec![Ty::Int, one.clone()]),
            Ty::Set(Box::new(one.clone())),
            Ty::Map(Box::new(one.clone()), Box::new(Ty::Int)),
            Ty::Map(Box::new(Ty::Int), Box::new(one.clone())),
        ] {
            scan.ty(&t);
            assert_eq!(*scan.broken, HashSet::from([0]), "{t:?}");
            scan.broken.clear();
        }
        // An actor with one copy has nothing to swap.
        let mut m1 = base();
        m1.actors[0].copies = 1;
        let mut broken = HashSet::new();
        let mut scan = Scan {
            m: &m1,
            broken: &mut broken,
            all: false,
            types: HashMap::new(),
        };
        scan.lit(&Value::Actor(0, 0));
        assert!(scan.broken.is_empty());
    }

    #[test]
    fn every_order_within_runs_is_tried() {
        let mut seen = Vec::new();
        let mut o = vec![0, 1, 2, 3, 4];
        permutations_of_runs(&mut o, &[(0, 2), (2, 5)], 0, &mut |x| seen.push(x.to_vec()));
        assert_eq!(seen.len(), 12);
        let distinct: HashSet<Vec<u32>> = seen.iter().cloned().collect();
        assert_eq!(distinct.len(), 12);
        assert!(seen
            .iter()
            .all(|x| x[..2].contains(&0) && x[..2].contains(&1)));
        assert_eq!(o, vec![0, 1, 2, 3, 4]);
    }
}
