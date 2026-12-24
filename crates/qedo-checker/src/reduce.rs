//! Skipping orders of steps that cannot matter (partial-order reduction).
//!
//! When two copies do things that have nothing to do with each other, a full
//! search follows both orders and stores the states in between. For rules
//! about single states, one order is enough. In each state, the search asks
//! [`Plan::choose`] for a few units (a *stubborn set*) whose steps are enough,
//! and leaves the others for later.
//!
//! A set of units is enough in a state if:
//!
//! 1. Nothing that the units outside it may ever do, in any number of steps,
//!    touches what the units in it read or write now. A unit that cannot
//!    take a step stays unable to, and the steps of the others can come
//!    before anything else that happens. What a step touches is worked out
//!    from its code ([`Access`]) ahead of time.
//! 2. No step taken changes what a rule looks at.
//! 3. Some step taken leads to a state that is not expanded yet, so that the
//!    steps left out cannot be left out forever. (The caller checks this.)
//!
//! Why this finds everything: take the shortest way from a state to a broken
//! rule, a deadlock or an error, in a search that skips nothing. If it has a
//! step of a unit in the set, that step can come first (1) and passes the
//! same rules on the way (2); the rest is shorter. If it has none, any step
//! of the set can be put in front of it: the way ends in a state that the
//! rules cannot tell from the old end (2). This does not end at a deadlock,
//! since the step could still be taken there. It can happen only so often in
//! a row, because the states that follow have higher and higher numbers (3).

use crate::eval::{eval, Env};
use crate::exec::Step;
use crate::infer;
use crate::ir::*;
use crate::ty::Ty;
use crate::value::{Sym, Value};
use crate::visit;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How a step uses a part of the state.
const READ: u8 = 1;
const WRITE: u8 = 2;
/// Takes a message out of a queue.
const TAKE: u8 = 4;
/// Puts a message in a queue.
const APPEND: u8 = 8;
/// Both of the first two.
const UPDATE: u8 = 3;

/// What a step may touch: for each slot, the whole of it (`None`) or the
/// element with a key, and how.
#[derive(Clone, Default, Debug, PartialEq)]
struct Access {
    uses: BTreeMap<usize, Vec<(Option<Value>, u8)>>,
    /// The process positions that `is at` and `is done` look at, with the
    /// label (`None` for the end).
    places: BTreeSet<(usize, Option<Sym>)>,
}

impl Access {
    fn add(&mut self, slot: usize, key: Option<Value>, how: u8) {
        let uses = self.uses.entry(slot).or_default();
        match uses.iter_mut().find(|(k, _)| *k == key) {
            Some((_, h)) => *h |= how,
            None => uses.push((key, how)),
        }
    }

    fn join(&mut self, other: &Access) {
        for (&slot, uses) in &other.uses {
            for (key, how) in uses {
                self.add(slot, key.clone(), *how);
            }
        }
    }

    /// Whether `clash(how, how2, slot)` for some part of the state that this
    /// step uses as `how` and `other` as `how2`.
    fn meets(&self, other: &Access, clash: impl Fn(u8, u8, usize) -> bool) -> bool {
        self.uses.iter().any(|(&slot, uses)| {
            other.uses.get(&slot).is_some_and(|theirs| {
                uses.iter().any(|(k, h)| {
                    theirs.iter().any(|(k2, h2)| {
                        (k.is_none() || k2.is_none() || k == k2) && clash(*h, *h2, slot)
                    })
                })
            })
        })
    }
}

/// One place a unit can be at: all of an action or handler, or one step of a
/// process.
struct Place {
    /// What its next step may touch.
    now: Access,
    /// What this and every later step of the unit may touch.
    ever: Access,
    /// The most messages that the step puts in one queue, if known.
    sends: Option<usize>,
    /// Whether it takes at most one message.
    one_take: bool,
}

/// Where to find a unit's place.
enum At {
    Always(usize),
    /// By the position in this slot; the second is the finished process.
    Process(usize, HashMap<i64, usize>, usize),
}

/// A set of places, as bits.
type Bits = Vec<u64>;

fn has(b: &[u64], i: usize) -> bool {
    b[i / 64] & (1 << (i % 64)) != 0
}

