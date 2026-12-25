//! Symmetry reduction: one state per class, the same verdicts, real traces,
//! and no reduction where the model tells copies apart.

use qedo_checker::explore::{self, Options};
use qedo_checker::ir::Model;
use qedo_checker::symmetry::{detect, Symmetry};
use qedo_checker::value::Value;
use qedo_checker::{render, Verdict};
use std::collections::HashSet;
use std::sync::Arc;

const CASE: &str = include_str!("../cases/symmetry.qed");
const LOCALS: &str = include_str!("../cases/locals_hidden.qed");
const READERS: &str = include_str!("../../../qedo-core/tests/scenarios/readers_writers.qed");

const LOCK: &str = "model \"Broken lock\"

var holder: Client or none = none
var inside: set of Client = {}

actor Client count 4:
    var visits: 0..2 = 0
    process:
        loop:
            when holder == none or visits == 1
            holder = me
            inside = inside | {me}
            then enter
            inside = inside - {me}
            visits = (visits + 1) mod 2
            holder = none
            then leave

expect \"one inside\": always len(inside) <= 1
expect \"two can be inside\": possible len(inside) == 2
";

/// Copies that point at each other: alike one by one, told apart only by
/// how they are linked, so the order of look-alike copies matters.
const FRIENDS: &str = "model \"Friends\"

actor Client count 4:
    var friend: Client or none = none
    action Befriend:
        pick c from Client
        when friend == none and c != me
        friend = c
    action Stuck:
        when friend == me
        friend = none

expect \"no one befriends themselves\": always (all c in Client: c.friend != c)
";

fn model(src: &str) -> Model {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    qedo_checker::compile::compile(src, &parsed.model)
        .expect("model compiles")
        .remove(0)
}

fn symmetry_of(m: &Model) -> Option<Symmetry> {
    let init = explore::initial_states(m).expect("initial states");
    detect(m, &init).symmetry
}

fn states(m: &Model) -> Vec<Vec<Value>> {
    let init = explore::initial_states(m).expect("initial states");
    let (ex, _) = explore::explore(m, init);
    (0..ex.graph.states.len() as u32)
        .map(|i| ex.graph.state(i).to_vec())
        .collect()
}

/// The reduced search keeps exactly one state of each class of the full one.
#[test]
fn one_state_is_kept_per_class() {
    for src in [CASE, READERS, LOCK, LOCALS, FRIENDS] {
        let mut m = model(src);
        let sym = symmetry_of(&m).expect("copies are interchangeable");
        let full = states(&m);
        let classes: HashSet<Vec<Value>> = full.iter().map(|s| sym.canon(s.clone())).collect();
        m.symmetry = Some(Arc::new(sym));
        let reduced: HashSet<Vec<Value>> = states(&m).into_iter().collect();
        assert!(reduced.len() < full.len());
        assert_eq!(reduced, classes);
    }
}

/// Every order of `0..n`.
fn orders(n: u32) -> Vec<Vec<u32>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for o in orders(n - 1) {
        for i in 0..n as usize {
            let mut x = o.clone();
            x.insert(i, n - 1);
            out.push(x);
        }
    }
    out
}

/// Every arrangement of a state has the same form, renaming copies is
/// undone by the inverse renaming, and a form is its own form.
#[test]
fn the_form_of_a_state_does_not_depend_on_its_arrangement() {
    for src in [CASE, LOCK, LOCALS, FRIENDS] {
        let m = model(src);
        let sym = symmetry_of(&m).expect("copies are interchangeable");
        let n = sym.groups[0].copies;
        let all = orders(n);
        assert_eq!(all.len(), (1..=n as usize).product::<usize>());
        for s in states(&m) {
            let c = sym.canon(s.clone());
            assert_eq!(sym.canon(c.clone()), c);
            for p in &all {
                let t = sym.permute(0, &s, p);
                assert_eq!(sym.canon(t.clone()), c);
                let mut inv = vec![0; p.len()];
                for (i, &x) in p.iter().enumerate() {
                    inv[x as usize] = i as u32;
                }
                assert_eq!(sym.permute(0, &t, &inv), s);
            }
        }
    }
}

