//! `fair: Take or Give`: a step that changes something happens in the end.

use crate::compile_errors::first_error;
use qedo_checker::explore::{Options, Verdict};

fn report(src: &str) -> qedo_checker::Report {
    let src = format!("{src}check:\n    deadlock off\n");
    let reports = qedo_checker::check_with(&src, &Options::default());
    reports.unwrap_or_else(|e| panic!("{src}\n{e:?}")).remove(0)
}

fn verdict<'a>(report: &'a qedo_checker::Report, name: &str) -> &'a Verdict {
    let found = report.results.iter().find(|r| r.name == name);
    &found.expect("the rule").verdict
}

/// Whether the rule "r" holds.
fn holds(src: &str) -> bool {
    match verdict(&report(src), "r") {
        Verdict::Holds => true,
        Verdict::Fails(_) => false,
        other => panic!("{src}\n{other:?}"),
    }
}

/// The lines below the run of the rule "r", which fails.
fn why(src: &str) -> Vec<String> {
    match verdict(&report(src), "r") {
        Verdict::Fails(run) => run.waiting.clone(),
        other => panic!("{src}\n{other:?}"),
    }
}

fn relies(src: &str) -> String {
    let report = report(src);
    let found = report.results.iter().find(|r| r.name == "r").unwrap();
    assert!(matches!(found.verdict, Verdict::Holds), "{src}");
    found.relies.clone().unwrap_or_default()
}

/// A step that may choose what is there already.
const BOX: &str = "var s: set of 1..3 = {}\naction Add(k: 1..3):\n    s = s | {k}\n\
    expect \"r\": eventually len(s) == 3\n";

/// `Up` and `Down` go round, and `Go` ends it.
fn round(go: &str) -> String {
    format!(
        "var x: 0..2 = 0\naction Up:\n    when x == 0\n    x = 1\naction Down:\n    \
         when x == 1\n    x = 0\naction Go:\n    when {go}\n    x = 2\n\
         expect \"r\": eventually x == 2\n"
    )
}

#[test]
fn a_step_that_changes_nothing_does_not_count() {
    assert!(!holds(BOX));
    for line in ["fair: Add", "strongly fair: Add"] {
        assert!(holds(&format!("{BOX}{line}\n")), "{line}");
        // The place does not matter.
        assert!(holds(&format!("{line}\n{BOX}")), "{line}");
    }
    let line = relies(&format!("{BOX}fair: Add\n"));
    assert_eq!(
        line,
        "a change by Add (line 5) happens some day if it stays possible"
    );
}

#[test]
fn now_and_then() {
    let with = |go: &str, line: &str| holds(&format!("{}{line}\n", round(go)));
    assert!(with("x < 2", "fair: Go"));
    assert!(!with("x == 0", "fair: Go"));
    assert!(with("x == 0", "strongly fair: Go"));
    let line = relies(&format!("{}strongly fair: Go\n", round("x == 0")));
    assert_eq!(
        line,
        "a change by Go (line 12) happens some day if it is possible again and again, and Down happens \
         some day if it stays possible"
    );
    let lines = why(&format!("{}fair: Go\n", round("x == 0")));
    assert_eq!(
        lines,
        [
            "Go could happen while this repeats, but only now and then, so `fair` in line 12 does \
          not force it; `strongly fair` would not allow this run"
        ]
    );
}

#[test]
fn one_of_several_is_enough() {
    // Always possible, so its own promise forces it.
    assert!(holds(&round("x < 2")));
    let src = format!("{}fair: Up or Down or Go\n", round("x < 2"));
    let what = "asks for only one of its steps, and another one happens";
    assert_eq!(
        why(&src),
        [format!(
            "Go could happen while this repeats, but `fair` in line 12 {what}"
        )]
    );
    // In two lines, both have to be kept.
    let src = format!("{}fair: Up or Down or Go\nfair: Go\n", round("x < 2"));
    assert!(holds(&src));
    // Not named, so `Up` and `Down` need not happen again.
    assert!(!holds(&format!("{}fair: Up or Go\n", round("x < 2"))));
}

