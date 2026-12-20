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
//! [`Symmetry::concretize`]).

use crate::exec::{successors, Outcome};
use crate::explore::{Trace, TraceStep};
use crate::ir::*;
use crate::ty::Ty;
use crate::value::Value;
use lucid_core::ast::BinaryOp;
use std::collections::HashSet;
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
        numeric: HashSet::new(),
    };
    scan.model();
    let all = scan.all;
    cands.retain(|a| !all && !broken.contains(a));
    let mut groups = Vec::new();
    for a in cands {
        if let Some(g) = group(m, a) {
            groups.push(g);
        }
    }
    let sorted = (0..m.slots.len())
        .map(|s| {
            m.channels.iter().any(|ch| {
                ch.delivery == Delivery::Reorder
                    && (ch.base as usize..(ch.base + ch.instances) as usize).contains(&s)
            })
        })
        .collect();
    let mut sym = Symmetry { groups, sorted };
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

/// The slots and steps of each copy of actor `a`, if every copy has the same
/// steps.
fn group(m: &Model, a: u32) -> Option<Group> {
    let x = &m.actors[a as usize];
    let mut segs = vec![(x.base, x.stride, x.stride)];
    if let Some((base, n)) = x.frame {
        if n > 0 {
            segs.push((base, n, n));
        }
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
    let k = per_copy[0].len();
    let kind = |u: u32| std::mem::discriminant(&m.units[u as usize].kind);
    let same = per_copy.iter().all(|us| {
        us.len() == k
            && us.iter().zip(&per_copy[0]).all(|(&u, &v)| {
                kind(u) == kind(v) && m.units[u as usize].fairness == m.units[v as usize].fairness
            })
    });
    if !same {
        return None;
    }
    let orbits = (0..k)
        .map(|i| per_copy.iter().map(|us| us[i]).collect())
        .collect();
    let mut owned = HashSet::new();
    for &(base, stride, len) in &segs {
        for c in 0..x.copies {
            owned.extend((0..len).map(|k| base + c * stride + k));
        }
    }
    let refs = (0..m.slots.len() as u32)
        .filter(|s| !owned.contains(s))
        .filter(|&s| {
            let mut out = HashSet::new();
            actors_of(&m.slots[s as usize].ty, &mut out);
            out.contains(&a)
        })
        .collect();
    Some(Group {
        actor: a,
        copies: x.copies,
        segs,
        orbits,
        refs,
    })
}

/// Walks the model, marking actors whose copies it tells apart.
struct Scan<'a> {
    m: &'a Model,
    broken: &'a mut HashSet<u32>,
    /// Something tells copies of every actor apart (e.g. `.id`).
    all: bool,
    /// Locals known to hold numbers (bound over a range of numbers).
    numeric: HashSet<Local>,
}