/// Counts of steps are shared out between the copies, and add up to the
/// number of steps.
#[test]
fn fired_counts_add_up() {
    for src in [CASE, LOCK] {
        let r = &qedo_checker::check(src).unwrap()[0];
        let total: u64 = r.fired.iter().map(|(_, n)| n).sum();
        assert_eq!(total, r.steps as u64, "{:?}", r.fired);
        let client: Vec<u64> = r
            .fired
            .iter()
            .filter(|(u, _)| u.starts_with("Client["))
            .map(|(_, n)| *n)
            .collect();
        assert!(client.iter().all(|&n| n > 0));
        assert!(client.iter().max().unwrap() - client.iter().min().unwrap() <= 1);
    }
    // A step no copy takes stays at zero for every copy.
    let r = &qedo_checker::check(FRIENDS).unwrap()[0];
    let stuck: Vec<u64> = r
        .fired
        .iter()
        .filter(|(u, _)| u.ends_with(".Stuck"))
        .map(|(_, n)| *n)
        .collect();
    assert_eq!(stuck, vec![0; 4]);
    assert!(
        render(r).contains("Never happened: Client[1].Stuck"),
        "{}",
        render(r)
    );
}

#[test]
fn verdicts_are_the_same_with_and_without_symmetry() {
    for src in [CASE, READERS, LOCK, LOCALS] {
        let with = &qedo_checker::check(src).unwrap()[0];
        let off = Options {
            symmetry: Some(false),
            ..Options::default()
        };
        let without = &qedo_checker::check_with(src, &off).unwrap()[0];
        assert!(with.states < without.states);
        let verdict = |r: &qedo_checker::Report| -> Vec<(String, u8, usize)> {
            r.results
                .iter()
                .map(|p| match &p.verdict {
                    Verdict::Holds => (p.name.clone(), 0, 0),
                    Verdict::Witnessed(t) => (p.name.clone(), 1, t.steps.len()),
                    Verdict::Fails(t) => (p.name.clone(), 2, t.steps.len()),
                    Verdict::Unknown(_) => (p.name.clone(), 3, 0),
                })
                .collect()
        };
        assert_eq!(verdict(with), verdict(without));
        assert!(render(with).contains("Note: symmetry: the copies of"));
        assert!(!render(without).contains("Note: symmetry"));
    }
}

/// Traces found in the reduced space are replayed into real runs.
#[test]
fn traces_are_real_runs() {
    // An ignored variable may differ between the stored state and the run.
    let ticking = LOCK
        .replace(
            "            then enter\n",
            "            ticks = (ticks + 1) mod 4\n            then enter\n",
        )
        .replace("var inside", "var ticks: 0..3 = 0\nvar inside")
        + "\ncheck:\n    ignore ticks\n";
    for src in [LOCK.to_string(), ticking] {
        traces_replay(&src, 8);
    }
}

fn traces_replay(src: &str, min_steps: usize) {
    let r = &qedo_checker::check(src).unwrap()[0];
    assert!(render(r).contains("Note: symmetry: the copies"));
    let m = &r.model;
    let mut checked = 0;
    for p in &r.results {
        let (Verdict::Fails(t) | Verdict::Witnessed(t)) = &p.verdict else {
            continue;
        };
        for w in t.steps.windows(2) {
            let u = w[1].unit.expect("a step") as usize;
            let next = qedo_checker::exec::successors(m, &w[0].state, u);
            assert!(next.iter().any(|o| matches!(
                o,
                qedo_checker::exec::Outcome::Next { state, events, .. }
                    if state.as_slice() == &*w[1].state && *events == w[1].events
            )));
            checked += 1;
        }
    }
    assert!(checked >= min_steps, "{checked}");
}

#[test]
fn reports_do_not_depend_on_the_number_of_workers() {
    for src in [CASE, LOCK] {
        let one = render(&qedo_checker::check(src).unwrap()[0]);
        let four = Options {
            workers: 4,
            ..Options::default()
        };
        let many = render(&qedo_checker::check_with(src, &four).unwrap()[0]);
        assert_eq!(one, many);
    }
}

/// With many alike copies only sorting is used: still one state per
/// arrangement it reaches, and the same verdicts.
#[test]
fn many_copies_are_sorted() {
    let src = LOCK.replace("count 4", "count 7");
    let with = &qedo_checker::check(&src).unwrap()[0];
    let off = Options {
        symmetry: Some(false),
        ..Options::default()
    };
    let without = &qedo_checker::check_with(&src, &off).unwrap()[0];
    assert!(with.states * 100 < without.states);
    assert_eq!(
        with.results
            .iter()
            .map(|p| matches!(p.verdict, Verdict::Holds | Verdict::Witnessed(_)))
            .collect::<Vec<_>>(),
        without
            .results
            .iter()
            .map(|p| matches!(p.verdict, Verdict::Holds | Verdict::Witnessed(_)))
            .collect::<Vec<_>>()
    );
}

