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
    let (r, graph) = qedo_checker::report::run_interactive(models.remove(0), &mut 0);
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

/// Rules about messages that name copies, in queues that each copy has.
#[test]
fn rules_that_look_into_a_channel() {
    let src = "type Msg = Hello(from: Node) | Bye
channel inbox per Node: Msg max 2 (reorder)
channel line: Msg max 2
actor Node count 3:
    var greeted: bool = false
    action Greet:
        when not greeted
        pick to from Node - {me}
        send Hello(from: me) on inbox[to]
        send Hello(from: me) on line
        greeted = true
expect \"not to itself\": always (all p in Node: Hello(from: p) not in inbox[p])
expect \"greeted\": always (all p in Node: all m in inbox[p]: m.from.greeted)
expect \"all in line\": always (len(line) == (count p in Node: p.greeted))
expect \"no bye\": always Bye not in line
expect \"an empty box\": always (some p in Node: len(inbox[p]) == 0)
expect \"quiet\": always (all p in Node: len(inbox[p]) == 0)
expect \"two at once\": possible (some p in Node: len(inbox[p]) == 2)
expect \"grows\": always len(line) >= len(was line)
check:
    deadlock off
";
    verdicts(
        src,
        &[
            "not to itself",
            "greeted",
            "all in line",
            "no bye",
            "an empty box",
            "two at once",
            "grows",
        ],
        &["quiet"],
    );
}

/// A number names one copy, so the copies are not interchangeable.
#[test]
fn queues_of_copies_with_a_number() {
    let model = |step: &str, rule: &str| {
        format!(
            "channel inbox per Node: 0..1 max 1
var to: Node or none = none
actor Node count 3:
    action Send:
        send 1 on inbox[me]
    action Choose:
        to = me
action Last(n: 1..3):
    {step}
expect \"rule\": always {rule}
check:
    deadlock off
"
        )
    };
    let quiet = "when to != none\n    send 0 on inbox[to]";
    verdicts(&model(quiet, "len(inbox[1]) == 0"), &[], &["rule"]);
    verdicts(&model(quiet, "len(inbox[4 - 1]) == 0"), &[], &["rule"]);
    let one = "(all p in Node: 0 not in inbox[p] or p == Node[2])";
    verdicts(&model("send 0 on inbox[2]", one), &["rule"], &[]);
    verdicts(&model("send 0 on inbox[n]", one), &[], &["rule"]);
    let reduced = |step: &str, rule: &str| {
        let report = &reports(&model(step, rule), None)[0];
        report.model.symmetry.is_some()
    };
    let plain = "(all p in Node: len(inbox[p]) <= 1)";
    assert!(reduced(quiet, plain));
    assert!(!reduced("send 0 on inbox[n]", plain));
    assert!(!reduced("send 0 on inbox[2]", plain));
    assert!(!reduced(quiet, "len(inbox[1]) <= 1"));
}

