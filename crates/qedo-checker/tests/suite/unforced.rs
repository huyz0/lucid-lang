//! What a run that repeats forever leaves out, and why nothing forces it.

use qedo_checker::explore::{Options, Verdict};
use std::sync::Arc;

/// The lines below the run of the rule "r", which fails.
fn unforced(src: &str) -> Vec<String> {
    run(&format!("{src}check:\n    deadlock off\n"))
}

fn run(src: &str) -> Vec<String> {
    run_with(src, &Options::default())
}

fn run_with(src: &str, opts: &Options) -> Vec<String> {
    let reports = qedo_checker::check_with(src, opts).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    let found = reports[0].results.iter().find(|r| r.name == "r");
    match &found.expect("the rule").verdict {
        Verdict::Fails(run) => run.waiting.clone(),
        other => panic!("{src}\n{other:?}"),
    }
}

const UNFAIR: &str = "is `(unfair)`, so nothing forces it";
const RARELY: &str = "only now and then, so nothing forces it";
const STRONG: &str = "only now and then, so nothing forces it; `(strongly fair)` would force it";

fn could(name: &str, why: &str) -> String {
    let it = if why == UNFAIR { "it " } else { "" };
    format!("{name} could happen while this repeats, but {it}{why}")
}

/// Goes round between 0 and 1. The steps in `more` could leave.
fn round(more: &str) -> String {
    format!(
        "var x: 0..2 = 0\naction Up:\n    when x == 0\n    x = 1\naction Down:\n    \
         when x == 1\n    x = 0\n{more}expect \"r\": eventually x == 2\n"
    )
}

#[test]
fn why_nothing_forces_a_step() {
    let act = |fair: &str, when: &str| {
        let more = format!("action Go{fair}:\n    when {when}\n    x = 2\n");
        unforced(&round(&more))
    };
    assert_eq!(act("", "x == 0"), [could("Go", STRONG)]);
    assert_eq!(act("", "x == 1"), [could("Go", STRONG)]);
    for when in ["x == 0", "x < 2"] {
        assert_eq!(act(" (unfair)", when), [could("Go", UNFAIR)]);
    }
    // It is not possible there.
    assert!(act("", "x == 2").is_empty());
    assert!(act(" (unfair)", "x == 2").is_empty());
}

/// The run stays where only this is possible.
#[test]
fn a_run_that_stays() {
    let src = "var x: 0..1 = 0\naction Up (unfair):\n    when x == 0\n    x = 1\n\
        action Before:\n    when x == 1\n    x = 1\nexpect \"r\": eventually x == 1\n";
    assert_eq!(unforced(src), [could("Up", UNFAIR)]);
    // Nothing at all is possible.
    let end = "var x: 0..1 = 0\naction Up:\n    when x == 1\n    x = 1\n\
        expect \"r\": eventually x == 1\n";
    assert!(unforced(end).is_empty());
}

/// Only what is left out of the part that repeats counts, not of the way
/// there.
#[test]
fn only_the_part_that_repeats() {
    let src = "var x: 0..3 = 0\naction Start (unfair):\n    when x == 0\n    x = 1\n\
        action Skip (unfair):\n    when x == 0\n    x = 3\naction Up:\n    when x == 1\n    \
        x = 2\naction Down:\n    when x == 2\n    x = 1\naction Go (unfair):\n    \
        when x == 2\n    x = 3\nexpect \"r\": x == 1 leads to x == 3\n";
    assert_eq!(unforced(src), [could("Go", UNFAIR)]);
    // Taken there, though something else forces nothing.
    let taken = src.replace("action Up:", "action Up (unfair):");
    let lines = unforced(&taken);
    assert_eq!(lines, [could("Up", UNFAIR)], "it stays at 1");
}