/// Things that tell copies apart turn the reduction off.
#[test]
fn copies_told_apart_are_not_reduced() {
    let base = "var holder: Client or none = none
var order: list of Client max 3 = []
var n: 0..3 = 0
var votes: map Client to 0..3 = map c in Client: 0
type Pt = { x: 0..3, y: 0..3 }
var pt: Pt = Pt { x: 0, y: 0 }
var inside: set of Client = {}

actor Client count 3:
    var v: 0..3 = 0
    action Go:
        when holder == none
        holder = me
";
    let cases = [
        "expect \"x\": always (Client[1].v == 0 or true)\n",
        "expect \"x\": always (all c in Client: c.id >= 1)\n",
        "expect \"x\": always (all c in Client: all d in Client: c < d or c == d or d < c)\n",
        "expect \"x\": always (holder == none or min(Client) == min(Client))\n",
        "expect \"x\": always len([c for c in Client]) == 3\n",
        "expect \"x\": always (holder == none or first(Client) != holder or true)\n",
        "expect \"x\": for each c in Client: always c.v <= 3\n",
        "expect \"x\": always (holder == none or holder != Client[2])\n",
        "action Line:\n    when len(order) == 0\n    for c in Client:\n        order = append(order, c)\n",
        "monitor \"m\":\n    var seen: 0..3 = 0\n    on Client[k].Go:\n        seen = 1\n",
        "expect \"x\": always (holder == none or max(holder, holder) == holder)\n",
        "expect \"x\": always len([c for c in inside]) <= 3\n",
        "expect \"x\": always (order[0] < order[0] or true)\n",
        "expect \"x\": always {0: c for c in Client}[0].v <= 3\n",
        "expect \"x\": always {c.v: c for c in Client}[0].v <= 3\n",
        "expect \"x\": always ((holder if n > 1 else none) < holder or true)\n",
    ];
    for extra in cases {
        let src = format!("{base}{extra}");
        let parsed = qedo_core::parse(&src);
        if parsed.has_errors() {
            panic!("{extra}: {:?}", parsed.diagnostics);
        }
        let ms = match qedo_checker::compile::compile(&src, &parsed.model) {
            Ok(ms) => ms,
            Err(d) => panic!("{extra}: {d:?}"),
        };
        assert!(symmetry_of(&ms[0]).is_none(), "{extra}");
    }
    // Comparing with numbers, or over numbers, is fine.
    let fine = [
        "expect \"x\": always (all c in Client: c.v < 3 or c.v == 3)\n",
        "expect \"x\": always (all i in 1..3: i < 4)\n",
        "expect \"x\": always {c: c.v for c in Client} != votes or n == 0\n",
        "expect \"x\": always {i mod 2: i for i in 1..3}[1] == 3\n",
        "expect \"x\": always max(n, 1) >= 1\n",
        "expect \"x\": always (holder == none or holder in Client)\n",
        "expect \"x\": always (all i in 1..3: all j in 1..3: i < j or i >= j)\n",
        "expect \"x\": always (all c in Client: c.v + 1 > 0 and c.v * 2 >= 0 and 3 - c.v >= 0 and -c.v <= 0)\n",
        "expect \"x\": always (len(order) < 4 and abs(n) < 4 and votes[holder] < 4 or holder == none)\n",
        "expect \"x\": always (pt.x <= pt.y or pt.x > pt.y)\n",
        "expect \"x\": always ((n if n > 1 else 0) < 4)\n",
        "expect \"x\": always (was n < 4 and (not (n > 3)) < true)\n",
        "expect \"x\": always (n + 0 < 4)\n",
        "monitor \"m\":\n    var seen: 0..3 = 0\n    on Client sends x:\n        seen = 1\n",
    ];
    for extra in fine {
        let m = model(&format!("{base}{extra}"));
        assert!(symmetry_of(&m).is_some(), "{extra}");
    }
}

/// Initial states that single out a copy turn the reduction off.
#[test]
fn initial_states_must_be_alike_for_every_copy() {
    let m = model(LOCK);
    let init = explore::initial_states(&m).expect("initial states");
    let holder = m
        .slots
        .iter()
        .position(|s| s.name == "holder")
        .expect("a holder slot");
    // Copy 2 is moved by swapping copies 1 and 2; copy 3 only by rotating.
    for c in [1, 2] {
        let mut init = init.clone();
        init[0][holder] = Value::Actor(0, c);
        assert!(detect(&m, &init).symmetry.is_none());
    }
    assert!(detect(&m, &init).symmetry.is_some());
}

