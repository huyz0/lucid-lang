//! The `lucid` command line.

use std::process::Command;

fn lucid(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lucid"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn passing_model_exits_zero() {
    let (code, out, _) = lucid(&["check", "tests/cases/actions.lucid"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Checking \"Actions\""), "{out}");
}

#[test]
fn failing_model_exits_one() {
    let (code, out, _) = lucid(&[
        "check",
        "tests/cases/actions.lucid",
        "tests/cases/deadlock.lucid",
    ]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Checking \"Actions\"") && out.contains("✗ no deadlock"),
        "{out}"
    );
}

#[test]
fn model_errors_exit_two() {
    let (code, out, err) = lucid(&["check", "tests/cases/errors_names.lucid"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(
        err.starts_with(
            "tests/cases/errors_names.lucid:\nerror: `count` is declared more than once"
        ),
        "{err}"
    );
}

#[test]
fn usage_errors_exit_two() {
    for args in [&[][..], &["check"][..], &["run", "x.lucid"][..]] {
        let (code, _, err) = lucid(args);
        assert_eq!(code, 2);
        assert_eq!(err, "usage: lucid check <model.lucid>...\n");
    }
    let (code, _, err) = lucid(&["check", "no-such-file.lucid"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such-file.lucid: "), "{err}");
}
