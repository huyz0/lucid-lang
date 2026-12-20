//! Golden tests: every model below is checked and its full report (or its
//! error messages) compared with a saved `.out` file.
//!
//! - `tests/cases/*.lucid`: small models, one or two features each, with the
//!   expected output next to them.
//! - the 26 classic models ported in `lucid-core/tests/scenarios`, with
//!   expected output in `tests/expected/`.
//! - the models mirrored in TLA+ in `tests/tlc` (see `cross_check.py`).
//!
//! Run with `UPDATE_GOLDEN=1` to rewrite the `.out` files after a deliberate
//! change, then review the diff.

use std::path::{Path, PathBuf};

/// Models too slow for an unoptimised build; checked in release runs only.
const SLOW: &[&str] = &["paxos"];

fn output(src: &str, workers: usize) -> String {
    let opts = lucid_checker::explore::Options {
        workers,
        ..Default::default()
    };
    match lucid_checker::check_with(src, &opts) {
        Ok(reports) => reports.iter().map(lucid_checker::render).collect(),
        Err(diags) => diags
            .iter()
            .map(|d| format!("{}\n", d.render(src)))
            .collect(),
    }
}

fn lucid_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "lucid"))
        .collect();
    files.sort();
    files
}

/// Checks each model in `dir` against `<expected>/<name>.out`, in parallel,
/// with one worker thread and with three (which must not change anything).
fn golden(dir: &str, expected: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join(dir);
    let expected = root.join(expected);
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let files: Vec<PathBuf> = lucid_files(&dir)
        .into_iter()
        .filter(|p| {
            let name = p.file_stem().unwrap().to_str().unwrap();
            !(cfg!(debug_assertions) && SLOW.contains(&name))
        })
        .collect();
    assert!(!files.is_empty(), "no models in {}", dir.display());
    let failures: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = files
            .iter()
            .map(|path| {
                let expected = &expected;
                s.spawn(move || {
                    let src = std::fs::read_to_string(path).unwrap();
                    let got = output(&src, 1);
                    let name = path.file_stem().unwrap().to_str().unwrap();
                    let out = expected.join(format!("{name}.out"));
                    if update {
                        std::fs::write(&out, &got).unwrap();
                        return None;
                    }
                    let want = std::fs::read_to_string(&out).unwrap_or_default();
                    let threads = if got == want { output(&src, 3) } else { got };
                    (threads != want).then(|| {
                        format!("--- {name}: expected\n{want}\n--- {name}: got\n{threads}")
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().unwrap())
            .collect()
    });
    assert!(
        failures.is_empty(),
        "{} model(s) changed output (UPDATE_GOLDEN=1 to accept):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn cases() {
    golden("tests/cases", "tests/cases");
}

#[test]
fn scenarios() {
    golden("../lucid-core/tests/scenarios", "tests/expected");
}

#[test]
fn tlc_mirrors() {
    golden("tests/tlc", "tests/tlc");
}
