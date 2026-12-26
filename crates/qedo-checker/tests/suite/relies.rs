//! The fairness that a rule relies on if it holds.

use qedo_checker::explore::Options;

/// What the rule "r" relies on.
fn relies(src: &str) -> Option<String> {
    let src = format!("{src}check:\n    deadlock off\n");
    let reports = qedo_checker::check_with(&src, &Options::default())
        .unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    let out = qedo_checker::render(&reports[0]);
    let found = reports[0].results.iter().find(|r| r.name == "r").unwrap();
    assert!(out.contains("✓ \"r\" holds"), "{out}");
    let line = out.contains("\n      relies on fairness: ");
    assert_eq!(line, found.relies.is_some(), "{out}");
    found.relies.clone()
}

/// Goes round between 0 and 1, and can leave at 0.
fn round(go: &str) -> String {
    format!(
        "var x: 0..2 = 0\naction Up:\n    when x == 0\n    x = 1\naction Down:\n    \
         when x == 1\n    x = 0\n{go}expect \"r\": eventually x == 2\n"
    )
}

#[test]
fn only_what_is_needed() {
    let strong = "action Go (strongly fair):\n    when x == 0\n    x = 2\n";
    // Without `Down`, it can stay at 1. Without `Up`, it only waits for `Go`.
    let want = "Go happens some day if it is possible again and again, and Down happens some \
        day if it stays possible";
    assert_eq!(relies(&round(strong)).unwrap(), want);
    // It is always possible, so to be fair is enough.
    let always = "action Go (strongly fair):\n    when x < 2\n    x = 2\n";
    assert_eq!(
        relies(&round(always)).unwrap(),
        "Go happens some day if it stays possible"
    );
    let two = "var x: 0..2 = 0\naction One:\n    when x == 0\n    x = 1\naction Two:\n    \
        when x == 1\n    x = 2\nexpect \"r\": eventually x == 2\n";
    assert_eq!(
        relies(two).unwrap(),
        "One and Two happen some day if they stay possible"
    );
}

#[test]
fn nothing_is_needed() {
    let safe = "var x: 0..1 = 0\naction Up:\n    when x == 0\n    x = 1\n";
    assert_eq!(relies(&format!("{safe}expect \"r\": next x < 2\n")), None);
    // Not a rule about whole runs.
    assert_eq!(relies(&format!("{safe}expect \"r\": always x < 2\n")), None);
    // If it goes on for ever, it is at 1 again and again.
    let src = "var x: 0..1 = 0\naction Flip:\n    x = 1 - x\n\
        expect \"r\": (always eventually x == 0) implies (always eventually x < 2)\n";
    assert_eq!(relies(src), None);
}

/// All copies together, as they are written together.
#[test]
fn copies_processes_and_handlers() {
    let src =
        "channel box per Kid: 0..1 max 1\nactor Kid count 2:\n    var got: bool = false\n    \
        on 1 from box[me]:\n        got = true\nactor Ana:\n    process:\n        \
        send 1 on box[Kid[1]]\n        then more\n        send 1 on box[Kid[2]]\n";
    let one = format!("{src}expect \"r\": for each k in Kid: eventually k.got\n");
    assert_eq!(
        relies(&one).unwrap(),
        "Kid.on message and Ana process happen some day if they stay possible"
    );
    let lossy = "var got: bool = false\nchannel c: 0..1 max 1 (lossy)\naction Send:\n    \
        when not got\n    send 1 on c\nactor P:\n    on n from c:\n        got = n == 1\n\
        expect \"r\": eventually got\n";
    let want = "P.on n happens some day if it is possible again and again, and Send happens \
        some day if it stays possible";
    assert_eq!(relies(lossy).unwrap(), want);
}

/// One line for all instances of a `for each`.
#[test]
fn every_instance_counts() {
    let src = "var a: bool = false\nvar b: bool = false\naction A:\n    a = true\naction B:\n    \
        b = true\nexpect \"r\": for each k in 0..1: eventually (k == 0 and a or k == 1 and b)\n";
    assert_eq!(
        relies(src).unwrap(),
        "A and B happen some day if they stay possible"
    );
}

#[test]
fn many_names_are_cut() {
    let steps = |n: usize| {
        let steps: String = (0..n)
            .map(|i| format!("action S{i}:\n    when x == {i}\n    x += 1\n"))
            .collect();
        relies(&format!(
            "var x: 0..9 = 0\n{steps}expect \"r\": eventually x == {n}\n"
        ))
        .unwrap()
    };
    assert_eq!(
        steps(3),
        "S0, S1 and S2 happen some day if they stay possible"
    );
    assert_eq!(
        steps(5),
        "S0, S1, S2 and 2 more happen some day if they stay possible"
    );
}

/// Something that Qedo has not seen could need more.
#[test]
fn only_for_a_complete_check() {
    let src = "var x: 0..2 = 0\nvar n: 0..9 = 0\naction Go:\n    when x < 2\n    x = 2\n\
        action Count:\n    when n < 9\n    n += 1\nexpect \"r\": eventually x == 2\ncheck:\n    \
        deadlock off\n";
    let of = |src: &str| {
        let reports = qedo_checker::check_with(src, &Options::default()).unwrap();
        qedo_checker::render(&reports[0]).contains("relies on")
    };
    assert!(of(src));
    assert!(!of(&format!("{src}    ignore n\n")));
    assert!(!of(&format!("{src}    explore only where n < 3\n")));
}

/// It would have to be evaluated again, for every step and state.
#[test]
fn a_costly_condition_about_a_step() {
    let of = |condition: &str| {
        relies(&format!(
            "var x: 0..2 = 0\naction Up:\n    x = (x + 1) mod 3\n\
             expect \"r\": always eventually ({condition})\n"
        ))
    };
    let up = "Up happens some day if it stays possible";
    assert_eq!(of("x != was x").unwrap(), up);
    assert_eq!(of("x != was x and (all i in 0..x: i < 3)"), None);
    // This one is only about states, which were looked at before.
    assert_eq!(of("(all i in 0..x: i < 3) and x == 1").unwrap(), up);
}

#[test]
fn a_rule_for_very_many_values() {
    let of = |n: usize| {
        relies(&format!(
            "var x: 0..1 = 0\naction Up:\n    x = 1 - x\n\
             expect \"r\": for each k in 1..{n}: always eventually x == k mod 2\n"
        ))
    };
    assert!(of(500).is_some());
    assert_eq!(of(501), None);
}

/// The check never evaluates them: `x < 3` is enough.
#[test]
fn definitions_that_call_themselves() {
    let of = |condition: &str| {
        relies(&format!(
            "var x: 0..2 = 0\ndef A = A\ndef B = C\ndef C = B\ndef D(n: int) = D(n)\n\
             action Up:\n    x = (x + 1) mod 3\n\
             expect \"r\": always eventually (x < 3 or ({condition}))\n"
        ))
    };
    for condition in [
        "some i in A: i == was x",
        "some i in B: i == was x",
        "some i in D(1): i == was x",
        "was x == A",
        "was x == D(1)",
    ] {
        assert_eq!(of(condition), None, "{condition}");
    }
}
