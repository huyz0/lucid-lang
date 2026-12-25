//! The states that the steps of a test really lead to. The graph keeps one
//! state for all that differ only in variables under `ignore`, with the values
//! that it met first, so a path can join steps that never follow each other.

use super::{Calls, Path};
use crate::exec::{call, Outcome};
use crate::explore::{initial_states, State};
use crate::fxhash::FxHashSet;
use crate::ignored::same;

/// At most this many real states are followed for each step.
const WIDTH: usize = 1_000;

/// Finds the real states.
pub(super) struct Real<'a> {
    calls: &'a Calls<'a>,
    /// The initial states, when some variables are ignored.
    init: Vec<State>,
}

impl<'a> Real<'a> {
    pub fn new(calls: &'a Calls<'a>) -> Result<Self, String> {
        let init = match calls.m.settings.ignored() {
            [] => Vec::new(),
            _ => initial_states(calls.m)
                .map_err(|e| e.0.message.clone())?
                .into_iter()
                .map(State::from)
                .collect(),
        };
        Ok(Real { calls, init })
    }

    /// The last of the states along the path to state `s` of the graph.
    pub fn state(&self, s: u32) -> Result<State, String> {
        if self.calls.m.settings.ignored().is_empty() {
            return Ok(self.calls.g.state(s));
        }
        let mut states = self.states(&self.calls.path_to(s))?;
        Ok(states.pop().expect("a path has a state"))
    }

    /// The states along a path. An error if no run takes these steps.
    pub fn states(&self, path: &Path) -> Result<Vec<State>, String> {
        let Calls { m, g, .. } = self.calls;
        let kept = |i: usize| g.state(path[i].0);
        if m.settings.ignored().is_empty() {
            return Ok((0..path.len()).map(kept).collect());
        }
        let first = kept(0);
        let start = self.init.iter().filter(|s| same(m, s, &first));
        // Each state with the position of the one before it in the layer before.
        let mut layers: Vec<Vec<(State, usize)>> =
            vec![start.take(WIDTH).map(|s| (s.clone(), 0)).collect()];
        for i in 1..path.len() {
            let step = path[i]
                .1
                .expect("every state after the first is reached by a step");
            let unit = step.unit as usize;
            let to = kept(i);
            let taken = &g.events[step.ev as usize].0;
            let mut seen = FxHashSet::default();
            let mut layer = Vec::new();
            for (before, (from, _)) in layers[i - 1].iter().enumerate() {
                for o in call(m, from, unit, self.calls.args(unit, step.args)) {
                    let Outcome::Next { state, events, .. } = o else {
                        continue;
                    };
                    let state = State::from(state);
                    let fits = events == *taken && same(m, &state, &to);
                    if layer.len() < WIDTH && fits && seen.insert(state.clone()) {
                        layer.push((state, before));
                    }
                }
            }
            if layer.is_empty() {
                return Err(format!(
                    "a test needs `{}` as step {i}, but it is not possible with the values that \
                     the variables under `ignore` really have; remove `ignore`",
                    m.units[unit].name
                ));
            }
            layers.push(layer);
        }
        let mut at = 0;
        let back = layers.iter().rev().map(|layer| {
            let (state, before) = &layer[at];
            at = *before;
            state.clone()
        });
        let mut states: Vec<_> = back.collect();
        states.reverse();
        Ok(states)
    }
}
