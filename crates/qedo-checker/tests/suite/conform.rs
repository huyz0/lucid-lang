//! Checking real code against a model: trace checking (`verify`), value
//! encoding and test generation (§8.5 of the spec).

use qedo_checker::conform::events;
use qedo_checker::conform::jsonv::{self, Json};
use qedo_checker::conform::testgen::{self, Cover};
use qedo_checker::conform::values;
use qedo_checker::conform::verify::{self, Conformance, Options, RunResult};
use qedo_checker::ir::Model;

pub(crate) fn model(path: &str) -> Model {
    let full = format!("{}/tests/conform/{path}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&full)
        .or_else(|_| {
            std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR")))
        })
        .unwrap();
    let parsed = qedo_core::parse(&src);
    assert!(!parsed.has_errors(), "{path}: {:?}", parsed.diagnostics);
    qedo_checker::compile::compile(&src, &parsed.model)
        .unwrap()
        .remove(0)
}

fn results(m: &Model, log: &str, opts: &Options) -> Vec<RunResult> {
    let found = events::scan(0, log).unwrap();
    verify::verify(m, events::runs(found).unwrap(), opts).unwrap()
}

/// The plain-language result of checking `log` against a model.
fn text(path: &str, log: &str) -> String {
    text_with(path, log, &Options::default())
}

fn text_with(path: &str, log: &str, opts: &Options) -> String {
    let m = model(path);
    verify::render(&m, &["run.log".to_string()], &results(&m, log, opts))
}

fn ev(step: &str, actor: &str, id: &str, state: &str) -> String {
    let mut fields = vec![format!("\"step\":\"{step}\"")];
    if !actor.is_empty() {
        fields.push(format!("\"actor\":\"{actor}\""));
    }
    if !id.is_empty() {
        fields.push(format!("\"id\":{id}"));
    }
    if !state.is_empty() {
        fields.push(format!("\"state\":{{{state}}}"));
    }
    format!("{{\"qedo\":{{{}}}}}\n", fields.join(","))
}

const BANK: &str = "examples/bank.qed";

#[test]
fn a_correct_run_conforms() {
    let log = format!(
        "app started\n{}{}",
        ev("transfer", "Teller", "2", "\"alice\":20,\"bob\":10"),
        ev("transfer", "Teller[1]", "", "\"alice\":10")
    );
    assert_eq!(
        text(BANK, &log),
        "Bank: 1 run checked, all conform to the model\n  ✓ the run conforms (2 events)\n"
    );
}

#[test]
fn a_lost_update_does_not_conform() {
    let log = format!(
        "{}{}",
        ev("transfer", "Teller", "1", "\"alice\":20,\"bob\":10"),
        ev("transfer", "Teller", "2", "\"alice\":20,\"bob\":10")
    );
    assert_eq!(
        text(BANK, &log),
        "Bank: 1 run checked, 1 failed
  ✗ the run does not conform at run.log line 2: Teller[2] transfer
    How the model explains the run up to there:
    0. initial state: alice = 30, bob = 0
    1. Teller[1].transfer: alice = 20, bob = 10
    then the log has Teller[2] transfer, but after this step the model has alice = 10, the log has 20; the model has bob = 20, the log has 10
"
    );
}

/// Why the documents say to log before the lock is released: the order of the
/// numbers is the order of the steps, whatever the order of the lines.
#[test]
fn events_must_be_numbered_in_the_order_of_the_steps() {
    let numbered =
        |event: String, seq: usize| event.replace("}}\n", &format!(",\"seq\":{seq}}}}}\n"));
    let first = ev("transfer", "Teller", "1", "\"alice\":20,\"bob\":10");
    let second = ev("transfer", "Teller", "2", "\"alice\":10,\"bob\":20");
    // Numbered inside the lock: the lines may be swapped.
    let log = numbered(second.clone(), 1) + &numbered(first.clone(), 0);
    assert!(text(BANK, &log).contains("✓ the run conforms (2 events)"));
    // Numbered after the release: a correct run, with its lines in the true
    // order, fails because of its numbers.
    let log = numbered(first, 1) + &numbered(second, 0);
    assert!(text(BANK, &log).contains("✗ the run does not conform at run.log line 2"));
    // And a mistake passes: the reader took the note before it was sent.
    let run = |note: usize, write: usize| {
        numbered(ev("start", "Worker", "", ""), 0)
            + &numbered(ev("Note", "Reader", "", ""), note)
            + &numbered(ev("write", "Worker", "", ""), write)
    };
    let out = text("process.qed", &run(1, 2));
    assert!(out.contains("✗ the run does not conform at run.log line 2"));
    let out = text("process.qed", &run(2, 1));
    assert!(out.contains("✓ the run conforms (3 events)"));
}

#[test]
fn the_end_of_a_run_has_a_state() {
    let end = |state: &str| format!("{{\"qedo\":{{\"end\":true,\"state\":{{{state}}}}}}}\n");
    let first = ev("transfer", "Teller", "1", "\"alice\":20,\"bob\":10");
    let fits = format!("{first}{}", end("\"alice\":20,\"bob\":10"));
    assert!(text(BANK, &fits).ends_with("✓ the run conforms (2 events)\n"));
    // The second transfer was not logged.
    let log = format!("{first}{}", end("\"alice\":10,\"bob\":20"));
    let out = text(BANK, &log);
    assert!(
        out.contains("  ✗ the run does not conform at run.log line 2: the end\n")
            && out.ends_with(
                "    1. Teller[1].transfer: alice = 20, bob = 10
    then the log has the end, but no logged step explains the last state: the model has alice = 20, the log has 10; the model has bob = 10, the log has 20\n"
            ),
        "{out}"
    );
    let gap = Options {
        gap: 1,
        ..Options::default()
    };
    assert!(text_with(BANK, &log, &gap).contains("✓"));
    // Nothing comes after the end, not even another run.
    for next in [first.clone(), end(""), "{\"qedo\":{\"init\":true}}".into()] {
        let out = text(BANK, &format!("{fits}{next}"));
        assert!(
            out.contains("at run.log line 3: ")
                && out.ends_with("but the run was over: the event before is an `end`\n"),
            "{out}"
        );
    }
    // A run without steps, and a state with a mistake.
    assert!(text(BANK, &end("\"alice\":30")).contains("✓"));
    assert!(text(BANK, &end("\"carol\":1")).contains("the model has no variable `carol`"));
    // The note that was sent last may be lost before the end.
    let sent = ev("start", "Worker", "", "") + &ev("write", "Worker", "", "");
    for net in ["[]", "[{\"Note\":{\"n\":1}}]"] {
        let out = text(
            "process.qed",
            &format!("{sent}{}", end(&format!("\"net\":{net}"))),
        );
        assert!(out.contains("✓"), "{out}");
    }
}

#[test]
fn a_run_that_must_be_complete() {
    let complete = Options {
        complete: true,
        ..Options::default()
    };
    let log = |last: usize| {
        format!(
            "{{\"qedo\":{{\"init\":true,\"seq\":0}}}}\n{}{{\"qedo\":{{\"end\":true,\"seq\":{last}}}}}\n",
            ev("transfer", "Teller", "1", "").replace("}}\n", ",\"seq\":1}}\n")
        )
    };
    assert!(text_with(BANK, &log(2), &complete).contains("✓ the run conforms (3 events)"));
    assert!(text(BANK, &log(4)).contains("✓"));
    assert_eq!(
        text_with(BANK, &log(4), &complete),
        "Bank: 1 run checked, 1 failed\n  ✗ the run may lack events, though the 3 it has fit the model: no event has the `seq` 2 to 3\n"
    );
    // What does not fit is worse, and said first.
    let wrong = log(4).replace("\"seq\":1", "\"seq\":1,\"state\":{\"alice\":0}");
    assert!(text_with(BANK, &wrong, &complete).contains("does not conform"));
    let m = model(BANK);
    let report = verify::report(&m, &results(&m, &log(4), &complete));
    assert!(matches!(
        report.results[0].verdict,
        qedo_checker::explore::Verdict::Unknown(_)
    ));
}

#[test]
fn a_step_the_model_does_not_allow() {
    let three = ev("transfer", "Teller", "1", "").repeat(3);
    let log = format!("{three}{}", ev("transfer", "Teller", "2", ""));
    let out = text(BANK, &log);
    assert!(
        out.contains("  ✗ the run does not conform at run.log line 4: Teller[2] transfer\n"),
        "{out}"
    );
    assert!(
        out.ends_with(
            "    then the log has Teller[2] transfer, but the model allows no step here\n"
        ),
        "{out}"
    );
}

#[test]
fn lists_the_steps_that_were_possible() {
    let out = text("process.qed", &ev("write", "Worker", "", ""));
    assert!(
        out.ends_with(
            "but the model does not allow it here (possible steps: Worker ran step start)\n"
        ),
        "{out}"
    );
}

#[test]
fn names_that_are_not_in_the_model() {
    let cases = [
        (
            ev("transfer", "Teller", "3", ""),
            "the model has no actor copy `Teller[3]`",
        ),
        (
            ev("transfer", "Clerk", "", ""),
            "the model has no actor copy `Clerk`",
        ),
        (
            ev("transfer", "Teller", "\"x\"", ""),
            "the model has no actor copy `Teller[\"x\"]`",
        ),
        (
            ev("pay", "Teller", "1", ""),
            "Teller[1] has no step called `pay` (its steps: transfer)",
        ),
        (
            ev("pay", "", "", ""),
            "the model has no step called `pay` (its steps: none)",
        ),
        (
            ev("transfer", "Teller", "1", "\"carol\":1"),
            "the model has no variable `carol`",
        ),
        (
            ev("transfer", "Teller", "1", "\"alice\":\"x\""),
            "`alice`: \"x\" is not a value of type 0..30",
        ),
        (
            ev("transfer", "Teller", "1", "\"alice\":31"),
            "`alice`: 31 is not a value of type 0..30",
        ),
    ];
    for (log, reason) in cases {
        let out = text(BANK, &log);
        assert!(out.ends_with(&format!("{reason}\n")), "{log}: {out}");
        assert!(
            out.contains("    0. initial state: alice = 30, bob = 0\n"),
            "{out}"
        );
    }
}

#[test]
fn process_labels_locals_and_handlers() {
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", "\"mine\":1,\"x\":0"),
        ev(
            "write",
            "Worker",
            "",
            "\"x\":1,\"net\":[{\"Note\":{\"n\":1}}]"
        ),
        ev("Note", "Reader", "", "\"got\":1,\"net\":[]"),
    );
    assert_eq!(
        text("process.qed", &log),
        "Process: 1 run checked, all conform to the model\n  ✓ the run conforms (3 events)\n"
    );
    // A handler can also be named in full.
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", ""),
        ev("write", "Worker", "", ""),
        ev("on Note", "Reader", "", "")
    );
    assert!(text("process.qed", &log).contains("✓ the run conforms (3 events)"));
}

