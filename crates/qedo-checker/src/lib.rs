//! The Qedo model checker.
//!
//! [`check`] parses a model, compiles it to a transition system
//! ([`ir::Model`]), explores every reachable state, and decides each
//! property: invariants, deadlock and runtime errors, `possible` and
//! `always possible`, `conserved`, event patterns and scenarios, and
//! temporal formulas under fairness (with lasso counterexamples).
//!
//! ```
//! let src = "var x: 0..3 = 0\naction Up:\n    when x < 3\n    x += 1\nexpect \"small\": always x <= 3\n";
//! let reports = qedo_checker::check(src).unwrap();
//! assert!(reports[0].all_hold() || reports[0].result("small").is_some());
//! ```
//!
//! Checking a model does no I/O unless [`explore::Options::disk`] asks for it,
//! so the same code runs in the browser. [`conform`] compares models with the
//! source code and the logs of programs, and brings in a parser per language.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod checkpoint;
mod circle;
pub mod cli;
pub mod column;
pub mod compile;
pub mod conform;
#[cfg(any(not(target_family = "wasm"), feature = "debugger"))]
pub mod debug;
#[cfg(unix)]
pub mod disk;
pub mod eval;
pub mod exec;
pub mod explore;
pub mod fxhash;
mod ignored;
pub mod infer;
pub mod ir;
pub mod json;
pub mod live;
pub mod places;
mod reads;
mod reduce;
mod relies;
pub mod report;
pub mod sorted;
pub mod store;
#[cfg(not(target_family = "wasm"))]
pub mod suggest;
pub mod symmetry;
pub mod tla;
pub mod ty;
mod unforced;
mod unreached;
mod vacuity;
pub mod value;
pub mod visit;
pub mod waiting;
pub mod walk;
#[cfg(not(target_family = "wasm"))]
pub mod witness;
mod workers;

pub use explore::{PropResult, Trace, Verdict};
pub use report::{render, Report};

use qedo_core::Diagnostic;

/// Parses, compiles and checks a model. A `check:` sweep gives one report per
/// combination of constants. Syntax and model errors come back as diagnostics.
pub fn check(src: &str) -> Result<Vec<Report>, Vec<Diagnostic>> {
    check_with(src, &explore::Options::default())
}

/// [`check`] with options: worker threads, progress reports, a stop signal.
/// The reports are the same whatever the number of workers.
pub fn check_with(src: &str, opts: &explore::Options) -> Result<Vec<Report>, Vec<Diagnostic>> {
    let load = opts.load.as_deref();
    let parsed = qedo_core::refine::parse(src, load.map(|load| load as _));
    if parsed.has_errors() {
        return Err(parsed.diagnostics);
    }
    let mut models = compile::compile(src, &parsed.model)?;
    if opts.made {
        for m in &mut models {
            std::sync::Arc::make_mut(&mut m.sources).made = true;
        }
    }
    let n = models.len();
    let folder = |d: &explore::DiskOptions, k: usize| match n {
        1 => d.dir.clone(),
        _ => d.dir.join(format!("model-{}", k + 1)),
    };
    #[cfg(unix)]
    let _claim = match &opts.disk {
        // Random runs keep nothing on disk.
        Some(d)
            if n > 1
                && models
                    .iter()
                    .any(|m| opts.engine.unwrap_or(m.settings.engine) != ir::Engine::Simulate) =>
        {
            if !d.resume {
                // If this fails, each model reports it.
                let _ = std::fs::create_dir_all(&d.dir);
            }
            let claim = disk::claim(&d.dir);
            if let Err(e) = &claim {
                if e.kind() == std::io::ErrorKind::ResourceBusy {
                    let why = format!("cannot keep states in {}: {e}", d.dir.display());
                    let refuse = |m| report::Report::failed(m, why.clone());
                    return Ok(models.into_iter().map(refuse).collect());
                }
            }
            if !d.resume {
                // This run may end before it reaches every model. Resuming it
                // must not find what an older run left for the others.
                (0..n).for_each(|k| disk::forget(&folder(d, k)));
            }
            claim.ok()
        }
        _ => None,
    };
    // Whether a model of this sweep continued from its checkpoint, which
    // shows that the directory belongs to the same source and settings.
    let mut resumed = false;
    let mut left = report::EFFORT;
    let mut reports: Vec<Report> = models
        .into_iter()
        .enumerate()
        .map(|(k, m)| match &opts.disk {
            // Each model of a sweep gets its own directory, and checkpoints
            // know the checker's version, the source and which model they
            // are for.
            Some(d) => {
                let mut d = d.clone();
                d.dir = folder(&d, k);
                let saved = d.dir.join(checkpoint::FILE).exists();
                // The earlier run ended before it reached this model.
                d.resume &= saved || !resumed;
                let version = env!("CARGO_PKG_VERSION");
                // With what `refines` stands for.
                let outline = qedo_core::outline(&parsed.model);
                let id = format!("{}\0{version}\0{k}\0{src}\0{outline}", d.model);
                d.model = store::hash(id.as_bytes());
                let opts = explore::Options {
                    disk: Some(d),
                    ..opts.clone()
                };
                let report = report::run_with(m, &opts, &mut left);
                resumed |= saved && report.error.is_none();
                report
            }
            None => report::run_with(m, opts, &mut left),
        })
        .collect();
    // Some combinations of a sweep may have nothing to check, but not all.
    if reports.iter().all(|r| r.error.is_none() && r.states == 0) {
        for r in &mut reports {
            r.error = Some(report::NO_START.into());
        }
    }
    Ok(reports)
}