/// Liveness keeps every state, and says why.
#[test]
fn properties_about_runs_turn_it_off() {
    let src = format!("{LOCK}expect \"someone enters\": eventually len(inside) == 1\n");
    let r = &qedo_checker::check(&src).unwrap()[0];
    let text = render(r);
    assert!(text.contains("symmetry reduction was not used"), "{text}");
    let off = Options {
        symmetry: Some(false),
        ..Options::default()
    };
    assert_eq!(
        r.states,
        qedo_checker::check_with(&src, &off).unwrap()[0].states
    );
}

/// A runtime error is reported for a copy that hits it in the real run.
#[test]
fn runtime_errors_name_a_copy_that_hits_them() {
    let src = "model \"Crash\"

actor Client count 3:
    var friend: Client or none = none
    var v: 0..3 = 0
    action Befriend:
        pick c from Client
        when friend == none and c != me
        friend = c
    action Divide:
        when friend != none and friend.friend != none
        v = 3 / (v - v)
";
    let r = &qedo_checker::check(src).unwrap()[0];
    assert!(render(r).contains("Note: symmetry: the copies"));
    let p = r.result("no runtime errors").expect("a result");
    let Verdict::Fails(t) = &p.verdict else {
        panic!("{:?}", p.verdict)
    };
    let failure = t.failure.as_deref().expect("a message");
    let unit = r
        .model
        .units
        .iter()
        .position(|u| failure.starts_with(&format!("{} tried", u.name)))
        .expect("a unit named");
    let last = &t.steps.last().unwrap().state;
    assert!(qedo_checker::exec::successors(&r.model, last, unit)
        .iter()
        .any(|o| matches!(o, qedo_checker::exec::Outcome::Error(_))));
    traces_replay(src, 2);
}

/// A copy taken out of a message is as good a name for a queue as `me`.
#[test]
fn queues_of_copies_from_messages() {
    let src = |act: &str| {
        format!(
            "type Note = Num(n: 0..3) | Tell(who: Client)\nchannel net: Note max 1\n\
             channel box per Client: Note max 1\nvar got: Note or none = none\n\
             var last: Note = Num(n: 0)\nactor Client count 3:\n    action Ask:\n\
             \x20       when got == none\n        got = Tell(who: me)\n        last = Tell(who: me)\n\
             action Answer:\n    match {act}\n        case _:\n            got = none\n\
             expect \"x\": always len(net) == 0\n"
        )
    };
    for act in [
        "last:\n        case Tell(who: c):\n            send Num(n: 1) on box[c]",
        "got:\n        case Tell(who: c):\n            send Num(n: 1) on box[c]",
    ] {
        assert!(symmetry_of(&model(&src(act))).is_some(), "{act}");
    }
    let act = "last:\n        case Num(n: i):\n            send Num(n: 1) on box[i + 1]";
    assert!(symmetry_of(&model(&src(act))).is_none());
}

/// Two real steps can be one step of the reduced graph, here `Give` to the
/// holder and to another client. A rule can fail at one of them only.
#[test]
fn rules_about_steps_look_at_every_real_step() {
    let head = "var holder: Client or none = none
var times: 0..2 = 0
actor Client count 3
action Give(to: Client):
    when times < 2
    times += 1
    holder = to
done when true
";
    let first = "    0. initial state: holder = none, times = 0\n    \
                 1. Give: holder = Client[1], times = 1\n    ";
    let (same, other) = (
        "2. Give: times = 2\n",
        "2. Give: holder = Client[2], times = 2\n",
    );
    let long = "times == 0 or was holder == none";
    let error = "1 / (times - 2) == 0";
    for (rule, last, why) in [
        (
            format!("always ({long} or holder == was holder)"),
            other,
            None,
        ),
        (
            format!("always ({long} or holder != was holder)"),
            same,
            None,
        ),
        (
            "possible was holder != none and holder != was holder".into(),
            other,
            None,
        ),
        (
            "possible times == 2 and holder == was holder".into(),
            same,
            None,
        ),
        (
            format!("always ({long} or holder == was holder or {error})"),
            other,
            Some("zero"),
        ),
        (
            format!("always ({long} or holder != was holder or {error})"),
            same,
            Some("zero"),
        ),
        (
            format!("always ({long} or (holder != was holder and {error}))"),
            same,
            None,
        ),
        (
            format!("always ({long} or (holder == was holder and {error}))"),
            same,
            Some("zero"),
        ),
    ] {
        let src = format!("{head}expect \"rule\": {rule}\n");
        let [on, off] = ["", "check:\n    symmetry off\n"].map(|check| {
            let src = format!("{src}{check}");
            render(&qedo_checker::check(&src).unwrap()[0])
        });
        assert!(on.contains("were checked once"), "{on}");
        assert!(on.contains(&format!("{first}{last}")), "{rule}: {on}");
        assert!(why.is_none_or(|why| on.contains(why)), "{rule}: {on}");
        let result = |text: &str| text.lines().nth(1).unwrap().to_string();
        assert_eq!(result(&on), result(&off), "{rule}");
    }
}

