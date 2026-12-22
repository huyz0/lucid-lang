//! Models that a mistake in the checker once gave a wrong verdict for. Each
//! verdict is checked with and without symmetry reduction.

use qedo_checker::explore::Options;
use qedo_checker::value::Value;
use qedo_checker::{check_with, Report, Verdict};

fn reports(src: &str, symmetry: Option<bool>) -> Vec<Report> {
    let opts = Options {
        symmetry,
        ..Options::default()
    };
    check_with(src, &opts).unwrap_or_else(|d| {
        let text: Vec<String> = d.iter().map(|d| d.render(src)).collect();
        panic!("model does not compile:\n{}", text.join("\n"))
    })
}

/// Checks that exactly the properties in `fails` fail, out of all those named.
#[track_caller]
fn verdicts(src: &str, holds: &[&str], fails: &[&str]) {
    for symmetry in [None, Some(false)] {
        let r = &reports(src, symmetry)[0];
        assert_eq!(r.error, None, "{src}");
        for (names, want) in [(holds, true), (fails, false)] {
            for name in names {
                let v = &r
                    .result(name)
                    .unwrap_or_else(|| panic!("no {name}"))
                    .verdict;
                let got = matches!(v, Verdict::Holds | Verdict::Witnessed(_));
                assert_eq!(got, want, "{name}, symmetry {symmetry:?}:\n{src}");
            }
        }
    }
}

#[test]
fn the_last_step_seen_through_definitions() {
    let src = "var x: 0..3 = 0
def shrank = x < was x
def also = shrank
def below(n: 0..3) = n < was x
action Up:
    x = (x + 1) mod 4
expect \"inline\": never x < was x
expect \"def\": never shrank
expect \"def of def\": never also
expect \"argument\": never below(x)
expect \"possible\": possible also
expect \"liveness\": always eventually shrank
expect \"liveness fails\": eventually always not shrank
";
    verdicts(
        src,
        &["possible", "liveness"],
        &["inline", "def", "def of def", "argument", "liveness fails"],
    );
}

#[test]
fn a_conserved_value_that_names_a_copy() {
    let src = "actor A count 2:
    action Take:
        owner = me
var owner: A = any
def held = owner
def again = held
def deep = again
def same(v: A) = v
def past(v: 0..1) = owner
def more(v: 0..1) = v + 1
expect \"variable\": conserved owner
expect \"def\": conserved deep
expect \"set\": conserved {owner}
expect \"number\": conserved len({owner})
";
    verdicts(src, &["number"], &["variable", "def", "set"]);
    // Values that name no copy still allow the reduction.
    let states = |property: &str, symmetry| {
        let model = src.split("expect").next().unwrap();
        reports(
            &format!("{model}def one = 1\nexpect \"c\": conserved {property}\n"),
            symmetry,
        )[0]
        .states
    };
    assert_eq!(states("one", None), 1);
    assert_eq!(states("one", Some(false)), 2);
    assert_eq!(states("deep", None), 2);
    // Nor does a definition with parameters hide what its value names.
    assert_eq!(states("same(owner)", None), 2);
    assert_eq!(states("past(1)", None), 2);
    assert_eq!(states("more(1)", None), 1);
}

#[test]
fn the_order_of_a_difference_of_sets() {
    let src = "var mark: A or none = none
actor A count 3:
    action Go:
        when who == none
        who = me
        for p in A - {me}:
            log1 = append(log1, p)
            mark = p
    action Again:
        when who == me and log2 == []
        for p in A - {me}:
            log2 = append(log2, p)
var who: A or none = none
var log1: list of A max 2 = []
var log2: list of A max 2 = []
done when log2 != []
expect \"same order\": always (log2 == [] or log1 == log2)
expect \"possible\": possible (log2 != [] and log1 == log2)
";
    verdicts(src, &["same order", "possible"], &[]);
}

