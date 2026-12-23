//! Walking through a model by hand: the steps that are possible in a state,
//! and the rules that a run has broken so far.
//!
//! ```
//! use qedo_checker::{compile::compile, explore::initial_states, walk};
//! let src = "var x: 0..3 = 0\naction Up:\n    when x < 3\n    x += 1\n";
//! let model = compile(src, &qedo_core::parse(src).model).unwrap().remove(0);
//! let start = walk::start(initial_states(&model).unwrap().remove(0));
//! let next = walk::choices(&model, &start.state);
//! assert_eq!(next[0].text, "Up");
//! ```

use crate::eval::{eval, Env, EvalError};
use crate::exec::{successors, Outcome};
use crate::explore::{holds, State, Trace, TraceStep};
use crate::ir::*;
use crate::report::describe_step;
use crate::value::Value;
use std::collections::HashSet;

/// One step of a run, and whether it was marked `(progress)`.
#[derive(Clone, Debug)]
pub struct Taken {
    pub step: TraceStep,
    pub progress: bool,
}

impl std::ops::Deref for Taken {
    type Target = TraceStep;
    fn deref(&self) -> &TraceStep {
        &self.step
    }
}

/// The start of a run.
pub fn start(state: Vec<Value>) -> Taken {
    Taken {
        step: TraceStep {
            unit: None,
            events: vec![],
            state: state.into(),
        },
        progress: false,
    }
}

/// A step that is possible in a state.
#[derive(Clone, Debug)]
pub struct Choice {
    pub unit: u32,
    /// Who does what, as in a trace.
    pub text: String,
    /// The step, or why trying it goes wrong.
    pub result: Result<Taken, String>,
}

/// Every step that is possible in a state, in a fixed order, each once.
pub fn choices(m: &Model, state: &State) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    for unit in 0..m.units.len() {
        let mut seen = HashSet::new();
        for outcome in successors(m, state, unit) {
            let unit = unit as u32;
            let choice = match outcome {
                Outcome::Next {
                    state,
                    events,
                    progress,
                } => Choice {
                    unit,
                    text: describe_step(m, Some(unit), &events),
                    result: Ok(Taken {
                        step: TraceStep {
                            unit: Some(unit),
                            events,
                            state: state.into(),
                        },
                        progress,
                    }),
                },
                Outcome::Error(e) => failed(m, unit, e.message),
                Outcome::IntBound => {
                    failed(m, unit, "an `int` leaves the range that is checked".into())
                }
            };
            let effect = choice
                .result
                .as_ref()
                .map(|t| (t.state.clone(), t.events.clone()));
            if seen.insert(effect.map_err(String::clone)) {
                out.push(choice);
            }
        }
    }
    out
}

/// The steps of a counterexample or witness, as if they were taken one by one.
pub fn replay(m: &Model, trace: &Trace) -> Vec<Taken> {
    let before = std::iter::once(None).chain(trace.steps.iter().map(Some));
    let steps = trace.steps.iter().zip(before).map(|(step, before)| {
        let same = |c: &Choice| match &c.result {
            Ok(t) => t.progress && t.events == step.events && t.state == step.state,
            Err(_) => false,
        };
        let choices = before.map_or(vec![], |before| choices(m, &before.state));
        Taken {
            step: step.clone(),
            progress: choices.iter().any(same),
        }
    });
    steps.collect()
}

fn failed(m: &Model, unit: u32, why: String) -> Choice {
    Choice {
        unit,
        text: m.units[unit as usize].name.clone(),
        result: Err(why),
    }
}

/// The rules about single states and steps that the last step of a run
/// breaks. See [`unjudged`] for the others.
pub fn broken(m: &Model, run: &[Taken]) -> Vec<String> {
    let Some((last, before)) = run.split_last() else {
        return vec![];
    };
    let prev = before.last().unwrap_or(last);
    let mut out = Vec::new();
    for p in &m.properties {
        for inst in &p.instances {
            let state: &[Value] = &last.state;
            let held = match &inst.check {
                Check::Conserved(e) => value(m, e, inst.frame, &prev.state)
                    .and_then(|was| Ok(was == value(m, e, inst.frame, state)?)),
                Check::Start(_) if !before.is_empty() => continue,
                Check::Invariant(rule) | Check::Start(rule) => holds(
                    m,
                    rule,
                    inst.frame,
                    &prev.state,
                    state,
                    &last.events,
                    last.progress,
                ),
                _ => continue,
            };
            let name = match inst.binding.as_str() {
                "" => format!("\"{}\"", p.name),
                binding => format!("\"{}\" (for {binding})", p.name),
            };
            match held {
                Ok(true) => {}
                Ok(false) => out.push(name),
                Err(e) => out.push(format!("{name}: {}", e.message)),
            }
        }
    }
    out
}

fn value(m: &Model, e: &E, frame: usize, state: &[Value]) -> Result<Value, EvalError> {
    eval(&Env::new(m, state), e, &mut vec![Value::None; frame])
}