#[test]
fn message_loss_may_happen_between_events() {
    // The note is lost, so the reader never gets it; the next write fails.
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", ""),
        ev("write", "Worker", "", ""),
        ev("Note", "Reader", "", "\"got\":0"),
    );
    let out = text("process.qed", &log);
    assert!(
        out.ends_with("but after this step the model has got = 1, the log has 0\n"),
        "{out}"
    );
    // A lost message: nothing to receive, and the log shows the channel empty.
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", ""),
        ev("write", "Worker", "", "\"net\":[]"),
        ev("start", "Worker", "", "")
    );
    let out = text("process.qed", &log);
    assert!(out.contains("line 2: Worker write"), "{out}");
}

#[test]
fn a_silent_loss_then_a_logged_step() {
    // Model: after the write, a lost message lets nothing else happen; the
    // event after the loss is checked from the state without the message.
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", ""),
        ev("write", "Worker", "", "\"net\":[{\"Note\":{\"n\":1}}]"),
        ev("Note", "Reader", "", "\"net\":[]"),
    );
    assert!(text("process.qed", &log).contains("✓ the run conforms (3 events)"));
}

#[test]
fn message_loss_needs_no_event() {
    // `Check` does not touch the channel, so only a silent loss empties it.
    let log = format!(
        "{}{}{}",
        ev("start", "Worker", "", ""),
        ev("write", "Worker", "", "\"net\":[{\"Note\":{\"n\":1}}]"),
        ev("Check", "", "", "\"net\":[],\"got\":0"),
    );
    assert!(
        text("process.qed", &log).contains("✓ the run conforms (3 events)"),
        "{}",
        text("process.qed", &log)
    );
}

