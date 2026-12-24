//! The search for short runs that break a rule.

use qedo_induct::{find, Answer, Bounds, Found, Held, Named, Run, Searched, Setting, Value};
use std::collections::BTreeMap;
use std::time::Duration;

type Result = std::result::Result<Vec<Searched>, (String, usize)>;

fn setting(constants: BTreeMap<String, i64>) -> Setting {
    Setting {
        constants,
        int: (-8, 8),
    }
}

fn bounds(steps: usize, sizes: &[i64]) -> Bounds {
    let size = |n: &i64| setting([("N".to_owned(), *n)].into());
    Bounds {
        steps,
        sizes: match sizes {
            [] => vec![setting(BTreeMap::new())],
            sizes => sizes.iter().map(size).collect(),
        },
        time: Duration::from_secs(60),
    }
}

fn search(src: &str, bounds: &Bounds, confirm: &mut dyn FnMut(Named, &Run) -> bool) -> Result {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}\n{src}", parsed.diagnostics);
    let mut ask = |scripts: &[String], _| super::z3().ask(scripts);
    find(src, &parsed.model, bounds, &mut ask, confirm).unwrap()
}

/// One line for each rule. A run is its size, its first state and its steps.
fn lines(result: &Result) -> Vec<String> {
    let text = |run: &Run| {
        let sizes = run.sizes.iter().map(|(name, n)| format!("{name}={n} "));
        let steps = run.steps.iter().map(|step| {
            let by = step.by.iter().map(|copy| format!("{copy}."));
            format!(" {}{}", by.collect::<String>(), step.name)
        });
        format!(
            "{}broken:{}",
            sizes.collect::<String>(),
            steps.collect::<String>()
        )
    };
    let rules = result.as_ref().unwrap().iter();
    let lines = rules.map(|rule| match &rule.found {
        Found::Broken { run, doubt } => {
            let doubt = doubt.iter().map(|(n, _)| format!(", {n} not known"));
            format!("{}: {}{}", rule.name, text(run), doubt.collect::<String>())
        }
        Found::Nothing => format!("{}: nothing", rule.name),
        Found::Unknown { steps, why } => format!("{}: {steps:?} {why}", rule.name),
        Found::Skipped(why) => format!("{}: skipped, {why}", rule.name),
    });
    lines.collect()
}

fn found(src: &str, steps: usize, sizes: &[i64]) -> Vec<String> {
    lines(&search(src, &bounds(steps, sizes), &mut |_, _| true))
}

const COUNTER: &str = "const N = 3
var n: 0..9 = 0
var lit: bool = false
action Up:
    when n < N
    n = n + 1
action On:
    when n == 2
    lit = true
expect \"low\": always n < 3
expect \"off\": always not lit
expect \"range\": always n <= N
expect \"start\": n == 0
expect \"wrong start\": n == 1
expect \"grows\": always n >= was n
expect \"later\": eventually lit
check:
    N in 1..3
";

#[test]
fn the_shortest_run_of_all_sizes() {
    assert_eq!(
        found(COUNTER, 4, &[1, 2, 3]),
        [
            "low: N=3 broken: Up Up Up",
            "off: N=2 broken: Up Up On",
            "range: nothing",
            "start: nothing",
            "wrong start: N=1 broken:",
            "grows: skipped, the search does not cover rules about a step",
            "later: skipped, the search does not cover what happens over time",
        ]
    );
    let two = found(COUNTER, 2, &[1, 2, 3]);
    assert_eq!(two[..2], ["low: nothing", "off: nothing"]);
}