fn put(b: &mut [u64], i: usize) {
    b[i / 64] |= 1 << (i % 64);
}

/// Everything about a model that choosing units needs.
pub struct Plan {
    at: Vec<At>,
    /// The unit that each place belongs to.
    unit: Vec<usize>,
    /// Which places' units may touch, now or later, what the step at a place
    /// touches...
    near: Vec<Bits>,
    /// ... if the queues it uses have messages and room, ...
    near_ready: Vec<Bits>,
    /// ... or may let it take a step, if it cannot.
    wakes: Vec<Bits>,
    /// For each place, the queues it takes from or puts messages in, with the
    /// room it needs (0 to take).
    queues: Vec<Vec<(usize, usize)>>,
    /// What rules look at: slots, ...
    seen: Vec<bool>,
    /// ... and sets of positions of processes, by slot.
    places: HashMap<usize, Vec<Vec<i64>>>,
}

impl Plan {
    /// A plan for `m`, or why every order of steps must be followed.
    pub fn new(m: &Model) -> Result<Plan, &'static str> {
        possible(m)?;
        let mut at = Vec::new();
        let mut places = Vec::new();
        let mut unit = Vec::new();
        for (u, x) in m.units.iter().enumerate() {
            at.push(add_places(m, x, &mut places));
            unit.resize(places.len(), u);
        }
        let n = places.len();
        let bits = |clash: &dyn Fn(&Place, &Place) -> bool| -> Vec<Bits> {
            (0..n)
                .map(|a| {
                    let mut b = vec![0; n.div_ceil(64)];
                    for v in 0..n {
                        if unit[a] != unit[v] && clash(&places[a], &places[v]) {
                            put(&mut b, v);
                        }
                    }
                    b
                })
                .collect()
        };
        let changes = |h: u8| h != READ;
        let both = |h: u8, h2: u8| changes(h) || changes(h2);
        let near = bits(&|a, v| a.now.meets(&v.ever, |h, h2, _| both(h, h2)));
        let near_ready = bits(&|a, v| {
            a.now.meets(&v.ever, |h, h2, slot| {
                let apart = match (h, h2) {
                    // The first message stays the first.
                    (TAKE, APPEND) => queue(m, slot)
                        .is_some_and(|c| c.delivery == Delivery::Fifo && !c.drop_when_full),
                    // What is taken was there before.
                    (APPEND, TAKE) => true,
                    _ => false,
                };
                both(h, h2) && !apart
            })
        });
        let wakes = bits(&|a, v| a.now.meets(&v.ever, |h, h2, _| h != WRITE && changes(h2)));
        let queues = places
            .iter()
            .map(|p| {
                let mut q = Vec::new();
                for (&slot, uses) in &p.now.uses {
                    let used = |how: u8| uses.iter().any(|(_, h)| h & how != 0);
                    let Some(c) = queue(m, slot) else { continue };
                    if used(TAKE) {
                        q.push((slot, if p.one_take { 0 } else { usize::MAX }));
                    }
                    if used(APPEND) {
                        // Room for `n` messages: at most `capacity - n` there.
                        let n = p.sends.filter(|n| *n <= c.capacity);
                        q.push((slot, n.unwrap_or(usize::MAX)));
                    }
                }
                q
            })
            .collect();
        let mut watched = Access::default();
        for inst in m.properties.iter().flat_map(|p| &p.instances) {
            visit::check(&inst.check, &mut |e| reads(m, e, None, &mut watched));
        }
        if let Some(e) = &m.settings.constraint {
            reads(m, e, None, &mut watched);
        }
        let mut seen = vec![false; m.slots.len()];
        for &s in watched.uses.keys() {
            seen[s] = true;
        }
        let mut of_slot: HashMap<usize, Vec<Vec<i64>>> = HashMap::new();
        for (slot, label) in watched.places {
            let process = m.actors.iter().find_map(|a| {
                let pc = a.pc?;
                (0..a.copies)
                    .any(|c| a.slot(c, pc) == slot)
                    .then_some(a.process.as_ref())?
            });
            let at = match label {
                Some(l) => process
                    .and_then(|p| p.labels.get(&l))
                    .map_or(vec![], |v| v.iter().map(|&p| p as i64).collect()),
                None => vec![-1],
            };
            of_slot.entry(slot).or_default().push(at);
        }
        Ok(Plan {
            at,
            unit,
            near,
            near_ready,
            wakes,
            queues,
            seen,
            places: of_slot,
        })
    }

    /// The units whose steps are enough in state `s`, or `None` for all of
    /// them. `steps[u]` are the outcomes of unit `u`.
    pub(crate) fn choose(&self, m: &Model, s: &[Value], steps: &[Vec<Step>]) -> Option<Vec<bool>> {
        let acts = |u: usize| steps[u].iter().any(|o| matches!(o, Step::Next { .. }));
        let enabled = (0..steps.len()).filter(|&u| acts(u)).count();
        if enabled < 2 {
            return None;
        }
        // Where each unit is now.
        let here: Vec<usize> = self
            .at
            .iter()
            .map(|at| match at {
                At::Always(p) => *p,
                At::Process(slot, by, done) => match s[*slot] {
                    Value::Int(pc) if pc >= 0 => by[&pc],
                    _ => *done,
                },
            })
            .collect();
        let mut present = vec![0; self.unit.len().div_ceil(64)];
        for &p in &here {
            put(&mut present, p);
        }
        let hidden: Vec<bool> = (0..steps.len())
            .map(|u| self.hidden(s, &steps[u]))
            .collect();
        // The fewest units that take a step, and the set they are in.
        let (mut fewest, mut best) = (enabled, None);
        'seed: for seed in (0..steps.len()).filter(|&u| acts(u) && hidden[u]) {
            let mut set = vec![0; present.len()];
            put(&mut set, here[seed]);
            let mut todo = vec![seed];
            let mut count = 0;
            while let Some(u) = todo.pop() {
                let p = here[u];
                let row = if !acts(u) {
                    &self.wakes[p]
                } else {
                    count += 1;
                    if !hidden[u] || count >= fewest {
                        continue 'seed;
                    }
                    if self.ready(m, s, p) {
                        &self.near_ready[p]
                    } else {
                        &self.near[p]
                    }
                };
                for w in 0..set.len() {
                    let mut new = row[w] & present[w] & !set[w];
                    set[w] |= new;
                    while new != 0 {
                        todo.push(self.unit[w * 64 + new.trailing_zeros() as usize]);
                        new &= new - 1;
                    }
                }
            }
            (fewest, best) = (count, Some(set));
            if count == 1 {
                break;
            }
        }
        let set = best?;
        Some(here.iter().map(|&p| has(&set, p)).collect())
    }

    /// Whether no step in `steps` changes anything a rule looks at.
    fn hidden(&self, s: &[Value], steps: &[Step]) -> bool {
        steps.iter().all(|o| {
            let Step::Next { changes, .. } = o else {
                return true;
            };
            changes.iter().all(|(slot, new)| {
                let slot = *slot as usize;
                let old = &s[slot];
                let at = |v: &Value, set: &Vec<i64>| matches!(v, Value::Int(p) if set.contains(p));
                (!self.seen[slot] || old == new)
                    && self
                        .places
                        .get(&slot)
                        .is_none_or(|sets| sets.iter().all(|x| at(old, x) == at(new, x)))
            })
        })
    }

    /// Whether the queues that the step at place `p` uses have a message to
    /// take, and room for what it sends, whatever way it goes.
    fn ready(&self, m: &Model, s: &[Value], p: usize) -> bool {
        self.queues[p].iter().all(|&(slot, room)| {
            let (Value::List(q), Some(c)) = (&s[slot], queue(m, slot)) else {
                return false;
            };
            match room {
                0 => !q.is_empty(),
                n => q.len().saturating_add(n) <= c.capacity,
            }
        })
    }
}