#[test]
fn unlogged_steps_need_a_gap() {
    let log = ev("write", "Worker", "", "\"x\":1");
    assert!(text("process.qed", &log).contains("✗ the run does not conform"));
    let gap = Options {
        gap: 1,
        ..Options::default()
    };
    assert!(text_with("process.qed", &log, &gap).contains("✓ the run conforms (1 event)"));
    // Two missing steps need a gap of two.
    let log = ev("transfer", "Teller", "1", "\"alice\":0");
    assert!(text_with(BANK, &log, &gap).contains("✗ the run does not conform"));
    let gap2 = Options {
        gap: 2,
        ..Options::default()
    };
    assert!(text_with(BANK, &log, &gap2).contains("✓ the run conforms"));
}

#[test]
fn initial_states() {
    let init = "{\"qedo\":{\"init\":true,\"state\":{\"alice\":30}}}\n";
    let log = format!("{init}{}", ev("transfer", "Teller", "1", ""));
    assert!(text(BANK, &log).contains("✓ the run conforms (2 events)"));
    let wrong = "{\"qedo\":{\"init\":true,\"state\":{\"alice\":20,\"bob\":0}}}\n";
    assert!(
        text(BANK, wrong).ends_with(
            "then the log has the initial state, but no initial state of the model fits: the model has alice = 30, the log has 20\n"
        ),
        "{}",
        text(BANK, wrong)
    );
    let late = format!("{}{init}", ev("transfer", "Teller", "1", ""));
    assert!(text(BANK, &late).ends_with("but an initial state can only come first in a run\n"));
}