#[test]
fn a_run_shows_each_state() {
    let src = "var x: 0..100000 = any
var l: list of 0..9 max 2 = []
assume x > 70000
actor P count 2:
    var got: 0..100000 = 0
    action Take:
        pick n from 3..4
        when got == 0
        got = x - n
        l = [n]
expect \"r\": always P[2].got != 99996 or P[1].got == 0
";
    let result = search(src, &bounds(3, &[]), &mut |_, _| true);
    let result = result.unwrap();
    let Found::Broken { run, .. } = &result[0].found else {
        panic!("{result:?}");
    };
    let shown = |state: &[qedo_induct::Held], name: &str, copy: Option<&str>| {
        let part = qedo_induct::Part::Variable(name.into());
        let copy = copy.map(str::to_owned);
        let held = state.iter().find(|held| {
            held.part == part && held.copy.as_ref().map(|copy| copy.to_string()) == copy
        });
        held.expect("a part of the state").value.to_string()
    };
    assert_eq!(run.steps.len(), 2);
    let x = shown(&run.start, "x", None);
    assert!(x == "99999" || x == "100000", "{x}");
    assert_eq!(shown(&run.start, "l", None), "[]");
    let last = &run.steps[1].after;
    assert_eq!(shown(last, "x", None), x);
    assert_eq!(shown(last, "got", Some("P[2]")), "99996");
    let taken = &run.steps[1].choices;
    assert_eq!(taken[0].name, "n");
    assert_eq!(shown(last, "l", None), format!("[{}]", taken[0].value));
}

#[test]
fn only_states_of_a_run() {
    // No step leaves a state outside of the range, but the state counts.
    let src = "var n: 0..9 = 0
action Up:
    when n < 9
    n = n + 1
expect \"three\": always n < 3
expect \"four\": always n < 4
check:
    explore only where n < 3
";
    let lines = found(src, 5, &[]);
    assert_eq!(lines, ["three: broken: Up Up Up", "four: nothing"]);
    // Nor does a run go on after a runtime error.
    let src = "var n: 0..2 = 0
var m: 0..1 = 0
action Up:
    n = n + 1
action Both:
    n = n + 2
    m = 1 / (n - 2)
expect \"r\": always n < 2
expect \"m\": always m == 0
";
    assert_eq!(found(src, 4, &[]), ["r: broken: Up Up", "m: nothing"]);
}

#[test]
fn runs_of_processes_and_channels() {
    let src = "channel net: 0..2 max 1
var seen: 0..2 = 0
actor A count 2:
    process:
        send me.id on net
        then wait
        when seen == 2
        then last
        seen = 0
actor B:
    on n from net:
        seen = n
expect \"r\": always not (A[2] is at last)
expect \"both\": always not (A[1] is at last and A[2] is at wait and seen == 1)
";
    let lines = found(src, 4, &[]);
    assert_eq!(lines[0], "r: broken: A[2].start B.on n A[2].wait");
    assert_eq!(lines[1], "both: nothing");
}

#[test]
fn what_is_not_decided() {
    // The run is not confirmed.
    let result = search(COUNTER, &bounds(4, &[3]), &mut |rule, _| rule.name != "low");
    let why = "the checker does not confirm the run that was found";
    assert_eq!(lines(&result)[0], format!("low: Some(2) {why}"));
    // No time at all, and time for the first states only.
    let mut none = bounds(4, &[3]);
    none.time = Duration::ZERO;
    let result = search(COUNTER, &none, &mut |_, _| true);
    let why = "there was no time for longer runs";
    assert_eq!(lines(&result)[0], format!("low: None {why}"));
    assert_eq!(lines(&result)[3], format!("start: None {why}"));
    // The solver has no answer about a rule, and none at all.
    let parsed = qedo_core::parse(COUNTER);
    for (some, steps) in [(true, Some(2)), (false, None)] {
        let mut ask = |scripts: &[String], _| {
            let mut answers = super::z3().ask(scripts)?;
            for (answer, script) in answers.iter_mut().zip(scripts) {
                if !some || script.contains("v.n@3") {
                    *answer = Answer::Unknown("no idea".into());
                }
            }
            Ok(answers)
        };
        let all = bounds(3, &[3]);
        let result = find(COUNTER, &parsed.model, &all, &mut ask, &mut |_, _| true).unwrap();
        let found = &result.unwrap()[0].found;
        let why = "no idea".into();
        assert_eq!(*found, Found::Unknown { steps, why });
    }
    // The size of a large set is not known to the solver.
    let src = "var s: set of 0..99 = {}\naction A:\n    s = with(s, 1)\n\
               expect \"r\": always len(s) < 1\nexpect \"q\": always 1 not in s\n";
    let why = "a count or sum over a large set";
    let mut confirm = |rule: Named, _: &Run| rule.name == "q";
    let all = lines(&search(src, &bounds(2, &[]), &mut confirm));
    assert_eq!(all, [format!("r: None {why}").as_str(), "q: broken: A"]);
}