/// The rules that [`broken`] does not look at, because one step does not
/// show whether they are broken: rules about whole runs, and about what can
/// happen in some run.
pub fn unjudged(m: &Model) -> Vec<&str> {
    let needs_check = |p: &&Property| {
        p.instances.iter().any(|inst| {
            !matches!(
                inst.check,
                Check::Invariant(_) | Check::Start(_) | Check::Conserved(_)
            )
        })
    };
    let rules = m.properties.iter().filter(needs_check);
    rules.map(|p| p.name.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::initial_states;

    fn model(src: &str) -> Model {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        crate::compile::compile(src, &parsed.model)
            .unwrap()
            .remove(0)
    }

    fn begin(m: &Model) -> Taken {
        start(initial_states(m).unwrap().remove(0))
    }

    fn texts(choices: &[Choice]) -> Vec<String> {
        let show = |c: &Choice| match &c.result {
            Ok(taken) => format!("{} -> {:?}", c.text, taken.state),
            Err(why) => format!("{}: {why}", c.text),
        };
        choices.iter().map(show).collect()
    }

    #[test]
    fn choices_are_listed_once_and_say_what_goes_wrong() {
        let m = model(
            "var x: 0..2 = 0\nvar n: int = 8\n\
             action Set:\n    pick v from {1, 2}\n    pick w from {1, 2}\n    x = v\n\
             action Bad:\n    pick v from {1, 2}\n    x = 7\n\
             action Far:\n    n += 1\n\
             action Off:\n    when x == 1\n    x = 0\n",
        );
        let first = begin(&m);
        assert_eq!((first.unit, first.progress), (None, false));
        let next = choices(&m, &first.state);
        let found = texts(&next);
        assert_eq!(found.len(), 4, "{found:?}");
        assert_eq!(found[0], "Set -> [Int(1), Int(8)]");
        assert_eq!(found[1], "Set -> [Int(2), Int(8)]");
        assert!(found[2].starts_with("Bad: "), "{found:?}");
        assert_eq!(found[3], "Far: an `int` leaves the range that is checked");
        assert_eq!(next[3].unit, 2);
        assert_eq!(next[0].result.as_ref().unwrap().unit, Some(0));
    }

    #[test]
    fn steps_that_differ_only_in_what_they_say_are_both_listed() {
        let m = model(
            "type M = A | B\nchannel c: M max 1 (drop when full)\n\
             action Go:\n    pick v from {A, B}\n    send v on c\n",
        );
        let next = choices(&m, &begin(&m).state);
        let full = &next[0].result.as_ref().unwrap().state;
        let next = choices(&m, full);
        assert_eq!(next.len(), 2, "{:?}", texts(&next));
    }

    #[test]
    fn a_trace_is_replayed_with_its_progress() {
        let src = "var x: 0..2 = 0\naction Up (progress):\n    when x == 0\n    x = 1\n\
                   action Two:\n    when x == 1\n    x = 2\nexpect \"small\": always x < 2\n";
        let report = crate::check(src).unwrap().remove(0);
        let crate::Verdict::Fails(trace) = &report.result("small").unwrap().verdict else {
            panic!("it fails");
        };
        let run = replay(&report.model, trace);
        let progress: Vec<_> = run.iter().map(|t| t.progress).collect();
        assert_eq!(progress, [false, true, false]);
        assert_eq!(run[2].state, trace.steps[2].state);
    }

    #[test]
    fn broken_rules_of_states_steps_and_the_start() {
        let m = model(
            "var x: 0..3 = 0\naction Up (progress):\n    when x < 3\n    x += 1\n\
             expect \"starts at one\": x == 1\n\
             expect \"small\": always x < 2\n\
             expect \"never grows\": always x <= was x\n\
             expect \"each\": for each i in 1..2: always x != i\n\
             expect \"no failure\": always 1 / (1 - x) != 5\n\
             expect \"reached\": possible x == 3\n\
             expect \"kept\": conserved x / 2\n\
             expect \"later\": eventually x == 3\n\
             expect \"back\": always possible x == 0\n\
             expect \"no jump\": never Up then Up\n",
        );
        assert_eq!(unjudged(&m)[..4], ["reached", "later", "back", "no jump"]);
        assert_eq!(unjudged(&m).len(), 5, "with the rule about progress");
        assert!(broken(&m, &[]).is_empty());
        let mut run = vec![begin(&m)];
        assert_eq!(broken(&m, &run), ["\"starts at one\""]);
        let step = |run: &[Taken]| {
            let state = &run.last().unwrap().state;
            choices(&m, state).remove(0).result.unwrap()
        };
        run.push(step(&run));
        assert!(run[1].progress);
        let found = broken(&m, &run);
        assert_eq!(found[..2], ["\"never grows\"", "\"each\" (for i = 1)"]);
        assert!(found[2].starts_with("\"no failure\": "), "{found:?}");
        assert_eq!(found.len(), 3);
        run.push(step(&run));
        assert_eq!(
            broken(&m, &run),
            [
                "\"small\"",
                "\"never grows\"",
                "\"each\" (for i = 2)",
                "\"kept\""
            ]
        );
    }
}
