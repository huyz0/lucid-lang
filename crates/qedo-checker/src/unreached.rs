//! Why something that a model describes happens in no state: the part of a
//! `possible` rule that is never true, how far a run gets in a `scenario`, and
//! what stops a step every time.
//!
//! Only for a complete search. Otherwise a state that nobody has seen could
//! be the one.

use crate::explore::{
    asks_enabled, happens_after, holds, par_map, step_sensitive, Exploration, Partly,
};
use crate::ir::*;
use crate::places::{key, Covered, Key};
use crate::value::Value;
use crate::visit::walk;
use crate::waiting::{self, list, quote, stops, what, Stop, LONG};
use qedo_core::ast::BinaryOp;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// More different reasons say little about a step.
const FEW: usize = 3;
/// Larger searches get no reasons, as finding them takes time. The limits are
/// numbers, so that a report does not depend on the speed of the computer.
const STATES: usize = 1_000_000;
/// A step that stops this often gets no reason: every choice in every state
/// counts.
const CHOICES: usize = if cfg!(test) { 1_000 } else { 4_000_000 };

/// Whether the search has seen every state, with every value.
pub(crate) fn complete(m: &Model, ex: &Exploration) -> bool {
    !ex.limits.any()
        && ex.runtime_error.is_none()
        && !ex.skipped_orders
        && m.settings.ignored().is_empty()
        && (1..=STATES).contains(&ex.graph.states.len())
}

/// The parts of a condition joined by `and`.
fn parts<'e>(e: &'e E, out: &mut Vec<&'e E>) {
    match &e.k {
        K::Binary(BinaryOp::And, a, b) => {
            parts(a, out);
            parts(b, out);
        }
        _ => out.push(e),
    }
}

/// Whether a condition takes little work, whatever the values are.
fn plain(e: &E) -> bool {
    let mut plain = true;
    walk(e, &mut |e| {
        plain &= matches!(
            e.k,
            K::Lit(_)
                | K::Global(_)
                | K::Local(_)
                | K::Field(..)
                | K::Index(..)
                | K::ActorIndex(..)
                | K::Neg(_)
                | K::Not(_)
                | K::Binary(..)
                | K::Builtin(Builtin::Len, _)
                | K::IsAt(..)
                | K::IsDone(_)
        )
    });
    plain
}

/// A `possible` rule that no state satisfies.
struct Goal<'e> {
    parts: Vec<&'e E>,
    frame: usize,
    /// How many of its parts, in their order, are true together in some state.
    most: AtomicUsize,
    /// Whether a part may be true in some state. Only for plain ones.
    may: Vec<AtomicBool>,
}

/// Why no state makes the conditions of these `possible` rules true. One pass
/// through the states is enough for all of them.
pub(crate) fn possible(
    m: &Model,
    ex: &Exploration,
    conditions: &[(&E, usize)],
) -> Vec<Option<String>> {
    let step = |e: &E| step_sensitive(&m.defs, e) || asks_enabled(&m.defs, e);
    let goal = |&(condition, frame): &(_, usize)| {
        let mut all = Vec::new();
        parts(condition, &mut all);
        let known = all.len() > 1 && !all.iter().any(|e| step(e));
        known.then(|| Goal {
            most: AtomicUsize::new(0),
            may: all.iter().map(|e| AtomicBool::new(!plain(e))).collect(),
            parts: all,
            frame,
        })
    };
    let goals: Vec<Option<Goal>> = conditions.iter().map(goal).collect();
    if goals.iter().any(Option::is_some) {
        par_map(ex.workers, ex.graph.states.len(), 256, |s| {
            let state = ex.graph.state(s as u32);
            for goal in goals.iter().flatten() {
                goal.look(m, &state);
            }
        });
    }
    let why = |goal: Option<Goal>| goal.and_then(|goal| goal.why(m));
    goals.into_iter().map(why).collect()
}