#[test]
fn counts_that_the_solver_does_not_know() {
    let model = |more: &str| {
        format!(
            "const N = 3\nvar x: 0..5 = 0\nvar k: 0..1000 = 7\naction Up:\n    when x < 5\n    \
             x = x + 1\naction More:\n    k = min(k + 1, 1000)\nexpect \"r\": always x < 3\n\
             expect \"q\": always x < 6\n{more}check:\n    N in 1..3\n    deadlock off\n"
        )
    };
    let count = "(count i in 1..1000: i * i < k + 3) > 2";
    let constant = "assume (count i in 1..1000: i * i < N + 3) > 1\n";
    for more in [constant, &format!("assume {count}\n")] {
        let all = found(&model(more), 4, &[2]);
        assert_eq!(all, ["r: N=2 broken: Up Up Up", "q: nothing"], "{more}");
    }
    let src = model("") + &format!("    explore only where {count}\n");
    let all = found(&src, 4, &[2]);
    assert_eq!(all, ["r: N=2 broken: Up Up Up", "q: nothing"]);
    // A step can change what a rule counts without its name in the rule.
    let src = model(&format!("expect \"c\": always {count}\n")).replace("x < 6", "k < 9");
    let mut confirm = |rule: Named, run: &Run| rule.name == "q" || run.steps.len() == 2;
    let all = lines(&search(&src, &bounds(2, &[2]), &mut confirm));
    assert_eq!(all[1], "q: N=2 broken: More More");
    assert!(all[2].starts_with("c: N=2 broken: "), "{}", all[2]);
}

#[test]
fn no_longer_runs_than_there_are() {
    let src = "var x: 0..3 = 0\naction A:\n    when x < 2\n    x = x + 1\n\
               expect \"r\": always x < 3\nexpect \"q\": always x < 2\n";
    let all = found(src, usize::MAX, &[]);
    assert_eq!(all, ["r: nothing", "q: broken: A A"]);
}

#[test]
fn the_time_that_is_left() {
    let script = "(declare-const x Int)\n(assert (> x 1))\n(check-sat)\n".to_owned();
    let ask = |time| {
        super::z3()
            .ask_within(std::slice::from_ref(&script), time)
            .unwrap()
    };
    assert!(matches!(ask(Duration::MAX)[..], [Answer::Sat(_)]));
    let why = "there was no time for it".into();
    assert_eq!(ask(Duration::ZERO), [Answer::Unknown(why)]);
    // A size that nobody has time to read is not an error either.
    let mut late = bounds(2, &[3]);
    late.time = Duration::ZERO;
    let all = lines(&search(COUNTER, &late, &mut |_, _| true));
    assert_eq!(all[0], "low: None there was no time for longer runs");
}

#[test]
fn no_more_questions_than_needed() {
    // No rule looks at the new variable.
    let src = format!("{COUNTER}var idle: bool = false\naction Idle:\n    idle = not idle\n");
    let parsed = qedo_core::parse(&src);
    // How many questions there are. With `twice`, only the second way to ask
    // gets an answer.
    let count = |twice: bool| {
        let mut asked = 0;
        let mut ask = |scripts: &[String], _| {
            assert!(!scripts.is_empty());
            asked += scripts.len();
            let mut answers = super::z3().ask(scripts)?;
            for (answer, script) in answers.iter_mut().zip(scripts) {
                if twice && script.contains("(set-option :smt.ematching true)") {
                    *answer = Answer::Unknown("no idea".into());
                }
            }
            Ok(answers)
        };
        let all = bounds(2, &[3]);
        let result = find(&src, &parsed.model, &all, &mut ask, &mut |_, _| true).unwrap();
        let lines = lines(&result);
        assert_eq!(lines[0], "low: nothing");
        assert_eq!(lines[4], "wrong start: N=3 broken:");
        asked
    };
    // Whether there is a start, whether it breaks a rule, and which of five.
    let start = 1 + 1 + 5;
    // Which of three steps can happen, and whether the only one that changes
    // what a rule reads breaks it.
    let one = 3 + 1;
    // Only the second question for the last step: `Up` or `On` after each of the
    // two that can happen.
    let two = 4;
    assert_eq!(count(false), start + one + two);
    assert_eq!(count(true), 2 * (start + one + two));
}