#[test]
fn processes_handlers_and_pauses() {
    let go = "        when x == 0\n        x = 2\n";
    let one = |kind: &str| unforced(&round(&format!("actor P{kind}{go}")));
    assert_eq!(one(":\n    process:\n"), [could("P process", STRONG)]);
    assert_eq!(one(":\n    action Go:\n"), [could("P.Go", STRONG)]);
    let pause = "P could happen while this repeats, but P `may pause`, so nothing forces it";
    let name = |n: &str| pause.replacen('P', n, 1);
    assert_eq!(one(" (may pause):\n    process:\n"), [name("P process")]);
    assert_eq!(
        one(" (may pause):\n    action Go (unfair):\n"),
        [name("P.Go")]
    );
    // There is no `(strongly fair)` for a handler.
    let on = "var x: 0..2 = 0\nchannel c: 0..1 max 1\naction Up:\n    when x == 0\n    \
        x = 1\n    send 1 on c\nactor P:\n    on 1 from c:\n        x = 2\nactor Q:\n    \
        on n from c:\n        x = 0\nexpect \"r\": eventually x == 2\n";
    assert_eq!(unforced(on), [could("P.on message", RARELY)]);
}

/// Losing a message and the like is no choice of the model.
#[test]
fn faults_are_left_out() {
    let src = "channel c: 0..1 max 1 (lossy)\nactor P (may crash):\n    var w: bool = false\n    \
        on n from c:\n        w = true\naction Send (unfair):\n    send 1 on c\n";
    assert_eq!(unforced(&round(src)), [could("Send", UNFAIR)]);
}

#[test]
fn many_names_are_cut() {
    let acts = |count: usize, fair: &str| {
        (1..=count)
            .map(|i| format!("action G{i}{fair}:\n    when x == 0\n    x = 2\n"))
            .collect::<String>()
    };
    let them = "could happen while this repeats, but they are `(unfair)`, so nothing forces them";
    let line = |names: &str| [format!("{names} {them}")];
    assert_eq!(unforced(&round(&acts(2, " (unfair)"))), line("G1 and G2"));
    assert_eq!(
        unforced(&round(&acts(3, " (unfair)"))),
        line("G1, G2 and G3")
    );
    assert_eq!(
        unforced(&round(&acts(5, " (unfair)"))),
        line("G1, G2, G3 and 2 more")
    );
    assert_eq!(
        unforced(&round(&acts(4, " (unfair)"))),
        line("G1, G2, G3 and 1 more")
    );
    let rarely = "G1 and G2 could happen while this repeats, but only now and then, so nothing \
        forces them; `(strongly fair)` would force them";
    assert_eq!(unforced(&round(&acts(2, ""))), [rarely]);
    // One line for each reason, the certain ones first.
    let both = acts(1, "") + "action Lazy (unfair):\n    when x == 1\n    x = 2\n";
    assert_eq!(
        unforced(&round(&both)),
        [could("Lazy", UNFAIR), could("G1", STRONG)]
    );
}

/// Each copy counts, and two handlers with one name have their lines.
#[test]
fn copies_and_equal_names() {
    let copies =
        "actor P count 2 (may pause):\n    action Go:\n        when x == 0\n        x = 2\n";
    let them = "could happen while this repeats, but P `may pause`, so nothing forces them";
    assert_eq!(
        unforced(&round(copies)),
        [format!("P[1].Go and P[2].Go {them}")]
    );
    let twice = "channel c: 0..1 max 1\nchannel d: 0..1 max 1\nactor P (may pause):\n    \
        on n from c:\n        x = 2\n    on n from d:\n        x = 2\naction Fill:\n    \
        send 0 on c\n    send 0 on d\n";
    assert_eq!(
        unforced(&round(twice)),
        [format!("P.on n (line 11) and P.on n (line 13) {them}")]
    );
}