/// `Set` is always possible, but changes something only while `x` is 1.
#[test]
fn a_change_now_and_then() {
    let src = |line: &str| {
        format!(
            "var x: 0..1 = 0\nvar y: 0..1 = 0\naction Flip:\n    x = 1 - x\naction Set:\n    \
             y = max(y, x)\naction Too:\n    y = max(y, x)\n{line}\nexpect \"r\": eventually y == 1\n"
        )
    };
    let rest = "only now and then, so `fair` in line 9 does not force";
    let hint = "`strongly fair` would not allow this run";
    let first = |line: &str| why(&src(line)).remove(0);
    assert_eq!(
        first("fair: Set\nfair: Too"),
        format!("Set could happen while this repeats, but it changes something {rest} it; {hint}")
    );
    assert_eq!(
        why(&src("fair: Set or Too")),
        [format!(
            "Set and Too could happen while this repeats, but they change something {rest} them; {hint}"
        )]
    );
    assert!(holds(&src("strongly fair: Set or Too")));
}

/// An action in a `fair` line has no other promise.
#[test]
fn replaces_the_promise_of_the_action() {
    // `Same` changes nothing, so it need not happen.
    let src = |line: &str| {
        format!(
            "var x: 0..1 = 0\naction Same:\n    x = x\n{line}expect \"r\": \
             eventually last step is Same\n"
        )
    };
    assert!(holds(&src("")));
    let src = src("fair: Same\n");
    let what = "it changes nothing there, and `fair` counts only steps that do";
    assert_eq!(
        why(&src),
        [format!("Same could happen while this repeats, but {what}")]
    );
}

/// Two copies that go round, each on its own.
fn kids(line: &str) -> String {
    format!(
        "actor Kid count 2:\n    var n: 0..2 = 0\n    action Up:\n        n = (n + 1) mod 3\n    \
         action Rest:\n        n = n\n{line}\n\
         expect \"r\": always eventually Kid[2].n == 1\n"
    )
}

#[test]
fn copies() {
    for line in [
        "",
        "fair: Kid[2].Up",
        "fair for each k in Kid: k.Up",
        "fair for each k in Kid where k == Kid[2]: k.Up",
        "fair for each i in 1..2: Kid[i].Up",
        "fair for each k in Kid: k.Up or k.Rest",
        "fair for each j, k in Kid: k.Up or j.Up",
    ] {
        assert!(holds(&kids(line)), "{line}");
    }
    for line in [
        "fair: Kid.Up",
        "fair: Kid[1].Up",
        "fair: Kid[1].Up or Kid[2].Up",
        "fair for each k in Kid where k != Kid[2]: k.Up",
        "fair for each k in Kid: for each j in Kid where j != k: k.Up or j.Up",
        // There is nobody to promise it to, but it is named.
        "fair for each k in Kid where k != k: k.Up",
        "fair for each i in {}: Kid[i].Up",
        "fair for each i in 5..6 where i == 0: Kid[i].Up",
    ] {
        assert!(!holds(&kids(line)), "{line}");
    }
    // Nobody wrote `(unfair)`.
    let left_out = "Kid[2].Up could happen while this repeats, but no `fair` line is about it, so \
                    nothing forces it";
    for line in [
        "fair: Kid[1].Up",
        "fair for each k in Kid where k != k: k.Up",
    ] {
        let lines = why(&kids(line));
        assert!(lines.contains(&left_out.to_owned()), "{line}: {lines:?}");
    }
    let empty = report(&kids("fair for each k in Kid where k != k: k.Up"));
    let note =
        "`fair` in line 7 promises nothing, because its `for each` has no values to go through.";
    assert!(
        empty.model.notes.iter().any(|n| n == note),
        "{:?}",
        empty.model.notes
    );
    let each = relies(&kids("fair for each k in Kid: k.Up or k.Rest"));
    let what = "happens some day if it stays possible";
    assert_eq!(
        each,
        format!("a change by Kid.Up or Kid.Rest (line 7) {what}")
    );
    let one = relies(&kids("fair: Kid[2].Up"));
    assert_eq!(one, format!("a change by Kid[2].Up (line 7) {what}"));
}

