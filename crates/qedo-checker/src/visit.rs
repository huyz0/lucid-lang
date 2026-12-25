//! Walking every expression of a compiled model, for analyses that need to
//! know what a model reads or names (`ignore`, symmetry).

use crate::ir::*;
use qedo_core::ast::AssignOp;

/// Every subexpression of `e`, `e` first.
pub fn walk(e: &E, f: &mut dyn FnMut(&E)) {
    f(e);
    match &e.k {
        K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me => {}
        K::Field(a, _)
        | K::Neg(a)
        | K::Not(a)
        | K::IsAt(a, _)
        | K::IsDone(a)
        | K::Expired(a)
        | K::Was(a)
        | K::ActorIndex(_, a) => walk(a, f),
        K::Index(a, b) | K::Binary(_, a, b) => {
            walk(a, f);
            walk(b, f);
        }
        K::Queue(_, copy) => {
            if let Some(copy) = copy {
                walk(copy, f);
            }
        }
        K::Cond(a, b, c) => {
            walk(a, f);
            walk(b, f);
            walk(c, f);
        }
        K::Call(_, xs) | K::Builtin(_, xs) | K::Tuple(xs) | K::List(xs) | K::Set(xs) => {
            xs.iter().for_each(|x| walk(x, f))
        }
        K::Variant(_, xs) => xs.iter().for_each(|(x, _)| walk(x, f)),
        K::Record(xs) => xs.iter().for_each(|(_, x, _)| walk(x, f)),
        K::MapLit(kvs) => kvs.iter().for_each(|(k, v)| {
            walk(k, f);
            walk(v, f);
        }),
        K::Comprehension {
            element,
            value,
            domain,
            filter,
            ..
        } => {
            walk(element, f);
            if let Some(v) = value {
                walk(v, f);
            }
            walk(domain, f);
            if let Some(x) = filter {
                walk(x, f);
            }
        }
        K::Quant {
            domain,
            filter,
            body,
            ..
        } => {
            walk(domain, f);
            if let Some(x) = filter {
                walk(x, f);
            }
            walk(body, f);
        }
        K::Fold {
            first,
            domain,
            filter,
            body,
            ..
        } => {
            walk(first, f);
            walk(domain, f);
            if let Some(x) = filter {
                walk(x, f);
            }
            walk(body, f);
        }
        K::LastStep(p) | K::Enabled(p) => event_pat(p, &mut |x| walk(x, f)),
    }
}

/// The expressions in an event pattern.
pub fn event_pat(p: &EventPat, f: &mut dyn FnMut(&E)) {
    let who = |w: &Who, f: &mut dyn FnMut(&E)| {
        if let Who::Expr(e) = w {
            f(e)
        }
    };
    match p {
        EventPat::Step { who: w, .. } => who(w, f),
        EventPat::Send { who: w, pat } | EventPat::Receive { who: w, pat } => {
            who(w, f);
            pattern(pat, f);
        }
        EventPat::State(e) => f(e),
        EventPat::Progress => {}
    }
}

fn pattern(p: &Pat, f: &mut dyn FnMut(&E)) {
    match p {
        Pat::Any | Pat::Bind(_) => {}
        Pat::Eq(e) => f(e),
        Pat::Variant(_, fields) => fields.iter().for_each(|(_, sub)| pattern(sub, f)),
    }
}

fn lval(l: &LVal, f: &mut dyn FnMut(&E)) {
    // The path may lead on through a copy that the variable holds.
    if let (Root::Global(s), true) = (&l.root, l.open) {
        f(&E::new(K::Global(*s), l.span));
    }
    if let Root::ActorVar(e, _) = &l.root {
        f(e);
    }
    for step in &l.path {
        if let PathStep::Index(e) = step {
            f(e);
        }
    }
}

/// The global slot that an assignment starts with, if any.
fn target_slot(l: &LVal) -> Option<Slot> {
    match l.root {
        Root::Global(s) => Some(s),
        _ => None,
    }
}

