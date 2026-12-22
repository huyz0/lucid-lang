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

const USAGE: &str = include_str!("../../src/bin/lucid/usage.txt");

#[test]
fn lsp_rejects_extra_arguments_before_starting_stdio() {
    let (code, stdout, stderr) = lucid(&["lsp", "unexpected.lucid"]);
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
    assert_eq!(stderr, USAGE);
}

#[test]
fn usage_lists_all_commands() {
    let commands: Vec<_> = USAGE
        .lines()
        .filter_map(|line| {
            line.trim_start()
                .trim_start_matches("usage: ")
                .strip_prefix("lucid ")?
                .split_whitespace()
                .next()
        })
        .collect();
    assert_eq!(
        commands,
        [
            "check",
            "models",
            "schedules",
            "resolve",
            "prove",
            "prove",
            "induct",
            "patterns",
            "extract",
            "instrument",
            "instrument",
            "bind",
            "attach",
            "bind",
            "locations",
            "lsp",
            "bindings",
            "service",
            "verify",
            "tests",
            "--version",
        ]
    );
    assert!(USAGE.ends_with('\n'));
}

/// `--disk`: a run cut short by its time limit, then resumed.
#[cfg(unix)]
#[test]
fn check_on_disk_and_resume() {
    let dir = std::env::temp_dir().join(format!("lucid-cli-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let d = dir.to_str().unwrap();
    let model = "bench/models/bank3.lucid";
    let (code, out, _) = lucid(&[
        "check",
        "--disk",
        d,
        "--max-states",
        "30000",
        "--time-limit",
        "0",
        model,
    ]);
    // Nothing failed, but the check was not finished.
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("time limit"), "{out}");
    let (code, out, _) = lucid(&[
        "check",
        "--disk",
        d,
        "--max-states",
        "30000",
        "--resume",
        "--checkpoint-every",
        "1h",
        model,
    ]);
    assert_eq!(code, 3, "{out}");
    assert!(
        out.contains("resumed from a checkpoint") && !out.contains("time limit"),
        "{out}"
    );
    let (code, _, err) = lucid(&[
        "check",
        "--disk",
        d,
        "--resume",
        "tests/cases/actions.lucid",
    ]);
    assert_eq!(code, 1, "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
    for bad in [
        &["check", "--resume", model][..],
        &["check", "--disk", d, model, model],
        &["check", "--disk", d, "--checkpoint-every", "never", model],
    ] {
        let (code, out, err) = lucid(bad);
        assert_eq!((code, out.as_str()), (2, ""), "{bad:?}");
        assert!(!err.is_empty());
    }
}

#[test]
fn check_options() {
    let (_, out, _) = lucid(&[
        "check",
        "--workers",
        "2",
        "--max-states",
        "5",
        "tests/cases/symmetry.lucid",
    ]);
    assert!(
        out.contains("stopped at the maximum number of states"),
        "{out}"
    );
    let (_, out, _) = lucid(&[
        "check",
        "--no-symmetry",
        "--max-depth",
        "2",
        "tests/cases/symmetry.lucid",
    ]);
    assert!(
        out.contains("the maximum depth") && !out.contains("Note: symmetry"),
        "{out}"
    );
    let (_, out, _) = lucid(&[
        "check",
        "--simulate",
        "--runs",
        "3",
        "--seed",
        "7",
        "tests/cases/symmetry.lucid",
    ]);
    assert!(out.contains("Simulated 3 random runs (seed 7)"), "{out}");
    let (_, out, err) = lucid(&[
        "check",
        "--time-limit",
        "0",
        "--progress",
        "tests/cases/symmetry.lucid",
    ]);
    assert!(out.contains("the time limit"), "{out}");
    assert!(
        err.contains(" states (") && err.contains("to explore"),
        "{err}"
    );
    let (_, out, err) = lucid(&["check", "--time-limit", "1h", "tests/cases/symmetry.lucid"]);
    assert!(!out.contains("time limit") && err.is_empty(), "{out}{err}");
    let (code, _, err) = lucid(&["check", "--time-limit", "5x", "tests/cases/symmetry.lucid"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("--time-limit: expected a duration"),
        "{err}"
    );
    for bad in [
        &["--workers", "0"][..],
        &["--workers", "many"],
        &["--runs", "0"],
        &["--max-states", "x"],
        &["--seed", "-1"],
        &["--runs"],
    ] {
        let mut args = vec!["check"];
        args.extend_from_slice(bad);
        args.push("tests/cases/symmetry.lucid");
        let (code, _, err) = lucid(&args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{bad:?}");
    }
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
    for args in [
        &[][..],
        &["check"][..],
        &["run", "x.lucid"][..],
        &["check", "--json"][..],
        &["check", "--json", "a.lucid", "b.lucid"][..],
    ] {
        let (code, _, err) = lucid(args);
        assert_eq!(code, 2);
        assert_eq!(err, USAGE);
    }
    let (code, _, err) = lucid(&["check", "no-such-file.lucid"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such-file.lucid: "), "{err}");
}

#[test]
fn version() {
    let (code, out, _) = lucid(&["--version"]);
    assert_eq!(
        (code, out),
        (
            0,
            "lucid 0.0.1\n".replace("0.0.1", env!("CARGO_PKG_VERSION"))
        )
    );
    assert_eq!(lucid(&["-V"]).0, 0);
    assert_eq!(lucid(&["--version", "x"]).0, 2);
}

#[test]
fn a_check_cut_short_is_not_a_pass() {
    let model = TempFile::new(
        "short.lucid",
        "var x: 0..9 = 0\naction Up:\n    x = (x + 1) mod 10\nexpect \"low\": always x < 9\n",
    );
    let check = |max: &str| lucid(&["check", "--max-states", max, model.path()]).0;
    assert_eq!(check("5"), 3);
    // A failure is a failure, however much was explored.
    assert_eq!(check("10"), 1);
    let bounded = TempFile::new(
        "bounded.lucid",
        "var x: 0..9 = 0\naction Up:\n    x = (x + 1) mod 10\ncheck:\n    max depth 3\n",
    );
    // A bound the model sets itself is what was asked for.
    assert_eq!(lucid(&["check", bounded.path()]).0, 0);
}

#[test]
fn json_output() {
    let (code, out, err) = lucid(&["check", "--json", "tests/cases/actions.lucid"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("{\"version\":1,\"models\":[{\"name\":\"Actions\""),
        "{out}"
    );
    assert!(out.ends_with("}\n"), "{out}");
    let (code, out, _) = lucid(&["check", "--json", "tests/cases/deadlock.lucid"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"verdict\":\"fails\""), "{out}");
    let (code, out, err) = lucid(&["check", "--json", "tests/cases/errors_names.lucid"]);
    assert_eq!(code, 2);
    assert!(err.is_empty(), "{err}");
    assert!(out.starts_with("{\"version\":1,\"models\":[],\"errors\":[{\"message\":\"`count` is declared more than once\""), "{out}");
    let (code, _, err) = lucid(&["check", "--json", "no-such-file.lucid"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such-file.lucid: "), "{err}");
}

/// A log file written for a test, removed when dropped.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str, text: &str) -> TempFile {
        let p = std::env::temp_dir().join(format!("lucid-cli-{}-{name}", std::process::id()));
        std::fs::write(&p, text).unwrap();
        TempFile(p)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const GOOD: &str =
    "{\"lucid\":{\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"state\":{\"alice\":20}}}\n";
const BAD: &str =
    "{\"lucid\":{\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"state\":{\"alice\":30}}}\n";

#[test]
fn verify_exit_codes() {
    let good = TempFile::new("good.log", GOOD);
    let bad = TempFile::new("bad.log", BAD);
    let (code, out, err) = lucid(&["verify", "../../examples/bank.lucid", good.path()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        out,
        "Bank: 1 run checked, all conform to the model\n  ✓ the run conforms (1 event)\n"
    );
    let (code, out, _) = lucid(&[
        "verify",
        "../../examples/bank.lucid",
        good.path(),
        bad.path(),
    ]);
    assert_eq!(code, 1);
    assert!(
        out.contains(&format!("does not conform at {} line 1", bad.path())),
        "{out}"
    );
    let (code, out, _) = lucid(&["verify", "--json", "../../examples/bank.lucid", bad.path()]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("{\"version\":1,\"models\":[{\"name\":\"Bank\""),
        "{out}"
    );
    assert!(
        out.contains(
            "\"name\":\"the run conforms to the model\",\"binding\":\"\",\"verdict\":\"fails\""
        ),
        "{out}"
    );
    let (code, out, _) = lucid(&["verify", "--json", "../../examples/bank.lucid", good.path()]);
    assert_eq!(code, 0);
    assert!(out.contains("\"verdict\":\"witnessed\""), "{out}");
    // Unlogged steps with --gap.
    let skip = TempFile::new("skip.log", &GOOD.replace("20", "10"));
    assert_eq!(
        lucid(&["verify", "../../examples/bank.lucid", skip.path()]).0,
        1
    );
    assert_eq!(
        lucid(&[
            "verify",
            "--gap",
            "1",
            "../../examples/bank.lucid",
            skip.path()
        ])
        .0,
        0
    );
}

#[test]
fn verify_errors() {
    let good = TempFile::new("good2.log", GOOD);
    let none = TempFile::new("none.log", "just text\n");
    let broken = TempFile::new("broken.log", "x\n{\"lucid\": 3}\n");
    for args in [
        &["verify"][..],
        &["verify", "../../examples/bank.lucid"][..],
        &["verify", "--gap"][..],
        &["verify", "--gap", "x", "../../examples/bank.lucid", "a.log"][..],
        &["verify", "--fast", "../../examples/bank.lucid", "a.log"][..],
    ] {
        let (code, _, err) = lucid(args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{args:?}");
    }
    let (code, _, err) = lucid(&["verify", "../../examples/bank.lucid", none.path()]);
    assert_eq!(code, 2);
    assert_eq!(
        err,
        format!("no Lucid step events found in {}\n", none.path())
    );
    let (code, _, err) = lucid(&["verify", "../../examples/bank.lucid", broken.path()]);
    assert_eq!(code, 2);
    assert_eq!(
        err,
        format!(
            "{} line 2: `lucid` must be an object or a string holding one\n",
            broken.path()
        )
    );
    let (code, _, err) = lucid(&["verify", "../../examples/bank.lucid", "no-such.log"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.log: "), "{err}");
    let (code, _, err) = lucid(&["verify", "no-such.lucid", good.path()]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.lucid: "), "{err}");
    let (code, _, err) = lucid(&["verify", "tests/cases/errors_names.lucid", good.path()]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/errors_names.lucid:\nerror: `count` is declared"),
        "{err}"
    );
    let (code, _, err) = lucid(&["verify", "tests/cases/bad_init.lucid", good.path()]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/bad_init.lucid: the initial value of `x` is 5"),
        "{err}"
    );
    // A syntax error is reported too.
    let syntax = TempFile::new("syntax.lucid", "var x: = 1\n");
    let (code, _, err) = lucid(&["verify", syntax.path(), good.path()]);
    assert_eq!(code, 2);
    assert!(err.contains("error:"), "{err}");
}

#[test]
fn tests_command() {
    let (code, out, err) = lucid(&["tests", "--cover", "steps", "../../examples/bank.lucid"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("{\"lucid_tests\":1,\"model\":\"Bank\",\"cover\":\"steps\""),
        "{out}"
    );
    assert!(out.ends_with("}\n"), "{out}");
    assert_eq!(err, "2 tests written\n");
    let (code, out, _) = lucid(&["tests", "../../examples/bank.lucid"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"cover\":\"transitions\""), "{out}");
    let (code, _, err) = lucid(&["tests", "--max", "1", "../../examples/bank.lucid"]);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "1 tests written\nnote: more tests were needed; raise --max to cover everything\n"
    );
    let (code, _, err) = lucid(&["tests", "tests/conform/still.lucid"]);
    assert_eq!(code, 0);
    assert!(
        err.ends_with("so the tests cover only the explored part\n"),
        "{err}"
    );
    let (code, _, err) = lucid(&["tests", "tests/cases/sweep_int.lucid"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.starts_with("note: tests/cases/sweep_int.lucid sweeps "),
        "{err}"
    );
    let out = std::env::temp_dir().join(format!("lucid-cli-{}-tests.json", std::process::id()));
    let (code, stdout, _) = lucid(&[
        "tests",
        "-o",
        out.to_str().unwrap(),
        "../../examples/bank.lucid",
    ]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    let written = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(&out).unwrap();
    assert!(written.starts_with("{\"lucid_tests\":1"), "{written}");
    let (code, _, err) = lucid(&[
        "tests",
        "-o",
        "/no/such/dir/t.json",
        "../../examples/bank.lucid",
    ]);
    assert_eq!(code, 2);
    assert!(err.starts_with("/no/such/dir/t.json: "), "{err}");
    for args in [
        &["tests"][..],
        &["tests", "--cover", "edges", "../../examples/bank.lucid"][..],
        &["tests", "--max", "x", "../../examples/bank.lucid"][..],
        &["tests", "a.lucid", "b.lucid"][..],
    ] {
        let (code, _, err) = lucid(args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{args:?}");
    }
    let (code, _, err) = lucid(&["tests", "no-such.lucid"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.lucid: "), "{err}");
    let (code, _, err) = lucid(&["tests", "tests/cases/bad_init.lucid"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/bad_init.lucid: the initial value"),
        "{err}"
    );
}

#[test]
fn bind_and_probe() {
    let model = "../../examples/bank.lucid";
    let source = "../lucid-trace/tests/bank.rs";
    let (code, json, err) = lucid(&["tests", "--negative", model]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(json.matches("\"refuse\":true").count(), 2);
    let (code, _, err) = lucid(&["tests", "--negative", "--max", "5", model]);
    assert_eq!(code, 2);
    assert!(err.contains("--max"));
    let out = std::env::temp_dir().join(format!("lucid-binding-{}.rs", std::process::id()));
    let (code, _, err) = lucid(&["bind", model, source, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let generated = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(out).unwrap();
    assert!(generated.contains("struct BankBinding"));
    for args in [
        &["bind"][..],
        &["bind", model, "no-such.rs"],
        &["bind", model, model],
        &["bind", "no-such.lucid", source],
        &["bind", model, source, "-o", "/no/such/dir/out.rs"],
    ] {
        assert_eq!(lucid(args).0, 2, "{args:?}");
    }
}

#[test]
fn instrument_preview_write_and_check() {
    let model = "../../examples/bank.lucid";
    let path = std::env::temp_dir().join(format!("lucid-instrument-{}.kt", std::process::id()));
    let file = path.to_str().unwrap();
    let original = "    // @lucid.commit Teller.transfer tracer teller\n    return true\n";
    std::fs::write(file, original).unwrap();
    let (code, preview, _) = lucid(&["instrument", model, file]);
    assert_eq!(code, 0);
    assert!(preview.contains("tracer.step(\"transfer\")"));
    assert_eq!(lucid(&["instrument", model, file, "--check"]).0, 1);
    assert_eq!(std::fs::read_to_string(file).unwrap(), original);
    for _ in 0..2 {
        assert_eq!(lucid(&["instrument", model, file, "--write"]).0, 0);
        assert_eq!(lucid(&["instrument", model, file, "--check"]).0, 0);
        assert_eq!(std::fs::read_to_string(file).unwrap(), preview);
    }
    let invalid = format!("{original}// @lucid.commit missing tracer\n");
    std::fs::write(file, &invalid).unwrap();
    assert_eq!(lucid(&["instrument", model, file, "--write"]).0, 2);
    assert_eq!(std::fs::read_to_string(file).unwrap(), invalid);
    std::fs::remove_file(file).unwrap();
    for args in [
        &["instrument"][..],
        &["instrument", model, file, "--check", "--write"],
        &["instrument", model, file, "--unknown"],
        &["instrument", "missing.lucid", file],
        &["instrument", model, file],
    ] {
        assert_eq!(lucid(args).0, 2, "{args:?}");
    }
}

#[test]
fn invalid_inline_inputs_fail_before_writing() {
    let source = "../lucid-trace/tests/bank.rs";
    let out = std::env::temp_dir().join(format!("bad-contract-{}.lucid", std::process::id()));
    let path = out.to_str().unwrap();
    std::fs::write(path, "preserve me").unwrap();
    for args in [
        &["extract"][..],
        &["extract", "--unknown", source],
        &["extract", "../../examples/bank.lucid"],
        &["extract", source, "-o", source],
        &["extract", source, "-o", "/no/such/dir/test.lucid"],
        &["extract", "../lucid-trace/examples/bank.rs", "-o", path],
        &["check", "../lucid-trace/examples/bank.rs"],
        &["bind", "../../examples/bank.lucid"],
    ] {
        assert_eq!(lucid(args).0, 2, "{args:?}");
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), "preserve me");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn enumerate_and_replay_schedules() {
    let model = "../../examples/bank.lucid";
    let command = |options: &[&str]| {
        let mut args = vec!["schedules", model, "--action", "Teller.transfer"];
        args.extend_from_slice(options);
        lucid(&args)
    };
    let (code, out, _) = command(&[]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "1,1,2,2\n1,2,1,2\n1,2,2,1\n2,1,1,2\n2,1,2,1\n2,2,1,1\n"
    );
    for token in out.lines() {
        assert_eq!(command(&["--replay", token]).1, format!("{token}\n"));
    }
    assert_eq!(command(&["--points", "0"]).1, "1,2\n2,1\n");
    assert_eq!(command(&["--points", "2"]).1.lines().count(), 20);
    assert_eq!(command(&["--max", "6"]).1, out);
    let sample = ["--points", "5", "--sample", "5", "--seed", "131"];
    let (code, subset, _) = command(&sample);
    assert_eq!(code, 0);
    assert_eq!(subset.lines().count(), 5);
    assert_eq!(subset, command(&sample).1);
    for token in subset.lines() {
        assert_eq!(command(&["--points", "5", "--replay", token]).0, 0);
    }
    assert_eq!(command(&["--sample", "0", "--seed", "1"]).0, 2);
    assert_eq!(command(&["--sample", "1"]).0, 2);
    assert_eq!(command(&["--sample", "x", "--seed", "1"]).0, 2);
    assert_eq!(command(&["--replay", "01,1,2,2"]).0, 2);
    for args in [
        ["--max", "0"],
        ["--max", "5"],
        ["--points", "invalid"],
        ["--points", "128"],
        ["--replay", "1,2"],
        ["--replay", "1,1,2,3"],
        ["--replay", "bad"],
        ["--bad", "flag"],
    ] {
        let (code, stdout, _) = command(&args);
        assert_eq!(code, 2, "{args:?}");
        assert!(stdout.is_empty());
    }
    assert_eq!(lucid(&["schedules", model]).0, 2);
    assert_eq!(lucid(&["schedules", model, "--action", "Teller.typo"]).0, 2);
    assert_eq!(
        lucid(&["schedules", "missing.lucid", "--action", "Teller.transfer"]).0,
        2
    );
}
