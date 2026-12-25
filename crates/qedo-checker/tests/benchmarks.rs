//! `qedo induct` proves the main rule of five of the seven benchmark models.
#![cfg(unix)]
use std::path::Path;
use std::process::Command;

/// Proves the main rule of a model, with rules added at its end.
fn proves(model: &str, rule: &str, rules: &str, options: &[&str]) {
    // The mutation job has no solver on `PATH`. These runs would take it too long.
    if std::env::var_os("QEDO_TEST_SOLVER").is_some() {
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/models");
    let src = std::fs::read_to_string(dir.join(format!("{model}.qed"))).unwrap();
    let name = format!("qedo-bench-{model}-{}.qed", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, format!("{}\n{rules}", src.trim_end())).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    command.arg("induct").args(options).arg(&path);
    let out = command.output().unwrap();
    std::fs::remove_file(path).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(&format!("\nPROVED {rule}\n")), "{text}");
}

#[test]
fn without_help() {
    proves("bank3", "balances stay above the minimum", "", &[]);
    proves(
        "failure_detector3",
        "suspects are exactly the silent nodes",
        "",
        &[],
    );
    proves("tictactoe", "both cannot win", "", &[]);
}

/// The search finds what this proof needs.
#[test]
fn dining_philosophers() {
    proves("dining6", "a fork has one holder", "", &["--suggest"]);
}

/// The rules in the file are from `qedo induct --suggest`, which needs several
/// minutes and some luck for them.
#[test]
fn leader_election_of_raft() {
    let rules = include_str!("../bench/helpers/raft3.txt");
    let options = ["--timeout-ms", "120000"];
    proves("raft3", "one leader per term", rules, &options);
}
