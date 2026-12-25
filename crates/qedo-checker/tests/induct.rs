//! `qedo induct`: its output, and that the checker agrees with each proof.
#![cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn qedo(args: &[&str]) -> Output {
    qedo_with(args, None)
}

/// The programs in `first` count before others.
fn qedo_with(args: &[&str], first: Option<&Path>) -> Output {
    let mut dirs: Vec<PathBuf> = vec![];
    dirs.extend(first.map(PathBuf::from));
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
        PROVED the holder works\nPROVED no step fails\nPROVED a step is always possible\n\n\
        Summary\n  The question for every N: is each rule true at the start, and still true after \
        any step?\n  Proved: 2 rules, `no step fails` and `a step is always possible`, for runs of \
        any length.\n";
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
    assert!(
        bank.1
            .contains("\n  Not covered, so still unknown: 1 rule.\n"),
        "{}",
        bank.1
    );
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
    assert!(
        out.contains("\n  Not sure: 1 rule and `a step is always possible`. "),
        "{out}"
    );
    let next = format!("\n  - `qedo check {ALONE}` tries the model for N in 1..3 ");
    assert!(out.contains(&next), "{out}");
    assert!(
        out.contains("--timeout-ms 20000 ") == out.contains("\nUNKNOWN"),
        "{out}"
    );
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
    assert!(out.contains("\n  Broken: 1 rule. "), "{out}");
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
    let why = format!(
        "UNSUPPORTED {pools}:{line}: induction does not support pools yet\n\
        Nothing was checked, so this says nothing about the rules.\n\
        `qedo check {pools}` tries "
    );
    assert_eq!(code, Some(2));
    assert!(err.starts_with(&why), "{err}");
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

#[test]
fn a_constant_to_sweep() {
    let src = "const Names = {1, 2}\nconst N = 4\nconst M = 5\nvar n: 0..N = 0\naction Go:\n    \
               n = 0\nexpect \"r\": always n <= M\n";
    let (code, out, _) = induct_text("constant", src, &[]);
    assert_eq!(code, Some(0));
    assert!(out.contains("If `N` is a size, "), "{out}");
    // `check:` names it already.
    let src = format!("{src}check:\n    N in 4..5\n");
    let (code, out, _) = induct_text("constant", &src, &[]);
    assert_eq!(code, Some(0));
    assert!(out.ends_with("for runs of any length.\n"), "{out}");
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

/// A model with more states than the checker can visit.
const MONEY: &str = "var a: 0..100000 = 1000\nvar b: 0..100000 = 0\n\
    action Move(n: 1..100000):\n    when n <= a\n    a -= n\n    b += n\n\
    action Back:\n    when b > 10\n    b = b / 7\n\
    expect \"r\": always b != 111\nexpect \"a\": always a >= 0\n\
    expect \"was\": always a <= was a\n";

fn at(name: &str, src: &str) -> String {
    let dir = std::env::temp_dir().join(format!("qedo-induct-steps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, src).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn runs_with_parts_that_are_not_shown() {
    let run = |src: &str| {
        let (code, out, _) = induct(&["--steps", "3", &at("hidden.qed", src)]);
        assert_eq!(code, Some(1), "{out}");
        let results = out.split("\n\nSummary\n").next().unwrap();
        results
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    // The solver does not show `s`, so the checker looks for its value.
    let lines = run(
        "var s: set of 0..99 = any of {{1}, {3, 4}}\naction Go:\n    s = s\n\
                     expect \"one\": always 1 not in s\nexpect \"three\": always 3 not in s\n",
    );
    let want = [
        "BROKEN one: not true after 0 steps",
        "    0. initial state: s = {1}",
        "BROKEN three: not true after 0 steps",
        "    0. initial state: s = {3, 4}",
    ];
    assert_eq!(lines, want);
    // The solver does not know the count, so it finds more steps than needed.
    let lines = run(
        "var s: set of 0..99 = {}\nvar x: 0..100 = 0\naction Go:\n    \
                     s = with(s, len(s))\n    x = len(s)\naction Stay:\n    x = max(x, 0)\n\
                     expect \"r\": always x < 2\n",
    );
    assert!(
        lines[0].starts_with("BROKEN r: not true after 2 steps"),
        "{lines:?}"
    );
    let last = lines.last().unwrap();
    let why = "    A shorter run may break it too: a count or sum over a large set";
    assert_eq!(last, why);
    // Of the same length, one run is not known to break it and another one does.
    let lines = run(
        "var s: set of 0..99 = {}\nvar x: 0..100 = 0\nvar y: 0..1 = 0\n\
                     action Go:\n    s = with(s, len(s))\n    x = len(s)\n\
                     action Set:\n    x = 7\n    y = 1\n\
                     expect \"r\": always x < 2\n",
    );
    let want = [
        "BROKEN r: not true after 1 step",
        "    0. initial state: s = {}, x = 0, y = 0",
        "    1. Set: x = 7, y = 1",
    ];
    assert_eq!(lines, want);
    // Two rules with the same name.
    let lines = run(
        "var x: 0..5 = 0\naction T:\n    when x < 5\n    x = x + 1\n\
                     expect \"r\": always x < 1\nexpect \"r\": always x < 3\n",
    );
    assert_eq!(lines[0], "BROKEN r: not true after 1 step");
    assert_eq!(lines[3], "BROKEN r: not true after 3 steps");
    // An action with too many choices to try comes before the one that counts.
    let lines = run("var x: 0..100000 = 50000\nvar y: 0..100000 = 0\n\
                     action Split(a: 1..50000, b: 1..50000):\n    \
                     when a * 3 + b * 7 == x + 390000\n    y = a\n\
                     action Take(n: 50001..100000):\n    x = 100000 - n\n\
                     expect \"r\": always x != 1234\n");
    assert_eq!(lines[0], "BROKEN r: not true after 1 step");
    // A choice that is not shown next to one with many values.
    let lines = run(
        "var f: map 0..1 to set of 0..99 = {0: {1}, 1: {4}}\nvar x: 0..500 = 0\n\
                     action Go:\n    pick q from {f[0], f[1]}\n    pick n from 0..500\n    \
                     pick m from 0..500\n    x = n if m == 123 else 0\n\
                     expect \"r\": always x != 456\n",
    );
    assert_eq!(lines[0], "BROKEN r: not true after 1 step");
}

#[test]
fn runs_that_break_a_rule() {
    let path = at("money.qed", MONEY);
    let (code, out, _) = induct(&["--steps", "2", &path]);
    assert_eq!(code, Some(1));
    let lines: Vec<_> = out.lines().take_while(|l| !l.is_empty()).collect();
    // One step is enough, so there is no second one.
    let want = [
        &format!("{path}, runs of at most 2 steps"),
        "BROKEN r: not true after 1 step",
        "    0. initial state: a = 1000, b = 0",
        "    1. Move: a = 889, b = 111",
        "HOLDS for 2 steps: a",
        "not covered: was: the search does not cover rules about a step",
    ];
    assert_eq!(lines, want);
    let summary =
        "\n\nSummary\n  The question for this size: does a run of at most 2 steps break a \
                   rule?\n  Broken: 1 rule. ";
    assert!(out.contains(summary), "{out}");
    let path = at("low.qed", &MONEY.replace("b != 111", "b < 1001"));
    let (code, out, _) = induct(&[&path, "--steps", "1"]);
    assert_eq!(code, Some(3));
    assert!(
        out.contains(", runs of at most 1 step\nHOLDS for 1 step: r\n"),
        "{out}"
    );
    let (code, out, _) = induct(&[&path, "--steps", "2", "--time-limit", "0s"]);
    assert_eq!(code, Some(2));
    assert!(
        out.contains("UNKNOWN r: there was no time for longer runs\n"),
        "{out}"
    );
    let more = "`qedo induct --steps 2 --timeout-ms 40000 ";
    assert!(out.contains(more), "{out}");
    let only = MONEY.replace(
        "expect \"r\": always b != 111\nexpect \"a\": always a >= 0\n",
        "",
    );
    let path = at("was.qed", &only);
    assert_eq!(induct(&[&path, "--steps", "2"]).0, Some(2));
    let limited = format!("{}check:\n    explore only where a > 0\n", MONEY);
    let (_, out, _) = induct(&[&at("limited.qed", &limited), "--steps", "1"]);
    assert!(
        out.contains("Not looked for: runs that leave `explore only where`, "),
        "{out}"
    );
    let path = at(
        "sizes.qed",
        "const N = 1\nconst M = 0\nvar x: 0..9 = N\nexpect \"r\": x + M < 3\n\
        check:\n    N in 1..2\n    M in 0..1\n",
    );
    let (code, out, _) = induct(&[&path, "--steps", "0"]);
    assert_eq!(code, Some(1));
    assert!(
        out.contains("not true after 0 steps\n    with M = 1, N = 2\n    0. "),
        "{out}"
    );
}

#[test]
fn options_that_do_not_go_together() {
    for args in [
        &["--steps", "2", "--max-size", "2", LOCK][..],
        &["--suggest", "--max-size", "2", LOCK],
        &["--suggest", "--steps", "2", LOCK],
        &["--suggest", "--time-limit", "x", LOCK],
        &["--time-limit", "2s", LOCK],
        &["--steps", "x", LOCK],
        &["--steps", "2", "--time-limit", "x", LOCK],
        &["--steps", "2"],
    ] {
        let (code, _, err) = induct(args);
        assert_eq!(code, Some(2), "{args:?}");
        assert!(err.contains("usage"), "{args:?} {err}");
    }
    let path = at(
        "no.qed",
        "var x: 0..1 = any\nassume x > 1\nexpect \"r\": x == 0\n",
    );
    let (code, _, err) = induct(&[&path, "--steps", "1"]);
    assert_eq!(code, Some(2));
    assert!(
        err.contains("no.qed:1: the model has no initial state"),
        "{err}"
    );
}

#[test]
fn helper_rules_for_a_proof() {
    let src = std::fs::read_to_string(root().join(ALONE)).unwrap();
    let (code, out, err) = induct_text("helped", &src, &["--suggest"]);
    assert_eq!((code, err.as_str()), (Some(2), ""), "{out}");
    assert!(
        out.contains(", for every N\nPROVED one at a time\n"),
        "{out}"
    );
    let (_, rules) = out
        .split_once("\nHelper rules, each of them proved:\n")
        .unwrap();
    let (rules, summary) = rules.split_once("\n\nSummary\n").unwrap();
    assert!(rules.starts_with("expect \"helper 1\": always "), "{out}");
    let next = "Next steps\n  - Add the helper rules to the model, so that later proofs have them.";
    assert!(summary.contains(next), "{out}");
    // With them, no search is needed.
    let src = src.replace("check:\n", "check:\n    deadlock off\n");
    let all = format!("{}\n{rules}\n", src.trim_end());
    let (code, out, _) = induct_text("helped", &all, &["--suggest"]);
    let none = "`NOT PROVED` or `UNKNOWN`, and there is none.\n";
    assert!(code == Some(0) && out.ends_with(none), "{out}");
}

#[test]
fn a_search_for_helper_rules_without_a_proof() {
    // The rule fails in a run, so there is no proof of it. The other one has one.
    let src = "var x: 0..9 = 0\naction Up:\n    when x < 9\n    x += 1\n\
               expect \"small\": always x < 5\nexpect \"fits\": always x < 10\n";
    let (code, out, _) = induct_text("small", src, &["--suggest"]);
    let want = ", for this size\nBROKEN small: not true in a state that a run gets to\n\
                PROVED fits\n";
    assert!(code == Some(1) && out.contains(want), "{out}");
    let (code, out, _) = induct(&["--suggest", "--time-limit", "0s", ALONE]);
    assert_eq!(code, Some(2));
    let late = "The search for helper rules ran out of time. That says nothing against";
    assert!(out.contains(late), "{out}");
    assert!(
        out.contains("More time may help: `qedo induct --suggest --time-limit 60s "),
        "{out}"
    );
    // Questions go to files here too, those of the search after the others.
    let files = |options: &[&str]| {
        let dir = std::env::temp_dir().join(format!("qedo-induct-files-{}", std::process::id()));
        induct(&[options, &["--smt-out", dir.to_str().unwrap(), ALONE]].concat());
        let count = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(dir).unwrap();
        count
    };
    let (alone, with) = (files(&[]), files(&["--suggest"]));
    assert!(with > alone && alone > 0, "{alone} {with}");
}

/// The rules of the other file come after the helper rules in the last proof.
#[test]
fn helper_rules_next_to_rules_of_another_file() {
    let dir = std::env::temp_dir().join(format!("qedo-induct-two-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let other = "model \"Other\"\nvar s: 0..9 = 0\naction Up:\n    when s < 9\n    s += 1\n\
                 expect \"fits\": always s <= 9\nexpect \"small\": always s <= 5\n";
    std::fs::write(dir.join("other.qed"), other).unwrap();
    let lock = std::fs::read_to_string(root().join(ALONE)).unwrap();
    for (line, small) in [
        ("use \"other.qed\" as M", "small (M)"),
        (
            "var t: 0..9 = 0\naction Next:\n    when t < 9\n    t += 1\n\
          refines \"other.qed\" where s means t",
            "small (other.qed)",
        ),
    ] {
        let path = dir.join("main.qed");
        std::fs::write(&path, format!("{}\n{line}\n", lock.trim_end())).unwrap();
        let (code, out, err) = induct(&["--suggest", path.to_str().unwrap()]);
        assert!(out.contains("\nPROVED one at a time\n"), "{out}{err}");
        assert!(out.contains("\nexpect \"helper 1\": always "), "{out}");
        let fails = format!("\nBROKEN {small}: not true in a state that a run gets to\n");
        assert!(code == Some(1) && out.contains(&fails), "{out}");
        assert!(!out.contains("PROVED helper"), "{out}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// The search is not for rules about steps, and a hard question gets all of its
/// time if there is no search.
#[test]
fn a_rule_that_a_search_cannot_help() {
    let src = "var x: 0..9 = 0\nvar y: 0..9 = 0\naction Up:\n    when x < 9\n    x += 1\n\
               action Reset:\n    when y > x\n    x = 0\nexpect \"never down\": always x >= was x\n";
    let (_, out, _) = induct_text("steps", src, &[]);
    assert!(
        out.contains("\nNOT PROVED never down\n") && !out.contains("--suggest"),
        "{out}"
    );
    let (code, out, _) = induct_text("steps", src, &["--suggest"]);
    let none = "  No search for helper rules. They can only help a rule about single states ";
    assert!(code == Some(2) && out.contains(none), "{out}");
    assert!(!out.contains("The search"), "{out}");
}

/// A question that needs much time gets it in the end, also when the search found
/// helper rules for another rule. This solver knows nothing about one number until
/// it has 10 seconds.
#[cfg(unix)]
#[test]
fn a_hard_question_next_to_a_search() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qedo-induct-hard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let solver = "#!/bin/sh\nfor a in \"$@\"; do case $a in -t:*) t=${a#-t:};; esac; done\n\
                  text=$(cat)\ncase $text in *424242*) [ \"$t\" -ge 10000 ] || { echo unknown; \
                  exit; };; esac\nPATH=${PATH#*:}\nprintf '%s\\n' \"$text\" | z3 \"$@\"\n";
    let program = dir.join("z3");
    std::fs::write(&program, solver).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let lock = std::fs::read_to_string(root().join(ALONE)).unwrap();
    let more = "\nvar hard: 1..1000000 = any\nexpect \"start\": always hard != 424242\n";
    let model = dir.join("hard.qed");
    std::fs::write(&model, lock + more).unwrap();
    let args = ["induct", "--suggest", "--timeout-ms", "20000"];
    let args = [&args[..], &[model.to_str().unwrap()]].concat();
    let out = qedo_with(&args, Some(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("\nBROKEN start: "), "{text}");
    assert!(text.contains("\nexpect \"helper 1\": "), "{text}");
}
