//! Running steps: every way a unit can move from one state to the next.

use crate::eval::{self, as_bool, as_int, elements, eval, set_local, Env, EvalError, R};
use crate::ir::*;
use crate::ty::{Misfit, Ty};
use crate::value::Value;
use lucid_core::ast::AssignOp;
use lucid_core::Span;
use std::borrow::Cow;
use std::cell::Cell;
use std::sync::Arc;

/// One result of trying a unit in a state.
#[derive(Clone, Debug)]
pub enum Outcome {
    Next {
        state: Vec<Value>,
        events: Vec<Event>,
        progress: bool,
    },
    /// A runtime error, `fail` or failed `assert`.
    Error(EvalError),
    /// An `int` left the explored range; the step is skipped.
    IntBound,
}

struct Work<'s> {
    /// Copied on first write, so steps whose guard fails copy nothing.
    state: Cow<'s, [Value]>,
    frame: Vec<Value>,
    events: Vec<Event>,
}

struct Run<'a> {
    m: &'a Model,
    start: &'a [Value],
    me: Option<(u32, u32)>,
    prog: &'a Program,
    out: Vec<Outcome>,
    progress: bool,
    /// Running a process step (so the end of the body ends the process).
    process: bool,
    /// The events of the step, for monitor handlers (`last step is`).
    events: &'a [Event],
}

fn env<'a>(r: &'a Run<'a>, state: &'a [Value]) -> Env<'a> {
    Env {
        m: r.m,
        state,
        prev: r.start,
        me: r.me,
        events: r.events,
        progress: false,
        depth: Cell::new(0),
    }
}

fn key_fn(m: &Model) -> impl Fn(u32, u32) -> Option<Value> + '_ {
    move |a, c| {
        m.actors[a as usize]
            .keys
            .as_ref()
            .map(|k| k[c as usize].clone())
    }
}