#[test]
fn several_initial_states() {
    let log = "{\"qedo\":{\"init\":true,\"state\":{\"a\":2}}}\n{\"qedo\":{\"step\":\"Up\",\"state\":{\"a\":3}}}\n";
    assert!(text("choice.qed", log).contains("✓ the run conforms (2 events)"));
    // Each value fits some outcome of `Pick`, but no outcome has both.
    let log = "{\"qedo\":{\"step\":\"Pick\",\"state\":{\"a\":2,\"b\":true}}}\n";
    assert!(
        text("choice.qed", log)
            .ends_with("but after this step no single model state has all the logged values\n"),
        "{}",
        text("choice.qed", log)
    );
}

#[test]
fn open_steps_keep_every_outcome() {
    // `Pick` sets b to either value; only the second event says which.
    let log =
        "{\"qedo\":{\"step\":\"Pick\"}}\n{\"qedo\":{\"step\":\"Up\",\"state\":{\"b\":true}}}\n";
    assert!(text("choice.qed", log).contains("✓ the run conforms"));
    let log = "{\"qedo\":{\"step\":\"Pick\",\"state\":{\"b\":true}}}\n{\"qedo\":{\"step\":\"Up\",\"state\":{\"b\":false}}}\n";
    assert!(text("choice.qed", log).contains("✗ the run does not conform at run.log line 2"));
}

#[test]
fn runtime_errors_and_invariants() {
    let out = text("choice.qed", "{\"qedo\":{\"step\":\"Crash\"}}\n");
    assert!(
        out.ends_with("but taking it fails in the model: boom\n"),
        "{out}"
    );
    let log = "{\"qedo\":{\"step\":\"Up\"}}\n".repeat(3);
    let out = text("choice.qed", &log);
    assert!(
        out.contains("  ✗ the run follows the model but breaks a property at run.log line 3: Up\n")
            && out.ends_with(
                "    the run follows the model, but at Up it breaks \"a stays below 4\"\n"
            ),
        "{out}"
    );
    // While some matching state still keeps the invariant, the run is fine.
    let log = "{\"qedo\":{\"step\":\"Up\"}}\n";
    assert!(text("choice.qed", log).contains("✓"));
}

#[test]
fn too_many_states_is_unknown() {
    let opts = Options {
        gap: 3,
        max_states: 2,
        ..Options::default()
    };
    let out = text_with(BANK, &ev("transfer", "Teller", "1", ""), &opts);
    assert!(
        out.contains("  ? the run could not be checked after 1 event: more than 2 model states fit the log here"),
        "{out}"
    );
    // Exactly at the limit is fine: 4 states after up to 3 unlogged steps.
    let at_limit = Options {
        gap: 3,
        max_states: 4,
        ..Options::default()
    };
    assert!(text_with(BANK, &ev("transfer", "Teller", "1", ""), &at_limit).contains("✓"));
    // The count can jump past the limit in one go.
    let jump = Options {
        gap: 1,
        max_states: 3,
        ..Options::default()
    };
    let out = text_with("choice.qed", "{\"qedo\":{\"step\":\"Up\"}}\n", &jump);
    assert!(
        out.contains("more than 3 model states fit the log here"),
        "{out}"
    );
}

#[test]
fn runs_are_reported_separately() {
    let log = format!(
        "{}{}{}",
        ev("transfer", "Teller", "1", "").replace("{\"step\"", "{\"run\":\"a\",\"step\""),
        ev("transfer", "Teller", "1", "\"alice\":0")
            .replace("{\"step\"", "{\"run\":\"b\",\"step\""),
        ev("transfer", "Teller", "2", "").replace("{\"step\"", "{\"run\":\"a\",\"step\""),
    );
    let out = text(BANK, &log);
    assert!(out.starts_with("Bank: 2 runs checked, 1 failed\n  ✓ run \"a\" conforms (2 events)\n  ✗ run \"b\" does not conform at run.log line 2"), "{out}");
}