/// Whether the model has only rules and settings that allow skipping.
fn possible(m: &Model) -> Result<(), &'static str> {
    let s = &m.settings;
    if s.engine == Engine::Simulate {
        return Err("a simulation follows one order at a time");
    }
    if !m.monitors.is_empty() {
        return Err("a monitor watches every step");
    }
    if s.max_depth.is_some() {
        return Err("`max depth` counts the steps of every order");
    }
    if !s.ignored().is_empty() {
        return Err("`ignore` leaves variables out of the states");
    }
    let mut asks = false;
    visit::model(m, &mut |e, _| {
        visit::walk(e, &mut |x| asks |= matches!(x.k, K::Enabled(_)));
    });
    if asks {
        return Err("`enabled` may depend on every variable");
    }
    let mut looks_back = false;
    for inst in m.properties.iter().flat_map(|p| &p.instances) {
        match &inst.check {
            Check::Start(_) | Check::Conserved(_) => {}
            Check::Invariant(e) | Check::Possible(e) => {
                looks_back |= crate::explore::step_sensitive(&m.defs, e);
            }
            Check::AlwaysPossible(_) | Check::Never(_) | Check::Witness(_) | Check::Ltl(_) => {
                return Err("a rule follows the steps between states");
            }
        }
    }
    if looks_back {
        return Err("a rule compares a state with the one before");
    }
    Ok(())
}

