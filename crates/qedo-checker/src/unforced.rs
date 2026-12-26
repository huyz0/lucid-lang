//! What a run that repeats forever leaves out, though it could happen: the
//! fairness that a rule with `eventually` may be missing.

use crate::ir::*;
use crate::waiting::list;
use std::collections::BTreeMap;

/// So many names are written out.
const NAMES: usize = 3;

/// Why a run may leave a step out forever.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    Unfair,
    /// This actor `may pause`.
    Pauses(u32),
    /// It is not possible all the time. Only some steps can be `(strongly
    /// fair)`.
    NowAndThen {
        hint: bool,
    },
    /// Only a `fair` line is about it, and such a line does not count a step
    /// that changes nothing.
    Changes,
    /// The `fair` lines name the action, but not for this copy.
    LeftOut,
    /// This promise is kept by another step.
    Kept(usize),
    /// No change that this promise is about is possible all the time. The
    /// action itself may be: `always`.
    Rarely {
        promise: usize,
        always: bool,
    },
}

/// A line for every reason, with the actions, processes and handlers that are
/// possible in a cycle of `states` states, without those to `leave_out`, such as
/// the ones that happen there. `possible(i, ..)` marks the units, and then the
/// promises, that are possible in state `i` of the cycle. `moves` are the units
/// with a step there that changes something, and `paid` marks the promises that
/// are kept there.
pub(crate) fn unforced(
    m: &Model,
    leave_out: &[u32],
    states: usize,
    moves: &[bool],
    paid: &[bool],
    possible: impl Fn(usize, &mut [bool]),
) -> Vec<String> {
    let mut times = vec![0; m.units.len()];
    let mut flags = vec![false; paid.len()];
    for i in 0..states {
        possible(i, &mut flags);
        for (times, &now) in times.iter_mut().zip(&flags) {
            *times += usize::from(now);
        }
    }
    for &u in leave_out {
        times[u as usize] = 0;
    }
    let mut all: BTreeMap<Why, Vec<&Unit>> = BTreeMap::new();
    for ((u, unit), times) in m.units.iter().enumerate().zip(times) {
        // A handler has no event of its own.
        let hint = match unit.kind {
            UnitKind::Process => true,
            UnitKind::Program { event, .. } => event.is_some(),
            _ => continue,
        };
        let pauses = unit.owner.filter(|&(a, _)| m.actors[a as usize].pauses);
        // Every one of them allows the run, so the first says why.
        let mut promises = m.promises.iter().enumerate();
        let promise = promises.find(|(_, promise)| promise.is_about(unit));
        let why = match (unit.fairness, pauses) {
            _ if times == 0 => continue,
            _ if promise.is_some() && !moves[u] => Why::Changes,
            (Fairness::Unfair, None) if promise.is_some() => {
                let (i, promise) = promise.expect("there is one");
                // Those of one line are named together.
                let same = |other: &Promise| other.line == promise.line;
                let line = m.promises.iter().position(same).expect("this one");
                match paid[m.units.len() + i] {
                    true => Why::Kept(line),
                    false => Why::Rarely {
                        promise: line,
                        always: times == states,
                    },
                }
            }
            (_, Some((actor, _))) => Why::Pauses(actor),
            (Fairness::Unfair, None) => match m.in_promises.iter().any(|step| step.is(unit)) {
                true => Why::LeftOut,
                false => Why::Unfair,
            },
            (Fairness::Weak, None) if times < states => Why::NowAndThen { hint },
            _ => continue,
        };
        all.entry(why).or_default().push(unit);
    }
    all.iter()
        .filter_map(|(why, who)| line(m, *why, who))
        .collect()
}

/// `Kitchen.on Order`, with its line if another handler has the same name.
pub(crate) fn name(m: &Model, unit: &Unit) -> String {
    let equal = m.units.iter().filter(|other| other.name == unit.name);
    let place = match unit.kind {
        UnitKind::Program { prog, .. } if equal.count() > 1 => {
            let prog = &m.programs[prog as usize];
            // The code of a module has the span of its `use`.
            let start = prog.spans.first().unwrap_or(&prog.code[0].span);
            m.sources.read(*start).and_then(|(_, place)| place)
        }
        _ => None,
    };
    match place {
        Some(place) => format!("{} ({place})", unit.name),
        None => unit.name.clone(),
    }
}

fn line(m: &Model, why: Why, who: &[&Unit]) -> Option<String> {
    let mut names = who
        .iter()
        .take(NAMES)
        .map(|unit| name(m, unit))
        .collect::<Vec<_>>();
    if who.len() > NAMES {
        names.push(format!("{} more", who.len() - NAMES));
    }
    let names = list(&names, "and")?;
    let (it, is) = match who.len() {
        1 => ("it", "it is"),
        _ => ("them", "they are"),
    };
    let why = match why {
        Why::Unfair => format!("{is} `(unfair)`, so nothing forces {it}"),
        Why::Pauses(actor) => {
            let actor = &m.actors[actor as usize].name;
            format!("{actor} `may pause`, so nothing forces {it}")
        }
        Why::Changes => {
            let does = if who.len() == 1 {
                "it changes"
            } else {
                "they change"
            };
            format!("{does} nothing there, and `fair` counts only steps that do")
        }
        Why::LeftOut => format!("no `fair` line is about {it}, so nothing forces {it}"),
        Why::Kept(promise) => {
            let place = &m.promises[promise].place;
            format!("`fair` in {place} asks for only one of its steps, and another one happens")
        }
        Why::Rarely { promise, always } => {
            let place = &m.promises[promise].place;
            let changes = match (always, who.len()) {
                (false, _) => "",
                (true, 1) => "it changes something ",
                (true, _) => "they change something ",
            };
            format!(
                "{changes}only now and then, so `fair` in {place} does not force {it}; \
                 `strongly fair` would not allow this run"
            )
        }
        Why::NowAndThen { hint } => {
            let hint = match hint {
                true => format!("; `(strongly fair)` would force {it}"),
                false => String::new(),
            };
            format!("only now and then, so nothing forces {it}{hint}")
        }
    };
    Some(format!(
        "{names} could happen while this repeats, but {why}"
    ))
}