#[test]
fn the_model_must_have_an_initial_state() {
    let m = model("crates/qedo-checker/tests/cases/bad_init.qed");
    let found = events::scan(0, "{\"qedo\":{\"step\":\"x\"}}").unwrap();
    let err = verify::verify(
        &m,
        events::runs(found.clone()).unwrap(),
        &Options::default(),
    )
    .unwrap_err();
    assert!(err.contains("is 5"), "{err}");
    assert!(testgen::generate(&m, Cover::Steps, 10)
        .unwrap_err()
        .contains("is 5"));
}

#[test]
fn reports_for_the_renderer() {
    let m = model(BANK);
    let good = results(&m, &ev("transfer", "Teller", "1", ""), &Options::default());
    let bad = results(
        &m,
        &ev("transfer", "Teller", "1", "\"bob\":0"),
        &Options::default(),
    );
    let unknown = results(
        &m,
        &ev("transfer", "Teller", "1", ""),
        &Options {
            gap: 3,
            max_states: 1,
            ..Options::default()
        },
    );
    let mut all = good;
    all.extend(bad);
    all.extend(unknown);
    all[1].run = Some("r".into());
    let r = verify::report(&m, &all);
    assert_eq!(r.results.len(), 3);
    assert_eq!(r.results[0].name, "the run conforms to the model");
    assert_eq!(r.results[1].name, "run \"r\" conforms to the model");
    assert!(matches!(
        r.results[0].verdict,
        qedo_checker::Verdict::Witnessed(_)
    ));
    assert!(matches!(
        r.results[1].verdict,
        qedo_checker::Verdict::Fails(_)
    ));
    assert!(matches!(
        r.results[2].verdict,
        qedo_checker::Verdict::Unknown(_)
    ));
    assert_eq!(r.steps, 3);
    assert!(!r.all_hold());
    let doc = qedo_checker::json::document("", &[r]);
    assert!(doc.contains("\"verdict\":\"fails\""), "{doc}");
}

/// The tests of a generated file, written as a log with one run per test.
fn as_log(doc: &Json) -> String {
    let mut out = String::new();
    let Some(Json::Arr(tests)) = doc.get("tests") else {
        panic!("no tests")
    };
    for t in tests {
        let name = t.get("name").and_then(Json::as_str).unwrap();
        let Some(Json::Arr(steps)) = t.get("steps") else {
            panic!("no steps")
        };
        for s in steps {
            let Json::Obj(mut fields) = s.clone() else {
                panic!("a step is an object")
            };
            fields.push(("run".into(), Json::Str(name.into())));
            out.push_str(&Json::Obj(vec![("qedo".into(), Json::Obj(fields))]).text());
            out.push('\n');
        }
    }
    out
}

/// Generated tests are runs of the model: checking them as logs conforms.
fn generated_tests_conform(path: &str, cover: Cover, max: usize) -> usize {
    let m = model(path);
    let g = testgen::generate(&m, cover, max).unwrap();
    let log = as_log(&g.doc);
    let rs = results(&m, &log, &Options::default());
    assert_eq!(rs.len(), g.names.len(), "{path}");
    for r in &rs {
        assert!(
            matches!(r.outcome, Conformance::Conforms | Conformance::Breaks(_)),
            "{path} {:?} {:?}\n{log}",
            r.run,
            r.outcome
        );
    }
    g.names.len()
}

#[test]
fn generated_tests_of_every_example_conform() {
    for cover in [Cover::Steps, Cover::States, Cover::Transitions] {
        for path in [
            BANK,
            "examples/transfer.qed",
            "examples/request_reply.qed",
            "examples/crossing.qed",
            "kinds.qed",
            "process.qed",
            "choice.qed",
        ] {
            assert!(generated_tests_conform(path, cover, 200) > 0);
        }
    }
}

#[test]
fn generated_tests_of_the_classics_conform() {
    let dir = format!(
        "{}/../qedo-core/tests/scenarios",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".qed"))
        .collect();
    names.sort();
    let mut checked = 0;
    for n in names {
        // Too big for a debug build.
        if ["paxos.qed", "n_queens.qed", "hanoi.qed", "bakery.qed"].contains(&n.as_str()) {
            continue;
        }
        let path = format!("crates/qedo-core/tests/scenarios/{n}");
        generated_tests_conform(&path, Cover::Steps, 20);
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");
}

fn doc(path: &str, cover: Cover, max: usize) -> testgen::Generated {
    testgen::generate(&model(path), cover, max).unwrap()
}