/// Every outcome of unit `u` in `state`, after monitors have seen it.
pub fn successors(m: &Model, state: &[Value], u: usize) -> Vec<Outcome> {
    let unit = &m.units[u];
    if let Some((a, c)) = unit.owner {
        let actor = &m.actors[a as usize];
        if !eval::alive(m, state, a, c) {
            return vec![];
        }
        let crashed = actor
            .crashed
            .is_some_and(|off| state[actor.slot(c, off)] == Value::Bool(true));
        if crashed != matches!(unit.kind, UnitKind::Restart { .. }) {
            return vec![];
        }
    }
    let raw = match &unit.kind {
        UnitKind::Program {
            prog,
            event,
            progress,
        } => {
            let p = &m.programs[*prog as usize];
            let mut events = Vec::new();
            if let Some(name) = event {
                events.push(Event::Step {
                    who: unit.owner,
                    name: *name,
                });
            }
            let mut r = Run {
                m,
                start: state,
                me: unit.owner,
                prog: p,
                out: vec![],
                progress: *progress,
                process: false,
                events: &[],
            };
            r.exec(
                0,
                Work {
                    state: Cow::Borrowed(state),
                    frame: vec![Value::None; p.frame],
                    events,
                },
            );
            r.out
        }
        UnitKind::Process => process_step(m, state, unit),
        UnitKind::Ignore {
            chan,
            instance,
            names,
        } => {
            let ch = &m.channels[*chan as usize];
            let slot = (ch.base + instance) as usize;
            let Value::List(q) = &state[slot] else {
                return vec![];
            };
            let positions: Vec<usize> = match ch.delivery {
                Delivery::Fifo => (!q.is_empty()).then_some(0).into_iter().collect(),
                Delivery::Reorder => distinct_positions(q),
            };
            let mut out = Vec::new();
            for p in positions {
                let name = match &q[p] {
                    Value::Sym(s) | Value::Variant(s, _) => Some(*s),
                    _ => None,
                };
                if name.is_some_and(|n| names.contains(&n)) {
                    let mut s = state.to_vec();
                    let mut l = q.as_ref().clone();
                    l.remove(p);
                    s[slot] = Value::list(l);
                    out.push(Outcome::Next {
                        state: s,
                        events: vec![],
                        progress: false,
                    });
                }
            }
            out
        }
        UnitKind::Lose { chan, instance } => {
            let ch = &m.channels[*chan as usize];
            let slot = (ch.base + instance) as usize;
            let Value::List(q) = &state[slot] else {
                return vec![];
            };
            distinct_positions(q)
                .into_iter()
                .map(|p| {
                    let mut s = state.to_vec();
                    let mut l = q.as_ref().clone();
                    l.remove(p);
                    s[slot] = Value::list(l);
                    Outcome::Next {
                        state: s,
                        events: vec![],
                        progress: false,
                    }
                })
                .collect()
        }
        UnitKind::Duplicate { chan, instance } => {
            let ch = &m.channels[*chan as usize];
            let slot = (ch.base + instance) as usize;
            let Value::List(q) = &state[slot] else {
                return vec![];
            };
            if q.len() >= ch.capacity {
                return vec![];
            }
            distinct_positions(q)
                .into_iter()
                .map(|p| {
                    let mut s = state.to_vec();
                    let mut l = q.as_ref().clone();
                    l.insert(p, q[p].clone());
                    if ch.delivery == Delivery::Reorder {
                        l.sort();
                    }
                    s[slot] = Value::list(l);
                    Outcome::Next {
                        state: s,
                        events: vec![],
                        progress: false,
                    }
                })
                .collect()
        }
        UnitKind::Crash => {
            let (a, c) = unit.owner.expect("crash belongs to a copy");
            let actor = &m.actors[a as usize];
            let mut s = state.to_vec();
            s[actor.slot(c, actor.crashed.expect("crash needs a crashed flag"))] =
                Value::Bool(true);
            vec![Outcome::Next {
                state: s,
                events: vec![],
                progress: false,
            }]
        }
        UnitKind::Restart { reset } => {
            let (a, c) = unit.owner.expect("restart belongs to a copy");
            let actor = &m.actors[a as usize];
            let mut s = state.to_vec();
            s[actor.slot(c, actor.crashed.expect("restart needs a crashed flag"))] =
                Value::Bool(false);
            if let (Some(pc), Some(p)) = (actor.pc, &actor.process) {
                s[actor.slot(c, pc)] = Value::Int(p.entry as i64);
            }
            clear_frame(m, &mut s, a, c);
            for t in &actor.timers {
                s[actor.slot(c, *t)] = Value::None;
            }
            let mut states = vec![s];
            for &var in reset {
                let choices = match initial_values(m, state, a, c, var) {
                    Ok(v) => v,
                    Err(e) => return vec![Outcome::Error(e)],
                };
                let mut next = Vec::new();
                for st in &states {
                    for v in &choices {
                        let mut st2 = st.clone();
                        st2[actor.slot(c, var)] = v.clone();
                        next.push(st2);
                    }
                }
                states = next;
            }
            states
                .into_iter()
                .map(|s| Outcome::Next {
                    state: s,
                    events: vec![],
                    progress: false,
                })
                .collect()
        }
        UnitKind::Tick => {
            let mut s = state.to_vec();
            let mut any = false;
            for actor in &m.actors {
                for c in 0..actor.copies {
                    for t in &actor.timers {
                        let slot = actor.slot(c, *t);
                        if let Value::Int(v) = s[slot] {
                            if v > 0 {
                                s[slot] = Value::Int(v - 1);
                                any = true;
                            }
                        }
                    }
                }
            }
            if any {
                vec![Outcome::Next {
                    state: s,
                    events: vec![],
                    progress: false,
                }]
            } else {
                vec![]
            }
        }
    };
    if m.monitors.is_empty() {
        return raw;
    }
    raw.into_iter().map(|o| run_monitors(m, state, o)).collect()
}

