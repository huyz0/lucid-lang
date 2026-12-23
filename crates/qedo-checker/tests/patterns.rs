//! The built-in patterns, the examples that refine them, and mistakes in
//! those examples.

use qedo_checker::explore::Options;
use qedo_checker::{check_with, Verdict};
use qedo_core::{library, patterns};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The rules that do not hold.
fn broken(source: &str) -> Vec<String> {
    let reports = check_with(source, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut names = vec![];
    for report in reports {
        assert_eq!(report.error, None);
        for result in &report.results {
            // The bound of `int` ends the search in `patterns/lease`.
            if matches!(result.verdict, Verdict::Fails(_)) && !names.contains(&result.name) {
                names.push(result.name.clone());
            }
        }
    }
    names
}

fn example(name: &str) -> String {
    let path = root().join("examples/patterns").join(name);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn every_pattern_is_listed_and_holds() {
    let dir = root().join("crates/qedo-core/src/patterns");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let path = e.unwrap().path();
            path.file_stem().unwrap().to_str().unwrap().to_owned()
        })
        .collect();
    files.sort();
    let mut names: Vec<_> = patterns::ALL.iter().map(|(name, _)| *name).collect();
    names.sort();
    assert_eq!(files, names);
    for (name, source) in patterns::ALL {
        assert_eq!(broken(source), Vec::<String>::new(), "{name}");
        assert!(patterns::about(source).ends_with('.'), "{name}");
    }
}

const FLAG: &str = "            when not busy
            busy = true
";
const FLAG_IN_TWO_STEPS: &str = "            when not busy
            then taking
            busy = true
";

/// Each example, a mistake in it, and the pattern that finds the mistake.
#[test]
fn examples_hold_and_mistakes_are_found() {
    let cases = [
        ("spin_lock", "lock", FLAG, FLAG_IN_TWO_STEPS),
        (
            "shared_file",
            "read_write_lock",
            "when users >= 0",
            "when users >= -1",
        ),
        ("connection_pool", "semaphore", "free += 1", "free = Size"),
        (
            "leader_writes",
            "lease",
            "        if token >= stored:\n            stored = token",
            "        stored = token",
        ),
        ("payments", "once", " and p not in known", ""),
        (
            "webhook",
            "retry",
            "action Fail(h: Hooks):\n    when status[h] == sending",
            "action Fail(h: Hooks):\n    when status[h] in {sending, delivered}",
        ),
        (
            "order",
            "saga",
            "action Refuse(o: Orders):\n    when status[o] == reserved",
            "action Refuse(o: Orders):\n    when status[o] in {reserved, charged}",
        ),
        (
            "documents",
            "permission",
            "    if session[p] == r:\n        session[p] = none\n",
            "",
        ),
    ];
    assert_eq!(cases.len(), patterns::ALL.len());
    for (name, pattern, right, wrong) in cases {
        let source = example(&format!("{name}.qed"));
        assert_eq!(broken(&source), Vec::<String>::new(), "{name}");
        assert_eq!(source.matches(right).count(), 1, "{name}");
        let found = broken(&source.replace(right, wrong));
        let rule = format!("each step is a step of patterns/{pattern}");
        assert!(found.contains(&rule), "{name}: {found:?}");
    }
}

#[test]
fn an_unknown_pattern_lists_the_others() {
    let errors = check_with("refines \"patterns/locks\"\n", &Options::default()).unwrap_err();
    assert_eq!(errors[0].message, "there is no pattern `locks`");
    let help = errors[0].help.as_deref().unwrap();
    assert!(
        help.starts_with("the patterns are lock, read_write_lock,"),
        "{help}"
    );
}

fn qedo(args: &[&str]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    let out = command.args(args).current_dir(root()).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn the_command_lists_and_prints() {
    let (code, out) = qedo(&["patterns"]);
    assert_eq!((code, out.lines().count()), (Some(0), patterns::ALL.len()));
    assert!(
        out.starts_with("patterns/lock: At most one owner holds a lock.\n"),
        "{out}"
    );
    let lock = (Some(0), patterns::source("lock").unwrap().to_owned());
    assert_eq!(qedo(&["patterns", "lock"]), lock);
    assert_eq!(qedo(&["patterns", "patterns/lock"]), lock);
    let (code, out) = qedo(&["patterns", "locks"]);
    assert_eq!(code, Some(2));
    assert!(out.contains("there is no pattern `locks`"), "{out}");
    assert_eq!(qedo(&["patterns", "lock", "once"]).0, Some(2));
    let (code, out) = qedo(&["library"]);
    assert_eq!((code, out.lines().count()), (Some(0), library::ALL.len()));
    let quorums = "\nlibrary/quorums: Groups of nodes, and which of them are a majority.\n";
    assert!(out.contains(quorums), "{out}");
    let (code, out) = qedo(&["library", "library/clocks"]);
    assert!(code == Some(0) && library::ALL.contains(&("clocks", &out)));
    let (code, out) = qedo(&["library", "clock"]);
    assert_eq!(code, Some(2));
    assert!(out.contains("there is no library `clock`"), "{out}");
}