/// The line is that in the file of the module.
#[test]
fn equal_names_in_a_module() {
    let post =
        "channel c: 0..1 max 1\nactor P (may pause):\n    on n from c:\n        c2 = n\n    \
        on n from c:\n        c2 = 1\nvar c2: 0..1 = 0\naction Fill:\n    when c2 == 0\n    \
        send 1 on c\n";
    let opts = Options {
        load: Some(Arc::new(move |_: &str| Ok(post.to_owned()))),
        ..Options::default()
    };
    let src = "use \"post.qed\" as Mail\nexpect \"r\": eventually Mail.c2 == 1\n";
    let line =
        "Mail.P.on Mail.n (post.qed, line 3) and Mail.P.on Mail.n (post.qed, line 5) could happen \
        while this repeats, but Mail.P `may pause`, so nothing forces them";
    assert_eq!(run_with(src, &opts), [line]);
}

/// A message of a lossy channel gets through some day, except with `(unfair
/// loss)`.
#[test]
fn a_message_that_gets_lost() {
    let src = |lossy: &str| {
        format!(
            "var got: bool = false\nchannel c: 0..1 max 1 {lossy}\naction Send:\n    \
             when not got\n    send 1 on c\nactor P:\n    on n from c:\n        got = n == 1\n\
             expect \"r\": eventually got\n"
        )
    };
    let lost = unforced(&src("(lossy, unfair loss)"));
    assert_eq!(lost, [could("P.on n", RARELY)]);
}

/// The run that is shown need not go round in the same states.
#[test]
fn nothing_with_ignore() {
    let src = "var n: 0..3 = 0\naction Count:\n    when n < 3\n    n += 1\n\
        action Go (unfair):\n    when x == 0\n    x = 2\n";
    assert_eq!(unforced(&round(src)), [could("Go", UNFAIR)]);
    let src = round(src) + "check:\n    ignore n\n    deadlock off\n";
    assert!(run(&src).is_empty());
}

/// A run that ends has no such lines, and a deadlock keeps its own.
#[test]
fn only_for_a_run_that_repeats() {
    let src = "var x: 0..2 = 0\naction Up:\n    when x < 1\n    x += 1\naction Go (unfair):\n    \
        when x == 1\n    x = 2\nexpect \"r\": always x < 1\n";
    assert!(unforced(src).is_empty());
}

/// It has no next state, but it is possible all the same.
#[test]
fn a_step_beyond_the_numbers() {
    let src = |fair: &str| {
        format!(
            "var n: int = 0\naction Up{fair}:\n    n += 1\nexpect \"r\": eventually n == 3\n\
             check:\n    int in 0..2\n    deadlock off\n"
        )
    };
    assert_eq!(run(&src(" (unfair)")), [could("Up", UNFAIR)]);
    let paused = "actor P (may pause):\n    var n: int = 0\n    action Up:\n        n += 1\n\
        expect \"r\": eventually P.n == 3\ncheck:\n    int in 0..2\n    deadlock off\n";
    let why = "P `may pause`, so nothing forces it";
    assert_eq!(run(paused), [could("P.Up", why)]);
}

/// Fairness is no help for a step that always hits an error.
#[test]
fn a_step_that_can_only_fail() {
    let bad = |fair: &str, more: &str| {
        round(&format!(
            "action Bad{fair}:\n    pick k from 0..1\n    when x == 1{more}\n    x = x + 5 * k\n"
        ))
    };
    for fair in ["", " (unfair)"] {
        assert!(unforced(&bad(fair, " and k == 1")).is_empty());
    }
    // With 0 it works, and the other steps keep their lines.
    assert_eq!(unforced(&bad("", "")), [could("Bad", STRONG)]);
    let src = bad("", " and k == 1") + "action Go (unfair):\n    when x == 1\n    x = 2\n";
    assert_eq!(unforced(&src), [could("Go", UNFAIR)]);
    // With 1 it leaves the numbers, and only with 2 it hits an error.
    let src = "var n: int = 0\nvar y: 0..1 = 1\naction Up (unfair):\n    pick k from 1..2\n    assert k < 2, \"no\"\n    \
        n += k\naction Bad (unfair):\n    y += 1\nexpect \"r\": eventually n == 3\n\
        check:\n    int in 0..0\n    deadlock off\n";
    assert_eq!(run(src), [could("Up", UNFAIR)]);
}
