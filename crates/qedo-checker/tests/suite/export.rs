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

/// Runs `qedo export` with a scratch folder that holds `model.qed`.
fn export(name: &str, src: &str, args: &[&str]) -> (i32, String, String, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("qedo-export-{}-{name}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("3 cups.qed"), src).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
        .arg("export")
        .args(args)
        .current_dir(&dir)
        .output()
        .unwrap();
    let folder = |d: &Path| match std::fs::read_dir(d) {
        Ok(files) => files
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect(),
        Err(_) => vec![],
    };
    let mut files = folder(&dir.join("out"));
    files.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\\', "/");
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
        files,
    )
}

const CUPS: &str = "const N = 1
var x: 0..3 = 0
action A:
    x = (x + N) mod 4
expect \"low\": always x < 4
expect \"full\": possible x == 3
expect \"empty again\": always possible x == 0
";

#[test]
fn writes_a_module_and_a_configuration_for_each_goal() {
    let (code, out, err, files) = export("one", CUPS, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "out/M3_cups.tla\nout/M3_cups.cfg\nout/M3_cups_full.cfg\n"
    );
    assert_eq!(
        err,
        "LEFT OUT empty again: TLA+ cannot say that something stays possible\n"
    );
    assert_eq!(files, ["M3_cups.cfg", "M3_cups.tla", "M3_cups_full.cfg"]);
}

#[test]
fn module_names_are_not_those_of_tlc() {
    let dir = std::env::temp_dir().join(format!("qedo-export-{}-names", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    for (file, module) in [("Bags", "MBags"), ("bags", "bags"), ("TLC", "MTLC")] {
        let path = dir.join(format!("{file}.qed"));
        std::fs::write(&path, CUPS).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
            .args(["export", "--tla", path.to_str().unwrap(), "--out"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(dir.join(format!("{module}.tla")).exists(), "{module}");
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn numbers_the_modules_of_a_sweep() {
    let src = CUPS.replace("expect \"full\"", "check:\n    N in 1..2\nexpect \"full\"");
    let (code, _, err, files) = export("sweep", &src, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        files,
        [
            "M3_cups_1.cfg",
            "M3_cups_1.tla",
            "M3_cups_1_full.cfg",
            "M3_cups_2.cfg",
            "M3_cups_2.tla",
            "M3_cups_2_full.cfg"
        ]
    );
}

#[test]
fn says_which_step_has_no_translation() {
    let src = "var x: 0..1 = 0
var row: list of 0..1 max 40 = []
action A:
    for r in row:
        x = r
";
    let (code, out, err, files) = export("no", src, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(
        err,
        "UNSUPPORTED 3 cups.qed:4: a loop inside one step may go through at most 32 elements here\n"
    );
    assert!(files.is_empty());
}

#[test]
fn reports_mistakes_in_the_model_and_the_command() {
    let usage = include_str!("../../src/bin/qedo/usage.txt");
    let bad = CUPS.replace("x < 4", "y < 4");
    let (code, _, err, _) = export("name", &bad, &["--tla", "3 cups.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: `y` is not defined"), "{err}");
    let (code, _, err, _) = export("syntax", "var x\n", &["--tla", "3 cups.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: "), "{err}");
    let (code, _, err, _) = export("file", CUPS, &["--tla", "none.qed"]);
    assert_eq!(code, 2);
    assert!(err.contains("none.qed"), "{err}");
    let wrong: [&[&str]; 4] = [
        &["3 cups.qed"],
        &["--tla"],
        &["--tla", "3 cups.qed", "3 cups.qed"],
        &["--tla", "3 cups.qed", "--other"],
    ];
    for args in wrong {
        let (code, _, err, _) = export("usage", CUPS, args);
        assert_eq!((code, err.as_str()), (2, usage), "{args:?}");
    }
    // The folder's name is taken by a file.
    let args = ["--tla", "3 cups.qed", "--out", "3 cups.qed"];
    let (code, _, err, _) = export("taken", CUPS, &args);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("ERROR cannot write 3 cups.qed/M3_cups.tla: "),
        "{err}"
    );
}