/// The channel whose queue is in `slot`.
fn queue(m: &Model, slot: usize) -> Option<&Channel> {
    m.channels.iter().find(|c| {
        let base = c.base as usize;
        (base..base + c.instances as usize).contains(&slot)
    })
}

/// Adds the places of unit `x` to `places`.
fn add_places(m: &Model, x: &Unit, places: &mut Vec<Place>) -> At {
    let mut now = Access::default();
    let actor = x.owner.map(|(a, c)| (&m.actors[a as usize], c));
    if let Some((actor, c)) = actor {
        // Asked before every step.
        for off in actor.alive.iter().chain(&actor.crashed) {
            now.add(actor.slot(c, *off), None, READ);
        }
    }
    let whole = |a: &mut Access, slot: u32, how| a.add(slot as usize, None, how);
    let mut sends = Some(1);
    match &x.kind {
        UnitKind::Program { prog, .. } => {
            let p = &m.programs[*prog as usize];
            let (part, _) = segment(m, p, 0, x.owner, false, now);
            let i = places.len();
            places.push(part);
            return At::Always(i);
        }
        UnitKind::Process => return process_places(m, x, now, places),
        UnitKind::Ignore { chan, instance, .. } => {
            whole(&mut now, m.channels[*chan as usize].base + instance, TAKE);
        }
        UnitKind::Lose { chan, instance } | UnitKind::Duplicate { chan, instance } => {
            let slot = m.channels[*chan as usize].base + instance;
            whole(&mut now, slot, UPDATE);
            sends = None;
        }
        UnitKind::Crash | UnitKind::Restart { .. } => {
            let (actor, c) = actor.expect("crashes and restarts belong to a copy");
            now.add(actor.slot(c, actor.crashed.expect("a flag")), None, WRITE);
            if let UnitKind::Restart { reset } = &x.kind {
                for off in reset.iter().chain(&actor.timers).chain(&actor.pc) {
                    now.add(actor.slot(c, *off), None, WRITE);
                }
                locals(actor, c, &mut now);
            }
        }
        UnitKind::Tick => {
            for a in &m.actors {
                for c in 0..a.copies {
                    for t in &a.timers {
                        now.add(a.slot(c, *t), None, UPDATE);
                    }
                }
            }
        }
    }
    places.push(Place {
        ever: now.clone(),
        now,
        sends,
        one_take: true,
    });
    At::Always(places.len() - 1)
}

/// The stored locals of a copy's process.
fn locals(actor: &Actor, c: u32, out: &mut Access) {
    if let Some((base, n)) = actor.frame {
        for l in 0..n {
            out.add((base + c * n + l) as usize, None, UPDATE);
        }
    }
}

