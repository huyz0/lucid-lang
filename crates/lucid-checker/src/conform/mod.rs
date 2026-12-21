//! Checking real code against a model (§8.5 of the spec): step events in
//! logs, trace checking (`lucid verify`) and test generation (`lucid tests`).

#[cfg(not(target_family = "wasm"))]
pub mod attach;
pub mod bind;
pub mod contracts;
pub mod events;
pub mod instrument;
pub mod jsonv;
#[cfg(not(target_family = "wasm"))]
pub mod native;
#[cfg(not(target_family = "wasm"))]
pub mod project;
#[cfg(not(target_family = "wasm"))]
pub mod proof;
pub mod schedules;
#[cfg(not(target_family = "wasm"))]
pub mod symbols;
pub mod testgen;
pub mod values;
pub mod verify;
