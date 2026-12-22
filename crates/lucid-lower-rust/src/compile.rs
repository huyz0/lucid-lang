//! Runs rustc or cargo.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

pub struct Output {
    pub mir: String,
    /// The directory that paths in `mir` are relative to.
    pub root: PathBuf,
    /// The first file of the crate.
    pub source: PathBuf,
}

/// Overflow checks show where a sum may not fit. The translation covers
/// builds with and without them. `debug_assert!` is left out as in a release.
const FLAGS: [&str; 6] = [
    "-Coverflow-checks=on",
    "-Copt-level=0",
    "-Cdebug-assertions=off",
    "-Zub-checks=no",
    "-Zmir-include-spans=on",
    "-Awarnings",
];

fn run(cmd: &mut Command) -> Result<String, String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.output().map_err(|e| format!("{name}: {e}"))?;
    if !out.status.success() {
        let errors = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{name}: {}", errors.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn compile(file: &Path) -> Result<Output, String> {
    let file = file
        .canonicalize()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let manifest = file
        .ancestors()
        .map(|dir| dir.join("Cargo.toml"))
        .find(|path| path.is_file());
    match manifest {
        Some(manifest) => package(&file, &manifest),
        None => single(&file),
    }
}

/// A file that belongs to no package.
fn single(file: &Path) -> Result<Output, String> {
    let root = file.parent().unwrap_or(Path::new("/")).to_owned();
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("lucid-{}-{count}.mir", std::process::id()));
    let result = run(Command::new("rustc")
        .current_dir(&root)
        .env("RUSTC_BOOTSTRAP", "1")
        .args([
            "--crate-type=lib",
            "--crate-name=lucid_input",
            "--edition=2021",
        ])
        .args(FLAGS)
        .arg(format!("--emit=mir={}", out.display()))
        // Paths in the output are like the one given here.
        .arg(file.file_name().unwrap_or_default()));
    let mir = fs::read_to_string(&out);
    // It does not exist after an error.
    let _ = fs::remove_file(&out);
    result?;
    Ok(Output {
        mir: mir.map_err(|e| format!("{}: {e}", out.display()))?,
        root,
        source: file.to_owned(),
    })
}

/// The target of the package that contains the file.
struct Target {
    name: String,
    flags: Vec<String>,
    source: PathBuf,
}

fn target(metadata: &serde_json::Value, file: &Path, manifest: &Path) -> Option<Target> {
    let package = metadata["packages"]
        .as_array()?
        .iter()
        .find(|p| p["manifest_path"].as_str().map(Path::new) == Some(manifest))?;
    let mut found: Option<Target> = None;
    for target in package["targets"].as_array()? {
        let name = target["name"].as_str()?;
        let source = PathBuf::from(target["src_path"].as_str()?);
        let kind = target["kind"][0].as_str()?;
        let flags = match kind {
            "bin" | "example" | "test" | "bench" => vec![format!("--{kind}"), name.into()],
            "custom-build" => continue,
            _ => vec!["--lib".into()],
        };
        let near = file.starts_with(source.parent()?);
        // The library wins over a program in the same directory.
        let better = source == file || (near && (kind.ends_with("lib") || found.is_none()));
        if better && found.as_ref().is_none_or(|f| f.source != file) {
            found = Some(Target {
                name: name.into(),
                flags,
                source,
            });
        }
    }
    found
}

fn package(file: &Path, manifest: &Path) -> Result<Output, String> {
    let metadata = run(Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version=1"])
        .arg("--manifest-path")
        .arg(manifest))?;
    let metadata: serde_json::Value = serde_json::from_str(&metadata).map_err(|e| e.to_string())?;
    let target = target(&metadata, file, manifest).ok_or_else(|| {
        format!(
            "no target of {} contains {}",
            manifest.display(),
            file.display()
        )
    })?;
    let dir = |key: &str| {
        metadata[key]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| format!("cargo metadata has no {key}"))
    };
    let build = dir("target_directory")?.join("lucid");
    let name = target.name.replace('-', "_");
    let out = build.join(format!("{}{}.mir", target.flags[0], name));
    run(Command::new("cargo")
        .arg("rustc")
        .arg("--manifest-path")
        .arg(manifest)
        .arg("--target-dir")
        .arg(&build)
        .args(&target.flags)
        .arg("--")
        .args(FLAGS)
        .arg(format!("--emit=mir={}", out.display()))
        // The compiler prints line numbers only for the crate named here.
        .env("RUSTC_BOOTSTRAP", &name))?;
    Ok(Output {
        mir: fs::read_to_string(&out).map_err(|e| format!("{}: {e}", out.display()))?,
        root: dir("workspace_root")?,
        source: target.source,
    })
}