/// The places of a process: one for each step, and one for its end.
fn process_places(m: &Model, x: &Unit, guard: Access, places: &mut Vec<Place>) -> At {
    let (a, c) = x.owner.expect("a process belongs to a copy");
    let actor = &m.actors[a as usize];
    let p = actor.process.as_ref().expect("a process");
    let pc = actor.slot(c, actor.pc.expect("a process has a position"));
    let mut guard = guard;
    guard.add(pc, None, UPDATE);
    locals(actor, c, &mut guard);
    let prog = &m.programs[p.prog as usize];
    // Every step that can follow the first one.
    let mut steps: Vec<(usize, Place, Vec<usize>)> = Vec::new();
    let mut todo = vec![p.entry];
    while let Some(from) = todo.pop() {
        if steps.iter().any(|s| s.0 == from) {
            continue;
        }
        let (part, next) = segment(m, prog, from, x.owner, true, guard.clone());
        todo.extend(&next);
        steps.push((from, part, next));
    }
    let mut all = Access::default();
    for (_, part, _) in &steps {
        all.join(&part.now);
    }
    // A copy that is started again can take every step again.
    let again = actor.alive.is_some()
        || m.units
            .iter()
            .any(|u| u.owner == x.owner && matches!(u.kind, UnitKind::Restart { .. }));
    let later: Vec<Access> = steps
        .iter()
        .map(|(from, _, _)| {
            if again {
                return all.clone();
            }
            let (mut ever, mut done, mut todo) = (Access::default(), BTreeSet::new(), vec![*from]);
            while let Some(at) = todo.pop() {
                if done.insert(at) {
                    let (_, part, next) = steps.iter().find(|s| s.0 == at).expect("known");
                    ever.join(&part.now);
                    todo.extend(next);
                }
            }
            ever
        })
        .collect();
    let mut by = HashMap::new();
    for ((from, mut part, _), ever) in steps.into_iter().zip(later) {
        part.ever = ever;
        by.insert(from as i64, places.len());
        places.push(part);
    }
    let end = places.len();
    places.push(Place {
        now: guard,
        ever: if again { all } else { Access::default() },
        sends: None,
        one_take: false,
    });
    At::Process(pc, by, end)
}

/// What the step that starts at `from` may touch besides `guard` (its
/// `ever` is the same), and where the process may go on after it.
fn segment(
    m: &Model,
    prog: &Program,
    from: usize,
    me: Option<(u32, u32)>,
    process: bool,
    guard: Access,
) -> (Place, Vec<usize>) {
    let mut now = guard;
    let (mut sends, mut takes, mut loops) = (0, 0, false);
    let mut next = Vec::new();
    let mut done = BTreeSet::new();
    let mut todo = vec![from];
    while let Some(pc) = todo.pop() {
        if !done.insert(pc) {
            continue;
        }
        let i = &prog.code[pc].i;
        visit::instruction(i, &mut |e, _| reads(m, e, me, &mut now));
        match i {
            I::Assign { target, op, .. } => {
                let set = matches!(op, qedo_core::ast::AssignOp::Set);
                writes(m, target, if set { WRITE } else { UPDATE }, me, &mut now);
                todo.push(pc + 1);
            }
            I::StartTimer { target, .. } => {
                writes(m, target, WRITE, me, &mut now);
                todo.push(pc + 1);
            }
            I::Let(..)
            | I::LetTuple(..)
            | I::When(_)
            | I::Pick(..)
            | I::ForInit(..)
            | I::Assert(..) => todo.push(pc + 1),
            I::JumpIfNot(_, to) => todo.extend([pc + 1, *to]),
            I::Jump(to) => todo.push(*to),
            I::Match { otherwise, .. } => todo.extend([pc + 1, *otherwise]),
            I::ForNext { exit, .. } => {
                loops = true;
                todo.extend([pc + 1, *exit]);
            }
            I::Send {
                chan, broadcast, ..
            } => {
                sends += 1;
                queues(m, chan, *broadcast, APPEND, me, &mut now);
                todo.push(pc + 1);
            }
            I::Receive { chan, .. } => {
                takes += 1;
                queues(m, chan, false, TAKE, me, &mut now);
                todo.push(pc + 1);
            }
            I::Spawn { actor, args } => {
                let a = &m.actors[*actor as usize];
                for c in 0..a.copies {
                    now.add(a.slot(c, a.alive.expect("a pool")), None, UPDATE);
                    for (var, _) in args {
                        now.add(a.slot(c, *var), None, WRITE);
                    }
                }
                todo.push(pc + 1);
            }
            I::Then { next: to, .. } => next.push(*to),
            I::Stop | I::End if process => {
                // A process in a pool leaves its copy as new.
                let (a, c) = me.expect("a process belongs to a copy");
                let a = &m.actors[a as usize];
                if let Some(alive) = a.alive {
                    now.add(a.slot(c, alive), None, WRITE);
                    for var in 0..a.vars.len() as u32 {
                        now.add(a.slot(c, var), None, WRITE);
                    }
                }
            }
            I::Stop | I::End | I::Fail(_) => {}
        }
    }
    for (slot, _) in std::mem::take(&mut now.places) {
        now.add(slot, None, READ);
    }
    let place = Place {
        ever: now.clone(),
        now,
        sends: (!loops).then_some(sends),
        one_take: takes <= 1 && !loops,
    };
    (place, next)
}