/// At the last step, some choices of `to` break the rule, and the others make
/// an error in it. The run shows a step that does what was found.
#[test]
fn the_last_step_does_what_was_found() {
    let model = |to: &str, broken: &str| {
        format!(
            "var holder: Client or none = none
var times: 0..3 = 0
actor Client count 3
action Give(to: Client):
    when times < 3 and (times != 1 or to != holder)
    times += 1
    holder = to
done when true
expect \"rule\": always (times < 3 or (holder {to} was holder and {broken}))
"
        )
    };
    let error = "1 / (times - 3) == 0";
    for to in ["!=", "=="] {
        let src = model(to, error);
        let text = render(&qedo_checker::check(&src).unwrap()[0]);
        let run = "1. Give: holder = Client[1], times = 1\n    \
                     2. Give: holder = Client[2], times = 2\n    \
                     3. Give: times = 3\n";
        assert!(text.contains(run), "{text}");
        assert_eq!(text.contains("zero"), to == "==", "{text}");
    }
}

/// Where the state of the graph depends on the names of the copies, a run must
/// still take real steps.
#[test]
fn runs_through_states_with_other_names() {
    let holds = "expect \"rule\": never ";
    // Two groups that refer to each other.
    let servers = format!(
        "actor Server count 3
actor Client count 2:
    var now: Server or none = none
    var before: Server or none = none
    action Move(to: Server):
        before = now
        now = to
done when true
{holds}(some c, d in Client where c != d: c.before != none and c.before == d.before and c.now != d.now)
"
    );
    // More orders of the copies than are tried.
    let peers = format!(
        "var n: 0..2 = 0
actor P count 8:
    var peer: P or none = none
    action Join(q: P):
        when n < 2 and peer == none and q != me
        n += 1
        peer = q
done when true
{holds}(some p, q in P where p != q: p.peer != none and q.peer != none and p.peer != q.peer and p.peer.peer == none and q.peer.peer == none)
"
    );
    for (src, steps) in [(servers, 4), (peers, 2)] {
        traces_replay(&src, steps);
        let result = |src: &str| {
            let text = render(&qedo_checker::check(src).unwrap()[0]);
            text.lines().nth(1).unwrap().to_string()
        };
        assert_eq!(
            result(&src),
            result(&format!("{src}check:\n    symmetry off\n"))
        );
    }
    // Where a rule does not say which step is the last one.
    let stuck = "actor Server count 3
actor Client count 2:
    var now: Server or none = none
    var before: Server or none = none
    action Move(to: Server):
        when not over()
        before = now
        now = to
def over() = (some c, d in Client where c != d: c.before != none and c.before == d.before and c.now != d.now)
done when not over()
";
    traces_replay(stuck, 4);
    let results = &qedo_checker::check(stuck).unwrap()[0];
    let stuck = results.results.iter().find(|r| r.name == "no deadlock");
    let Verdict::Fails(t) = &stuck.unwrap().verdict else {
        panic!("a deadlock")
    };
    let m = &results.model;
    let last = &t.steps.last().unwrap().state;
    let next = (0..m.units.len()).map(|u| qedo_checker::exec::successors(m, last, u));
    assert_eq!(next.flatten().count(), 0);
}

/// Copies that are keys of a map look the same whatever their numbers are.
#[test]
fn keys_of_maps() {
    let src = "var state: map Worker to 0..1 = map w in Worker: 0
var last: Worker or none = none
actor Worker count 3:
    action Work:
        when state[me] == 0
        state[me] = 1
        last = me
done when true
expect \"one at a time\": always (count w in Worker: state[w] == 1) <= 1
";
    traces_replay(src, 2);
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("4 reachable states"), "{text}");
}

/// `ignore` leaves the values of a variable out of the states of the graph, but
/// a run shows those that it really has.
#[test]
fn runs_show_ignored_variables() {
    let src = "var n: 0..2 = 0
var history: list of 0..2 max 3 = []
action Up:
    when n < 2
    n += 1
    history = append(history, n)
action Reset:
    when n == 2
    n = 0
    history = [0]
done when true
expect \"no reset\": never (n < was n)
check:
    ignore history
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    let run = "2. Up: n = 2, history = [1, 2]\n    3. Reset: n = 0, history = [0]\n";
    assert!(text.contains(run), "{text}");
}

