//! The runs that are shown when a model has variables to `ignore`.
//!
//! The search takes states that differ only in ignored variables for one state,
//! and keeps the values that it met first. So a path through its graph can join
//! steps that never follow each other. Here all real runs that take the steps
//! of such a path are followed at once, and one of them is shown.
use crate::exec::{successors, Outcome};
use crate::explore::{State, Trace, TraceStep};
use crate::ir::*;
use crate::symmetry::found;
use crate::value::Value;
use std::collections::HashSet;

/// At most this many real states are followed for each step.
const WIDTH: usize = 1_000;
/// At most this many are looked at to see whether a run can repeat forever.
const TOTAL: usize = 100_000;

/// A step of a real run.
struct Real {
    step: TraceStep,
    /// The position of the step before it, among those before.
    before: usize,
    /// The error that it makes in the rule.
    why: Option<String>,
}

/// A real run with the steps of `t`, a path through the graph of a model
/// without symmetry reduction. The last step does what was found for `rule`,
/// and a run that repeats can do so forever.
///
/// An error if there is none. It says why.
pub fn real_run(m: &Model, t: &Trace, rule: Option<&Instance>) -> Result<Trace, String> {
    let steps = &t.steps;
    // The search stops at a bound for `int`, but the model does not have it.
    let mut free = m.clone();
    free.settings.int_bound = (i64::MIN, i64::MAX);
    let start = steps.iter().take(1).map(|step| Real {
        step: step.clone(),
        before: 0,
        why: None,
    });
    // The real states after each step, with the values of the graph first.
    let mut all: Vec<Vec<Real>> = vec![start.collect()];
    let mut cut = false;
    for (i, step) in steps.iter().enumerate().skip(1) {
        let rule = rule.filter(|_| i + 1 == steps.len());
        let next = follow((m, &free), &all[i - 1], t, step, rule, &mut cut);
        if next.is_empty() {
            let reason = reason(&free, &all[i - 1], step, cut);
            return Err(format!("step {i} is not possible with {reason}"));
        }
        all.push(next);
    }
    let mut shown = 0;
    if let Some(start) = t.loop_start {
        // The states where the loop starts again, over and over.
        let again = &steps[start + 1..];
        let mut seen: HashSet<State> = HashSet::new();
        seen.extend(all[start].iter().map(|r| r.step.state.clone()));
        let mut left = TOTAL;
        loop {
            let ends = all.len() - 1;
            let back = |(layer, at): (usize, usize), by: usize| {
                let up = (0..by).fold(at, |at, k| all[layer - k][at].before);
                (layer - by, up)
            };
            // Whether the run to this state was in the same state at the start
            // of an earlier round, so that it can repeat what it did since.
            let repeats = |at: &usize| {
                let state = &all[ends][*at].step.state;
                let mut place = (ends, *at);
                seen.contains(state)
                    && (start..ends).step_by(again.len()).any(|_| {
                        place = back(place, again.len());
                        all[place.0][place.1].step.state == *state
                    })
            };
            let found = (0..all[ends].len()).find(repeats);
            match (found, left) {
                (None, 1..) => {}
                (at, _) => {
                    let mut place = (ends, at.unwrap_or(0));
                    while place.0 >= steps.len() {
                        place = back(place, 1);
                    }
                    shown = place.1;
                    break;
                }
            }
            seen.extend(all[ends].iter().map(|r| r.step.state.clone()));
            for step in again {
                let last = &all[all.len() - 1];
                let next = follow((m, &free), last, t, step, None, &mut cut);
                if next.is_empty() {
                    let reason = reason(&free, last, step, cut);
                    return Err(format!("it cannot repeat forever with {reason}"));
                }
                left = left.saturating_sub(next.len());
                all.push(next);
            }
        }
    }
    let mut run = vec![];
    let mut failure = t.failure.clone();
    for layer in all[..steps.len()].iter().rev() {
        let real = &layer[shown];
        failure = real.why.clone().or(failure);
        run.push(real.step.clone());
        shown = real.before;
    }
    run.reverse();
    Ok(Trace {
        steps: run,
        loop_start: t.loop_start,
        failure,
    })
}

/// The real steps from `from` that are the step `step` of `t`. The second model
/// has no bound for `int`.
fn follow(
    (m, free): (&Model, &Model),
    from: &[Real],
    t: &Trace,
    step: &TraceStep,
    rule: Option<&Instance>,
    cut: &mut bool,
) -> Vec<Real> {
    let ignored = m.settings.ignored();
    let same = |a: &[Value], b: &[Value]| {
        let mut both = (0..).zip(a.iter().zip(b));
        both.all(|(i, (x, y))| x == y || ignored.contains(&i))
    };
    let mut seen: HashSet<State> = HashSet::new();
    let mut next = vec![];
    for (before, real) in from.iter().enumerate() {
        let here = &real.step.state;
        let Some(unit) = step.unit else {
            // Nothing more happens.
            let state = here.clone();
            let step = TraceStep {
                state,
                ..step.clone()
            };
            next.push(Real {
                step,
                before,
                why: None,
            });
            continue;
        };
        for o in successors(free, here, unit as usize) {
            let Outcome::Next {
                state,
                events,
                progress,
            } = o
            else {
                continue;
            };
            if events != step.events || !same(&state, &step.state) {
                continue;
            }
            let Some(why) = found(m, t, rule, here, &state, &events, progress) else {
                continue;
            };
            let state: State = state.into();
            if seen.insert(state.clone()) {
                let step = TraceStep {
                    unit: step.unit,
                    events,
                    state,
                };
                next.push(Real { step, before, why });
            }
        }
    }
    next.sort_by_key(|r| r.step.state != step.state);
    *cut |= next.get(WIDTH).is_some();
    next.truncate(WIDTH);
    next
}

/// Why none of the states `from` allows `step`.
fn reason(m: &Model, from: &[Real], step: &TraceStep, cut: bool) -> String {
    if cut {
        return format!("the first {WIDTH} of their values that were tried");
    }
    let units = step.unit.into_iter();
    let all = units.flat_map(|u| successors(m, &from[0].step.state, u as usize));
    let mut errors: Vec<String> = all
        .filter_map(|o| match o {
            Outcome::Error(e) => Some(e.message),
            _ => None,
        })
        .collect();
    errors.sort();
    errors.dedup();
    // One of several can be about another choice than that of the step.
    match &errors[..] {
        [e] => format!("their values: {e}"),
        _ => "their values".into(),
    }
}