/// What only a monitor sees, or what `ignore` names, is no change.
#[test]
fn what_is_no_change() {
    let src = |same: &str, more: &str| {
        format!(
            "var x: 0..1 = 0\nvar y: 0..1 = 0\naction Same:\n    {same}\naction Go:\n    x = 1\n\
             {more}fair: Same or Go\nexpect \"r\": eventually x == 1\n"
        )
    };
    let monitor = "monitor \"m\":\n    var k: 0..1 = 0\n    on Same:\n        k = 1 - k\n";
    assert!(!holds(&src("y = 1 - y", "")));
    assert!(!holds(&src("y = 1 - y", monitor)));
    assert!(holds(&src("y = y", "")));
    assert!(holds(&src("y = y", monitor)));
    let ignore = src("y = 1 - y", "") + "check:\n    ignore y\n";
    let report = qedo_checker::check(&ignore).unwrap().remove(0);
    assert!(matches!(verdict(&report, "r"), Verdict::Holds));
}

/// A step out of the `int` range is possible, and would change something.
#[test]
fn a_step_that_leaves_the_range() {
    let src = "var n: int = 0\naction Up:\n    n += 1\naction Stay (unfair):\n    n = n\n\
        fair: Up\nexpect \"r\": eventually n == 3\ncheck:\n    int in 0..2\n    deadlock off\n";
    let report = qedo_checker::check(src).unwrap().remove(0);
    assert!(!matches!(verdict(&report, "r"), Verdict::Fails(_)));
}

/// The smallest size has no copy that the line is about.
#[test]
fn sizes() {
    let src = "const N = 1\nactor Kid count N:\n    var n: 0..1 = 0\n    action Up:\n        \
        n = 1\nfair for each k in Kid where k.id > 1: k.Up\n\
        expect \"r\": eventually some k in Kid: k.n == 1\n\
        check:\n    N in 1..2\n    deadlock off\n";
    let reports = qedo_checker::check(src).unwrap();
    let holds: Vec<_> = reports
        .iter()
        .map(|r| matches!(verdict(r, "r"), Verdict::Holds))
        .collect();
    assert_eq!(holds, [false, true]);
}

/// At the smallest size these lines promise nothing, but name `Up` all the same.
#[test]
fn no_values_at_one_size() {
    for line in [
        "fair for each k in Kid where k.id < N: right(k).Up",
        "fair for each k in Kid where k.id < N: Kid[k.id + 1].Up",
        "fair for each k in {Kid[1], Kid[N]} - {Kid[1]}: k.Up",
        "fair for each i in 2..N: Kid[i].Up",
        "fair for each i in 2..N: right(Kid[i - 1]).Up",
        "fair for each i, j in 2..N: for each k in Kid where k.id == i: k.Up",
        "fair for each me in Kid where me.id > 1: (me if me.id > 1 else Kid[2]).Up",
        "fair for each k in {Kid[1], Kid[N]} - {Kid[1]}: other(k).Up",
        "fair for each k in Rest: k.Up",
        // `Cat` has such an action too.
        "actor Cat:\n    var m: 0..1 = 0\n    action Up:\n        m = 1\nfair for each k in Kid where k in Rest: k.Up",
    ] {
        let src = format!(
            "const N = 1\nactor Kid count N:\n    var n: 0..1 = 0\n    action Up:\n        n = 1\n\
             const Rest = Kid - {{Kid[1]}}\ndef right(k: Kid) = Kid[k.id + 1]\ndef other(k: Kid) = (right(k) if k.id == 1 else k)\n{line}\n\
             expect \"r\": eventually Kid[N].n == 1\ncheck:\n    N in 1..2\n    deadlock off\n"
        );
        let reports = qedo_checker::check(&src).unwrap_or_else(|e| panic!("{line}\n{e:?}"));
        let found: Vec<_> = reports
            .iter()
            .map(|r| {
                (
                    r.model.promises.is_empty(),
                    matches!(verdict(r, "r"), Verdict::Holds),
                )
            })
            .collect();
        assert_eq!(found, [(true, false), (false, true)], "{line}");
    }
}

#[test]
fn an_action_of_another_file() {
    let lock = "var held: set of 1..2 = {}\naction Take(k: 1..2):\n    held = held | {k}\n\
        actor User count 2:\n    var n: 0..1 = 0\n    action Go:\n        n = 1\n";
    let load = |_: &str| Ok(lock.to_owned());
    let of = |line: &str| {
        let src = format!(
            "use \"lock.qed\" as Lock\n{line}\nexpect \"r\": eventually len(Lock.held) == 2\n\
             expect \"u\": eventually all u in Lock.User: u.n == 1\n"
        );
        let parsed = qedo_core::refine::parse(&src, Some(&load));
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let models = qedo_checker::compile::compile(&src, &parsed.model).unwrap();
        let m = &models[0];
        m.promises.iter().map(|p| m.promised(p)).collect::<Vec<_>>()
    };
    assert_eq!(of("fair: Lock.Take"), ["Lock.Take"]);
    assert_eq!(
        of("fair for each u in Lock.User: u.Go or Lock.Take").len(),
        2
    );
    assert_eq!(of("fair: Lock.User[1].Go"), ["Lock.User[1].Go"]);
}