/// The queues that `chan` may name.
fn queues(m: &Model, chan: &ChanRef, all: bool, how: u8, me: Option<(u32, u32)>, out: &mut Access) {
    let c = &m.channels[chan.chan as usize];
    let base = c.base as usize;
    let one = match (&chan.index, c.per) {
        _ if all => None,
        (Some(e), Some(a)) => fixed(m, e, me).and_then(|v| {
            let env = Env::new(m, &[][..]);
            match crate::eval::actor_index(&env, a, &v, e.span) {
                Ok(Value::Actor(_, c)) => Some(c as usize),
                _ => None,
            }
        }),
        _ => Some(0),
    };
    match one {
        Some(i) => out.add(base + i, None, how),
        None => (0..c.instances as usize).for_each(|i| out.add(base + i, None, how)),
    }
}

/// What assigning to `l` changes. (What its parts read is not included.)
fn writes(m: &Model, l: &LVal, how: u8, me: Option<(u32, u32)>, out: &mut Access) {
    let key = match l.path.first() {
        None => None,
        Some(PathStep::Field(f)) => Some(Value::Sym(*f)),
        Some(PathStep::Index(e)) => fixed(m, e, me).map(|v| key(m, v)),
    };
    // Finding the element reads which ones there are.
    let how = if l.path.is_empty() { how } else { UPDATE };
    match &l.root {
        Root::Global(s) => part(m, *s as usize, key, how, out),
        Root::Own { actor, var } => {
            let (_, c) = me.expect("an actor's step");
            part(m, m.actors[*actor as usize].slot(c, *var), key, how, out);
        }
        Root::Local(_) => {}
        Root::ActorVar(e, f) => variables(m, fixed(m, e, me), *f, key, how, out),
    }
    // What comes before may hold a copy: this is a variable of it then.
    for step in &l.path {
        if let PathStep::Field(f) = step {
            variables(m, None, *f, None, how, out);
        }
    }
}

/// The part `key` of a variable. The value of a constant set is one whole:
/// whether a part may change depends on the others.
fn part(m: &Model, slot: usize, key: Option<Value>, how: u8, out: &mut Access) {
    let whole = matches!(infer::present(m.slots[slot].ty.clone()), Ty::OneOf(_));
    out.add(slot, key.filter(|_| !whole), how);
}

/// Variable `f` of the copy `who`, or of any copy.
fn variables(m: &Model, who: Option<Value>, f: Sym, key: Option<Value>, how: u8, out: &mut Access) {
    for (a, actor) in m.actors.iter().enumerate() {
        let Some(&var) = actor.var_index.get(&f) else {
            continue;
        };
        for c in 0..actor.copies {
            if who.as_ref().is_none_or(|w| *w == Value::Actor(a as u32, c)) {
                part(m, actor.slot(c, var), key.clone(), how, out);
            }
        }
    }
}

/// An element's key, the same for every way to write it: a copy of an actor
/// can stand for its id or key.
fn key(m: &Model, v: Value) -> Value {
    match v {
        Value::Actor(a, c) => match &m.actors[a as usize].keys {
            Some(k) => k[c as usize].clone(),
            None => Value::Int(c as i64 + 1),
        },
        v => v,
    }
}

/// Whether some part of `e`, or of a definition it uses, satisfies `hit`.
fn any_part(m: &Model, e: &E, hit: &dyn Fn(&E) -> bool) -> bool {
    crate::explore::reaches(&m.defs, e, hit)
}