/// Two actions can lead to the same state. The run shows the one that the rule
/// is about, and the real values in a run that repeats forever too.
#[test]
fn runs_with_ignored_variables_keep_their_actions() {
    let src = "var stock: 0..2 = 2
var history: list of 0..2 max 3 = []
actor Client count 2:
    action Buy:
        when stock > 0
        stock -= 1
        history = append(history, 1)
    action Steal:
        when stock > 0
        stock -= 1
        history = append(history, 2)
done when true
scenario \"steal then buy\": Client[2].Steal then Client[1].Buy
expect \"never steal twice\": never (Client[1].Steal then Client[2].Steal)
check:
    ignore history
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    let runs = [
        "1. Client[2].Steal: stock = 1, history = [2]\n    \
         2. Client[1].Buy: stock = 0, history = [2, 1]\n",
        "1. Client[1].Steal: stock = 1, history = [2]\n    \
         2. Client[2].Steal: stock = 0, history = [2, 2]\n    the pattern is complete here\n",
    ];
    for run in runs {
        assert!(text.contains(run), "{run}\n{text}");
    }
    let src = "var n: 0..3 = 0
var history: list of 0..3 max 2 = []
action One:
    when n == 0
    n = 1
    history = append(history, 1)
action Two:
    when n == 0
    n = 2
    history = append(history, 2)
action Three:
    when n == 1 or n == 2
    n = 3
    history = append(history, 3)
done when true
expect \"back\": n == 2 leads to n == 0
check:
    ignore history
";
    let report = &qedo_checker::check(src).unwrap()[0];
    let text = render(report);
    let run = "1. Two: n = 2, history = [2]\n    2. Three: n = 3, history = [2, 3]\n    \
               3. nothing more happens (the run stays here) (back to step 2";
    assert!(text.contains(run), "{text}");
    let Verdict::Fails(t) = &report.results[0].verdict else {
        panic!("{text}");
    };
    assert_eq!(t.steps[2].state, t.steps[3].state);
}

/// What an ignored variable holds does not make states different, also if it
/// holds copies.
#[test]
fn copies_in_ignored_variables() {
    let src = "var log: map A to (A or none) = map i in A: none
var h: A or none = none
actor A count 3:
    action Go:
        h = me
    action Note(a: A):
        log[a] = me
done when true
check:
    ignore log
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("2 reachable states"), "{text}");
}

/// With its real values, an ignored variable can make a step an error.
#[test]
fn runs_that_ignored_variables_do_not_allow() {
    let src = "var n: 0..1 = 0
var h: list of 0..1 max 3 = []
action Up:
    when n == 0
    n = 1
    h = append(h, 1)
action Down:
    when n == 1
    n = 0
    h = append(h, 0)
expect \"rule\": never (Up then Down then Up then Down)
check:
    ignore h
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    let note = "Note: `ignore`: the run shown for \"rule\" leaves out what happens to the ignored \
                variables, and step 4 is not possible with their values: `h` would become \
                [1, 0, 1, 0]; its type is list of 0..1 max 3. Without `ignore`, the result may be \
                another one.\n";
    assert!(text.contains(note), "{text}");
    // `int in` ends only the search.
    let src = "var n: 0..1 = 0
var h: int = 0
action Go:
    n = 1 - n
    h += 1
expect \"rule\": never (Go then Go then Go)
check:
    ignore h
    int in 0..2
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("    3. Go: n = 1, h = 3\n"), "{text}");
    assert!(!text.contains("Note: `ignore`"), "{text}");
}