/// The lines of a file count wherever it is used, also for an actor that takes
/// the place of its own.
#[test]
fn a_file_with_such_a_line() {
    let kid =
        "actor Kid count 2:\n    var n: 0..2 = 0\n    action Up:\n        n = (n + 1) mod 3\n    \
        action Rest:\n        n = n\nfair: Kid.Up or Kid.Rest\n\
        expect \"r\": always eventually Kid[2].n == 1\n";
    let load = move |_: &str| Ok(kid.to_owned());
    for src in [
        "use \"kid.qed\" as M\n",
        "use \"kid.qed\" as M\nactor Ana count 2 is M.Kid\n",
    ] {
        let options = Options {
            load: Some(std::sync::Arc::new(load)),
            ..Options::default()
        };
        let report = qedo_checker::check_with(src, &options).unwrap().remove(0);
        let Verdict::Fails(run) = verdict(&report, "r (M)") else {
            panic!("{src}");
        };
        let what = "`fair` in line 7 of kid.qed asks for only one of its steps";
        assert!(
            run.waiting.iter().any(|l| l.contains(what)),
            "{:?}",
            run.waiting
        );
    }
}

#[test]
fn mistakes() {
    let pre = "const None = {}\nvar x: 0..1 = 0\naction Go:\n    x = 1\n\
        action Off (unfair):\n    x = 0\naction On (progress, strongly fair):\n    x = 1\n\
        actor A count 2:\n    process:\n        x = 1\n        then wait\n        x = 0\n    \
        action Up (strongly fair):\n        x = 1\n    action Down:\n        x = 0\n\
        actor B (may pause):\n    action Up:\n        x = 1\n";
    let takes =
        "`fair` takes actions, like `fair: Take or Give` or `fair for each p in Phil: p.Take`";
    for (line, want) in [
        ("fair: Go", "(the model compiled)"),
        ("strongly fair: Go or A.Down", "(the model compiled)"),
        ("fair for each a in None: a.Down", "(the model compiled)"),
        ("fair: Go and Go", takes),
        ("fair: x == 1", takes),
        ("fair: not Go", takes),
        ("fair: Go or (Go and Go)", takes),
        (
            "fair: Off",
            "`Off` is `(unfair)` in line 5, so it cannot be in a `fair` line",
        ),
        (
            "fair: On",
            "`On` is `(strongly fair)` in line 7, so it cannot be in a `fair` line",
        ),
        (
            "fair: A[1].Up",
            "`Up` is `(strongly fair)` in line 14, so it cannot be in a `fair` line",
        ),
        (
            "fair: B.Up",
            "`B` `may pause`, so nothing can be promised about its actions",
        ),
        (
            "fair: A.wait",
            "`wait` is a step of a process, and `fair` takes actions",
        ),
        (
            "fair: A.start",
            "`start` is a step of a process, and `fair` takes actions",
        ),
        ("fair: Nope", &format!("`Nope` is not an action; {takes}")),
        ("fair: x or Go", &format!("`x` is not an action; {takes}")),
        (
            "fair for each a in A: a",
            &format!("`a` is not an action; {takes}"),
        ),
        // Nothing is promised, but the names have to be right.
        (
            "fair for each i in None: A[i].Nope",
            "`Nope` is not an action or a process step",
        ),
        (
            "fair for each i in None: A[i].wait",
            "`wait` is a step of a process, and `fair` takes actions",
        ),
        ("fair: A[3].Down", "`A` has copies 1 to 2, not 3"),
        (
            "fair for each a in None: a.Up",
            "`for each` has no values here, so it is not clear whose `Up` this is",
        ),
        (
            "fair for each a in x: A[a].Down",
            "`x` is a variable, so it cannot be used here",
        ),
    ] {
        assert_eq!(first_error(&format!("{pre}{line}\n")), want, "{line}");
    }
}