/// Copies stay interchangeable where a step works out whose queue it uses.
#[test]
fn queues_of_copies_that_a_step_chooses() {
    let states = |step: &str| {
        let src = format!(
            "channel inbox per Node: 0..1 max 1
var waiting: list of Node max 3 = []
var pair: (Node, 0..1) = any
const Few = {{Node[1], Node[2], Node[3]}}
def others(p: Node) = Node - {{p}}
actor Node count 3:
    var ready: bool = false
    action Wait:
        when len(waiting) < 3
        waiting = append(waiting, me)
        ready = true
    action Tell:
        {step}
expect \"one\": always (all p in Node: len(inbox[p]) <= 1)
check:
    deadlock off
"
        );
        let report = &reports(&src, None)[0];
        assert_eq!(report.error, None, "{src}");
        report.model.symmetry.is_some()
    };
    let send = "send 1 on inbox[to]";
    for step in [
        "when waiting != []\n        let to = first(waiting)",
        "when len(waiting) > 1\n        let to = last(rest(waiting))",
        "pick to from Node - {me}",
        "pick to from Few - {me}",
        "pick to from Node & {me}",
        "pick to from Few | Few",
        "pick to from Few | Node",
        "pick to from {n for n in Node if n.ready}",
        "pick to from others(me)",
        "let (to, n) = pair",
        "pick two from {pair}\n        let (to, n) = two",
        "let (to, n) = (Node[1], 1)",
    ] {
        let reduced = states(&format!("{step}\n        {send}"));
        // The last one names a copy.
        assert_eq!(reduced, !step.contains("Node[1]"), "{step}");
    }
    assert!(!states(
        "pick to from 1..3 - {2}\n        send 1 on inbox[to]"
    ));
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

/// A state that stands for others can itself have another one that stands for
/// it, here since each of two actors renames what the other refers to. Runs
/// must start from the states that the search stored.
#[test]
fn simulated_runs_start_from_stored_states() {
    let src = "var f: map P to Q = any
var g: map Q to P = any
actor P count 3:
    action Go:
        pick q from Q
        f[me] = q
actor Q count 3
expect \"round\": always (some p in P: g[f[p]] != p)
check:
    deadlock off
    engine simulate
    runs 300
";
    for seed in 0..5 {
        let opts = Options {
            seed: Some(seed),
            ..Options::default()
        };
        let r = &check_with(src, &opts).unwrap()[0];
        assert_eq!(r.error, None);
        assert!(r.model.symmetry.is_some());
        let Verdict::Fails(t) = &r.result("round").unwrap().verdict else {
            panic!("no failure found");
        };
        // The rule already fails in some initial state.
        assert_eq!(t.steps.len(), 1);
    }
}

/// Rules count their names from 0 again, so what steps know of theirs must not
/// count for a rule.
#[test]
fn rules_do_not_see_the_names_of_steps() {
    let numbers = "channel inbox per W: bool max 1
var k: 1..2 = 1
var sent: bool = false
actor W count 3:
    var u: bool = false
action S:
    pick w from W
    when not sent
    sent = true
    send true on inbox[w]
check:
    deadlock off
expect \"first is empty\": always (all x in {k, 1}: inbox[x] == [])
";
    verdicts(numbers, &[], &["first is empty"]);
    let shadow = numbers.replace("(all x in {k, 1}", "(all x in W: all x in {k, 1}");
    verdicts(&shadow, &[], &["first is empty"]);
}

/// The names in a rule keep what is known of them only in their own part.
#[test]
fn first_of_copies_with_names_of_unknown_type() {
    let src = "var m: map W to 0..1 = map w in W: 0
var done: bool = false
actor W count 2:
    action S:
        pick n from 1..1
        pick k from 1..1
        pick j from 1..1
        when not done
        m[me] = n
        done = true
check:
    deadlock off
expect \"not first\": always (all z in 0..0: all x in keys(m): all y in keys(m): x == y or first({x, y}) == y or m[x] == 0)
expect \"not last\": always (all z in 0..0: all x in keys(m): all y in keys(m): x == y or first({x, y}) == x or m[x] == 0)
";
    verdicts(src, &[], &["not first", "not last"]);
}

/// The last position of a process has no label, also when another has the
/// label `end`.
#[test]
fn a_label_with_the_name_of_the_last_position() {
    let src = "var x: 0..3 = 0
actor A:
    process:
        if x == 0:
            x = 1
            then end
            x = 2
        then
check:
    deadlock off
expect \"not later\": never (A is at end and x == 2)
expect \"not there\": never (A is at end and x == 1)
";
    verdicts(src, &["not later"], &["not there"]);
}

/// Only the copies of `A` would be swapped, not those of `D`.
#[test]
fn copies_that_are_keys_of_another_actor() {
    let src = "actor A count 2:
    var x: 0..1 = 0
    action Go:
        when all a in A: a.x == 0
        x = 1
    action Back:
        when x == 1
        x = 0
actor D in A:
    var v: 0..1 = 0
    action Up:
        when (some a in A: me == a and a.x == 1) and (all d in D: d.v == 0)
        v = 1
check:
    deadlock off
expect \"b\": always (all a in A: a.x == 0 or D[a].v == 1 or (all d in D: d.v == 0))
expect \"d == a\": always (some d in D: some a in A: d == a)
expect \"a == d\": always (some d in D: some a in A: a == d)
expect \"own key\": always (all d in D: all a in A: (a == d) == (D[a] == d))
";
    verdicts(src, &["d == a", "a == d", "own key"], &["b"]);
}

/// An error for one copy counts only if no other decides.
#[test]
fn errors_in_quantifiers_do_not_depend_on_the_order() {
    let src = "actor P count 2:
    var v: 0..2 = 0
    action Up:
        when all p in P: p == me or p.v == 0
        v = 2
check:
    deadlock off
expect \"all\": always not (all p in P: 10 / (p.v - 2) == 3)
expect \"some\": always (some p in P: 10 / (p.v - 2) == -5)
expect \"filter\": always (some p in P where 10 / (p.v - 2) == -5: p.v == 0)
expect \"first\": always (some i in 0..5: [7, 8][i] == 7)
expect \"last\": always (some i in 0..1: 4 / i == 4)
expect \"none decides\": always (all i in 0..1: 4 / i == 4)
expect \"wrong\": always (some i in 0..1: 4 / i == 5)
";
    verdicts(
        src,
        &["all", "some", "filter", "first", "last"],
        &["none decides", "wrong"],
    );
}

#[test]
fn a_restart_gives_names_not_copies() {
    let src = "const Names = {ana, ben}
actor X in Names (may crash, restart resetting o):
    var o: Names = any of {me}
    action G:
        o = ana
expect \"names\": always {X[ben].o} subset of Names
";
    verdicts(src, &["names"], &[]);
}

/// At N = 0 the variable can only be `none`, which is no mistake in the rule.
#[test]
fn comparisons_with_an_empty_type() {
    let src = "const N = 1
const S = 1..N
var y: S or none = none
action T:
    y = none
check:
    N in 0..2
expect \"none\": always (y == 1 or y == 2 or y == none)
";
    verdicts(src, &["none"], &[]);
}

#[test]
fn faults_can_hit_every_message_of_a_queue() {
    let of = |option: &str, rules: &str| {
        format!(
            "type M = A | B
channel net: M max 4 ({option})
var sent: 0..3 = 0
action Send:
    when sent < 3
    if sent == 1:
        send B on net
    else:
        send A on net
    sent += 1
check:
    deadlock off
{rules}"
        )
    };
    let lost = "expect \"last\": never (sent == 3 and net == [A, B])
expect \"first\": never (sent == 3 and net == [B, A])
expect \"middle\": never (sent == 3 and net == [A, A])
expect \"order\": never net == [B, B]
";
    verdicts(&of("lossy", lost), &["order"], &["last", "first", "middle"]);
    let twice = "expect \"last\": never net == [A, B, A, A]
expect \"first\": never net == [A, A, B, A]
expect \"middle\": never net == [A, B, B, A]
expect \"order\": never net == [B, A, B, A]
";
    verdicts(
        &of("duplicate", twice),
        &["order"],
        &["last", "first", "middle"],
    );
}

#[test]
fn patterns_with_an_empty_type() {
    let src = "const N = 1
const Names = {ana, ben}
const S = {i for i in Names if N > 0}
var y: S or none = none
var hit: bool = false
action T:
    match y:
        case ana:
            hit = true
        case none:
            hit = false
check:
    N in 0..2
expect \"no hit\": never hit
";
    verdicts(src, &["no hit"], &[]);
}

/// Working out the types for symmetry took twice as long for each operator.
#[test]
fn long_chains_take_no_time() {
    let ends = |src: String| {
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(qedo_checker::check(&src).is_ok());
        });
        let ok = wait.recv_timeout(std::time::Duration::from_secs(60));
        assert_eq!(ok, Ok(true));
    };
    let model = |defs: &str, set: &str| {
        format!(
            "{defs}var last: 0..90 = 0\nactor P count 2:\n    var v: 0..1 = 0\n    action G:\n\
             \x20       when v == 1\n        for x in {set}:\n            last = x + x{}\ncheck:\n    deadlock off\n",
            " + x".repeat(60)
        )
    };
    let less: String = (0..60).map(|i| format!(" - {{{i}}}")).collect();
    ends(model("", &format!("(0..90){less}")));
    let mut defs = String::from("def d0(x: 0..1) = x..1\n");
    for i in 1..60 {
        defs += &format!("def d{i}(x: 0..1) = d{}(x) | d{0}(x)\n", i - 1);
    }
    ends(model(&defs, "d59(v)"));
}