impl Goal<'_> {
    fn look(&self, m: &Model, state: &[Value]) {
        let is = |e: &E| holds(m, e, self.frame, state, state, &[], false);
        let mut before = true;
        for (k, (e, may)) in self.parts.iter().zip(&self.may).enumerate() {
            if !before && may.load(Ordering::Relaxed) {
                continue;
            }
            let is = is(e);
            if is != Ok(false) {
                may.store(true, Ordering::Relaxed);
            }
            if before && is != Ok(true) {
                self.most.fetch_max(k, Ordering::Relaxed);
                before = false;
            }
        }
    }

    fn why(self, m: &Model) -> Option<String> {
        let most = self.most.into_inner();
        let never = quote(m, self.parts[most].span);
        // It may be false in the other states too, which says more.
        if most == 0 || !self.may[most].load(Ordering::Relaxed) {
            return Some(format!("{never} is never true"));
        }
        let before = match most > FEW {
            true => "the parts before it".into(),
            false => {
                let all = self.parts[..most].iter().map(|e| quote(m, e.span));
                list(&all.collect::<Vec<_>>(), "and")?
            }
        };
        Some(format!(
            "some state satisfies {before}, but none of those satisfies {never}"
        ))
    }
}

/// Why no run contains the events of a `scenario`, given how far some
/// run gets.
pub(crate) fn scenario(
    m: &Model,
    ex: &Exploration,
    p: &Pattern,
    partly: &Partly,
) -> Option<String> {
    let got = partly.events;
    let text = |span| waiting::text(m, span);
    let next = format!("`{}`", text(p.spans[got])?);
    let Some(last) = got.checked_sub(1) else {
        return Some(match p.events[0] {
            EventPat::State(_) => format!("{next} is never true"),
            _ => format!("{next} never happens"),
        });
    };
    let mut before = text(p.spans[0])?;
    for (link, span) in p.links.iter().zip(&p.spans[1..got]) {
        before += &match link {
            Link::Then => " then ".into(),
            Link::Immediately => " then immediately ".into(),
            Link::Without(_, w) => format!(" then, without {}, ", text(*w)?),
        };
        before += &text(*span)?;
    }
    let before = match got > 1 && before.chars().count() > LONG {
        true => format!("event {got}, `{}`", text(p.spans[last])?),
        false => format!("`{before}`"),
    };
    // Whether the event follows at all, if not as the pattern wants it. After
    // an error nobody knows, so say only what is known.
    let follows = || {
        !matches!(
            happens_after(m, ex, &p.events[got], p.frame, &partly.states),
            Ok(false)
        )
    };
    let state = matches!(p.events[got], EventPat::State(_));
    // It may be so right after the event, where it does not count.
    let later = match p.events[got] {
        EventPat::State(_) => "is never true after a later step",
        EventPat::Send { .. } | EventPat::Receive { .. } => "never follows in a later step",
        _ => "never follows",
    };
    let never = match &p.links[last] {
        Link::Immediately if follows() => match state {
            true => "is never true after the very next step".into(),
            false => "is never the very next step".into(),
        },
        Link::Without(_, w) if follows() => format!("{later} without `{}` in between", text(*w)?),
        _ => later.into(),
    };
    Some(format!("a run can get to {before}, but {next} {never}"))
}

/// Says for each step that never happened what stops it every time.
pub(crate) fn steps(m: &Model, ex: &Exploration, covered: &mut [Covered]) {
    reasons(m, ex, covered);
    // Labels can repeat, and another step with the name may have happened.
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    for c in covered.iter() {
        *names.entry(c.place.name.clone()).or_default() += 1;
    }
    for c in covered.iter_mut().filter(|c| names[&c.place.name] > 1) {
        let read = m.sources.read(c.place.start);
        if let Some((_, Some(place))) = read {
            c.at = format!(" ({place})");
        }
    }
}