impl Scan<'_> {
    fn model(&mut self) {
        let m = self.m;
        for p in &m.programs {
            self.numeric.clear();
            for ins in &p.code {
                if let I::ForInit(_, dom) = &ins.i {
                    self.order(dom);
                }
                crate::visit::instruction(&ins.i, &mut |e, _| self.expr(e));
                match &ins.i {
                    I::Match { pat, .. } | I::Receive { pat, .. } => self.pat(pat),
                    I::Spawn { actor, .. } => {
                        self.broken.insert(*actor);
                    }
                    _ => {}
                }
            }
        }
        for d in &m.defs {
            self.numeric.clear();
            self.expr(&d.body);
        }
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
                if let Check::Never(p) | Check::Witness(p) = &inst.check {
                    for ev in &p.events {
                        self.event(ev);
                    }
                }
            }
        }
    }

    fn event(&mut self, p: &EventPat) {
        match p {
            EventPat::Step { who, .. }
            | EventPat::Send { who, .. }
            | EventPat::Receive { who, .. } => {
                if let Who::Bind(a, _) = who {
                    self.broken.insert(*a);
                }
                if let Who::Expr(e) = who {
                    self.expr(e);
                }
            }
            EventPat::State(e) => self.expr(e),
            EventPat::Progress => {}
        }
        if let EventPat::Send { pat, .. } | EventPat::Receive { pat, .. } = p {
            self.pat(pat);
        }
    }

    fn pat(&mut self, p: &Pat) {
        match p {
            Pat::Any | Pat::Bind(_) => {}
            Pat::Eq(e) => self.expr(e),
            Pat::Variant(_, fs) => fs.iter().for_each(|(_, q)| self.pat(q)),
        }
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

    /// The actors whose copies the value of `e` may hold (`None`: none).
    fn may_hold(&self, e: &E) -> Option<Vec<u32>> {
        let mut out = HashSet::new();
        match &e.k {
            K::Lit(v) => actors_in(v, &mut out),
            K::Local(l) if self.numeric.contains(l) => {}
            _ => match self.ty_of(e) {
                Some(t) => actors_of(&t, &mut out),
                None => return Some((0..self.m.actors.len() as u32).collect()),
            },
        }
        (!out.is_empty()).then(|| out.into_iter().collect())
    }

    /// The type of `e`, where it is plain to see.
    fn ty_of(&self, e: &E) -> Option<Ty> {
        let m = self.m;
        match &e.k {
            K::Global(s) => Some(m.slots[*s as usize].ty.clone()),
            K::Own { actor, var } => Some(m.actors[*actor as usize].vars[*var as usize].ty.clone()),
            K::Local(l) if self.numeric.contains(l) => Some(Ty::Int),
            K::Lit(Value::Int(_)) | K::Neg(_) => Some(Ty::Int),
            K::Lit(Value::Bool(_))
            | K::Not(_)
            | K::Quant { .. }
            | K::IsAt(..)
            | K::IsDone(_)
            | K::Expired(_)
            | K::LastStep(_)
            | K::Enabled(_) => Some(Ty::Bool),
            K::Binary(op, a, b) => match op {
                BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod | BinaryOp::Sub => Some(Ty::Int),
                BinaryOp::Add => {
                    let num = |x: &E| matches!(self.ty_of(x), Some(Ty::Int | Ty::Range(..)));
                    (num(a) || num(b)).then_some(Ty::Int)
                }
                BinaryOp::Range => Some(Ty::Set(Box::new(Ty::Int))),
                BinaryOp::Intersect | BinaryOp::Union => None,
                _ => Some(Ty::Bool),
            },
            K::Builtin(Builtin::Len | Builtin::Abs, _) => Some(Ty::Int),
            K::Builtin(Builtin::Range, _) => Some(Ty::Set(Box::new(Ty::Int))),
            K::Field(b, f) => match self.ty_of(b)? {
                Ty::Record(fs) => fs.iter().find(|(n, _)| n == f).map(|(_, t)| t.clone()),
                _ => None,
            },
            K::Index(b, _) => match self.ty_of(b)? {
                Ty::Map(_, v) | Ty::List(v, _) => Some(*v),
                _ => None,
            },
            K::Was(x) => self.ty_of(x),
            K::Cond(_, a, b) => {
                let (a, b) = (self.ty_of(a)?, self.ty_of(b)?);
                let mut x = HashSet::new();
                actors_of(&a, &mut x);
                actors_of(&b, &mut x);
                if x.is_empty() {
                    Some(a)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Marks the binders of a quantifier or comprehension over numbers;
    /// returns those newly marked, to unmark when leaving their scope.
    fn binds_numbers(&mut self, binds: &[Local], domain: &E) -> Vec<Local> {
        if self.may_hold(domain).is_some() {
            return vec![];
        }
        binds
            .iter()
            .copied()
            .filter(|l| self.numeric.insert(*l))
            .collect()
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
            // Names steps of particular copies.
            K::Enabled(_) => self.all = true,
            K::LastStep(p) => self.event(p),
            _ => {}
        }
        let scoped = match &e.k {
            K::Quant { binds, domain, .. } | K::Comprehension { binds, domain, .. } => {
                self.binds_numbers(binds, domain)
            }
            _ => vec![],
        };
        // Subexpressions, without `visit::walk` so binders are seen first.
        let mut subs: Vec<&E> = Vec::new();
        match &e.k {
            K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me | K::Enabled(_) => {}
            K::LastStep(_) => {}
            K::Field(a, _)
            | K::Neg(a)
            | K::Not(a)
            | K::IsAt(a, _)
            | K::IsDone(a)
            | K::Expired(a)
            | K::Was(a)
            | K::ActorIndex(_, a) => subs.push(a),
            K::Index(a, b) | K::Binary(_, a, b) => subs.extend([&**a, &**b]),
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
        }
        for s in subs {
            self.expr(s);
        }
        for l in scoped {
            self.numeric.remove(&l);
        }
    }
}

/// The actors some of whose copies appear in `v`.
fn actors_in(v: &Value, out: &mut HashSet<u32>) {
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
            let out: Vec<(Value, Value)> = m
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
    fn permute(&self, gi: usize, s: &[Value], p: &[u32]) -> Vec<Value> {
        let g = &self.groups[gi];
        let mut out: Vec<Value> = Vec::with_capacity(s.len());
        for (i, v) in s.iter().enumerate() {
            out.push(rename(v, g.actor, p, self.sorted[i]).unwrap_or_else(|| v.clone()));
        }
        for &(base, stride, len) in &g.segs {
            for c in 0..g.copies {
                let to = p[c as usize];
                if to == c {
                    continue;
                }
                for k in 0..len {
                    let from = (base + c * stride + k) as usize;
                    let v = &s[from];
                    out[(base + to * stride + k) as usize] =
                        rename(v, g.actor, p, self.sorted[from]).unwrap_or_else(|| v.clone());
                }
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
        let slots = g
            .segs
            .iter()
            .flat_map(|&(base, stride, len)| (0..len).map(move |k| base + c * stride + k))
            .chain(g.refs.iter().copied());
        for i in slots {
            let v = &s[i as usize];
            out.push(rename(v, g.actor, &p, self.sorted[i as usize]).unwrap_or_else(|| v.clone()));
        }
        out
    }

    /// The representative of the class of `s`.
    pub fn canon(&self, mut s: Vec<Value>) -> Vec<Value> {
        for gi in 0..self.groups.len() {
            s = self.canon_group(gi, s);
        }
        s
    }

    fn canon_group(&self, gi: usize, s: Vec<Value>) -> Vec<Value> {
        let n = self.groups[gi].copies;
        let sigs: Vec<Vec<Value>> = (0..n).map(|c| self.signature(gi, &s, c)).collect();
        let mut order: Vec<u32> = (0..n).collect();
        order.sort_by(|&x, &y| sigs[x as usize].cmp(&sigs[y as usize]));
        // Runs of copies that look alike: every order of each run is tried.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        let mut count = 1usize;
        while i < order.len() {
            let mut j = i + 1;
            while j < order.len() && sigs[order[j] as usize] == sigs[order[i] as usize] {
                j += 1;
            }
            if j - i > 1 {
                runs.push((i, j));
                for f in 2..=(j - i) {
                    count = count.saturating_mul(f);
                }
            }
            i = j;
        }
        let place = |order: &[u32]| -> Vec<u32> {
            let mut p = vec![0; order.len()];
            for (pos, &c) in order.iter().enumerate() {
                p[c as usize] = pos as u32;
            }
            p
        };
        if runs.is_empty() || count > MAX_CANDIDATES {
            let p = place(&order);
            if p.iter().enumerate().all(|(c, &x)| c as u32 == x) {
                return s;
            }
            return self.permute(gi, &s, &p);
        }
        let mut best: Option<Vec<Value>> = None;
        let mut cand = order.clone();
        permutations_of_runs(&mut cand, &runs, 0, &mut |o| {
            let t = self.permute(gi, &s, &place(o));
            if best.as_ref().is_none_or(|b| t < *b) {
                best = Some(t);
            }
        });
        best.unwrap_or(s)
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

    /// Turns a trace through representatives into a real run: each step is
    /// replayed from the real state before it, taking a step whose result
    /// has the same representative as the trace's next state.
    pub fn concretize(&self, m: &Model, t: &Trace) -> Trace {
        let mut steps: Vec<TraceStep> = Vec::with_capacity(t.steps.len());
        for (i, step) in t.steps.iter().enumerate() {
            if i == 0 {
                steps.push(step.clone());
                continue;
            }
            let prev = steps[i - 1].state.clone();
            let found = (step.unit != Some(crate::explore::STUTTER))
                .then(|| {
                    (0..m.units.len()).find_map(|u| {
                        successors(m, &prev, u).into_iter().find_map(|o| match o {
                            Outcome::Next { state, events, .. }
                                if self.canon(state.clone()).as_slice() == &*step.state =>
                            {
                                Some(TraceStep {
                                    unit: Some(u as u32),
                                    events,
                                    state: state.into(),
                                })
                            }
                            _ => None,
                        })
                    })
                })
                .flatten();
            // A stutter step stays put (and no other step is expected to
            // lack a match, since the trace's steps were found this way).
            steps.push(found.unwrap_or_else(|| TraceStep {
                state: prev,
                ..step.clone()
            }));
        }
        Trace {
            steps,
            loop_start: t.loop_start,
            failure: t.failure.clone(),
        }
    }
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
    if k + 1 >= end {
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