/// Each pass of a loop ends a step, also when only some ways through its body
/// do.
#[test]
fn a_loop_never_runs_two_passes_in_one_step() {
    let head =
        "type M = A | B\ntype O = C(n: 0..1) | D\nvar c: M or none = A\nvar o: O = C(n: 0)\n\
                var x: 0..3 = 0\nvar s: set of 0..1 = {}\nactor P:\n    process:\n        loop:\n";
    let tail =
        "check:\n    deadlock off\nexpect \"rule\": always x != 1\nexpect \"any\": always x <= 3\n";
    for body in [
        "match c:\n    case A: x = 1 - x\n    case B:\n        then foo",
        "match c:\n    case B:\n        then foo\n    case A: x = 1 - x",
        "x = 1\nmatch c:\n    case B:\n        then foo\n    case none:\n        then bar",
        "x = 1\nmatch o:\n    case C(n: 1):\n        then foo\n    case D:\n        then bar",
        "match o:\n    case C(n: _): x = 1 - x\n    case D:\n        then foo",
        "match o:\n    case D:\n        then foo\n    case C(n: _): x = 1 - x",
        "for i in s:\n    x = 2\n    then tick\nx = 1 - x",
        "x = 1\nfor i in s:\n    then tick",
        "x = 1\nfor i in s:\n    loop:\n        x = 2",
        "x = 1\nfor i in {}:\n    then tick",
        "x = 1\nfor i in {me} - {me}:\n    then tick",
    ] {
        let body = body.replace('\n', "\n            ");
        let src = format!("{head}            {body}\n{tail}");
        verdicts(&src, &["any"], &["rule"]);
    }
}

