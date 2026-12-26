//! The `qedo` command line.

use std::process::Command;

fn qedo(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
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

const USAGE: &str = include_str!("../../src/bin/qedo/usage.txt");

#[test]
fn lsp_rejects_extra_arguments_before_starting_stdio() {
    for args in [
        &["lsp", "unexpected.qed"][..],
        &["dap", "unexpected.qed"],
        &["mcp", "unexpected.qed"],
        &["mcp", "unexpected.qed", "--version"],
    ] {
        let (code, stdout, stderr) = qedo(args);
        assert_eq!(code, 2);
        assert!(stdout.is_empty());
        assert_eq!(stderr, USAGE);
    }
}

#[test]
fn usage_lists_all_commands() {
    let commands: Vec<_> = USAGE
        .lines()
        .filter_map(|line| {
            line.trim_start()
                .trim_start_matches("usage: ")
                .strip_prefix("qedo ")?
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
            "induct",
            "induct",
            "export",
            "patterns",
            "library",
            "extract",
            "instrument",
            "instrument",
            "bind",
            "attach",
            "bind",
            "locations",
            "lsp",
            "dap",
            "mcp",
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
    let dir = std::env::temp_dir().join(format!("qedo-cli-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let d = dir.to_str().unwrap();
    let model = "bench/models/bank3.qed";
    let (code, out, _) = qedo(&[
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
    let (code, out, _) = qedo(&[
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
        out.contains("started over, because") && !out.contains("time limit"),
        "{out}"
    );
    let (code, _, err) = qedo(&["check", "--disk", d, "--resume", "tests/cases/actions.qed"]);
    assert_eq!(code, 1, "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
    for bad in [
        &["check", "--resume", model][..],
        &["check", "--disk", d, model, model],
        &["check", "--disk", d, "--checkpoint-every", "never", model],
    ] {
        let (code, out, err) = qedo(bad);
        assert_eq!((code, out.as_str()), (2, ""), "{bad:?}");
        assert!(!err.is_empty());
    }
}

#[test]
fn check_options() {
    let (_, out, _) = qedo(&[
        "check",
        "--workers",
        "2",
        "--max-states",
        "5",
        "tests/cases/symmetry.qed",
    ]);
    assert!(
        out.contains("stopped at the maximum number of states"),
        "{out}"
    );
    let (_, out, _) = qedo(&[
        "check",
        "--no-symmetry",
        "--max-depth",
        "2",
        "tests/cases/symmetry.qed",
    ]);
    assert!(
        out.contains("the maximum depth") && !out.contains("Note: symmetry"),
        "{out}"
    );
    let (_, out, _) = qedo(&["check", "--skip-orders", "tests/cases/symmetry.qed"]);
    assert!(
        out.contains("skipped orders of steps") || out.contains("no orders of steps were skipped"),
        "{out}"
    );
    let (_, out, _) = qedo(&[
        "check",
        "--simulate",
        "--runs",
        "3",
        "--seed",
        "7",
        "tests/cases/symmetry.qed",
    ]);
    assert!(out.contains("Simulated 3 random runs (seed 7)"), "{out}");
    let (_, out, err) = qedo(&[
        "check",
        "--time-limit",
        "0",
        "--progress",
        "tests/cases/symmetry.qed",
    ]);
    assert!(out.contains("the time limit"), "{out}");
    assert!(
        err.contains(" states (") && err.contains("to explore"),
        "{err}"
    );
    let (_, out, err) = qedo(&["check", "--time-limit", "1h", "tests/cases/symmetry.qed"]);
    assert!(!out.contains("time limit") && err.is_empty(), "{out}{err}");
    let (code, _, err) = qedo(&["check", "--time-limit", "5x", "tests/cases/symmetry.qed"]);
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
        args.push("tests/cases/symmetry.qed");
        let (code, _, err) = qedo(&args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{bad:?}");
    }
}

#[test]
fn passing_model_exits_zero() {
    let (code, out, _) = qedo(&["check", "tests/cases/actions.qed"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Checking \"Actions\""), "{out}");
}

#[test]
fn failing_model_exits_one() {
    let (code, out, _) = qedo(&[
        "check",
        "tests/cases/actions.qed",
        "tests/cases/deadlock.qed",
    ]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Checking \"Actions\"") && out.contains("✗ no deadlock"),
        "{out}"
    );
}

#[test]
fn model_errors_exit_two() {
    let (code, out, err) = qedo(&["check", "tests/cases/errors_names.qed"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(
        err.starts_with("tests/cases/errors_names.qed:\nerror: `count` is declared more than once"),
        "{err}"
    );
}

#[test]
fn usage_errors_exit_two() {
    for args in [
        &[][..],
        &["check"][..],
        &["run", "x.qed"][..],
        &["check", "--json"][..],
        &["check", "--json", "a.qed", "b.qed"][..],
    ] {
        let (code, _, err) = qedo(args);
        assert_eq!(code, 2);
        assert_eq!(err, USAGE);
    }
    let (code, _, err) = qedo(&["check", "no-such-file.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such-file.qed: "), "{err}");
}

#[test]
fn version() {
    let (code, out, _) = qedo(&["--version"]);
    assert_eq!(
        (code, out),
        (
            0,
            "qedo 0.0.1\n".replace("0.0.1", env!("CARGO_PKG_VERSION"))
        )
    );
    assert_eq!(qedo(&["-V"]).0, 0);
    assert_eq!(qedo(&["--version", "x"]).0, 2);
}

#[test]
fn a_check_cut_short_is_not_a_pass() {
    let model = TempFile::new(
        "short.qed",
        "var x: 0..9 = 0\naction Up:\n    x = (x + 1) mod 10\nexpect \"low\": always x < 9\n",
    );
    let check = |max: &str| qedo(&["check", "--max-states", max, model.path()]).0;
    assert_eq!(check("5"), 3);
    // A failure is a failure, however much was explored.
    assert_eq!(check("10"), 1);
    let bounded = TempFile::new(
        "bounded.qed",
        "var x: 0..9 = 0\naction Up:\n    x = (x + 1) mod 10\ncheck:\n    max depth 3\n",
    );
    // A bound the model sets itself is what was asked for.
    assert_eq!(qedo(&["check", bounded.path()]).0, 0);
    let goal = |setting: &str| {
        let model = TempFile::new(
            "goal.qed",
            &format!("var x: 0..9 = 0\naction Up:\n    x = (x + 1) mod 10\nexpect \"top\": possible x == 9\n{setting}"),
        );
        ["--max-states=5", "--json"].map(|mode| match mode {
            "--json" => qedo(&["check", "--json", model.path()]).0,
            _ => qedo(&["check", "--max-states", "5", model.path()]).0,
        })
    };
    // A goal that was not found yet has not failed.
    assert_eq!(goal(""), [3, 0]);
    assert_eq!(goal("check:\n    max depth 3\n"), [3, 3]);
    // One that is out of reach has.
    let never = TempFile::new(
        "never.qed",
        "var x: 0..1 = 0\naction Go:\n    x = 0\nexpect \"one\": possible x == 1\n",
    );
    assert_eq!(qedo(&["check", never.path()]).0, 1);
}

#[test]
fn a_rule_that_cannot_be_checked_is_no_pass() {
    let mut report = qedo_checker::check("var x: 0..1 = 0\naction Go:\n    x = 1 - x\n")
        .unwrap()
        .remove(0);
    assert!(!report.breaks());
    report.results[0].verdict = qedo_checker::Verdict::Unknown("why".into());
    assert!(report.breaks());
    report.limits.depth = true;
    assert!(report.breaks());
    // Only a goal that was not found may still be found.
    let source = "var x: 0..5 = 0\naction Up:\n    x = (x + 1) mod 6\n\
        expect \"goal\": possible x == 3\ncheck:\n    max depth 2\n";
    let report = qedo_checker::check(source).unwrap().remove(0);
    assert!(!report.breaks() && !report.all_hold());
    let source = source.replace("possible x == 3", "eventually 1 / (x - 1) == 5");
    let report = qedo_checker::check(&source).unwrap().remove(0);
    assert!(report.breaks());
}

#[test]
fn json_output() {
    let (code, out, err) = qedo(&["check", "--json", "tests/cases/actions.qed"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("{\"version\":1,\"models\":[{\"name\":\"Actions\""),
        "{out}"
    );
    assert!(out.ends_with("}\n"), "{out}");
    let (code, out, _) = qedo(&["check", "--json", "tests/cases/deadlock.qed"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"verdict\":\"fails\""), "{out}");
    let (code, out, err) = qedo(&["check", "--json", "tests/cases/errors_names.qed"]);
    assert_eq!(code, 2);
    assert!(err.is_empty(), "{err}");
    assert!(out.starts_with("{\"version\":1,\"models\":[],\"errors\":[{\"message\":\"`count` is declared more than once\""), "{out}");
    let (code, _, err) = qedo(&["check", "--json", "no-such-file.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such-file.qed: "), "{err}");
}

/// Nobody has seen the lines of a model that is made from annotations.
#[test]
fn a_deadlock_of_annotated_code_names_no_lines() {
    let code = "class J {\n  // @qedo.model J\n  // @qedo.var n: 0..1 = 0\n  int n;\n  \
        // @qedo.action Up\n  // @qedo.enabled n < 1\n  // @qedo.ensures n == old(n) + 1\n  \
        void up() { n++; }\n}\n";
    let file = TempFile::new("J.java", code);
    let (exit, out, err) = qedo(&["check", file.path()]);
    assert_eq!(exit, 1, "{out}{err}");
    let line = "\n      Up waits for `n < 1`, but n = 1 since step 1 (Up)\n";
    assert!(out.contains(line), "{out}");
    let own = "var n: 0..1 = 0\naction Up:\n    when n < 1\n    n = n + 1\n";
    let file = TempFile::new("own.qed", own);
    let (_, out, _) = qedo(&["check", file.path()]);
    assert!(out.contains("Up waits for `n < 1` (line 3), but n = 1"));
}

/// A log file written for a test, removed when dropped.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str, text: &str) -> TempFile {
        let p = std::env::temp_dir().join(format!("qedo-cli-{}-{name}", std::process::id()));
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
    "{\"qedo\":{\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"state\":{\"alice\":20}}}\n";
const BAD: &str =
    "{\"qedo\":{\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"state\":{\"alice\":30}}}\n";

#[test]
fn verify_exit_codes() {
    let good = TempFile::new("good.log", GOOD);
    let bad = TempFile::new("bad.log", BAD);
    let (code, out, err) = qedo(&["verify", "../../examples/bank.qed", good.path()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        out,
        "Bank: 1 run checked, all conform to the model\n  ✓ the run conforms (1 event)\n"
    );
    let (code, out, err) = qedo(&["verify", "../../examples/bank.qed", good.path(), bad.path()]);
    assert_eq!(code, 1);
    assert_eq!(err, "note: events without `seq` are in several files, so they are checked in the order in which the files are given\n");
    assert!(
        out.contains(&format!("does not conform at {} line 1", bad.path())),
        "{out}"
    );
    let (code, out, _) = qedo(&["verify", "--json", "../../examples/bank.qed", bad.path()]);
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
    let (code, out, _) = qedo(&["verify", "--json", "../../examples/bank.qed", good.path()]);
    assert_eq!(code, 0);
    assert!(out.contains("\"verdict\":\"witnessed\""), "{out}");
    // Unlogged steps with --gap.
    let skip = TempFile::new("skip.log", &GOOD.replace("20", "10"));
    assert_eq!(
        qedo(&["verify", "../../examples/bank.qed", skip.path()]).0,
        1
    );
    assert_eq!(
        qedo(&[
            "verify",
            "--gap",
            "1",
            "../../examples/bank.qed",
            skip.path()
        ])
        .0,
        0
    );
}

#[test]
fn verify_tells_about_steps_without_values() {
    let model = TempFile::new(
        "blind.qed",
        r#"model "Blind"
var x: 0..9 = 0
var limit: 0..9 = 0
type Msg = Ping | Pong
channel net: Msg max 5
action add:
  x = x + 1
action same:
  x = x
action maybe:
  pick v from 0..1
  x = x + v
actor Worker count 2:
  var own: 0..9 = 0
  action mine:
    own = own + 1
    send Ping on net
  action both:
    own = own + 1
    x = x + 1
    limit = 5
monitor "pings":
  var pings: 0..9 = 0
  on Worker.mine:
    pings = pings + 1
"#,
    );
    let notes = |name: &str, steps: &[&str]| {
        let line = |fields: &&str| format!("{{\"qedo\":{{\"step\":{fields}}}}}\n");
        let log = TempFile::new(name, &steps.iter().map(line).collect::<String>());
        let (code, out, err) = qedo(&["verify", model.path(), log.path()]);
        assert_eq!(code, 0, "{out}{err}");
        err
    };
    let mine = r#""mine","actor":"Worker","id":1"#;
    let both =
        |state: &str| format!(r#""both","actor":"Worker","id":1,"run":"2","state":{{{state}}}"#);
    // It shows a value that it changes, may change none, or changes only what no other actor can.
    let fine = [
        r#""add","state":{"x":1}"#,
        r#""same""#,
        r#""maybe""#,
        mine,
        &both(r#""limit":5"#),
    ];
    assert_eq!(notes("fine.log", &fine), "");
    let blind = [
        r#""add""#,
        r#""add","run":"2""#,
        r#""add","state":{"limit":0}"#,
        &both(r#""own":1"#),
    ];
    assert_eq!(notes("blind.log", &blind), "note: `add` was logged 3 times and `both` was logged once without any of the shared variables that the step changes, so a lost update may not show. Log their values with the step\n");
}

#[test]
fn verify_complete_logs() {
    let bank = "../../examples/bank.qed";
    let event = |fields: &str| format!("{{\"qedo\":{{{fields}}}}}\n");
    let step =
        "\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"seq\":1,\"state\":{\"alice\":20}";
    let run = |last: usize| {
        event("\"init\":true,\"seq\":0")
            + &event(step)
            + &event(&format!("\"end\":true,\"seq\":{last}"))
    };
    let whole = TempFile::new("whole.log", &run(2));
    let (code, out, err) = qedo(&["verify", "--complete", bank, whole.path()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let hole = TempFile::new("hole.log", &run(3));
    let (code, _, err) = qedo(&["verify", bank, hole.path()]);
    assert_eq!(code, 0);
    assert_eq!(err, "note: in the run no event has the `seq` 2, so the log may lack steps; `--complete` makes this a failure\n");
    let (code, out, err) = qedo(&["verify", "--complete", bank, hole.path()]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(out.contains("✗ the run may lack events"), "{out}");
    let (code, _, err) = qedo(&["verify", "--gap", "1", bank, hole.path()]);
    assert_eq!((code, err.as_str()), (0, ""));
    let named =
        |name: &str| run(3).replace("{\"qedo\":{", &format!("{{\"qedo\":{{\"run\":\"{name}\","));
    let many = TempFile::new("many.log", &(named("a") + &named("b") + &named("c")));
    let (code, _, err) = qedo(&["verify", bank, many.path()]);
    assert_eq!(code, 0);
    assert!(
        err.starts_with("note: in run \"a\" no event has the `seq` 2 (and 2 more like it), so"),
        "{err}"
    );
    let (code, _, err) = qedo(&["verify", "--complete", "--gap", "1", bank, whole.path()]);
    assert_eq!(code, 2);
    assert!(err.starts_with("--complete asks for every step"), "{err}");
    let (code, _, _) = qedo(&["verify", "--complete", "--gap", "0", bank, whole.path()]);
    assert_eq!(code, 0);
}

#[test]
fn verify_tells_about_records_that_it_cannot_read() {
    let bank = "../../examples/bank.qed";
    let nan = GOOD.to_owned() + "{\"qedo\":{\"step\":\"transfer\",\"state\":{\"alice\":NaN}}}\n";
    let line = GOOD.lines().count() + 1;
    let one = TempFile::new("nan.log", &nan);
    let what = |path: &str, more: &str| {
        format!("{path} line {line}: cannot read the record of this event: it is no JSON from `NaN` on{more}")
    };
    let note = "It is skipped, so a wrong step may not show; `--complete` makes this an error\n";
    let (code, out, err) = qedo(&["verify", bank, one.path()]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(err, format!("note: {}. {note}", what(one.path(), "")));
    // Several, in two files.
    let two = TempFile::new("nan2.log", "\"qedo\":{\"end\":true}}\n");
    let (code, _, err) = qedo(&["verify", bank, one.path(), two.path()]);
    assert_eq!(code, 0);
    let more = " (1 more like it)";
    assert_eq!(err, format!("note: {}. {note}", what(one.path(), more)));
    let (code, out, err) = qedo(&["verify", "--complete", bank, one.path(), two.path()]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(err, what(one.path(), more) + "\n");
    // Nothing else in the log.
    let (code, _, err) = qedo(&["verify", bank, two.path()]);
    assert_eq!(code, 2);
    let path = two.path();
    assert_eq!(err, format!("note: {path} line 1: cannot read the record of this event. {note}no Qedo step events found in {path}\n"));
}

#[test]
fn verify_errors() {
    let good = TempFile::new("good2.log", GOOD);
    let none = TempFile::new("none.log", "just text\n");
    let broken = TempFile::new("broken.log", "x\n{\"qedo\": 3}\n");
    for args in [
        &["verify"][..],
        &["verify", "../../examples/bank.qed"][..],
        &["verify", "--gap"][..],
        &["verify", "--gap", "x", "../../examples/bank.qed", "a.log"][..],
        &["verify", "--fast", "../../examples/bank.qed", "a.log"][..],
    ] {
        let (code, _, err) = qedo(args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{args:?}");
    }
    let (code, _, err) = qedo(&["verify", "../../examples/bank.qed", none.path()]);
    assert_eq!(code, 2);
    assert_eq!(
        err,
        format!("no Qedo step events found in {}\n", none.path())
    );
    let (code, _, err) = qedo(&["verify", "../../examples/bank.qed", broken.path()]);
    assert_eq!(code, 2);
    assert_eq!(
        err,
        format!(
            "{} line 2: `qedo` must be an object or a string holding one\n",
            broken.path()
        )
    );
    // Two logs of tracers that both count from 0, without a run name.
    let numbered = GOOD.replace("\"state\"", "\"seq\":0,\"state\"");
    let (one, two) = (
        TempFile::new("one.log", &numbered),
        TempFile::new("two.log", &format!("text\n{numbered}")),
    );
    let (code, out, err) = qedo(&["verify", "../../examples/bank.qed", one.path(), two.path()]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.starts_with(&format!(
            "{} line 1 and {} line 2: the order of these events is unknown: both have `seq` 0.",
            one.path(),
            two.path()
        )),
        "{err}"
    );
    let (code, _, err) = qedo(&["verify", "../../examples/bank.qed", "no-such.log"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.log: "), "{err}");
    let (code, _, err) = qedo(&["verify", "no-such.qed", good.path()]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.qed: "), "{err}");
    let (code, _, err) = qedo(&["verify", "tests/cases/errors_names.qed", good.path()]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/errors_names.qed:\nerror: `count` is declared"),
        "{err}"
    );
    let (code, _, err) = qedo(&["verify", "tests/cases/bad_init.qed", good.path()]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/bad_init.qed: the initial value of `x` is 5"),
        "{err}"
    );
    // A syntax error is reported too.
    let syntax = TempFile::new("syntax.qed", "var x: = 1\n");
    let (code, _, err) = qedo(&["verify", syntax.path(), good.path()]);
    assert_eq!(code, 2);
    assert!(err.contains("error:"), "{err}");
}

#[test]
fn tests_command() {
    let (code, out, err) = qedo(&["tests", "--cover", "steps", "../../examples/bank.qed"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("{\"qedo_tests\":1,\"model\":\"Bank\",\"cover\":\"steps\""),
        "{out}"
    );
    assert!(out.ends_with("}\n"), "{out}");
    assert_eq!(err, "2 tests written\n");
    let (code, out, _) = qedo(&["tests", "../../examples/bank.qed"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"cover\":\"transitions\""), "{out}");
    let (code, _, err) = qedo(&["tests", "--max", "1", "../../examples/bank.qed"]);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "1 tests written\nnote: more tests were needed; raise --max to cover everything\n"
    );
    let (code, _, err) = qedo(&["tests", "tests/conform/still.qed"]);
    assert_eq!(code, 0);
    assert!(
        err.ends_with("so the tests cover only the explored part\n"),
        "{err}"
    );
    let (code, _, err) = qedo(&["tests", "tests/cases/sweep_int.qed"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.starts_with("note: tests/cases/sweep_int.qed sweeps "),
        "{err}"
    );
    let out = std::env::temp_dir().join(format!("qedo-cli-{}-tests.json", std::process::id()));
    let (code, stdout, _) = qedo(&[
        "tests",
        "-o",
        out.to_str().unwrap(),
        "../../examples/bank.qed",
    ]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    let written = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(&out).unwrap();
    assert!(written.starts_with("{\"qedo_tests\":1"), "{written}");
    let (code, _, err) = qedo(&[
        "tests",
        "-o",
        "/no/such/dir/t.json",
        "../../examples/bank.qed",
    ]);
    assert_eq!(code, 2);
    assert!(err.starts_with("/no/such/dir/t.json: "), "{err}");
    for args in [
        &["tests"][..],
        &["tests", "--cover", "edges", "../../examples/bank.qed"][..],
        &["tests", "--max", "x", "../../examples/bank.qed"][..],
        &["tests", "a.qed", "b.qed"][..],
    ] {
        let (code, _, err) = qedo(args);
        assert_eq!((code, err.as_str()), (2, USAGE), "{args:?}");
    }
    let (code, _, err) = qedo(&["tests", "no-such.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("no-such.qed: "), "{err}");
    let (code, _, err) = qedo(&["tests", "tests/cases/bad_init.qed"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("tests/cases/bad_init.qed: the initial value"),
        "{err}"
    );
}

#[test]
fn bind_and_probe() {
    let model = "../../examples/bank.qed";
    let source = "../qedo-trace/tests/bank.rs";
    let (code, json, err) = qedo(&["tests", "--negative", model]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(json.matches("\"refuse\":true").count(), 2);
    let (code, _, err) = qedo(&["tests", "--negative", "--max", "5", model]);
    assert_eq!(code, 2);
    assert!(err.contains("--max"));
    let out = std::env::temp_dir().join(format!("qedo-binding-{}.rs", std::process::id()));
    let (code, _, err) = qedo(&["bind", model, source, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let generated = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(out).unwrap();
    assert!(generated.contains("struct BankBinding"));
    for args in [
        &["bind"][..],
        &["bind", model, "no-such.rs"],
        &["bind", model, model],
        &["bind", "no-such.qed", source],
        &["bind", model, source, "-o", "/no/such/dir/out.rs"],
    ] {
        assert_eq!(qedo(args).0, 2, "{args:?}");
    }
}

#[test]
fn instrument_preview_write_and_check() {
    let model = "../../examples/bank.qed";
    let path = std::env::temp_dir().join(format!("qedo-instrument-{}.kt", std::process::id()));
    let file = path.to_str().unwrap();
    let original = "    // @qedo.commit Teller.transfer tracer teller\n    return true\n";
    std::fs::write(file, original).unwrap();
    let (code, preview, _) = qedo(&["instrument", model, file]);
    assert_eq!(code, 0);
    assert!(preview.contains("tracer.step(\"transfer\")"));
    assert_eq!(qedo(&["instrument", model, file, "--check"]).0, 1);
    assert_eq!(std::fs::read_to_string(file).unwrap(), original);
    for _ in 0..2 {
        assert_eq!(qedo(&["instrument", model, file, "--write"]).0, 0);
        assert_eq!(qedo(&["instrument", model, file, "--check"]).0, 0);
        assert_eq!(std::fs::read_to_string(file).unwrap(), preview);
    }
    let invalid = format!("{original}// @qedo.commit missing tracer\n");
    std::fs::write(file, &invalid).unwrap();
    assert_eq!(qedo(&["instrument", model, file, "--write"]).0, 2);
    assert_eq!(std::fs::read_to_string(file).unwrap(), invalid);
    std::fs::remove_file(file).unwrap();
    for args in [
        &["instrument"][..],
        &["instrument", model, file, "--check", "--write"],
        &["instrument", model, file, "--unknown"],
        &["instrument", "missing.qed", file],
        &["instrument", model, file],
    ] {
        assert_eq!(qedo(args).0, 2, "{args:?}");
    }
}

#[test]
fn invalid_inline_inputs_fail_before_writing() {
    let source = "../qedo-trace/tests/bank.rs";
    let out = std::env::temp_dir().join(format!("bad-contract-{}.qed", std::process::id()));
    let path = out.to_str().unwrap();
    std::fs::write(path, "preserve me").unwrap();
    for args in [
        &["extract"][..],
        &["extract", "--unknown", source],
        &["extract", "../../examples/bank.qed"],
        &["extract", source, "-o", source],
        &["extract", source, "-o", "/no/such/dir/test.qed"],
        &["extract", "../qedo-trace/examples/bank.rs", "-o", path],
        &["check", "../qedo-trace/examples/bank.rs"],
        &["bind", "../../examples/bank.qed"],
    ] {
        assert_eq!(qedo(args).0, 2, "{args:?}");
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), "preserve me");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn enumerate_and_replay_schedules() {
    let model = "../../examples/bank.qed";
    let command = |options: &[&str]| {
        let mut args = vec!["schedules", model, "--action", "Teller.transfer"];
        args.extend_from_slice(options);
        qedo(&args)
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
    assert_eq!(qedo(&["schedules", model]).0, 2);
    assert_eq!(qedo(&["schedules", model, "--action", "Teller.typo"]).0, 2);
    assert_eq!(
        qedo(&["schedules", "missing.qed", "--action", "Teller.transfer"]).0,
        2
    );
}

/// Nobody reads the output any more, as after `| head`. The exit code stays.
#[test]
fn output_that_nobody_reads() {
    for (model, code) in [
        ("tests/cases/actions.qed", 0),
        ("tests/cases/deadlock.qed", 1),
    ] {
        let (stdout, stderr) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        drop((stdout.0, stderr.0));
        let status = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .args(["check", "--progress", model])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdout(stdout.1)
            .stderr(stderr.1)
            .status();
        assert_eq!(status.unwrap().code(), Some(code), "{model}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn output_that_cannot_be_written() {
    let full = std::fs::File::options().write(true).open("/dev/full");
    let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .arg("--version")
        .stdout(full.unwrap())
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.starts_with("qedo: cannot write the output: "),
        "{stderr}"
    );
}
