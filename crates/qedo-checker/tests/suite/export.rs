//! `qedo export --tla`: the text for each model, compared with a saved file.
//!
//! `tests/tlc/export_check.py` runs TLC on the same models and compares its
//! verdicts with Qedo's. The files in `tests/export` were written by
//! `tests/tlc/random_models.py`, and chosen because each uses something that
//! the others do not.
//!
//! Run with `UPDATE_GOLDEN=1` to rewrite the files, then compare with TLC.

use crate::golden::qedo_files;
use qedo_checker::tla;
use std::path::Path;

/// The module and configurations of every check of the model.
fn text(src: &str, name: &str) -> String {
    let parsed = qedo_core::parse(src);
    let models = match qedo_checker::compile::compile(src, &parsed.model) {
        Ok(models) if !parsed.has_errors() => models,
        _ => return String::new(),
    };
    let mut out = String::new();
    for m in &models {
        match tla::export(m, name) {
            Ok(e) => {
                out += &e.module;
                out += &format!("\n---- {name}.cfg\n{}", e.config);
                for (rule, title, config) in &e.possible {
                    out += &format!("\n---- {name}_{rule}.cfg: {title}\n{config}");
                }
                for (rule, why) in &e.left_out {
                    out += &format!("\n---- left out: {rule}: {why}\n");
                }
            }
            Err(why) => {
                let at = qedo_core::LineIndex::new(src).line_col(src, why.span.start);
                out += &format!("line {}: {}\n", at.0, why.message);
            }
        }
    }
    out
}

fn golden(dir: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let saved = root.join("tests/expected/tla");
    let mut failures = String::new();
    for path in qedo_files(&root.join(dir)) {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let got = text(&std::fs::read_to_string(&path).unwrap(), name);
        let file = saved.join(format!("{name}.tla"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            match got.is_empty() {
                true => drop(std::fs::remove_file(&file)),
                false => std::fs::write(&file, &got).unwrap(),
            }
            continue;
        }
        let want = std::fs::read_to_string(&file).unwrap_or_default();
        if got != want {
            let line = got.lines().zip(want.lines()).position(|(g, w)| g != w);
            let line = line.unwrap_or(got.lines().count().min(want.lines().count()));
            failures += &format!(
                "{name}.tla:{}: expected\n{}\ngot\n{}\n",
                line + 1,
                want.lines().nth(line).unwrap_or("(the end)"),
                got.lines().nth(line).unwrap_or("(the end)"),
            );
        }
    }
    assert!(
        failures.is_empty(),
        "the export changed (UPDATE_GOLDEN=1 to accept):\n{failures}"
    );
}

#[test]
fn cases() {
    golden("tests/cases");
}

#[test]
fn scenarios() {
    golden("../qedo-core/tests/scenarios");
}

#[test]
fn tlc_mirrors() {
    golden("tests/tlc");
}

#[test]
fn random_models() {
    golden("tests/export");
}