/// A body that always ends its step gets no step without effect.
#[test]
fn a_loop_that_always_ends_its_step() {
    let states = |vars: &str, body: &str| {
        let body = body.replace('\n', "\n            ");
        let src = format!(
            "type O = C(n: 0..1) | D\nvar x: 0..1 = 0\n{vars}\nactor P:\n    process:\n        loop:\n\
             \x20           {body}\nexpect \"rule\": always x <= 1\n"
        );
        qedo_checker::check(&src).unwrap()[0].states
    };
    let plain = states("", "x = 1 - x\nthen a");
    assert_eq!(plain, states("", "x = 1 - x"));
    let o = "var o: O = D";
    for (vars, body) in [
        ("", "for i in 0..0:\n    x = 1 - x\n    then a"),
        ("", "for i in [3]:\n    x = 1 - x\n    then a"),
        ("", "for i in {3: 1}:\n    x = 1 - x\n    then a"),
        (
            o,
            "x = 1 - x\nmatch o:\n    case C(n: _):\n        then b\n    case D:\n        then a",
        ),
        (
            o,
            "x = 1 - x\nmatch o:\n    case C(n: 1):\n        then b\n    case _:\n        then a",
        ),
        (
            "type E = u | v\nvar m: E = v",
            "x = 1 - x\nmatch m:\n    case u:\n        then b\n    case v:\n        then a",
        ),
    ] {
        // Inside of a `for`, the step after `then` is one more place, and so is
        // one with another name.
        let more = usize::from(body.starts_with("for") || body.contains("then b"));
        assert_eq!(states(vars, body), plain + more, "{body}");
    }
}
