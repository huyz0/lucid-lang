//! Proves the rules of a Qedo model by induction.
//!
//! The checker visits every state of a model of one size. A proof by
//! induction visits none: it shows that the initial states follow the rules,
//! and that each step from any state that follows them leads to another such
//! state. A constant that the `check` block sweeps stands for every number,
//! so the proof covers every size of the model.
//!
//! A rule can be true and still not be inductive, because a state that never
//! occurs follows all the rules and leads to one that does not. [`prove`]
//! then shows that state, and another rule that excludes it helps.

#![forbid(unsafe_code)]

mod data;
mod example;
mod expr;
mod model;
mod query;
mod run;
mod smt;
mod step;
mod value;
mod z3;

pub use data::{Choice, Example, Held, Named, Part, Run, Step, Value};
pub use query::{
    prove, Answer, Limits, Outcome, Report, Together, Verdict, NO_DEADLOCK, NO_FAILURE,
};
pub use run::{find, Ask, Bounds, Found, Searched, Setting};
pub use z3::Z3;