/// The possible initial values of a copy's variable (for restarts and pools).
fn initial_values(m: &Model, state: &[Value], a: u32, c: u32, var: u32) -> R<Vec<Value>> {
    let actor = &m.actors[a as usize];
    let v = &actor.vars[var as usize];
    let env = Env {
        me: Some((a, c)),
        ..Env::new(m, state)
    };
    let mut frame = Vec::new();
    match &v.init {
        Init::Value(e) => {
            let x = eval(&env, e, &mut frame)?;
            Ok(vec![v.ty.coerce(x, &key_fn(m))])
        }
        Init::Any => {
            v.ty.values()
                .map_err(|e| EvalError::new(Span::default(), e))
        }
        Init::AnyOf(e) => {
            let x = eval(&env, e, &mut frame)?;
            elements(&env, &x, e.span)
        }
    }
}

fn clear_frame(m: &Model, s: &mut [Value], a: u32, c: u32) {
    if let Some((base, n)) = m.actors[a as usize].frame {
        for l in 0..n {
            s[(base + c * n + l) as usize] = Value::None;
        }
    }
}

/// Positions of distinct messages (removing any copy of an equal message gives
/// the same result on a reordering channel).
fn distinct_positions(q: &[Value]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (i, v) in q.iter().enumerate() {
        if !out.iter().any(|&j| q[j] == *v) {
            out.push(i);
        }
    }
    out
}

fn process_step(m: &Model, state: &[Value], unit: &Unit) -> Vec<Outcome> {
    let (a, c) = unit.owner.expect("a process belongs to a copy");
    let actor = &m.actors[a as usize];
    let p = actor
        .process
        .as_ref()
        .expect("a process unit has a process");
    let pc_slot = actor.slot(c, actor.pc.expect("a process has a pc"));
    let Value::Int(pc) = state[pc_slot] else {
        return vec![];
    };
    if pc < 0 {
        return vec![];
    }
    let pc = pc as usize;
    let prog = &m.programs[p.prog as usize];
    let mut frame = vec![Value::None; prog.frame];
    if let Some((base, n)) = actor.frame {
        for l in 0..n {
            frame[l as usize] = state[(base + c * n + l) as usize].clone();
        }
    }
    let name = p.label_at.get(&pc).copied().unwrap_or(0);
    let events = vec![Event::Step {
        who: Some((a, c)),
        name,
    }];
    let mut r = Run {
        m,
        start: state,
        me: Some((a, c)),
        prog,
        out: vec![],
        progress: p.progress.contains(&pc),
        process: true,
        events: &[],
    };
    r.exec(
        pc,
        Work {
            state: Cow::Borrowed(state),
            frame,
            events,
        },
    );
    r.out
}

fn run_monitors(m: &Model, start: &[Value], o: Outcome) -> Outcome {
    let Outcome::Next {
        mut state,
        events,
        progress,
    } = o
    else {
        return o;
    };
    for mon in &m.monitors {
        for h in &mon.handlers {
            // A `[condition]` handler runs at most once a step, not once per event.
            let watched = match h.event {
                EventPat::State(_) => &events[..events.len().min(1)],
                _ => &events[..],
            };
            for ev in watched {
                let prog = &m.programs[h.prog as usize];
                let mut frame = vec![Value::None; prog.frame];
                let matched = {
                    let env = Env {
                        prev: start,
                        events: &events,
                        ..Env::new(m, &state)
                    };
                    match eval::match_event(&env, &h.event, ev, &mut frame) {
                        Ok(b) => b,
                        Err(e) => return Outcome::Error(e),
                    }
                };
                if !matched {
                    continue;
                }
                let mut r = Run {
                    m,
                    start,
                    me: None,
                    prog,
                    out: vec![],
                    progress: false,
                    process: false,
                    events: &events,
                };
                r.exec(
                    0,
                    Work {
                        state: Cow::Owned(state.clone()),
                        frame,
                        events: vec![],
                    },
                );
                match r.out.into_iter().next() {
                    Some(Outcome::Next { state: s, .. }) => state = s,
                    Some(other) => return other,
                    None => {}
                }
            }
        }
    }
    Outcome::Next {
        state,
        events,
        progress,
    }
}