fn reasons(m: &Model, ex: &Exploration, covered: &mut [Covered]) {
    let mut never: Vec<&mut Covered> = covered.iter_mut().filter(|c| !c.happened).collect();
    if never.is_empty() {
        return;
    }
    let all: Vec<Stops> = never.iter().map(|_| Stops::default()).collect();
    // Which steps each unit could take, so that others cost nothing.
    type Own<'a> = Vec<(usize, &'a [Key])>;
    let of: Vec<(usize, Own)> = (0..m.units.len())
        .map(|u| {
            let own = never.iter().enumerate().filter(|(_, c)| {
                c.keys.iter().any(|key| match (key, &m.units[u].kind) {
                    (Key::Program(p), UnitKind::Program { prog, .. }) => p == prog,
                    (Key::Step(a, _), UnitKind::Process) => {
                        m.units[u].owner.is_some_and(|(b, _)| *a == b)
                    }
                    _ => false,
                })
            });
            (u, own.map(|(i, c)| (i, &c.keys[..])).collect())
        })
        .filter(|(_, own): &(_, Own)| !own.is_empty())
        .collect();
    par_map(ex.workers, ex.graph.states.len(), 256, |s| {
        let mut state = None;
        for (u, own) in &of {
            if own
                .iter()
                .all(|(i, _)| all[*i].many.load(Ordering::Relaxed))
            {
                continue;
            }
            let state = state.get_or_insert_with(|| ex.graph.state(s as u32));
            let Some(at) = key(m, state, *u as u32) else {
                continue;
            };
            for (i, _) in own.iter().filter(|(_, keys)| keys.contains(&at)) {
                all[*i].add(m, state, *u);
            }
        }
    });
    let whys: Vec<_> = all.iter().zip(&never).map(|(s, c)| s.why(m, c)).collect();
    drop(of);
    for (c, why) in never.iter_mut().zip(whys) {
        c.why = why;
    }
}

/// Where a step stops in all states.
#[derive(Default)]
struct Stops {
    /// One of the units that take it, with the places.
    places: Mutex<(usize, BTreeSet<Stop>)>,
    /// How often it stops.
    count: AtomicUsize,
    /// There are too many to name, or its own changes stop it.
    many: AtomicBool,
}

impl Stops {
    fn add(&self, m: &Model, state: &[Value], unit: usize) {
        let Some(new) = stops(m, state, unit) else {
            return self.many.store(true, Ordering::Relaxed);
        };
        let count = self.count.fetch_add(new.len(), Ordering::Relaxed) + new.len();
        if count > CHOICES {
            self.many.store(true, Ordering::Relaxed);
        }
        let mut known = self.places.lock().expect("no other thread panicked");
        known.0 = unit;
        known.1.extend(new);
        if known.1.len() > FEW {
            self.many.store(true, Ordering::Relaxed);
        }
    }

    fn why(&self, m: &Model, c: &Covered) -> Option<String> {
        if self.many.load(Ordering::Relaxed) {
            return None;
        }
        let (unit, places) = &*self.places.lock().expect("no other thread panicked");
        let mut whats: Vec<String> = Vec::new();
        for stop in places {
            let what = what(m, *unit, stop);
            if !whats.contains(&what) {
                whats.push(what);
            }
        }
        Some(match (list(&whats, "or"), &c.place.key) {
            (Some(whats), _) => format!("always waits {whats}"),
            (None, Key::Step(..)) => "is never reached".into(),
            (None, Key::Program(_)) => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    /// 100 states with `n` choices each.
    fn why(n: usize) -> Option<String> {
        let src = format!(
            "var x: 0..99 = 0\naction Up:\n    x = (x + 1) mod 100\n\
             action Go(k: 1..{n}):\n    when x == 100 + k\n    x = 0\n"
        );
        let report = crate::check(&src).unwrap().remove(0);
        let mut of = report.coverage.into_iter();
        of.find(|c| c.place.name == "Go").unwrap().why
    }

    #[test]
    fn a_step_with_very_many_choices_gets_no_reason() {
        assert_eq!(why(10).unwrap(), "always waits for `x == 100 + k` (line 5)");
        assert_eq!(why(11), None);
    }
}
