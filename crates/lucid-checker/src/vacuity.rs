//! Properties that hold for no reason: `A leads to B` and `always (A implies
//! B)` say nothing in a model where `A` is never true (§4.8 of the spec).

use crate::explore::{holds, par_map, step_sensitive, Exploration, PropResult, Verdict};
use crate::ir::*;
use lucid_core::ast::BinaryOp;
use std::sync::atomic::{AtomicBool, Ordering};

/// A note for each property among `results` that holds only because its
/// condition is never true. `results` are in the order of the model's
/// properties.
pub fn notes(m: &Model, ex: &Exploration, results: &[PropResult], workers: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (p, r) in m.properties.iter().zip(results) {
        if !matches!(r.verdict, Verdict::Holds) {
            continue;
        }
        if p.instances.is_empty() {
            out.push(format!(
                "\"{}\" holds only because its `for each` has no values to go through.",
                p.name
            ));
            continue;
        }
        let never = |i: &Instance| {
            condition(m, &i.check).is_some_and(|c| !happens(m, ex, c, i.frame, workers))
        };
        if p.instances.iter().all(never) {
            out.push(format!(
                "\"{}\" holds only because its condition, the part before `implies` or `leads to`, is never true in the states explored.",
                p.name
            ));
        }
    }
    out
}

/// The `A` of `always (A implies B)` or `A leads to B`, when it looks at
/// states only.
fn condition<'m>(m: &'m Model, check: &'m Check) -> Option<&'m E> {
    let c = match check {
        Check::Invariant(E {
            k: K::Binary(BinaryOp::Implies, a, _),
            ..
        }) => a,
        Check::Ltl(Formula::Always(f)) => match &**f {
            Formula::Or(a, _) => match &**a {
                Formula::Not(a) => match &**a {
                    Formula::Atom(a) => a,
                    _ => return None,
                },
                _ => return None,
            },
            _ => return None,
        },
        _ => return None,
    };
    (!step_sensitive(&m.defs, c)).then_some(c)
}

/// Whether `c` is true (or cannot be worked out) in some explored state.
fn happens(m: &Model, ex: &Exploration, c: &E, frame: usize, workers: usize) -> bool {
    let found = AtomicBool::new(false);
    par_map(workers, ex.graph.states.len(), 256, |s| {
        if !found.load(Ordering::Relaxed) {
            let state = ex.graph.state(s as u32);
            if holds(m, c, frame, &state, &state[..], &[], false) != Ok(false) {
                found.store(true, Ordering::Relaxed);
            }
        }
    });
    found.into_inner()
}
