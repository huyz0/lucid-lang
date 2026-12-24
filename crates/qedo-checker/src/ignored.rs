//! The runs that are shown when a model has variables to `ignore`.
//!
//! The search takes states that differ only in ignored variables for one state,
//! and keeps the values that it met first. So a path through its graph can join
//! steps that never follow each other. Here all real runs that take the steps
//! of such a path are followed at once, and one of them is shown.
use crate::exec::{successors, Outcome};
use crate::explore::{initial_states, State, Trace, TraceStep};
use crate::ir::*;
use crate::symmetry::found;
use crate::value::Value;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// At most this many real states are followed for each step.
const WIDTH: usize = 1_000;
/// To see whether a run can repeat forever, it is followed for at most this
/// many rounds.
const ROUNDS: usize = 1_000;
/// Once steps have made this many values, only one more state is followed for
/// each step, and no more rounds.
const WORK: usize = 500_000;
/// A state takes as much memory as this many values, besides its variables.
const STATE: usize = 10;
/// The same happens after this time: choices that no step takes, for example,
/// take time but make no values.
const TIME: Duration = Duration::from_secs(1);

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
    // The search stops at a bound for `int`, but the model does not have it.
    let mut free = m.clone();
    free.settings.int_bound = (i64::MIN, i64::MAX);
    // Most often the first choice will do, which takes much less time.
    let start = Instant::now();
    let run = |width| {
        let work = Work {
            m,
            free: &free,
            t,
            width,
            left: WORK,
            start,
            cut: false,
        };
        work.run(rule)
    };
    run(1).or_else(|_| run(WIDTH))
}

/// Following the real runs of a trace.
struct Work<'a> {
    m: &'a Model,
    /// The model without a bound for `int`.
    free: &'a Model,
    t: &'a Trace,
    /// At most this many real states are followed for each step.
    width: usize,
    /// What is left of [`WORK`].
    left: usize,
    start: Instant,
    /// Whether some real states were not followed.
    cut: bool,
}

impl Work<'_> {
    fn run(mut self, rule: Option<&Instance>) -> Result<Trace, String> {
        let Work { m, t, width, .. } = self;
        let steps = &t.steps;
        let first = steps.iter().take(1);
        let start = first.flat_map(|step| {
            let mut all = vec![step.state.clone()];
            if width == WIDTH {
                // The search found them, so there is no error.
                let more = initial_states(m).unwrap_or_default().into_iter();
                all.extend(more.map(State::from).filter(|s| same(m, s, &step.state)));
            }
            all.into_iter().map(|state| Real {
                step: TraceStep {
                    state,
                    ..step.clone()
                },
                before: 0,
                why: None,
            })
        });
        // The real states after each step, with the values of the graph first.
        let mut all: Vec<Vec<Real>> = vec![start.collect()];
        self.cut = all[0].get(width).is_some();
        all[0].truncate(width);
        for (i, step) in steps.iter().enumerate().skip(1) {
            let rule = rule.filter(|_| i + 1 == steps.len());
            let next = self.follow(&all[i - 1], step, rule);
            if next.is_empty() {
                let reason = self.reason(&all[i - 1], step);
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
            'rounds: for _ in 0..ROUNDS {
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
                shown = found.unwrap_or(0);
                if found.is_some() {
                    break;
                }
                seen.extend(all[ends].iter().map(|r| r.step.state.clone()));
                for step in again {
                    if self.left == 0 {
                        break 'rounds;
                    }
                    let last = &all[all.len() - 1];
                    let next = self.follow(last, step, None);
                    if next.is_empty() {
                        let reason = self.reason(last, step);
                        return Err(format!("it cannot repeat forever with {reason}"));
                    }
                    all.push(next);
                }
            }
            for layer in all[steps.len()..].iter().rev() {
                shown = layer[shown].before;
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

    /// The real steps from `from` that are the step `step` of the trace.
    fn follow(&mut self, from: &[Real], step: &TraceStep, rule: Option<&Instance>) -> Vec<Real> {
        let Work { m, free, t, .. } = *self;
        let mut seen: HashSet<State> = HashSet::new();
        let mut next = vec![];
        for (before, real) in from.iter().enumerate() {
            if self.left == 0 && before > 0 {
                self.cut = true;
                break;
            }
            if TIME.checked_sub(self.start.elapsed()).is_none() {
                self.left = 0;
            }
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
                    mut state,
                    events,
                    progress,
                } = o
                else {
                    continue;
                };
                let made: usize = here
                    .iter()
                    .zip(&mut state)
                    .map(|(old, new)| {
                        if old == new {
                            // The same value again takes no more memory.
                            *new = old.clone();
                            1
                        } else {
                            size(new)
                        }
                    })
                    .sum();
                self.left = self.left.saturating_sub(STATE).saturating_sub(made);
                if events != step.events || !same(m, &state, &step.state) {
                    continue;
                }
                let Some(why) = found(m, t, rule, here, &state, &events, progress) else {
                    continue;
                };
                let state: State = state.into();
                if seen.insert(state.clone()) {
                    let step = TraceStep {
                        state,
                        ..step.clone()
                    };
                    next.push(Real { step, before, why });
                }
            }
        }
        next.sort_by_key(|r| r.step.state != step.state);
        self.cut |= next.get(self.width).is_some();
        next.truncate(self.width);
        next
    }

    /// Why none of the states `from` allows `step`.
    fn reason(&self, from: &[Real], step: &TraceStep) -> String {
        if self.cut {
            return "those of their values that were tried".into();
        }
        let units = step.unit.into_iter();
        let all = units.flat_map(|u| successors(self.free, &from[0].step.state, u as usize));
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
            // A long one shows a value that nobody reads.
            [e] if e.get(300..).is_none() => format!("their values: {e}"),
            _ => "their values".into(),
        }
    }
}

/// Whether two states differ only in ignored variables.
fn same(m: &Model, a: &[Value], b: &[Value]) -> bool {
    let ignored = m.settings.ignored();
    let mut both = (0..).zip(a.iter().zip(b));
    both.all(|(i, (x, y))| x == y || ignored.contains(&i))
}

/// How many values `v` holds, with itself.
fn size(v: &Value) -> usize {
    let parts: usize = match v {
        Value::Variant(_, vs) | Value::Tuple(vs) | Value::List(vs) => vs.iter().map(size).sum(),
        Value::Record(fields) => fields.iter().map(|(_, v)| size(v)).sum(),
        Value::Set(vs) => vs.iter().map(size).sum(),
        Value::Map(m) => m.iter().map(|(k, v)| size(k) + size(v)).sum(),
        _ => 0,
    };
    1 + parts
}

#[cfg(test)]
mod tests {
    use super::size;
    use crate::value::Value::{self, *};

    #[test]
    fn sizes() {
        let pair = || Value::tuple(vec![Int(1), Int(2)]);
        assert_eq!(size(&None), 1);
        assert_eq!(size(&pair()), 3);
        assert_eq!(size(&Value::list(vec![pair(), Int(1)])), 5);
        assert_eq!(size(&Value::set([pair(), Int(1), Int(2)])), 6);
        assert_eq!(size(&Value::map([(Int(1), pair()), (Int(2), Int(1))])), 7);
        assert_eq!(size(&Record(vec![(0, pair()), (1, None)].into())), 5);
    }
}
