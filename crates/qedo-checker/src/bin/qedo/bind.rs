//! Prepare host bindings: the model, and the source text that names its parts.
use super::{compile_source, model, read, Args, ExitCode};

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
    let merged = binding_project(path, source, selected)?.map(|p| {
        let code = (0..p.files.len()).map(|i| p.text(i).to_owned()).collect();
        (p.model, p.bindings, p.path, code, p.files)
    });
    #[cfg(target_family = "wasm")]
    let merged: Option<(
        String,
        String,
        std::path::PathBuf,
        Vec<String>,
        Vec<std::path::PathBuf>,
    )> = None;
    let (compiled, text, host, code, files) =
        if let Some((model, bindings, root, code, files)) = merged {
            (compile_source(path, model), bindings, root, code, files)
        } else {
            let text = read(source)?;
            let code = vec![text.clone()];
            (
                model(path, selected),
                text,
                source.into(),
                code,
                vec![source.into()],
            )
        };
    let (_, m) = compiled?;
    let ext = host
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    #[cfg(not(target_family = "wasm"))]
    let code = {
        let main = std::fs::read_to_string(&host).unwrap_or_default();
        qedo_checker::conform::native::with_package(&host, &main, code)
    };
    let code: Vec<_> = code.iter().map(String::as_str).collect();
    let files: Vec<_> = files.iter().map(|file| file.as_path()).collect();
    qedo_checker::conform::bind::generate_for(&m, ext, &text, &code, &files).map_err(|e| {
        eprintln!("{source}: {e}");
        ExitCode::from(2)
    })
}