#[test]
fn bank_tests_by_coverage() {
    let steps = doc(BANK, Cover::Steps, 100);
    assert_eq!(
        steps.doc.text(),
        concat!(
            r#"{"qedo_tests":1,"model":"Bank","cover":"steps","id":"2b411dbc9bd04079","types":{"alice":"int","bob":"int"},"tests":["#,
            r#"{"name":"test 1","steps":[{"init":true,"state":{"alice":30,"bob":0}},{"step":"transfer","actor":"Teller","id":1,"state":{"alice":20,"bob":10}}]},"#,
            r#"{"name":"test 2","steps":[{"init":true,"state":{"alice":30,"bob":0}},{"step":"transfer","actor":"Teller","id":2,"state":{"alice":20,"bob":10}}]}]}"#
        )
    );
    assert_eq!(steps.names, ["test 1", "test 2"]);
    assert!(!steps.truncated && !steps.incomplete);
    // The same tests have the same id, others have another.
    assert_eq!(steps.id, doc(BANK, Cover::Steps, 2).id);
    assert_ne!(steps.id, doc(BANK, Cover::Steps, 1).id);
    // 4 states on one line: one test reaches them all.
    assert_eq!(doc(BANK, Cover::States, 100).names.len(), 1);
    // 6 transitions: the walk from each uncovered one continues while it can.
    let t = doc(BANK, Cover::Transitions, 100);
    assert_eq!(t.names.len(), 4);
    assert!(!doc(BANK, Cover::Transitions, 4).truncated);
    let cut = doc(BANK, Cover::Transitions, 3);
    assert!(cut.truncated);
    assert_eq!(cut.names.len(), 3);
    let Some(Json::Arr(tests)) = cut.doc.get("tests") else {
        panic!()
    };
    assert_eq!(tests.len(), 3);
}

#[test]
fn every_transition_is_covered() {
    for path in [
        BANK,
        "examples/request_reply.qed",
        "process.qed",
        "choice.qed",
    ] {
        let m = model(path);
        let init = qedo_checker::explore::initial_states(&m).unwrap();
        let (ex, _) = qedo_checker::explore::explore(&m, init);
        let g = &ex.graph;
        let mut want = std::collections::HashSet::new();
        for s in 0..g.states.len() as u32 {
            for e in g.out(s) {
                if e.unit != qedo_checker::explore::STUTTER {
                    want.insert((g.state(s), g.state(e.to), e.unit));
                }
            }
        }
        // Replaying each test through the model finds the transitions it takes.
        let t = testgen::generate(&m, Cover::Transitions, 10_000).unwrap();
        let log = as_log(&t.doc);
        let rs = results(&m, &log, &Options::default());
        let mut got = std::collections::HashSet::new();
        for r in &rs {
            for w in r.trace.steps.windows(2) {
                got.insert((w[0].state.clone(), w[1].state.clone(), w[1].unit.unwrap()));
            }
        }
        assert_eq!(got, want, "{path}");
        let states = testgen::generate(&m, Cover::States, 10_000).unwrap();
        let rs = results(&m, &as_log(&states.doc), &Options::default());
        let seen: std::collections::HashSet<_> = rs
            .iter()
            .flat_map(|r| r.trace.steps.iter().map(|s| s.state.clone()))
            .collect();
        assert_eq!(seen.len(), g.states.len(), "{path}");
        // Fewer tests than transitions, and no test is a prefix of another.
        assert!(t.names.len() < want.len(), "{path}");
    }
}

