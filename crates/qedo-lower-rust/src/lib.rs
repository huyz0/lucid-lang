//! Prints one Rust method, and the functions it calls, in the format
//! described in `design/flow-format.md`.
//!
//! [`compile`] asks rustc for its mid-level representation (MIR), [`mir`]
//! reads that text and [`source`] finds the names MIR leaves out. [`lower`]
//! translates each function, and [`library`] the calls that leave the crate.
//!
//! Every local variable is a small object of its own, so that a reference to
//! a variable and a reference to a field work the same way.

mod compile;
mod library;
mod lower;
mod mir;
mod source;
mod types;

use std::path::Path;

/// Translate `method` of the struct `ty` in `file` to a flow program.
pub fn lower(file: &Path, ty: &str, method: &str) -> Result<String, String> {
    let output = compile::compile(file)?;
    let program = mir::Program::parse(&output.mir)?;
    let source = source::Source::read(&output.source)?;
    let flow = lower::Lowering::new(&program, &source, &output.root).program(ty, method)?;
    Ok(flow.to_string())
}
