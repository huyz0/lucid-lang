//! What each part of a model waits for in a state where no step is possible.
//!
//! Every sentence says where a step stops now, and what the values it looks at
//! are. It does not say that the step is possible once they change.

use crate::eval::{as_bool, eval, field, index, queue_slot, Env, R};
use crate::exec::{halts, Halt, Halts};
use crate::explore::TraceStep;
use crate::ir::*;
use crate::reads::{Part, Read, Reads};
use crate::report::show_slot;
use crate::value::Value;
use qedo_core::ast::BinaryOp;
use qedo_core::Span;

/// At most this many lines are shown.
const LINES: usize = 10;
/// At most this many conditions or values are shown in a line.
const FEW: usize = 3;
/// Longer conditions and values are cut or left out.
const LONG: usize = 80;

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

/// What a choice of a step waits for, and what is there instead.
#[derive(Default)]
struct Why {
    what: String,
    /// What it has read, with the values.
    values: Vec<(Read, Value)>,
    /// It has read more than that.
    cut: bool,
    /// About a queue or a pool.
    queue: Option<String>,
    /// That queue is empty. Only asked for a handler, which has no choices
    /// before its message.
    empty: bool,
}

impl Of<'_> {
    fn state(&self) -> &[Value] {
        &self.run[self.run.len() - 1].state
    }

    fn line(&self, halts: &Halts) -> Option<String> {
        let mut places: Vec<usize> = Vec::new();
        for halt in &halts.all {
            if !places.contains(&halt.at) {
                places.push(halt.at);
            }
        }
        if let ([at], false) = (&places[..], halts.more) {
            let mut whys = halts.all.iter().map(|halt| self.explain(halt));
            let first = whys.next()?;
            return Some(self.sentence(*at, whys.fold(first, |a, b| self.common(*at, a, b))));
        }
        let mut whats: Vec<String> = Vec::new();
        for &at in places.iter().take(FEW) {
            let what = self.what(at);
            // Without its line, a condition can read like another one.
            if !whats.contains(&what) {
                whats.push(what);
            }
        }
        if places.len() > FEW {
            whats.push("something else".into());
        }
        let what = list(&whats, "or")?;
        Some(format!("{} waits {what}", self.name()))
    }

    /// What is true for both of two choices of a step.
    fn common(&self, at: usize, mut a: Why, b: Why) -> Why {
        if a.what != b.what {
            a.what = self.what(at);
        }
        if a.queue != b.queue {
            a.queue = None;
        }
        a.values.retain(|v| b.values.contains(v));
        a.cut |= b.cut;
        a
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
        let span = *self.prog.spans.get(at).unwrap_or(&ins.span);
        match &ins.i {
            I::When(c) => format!("for {}", self.quote(c.span)),
            I::Pick(_, of, _) => format!("for a value in {}", self.quote(of.span)),
            I::Receive { .. } => match self.unit.kind {
                UnitKind::Process => format!("to {}", self.quote(span)),
                _ => MESSAGE.into(),
            },
            I::Send { .. } => format!("to {}", self.quote(span)),
            I::Spawn { actor, .. } => {
                format!("for a free copy of {}", self.m.actors[*actor as usize].name)
            }
            _ => unreachable!("a step only stops where it needs something"),
        }
    }

    /// The line for a step that stops in one place.
    fn sentence(&self, at: usize, why: Why) -> String {
        let mut name = self.name();
        if let (UnitKind::Program { .. }, I::Receive { .. }, Some((a, c)), true) = (
            &self.unit.kind,
            &self.prog.code[at].i,
            self.unit.owner,
            why.empty,
        ) {
            // The same for all its handlers.
            name = self.m.actor_copy_name(a, c);
        }
        let what = &why.what;
        match why.queue.clone().or_else(|| self.values(&why)) {
            None => format!("{name} waits {what}"),
            Some(is) => format!("{name} waits {what}, but {is}"),
        }
    }

    fn explain(&self, halt: &Halt) -> Why {
        let ins = &self.prog.code[halt.at];
        let i = &ins.i;
        let reads = match i {
            I::When(e) | I::Pick(_, e, _) => Reads::new(e),
            _ => Reads::default(),
        };
        let env = Env {
            me: self.unit.owner,
            reads: Some(&reads),
            ..Env::new(self.m, &halt.state)
        };
        let mut frame = halt.frame.clone();
        let mut why = Why {
            what: self.what(halt.at),
            ..Why::default()
        };
        let changed = |slot: usize| halt.state[slot] != self.state()[slot];
        let then = |changed: bool| if changed { THEN } else { "" };
        match i {
            I::When(c) => {
                let part = first_false(&env, c, &mut frame);
                let part = part.ok().flatten().unwrap_or(c);
                why.what = format!("for {}", self.quote(part.span));
                self.note(&mut why, &reads, &halt.state);
            }
            I::Pick(_, of, _) => {
                // It has a value, or the step would have failed.
                let _ = eval(&env, of, &mut frame);
                self.note(&mut why, &reads, &halt.state);
            }
            I::Receive { chan, .. } => {
                let Some(slot) = self.queue(&env, chan, &mut frame) else {
                    return why;
                };
                let name = &self.m.slots[slot].name;
                let Value::List(q) = &halt.state[slot] else {
                    unreachable!("a queue is a list")
                };
                let fifo = self.m.channels[chan.chan as usize].delivery == Delivery::Fifo;
                let is = match q.first() {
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
                why.queue = Some(is + then(changed(slot)));
                why.empty = q.is_empty();
                if let (UnitKind::Program { .. }, false) = (&self.unit.kind, why.empty) {
                    // There is a message, so say which one it takes.
                    let span = self.prog.spans.get(halt.at).unwrap_or(&ins.span);
                    why.what = format!("for {}", self.quote(*span));
                }
            }
            I::Send {
                chan, broadcast, ..
            } => {
                let ch = &self.m.channels[chan.chan as usize];
                let slots = match broadcast {
                    true => ch.base as usize..(ch.base + ch.instances) as usize,
                    false => match self.queue(&env, chan, &mut frame) {
                        Some(slot) => slot..slot + 1,
                        None => return why,
                    },
                };
                let full = |slot: &usize| matches!(&halt.state[*slot], Value::List(q) if q.len() >= ch.capacity);
                // One that was full before says more.
                let slot = slots.filter(full).min_by_key(|&slot| changed(slot));
                why.queue = slot.map(|slot| {
                    let name = &self.m.slots[slot].name;
                    format!("{name} is full{}", then(changed(slot)))
                });
            }
            I::Spawn { actor, .. } => {
                let actor = &self.m.actors[*actor as usize];
                let taken = |off| (0..actor.copies).any(|c| changed(actor.slot(c, off)));
                if actor.alive.is_some_and(taken) {
                    why.queue = Some(format!("none is left{THEN}"));
                }
            }
            _ => {}
        }
        why
    }

    /// Adds what was read in this state.
    fn note(&self, why: &mut Why, reads: &Reads, now: &[Value]) {
        let (reads, cut) = reads.take();
        why.cut = cut;
        why.values = reads
            .into_iter()
            .filter_map(|read| {
                let value = match &read {
                    Read::Slot(slot, path) => part(self.m, now, *slot, path)?,
                    Read::Local(_, v) => v.clone(),
                };
                Some((read, value))
            })
            .collect();
    }

    /// The slot of a channel that a step names.
    fn queue(&self, env: &Env, chan: &ChanRef, frame: &mut Vec<Value>) -> Option<usize> {
        queue_slot(env, chan.chan, chan.index.as_ref(), frame).ok()
    }

    /// The text of a condition and where it stands.
    fn quote(&self, span: Span) -> String {
        match self.m.sources.read(span) {
            Some((text, Some(place))) => format!("`{}` ({place})", short(text)),
            Some((text, None)) => format!("`{}`", short(text)),
            None => "a condition".into(),
        }
    }

    /// `x = 2 since step 3 (Up)` for each value.
    fn values(&self, why: &Why) -> Option<String> {
        let all = why.values.iter().filter_map(|(read, v)| match read {
            Read::Slot(slot, path) => Some(self.value(*slot, path, v)),
            Read::Local(l, _) => {
                let text = format!("{} = {}", self.prog.names[*l as usize], self.m.show(v));
                (text.chars().count() <= LONG).then_some(text)
            }
        });
        let mut all: Vec<String> = all.take(FEW + 1).collect();
        if all.len() > FEW || why.cut && !all.is_empty() {
            all.truncate(FEW);
            all.push("more".into());
        }
        list(&all, "and")
    }

    fn value(&self, slot: usize, path: &[Part], value: &Value) -> String {
        let mut name = self.m.slots[slot].name.clone();
        for part in path {
            name += &match part {
                Part::Index(i) => format!("[{}]", self.m.show(i)),
                Part::Field(f) => format!(".{}", self.m.syms.name(*f)),
            };
        }
        let shown = match path.is_empty() {
            // Also for the place of a process.
            true => show_slot(self.m, slot, value),
            false => format!("{name} = {}", self.m.show(value)),
        };
        let long = shown.chars().count() > LONG;
        let alive = self.alive(slot);
        let read = |state: &[Value]| {
            let alive = alive.map(|slot| state[slot].clone());
            (part(self.m, state, slot, path), alive)
        };
        let last = part(self.m, self.state(), slot, path);
        if last.as_ref() != Some(value) {
            return match long {
                true => format!("{name} changed{THEN}"),
                false => format!("{shown}{THEN}"),
            };
        }
        let changed = (1..self.run.len())
            .rev()
            .find(|&i| read(&self.run[i].state) != read(&self.run[i - 1].state));
        match (changed, long) {
            (Some(i), true) => format!("{name} changed last in step {i}{}", self.by(i)),
            (Some(i), false) => format!("{shown} since step {i}{}", self.by(i)),
            (None, true) => format!("{name} has been the same since the start"),
            (None, false) => format!("{shown} since the start"),
        }
    }

    /// The slot that says that the copy with this slot is in use. What a copy
    /// of a pool has then counts from when it was taken from the pool.
    fn alive(&self, slot: usize) -> Option<usize> {
        self.m.actors.iter().find_map(|actor| {
            let alive = actor.alive?;
            let own = |c: &u32| (actor.slot(*c, 0)..actor.slot(*c + 1, 0)).contains(&slot);
            let copy = (0..actor.copies).find(own)?;
            let used = self.state()[actor.slot(copy, alive)] == Value::Bool(true);
            used.then(|| actor.slot(copy, alive))
        })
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

/// The part of a condition, joined by `and`, at which the step stops because
/// it is false. The notes in `env` are then about this part only.
fn first_false<'e>(env: &Env, e: &'e E, frame: &mut Vec<Value>) -> R<Option<&'e E>> {
    if let K::Binary(BinaryOp::And, a, b) = &e.k {
        return match first_false(env, a, frame)? {
            None => first_false(env, b, frame),
            found => Ok(found),
        };
    }
    if let Some(reads) = env.reads {
        reads.take();
    }
    let v = eval(env, e, frame)?;
    Ok((!as_bool(env, &v, e.span)?).then_some(e))
}

/// This part of a variable in a state.
fn part(m: &Model, state: &[Value], slot: usize, path: &[Part]) -> Option<Value> {
    let env = Env::new(m, state);
    let mut value = state.get(slot)?.clone();
    for part in path {
        let span = Span::default();
        value = match part {
            Part::Index(i) => index(&env, &value, i, span),
            Part::Field(f) => field(&env, &value, *f, span),
        }
        .ok()?;
    }
    Some(value)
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
    let mut line = String::new();
    for next in text.lines() {
        let code = next.split('#').next().unwrap_or_default();
        let words: Vec<&str> = code.split_whitespace().collect();
        let code = words.join(" ");
        // A bracket needs no space where a line ended.
        let bracket = line.ends_with(['(', '[', '{']) || code.starts_with([')', ']', '}']);
        if !(line.is_empty() || code.is_empty() || bracket) {
            line.push(' ');
        }
        line.push_str(&code);
    }
    match line.char_indices().nth(LONG) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}