#[test]
fn open_steps_and_keyed_copies() {
    let choice = doc("choice.qed", Cover::Steps, 100).doc.text();
    assert!(
        choice.contains(r#"{"step":"Pick","state":{"a":1,"b":false},"open":true}"#),
        "{choice}"
    );
    assert!(
        !choice.contains(r#""step":"Up","state":{"a":2,"b":false},"open""#),
        "{choice}"
    );
    // Open is decided in the state before the step: after Pick sets b, Pick
    // is disabled, but the step that got there had two outcomes.
    let all = doc("choice.qed", Cover::Transitions, 100).doc.text();
    assert!(
        all.contains(r#"{"step":"Pick","state":{"a":1,"b":true},"open":true}"#),
        "{all}"
    );
    let kinds = doc("kinds.qed", Cover::Steps, 100).doc.text();
    assert!(
        kinds.contains(r#""step":"speak","actor":"Person","id":"ana""#),
        "{kinds}"
    );
    assert!(kinds.contains(r#""who":{"optional":"actor"}"#), "{kinds}");
    let process = doc("process.qed", Cover::Steps, 100).doc.text();
    assert!(
        process.contains(r#"{"step":"start","actor":"Worker","state":"#),
        "{process}"
    );
    assert!(
        process.contains(r#"{"step":"lose a message from net","state":"#),
        "{process}"
    );
    // Process positions and locals are left out.
    assert!(!process.contains("Worker step"), "{process}");
    let transfer = doc("examples/transfer.qed", Cover::Steps, 100).doc.text();
    assert!(!transfer.contains("Transfer[1] step"), "{transfer}");
    assert!(transfer.contains("Transfer[1].a"), "{transfer}");
}

#[test]
fn a_model_where_nothing_happens() {
    let g = doc("still.qed", Cover::Transitions, 10);
    assert_eq!(
        g.doc.text(),
        r#"{"qedo_tests":1,"model":"Still","cover":"transitions","id":"78f0faab4efc77ba","types":{"x":"int","c":"value"},"tests":[{"name":"test 1","steps":[{"init":true,"state":{"x":0,"c":[0,1]}}]}]}"#
    );
    assert!(g.incomplete);
}

#[test]
fn cover_names() {
    assert_eq!(Cover::parse("steps"), Some(Cover::Steps));
    assert_eq!(Cover::parse("states"), Some(Cover::States));
    assert_eq!(Cover::parse("transitions"), Some(Cover::Transitions));
    assert_eq!(Cover::parse("edges"), None);
}

/// Checks an initial-state event with one variable of `kinds.qed`.
fn kind(var: &str, json: &str) -> String {
    let log = format!("{{\"qedo\":{{\"init\":true,\"state\":{{\"{var}\":{json}}}}}}}\n");
    let out = text("kinds.qed", &log);
    match out.lines().nth(1) {
        Some(l) if l.contains('✓') => "ok".to_string(),
        _ => out.lines().last().unwrap().to_string(),
    }
}

#[test]
fn values_as_code_logs_them() {
    for (var, json) in [
        ("b", "false"),
        ("n", "0"),
        ("c", "\"red\""),
        ("p", "{\"y\":0,\"x\":0}"),
        ("s", "\"Empty\""),
        ("s", "{\"Empty\":{}}"),
        ("t", "[0,false]"),
        ("l", "[]"),
        ("e", "[]"),
        ("m", "{\"ben\":0,\"ana\":0}"),
        ("m", "[[\"ana\",0],[\"ben\",0]]"),
        ("k", "{\"0\":false,\"1\":false}"),
        ("o", "null"),
        ("who", "null"),
        ("one", "\"ana\""),
        ("Person[ana].said", "0"),
    ] {
        assert_eq!(kind(var, json), "ok", "{var} = {json}");
    }
    // After `change`, in any order for the set.
    let log = "{\"qedo\":{\"step\":\"change\",\"state\":{\"e\":[2,0,2],\"s\":{\"Dot\":{\"at\":{\"x\":0,\"y\":1}}},\"o\":1,\"l\":[2,1],\"t\":[1,true],\"k\":[[1,true],[0,false]]}}}\n{\"qedo\":{\"step\":\"speak\",\"actor\":\"Person\",\"id\":\"ben\",\"state\":{\"who\":\"Person[ben]\",\"said\":1}}}\n";
    assert!(
        text("kinds.qed", log).contains("✓ the run conforms (2 events)"),
        "{}",
        text("kinds.qed", log)
    );
}

#[test]
fn values_that_do_not_fit() {
    let cases = [
        ("b", "1", "`b`: 1 is not a value of type bool"),
        ("n", "1.5", "`n`: 1.5 is not a value of type int"),
        ("c", "\"blue\"", "`c`: \"blue\" is not a value of type {red, green}"),
        ("p", "{\"x\":0}", "`p`: {\"x\":0} is not a value of type { x: 0..1, y: 0..1 }"),
        ("p", "{\"x\":0,\"y\":5}", "`p`: {\"x\":0,\"y\":5} is not a value of type { x: 0..1, y: 0..1 }"),
        ("s", "\"Dot\"", "`s`: \"Dot\" is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("s", "\"Nope\"", "`s`: \"Nope\" is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("s", "{\"Empty\":{},\"Dot\":{\"at\":{\"x\":0,\"y\":0}}}", "`s`: {\"Empty\":{},\"Dot\":{\"at\":{\"x\":0,\"y\":0}}} is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("s", "{\"Line\":{}}", "`s`: {\"Line\":{}} is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("s", "{\"Dot\":{}}", "`s`: {\"Dot\":{}} is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("s", "{\"Dot\":{},\"Empty\":{}}", "`s`: {\"Dot\":{},\"Empty\":{}} is not a value of type Dot(at: { x: 0..1, y: 0..1 }) | Empty"),
        ("t", "[0]", "`t`: [0] is not a value of type (0..1, bool)"),
        ("l", "[1,2,0]", "`l`: [1,2,0] is not a value of type list of 0..2 max 2"),
        ("l", "{}", "`l`: {} is not a value of type list of 0..2 max 2"),
        ("e", "[3]", "`e`: [3] is not a value of type set of 0..2"),
        ("m", "{\"ana\":0}", "`m`: {\"ana\":0} is not a value of type map {ana, ben} to 0..1"),
        ("m", "{\"cat\":0,\"ana\":0}", "`m`: \"cat\" is not a value of type {ana, ben}"),
        ("m", "[[\"ana\"]]", "`m`: [[\"ana\"]] is not a value of type map {ana, ben} to 0..1"),
        ("m", "[1]", "`m`: [1] is not a value of type map {ana, ben} to 0..1"),
        ("k", "{\"x\":true,\"1\":true}", "`k`: \"x\" is not a value of type 0..1"),
        ("k", "{\"[1\":true}", "`k`: \"[1\" is not a value of type 0..1"),
        ("o", "2", "`o`: 2 is not a value of type 0..1 or none"),
        ("who", "\"Person[cat]\"", "`who`: \"Person[cat]\" is not a value of type Person or none"),
        ("one", "\"cat\"", "`one`: \"cat\" is not a value of type {ana, ben}"),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .map(|(var, json, msg)| (kind(var, json), msg))
        .filter(|(got, msg)| !got.ends_with(*msg))
        .map(|(got, _)| got)
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn encodes_and_describes_every_type() {
    let m = model("kinds.qed");
    for slot in &m.slots {
        let d = values::describe(&m, &slot.ty).text();
        assert!(!d.is_empty());
    }
    let ty = |name: &str| m.slots.iter().find(|s| s.name == name).unwrap().ty.clone();
    assert_eq!(
        values::describe(&m, &ty("s")).text(),
        r#"{"variant":{"Dot":{"at":{"record":{"x":"int","y":"int"}}},"Empty":{}}}"#
    );
    assert_eq!(
        values::describe(&m, &ty("k")).text(),
        r#"{"map":["int","bool"]}"#
    );
    assert_eq!(values::describe(&m, &ty("one")).text(), r#""enum""#);
    let v = values::decode(
        &m,
        &ty("k"),
        &jsonv::parse(r#"{"1":true,"0":false}"#).unwrap(),
    )
    .unwrap();
    assert_eq!(values::encode(&m, &v).text(), r#"{"0":false,"1":true}"#);
    let t = values::decode(&m, &ty("t"), &jsonv::parse("[1,true]").unwrap()).unwrap();
    assert_eq!(values::encode(&m, &t).text(), "[1,true]");
}

#[test]
fn event_phrases() {
    let e = |j: &str| events::event(&jsonv::parse(j).unwrap(), 0, 1).unwrap();
    assert_eq!(
        verify::describe_event(&e(r#"{"init":true}"#)),
        "the initial state"
    );
    assert_eq!(verify::describe_event(&e(r#"{"end":true}"#)), "the end");
    assert_eq!(verify::describe_event(&e(r#"{"step":"go"}"#)), "go");
    assert_eq!(
        verify::describe_event(&e(r#"{"step":"go","actor":"A"}"#)),
        "A go"
    );
    assert_eq!(
        verify::describe_event(&e(r#"{"step":"go","actor":"A","id":2}"#)),
        "A[2] go"
    );
    assert_eq!(
        verify::describe_event(&e(r#"{"step":"go","actor":"A","id":"x"}"#)),
        "A[x] go"
    );
}

#[test]
fn files_are_named_in_results() {
    let m = model(BANK);
    let mut found = events::scan(0, &ev("transfer", "Teller", "1", "")).unwrap();
    found.extend(events::scan(1, &ev("transfer", "Teller", "1", "\"bob\":0")).unwrap());
    let rs = verify::verify(&m, events::runs(found).unwrap(), &Options::default()).unwrap();
    let out = verify::render(&m, &["a.log".into(), "b.log".into()], &rs);
    assert!(out.contains("at b.log line 1: Teller[1] transfer"), "{out}");
    let out = verify::render(&m, &[], &rs);
    assert!(out.contains("at ? line 1"), "{out}");
}
