//! What each part of a model waits for in a state where no step is possible.
//!
//! Every sentence says where a step stops now, and what the values it looks at
//! are. It does not say that the step is possible once they change.

use crate::eval::{self, as_bool, eval, Env};
use crate::exec::{halts, Halt};
use crate::explore::TraceStep;
use crate::ir::*;
use crate::report::show_slot;
use crate::value::{Sym, Value};
use qedo_core::ast::BinaryOp;
use qedo_core::Span;

/// At most this many lines are shown.
const LINES: usize = 10;
/// At most this many conditions or values are shown in a line.
const FEW: usize = 3;
/// Longer conditions and values are cut or left out.
const LONG: usize = 80;
/// Definitions inside definitions are read this far. One can call itself.
const DEEP: u32 = 5;

const MESSAGE: &str = "for a message";
/// After a value that the step has changed before it stops.
const THEN: &str = " by then, in the same step";

/// A line for each action, handler and process that cannot take a step in the
/// last state of `run`.
pub fn waiting(m: &Model, run: &[TraceStep]) -> Vec<String> {
    let Some(last) = run.last() else {
        return vec![];
    };
    let state = &last.state;
    let mut out: Vec<String> = Vec::new();
    for (u, unit) in m.units.iter().enumerate() {
        let prog = match unit.kind {
            UnitKind::Program { prog, .. } => prog,
            UnitKind::Process => match process(m, unit) {
                Some(p) => p.prog,
                None => continue,
            },
            _ => continue,
        };
        let crashed = unit.owner.filter(|&(a, c)| {
            let actor = &m.actors[a as usize];
            let crashed = actor.crashed.map(|off| &state[actor.slot(c, off)]);
            crashed == Some(&Value::Bool(true))
        });
        let line = match crashed {
            Some((a, c)) => Some(format!("{} has crashed", m.actor_copy_name(a, c))),
            None => {
                let of = Of {
                    m,
                    run,
                    unit,
                    prog: &m.programs[prog as usize],
                };
                of.line(&halts(m, state, u))
            }
        };
        out.extend(line.filter(|line| !out.contains(line)));
    }
    let more = out.len().saturating_sub(LINES);
    // One more line takes no more room than this note.
    if more > 1 {
        out.truncate(LINES);
        out.push(format!("and {more} more"));
    }
    out
}

fn process<'m>(m: &'m Model, unit: &Unit) -> Option<&'m Process> {
    m.actors[unit.owner?.0 as usize].process.as_ref()
}

/// One action, handler or process.
struct Of<'a> {
    m: &'a Model,
    run: &'a [TraceStep],
    unit: &'a Unit,
    prog: &'a Program,
}

/// A part of the state that a condition looks at.
struct Look {
    slot: usize,
    path: Vec<Part>,
    text: String,
}

enum Part {
    Index(Value),
    Field(Sym),
}