/// The value of `e` if it is the same in every state (for the copy `me`).
fn fixed(m: &Model, e: &E, me: Option<(u32, u32)>) -> Option<Value> {
    let mut local = false;
    visit::walk(e, &mut |x| local |= matches!(x.k, K::Local(_)));
    let reads = any_part(m, e, &|x| {
        matches!(
            x.k,
            K::Global(_)
                | K::Own { .. }
                | K::Was(_)
                | K::LastStep(_)
                | K::Enabled(_)
                | K::IsAt(..)
                | K::IsDone(_)
                | K::Queue(..)
        )
    });
    if local || reads {
        return None;
    }
    // Reading a variable of a copy fails, since there is no state.
    let env = Env {
        me,
        ..Env::new(m, &[][..])
    };
    eval(&env, e, &mut Vec::new()).ok()
}

/// Adds what `e` reads to `out`, when the copy `me` takes the step.
fn reads(m: &Model, e: &E, me: Option<(u32, u32)>, out: &mut Access) {
    let mut called = vec![false; m.defs.len()];
    let mut todo = vec![e];
    while let Some(e) = todo.pop() {
        part_reads(m, e, me, out, &mut |id| {
            if !std::mem::replace(&mut called[id as usize], true) {
                todo.push(&m.defs[id as usize].body);
            }
        });
    }
}

/// [`reads`], without the definitions that `e` uses, which go to `call`.
fn part_reads(
    m: &Model,
    e: &E,
    me: Option<(u32, u32)>,
    out: &mut Access,
    call: &mut dyn FnMut(u32),
) {
    // The keys of `x[k]` and `x.f`, found before `x` itself is reached.
    let mut parts: HashMap<*const E, Option<Value>> = HashMap::new();
    visit::walk(e, &mut |x| match &x.k {
        K::Index(base, i) => {
            parts.insert(&**base, fixed(m, i, me).map(|v| key(m, v)));
        }
        K::Field(base, f) => {
            parts.insert(&**base, Some(Value::Sym(*f)));
            variables(m, fixed(m, base, me), *f, None, READ, out);
        }
        K::Global(s) => {
            let k = parts.get(&(x as *const E)).cloned().flatten();
            out.add(*s as usize, k, READ);
        }
        K::Own { actor, var } => {
            let k = parts.get(&(x as *const E)).cloned().flatten();
            let actor = &m.actors[*actor as usize];
            for c in 0..actor.copies {
                if me.is_none_or(|(_, mine)| mine == c) {
                    out.add(actor.slot(c, *var), k.clone(), READ);
                }
            }
        }
        K::IsAt(who, label) => positions(m, fixed(m, who, me), Some(*label), out),
        K::IsDone(who) => positions(m, fixed(m, who, me), None, out),
        K::Call(id, _) => call(*id),
        K::Queue(c, copy) => {
            let index = copy.as_deref().cloned();
            queues(m, &ChanRef { chan: *c, index }, false, READ, me, out);
        }
        _ => {}
    });
}