/// The top-level expressions of one instruction, each with the global slot
/// that the instruction assigns when the expression only feeds that slot
/// (the value of `x = …` or `x += …`), so analyses can tell a variable that
/// is only read to update itself from one that steers the model.
pub fn instruction(i: &I, f: &mut dyn FnMut(&E, Option<Slot>)) {
    match i {
        I::Assign { target, value, .. } => {
            lval(target, &mut |e| f(e, None));
            f(value, target_slot(target));
        }
        I::Let(_, e)
        | I::LetTuple(_, e)
        | I::When(e)
        | I::JumpIfNot(e, _)
        | I::ForInit(_, e)
        | I::Assert(e, _) => f(e, None),
        I::Pick(_, e, weights) => {
            f(e, None);
            if let Some(weights) = weights {
                f(weights, None);
            }
        }
        I::Match { value, pat, .. } => {
            f(value, None);
            pattern(pat, &mut |e| f(e, None));
        }
        I::Send { chan, msg, .. } => {
            if let Some(e) = &chan.index {
                f(e, None);
            }
            f(msg, None);
        }
        I::Receive { chan, pat } => {
            if let Some(e) = &chan.index {
                f(e, None);
            }
            pattern(pat, &mut |e| f(e, None));
        }
        I::Spawn { args, .. } => args.iter().for_each(|(_, e)| f(e, None)),
        I::StartTimer { target, duration } => {
            lval(target, &mut |e| f(e, None));
            f(duration, None);
        }
        I::Jump(_) | I::ForNext { .. } | I::Then { .. } | I::Stop | I::Fail(_) | I::End => {}
    }
}

fn formula(x: &Formula, f: &mut dyn FnMut(&E)) {
    match x {
        Formula::Atom(e) => f(e),
        Formula::Not(a) | Formula::Always(a) | Formula::Eventually(a) | Formula::Next(a) => {
            formula(a, f)
        }
        Formula::And(a, b) | Formula::Or(a, b) | Formula::Until(a, b) => {
            formula(a, f);
            formula(b, f);
        }
    }
}

/// The expressions of a property check.
pub fn check(c: &Check, f: &mut dyn FnMut(&E)) {
    match c {
        Check::Invariant(e)
        | Check::Start(e)
        | Check::Possible(e)
        | Check::AlwaysPossible(e)
        | Check::Conserved(e) => f(e),
        Check::Never(p) | Check::Witness(p) => {
            for ev in &p.events {
                event_pat(ev, f);
            }
            for l in &p.links {
                if let Link::Without(ev) = l {
                    event_pat(ev, f);
                }
            }
        }
        Check::Ltl(x) => formula(x, f),
    }
}

/// Every top-level expression of the model (walk each one with [`walk`] to
/// see all of it), with the slot it only feeds, as in [`instruction`].
pub fn model(m: &Model, f: &mut dyn FnMut(&E, Option<Slot>)) {
    for p in &m.programs {
        for ins in &p.code {
            instruction(&ins.i, f);
        }
    }
    for d in &m.defs {
        f(&d.body, None);
    }
    for slot in &m.slots {
        if let SlotInit::Var(Init::Value(e) | Init::AnyOf(e), _) = &slot.init {
            f(e, None);
        }
    }
    for e in m
        .assumes
        .iter()
        .chain(&m.done_when)
        .chain(&m.settings.constraint)
    {
        f(e, None);
    }
    for mon in &m.monitors {
        for h in &mon.handlers {
            event_pat(&h.event, &mut |e| f(e, None));
        }
    }
    for p in &m.properties {
        for inst in &p.instances {
            check(&inst.check, &mut |e| f(e, None));
        }
    }
}

/// Whether a step reads global slot `s`, so that its value may decide
/// whether the step can happen, and something asks that.
pub fn asked(m: &Model, s: Slot) -> bool {
    let (mut read, mut asked) = (false, false);
    model(m, &mut |e, _| {
        walk(e, &mut |x| {
            read |= matches!(x.k, K::Global(g) if g == s);
            asked |= matches!(x.k, K::Enabled(_));
        });
    });
    // `x += 1` and `x[i] = 1` read `x` without an expression for it.
    let mut code = m.programs.iter().flat_map(|p| &p.code);
    let changes = |i: &I| match i {
        I::Assign { target, op, .. } => {
            let part = *op != AssignOp::Set || !target.path.is_empty();
            part && target_slot(target) == Some(s)
        }
        _ => false,
    };
    asked && (read || code.any(|ins| changes(&ins.i)))
}

/// Whether anything in the model reads global slot `s` other than to
/// compute a new value of `s` itself.
pub fn steers(m: &Model, s: Slot) -> bool {
    let mut found = false;
    model(m, &mut |e, feeds| {
        if feeds == Some(s) {
            return;
        }
        walk(e, &mut |x| found |= matches!(x.k, K::Global(g) if g == s));
    });
    found
}