impl Of<'_> {
    fn state(&self) -> &[Value] {
        &self.run[self.run.len() - 1].state
    }

    fn line(&self, halts: &[Halt]) -> Option<String> {
        let mut places: Vec<&Halt> = Vec::new();
        for halt in halts {
            if places.iter().all(|h| h.at != halt.at) {
                places.push(halt);
            }
        }
        if let [halt] = halts {
            return Some(self.halt(halt));
        }
        // The choices of a step differ in their values.
        let whats = places.iter().take(FEW).map(|halt| {
            let what = self.what(halt.at);
            match halt.state == self.state() {
                true => what,
                false => format!("{what} after changes of its own"),
            }
        });
        let mut whats: Vec<String> = whats.collect();
        if places.len() > FEW {
            whats.push("something else".into());
        }
        // Without its line, a condition can read like another one.
        let mut seen = Vec::new();
        whats.retain(|w| {
            !seen.contains(w) && {
                seen.push(w.clone());
                true
            }
        });
        let what = list(&whats, "or")?;
        Some(format!("{} waits {what}", self.name()))
    }

    /// `Phil[1].Take`, or `Phil[1] at eat` for a process.
    fn name(&self) -> String {
        let place = || {
            let (a, c) = self.unit.owner?;
            let p = process(self.m, self.unit)?;
            let actor = &self.m.actors[a as usize];
            let Value::Int(at) = self.state()[actor.slot(c, actor.pc?)] else {
                return None;
            };
            let label = p.label_at.get(&usize::try_from(at).ok()?)?;
            let copy = self.m.actor_copy_name(a, c);
            Some(format!("{copy} at {}", self.m.syms.name(*label)))
        };
        match self.unit.kind {
            UnitKind::Process => place(),
            _ => None,
        }
        .unwrap_or_else(|| self.unit.name.clone())
    }

    /// What a step waits for at this instruction, whatever the values are.
    fn what(&self, at: usize) -> String {
        let ins = &self.prog.code[at];
        match &ins.i {
            I::When(c) => format!("for {}", self.quote(c.span)),
            I::Pick(_, of, _) => format!("for a value in {}", self.quote(of.span)),
            I::Receive { .. } => match self.unit.kind {
                UnitKind::Process => format!("to {}", self.quote(ins.span)),
                _ => MESSAGE.into(),
            },
            I::Send { .. } => format!("to {}", self.quote(ins.span)),
            I::Spawn { actor, .. } => {
                format!("for a free copy of {}", self.m.actors[*actor as usize].name)
            }
            _ => unreachable!("a step only stops where it needs something"),
        }
    }

    /// The line for a step that stops in one place, with one set of values.
    fn halt(&self, halt: &Halt) -> String {
        let (what, why, empty) = self.explain(halt);
        let mut name = self.name();
        if let (UnitKind::Program { .. }, I::Receive { .. }, Some((a, c)), true) = (
            &self.unit.kind,
            &self.prog.code[halt.at].i,
            self.unit.owner,
            empty,
        ) {
            // The same for all its handlers.
            name = self.m.actor_copy_name(a, c);
        }
        match why.is_empty() {
            true => format!("{name} waits {what}"),
            false => format!("{name} waits {what}, but {why}"),
        }
    }

    /// What the step waits for, what is there instead, and whether that is an
    /// empty queue.
    fn explain(&self, halt: &Halt) -> (String, String, bool) {
        let env = Env {
            me: self.unit.owner,
            ..Env::new(self.m, &halt.state)
        };
        let mut frame = halt.frame.clone();
        let mut looks = Looks {
            env: &env,
            names: &self.prog.names,
            slots: vec![],
            locals: vec![],
        };
        let what = self.what(halt.at);
        let changed = |slot: usize| halt.state[slot] != self.state()[slot];
        let then = |changed: bool| if changed { THEN } else { "" };
        match &self.prog.code[halt.at].i {
            I::When(c) => {
                let part = first_false(&env, c, &mut frame);
                looks.find(part, &mut frame, true);
                let what = format!("for {}", self.quote(part.span));
                (what, self.values(&looks, &halt.state), false)
            }
            I::Pick(_, of, _) => {
                looks.find(of, &mut frame, true);
                (what, self.values(&looks, &halt.state), false)
            }
            I::Receive { chan, .. } => {
                let Some(slot) = self.queue(&env, chan, &mut frame) else {
                    return (what, String::new(), false);
                };
                let name = &self.m.slots[slot].name;
                let Value::List(q) = &halt.state[slot] else {
                    unreachable!("a queue is a list")
                };
                let fifo = self.m.channels[chan.chan as usize].delivery == Delivery::Fifo;
                let why = match q.first() {
                    None => format!("{name} is empty"),
                    Some(next) if fifo => {
                        let next = self.m.show(next);
                        match next.chars().count() > LONG {
                            true => format!("the next one in {name} does not fit"),
                            false => format!("the next one in {name} is `{next}`"),
                        }
                    }
                    Some(_) => format!("none of those in {name} fits"),
                };
                (what, why + then(changed(slot)), q.is_empty())
            }
            I::Send {
                chan, broadcast, ..
            } => {
                let ch = &self.m.channels[chan.chan as usize];
                let slots = match broadcast {
                    true => ch.base as usize..(ch.base + ch.instances) as usize,
                    false => match self.queue(&env, chan, &mut frame) {
                        Some(slot) => slot..slot + 1,
                        None => return (what, String::new(), false),
                    },
                };
                let full = |slot: &usize| matches!(&halt.state[*slot], Value::List(q) if q.len() >= ch.capacity);
                // One that was full before says more.
                let slot = slots.filter(full).min_by_key(|&slot| changed(slot));
                let why = slot.map(|slot| {
                    let name = &self.m.slots[slot].name;
                    format!("{name} is full{}", then(changed(slot)))
                });
                (what, why.unwrap_or_default(), false)
            }
            I::Spawn { actor, .. } => {
                let actor = &self.m.actors[*actor as usize];
                let taken = |off| (0..actor.copies).any(|c| changed(actor.slot(c, off)));
                let why = match actor.alive.is_some_and(taken) {
                    true => format!("none is left{THEN}"),
                    false => String::new(),
                };
                (what, why, false)
            }
            _ => (what, String::new(), false),
        }
    }

    /// The slot of a channel that a step names.
    fn queue(&self, env: &Env, chan: &ChanRef, frame: &mut Vec<Value>) -> Option<usize> {
        eval::queue_slot(env, chan.chan, chan.index.as_ref(), frame).ok()
    }

    /// The text of a condition and where it stands.
    fn quote(&self, span: Span) -> String {
        match self.m.sources.read(span) {
            Some((text, Some(place))) => format!("`{}` ({place})", short(text)),
            Some((text, None)) => format!("`{}`", short(text)),
            None => "a condition".into(),
        }
    }

    /// `x = 2 since step 3 (Up)` for each value that was looked at.
    fn values(&self, looks: &Looks, now: &[Value]) -> String {
        let slots = looks.slots.iter().filter_map(|look| self.value(look, now));
        let mut all: Vec<String> = slots.chain(looks.locals.iter().cloned()).collect();
        if all.len() > FEW {
            all.truncate(FEW);
            all.push("more".into());
        }
        list(&all, "and").unwrap_or_default()
    }

    fn value(&self, look: &Look, now: &[Value]) -> Option<String> {
        let read = |state: &[Value]| look.read(self.m, state);
        let value = read(now)?;
        let shown = match look.path.is_empty() {
            // Also for the place of a process.
            true => show_slot(self.m, look.slot, &value),
            false => format!("{} = {}", look.text, self.m.show(&value)),
        };
        let long = shown.chars().count() > LONG;
        if read(self.state()).as_ref() != Some(&value) {
            return Some(match long {
                true => format!("{} changed{THEN}", look.text),
                false => format!("{shown}{THEN}"),
            });
        }
        let changed = (1..self.run.len())
            .rev()
            .find(|&i| read(&self.run[i].state) != read(&self.run[i - 1].state));
        match (changed, long) {
            (Some(i), true) => Some(format!(
                "{} changed last in step {i}{}",
                look.text,
                self.by(i)
            )),
            (Some(i), false) => Some(format!("{shown} since step {i}{}", self.by(i))),
            (None, true) => Some(format!("{} has been the same since the start", look.text)),
            (None, false) => Some(format!("{shown} since the start")),
        }
    }

    /// Who took step `i` of the run.
    fn by(&self, i: usize) -> String {
        let Some(unit) = self.run[i].unit.and_then(|u| self.m.units.get(u as usize)) else {
            return String::new();
        };
        match (&unit.kind, unit.owner) {
            (UnitKind::Program { .. } | UnitKind::Process, Some((a, c))) => {
                format!(" ({})", self.m.actor_copy_name(a, c))
            }
            _ => format!(" ({})", unit.name),
        }
    }
}

