//! Checking real code against a model (§8.5 of the spec): step events in
//! logs, trace checking (`lucid verify`) and test generation (`lucid tests`).

pub mod events;
pub mod jsonv;
pub mod testgen;
pub mod values;
pub mod verify;
