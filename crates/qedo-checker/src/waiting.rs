//! What each part of a model waits for in a state where no step is possible.
//!
//! Every sentence says where a step stops now, and what the values it looks at
//! are. It does not say that the step is possible once they change.

use crate::circle::{self, Copy};
use crate::eval::{as_bool, eval, field, index, queue_slot, Env, R};
use crate::exec::{halts, Halt, Halts};
use crate::explore::TraceStep;
use crate::ir::*;
use crate::reads::{Part, Read, Reads};
use crate::report::show_slot;
use crate::value::Value;
use crate::visit::pattern;
use qedo_core::ast::BinaryOp;
use qedo_core::Span;
use std::collections::BTreeMap;

/// At most this many lines are shown.
pub(crate) const LINES: usize = 10;
/// At most this many conditions or values are shown in a line.
const FEW: usize = 3;
/// Longer conditions and values are cut or left out.
pub(crate) const LONG: usize = 80;

const MESSAGE: &str = "for a message";
/// After a value that the step has changed before it stops.
const THEN: &str = " by then, in the same step";

struct Line {
    text: String,
    who: Option<Copy>,
    /// The one other copy that it waits for.
    about: Option<Copy>,
}

/// A line for each action, handler and process that cannot take a step in the
/// last state of `run`, and one for those that wait in a circle.
pub fn waiting(m: &Model, run: &[TraceStep]) -> Vec<String> {
    let Some(last) = run.last() else {
        return vec![];
    };
    let state = &last.state;
    let mut lines: Vec<Line> = Vec::new();
    for (u, unit) in m.units.iter().enumerate() {
        let Some(prog) = program(m, unit) else {
            continue;
        };
        let crashed = unit.owner.filter(|&(a, c)| {
            let actor = &m.actors[a as usize];
            let crashed = actor.crashed.map(|off| &state[actor.slot(c, off)]);
            crashed == Some(&Value::Bool(true))
        });
        let line = match crashed {
            Some((a, c)) => Some((format!("{} has crashed", m.actor_copy_name(a, c)), None)),
            None => {
                let of = Of { m, run, unit, prog };
                of.line(&halts(m, state, u))
            }
        };
        if let Some((text, about)) = line {
            if lines.iter().all(|line| line.text != text) {
                lines.push(Line {
                    text,
                    who: unit.owner,
                    about,
                });
            }
        }
    }
    let circle = circle(&lines);
    let more = lines.len().saturating_sub(LINES);
    // One more line takes no more room than this note.
    if more > 1 {
        // One line for each copy of the circle says more than others.
        let says_more = |&i: &usize| {
            let who = lines[i].who;
            circle.iter().any(|&copy| Some(copy) == who)
                && lines[..i].iter().all(|line| line.who != who)
        };
        let (mut keep, others): (Vec<_>, Vec<_>) = (0..lines.len()).partition(says_more);
        keep.extend(others);
        keep.truncate(LINES);
        let mut i = 0..;
        lines.retain(|_| i.next().is_some_and(|i| keep.contains(&i)));
    }
    let mut out: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    if more > 1 {
        out.push(format!("and {more} more"));
    }
    if !circle.is_empty() {
        out.push(in_a_circle(m, &circle));
    }
    out
}

/// Copies that wait for each other, or none. A copy only counts if all its
/// lines are about the same other one. Otherwise there is another way on, and
/// the circle need not be what is wrong.
fn circle(lines: &[Line]) -> Vec<Copy> {
    let mut next: BTreeMap<Copy, Option<Copy>> = BTreeMap::new();
    for line in lines {
        let Some(who) = line.who else {
            continue;
        };
        let about = next.entry(who).or_insert(line.about);
        if *about != line.about {
            *about = None;
        }
    }
    let next = next.into_iter().filter_map(|(a, b)| Some((a, b?)));
    circle::find(&next.collect()).unwrap_or_default()
}

/// `In a circle, each waits on something about the next: Ana, Bob, then Ana
/// again`
fn in_a_circle(m: &Model, circle: &[Copy]) -> String {
    let names: Vec<String> = circle
        .iter()
        .map(|&(a, c)| m.actor_copy_name(a, c))
        .collect();
    let mut shown = names.iter().take(LINES).cloned().collect::<Vec<_>>();
    if names.len() > LINES {
        shown.push(format!("{} more", names.len() - LINES));
    }
    format!(
        "In a circle, each waits on something about the next: {}, then {} again",
        shown.join(", "),
        names[0]
    )
}

fn process<'m>(m: &'m Model, unit: &Unit) -> Option<&'m Process> {
    m.actors[unit.owner?.0 as usize].process.as_ref()
}