#[test]
fn values_of_types_that_no_variable_has() {
    let src = "\
model \"Pairs\"
var a: 0..3 = 0
action Up:
    when a < 3
    a += 1
expect \"pairs\": always len({(a, 1), (0, a)}) == 2
expect \"in sets\": always {(a, a)} != {(2, 2)}
";
    let result = search(src, &bounds(3, &[]), &mut |_, _| true);
    let lines = lines(&result);
    assert!(lines[0].starts_with("pairs: nothing"), "{}", lines[0]);
    assert!(lines[1].starts_with("in sets: broken"), "{}", lines[1]);
}

#[test]
fn nothing_to_look_at() {
    let error =
        |src: &str, sizes: &[i64]| search(src, &bounds(2, sizes), &mut |_, _| true).unwrap_err();
    let src = "var x: 0..1 = any\nassume x > 1\nexpect \"r\": always x == 0\n";
    assert_eq!(error(src, &[]).0, "the model has no initial state");
    assert_eq!(error(COUNTER, &[]).0, "`N` has no value to look at");
    // One of the sizes is enough.
    let src = "const N = 1\nvar x: 0..1 = any\nassume x + N > 2\nexpect \"r\": always x == 0\n\
               check:\n    N in 1..2\n";
    assert_eq!(found(src, 1, &[1, 2]), ["r: N=2 broken:"]);
}

#[test]
fn numbers_that_the_checker_does_not_allow() {
    // A state with a number of type `int` out of range is an error, so a run
    // through one is not confirmed.
    let src = "var t: int = 0\nvar low: int = 0\naction Add(n: 1..100):\n    t = t + n\n\
               action Less(n: 1..100):\n    low = low - n\n\
               actor A count 1:\n    var own: int = 0\n    var last: int or none = none\n    \
               action Own(n: 1..100):\n        own = n\n    \
               action Last(n: 1..100):\n        last = n\n\
               expect \"t\": always t < 8\nexpect \"over\": always t < 9\n\
               expect \"low\": always low > -8\nexpect \"under\": always low > -9\n\
               expect \"own\": always all a in A: a.own < 9\n\
               expect \"last\": always all a in A: a.last == none or a.last < 9\n\
               check:\n    deadlock off\n";
    let run = |int: (i64, i64)| {
        let mut bounds = bounds(2, &[]);
        bounds.sizes[0].int = int;
        let fits = |held: &Held| {
            let n = held.value.to_string().parse::<i64>();
            n.is_ok_and(|n| int.0 <= n && n <= int.1) || held.value == Value::None
        };
        let mut confirm = |_: Named, run: &Run| run.steps.iter().all(|s| s.after.iter().all(fits));
        lines(&search(src, &bounds, &mut confirm))
    };
    // A rule never holds because of the range.
    let none = "Some(0) the runs that were found have a number outside of the range of `int`";
    let expected = [
        "t: broken: Add".to_owned(),
        format!("over: {none}"),
        "low: broken: Less".into(),
        format!("under: {none}"),
        format!("own: {none}"),
        format!("last: {none}"),
    ];
    assert_eq!(run((-8, 8)), expected);
    let expected = [
        "t: broken: Add",
        "over: broken: Add",
        "low: broken: Less",
        "under: broken: Less",
        "own: broken: A[1].Own",
        "last: broken: A[1].Last",
    ];
    assert_eq!(run((-9, 9)), expected);
}

