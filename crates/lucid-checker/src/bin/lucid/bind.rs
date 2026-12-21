//! Prepare host bindings and protect all input files when writing output.
use super::{compile_source, model, read, Args, ExitCode};
use std::path::PathBuf;

#[cfg(not(target_family = "wasm"))]
fn binding_project(
    path: &str,
    source: &str,
    selected: Option<&str>,
    inputs: &mut Vec<PathBuf>,
) -> Result<Option<lucid_checker::conform::project::Project>, ExitCode> {
    if !super::host_source(path) && !std::path::Path::new(path).is_dir() {
        return Ok(None);
    }
    let mut project = super::project(path, selected)?;
    inputs.append(&mut project.files);
    let use_root = path == source
        || std::fs::canonicalize(source)
            .is_ok_and(|s| std::fs::canonicalize(&project.path).ok() == Some(s));
    Ok(use_root.then_some(project))
}

pub(super) fn generate(args: &Args, path: &str, source: &str) -> Result<(), ExitCode> {
    let selected = args.value("--model");
    let inputs = vec![PathBuf::from(source), PathBuf::from(path)];
    #[cfg(not(target_family = "wasm"))]
    let mut inputs = inputs;
    #[cfg(not(target_family = "wasm"))]
    let merged = binding_project(path, source, selected, &mut inputs)?
        .map(|p| (p.model, p.bindings, p.path));
    #[cfg(target_family = "wasm")]
    let merged: Option<(String, String, PathBuf)> = None;
    let (compiled, text, host) = if let Some((model, bindings, root)) = merged {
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
    let code = lucid_checker::conform::bind::generate(&m, ext, &text).map_err(|e| {
        eprintln!("{source}: {e}");
        ExitCode::from(2)
    })?;
    if let Some(out) = args.value("-o") {
        write_binding(out, &inputs, &code)
    } else {
        print!("{code}");
        Ok(())
    }
}

fn write_binding(out: &str, inputs: &[PathBuf], code: &str) -> Result<(), ExitCode> {
    if std::fs::canonicalize(out).is_ok_and(|dest| {
        inputs
            .iter()
            .any(|p| std::fs::canonicalize(p).as_ref().ok() == Some(&dest))
    }) {
        eprintln!("binding output must differ from both input files");
        return Err(ExitCode::from(2));
    }
    std::fs::write(out, code).map_err(|e| {
        eprintln!("{out}: {e}");
        ExitCode::from(2)
    })
}
