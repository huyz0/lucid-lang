//! What each part of a model waits for in a state where no step is possible.
//!
//! Every sentence says where a step stops now, and what the values it looks at
//! are. It does not say that the step is possible once they change.

use crate::eval::{as_bool, eval, field, index, queue_slot, Env, R};
use crate::exec::{halts, Halt};
use crate::explore::TraceStep;
use crate::ir::*;
use crate::reads::{Part, Read, Reads};
use crate::report::show_slot;
use crate::value::Value;
use crate::visit::walk;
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
            match halt.changed {
                false => what,
                true => format!("{what} after changes of its own"),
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
        let reads = Reads::default();
        let env = Env {
            me: self.unit.owner,
            reads: Some(&reads),
            ..Env::new(self.m, &halt.state)
        };
        let mut frame = halt.frame.clone();
        let what = self.what(halt.at);
        let changed = |slot: usize| halt.state[slot] != self.state()[slot];
        let then = |changed: bool| if changed { THEN } else { "" };
        match &self.prog.code[halt.at].i {
            I::When(c) => {
                let part = first_false(&env, c, &mut frame);
                let part = part.ok().flatten().unwrap_or(c);
                let what = format!("for {}", self.quote(part.span));
                (what, self.values(part, reads.take(), &halt.state), false)
            }
            I::Pick(_, of, _) => {
                // It has a value, or the step would have failed.
                let _ = eval(&env, of, &mut frame);
                (what, self.values(of, reads.take(), &halt.state), false)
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

    /// `x = 2 since step 3 (Up)` for each value that `e` looks at.
    fn values(&self, e: &E, reads: Vec<Read>, now: &[Value]) -> String {
        let bound = bound(e);
        let all = reads.into_iter().filter_map(|read| match read {
            Read::Slot(slot, path) => self.value(slot, &path, now),
            Read::Local(l, _) if bound.contains(&l) => None,
            Read::Local(l, v) => {
                let text = format!("{} = {}", self.prog.names[l as usize], self.m.show(&v));
                (text.chars().count() <= LONG).then_some(text)
            }
        });
        let mut all: Vec<String> = all.take(FEW + 1).collect();
        if all.len() > FEW {
            all.truncate(FEW);
            all.push("more".into());
        }
        list(&all, "and").unwrap_or_default()
    }

    fn value(&self, slot: usize, path: &[Part], now: &[Value]) -> Option<String> {
        let read = |state: &[Value]| read(self.m, state, slot, path);
        let value = read(now)?;
        let mut name = self.m.slots[slot].name.clone();
        for part in path {
            name += &match part {
                Part::Index(i) => format!("[{}]", self.m.show(i)),
                Part::Field(f) => format!(".{}", self.m.syms.name(*f)),
            };
        }
        let shown = match path.is_empty() {
            // Also for the place of a process.
            true => show_slot(self.m, slot, &value),
            false => format!("{name} = {}", self.m.show(&value)),
        };
        let long = shown.chars().count() > LONG;
        if read(self.state()).as_ref() != Some(&value) {
            return Some(match long {
                true => format!("{} changed{THEN}", name),
                false => format!("{shown}{THEN}"),
            });
        }
        let changed = (1..self.run.len())
            .rev()
            .find(|&i| read(&self.run[i].state) != read(&self.run[i - 1].state));
        match (changed, long) {
            (Some(i), true) => Some(format!("{} changed last in step {i}{}", name, self.by(i))),
            (Some(i), false) => Some(format!("{shown} since step {i}{}", self.by(i))),
            (None, true) => Some(format!("{} has been the same since the start", name)),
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

/// The locals that `e` binds itself, as in `all x in S: …`.
fn bound(e: &E) -> Vec<Local> {
    let mut out = Vec::new();
    walk(e, &mut |e| match &e.k {
        K::Quant { binds, .. } | K::Comprehension { binds, .. } => out.extend(binds),
        K::Fold { binds, result, .. } => {
            out.extend(binds);
            out.push(*result);
        }
        _ => {}
    });
    out
}

/// This part of a variable in a state.
fn read(m: &Model, state: &[Value], slot: usize, path: &[Part]) -> Option<Value> {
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