impl Look {
    fn read(&self, m: &Model, state: &[Value]) -> Option<Value> {
        let env = Env::new(m, state);
        let mut value = state.get(self.slot)?.clone();
        for part in &self.path {
            let span = Span::default();
            value = match part {
                Part::Index(i) => eval::index(&env, &value, i, span),
                Part::Field(f) => eval::field(&env, &value, *f, span),
            }
            .ok()?;
        }
        Some(value)
    }
}

/// The values that an expression looks at.
struct Looks<'a> {
    env: &'a Env<'a>,
    /// The names of the locals of the step.
    names: &'a [String],
    slots: Vec<Look>,
    /// Such as `amount = 3`.
    locals: Vec<String>,
}

impl Looks<'_> {
    fn add(&mut self, look: Look) {
        let known = |l: &Look| l.slot == look.slot && l.text == look.text;
        if !self.slots.iter().any(known) {
            self.slots.push(look);
        }
    }

    /// Adds what `e` looks at. `own` says that its locals are those of the
    /// step, not of a definition. What a name stands for that goes through a
    /// collection is left out, because it is many values.
    fn find(&mut self, e: &E, frame: &mut Vec<Value>, own: bool) {
        if let Some(look) = self.look(e, frame) {
            self.add(look);
            return self.keys(e, frame, own);
        }
        match &e.k {
            K::Local(l) if own => {
                let (Some(name), Some(v)) = (self.names.get(*l as usize), frame.get(*l as usize))
                else {
                    return;
                };
                let text = format!("{name} = {}", self.env.m.show(v));
                if text.chars().count() <= LONG && !self.locals.contains(&text) {
                    self.locals.push(text);
                }
            }
            K::Field(x, _) | K::Neg(x) | K::Not(x) | K::Expired(x) => self.find(x, frame, own),
            // Only what the step has looked at too: the rest can take long.
            K::Binary(op @ (BinaryOp::And | BinaryOp::Or | BinaryOp::Implies), a, b) => {
                let decides = *op == BinaryOp::Or;
                self.find(a, frame, own);
                if self.is(a, frame) != Some(decides) {
                    self.find(b, frame, own);
                }
            }
            K::Index(a, b) | K::Binary(_, a, b) => {
                self.find(a, frame, own);
                self.find(b, frame, own);
            }
            K::Cond(c, a, b) => {
                self.find(c, frame, own);
                match self.is(c, frame) {
                    Some(true) => self.find(a, frame, own),
                    Some(false) => self.find(b, frame, own),
                    None => {}
                }
            }
            K::Call(id, args) => {
                args.iter().for_each(|a| self.find(a, frame, own));
                let def = &self.env.m.defs[*id as usize];
                let args: Result<Vec<Value>, _> =
                    args.iter().map(|a| eval(self.env, a, frame)).collect();
                let depth = self.env.depth.get();
                if let (Ok(mut inner), true) = (args, depth < DEEP) {
                    inner.resize(def.frame.max(inner.len()), Value::None);
                    self.env.depth.set(depth + 1);
                    self.find(&def.body, &mut inner, false);
                    self.env.depth.set(depth);
                }
            }
            K::Builtin(_, xs) | K::Tuple(xs) | K::List(xs) | K::Set(xs) => {
                xs.iter().for_each(|x| self.find(x, frame, own));
            }
            K::Variant(_, xs) => xs.iter().for_each(|(x, _)| self.find(x, frame, own)),
            K::Record(xs) => xs.iter().for_each(|(_, x, _)| self.find(x, frame, own)),
            K::Comprehension { domain, .. } | K::Quant { domain, .. } | K::Fold { domain, .. } => {
                self.find(domain, frame, own);
            }
            K::IsAt(copy, _) | K::IsDone(copy) => {
                let Ok(Value::Actor(a, c)) = eval(self.env, copy, frame) else {
                    return;
                };
                let actor = &self.env.m.actors[a as usize];
                if let (Some(pc), true) = (actor.pc, eval::alive(self.env.m, self.env.state, a, c))
                {
                    self.slot(actor.slot(c, pc));
                }
                self.find(copy, frame, own);
            }
            _ => {}
        }
    }

    fn is(&self, e: &E, frame: &mut Vec<Value>) -> Option<bool> {
        let v = eval(self.env, e, frame).ok()?;
        as_bool(self.env, &v, e.span).ok()
    }

    fn slot(&mut self, slot: usize) {
        let text = self.env.m.slots[slot].name.clone();
        let path = vec![];
        self.add(Look { slot, path, text });
    }

    /// Adds the variables that choose a part, such as `turn` in `flag[turn]`.
    fn keys(&mut self, e: &E, frame: &mut Vec<Value>, own: bool) {
        match &e.k {
            K::Field(x, _) => self.keys(x, frame, own),
            K::ActorIndex(_, i) if !matches!(i.k, K::Local(_)) => self.find(i, frame, own),
            K::Index(x, i) => {
                self.keys(x, frame, own);
                // The key itself is shown, so its name says little.
                if !matches!(i.k, K::Local(_)) {
                    self.find(i, frame, own);
                }
            }
            _ => {}
        }
    }

    /// The one part of the state that `e` stands for, if it is written so.
    fn look(&self, e: &E, frame: &mut Vec<Value>) -> Option<Look> {
        let m = self.env.m;
        let whole = |slot: usize| Look {
            slot,
            path: vec![],
            text: m.slots[slot].name.clone(),
        };
        match &e.k {
            K::Global(s) => Some(whole(*s as usize)),
            K::Own { actor, var } => {
                let (_, c) = self.env.me?;
                Some(whole(m.actors[*actor as usize].slot(c, *var)))
            }
            K::Field(x, f) => {
                if let Value::Actor(a, c) = eval(self.env, x, frame).ok()? {
                    let actor = &m.actors[a as usize];
                    // Its `id` is no part of the state.
                    let var = actor.var_index.get(f)?;
                    return Some(whole(actor.slot(c, *var)));
                }
                let mut look = self.look(x, frame)?;
                look.text += &format!(".{}", m.syms.name(*f));
                look.path.push(Part::Field(*f));
                Some(look)
            }
            K::Index(x, i) => {
                let i = eval(self.env, i, frame).ok()?;
                let mut look = self.look(x, frame)?;
                look.text += &format!("[{}]", m.show(&i));
                look.path.push(Part::Index(i));
                Some(look)
            }
            _ => None,
        }
    }
}

/// The part of a false condition, joined by `and`, at which the step stops.
/// It does not look at those after it.
fn first_false<'e>(env: &Env, e: &'e E, frame: &mut Vec<Value>) -> &'e E {
    let K::Binary(BinaryOp::And, a, b) = &e.k else {
        return e;
    };
    let v = eval(env, a, frame).and_then(|v| as_bool(env, &v, a.span));
    match v {
        Ok(true) => first_false(env, b, frame),
        _ => first_false(env, a, frame),
    }
}

/// `a, b and c`
fn list(all: &[String], word: &str) -> Option<String> {
    let (last, first) = all.split_last()?;
    Some(match first {
        [] => last.clone(),
        first => format!("{} {word} {last}", first.join(", ")),
    })
}

/// A piece of a model in one line, without comments, and not too long.
fn short(text: &str) -> String {
    let code = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default());
    let words: Vec<&str> = code.flat_map(str::split_whitespace).collect();
    let line = words.join(" ");
    match line.char_indices().nth(LONG) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}
