//! `qedo induct`: its output, and that the checker agrees with each proof.
#![cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn qedo(args: &[&str]) -> Output {
    let mut dirs: Vec<PathBuf> = vec![];
    // The mutation job keeps the solver off `PATH`, and names its directory.
    dirs.extend(std::env::var_os("QEDO_TEST_SOLVER").map(PathBuf::from));
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    command.args(args).current_dir(root());
    command.env("PATH", std::env::join_paths(dirs).unwrap());
    command.output().unwrap()
}

fn induct(args: &[&str]) -> (Option<i32>, String, String) {
    let out = qedo(&[&["induct"], args].concat());
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

const LOCK: &str = "examples/lock.qed";
const ALONE: &str = "crates/qedo-induct/tests/models/lock_alone.qed";
const BROKEN: &str = "crates/qedo-induct/tests/models/broken.qed";

#[test]
fn a_proof_for_every_size() {
    let want = "examples/lock.qed, for every N\nPROVED one at a time\n\
        PROVED the holder works\nPROVED no step fails\nPROVED a step is always possible\n";
    assert_eq!(induct(&[LOCK]), (Some(0), want.into(), String::new()));
    let bank = induct(&["examples/bank.qed"]);
    assert_eq!(bank.0, Some(0));
    assert!(bank
        .1
        .starts_with("examples/bank.qed, for this size\nPROVED"));
    assert!(bank.1.contains(
        "\nnot covered: Bob can get everything: \
         a proof by induction does not cover what is possible\n"
    ));
}

#[test]
fn a_rule_without_a_proof() {
    let (code, out, _) = induct(&[ALONE, "--timeout-ms", "5000"]);
    assert_eq!(code, Some(2));
    assert!(
        out.contains("NOT PROVED one at a time\n    with N = 2\n    before: "),
        "{out}"
    );
    assert!(out.contains("\n    step:   Worker["), "{out}");
    assert!(out.contains("A state shown under NOT PROVED"), "{out}");
    // Two workers are needed to break the rule.
    let (code, out, _) = induct(&[ALONE, "--max-size", "1"]);
    assert_eq!(code, Some(2));
    assert!(
        out.contains("UNKNOWN one at a time: it may fail, but no example at a small size does\n"),
        "{out}"
    );
}

#[test]
fn a_rule_that_starts_broken() {
    let (code, out, _) = induct(&[BROKEN]);
    assert_eq!(code, Some(1));
    assert!(
        out.contains("BROKEN starts busy: not true at the start\n    with N = 1\n"),
        "{out}"
    );
}

#[test]
fn questions_go_to_files() {
    let dir = std::env::temp_dir().join(format!("qedo-induct-{}", std::process::id()));
    let (code, _, _) = induct(&[LOCK, "--smt-out", dir.to_str().unwrap()]);
    assert_eq!(code, Some(0));
    let count = std::fs::read_dir(&dir).unwrap().count();
    // Each question has a file of its own.
    let last = dir.join(format!("{:04}.smt2", count - 1));
    assert!(
        count > 5
            && std::fs::read_to_string(last)
                .unwrap()
                .contains("(check-sat)")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn mistakes_are_reported() {
    for args in [
        &[][..],
        &[LOCK, "--max-size", "0"],
        &[LOCK, "--timeout-ms", "0"],
        &[LOCK, "--max-size", "9"],
        &[LOCK, BROKEN],
    ] {
        let (code, _, err) = induct(args);
        assert_eq!(code, Some(2), "{args:?}");
        assert!(err.contains("usage"), "{args:?}: {err}");
    }
    let pools = "crates/qedo-checker/tests/cases/pools.qed";
    let (code, _, err) = induct(&[pools]);
    let line = std::fs::read_to_string(format!("../../{pools}")).unwrap();
    let line = 1 + line.lines().position(|l| l.contains(" pool ")).unwrap();
    let why = format!("UNSUPPORTED {pools}:{line}: induction does not support pools yet\n");
    assert_eq!((code, err), (Some(2), why));
    let (code, _, err) = induct(&["examples/none.qed"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("examples/none.qed"), "{err}");
    let (code, _, err) = induct(&["crates/qedo-checker/tests/cases/errors_types.qed"]);
    assert_eq!(code, Some(2));
    assert!(err.starts_with("error: "), "{err}");
}

#[test]
fn a_missing_solver_is_an_error() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    let out = command
        .args(["induct", LOCK])
        .env("PATH", "")
        .current_dir(root())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .starts_with("ERROR z3: "));
}

/// The patterns and the examples that refine them hold for every size.
#[test]
fn patterns_and_their_examples_are_proved() {
    let mut proved = 0;
    for dir in ["crates/qedo-core/src/patterns", "examples/patterns"] {
        for entry in std::fs::read_dir(root().join(dir)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let (code, out, err) = induct(&[&format!("{dir}/{name}")]);
            assert_eq!(code, Some(0), "{name}: {out}{err}");
            assert!(!out.contains("not covered"), "{name}: {out}");
            proved += 1;
        }
    }
    assert_eq!(proved, 16);
}

/// The rules that `qedo check` found to fail.
fn failures(file: &str) -> Vec<String> {
    let out = qedo(&["check", "--time-limit", "20s", file]);
    let text = String::from_utf8(out.stdout).unwrap();
    let failed = text.lines().filter_map(|l| l.trim().strip_prefix("✗ "));
    let name = |line: &str| match line {
        l if l.starts_with("no runtime errors") => "no step fails".to_owned(),
        l if l.starts_with("no deadlock") => "a step is always possible".into(),
        l => l.split('"').nth(1).unwrap_or_default().into(),
    };
    failed.map(name).collect()
}

/// Whatever induction proves must hold in every state the checker visits.
#[test]
fn the_checker_agrees_with_each_proof() {
    // Too slow for each mutant. The check job runs it.
    if std::env::var_os("QEDO_TEST_SOLVER").is_some() {
        return;
    }
    let dirs = [
        "examples",
        "examples/patterns",
        "crates/qedo-core/src/patterns",
        "skills/qedo/examples",
        "crates/qedo-checker/tests/cases",
        "crates/qedo-checker/tests/conform",
        "crates/qedo-core/tests/models",
        "crates/qedo-core/tests/scenarios",
        "crates/qedo-induct/tests/models",
    ];
    let mut files = vec![];
    for dir in dirs {
        for entry in std::fs::read_dir(root().join(dir)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if name.ends_with(".qed") && !name.starts_with("errors") {
                files.push(format!("{dir}/{name}"));
            }
        }
    }
    let (next, proofs) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (_, out, err) = induct(&[file, "--timeout-ms", "2000"]);
                    assert!(
                        !err.contains("ERROR") && !err.contains("panicked"),
                        "{file}: {err}"
                    );
                    let proved: Vec<_> = out
                        .lines()
                        .filter_map(|l| l.strip_prefix("PROVED "))
                        .collect();
                    if proved.is_empty() {
                        continue;
                    }
                    proofs.fetch_add(proved.len(), Ordering::Relaxed);
                    for name in failures(file) {
                        assert!(!proved.contains(&name.as_str()), "{file}: {name}");
                    }
                }
            });
        }
    });
    assert!(proofs.into_inner() > 150);
}