#[test]
fn a_timer_below_the_range() {
    let src = "var hit: bool = false\nvar x: int = 1\nactor A:\n    timer t: int\n    \
               action Go:\n        when t == none\n        start t for 2\n    \
               action Fire:\n        when t expired\n        hit = true\n\
               expect \"r\": always not hit\ncheck:\n    deadlock off\n";
    let mut bounds = bounds(4, &[]);
    bounds.sizes[0].int = (1, 9);
    // Also with the condition for the range, which comes after a refusal.
    let mut asked = 0;
    let mut confirm = |_: Named, _: &Run| {
        asked += 1;
        asked == 2
    };
    let result = lines(&search(src, &bounds, &mut confirm));
    assert_eq!(result, ["r: broken: A.Go time passes time passes A.Fire"]);
}

#[test]
fn a_rule_that_makes_a_value_outside_of_the_range() {
    let src = "type Msg = Hi(n: int) | Bye\nvar y: int = 0\nvar u: Msg = Bye\n\
               action Up:\n    when y < 8\n    y = y + 4\n\
               expect \"r\": always u != Hi(n: y + 1)\ncheck:\n    deadlock off\n";
    assert_eq!(found(src, 3, &[]), ["r: broken: Up Up"]);
}

#[test]
fn choices_that_no_pick_makes() {
    let src = "channel c: 0..3 max 2 (reorder)\nvar x: 0..9 = 0\nactor A:\n    \
               action Put(n: 0..3):\n        send n on c\n    \
               on m from c:\n        pick k from 0..9\n        x = k\n\
               expect \"r\": always x != 7\ncheck:\n    deadlock off\n";
    let result = search(src, &bounds(2, &[]), &mut |_, _| true).unwrap();
    let Found::Broken { run, .. } = &result[0].found else {
        panic!("{result:?}");
    };
    let written = |step: usize| -> Vec<_> {
        let choices = run.steps[step].choices.iter();
        choices.map(|c| (c.name.as_str(), c.written)).collect()
    };
    assert_eq!(written(0), [("n", true)]);
    assert_eq!(written(1), [("message", false), ("k", true)]);
}

#[test]
fn a_model_that_takes_long_to_translate() {
    // Each item can double the paths through the step.
    let model = |items: usize| {
        format!(
            "var m: map 1..20 to 0..9 = map k in 1..20: 0\nvar g: set of 1..20 = {{1, 2}}\n\
             action Go:\n    for i in 1..{items}:\n        if i in g:\n            \
             pick v from 0..9\n            m[i] = v\n\
             expect \"r\": always m[1] != 7\n"
        )
    };
    let (why, line) = search(&model(20), &bounds(1, &[]), &mut |_, _| true).unwrap_err();
    assert!(why.contains("steps with this many paths"), "{why}");
    assert!(line > 3, "{line}");
    // The time is up long before the end of the 1024 paths.
    let short = Bounds {
        time: Duration::from_millis(1),
        ..bounds(1, &[])
    };
    let result = lines(&search(&model(10), &short, &mut |_, _| true));
    assert_eq!(result, ["r: None there was no time for longer runs"]);
}

#[test]
fn a_number_in_a_set_that_the_checker_does_not_allow() {
    // Three questions: without the range, with that of `t` and with that of the
    // numbers in the set, which needs a quantifier.
    let run = |least: usize| {
        let src = format!(
            "var s: set of int = {{}}\nvar t: int = 0\n\
             action Go(n: {least}..100, k: 0..9):\n    s = with(s, n)\n    t = k\n\
             expect \"r\": always t != 7\ncheck:\n    deadlock off\n"
        );
        let mut runs = 0;
        let mut refuse = |_: Named, _: &Run| {
            runs += 1;
            false
        };
        let result = lines(&search(&src, &bounds(1, &[]), &mut refuse));
        (result, runs)
    };
    let numbers = "r: Some(0) the runs that were found have a number outside of the range of `int`";
    assert_eq!(run(9), (vec![numbers.into()], 2));
    let why = "r: Some(0) the checker does not confirm the run that was found";
    assert_eq!(run(8), (vec![why.into()], 3));
}