/// The program of an action, handler or process.
fn program<'m>(m: &'m Model, unit: &Unit) -> Option<&'m Program> {
    let prog = match unit.kind {
        UnitKind::Program { prog, .. } => prog,
        UnitKind::Process => process(m, unit)?.prog,
        _ => return None,
    };
    Some(&m.programs[prog as usize])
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
    /// The queue of this copy is full.
    full: Option<Copy>,
    /// It is not only about others: the step itself has changed what it looks
    /// at, or its choices look at different things.
    unclear: bool,
}

impl Of<'_> {
    fn state(&self) -> &[Value] {
        &self.run[self.run.len() - 1].state
    }

    /// The line, and the copy that it is about.
    fn line(&self, halts: &Halts) -> Option<(String, Option<Copy>)> {
        let mut places: Vec<usize> = Vec::new();
        for halt in &halts.all {
            if !places.contains(&halt.at) {
                places.push(halt.at);
            }
        }
        if let ([at], false) = (&places[..], halts.more) {
            let mut whys = halts.all.iter().map(|halt| self.explain(halt));
            let first = whys.next()?;
            let why = whys.fold(first, |a, b| self.common(*at, a, b));
            let about = self.about(&why);
            return Some((self.sentence(*at, why), about));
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
        Some((format!("{} waits {what}", self.name()), None))
    }

    /// The one other copy that this step waits for.
    fn about(&self, why: &Why) -> Option<Copy> {
        let me = self.unit.owner?;
        if why.cut || why.unclear {
            return None;
        }
        match why.full {
            Some(copy) => (copy != me).then_some(copy),
            None => circle::about(self.m, me, &why.values, |slot, path| {
                let unit = self.run[self.changed(slot, path)?].unit?;
                self.m.units[unit as usize].owner
            }),
        }
    }

    /// What is true for both of two choices of a step.
    fn common(&self, at: usize, mut a: Why, b: Why) -> Why {
        if a.what != b.what {
            a.what = self.what(at);
        }
        a.unclear |= b.unclear || a.queue != b.queue || a.values != b.values;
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
                let mut all = slots.filter(full).collect::<Vec<_>>();
                all.sort_by_key(|&slot| changed(slot));
                let slot = all.first().copied();
                why.full = slot.and_then(|slot| Some((ch.per?, slot as u32 - ch.base)));
                why.unclear = all.len() > 1 || slot.is_some_and(changed);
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
        why.unclear = why.values.iter().any(|(read, _)| match read {
            Read::Slot(slot, _) => now[*slot] != self.state()[*slot],
            // It can come from anything that the step has changed.
            Read::Local(..) => now != self.state(),
        });
    }

    /// The slot of a channel that a step names.
    fn queue(&self, env: &Env, chan: &ChanRef, frame: &mut Vec<Value>) -> Option<usize> {
        queue_slot(env, chan.chan, chan.index.as_ref(), frame).ok()
    }

    fn quote(&self, span: Span) -> String {
        quote(self.m, span)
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
        let last = part(self.m, self.state(), slot, path);
        if last.as_ref() != Some(value) {
            return match long {
                true => format!("{name} changed{THEN}"),
                false => format!("{shown}{THEN}"),
            };
        }
        match (self.changed(slot, path), long) {
            (Some(i), true) => format!("{name} changed last in step {i}{}", self.by(i)),
            (Some(i), false) => format!("{shown} since step {i}{}", self.by(i)),
            (None, true) => format!("{name} has been the same since the start"),
            (None, false) => format!("{shown} since the start"),
        }
    }

    /// The last step that changed this part of a variable.
    fn changed(&self, slot: usize, path: &[Part]) -> Option<usize> {
        let alive = self.alive(slot);
        let read = |state: &[Value]| {
            let alive = alive.map(|slot| state[slot].clone());
            (part(self.m, state, slot, path), alive)
        };
        (1..self.run.len())
            .rev()
            .find(|&i| read(&self.run[i].state) != read(&self.run[i - 1].state))
    }

    /// The slot that says that the copy with this slot is in use. What a copy
    /// of a pool has then counts from when it was taken from the pool.
    fn alive(&self, slot: usize) -> Option<usize> {
        let (a, c) = circle::owner(self.m, slot)?;
        let actor = &self.m.actors[a as usize];
        let alive = actor.slot(c, actor.alive?);
        (self.state()[alive] == Value::Bool(true)).then_some(alive)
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

/// The text of a condition and where it stands.
pub(crate) fn quote(m: &Model, span: Span) -> String {
    match m.sources.read(span) {
        Some((text, Some(place))) => format!("`{}` ({place})", short(text)),
        Some((text, None)) => format!("`{}`", short(text)),
        None => "a condition".into(),
    }
}

/// The text of a part of a model, without its line.
pub(crate) fn text(m: &Model, span: Span) -> Option<String> {
    m.sources.read(span).map(|(text, _)| short(text))
}

/// Where a step stops: the instruction and, for a condition, which part of it.
pub(crate) type Stop = (usize, Option<(u32, u32)>);

/// Every place where unit `u` stops in `state`. `None` for too many, or if the
/// step has changed what stops it.
pub(crate) fn stops(m: &Model, state: &[Value], u: usize) -> Option<Vec<Stop>> {
    let halts = halts(m, state, u);
    let prog = program(m, &m.units[u])?;
    let stop = |halt: &Halt| {
        let part = stopped_before(m, state, u, prog, halt)?;
        Some((halt.at, part.map(|e| (e.span.start, e.span.end))))
    };
    match halts.more {
        true => None,
        false => halts.all.iter().map(stop).collect(),
    }
}

/// Whether what stops the step at `halt` was so in `state` too, before its own
/// changes. For a condition, with the part that is false.
fn stopped_before<'m>(
    m: &'m Model,
    state: &[Value],
    u: usize,
    prog: &'m Program,
    halt: &Halt,
) -> Option<Option<&'m E>> {
    let i = &prog.code[halt.at].i;
    let mut frame = halt.frame.clone();
    let env = |state| Env {
        me: m.units[u].owner,
        ..Env::new(m, state)
    };
    if let I::When(c) = i {
        let part = match c.k {
            K::Binary(BinaryOp::And, ..) => {
                first_false(&env(&halt.state), c, &mut frame).ok()??
            }
            _ => c,
        };
        let known = halt.wrote.is_empty() || same(m, state, u, halt, part);
        return known.then_some(Some(part));
    }
    if halt.wrote.is_empty() {
        return Some(None);
    }
    let wrote = |slot: usize| halt.wrote.contains(&(slot as u32));
    // The queue is the one that it would have been before.
    let queue = |chan: &ChanRef, frame: &mut Vec<Value>| {
        let index = chan.index.as_ref();
        let known = index.is_none_or(|e| same(m, state, u, halt, e));
        known.then_some(queue_slot(&env(state), chan.chan, index, frame).ok()?)
    };
    let known = match i {
        I::Pick(_, of, _) => same(m, state, u, halt, of),
        I::Send {
            chan,
            broadcast: true,
            ..
        } => {
            let ch = &m.channels[chan.chan as usize];
            let mut slots = ch.base as usize..(ch.base + ch.instances) as usize;
            slots.any(|slot| {
                let full = matches!(&state[slot], Value::List(q) if q.len() >= ch.capacity);
                full && !wrote(slot)
            })
        }
        I::Send { chan, .. } => !wrote(queue(chan, &mut frame)?),
        I::Receive { chan, pat } => {
            let mut fits = true;
            pattern(pat, &mut |e| fits &= same(m, state, u, halt, e));
            fits && !wrote(queue(chan, &mut frame)?)
        }
        I::Spawn { actor, .. } => {
            let actor = &m.actors[*actor as usize];
            let alive = actor.alive?;
            (0..actor.copies).all(|c| state[actor.slot(c, alive)] == Value::Bool(true))
        }
        _ => false,
    };
    known.then_some(None)
}

