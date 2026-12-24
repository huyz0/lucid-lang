//! Prepare host bindings: the model, and the source text that names its parts.
use super::{compile_source, model, read, Args, ExitCode};
use std::path::PathBuf;

#[cfg(not(target_family = "wasm"))]
fn binding_project(
    path: &str,
    source: &str,
    selected: Option<&str>,
) -> Result<Option<qedo_checker::conform::project::Project>, ExitCode> {
    if !super::host_source(path) && !std::path::Path::new(path).is_dir() {
        return Ok(None);
    }
    let project = super::project(path, selected)?;
    let use_root = path == source
        || std::fs::canonicalize(source)
            .is_ok_and(|s| std::fs::canonicalize(&project.path).ok() == Some(s));
    Ok(use_root.then_some(project))
}

/// The adapter for a source file with `// @qedo.` comments.
pub(super) fn adapter(args: &Args, path: &str, source: &str) -> Result<String, ExitCode> {
    let selected = args.value("--model");
    #[cfg(not(target_family = "wasm"))]
    let merged = binding_project(path, source, selected)?.map(|p| (p.model, p.bindings, p.path));
    #[cfg(target_family = "wasm")]
    let merged: Option<(String, String, PathBuf)> = None;
    let (compiled, text, host): (_, _, PathBuf) = if let Some((model, bindings, root)) = merged {
        (compile_source(path, model), bindings, root)
    } else {
        let text = read(source)?;
        (model(path, selected), text, source.into())
    };
    let (_, m) = compiled?;
    let ext = host
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    qedo_checker::conform::bind::generate(&m, ext, &text).map_err(|e| {
        eprintln!("{source}: {e}");
        ExitCode::from(2)
    })
}