/// Asking whether the copy `who`, or any copy, is at `label` or done.
fn positions(m: &Model, who: Option<Value>, label: Option<Sym>, out: &mut Access) {
    for (a, actor) in m.actors.iter().enumerate() {
        for c in 0..actor.copies {
            if who
                .as_ref()
                .is_some_and(|w| *w != Value::Actor(a as u32, c))
            {
                continue;
            }
            if let Some(pc) = actor.pc {
                out.places.insert((actor.slot(c, pc), label));
            }
            if let Some(alive) = actor.alive {
                out.add(actor.slot(c, alive), None, READ);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(src: &str) -> Model {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        crate::compile::compile(src, &parsed.model)
            .unwrap_or_else(|d| panic!("{}", d[0].render(src)))
            .remove(0)
    }

    /// `x r` for a slot that is read, `x[1] w` for an element that is
    /// written, `net t` and `net a` for messages taken and added.
    fn shown(m: &Model, a: &Access) -> String {
        let mut out = Vec::new();
        for (&slot, uses) in &a.uses {
            for (key, how) in uses {
                let key = match key {
                    Some(Value::Sym(f)) => format!(".{}", m.syms.name(*f)),
                    Some(k) => format!("[{}]", m.show(k)),
                    None => String::new(),
                };
                let how: String = [(READ, 'r'), (WRITE, 'w'), (TAKE, 't'), (APPEND, 'a')]
                    .iter()
                    .filter(|(h, _)| how & h != 0)
                    .map(|(_, c)| *c)
                    .collect();
                out.push(format!("{}{key} {how}", m.slots[slot].name));
            }
        }
        out.join(", ")
    }

    /// For each place of each unit: what its step touches and, if there is
    /// more, what it may touch later.
    fn touches(src: &str) -> String {
        let m = model(src);
        let mut out = String::new();
        for u in &m.units {
            let mut places = Vec::new();
            add_places(&m, u, &mut places);
            for p in &places {
                let (now, ever) = (shown(&m, &p.now), shown(&m, &p.ever));
                let sends = p.sends.map_or("many".into(), |n| n.to_string());
                out += &format!("{}: {now}; sends {sends}, one take {}", u.name, p.one_take);
                if now != ever {
                    out += &format!("; later {ever}");
                }
                out += "\n";
            }
        }
        out
    }

    /// What each kind of step touches, as read off the models by hand in
    /// `tests/reduce/touches.out`. (`UPDATE_GOLDEN=1` rewrites it.)
    #[test]
    fn what_steps_touch() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reduce/touches.out");
        let got: String = MODELS
            .iter()
            .map(|src| format!("{src}\n{}\n", touches(src)))
            .collect();
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(path, &got).unwrap();
        }
        let want = std::fs::read_to_string(path).unwrap();
        for (g, w) in got.lines().zip(want.lines()) {
            assert_eq!(g, w);
        }
        assert_eq!(got.len(), want.len());
    }

    const MODELS: &[&str] = &[
        "type R = { p: 0..3, q: 0..3 }
var g: 0..3 = 0
var h: 0..3 = 0
var r: R = R { p: 0, q: 0 }
var m: map 1..3 to 0..3 = map i in 1..3: 0
var who: A or none = none
def low() = min(g, 1)
def at(i: 1..3) = m[i]
actor A count 2:
    var x: 0..3 = 0
    action Own:
        x = 1
    action More:
        x += h
    action Read:
        when g == 1 and r.p == 2
        x = m[me.id] + m[x]
    action Write:
        r.q = 1
        m[me.id + 1] = 1
        m[me] += 1
        m[g] = 2
    action Other:
        A[3 - me.id].x = 1
        x = A[1].x
    action Any:
        pick p from A
        p.x = 1
        who = p
    action Defs:
        x = low()
        g = at(2)
    action Two:
        x = m[g + h]
    action Before:
        when was h == 1
        x = 1
",
        "type K = left | right
var m: map K to 0..3 = map k in K: 0
actor A in K:
    action Do:
        m[me] = 1
    action Go:
        m[me.id] = 1
",
        "type Msg = M(n: 0..3) | N
channel spare: Msg max 1
channel net: Msg max 3 (lossy, duplicate)
channel box per A: Msg max 3 (lossy, duplicate)
actor A count 2 (may crash, restart resetting x):
    var x: 0..3 = 0
    var y: 0..3 = 0
    timer t: 0..2
    ignore N
    process:
        for k in 1..2:
            start t for k
            then
        when t expired
        y = 1
        then here
        receive M(n: n) from net
        receive M(n: k) from net
        x = n
    action Three:
        send N on net
        send N on net
        send N on net
    action Loop:
        for a in A:
            send N on box[a]
    action All:
        broadcast N on box
    action Mine:
        send N on box[me]
        send N on box[A[2]]
    on M(n: n) from box[me]:
        x = n
    on M(n: n) from net:
        if n > 1:
            y = 1
        else:
            fail \"no\"
actor Steady:
    var x: 0..3 = 0
    var y: 0..3 = 0
    process:
        x = 1
        then
        y = 2
",
        "actor Boss:
    process:
        spawn W(n: 1)
        then
        spawn W(n: 2)
actor W pool 2:
    var n: 0..3 = 0
    var o: 0..3 = 0
    process:
        n = 1
        then
        o = 1
    action Do:
        n = 2
",
        "var m: map 1..2 to 0..3 = map i in 1..2: 0
actor A count 2:
    var x: 0..3 = 0
    var y: 0..3 = 0
    process:
        x = 1
        then mid
        when A[3 - me.id] is at mid or A[3 - me.id] is done
        y = 1
        then
        match x:
            case 1:
                y = 2
            case _:
                stop
        assert y == 2
    action At:
        m[1 if A[1] is at mid else 2] = 1
    action Peer:
        m[3 - me.id] = 1
",
    ];
}