/// A run that is shown to repeat forever can do so with its real values.
#[test]
fn runs_that_repeat_with_ignored_variables() {
    let model = |var: &str, step: &str, more: &str| {
        let src = format!(
            "var n: 0..1 = 0
var done: bool = false
{var}
action Up:
    when n == 0
    n = 1
    {step}
action Down:
    when n == 1
    n = 0
action Win:
    when n == 1
    done = true
expect \"wins\": eventually done
check:
    ignore h
{more}"
        );
        render(&qedo_checker::check(&src).unwrap()[0])
    };
    let run = "\"wins\" fails after 2 steps (a run that repeats forever)";
    let note = "the run shown for \"wins\" leaves out what happens to the ignored variables, and \
                it cannot repeat forever with their values";
    let text = model("var h: list of 0..1 max 2 = []", "h = append(h, 1)", "");
    let why = format!("{note}: `h` would become [1, 1, 1]; its type is list of 0..1 max 2. ");
    assert!(text.contains(run) && text.contains(&why), "{text}");
    // Each round leads to 2, but no run is at 2 more than once.
    let text = model("var h: 0..3 = 0", "pick p from 1..2\n    h += p", "");
    assert!(text.contains(run) && text.contains(note), "{text}");
    // Only a run that stops counting can go on.
    let text = model("var h: 0..3 = 0", "pick p from 0..1\n    h += 1 - p", "");
    assert!(text.contains(run) && !text.contains(note), "{text}");
    // Only the second choice can go on, which takes three rounds to tell.
    let step = "pick p from 0..1\n    h = 2 if h in {1, 2} else h + (9 if p == 0 else 1)";
    let text = model("var h: 0..9 = 0", step, "");
    assert!(
        text.contains("    1. Up: n = 1, h = 1\n") && !text.contains(note),
        "{text}"
    );
    // `int in` ends only the search, so this has no end.
    let text = model("var h: int = 0", "h += 1", "    int in 0..5\n");
    assert!(text.contains(run) && !text.contains(note), "{text}");
    // Round and round, or the same from some round on.
    for step in ["h = (h + 1) mod 6", "h = max(h, 3)", "h = min(h + 2, 5)"] {
        let text = model("var h: 0..9 = 0", step, "");
        assert!(
            text.contains(run) && !text.contains("Note: `ignore`"),
            "{text}"
        );
    }
}

/// Which step was taken shows only later, if it changed no other variable.
#[test]
fn runs_that_need_another_choice() {
    let model = |choice: &str| {
        let src = format!(
            "var busy: bool = false
var log: list of 0..1 max 3 = []
action Start(quiet: bool):
    when not busy
    busy = true
    if {choice}:
        log = append(log, 1)
action Stop:
    when busy
    busy = false
    log = append(log, 0)
expect \"rule\": never (Start then Stop then Start then Stop)
check:
    ignore log
"
        );
        render(&qedo_checker::check(&src).unwrap()[0])
    };
    let runs = [
        ("quiet", ["", "[0]", "", "[0, 0]"]),
        ("not quiet", ["[1]", "[1, 0]", "", "[1, 0, 0]"]),
    ];
    for (choice, logs) in runs {
        let text = model(choice);
        for (i, log) in logs.iter().enumerate() {
            let (name, busy) = [("Start", true), ("Stop", false)][i % 2];
            let log = if log.is_empty() {
                "".into()
            } else {
                format!(", log = {log}")
            };
            let step = format!("    {}. {name}: busy = {busy}{log}\n", i + 1);
            assert!(text.contains(&step), "{text}");
        }
        assert!(!text.contains("Note: `ignore`"), "{text}");
    }
    let text = model("true");
    assert!(
        text.contains("step 4 is not possible with their values: `log` would"),
        "{text}"
    );
}

/// The reason is about the step that is shown.
#[test]
fn reasons_with_several_choices() {
    let src = "var n: 0..3 = 0
var h: list of 0..9 max 1 = []
action Up(p: 1..3):
    when n == 0
    n = p
    h = append(h, p)
action Down:
    when n > 0
    n = 0
expect \"rule\": never ([n == 1] then Down then [n == 3])
check:
    ignore h
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(
        text.contains("step 3 is not possible with their values. "),
        "{text}"
    );
    let text = render(&qedo_checker::check(&src.replace("max 1", "max 3")).unwrap()[0]);
    assert!(text.contains("    3. Up: n = 3, h = [1, 3]\n"), "{text}");
}

/// There can be too many real runs to try all.
#[test]
fn runs_with_very_many_choices() {
    let src = "var n: 0..1 = 0
var h: 0..9999 = 0
action Go(p: 1..9):
    n = 1 - n
    h = 10 * h + p
expect \"rule\": never (Go then Go then Go then Go then Go)
check:
    ignore h
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    let note = "step 5 is not possible with those of their values that were tried. ";
    assert!(text.contains(note), "{text}");
}

/// The last step breaks the rule, also where the rule reads what is ignored.
#[test]
fn last_steps_with_ignored_variables() {
    let src = "var n: 0..1 = 0
var h: 0..1 = 0
action Go(p: 0..1):
    n = 1
    h = p
expect \"rule\": always h == was h
check:
    ignore h
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("    1. Go: n = 1, h = 1\n"), "{text}");
}

/// The search takes initial states that differ only in ignored variables for
/// one, but a real run can need another one of them.
#[test]
fn runs_from_other_initial_states() {
    let src = "var n: 0..1 = 0
var budget: 0..3 = any of [1, 3]
action Up:
    when n == 0
    n = 1
action Down:
    when n == 1
    n = 0
    budget -= 1
expect \"rule\": never (Down then Down)
check:
    ignore budget
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(
        text.contains("    0. initial state: n = 0, budget = 3\n"),
        "{text}"
    );
    assert!(text.contains("    4. Down: n = 0, budget = 1\n"), "{text}");
    assert!(!text.contains("Note: `ignore`"), "{text}");
}

