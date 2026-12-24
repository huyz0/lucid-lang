//! Checking real code against a model (§8.5 of the spec): step events in
//! logs, trace checking (`qedo verify`) and test generation (`qedo tests`).

#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
pub mod attach;
pub mod bind;
pub mod contracts;
pub mod events;
mod host;
pub mod instrument;
pub mod jsonv;
#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
pub mod native;
#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
// Proofs, which use the rest of it, are not for the browser.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub mod project;
#[cfg(not(target_family = "wasm"))]
pub mod proof;
pub mod schedules;
#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
pub mod sources;
#[cfg(not(target_family = "wasm"))]
pub mod symbols;
pub mod testgen;
pub mod values;
pub mod verify;