#[test]
fn every_choice_of_a_monitor() {
    let src = "var x: 0..3 = 0
action Up:
    x = (x + 1) mod 4
monitor \"m\":
    var s: 0..2 = 0
    var t: 0..2 = 0
    on Up:
        pick v from 0..2
        when v != 1
        s = v
    on [s == 2]:
        pick v from 0..2
        t = v
    assert s != 2, \"s is two\"
    assert t != 1, \"t is one\"
    assert s != 1, \"s is one\"
    assert s == 2 or t == 0 or x != 1, \"t follows s\"
";
    verdicts(
        src,
        &["m: s is one", "no runtime errors"],
        &["m: s is two", "m: t is one"],
    );
    let r = &reports(src, None)[0];
    // x, s in {0, 2} and t: t stays 0 until s is 2.
    assert_eq!(r.states, 4 * 2 * 3);
    // One choice may fail while the others go on.
    let src = "var x: 0..3 = 0
action Up:
    x = (x + 1) mod 4
monitor \"m\":
    var s: 0..2 = 0
    on Up:
        pick v from 0..2
        assert v != 1 or x != 2, \"one\"
        s = v
    assert s != 2, \"s is two\"
";
    verdicts(src, &[], &["no runtime errors", "m: s is two"]);
}

#[test]
fn a_model_that_cannot_start() {
    let src = "const N = 1
var x: 0..3 = any
assume x > N + 1 and x < 3
action A:
    x = 0
expect \"false\": never true
";
    let why = "no initial state satisfies the `assume` conditions, so there is nothing to check";
    let r = &reports(src, None)[0];
    assert_eq!(r.error.as_deref(), Some(why));
    assert!(!r.all_hold());
    // So does a run that keeps the graph for exploring.
    let parsed = qedo_core::parse(src);
    let mut models = qedo_checker::compile::compile(src, &parsed.model).unwrap();
    let (r, graph) = qedo_checker::report::run_interactive(models.remove(0));
    assert_eq!(r.error.as_deref(), Some(why));
    assert!(graph.is_none());
    // A sweep may rule out some combinations, but not all of them.
    let some = reports(&format!("{src}check:\n    N in 0..1\n"), None);
    assert_eq!(
        some.iter().map(|r| r.states > 0).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(some.iter().all(|r| r.error.is_none()));
    assert!(some[0].model.notes.is_empty());
    assert_eq!(some[1].model.notes, [format!("{why}.")]);
    let none = reports(&format!("{src}check:\n    N in 1..2\n"), None);
    assert!(none.iter().all(|r| r.error.as_deref() == Some(why)));
}

#[test]
fn leaving_the_int_range_is_not_a_deadlock() {
    let src = "var x: int = 0
action Up:
    x += 1
expect \"fine\": always x >= 0
";
    verdicts(src, &["fine", "no runtime errors", "no deadlock"], &[]);
    let r = &reports(src, None)[0];
    assert!(r.limits.int_bound && !r.cut_short());
    // Another way on does not hide it, and no way on at all is one.
    let stuck = "var x: int = 0
action Up:
    when x < 2
    x += 1
";
    verdicts(stuck, &[], &["no deadlock"]);
}

#[test]
fn a_pool_copy_starts_from_every_initial_value() {
    let src = "var seen: 0..2 = 0
actor W pool 1:
    var k: 0..2 = any
    var j: 0..2 = 1
    process:
        seen = k
        then fin
        j = 2
        k = 0
        stop
action Go:
    spawn W()
expect \"again\": always possible (seen == 2)
expect \"all\": for each v in 0..2: always possible (seen == v)
expect \"reset\": never (W[1] is at start and W[1].j != 1)
";
    verdicts(src, &["again", "all", "reset"], &[]);
}

#[test]
fn fair_loss_and_processes_that_receive() {
    let model = |process: &str, channel: &str| {
        format!(
            "type M = Ping | Pong
channel c: M max 1 {channel}
var got: bool = false
action Snd:
    when not got
    send Ping on c
actor R:
    process{process}:
        receive Ping from c
        got = true
done when got
expect \"arrives\": eventually got
"
        )
    };
    let notes = |src: &str| -> Vec<String> { reports(src, None)[0].model.notes.clone() };
    let plain = model("", "(lossy)");
    verdicts(&plain, &[], &["arrives"]);
    let n = notes(&plain);
    assert_eq!(n.len(), 1, "{n:?}");
    assert!(
        n[0].starts_with("The process of `R` receives from the lossy channel `c`"),
        "{n:?}"
    );
    let fair = model(" (strongly fair)", "(lossy)");
    verdicts(&fair, &["arrives"], &[]);
    let safe = plain.replace("eventually got", "possible got");
    let unfair = model("", "(unfair loss)");
    let sure = model("", "");
    for src in [fair, safe, unfair, sure] {
        assert!(notes(&src).is_empty(), "{src}");
    }
}

#[test]
fn a_long_chain_of_operators_is_checked() {
    let sum = " + 0".repeat(1000);
    let src =
        format!("var x: 0..1 = 0\naction A:\n    x = 1 - x\nexpect \"e\": always x{sum} <= 1\n");
    verdicts(&src, &["e"], &[]);
}

#[test]
fn properties_whose_condition_never_happens() {
    let src = "var x: 0..3 = 0
var y: 0..3 = 0
def big = x == 3
action Up:
    when x < 2
    x += 1
action Back:
    when x == 2
    x = 0
const Few = {4, 5}
expect \"implies\": always (big implies y == 1)
expect \"leads\": x == 3 leads to y == 1
expect \"eventually\": always (x == 3 implies eventually y == 1)
expect \"each\": for each v in 3..5: always (x == v implies y == 1)
expect \"empty\": for each v in Few where v < 3: never x == v
expect \"last state\": always (x == 2 implies y == 0)
expect \"some instance\": for each v in 2..5: always (x == v implies y == 0)
expect \"used\": x == 1 leads to x == 2
expect \"steps\": always (was x == 3 implies y == 1)
expect \"plain\": never x == 3
expect \"or\": always (x == 3 or x != 3)
expect \"fails\": always (x == 0 implies y == 1)
expect \"until\": always (x < 3 or eventually y == 1)
";
    for symmetry in [None, Some(false)] {
        let notes = reports(src, symmetry)[0].model.notes.clone();
        let names: Vec<&str> = notes.iter().map(|n| n.split('"').nth(1).unwrap()).collect();
        assert_eq!(names, ["implies", "leads", "eventually", "each", "empty"]);
        assert!(
            notes[0].ends_with(
                "the part before `implies` or `leads to`, is never true in the states explored."
            ),
            "{notes:?}"
        );
        assert!(notes[4].ends_with("its `for each` has no values to go through."));
    }
}

/// Simulated runs go on from their own states, which may differ from stored
/// ones in ignored variables. They must not be mixed up.
#[test]
fn simulated_runs_with_ignored_variables_are_real() {
    let src = "var a: 0..6 = 0
var b: 0..6 = 0
var c: 0..6 = 0
action A:
    when a < 6
    a += 1
    b = c
action B:
    when c < 6 and b < 2
    c += 1
expect \"small\": always c < 5
check:
    deadlock off
    ignore b
";
    let mut failed = 0;
    for seed in 0..40 {
        let opts = Options {
            engine: Some(qedo_checker::ir::Engine::Simulate),
            runs: Some(10),
            seed: Some(seed),
            ..Options::default()
        };
        let r = &check_with(src, &opts).unwrap()[0];
        assert_eq!(r.error, None);
        let Verdict::Fails(t) = &r.result("small").unwrap().verdict else {
            continue;
        };
        failed += 1;
        for w in t.steps.windows(2) {
            let (before, after) = (&w[0].state, &w[1].state);
            let want = if before[0] == after[0] { 1 } else { 2 };
            assert_eq!(after[1], before[want], "seed {seed}");
        }
    }
    assert!(failed > 0);
}

/// With symmetry reduction, a simulated trace is replayed by the ignored
/// variables too, so that it ends in a state that breaks the rule.
#[test]
fn simulated_symmetric_runs_with_ignored_variables_end_in_the_failure() {
    let src = "var b: 0..3 = 0
var n: 0..9 = 0
actor Client count 3:
    var v: 0..1 = 0
    action Go:
        pick k from 0..3
        when v == 0
        v = 1
        n += 1
        b = k
    action Back:
        when v == 1 and b == 3
        v = 0
expect \"small\": always not (b == 2 and n == 3)
check:
    deadlock off
    engine simulate
    ignore b
";
    let r = &reports(src, None)[0];
    assert!(r.model.symmetry.is_some());
    let Verdict::Fails(t) = &r.result("small").unwrap().verdict else {
        panic!("no failure found");
    };
    let last = &t.steps.last().unwrap().state;
    assert_eq!(last[..2], [Value::Int(2), Value::Int(3)]);
}