/// Values that grow without end take neither all memory nor much time.
#[test]
fn ignored_variables_that_grow() {
    let start = std::time::Instant::now();
    let src = "type Who = ana | ben
var turn: Who = ana
var served: set of int = {}
var cost: int = 0
action Serve(who: Who, c: 0..2):
    turn = who
    served = served | {len(served) + 1}
    cost += c
expect \"rule\": always eventually turn == ben
check:
    ignore served
    ignore cost
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("\"rule\" fails after"), "{text}");
    assert!(!text.contains("Note: `ignore`"), "{text}");
    assert!(start.elapsed().as_secs() < 30);
}

/// Too many choices for all of them do not keep a run from being found.
#[test]
fn ignored_variables_with_ever_more_values() {
    let src = "var busy: bool = false
var n: 0..60 = 0
var log: list of 0..1 max 3 = []
var more: list of 0..1 max 60 = []
action Start(quiet: bool):
    when not busy and n == 0
    busy = true
    if not quiet:
        log = append(log, 1)
action Stop:
    when busy
    busy = false
    log = append(log, 0)
action Grow(c: 0..1):
    when not busy and n < 60
    n += 1
    more = append(more, c)
expect \"rule\": never (Start then Stop then Start then Stop then [n == 60])
check:
    ignore log
    ignore more
    deadlock off
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(
        text.contains("    4. Stop: busy = false, log = [1, 0, 0]\n"),
        "{text}"
    );
    assert!(text.contains("    64. Grow: n = 60, more = "), "{text}");
    assert!(!text.contains("Note: `ignore`"), "{text}");
}

/// Not all choices are followed if their values get large.
#[test]
fn ignored_variables_with_many_long_values() {
    let src = "var busy: bool = false
var n: 0..60 = 0
var log: list of 0..1 max 62 = []
action Start:
    when not busy and n == 0
    busy = true
    log = append(log, 0)
action Stop:
    when busy
    busy = false
    log = append(log, 0)
action Grow(c: 0..1):
    when not busy and n < 60
    n += 1
    log = append(log, c if n < 8 else 0)
expect \"rule\": never (Start then Stop then Start then Stop then [n == 60])
check:
    ignore log
    deadlock off
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    let note = "step 63 is not possible with those of their values that were tried. ";
    assert!(text.contains(note), "{text}");
}

/// The reason in a note is no page of values.
#[test]
fn long_reasons_are_left_out() {
    for (max, shown) in [(30, true), (300, false)] {
        let src = format!(
            "var n: 0..1 = 0
var log: list of int max {max} = []
action Go:
    n = 1 - n
    log = append(log, n)
expect \"rule\": eventually always n == 0
check:
    ignore log
"
        );
        let text = render(&qedo_checker::check(&src).unwrap()[0]);
        assert!(
            text.contains("it cannot repeat forever with their values"),
            "{text}"
        );
        assert_eq!(text.contains("`log` would become"), shown, "{text}");
    }
}

/// Choices that no step takes make no values, but take time.
#[test]
fn ignored_variables_with_many_choices_to_try() {
    let start = std::time::Instant::now();
    let src = "var n: 0..9 = 0
var turns: int = 0
action Go:
    pick a from 0..300
    pick b from 0..300
    when a == 300 and b == 300
    n = (n + 1) mod 10
    turns += 1
expect \"rule\": eventually always n == 5
check:
    ignore turns
    int in 0..20
";
    let text = render(&qedo_checker::check(src).unwrap()[0]);
    assert!(text.contains("\"rule\" fails after 10 steps"), "{text}");
    assert!(!text.contains("Note: `ignore`"), "{text}");
    assert!(start.elapsed().as_secs() < 60);
}

/// Weights that name a copy matter only to a simulation.
#[test]
fn weights_of_a_copy() {
    let src = "actor N count 3:\n    var x: 0..1 = 0\naction Go:\n    pick n from N weighted {N[1]: 5}\n    n.x = 1\ncheck:\n    deadlock off\n";
    let reduced = |src: &str| {
        qedo_checker::check(src).unwrap()[0]
            .model
            .symmetry
            .is_some()
    };
    assert!(reduced(src));
    let simulated = format!("{src}    engine simulate\n");
    assert!(!reduced(&simulated));
    assert!(reduced(&simulated.replace(" weighted {N[1]: 5}", "")));
}