impl Run<'_> {
    fn error(&mut self, e: EvalError) {
        if e.int_bound {
            self.out.push(Outcome::IntBound);
        } else {
            self.out.push(Outcome::Error(e));
        }
    }

    fn finish(&mut self, w: Work<'_>) {
        self.out.push(Outcome::Next {
            state: w.state.into_owned(),
            events: w.events,
            progress: self.progress,
        });
    }

    /// Runs instructions from `pc`, forking at every `pick`.
    fn exec(&mut self, mut pc: usize, mut w: Work<'_>) {
        // Every loop inside a step is a bounded `for`, and every process loop
        // ends a step, so this always finishes.
        loop {
            let ins = &self.prog.code[pc];
            let span = ins.span;
            match &ins.i {
                I::Assign { target, op, value } => {
                    let res = self.assign(&mut w, target, *op, value);
                    if let Err(e) = res {
                        return self.error(e);
                    }
                    pc += 1;
                }
                I::Let(l, e) => {
                    let v = { eval(&env(self, &w.state), e, &mut w.frame) };
                    match v {
                        Ok(v) => set_local(&mut w.frame, *l, v),
                        Err(e) => return self.error(e),
                    }
                    pc += 1;
                }
                I::LetTuple(ls, e) => {
                    let v = { eval(&env(self, &w.state), e, &mut w.frame) };
                    match v {
                        Ok(Value::Tuple(t)) if t.len() == ls.len() => {
                            for (l, x) in ls.iter().zip(t.iter()) {
                                set_local(&mut w.frame, *l, x.clone());
                            }
                        }
                        Ok(v) => {
                            let shown = self.m.show(&v);
                            return self.error(EvalError::new(
                                span,
                                format!("expected a tuple of {} values, got {shown}", ls.len()),
                            ));
                        }
                        Err(e) => return self.error(e),
                    }
                    pc += 1;
                }
                I::When(c) => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, c, &mut w.frame).and_then(|v| as_bool(&en, &v, c.span))
                    };
                    match r {
                        Ok(true) => pc += 1,
                        Ok(false) => return,
                        Err(e) => return self.error(e),
                    }
                }
                I::Pick(l, d) => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, d, &mut w.frame).and_then(|v| elements(&en, &v, d.span))
                    };
                    let vals = match r {
                        Ok(v) => v,
                        Err(e) => return self.error(e),
                    };
                    // The last choice reuses `w`; the others work on copies.
                    let mut vals = vals.into_iter().peekable();
                    while let Some(v) = vals.next() {
                        let mut w2 = if vals.peek().is_none() {
                            std::mem::replace(
                                &mut w,
                                Work {
                                    state: Cow::Borrowed(&[]),
                                    frame: vec![],
                                    events: vec![],
                                },
                            )
                        } else {
                            Work {
                                state: w.state.clone(),
                                frame: w.frame.clone(),
                                events: w.events.clone(),
                            }
                        };
                        set_local(&mut w2.frame, *l, v);
                        self.exec(pc + 1, w2);
                    }
                    return;
                }
                I::JumpIfNot(c, t) => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, c, &mut w.frame).and_then(|v| as_bool(&en, &v, c.span))
                    };
                    match r {
                        Ok(true) => pc += 1,
                        Ok(false) => pc = *t,
                        Err(e) => return self.error(e),
                    }
                }
                I::Jump(t) => pc = *t,
                I::Match {
                    value,
                    pat,
                    otherwise,
                } => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, value, &mut w.frame)
                            .and_then(|v| eval::match_pat(&en, pat, &v, &mut w.frame))
                    };
                    match r {
                        Ok(true) => pc += 1,
                        Ok(false) => pc = *otherwise,
                        Err(e) => return self.error(e),
                    }
                }
                I::ForInit(iter, d) => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, d, &mut w.frame).and_then(|v| elements(&en, &v, d.span))
                    };
                    match r {
                        Ok(v) => set_local(&mut w.frame, *iter, Value::list(v)),
                        Err(e) => return self.error(e),
                    }
                    pc += 1;
                }
                I::ForNext { iter, vars, exit } => {
                    let rest = match w.frame.get(*iter as usize) {
                        Some(Value::List(l)) => l.clone(),
                        _ => Arc::new(vec![]),
                    };
                    if rest.is_empty() {
                        pc = *exit;
                        continue;
                    }
                    let first = rest[0].clone();
                    set_local(&mut w.frame, *iter, Value::list(rest[1..].to_vec()));
                    if vars.len() == 1 {
                        set_local(&mut w.frame, vars[0], first);
                    } else {
                        match first {
                            Value::Tuple(t) if t.len() == vars.len() => {
                                for (l, x) in vars.iter().zip(t.iter()) {
                                    set_local(&mut w.frame, *l, x.clone());
                                }
                            }
                            v => {
                                let shown = self.m.show(&v);
                                return self.error(EvalError::new(
                                    span,
                                    format!(
                                        "expected a tuple of {} values, got {shown}",
                                        vars.len()
                                    ),
                                ));
                            }
                        }
                    }
                    pc += 1;
                }
                I::Then { next, clear } => {
                    let (a, c) = self.me.expect("then runs in a process");
                    let actor = &self.m.actors[a as usize];
                    w.state.to_mut()[actor.slot(c, actor.pc.expect("pc"))] =
                        Value::Int(*next as i64);
                    for l in clear {
                        set_local(&mut w.frame, *l, Value::None);
                    }
                    if let Some((base, n)) = actor.frame {
                        for l in 0..n {
                            w.state.to_mut()[(base + c * n + l) as usize] =
                                w.frame.get(l as usize).cloned().unwrap_or(Value::None);
                        }
                    }
                    return self.finish(w);
                }
                I::Stop | I::End => {
                    if self.process {
                        let (a, c) = self.me.expect("a process runs in a copy");
                        if let Err(e) = self.end_process(&mut w, a, c) {
                            return self.error(e);
                        }
                    }
                    return self.finish(w);
                }
                I::Fail(msg) => {
                    return self.error(EvalError::new(span, msg.clone()));
                }
                I::Assert(c, msg) => {
                    let r = {
                        let en = env(self, &w.state);
                        eval(&en, c, &mut w.frame).and_then(|v| as_bool(&en, &v, c.span))
                    };
                    match r {
                        Ok(true) => pc += 1,
                        Ok(false) => return self.error(EvalError::new(span, msg.clone())),
                        Err(e) => return self.error(e),
                    }
                }
                I::Send {
                    chan,
                    msg,
                    broadcast,
                } => match self.send(&mut w, chan, msg, *broadcast, span) {
                    Ok(true) => pc += 1,
                    Ok(false) => return,
                    Err(e) => return self.error(e),
                },
                I::Receive { chan, pat } => {
                    let r = self.receive(&w, chan, pat, span);
                    let choices = match r {
                        Ok(c) => c,
                        Err(e) => return self.error(e),
                    };
                    for (w2, ok) in choices.into_iter().map(|c| (c, true)) {
                        if ok {
                            self.exec(pc + 1, w2);
                        }
                    }
                    return;
                }
                I::Spawn { actor, args } => match self.spawn(&mut w, *actor, args, span) {
                    Ok(true) => pc += 1,
                    Ok(false) => return,
                    Err(e) => return self.error(e),
                },
                I::StartTimer { target, duration } => {
                    let d = {
                        let en = env(self, &w.state);
                        eval(&en, duration, &mut w.frame)
                            .and_then(|v| as_int(&en, &v, duration.span))
                    };
                    let res = match d {
                        Ok(d) => {
                            let value = E::new(K::Lit(Value::Int(d)), duration.span);
                            self.assign(&mut w, target, AssignOp::Set, &value)
                        }
                        Err(e) => Err(e),
                    };
                    if let Err(e) = res {
                        return self.error(e);
                    }
                    pc += 1;
                }
            }
        }
    }

    /// A process finished: mark it done, or return a pool copy to its pool.
    fn end_process(&self, w: &mut Work, a: u32, c: u32) -> R<()> {
        let actor = &self.m.actors[a as usize];
        let pc = actor.slot(c, actor.pc.expect("pc"));
        clear_frame(self.m, w.state.to_mut(), a, c);
        w.frame.iter_mut().for_each(|v| *v = Value::None);
        if let Some(alive) = actor.alive {
            w.state.to_mut()[actor.slot(c, alive)] = Value::Bool(false);
            w.state.to_mut()[pc] = Value::Int(actor.process.as_ref().map_or(0, |p| p.entry as i64));
            for var in 0..actor.vars.len() as u32 {
                let vals = initial_values(self.m, &w.state, a, c, var)?;
                w.state.to_mut()[actor.slot(c, var)] =
                    vals.into_iter().next().unwrap_or(Value::None);
            }
        } else {
            w.state.to_mut()[pc] = Value::Int(-1);
        }
        Ok(())
    }

    /// Finds the slot and type a target's root refers to.
    fn root(&self, w: &mut Work, root: &Root, span: Span) -> R<Option<(usize, String)>> {
        Ok(match root {
            Root::Global(s) => Some((*s as usize, self.m.slots[*s as usize].name.clone())),
            Root::Own { actor, var } => {
                let (_, c) = self
                    .me
                    .ok_or_else(|| EvalError::new(span, "no actor is taking this step"))?;
                let a = &self.m.actors[*actor as usize];
                let slot = a.slot(c, *var);
                Some((
                    slot,
                    self.m.syms.name(a.vars[*var as usize].name).to_string(),
                ))
            }
            Root::Local(_) => None,
            Root::ActorVar(e, f) => {
                let v = { eval(&env(self, &w.state), e, &mut w.frame)? };
                let Value::Actor(a, c) = v else {
                    let shown = self.m.show(&v);
                    return Err(EvalError::new(
                        span,
                        format!("expected an actor copy, got {shown}"),
                    ));
                };
                let actor = &self.m.actors[a as usize];
                let Some(&var) = actor.var_index.get(f) else {
                    return Err(EvalError::new(
                        span,
                        format!(
                            "`{}` has no variable `{}`",
                            actor.name,
                            self.m.syms.name(*f)
                        ),
                    ));
                };
                let slot = actor.slot(c, var);
                Some((slot, self.m.slots[slot].name.clone()))
            }
        })
    }

    fn assign(&self, w: &mut Work, target: &LVal, op: AssignOp, value: &E) -> R<()> {
        let span = target.span;
        let Some((slot, name)) = self.root(w, &target.root, span)? else {
            return Err(EvalError::new(span, "only variables can be assigned"));
        };
        // Keys along the path are evaluated before anything changes.
        let mut keys = Vec::with_capacity(target.path.len());
        for p in &target.path {
            keys.push(match p {
                PathStep::Index(e) => Some(eval(&env(self, &w.state), e, &mut w.frame)?),
                PathStep::Field(_) => None,
            });
        }
        let mut v = eval(&env(self, &w.state), value, &mut w.frame)?;
        let mut ty: &Ty = &self.m.slots[slot].ty;
        let mut shown_name = name;
        for (p, k) in target.path.iter().zip(&keys) {
            ty = match (ty, p) {
                (Ty::Optional(t), _) => t,
                _ => ty,
            };
            match (p, k) {
                (PathStep::Index(_), Some(k)) => {
                    shown_name = format!("{shown_name}[{}]", self.m.show(k));
                    ty = match ty {
                        Ty::Map(_, t) | Ty::List(t, _) => t,
                        Ty::Tuple(ts) => match k {
                            Value::Int(i) if *i >= 0 && (*i as usize) < ts.len() => {
                                &ts[*i as usize]
                            }
                            _ => {
                                return Err(EvalError::new(
                                    span,
                                    format!(
                                        "position {} is outside a tuple of length {}",
                                        self.m.show(k),
                                        ts.len()
                                    ),
                                ))
                            }
                        },
                        _ => ty,
                    };
                }
                (PathStep::Field(f), _) => {
                    let fname = self.m.syms.name(*f);
                    ty = match ty {
                        Ty::Record(fs) => match fs.iter().find(|(s, _)| s == f) {
                            Some((_, t)) => t,
                            None => {
                                return Err(EvalError::new(
                                    span,
                                    format!("`{shown_name}` has no field `{fname}`"),
                                ))
                            }
                        },
                        _ => ty,
                    };
                    shown_name = format!("{shown_name}.{fname}");
                }
                _ => {}
            }
        }
        if op != AssignOp::Set {
            let cur = {
                let mut cur = w.state[slot].clone();
                let en = env(self, &w.state);
                for (p, k) in target.path.iter().zip(&keys) {
                    cur = match (p, k) {
                        (PathStep::Index(_), Some(k)) => eval::index(&en, &cur, k, span)?,
                        (PathStep::Field(f), _) => eval::field(&en, &cur, *f, span)?,
                        _ => cur,
                    };
                }
                cur
            };
            let en = env(self, &w.state);
            let a = as_int(&en, &cur, span)?;
            let b = as_int(&en, &v, value.span)?;
            let r = if op == AssignOp::Add {
                a.checked_add(b)
            } else {
                a.checked_sub(b)
            };
            v = Value::Int(r.ok_or_else(|| EvalError::new(span, "the number is too large"))?);
        }
        let v = ty.coerce(v, &key_fn(self.m));
        if let Err(misfit) = ty.check(&v, self.m.settings.int_bound) {
            return Err(EvalError {
                message: format!(
                    "`{shown_name}` would become {}; its type is {}",
                    self.m.show(&v),
                    ty.show(self.m)
                ),
                span,
                int_bound: misfit == Misfit::IntBound,
            });
        }
        let mut place = &mut w.state.to_mut()[slot];
        for (p, k) in target.path.iter().zip(&keys) {
            place = match (p, k, place) {
                (PathStep::Index(_), Some(k), Value::Map(m)) => {
                    let m = Arc::make_mut(m);
                    let key = if m.contains_key(k) {
                        k.clone()
                    } else {
                        match k {
                            Value::Actor(a, c) => match key_fn(self.m)(*a, *c) {
                                Some(key) if m.contains_key(&key) => key,
                                _ => {
                                    return Err(EvalError::new(
                                        span,
                                        format!("{} is not a key of this map", self.m.show(k)),
                                    ))
                                }
                            },
                            _ => {
                                return Err(EvalError::new(
                                    span,
                                    format!("{} is not a key of this map", self.m.show(k)),
                                ))
                            }
                        }
                    };
                    m.get_mut(&key).expect("key checked above")
                }
                (PathStep::Index(_), Some(k), Value::List(l))
                | (PathStep::Index(_), Some(k), Value::Tuple(l)) => {
                    let n = match k {
                        Value::Int(n) => *n,
                        _ => {
                            return Err(EvalError::new(
                                span,
                                format!("a list position must be a number, not {}", self.m.show(k)),
                            ))
                        }
                    };
                    if n < 0 || n as usize >= l.len() {
                        return Err(EvalError::new(
                            span,
                            format!("position {n} is outside a list of length {}", l.len()),
                        ));
                    }
                    &mut Arc::make_mut(l)[n as usize]
                }
                (PathStep::Field(f), _, Value::Record(fs)) => {
                    let fs = Arc::make_mut(fs);
                    match fs.iter_mut().find(|(s, _)| s == f) {
                        Some((_, x)) => x,
                        None => {
                            return Err(EvalError::new(
                                span,
                                format!("no field `{}`", self.m.syms.name(*f)),
                            ))
                        }
                    }
                }
                (_, _, other) => {
                    let shown = self.m.show(other);
                    return Err(EvalError::new(
                        span,
                        format!("{shown} cannot be updated this way"),
                    ));
                }
            };
        }
        *place = v;
        Ok(())
    }

    /// The channel instance (slot) a reference names.
    fn chan_slot(&self, w: &mut Work, c: &ChanRef, span: Span) -> R<usize> {
        let ch = &self.m.channels[c.chan as usize];
        let inst = match (&c.index, ch.per) {
            (None, _) => 0,
            (Some(e), Some(a)) => {
                let v = { eval(&env(self, &w.state), e, &mut w.frame)? };
                match eval::actor_index(&env(self, &w.state), a, &v, span)? {
                    Value::Actor(_, c) => c,
                    _ => unreachable!("actor_index returns a copy"),
                }
            }
            (Some(_), None) => 0,
        };
        Ok((ch.base + inst) as usize)
    }

    fn send(&self, w: &mut Work, c: &ChanRef, msg: &E, broadcast: bool, span: Span) -> R<bool> {
        let ch = &self.m.channels[c.chan as usize];
        let v = { eval(&env(self, &w.state), msg, &mut w.frame)? };
        let v = ch.msg_ty.coerce(v, &key_fn(self.m));
        if let Err(misfit) = ch.msg_ty.check(&v, self.m.settings.int_bound) {
            return Err(EvalError {
                message: format!(
                    "{} is not a message of `{}`, whose type is {}",
                    self.m.show(&v),
                    ch.name,
                    ch.msg_ty.show(self.m)
                ),
                span,
                int_bound: misfit == Misfit::IntBound,
            });
        }
        let slots: Vec<usize> = if broadcast {
            (0..ch.instances).map(|i| (ch.base + i) as usize).collect()
        } else {
            vec![self.chan_slot(w, c, span)?]
        };
        let full = slots
            .iter()
            .any(|s| matches!(&w.state[*s], Value::List(q) if q.len() >= ch.capacity));
        if full && !ch.drop_when_full {
            return Ok(false);
        }
        for s in slots {
            if let Value::List(q) = &mut w.state.to_mut()[s] {
                if q.len() >= ch.capacity {
                    continue;
                }
                let q = Arc::make_mut(q);
                q.push(v.clone());
                if ch.delivery == Delivery::Reorder {
                    q.sort();
                }
            }
        }
        w.events.push(Event::Send {
            who: self.me,
            msg: v,
        });
        Ok(true)
    }

    fn receive<'w>(&self, w: &Work<'w>, c: &ChanRef, pat: &Pat, span: Span) -> R<Vec<Work<'w>>> {
        let ch = &self.m.channels[c.chan as usize];
        let mut probe = Work {
            state: Cow::Borrowed(&w.state),
            frame: w.frame.clone(),
            events: vec![],
        };
        let slot = self.chan_slot(&mut probe, c, span)?;
        let Value::List(q) = &w.state[slot] else {
            return Ok(vec![]);
        };
        let positions = match ch.delivery {
            Delivery::Fifo => (!q.is_empty()).then_some(0).into_iter().collect(),
            Delivery::Reorder => distinct_positions(q),
        };
        let mut out = Vec::new();
        for p in positions {
            let mut frame = w.frame.clone();
            let ok = {
                let en = env(self, &w.state);
                eval::match_pat(&en, pat, &q[p], &mut frame)?
            };
            if !ok {
                continue;
            }
            let mut state = w.state.to_vec();
            let mut l = q.as_ref().clone();
            let msg = l.remove(p);
            state[slot] = Value::list(l);
            let state = Cow::Owned(state);
            let mut events = w.events.clone();
            events.push(Event::Receive { who: self.me, msg });
            out.push(Work {
                state,
                frame,
                events,
            });
        }
        Ok(out)
    }

    fn spawn(&self, w: &mut Work, a: u32, args: &[(u32, E)], span: Span) -> R<bool> {
        let actor = &self.m.actors[a as usize];
        let alive = actor.alive.expect("spawn needs a pool");
        let Some(c) =
            (0..actor.copies).find(|&c| w.state[actor.slot(c, alive)] == Value::Bool(false))
        else {
            return Ok(false);
        };
        let mut vals = Vec::new();
        for (var, e) in args {
            let v = { eval(&env(self, &w.state), e, &mut w.frame)? };
            let ty = &actor.vars[*var as usize].ty;
            let v = ty.coerce(v, &key_fn(self.m));
            if let Err(misfit) = ty.check(&v, self.m.settings.int_bound) {
                return Err(EvalError {
                    message: format!(
                        "`{}` of a new `{}` would be {}; its type is {}",
                        self.m.syms.name(actor.vars[*var as usize].name),
                        actor.name,
                        self.m.show(&v),
                        ty.show(self.m)
                    ),
                    span,
                    int_bound: misfit == Misfit::IntBound,
                });
            }
            vals.push((*var, v));
        }
        w.state.to_mut()[actor.slot(c, alive)] = Value::Bool(true);
        for (var, v) in vals {
            w.state.to_mut()[actor.slot(c, var)] = v;
        }
        Ok(true)
    }
}