/// Whether `e` has the value at `halt` that it had before the changes of the
/// step.
fn same(m: &Model, state: &[Value], u: usize, halt: &Halt, e: &E) -> bool {
    if Reads::locals(e).iter().any(|l| halt.late.contains(l)) {
        return false;
    }
    let value = |state| {
        let env = Env {
            me: m.units[u].owner,
            ..Env::new(m, state)
        };
        eval(&env, e, &mut halt.frame.clone())
    };
    matches!((value(state), value(&halt.state)), (Ok(a), Ok(b)) if a == b)
}

/// What unit `u` waits for at a place where it stops.
pub(crate) fn what(m: &Model, u: usize, (at, part): &Stop) -> String {
    let unit = &m.units[u];
    let prog = program(m, unit).expect("it stops in its program");
    let of = Of {
        m,
        run: &[],
        unit,
        prog,
    };
    let span = prog.spans.get(*at).unwrap_or(&prog.code[*at].span);
    match (part, &prog.code[*at].i, &unit.kind) {
        (Some((start, end)), ..) => {
            format!(
                "for {}",
                of.quote(Span::new(*start as usize, *end as usize))
            )
        }
        (None, I::Receive { .. }, UnitKind::Program { .. }) => format!("for {}", of.quote(*span)),
        _ => of.what(*at),
    }
}

/// `a, b and c`
pub(crate) fn list(all: &[String], word: &str) -> Option<String> {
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