/// Runs a model that is not in a file yet.
fn induct_text(name: &str, src: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let file = format!("qedo-induct-{name}-{}.qed", std::process::id());
    let path = std::env::temp_dir().join(file);
    std::fs::write(&path, src).unwrap();
    let out = induct(&[&[path.to_str().unwrap()], args].concat());
    std::fs::remove_file(&path).unwrap();
    out
}

#[test]
fn an_example_at_a_size_of_the_check() {
    let src =
        "const N = 4\nassume N >= 4\nvar n: 0..9 = 0\nactor W count N:\n    action Go:\n        \
               when n < 9\n        n = n + 1\nexpect \"r\": always n < 5\n\
               check:\n    N in 4..5\n    deadlock off\n";
    let (code, out, _) = induct_text("sizes", src, &[]);
    assert_eq!(code, Some(2));
    assert!(out.contains("NOT PROVED r\n    with N = 4\n"), "{out}");
    // An explicit limit stays the limit.
    let (code, _, err) = induct_text("sizes", src, &["--max-size", "3"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("no initial state at a small size"), "{err}");
}

/// Only one start breaks the rule, and the checker must read all of it.
const FREE_START: &str = r#"type Color = red | green
type Msg = Hi(n: 0..2, who: Color) | Bye
type R = {b: 0..1, a: Color}
const N = 2
actor Keyed in {red, green}:
    var k: 0..1 = any
actor Alone:
    var o: Keyed = any
actor P count N (may crash):
    var n: 0..2 = any
    process:
        then first
        n = 1
channel box per P: Msg max 1
channel net: Msg max 2
var c: Color or none = any
var m: Msg = any
var r: R = any
var t: (0..1, Color) = any
var s: set of 0..2 = any
var f: map Color to 0..1 = any
var l: list of 0..1 max 2 = any
var p: P = any
assume c != green and N >= 2
expect "rule": always not (c == red and m == Hi(n: 2, who: green) and r.a == green and r.b == 1 and t == (1, green) and s == {0, 2} and f == {red: 0, green: 1} and l == [1, 0] and p == P[2] and P[2].n == 2 and Keyed[green].k == 1 and Alone.o == Keyed[green])
check:
    N in 1..2
"#;

#[test]
fn a_broken_start_is_confirmed() {
    let (code, out, _) = induct_text("free", FREE_START, &[]);
    assert_eq!(code, Some(1), "{out}");
    let start = "BROKEN rule: not true at the start\n    with N = 2\n    state: c = red, ";
    assert!(out.contains(start), "{out}");
    // The formulas allow this start, but the checker has an error there.
    let src = "var x: 0..2 = any\naction A:\n    x = x\n\
               assume x == 1 or (some i in {1, 2}: i / x > 5)\nexpect \"r\": always x == 1\n";
    let (code, out, _) = induct_text("error", src, &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains("UNKNOWN r: the checker does not confirm the example"),
        "{out}"
    );
}
