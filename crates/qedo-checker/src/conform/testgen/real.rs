//! The states that the steps of a test really lead to. The graph keeps one
//! state for all that differ only in variables under `ignore`, with the values
//! that it met first. The way that it took to a state gives just these values,
//! but any other step may lead to other ones.

use super::{Calls, Path, Taken};
use crate::exec::{call, Outcome};
use crate::explore::State;
use crate::ignored::same;
use crate::ir::Model;

/// A path with the real states along it.
pub(super) struct Run {
    pub path: Path,
    pub states: Vec<State>,
}

/// Finds the real states.
pub(super) struct Real<'a> {
    calls: &'a Calls<'a>,
    /// With `ignore`, the model without a bound for `int`: that ends only the
    /// search, and ignored variables may go on from there.
    pub m: Model,
    ignores: bool,
}

impl<'a> Real<'a> {
    pub fn new(calls: &'a Calls<'a>) -> Self {
        let mut m = calls.m.clone();
        let ignores = !m.settings.ignored().is_empty();
        if ignores {
            m.settings.int_bound = (i64::MIN, i64::MAX);
        }
        Real { calls, m, ignores }
    }

    /// The run to state `s` of the graph.
    pub fn run_to(&self, s: u32) -> Run {
        let path = self.calls.path_to(s);
        let states = path.iter().map(|(s, _)| self.calls.g.state(*s)).collect();
        Run { path, states }
    }

    /// The run to state `s` of the graph and then along one of the steps from it.
    pub fn run_with(&self, s: u32, to: u32, step: Taken) -> Run {
        let mut run = self.run_to(s);
        let possible = self.extend(&mut run, to, step);
        assert!(possible, "the graph has the step from this state");
        run
    }

    /// Adds a step to a run, if it is possible there.
    pub fn extend(&self, run: &mut Run, to: u32, step: Taken) -> bool {
        let from = run.states.last().expect("a run has a state");
        let next = match self.ignores {
            true => self.next(from, to, step),
            false => Some(self.calls.g.state(to)),
        };
        let possible = next.is_some();
        if let Some(state) = next {
            run.path.push((to, Some(step)));
            run.states.push(state);
        }
        possible
    }

    /// Where the step leads from a real state.
    fn next(&self, from: &State, to: u32, step: Taken) -> Option<State> {
        let kept = self.calls.g.state(to);
        let events = &self.calls.g.events[step.ev as usize].0;
        let unit = step.unit as usize;
        let outcomes = call(&self.m, from, unit, self.calls.args(unit, step.args));
        outcomes.into_iter().find_map(|outcome| match outcome {
            Outcome::Next {
                state, events: e, ..
            } if e == *events && same(&self.m, &state, &kept) => Some(state.into()),
            _ => None,
        })
    }
}
