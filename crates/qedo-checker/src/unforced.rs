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
}

/// A line for every reason, with the actions, processes and handlers that are
/// possible in a cycle of `states` states, without those to `leave_out`, such as
/// the ones that happen there. `possible(i, ..)` marks the units that are possible in state `i` of the cycle.
pub(crate) fn unforced(
    m: &Model,
    leave_out: &[u32],
    states: usize,
    possible: impl Fn(usize, &mut [bool]),
) -> Vec<String> {
    let mut times = vec![0; m.units.len()];
    let mut flags = vec![false; m.units.len()];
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
    for (unit, times) in m.units.iter().zip(times) {
        // A handler has no event of its own.
        let hint = match unit.kind {
            UnitKind::Process => true,
            UnitKind::Program { event, .. } => event.is_some(),
            _ => continue,
        };
        let pauses = unit.owner.filter(|&(a, _)| m.actors[a as usize].pauses);
        let why = match (unit.fairness, pauses) {
            _ if times == 0 => continue,
            (_, Some((actor, _))) => Why::Pauses(actor),
            (Fairness::Unfair, None) => Why::Unfair,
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
