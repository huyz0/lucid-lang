//! Golden tests: every model below is checked and its full report (or its
//! error messages) compared with a saved `.out` file.
//!
//! - `tests/cases/*.qed`: small models, one or two features each, with the
//!   expected output next to them.
//! - the 26 classic models ported in `qedo-core/tests/scenarios`, with
//!   expected output in `tests/expected/`.
//! - the models mirrored in TLA+ in `tests/tlc` (see `cross_check.py`), and
//!   the ports of official TLA+ examples (see `cross_check_examples.py`).
//!
//! Run with `UPDATE_GOLDEN=1` to rewrite the `.out` files after a deliberate
//! change, then review the diff.

use std::path::{Path, PathBuf};

/// Models too slow for an unoptimised build; checked in release runs only.
/// All but `paxos` are also checked by `cross_check_examples.py` in CI.
const SLOW: &[&str] = &[
    "paxos",
    "barriers",
    "chameneos",
    "game_of_life",
    "key_value_store",
    "sliding_puzzle",
];

fn output(path: &Path, src: &str, workers: usize) -> String {
    let dir = path.parent().unwrap().to_owned();
    let load = move |name: &str| std::fs::read_to_string(dir.join(name)).map_err(|e| e.to_string());
    let opts = qedo_checker::explore::Options {
        workers,
        load: Some(std::sync::Arc::new(load)),
        ..Default::default()
    };
    match qedo_checker::check_with(src, &opts) {
        Ok(reports) => reports.iter().map(qedo_checker::render).collect(),
        Err(diags) => diags
            .iter()
            .map(|d| format!("{}\n", d.render(src)))
            .collect(),
    }
}

pub fn qedo_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "qed"))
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
    let files: Vec<PathBuf> = qedo_files(&dir)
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
                    let got = output(path, &src, 1);
                    let name = path.file_stem().unwrap().to_str().unwrap();
                    let out = expected.join(format!("{name}.out"));
                    if update {
                        std::fs::write(&out, &got).unwrap();
                        return None;
                    }
                    let want = std::fs::read_to_string(&out).unwrap_or_default();
                    let threads = if got == want {
                        output(path, &src, 3)
                    } else {
                        got
                    };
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
    golden("../qedo-core/tests/scenarios", "tests/expected");
}

#[test]
fn tlc_mirrors() {
    golden("tests/tlc", "tests/tlc");
}

#[test]
fn tla_examples() {
    golden("tests/tlc/examples", "tests/tlc/examples");
}
