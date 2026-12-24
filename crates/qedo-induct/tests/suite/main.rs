//! Proofs of whole models with Z3, from its directory in `QEDO_TEST_SOLVER`
//! or from `PATH`.

mod runs;

use qedo_induct::{prove, Answer, Example, Limits, Named, Report, Together, Verdict, Z3};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn z3() -> Z3 {
    let program = match std::env::var_os("QEDO_TEST_SOLVER") {
        Some(dir) => Path::new(&dir).join("z3"),
        None => "z3".into(),
    };
    Z3 {
        program,
        timeout: 3000,
    }
}

fn at_most(size: i64) -> Limits {
    Limits {
        size,
        ..Limits::default()
    }
}

fn report(src: &str) -> Result<Report, (String, usize)> {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}\n{src}", parsed.diagnostics);
    let mut ask = |scripts: &[String]| z3().ask(scripts);
    prove(
        src,
        &parsed.model,
        Limits::default(),
        &mut ask,
        &mut |_, _| true,
    )
    .unwrap()
}

fn models() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models")
}

fn model(name: &str) -> String {
    std::fs::read_to_string(models().join(name)).unwrap()
}

/// The verdicts, without examples: those depend on the solver.
fn verdicts(report: &Result<Report, (String, usize)>) -> String {
    let report = match report {
        Ok(r) => r,
        Err((why, line)) => return format!("line {line}: {why}\n"),
    };
    let line = |o: &qedo_induct::Outcome| {
        let verdict = match &o.verdict {
            Verdict::Proved => "proved".to_owned(),
            Verdict::Broken(_) => "broken".into(),
            Verdict::NotInductive(_) => "not proved".into(),
            Verdict::Unknown(why) => format!("unknown: {why}"),
            Verdict::Skipped(why) => format!("skipped: {why}"),
        };
        format!("{}: {verdict}\n", o.name)
    };
    let swept = format!("for every: {}\n", report.swept.join(", "));
    swept + &report.rules.iter().map(line).collect::<String>()
}

/// Every model in `tests/models` against the `.out` file next to it. Set
/// `UPDATE_GOLDEN=1` to write those files.
#[test]
fn verdicts_of_the_models() {
    let mut wrong = vec![];
    let mut seen = 0;
    for entry in std::fs::read_dir(models()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "qed") {
            continue;
        }
        seen += 1;
        let got = verdicts(&report(&std::fs::read_to_string(&path).unwrap()));
        let out = path.with_extension("out");
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&out, &got).unwrap();
        }
        let want = std::fs::read_to_string(&out).unwrap_or_default();
        if got != want {
            wrong.push(format!(
                "--- {}: expected\n{want}\n--- got\n{got}",
                path.display()
            ));
        }
    }
    assert!(seen > 0 && wrong.is_empty(), "{}", wrong.join("\n"));
}

fn names(src: &str, verdict: impl Fn(&Verdict) -> bool) -> Vec<String> {
    let report = report(src).unwrap();
    let wanted = report.rules.into_iter().filter(|o| verdict(&o.verdict));
    wanted.map(|o| o.name).collect()
}

#[test]
fn every_kind_of_step_can_happen() {
    let src = model("steps.qed");
    let (model, _) = src.split_once("\nexpect ").unwrap();
    let kinds = model.split_once("type Done = nothing | ").unwrap().1;
    let kinds = kinds.lines().next().unwrap().split(" | ");
    let rule = |kind| format!("\nexpect \"{kind}\": always did != {kind}");
    let rules: String = kinds.clone().map(rule).collect();
    let reached = |v: &Verdict| matches!(v, Verdict::NotInductive(_));
    let reached = names(&format!("{model}{rules}\n"), reached);
    assert_eq!(reached, kinds.collect::<Vec<_>>());
}

fn example(src: &str, rule: &str) -> String {
    let report = report(src).unwrap();
    let outcome = report.rules.into_iter().find(|o| o.name == rule);
    match outcome.expect("the rule").verdict {
        Verdict::Broken(example) | Verdict::NotInductive(example) => example.to_string(),
        other => panic!("{other:?}\n{src}"),
    }
}

#[test]
fn a_state_is_shown_as_qedo_writes_it() {
    let src = r#"model "Shown"
type Order = low | high
type Point = { x: 0..1, y: bool }
type Shape = Dot(at: Point) | Line(n: int, m: int) | Empty
const Names = {ana, ben}
const N = 1
var order: Order = high
var p: Point = Point { x: 1, y: true }
var dot: Shape = Dot(at: Point { x: 0, y: false })
var line: Shape = Line(n: 1, m: -2)
var empty: Shape = Empty
var gone: 0..3 or none = none
var two: 0..3 or none = 2
var t: (0..3, Order) = (3, low)
var s: set of 0..3 = {1, 3}
var no: set of 0..3 = {}
var m: map Names to int = {ana: -4, ben: 5}
var l: list of 0..3 max 3 = [3, 2]
var ps: set of (0..1, 0..1) = {(0, 1)}
actor A in Names:
    var k: 0..3 = 3
    process:
        then x
actor B count N:
    var k: A = A[ben]
    process:
        k = A[ana]
        stop
actor C (may crash):
    var i: C = me
expect "wrong": always N == 0
check:
    N in 1..2
"#;
    let want = "with N = 1\nstate: order = high, p = { x: 1, y: true }, \
        dot = Dot(at: { x: 0, y: false }), line = Line(n: 1, m: -2), empty = Empty, \
        gone = none, two = 2, t = (3, low), s = {1, 3}, no = {}, m[ana] = -4, m[ben] = 5, \
        l = [3, 2], ps = {(0, 1)}, A[ana].k = 3, A[ben].k = 3, A[ana] is at start, \
        A[ben] is at start, B[1].k = A[ben], B[1] is at start, C.i = C, C crashed = false";
    assert_eq!(example(src, "wrong"), want);
}

#[test]
fn examples_show_the_real_sets() {
    let src = "type C = red | green\nvar v: set of (C or none) = any\n\
               var w: set of (C or none) = any\nexpect \"e\": always v != {red} or w != {none}\n";
    let text = example(src, "e");
    assert!(text.contains("v = {red}, w = {none}"), "{text}");
}

/// A model with one number and these steps. The rules fix the state before
/// the step, so there is one example.
fn small(steps: &str, rules: &str) -> String {
    format!(
        "model \"Small\"\nvar n: 0..3 = 1\nvar l: list of 0..3 max 2 = []\n\
         const Names = {{ana, ben}}\nvar seen: map Names to bool = map w in Names: false\n\
         {steps}\n{rules}check:\n    deadlock off\n"
    )
}

#[test]
fn a_step_is_shown_with_its_choices_and_changes() {
    let fixed =
        "expect \"fixed\": always (n == 1 and l == [] and not (some w in Names: seen[w]))\n";
    let step = "action Two(a: 2..2, w: Names):\n    when w == ben\n    n = a\n    seen[w] = true";
    let before = "before: n = 1, l = [], seen[ana] = false, seen[ben] = false";
    assert_eq!(
        example(&small(step, fixed), "fixed"),
        format!("{before}\nstep:   Two with a = 2, w = ben\nafter:  n = 2, seen[ben] = true")
    );
    let same = "action Same:\n    n = n";
    let moves = "expect \"moves\": always (n != was n)\n";
    let text = example(&small(same, moves), "moves");
    assert!(text.starts_with("state: n = 1"), "{text}");
    let gone = "actor A count 2:\n    process:\n        when me.id == 2\n        n = 2";
    let text = example(&small(gone, &fixed.replace(')', " )")), "fixed");
    assert!(
        text.contains("A[1] is at start, A[2] is at start\n"),
        "{text}"
    );
    assert!(
        text.ends_with("step:   A[2].start\nafter:  n = 2, A[2] is done"),
        "{text}"
    );
}

#[test]
fn what_can_fail_in_a_step() {
    let cases = [
        ("n = 3 / (n - 1)", "10: division by zero"),
        ("n = 3 mod (n - 1)", "10: division by zero"),
        ("n = 1 if n == 1 else 3 / 0", ""),
        ("n += 1\n    n += 1\n    n += 1", "12: `n` leaves its type"),
        ("n -= 1\n    n -= 1", "11: `n` leaves its type"),
        ("n = l[0]", "10: the position is outside of the list"),
        (
            "l = [2]\n    n = l[1]",
            "11: the position is outside of the list",
        ),
        ("l = [2]\n    n = l[0]", ""),
        ("n = l[-1]", "10: the position is outside of the list"),
        ("n = first(l)", "10: `first` of an empty list"),
        ("n = last(l)", "10: `last` of an empty list"),
        ("l = rest(l)", "10: `rest` of an empty list"),
        ("l = append(l, 1)\n    l = append(l, 1)", ""),
        (
            "l = append(l, 1)\n    l = append(l, 1)\n    l = append(l, 1)",
            "12: `l` leaves its type",
        ),
        ("l[0] = 1", "10: the position is outside of the list"),
        ("assert n != 1, \"not one\"", "10: not one"),
        ("assert n != 1", "10: the assertion fails"),
        ("assert n == 1", ""),
        ("if n == 1:\n        fail \"no\"", "11: no"),
        ("if n == 2:\n        fail \"no\"", ""),
        ("n = {2: 3}[n]", "10: the map has no such key"),
        ("n = {1: 3}[n]", ""),
        (
            "n = min({x for x in 0..3 if x > n + 2})",
            "10: the smallest or largest number of an empty set",
        ),
        ("n = max({x for x in 0..3 if x > n + 1})", ""),
        (
            "let a = all x in (0..3): 3 / x >= 1\n    n = 1",
            "10: division by zero",
        ),
        (
            "let a = all x in (0..99): 3 / (x - 98) >= -9\n    n = 1",
            "10: division by zero",
        ),
        ("let a = all x in (1..99): 3 / x >= 0\n    n = 1", ""),
        (
            "let a = count x in (1..99): 3 / (x - 1) > 0\n    n = 1",
            "10: division by zero",
        ),
    ];
    let fixed = "expect \"fixed\": always (went or (n == 1 and l == []))\n";
    let before = "before: n = 1, l = [], seen[ana] = false, seen[ben] = false, went = false";
    for (step, why) in cases {
        let src = small(&format!("var went: bool = false\naction Go:\n    when not went\n    went = true\n    {step}"), fixed);
        if why.is_empty() {
            assert!(report(&src).unwrap().proved(), "{step}");
            continue;
        }
        let want = format!("{before}\nstep:   Go\nfails:  line {why}");
        assert_eq!(example(&src, "no step fails"), want);
    }
}

#[test]
fn models_out_of_reach() {
    let cases = [
        ("channel net: int max 1 (sync)", "`sync` channels"),
        (
            "channel net per n: int max 1",
            "a channel per something else than an actor",
        ),
        (
            "channel net: int max 1\nactor A:\n    defer Ping\n    on 1 from net:\n        n = 1",
            "`defer`",
        ),
        ("actor A:\n    on 1 from n:\n        n = 1", "this channel"),
        (
            "const M = 2\nchannel net: int max M\naction A:\n    n = count i in net: i > 0\n\
             check:\n    M in 1..2",
            "a count or sum over a list of any size",
        ),
        ("actor A pool 2:\n    process:\n        then x", "pools"),
        (
            "actor A:\n    timer t: 2..5\n    process:\n        start t for 3\n        then x",
            "a timer that cannot count down to 0",
        ),
        (
            "const T = {0, 1, 3}\nactor A:\n    timer t: T\n    action Go:\n        start t for 3",
            "a timer that cannot count down to 0",
        ),
        (
            "actor A:\n    process:\n        for i in {1, 2}:\n            then x",
            "`then` inside `for`",
        ),
        (
            "actor A:\n    process:\n        for i in (1..99):\n            n = 1",
            "`for` over a set without a known list of at most 64 possible members",
        ),
        (
            "action A:\n    for i in {n, 1}:\n        n = i",
            "`for` over values in an order that depends on the state, or over sets, records or variants",
        ),
        (
            "type T = { a: 0..2 }\nvar t: T = T { a: 1 }\n\
             action A:\n    for i in {t, T { a: 0 }}:\n        n = i.a",
            "`for` over values in an order that depends on the state, or over sets, records or variants",
        ),
        (
            "action A:\n    for i in 1..14:\n        n = n * n + n",
            "a step that changes one queue or variable this many times",
        ),
        (
            "action A:\n    for i in 1..30:\n        pick b from 0..1\n        \
             if b == 0:\n            pick c from 0..1\n            n = c",
            "steps with this many paths",
        ),
        (
            "var s: set of list of int max 2 = {}",
            "a set of lists or maps",
        ),
        (
            "type T = { l: list of int max 2 }\nvar s: set of (T or none) = {}",
            "a set of lists or maps",
        ),
        (
            "type T = A(b: int) | B(l: map 0..1 to int)\nvar s: map (T, int) to int = {}",
            "a set of lists or maps",
        ),
        ("action A:\n    n = first([1, 2])", "`first`"),
        (
            "const M = 2\nconst E = {i for i in 0..4 if i < M}\nvar x: E = 0\n\
             check:\n    M in 1..2\n    deadlock off",
            "a type from this constant",
        ),
        ("const B = true\nvar x: 0..B = 0", "this value as a number"),
    ];
    for (part, why) in cases {
        let src = format!("model \"Out\"\nvar n: int = 0\n{part}\nexpect \"n\": always n == n\n");
        let text = match report(&src) {
            Err((why, _)) => why,
            Ok(report) => format!("{:?}", report.rules),
        };
        let want = format!("induction does not support {why} yet");
        assert!(text.contains(&want), "{want}\n{text}");
    }
}

/// A model with the start of one variable, and a rule about it.
fn start(var: &str, rule: &str) -> Verdict {
    let src = format!(
        "model \"Start\"\nconst N = 2\nassume N >= 2\nactor A count N:\n    var k: 0..9 = me.id\n\
         {var}\nexpect \"rule\": always {rule}\ncheck:\n    N in 1..3\n    deadlock off\n"
    );
    let rule = report(&src).unwrap().rules.swap_remove(0);
    assert_eq!(rule.name, "rule");
    rule.verdict
}

#[test]
fn every_initial_state_counts() {
    let proved = |var, rule| assert_eq!(start(var, rule), Verdict::Proved, "{var}: {rule}");
    let broken = |var, rule| {
        let verdict = start(var, rule);
        assert!(
            matches!(verdict, Verdict::Broken(_)),
            "{var}: {rule}: {verdict:?}"
        );
    };
    proved("var n: 0..5 = any", "n <= 5");
    broken("var n: 0..5 = any", "n < 5");
    proved("var n: 0..5 = any of {1, 3}", "n in {1, 3}");
    broken("var n: 0..5 = any of {1, 3}", "n == 1");
    proved("var n: 0..5 = any of {1, 3}\nassume n > 1", "n == 3");
    proved("var n: int = N", "n >= 2");
    broken("var n: int = N", "n == 2");
    proved("var n: 1..N = 2", "(all a in A: a.k in 1..N)");
    broken("var n: 1..N = 2", "(some a in A: a.k > 2)");
}

/// The verdict on whether a step is always possible.
fn deadlock(body: &str) -> Verdict {
    let src = format!("model \"End\"\nvar n: 0..3 = 0\n{body}\n");
    let mut rules = report(&src).unwrap().rules;
    let last = rules.pop().unwrap();
    assert_eq!(last.name, "a step is always possible");
    last.verdict
}

#[test]
fn a_model_can_stop_only_where_it_may() {
    let up = "action Up:\n    when n < 3\n    n += 1";
    let stuck = |body: &str| match deadlock(body) {
        Verdict::NotInductive(state) => state.to_string(),
        other => panic!("{other:?}: {body}"),
    };
    assert_eq!(stuck(up), "state: n = 3");
    assert_eq!(
        deadlock(&format!("{up}\ndone when n == 3")),
        Verdict::Proved
    );
    assert_eq!(stuck(&format!("{up}\ndone when n == 2")), "state: n = 3");
    let any = format!("{up}\naction Down(by: 1..3):\n    when n >= by\n    n -= by");
    assert_eq!(deadlock(&any), Verdict::Proved);
    let ends = "actor A count 2:\n    process:\n        n = 1";
    assert_eq!(deadlock(ends), Verdict::Proved);
    let waits = "actor A count 2:\n    process:\n        when n == 0\n        n = 1";
    let state = stuck(waits);
    assert!(
        state.contains("n = 1") && state.contains("is at start"),
        "{state}"
    );
}

#[test]
fn a_model_needs_an_initial_state() {
    let src = "model \"None\"\nvar n: 0..3 = 0\nassume n > 1\nexpect \"n\": always n == n\n";
    let why = "the model has no initial state at a small size".to_owned();
    assert_eq!(report(src).unwrap_err(), (why, 1));
}

/// The answers of a program that is not Z3.
#[cfg(unix)]
fn fake(name: &str) -> std::io::Result<Vec<Answer>> {
    let z3 = Z3 {
        program: models().with_file_name("solvers").join(name),
        timeout: 100,
    };
    z3.ask(&["(check-sat)".into(), "(exit)".into()])
}

#[test]
#[cfg(unix)]
fn a_solver_can_misbehave() {
    let lost = Answer::Unknown("the solver did not stop, or crashed".into());
    let none = Answer::Unknown("the solver found no answer".into());
    assert_eq!(fake("crash").unwrap(), [lost.clone(), lost.clone()]);
    assert_eq!(fake("hang").unwrap(), [lost.clone(), lost]);
    assert_eq!(fake("unknown").unwrap(), [none.clone(), none]);
    // Each question gets its own answer.
    let answers = [Answer::Sat("(x 1)".into()), Answer::Unsat];
    assert_eq!(fake("own").unwrap(), answers);
    let wrong = fake("wrong").unwrap_err().to_string();
    assert_eq!(wrong, "z3: (error \"no\")\nsat");
}

#[test]
fn a_step_that_changes_nothing_is_shown() {
    let steps = "action Same:\n    n = n\naction Two:\n    n = 2";
    let src = small(steps, "expect \"moves\": always (n == 1 or n != was n)\n");
    let text = example(&src, "moves");
    assert!(text.ends_with("\nafter:  nothing changes"), "{text}");
}

/// The command checks the types first, but a program can call `prove` alone.
#[test]
fn values_of_the_wrong_type_are_refused() {
    let declared = "type P = { x: int }\ntype Q = { x: int }\ntype U = A(i: int) | Aa\n\
        type V = B(i: int) | Bb\nconst Names = {ana, ben}\nvar p: P = P { x: 1 }\n\
        var q: Q = Q { x: 1 }\nvar u: U = Aa\nvar v: V = Bb\nvar t: (int, int) = (1, 2)\n\
        var who: Names = ana\nconst Low = {2, 5}\nvar low: Low = 2\nvar yes: bool = true\nvar n: int = 1\nvar a: Desk = Desk[1]\n\
        var numbers: list of int max 2 = []\nvar maybe: list of (int or none) max 2 = []\n\
        var pair: (int, int) = (1, 2)\nvar pairs: (int or none, int) = (1, 2)\n\
        var tuples: set of (int, int) = {}\n\
        var three: (int, int, int) = (1, 2, 3)\n\
        var both: set of (int or none, int) = {}\n\
        actor Desk count 2:\n    var k: int = 0\n\
        actor Lamp count 2\nvar desk: Desk or none = none\nvar lamp: Lamp or none = none\n\
        actor Shade in Lamp\nactor Named in Names\nactor Under in Named\n\
        type Lit = { by: Lamp }\nvar lit_by: Lit = Lit { by: Lamp[1] }\nvar lamps: set of Lamp = {}\n\
        var beam: (Lamp, int) = (Lamp[1], 1)\nvar dim: (Shade, int) = (Shade[Lamp[1]], 1)\nvar shades: set of Shade = {}\nvar names: set of Names = {}\n\
        var lit: list of (Lamp or none, bool) max 1 = []\n";
    let changes = [
        "p = q",
        "p = Q { x: 1 }",
        "u = v",
        "t = (1, 2, 3)",
        "t = 1",
        "t = three",
        "who = 1",
        "who = Desk[1]",
        "n = ana",
        "n = Desk[1]",
        "n = yes",
        "n = p",
        "n = none",
        "desk = lamp",
        "desk = Lamp[1]",
        "lit = [(desk, true)]",
        // A copy of `actor Shade in Lamp` is no value of the type `Lamp`.
        "lamp = Shade[Lamp[1]]",
        "lit_by = Lit { by: Shade[Lamp[1]] }",
        "lamps = Shade",
        "beam = (Shade[Lamp[1]], 1)",
        "who = Under[Named[ana]]",
        "names = Under",
        "beam = dim",
        "lamps = shades",
        "p = P { x: desk }",
        "yes = n",
        "a = 1",
        "a = ana",
        "n = yes + 1",
        "n = min(yes, 1)",
        "n = min(1, yes)",
        "n = t[2]",
        "n = t[3]",
        "n = t[n]",
        "yes = {(1, 2)} == {(1, 2, 3)}",
        "yes = u == v",
        "yes = {who} == ({who} | {low})",
        "yes = {1: 2} == n",
        "yes = {1: 2} == [1]",
        "yes = {1} == [1]",
        "yes = three in {t, three}",
        "match u:\n        case A(1, 2):\n            n = 1",
        "yes = n == {1}",
        "yes = tuples == both",
        "yes = tuples subset of both",
        "yes = {1} == {1} - n",
        "yes = {1} == {1} - numbers",
        "yes = {1} == ({1} | numbers)",
        "yes = {1} == ({1} & [1])",
        "yes = numbers subset of {1}",
        "yes = {1: 2} subset of {1}",
        "yes = with(numbers, 1) == {1}",
        "yes = without({1: 2}, 1) == {}",
        "yes = keys(numbers) == {}",
        "yes = keys({1}) == {1}",
        "yes = (1, 2) in {(1, 2), (1, 2, 3)}",
        // These have the right type, but are not supported.
        "maybe = numbers",
        "pairs = pair",
        "both = {(1, 2)}",
        "yes = {(1, 2)} subset of both",
    ];
    let model = |change: &str| format!("model \"Types\"\n{declared}action Go:\n    {change}\n");
    let fine = report(&model("n = 2")).unwrap();
    assert!(
        fine.rules
            .iter()
            .all(|r| !matches!(r.verdict, Verdict::Skipped(_))),
        "{}",
        verdicts(&Ok(fine))
    );
    for change in changes {
        let src = model(change);
        let text = match report(&src) {
            Err((why, _)) => why,
            Ok(report) => format!("{:?}", report.rules),
        };
        assert!(
            text.contains("induction does not support"),
            "{change}: {text}"
        );
    }
}

#[test]
fn definitions_that_use_others_have_a_limit() {
    let chain = |n: usize| {
        let def = |i| format!("def f{} = f{i}\n", i + 1);
        let defs: String = (0..n).map(def).collect();
        let src = format!("var n: int = 1\ndef f0 = n\n{defs}expect \"n\": always f{n} == n\n");
        verdicts(&report(&src))
    };
    assert!(chain(32).contains("n: proved"), "{}", chain(32));
    assert!(chain(33).contains("deep recursion"), "{}", chain(33));
    let itself = report("var n: int = 1\ndef f = f\nexpect \"n\": always f == n\n");
    assert!(verdicts(&itself).contains("deep recursion"));
}

#[test]
fn a_report_is_proved_when_every_covered_rule_is() {
    let proved = |rules: &str| {
        let src = format!("var n: 0..3 = 0\ncheck:\n    deadlock off\n{rules}");
        report(&src).unwrap().proved()
    };
    let (good, bad) = (
        "expect \"a\": always n == 0\n",
        "expect \"b\": always n == 1\n",
    );
    let skipped = "expect \"c\": possible n == 0\n";
    assert!(proved(good));
    assert!(proved(&format!("{good}{skipped}")));
    assert!(!proved(bad));
    assert!(!proved(&format!("{good}{bad}")));
    let nothing = Report {
        rules: vec![],
        swept: vec![],
    };
    assert!(!nothing.proved());
}

#[test]
fn a_list_has_a_sensible_size() {
    let src = "const N = 2\nvar l: list of 0..9 max N = []\nvar k: 0..3 = 0\n\
        expect \"size\": always N >= len(l)\ncheck:\n    N in 0..3\n    deadlock off\n";
    assert!(verdicts(&report(src)).starts_with("for every: N\nsize: proved"));
    for ty in [
        "list of 1..N max 2",
        "map 0..1 to 1..N",
        "(int, 1..N)",
        "1..N or none",
    ] {
        let src = format!(
            "const N = 2\nvar v: {ty} = any\nexpect \"size\": always N >= 1\ncheck:\n    \
             N in 1..3\n    deadlock off\n"
        );
        let text = verdicts(&report(&src));
        assert!(text.contains("size: proved"), "{ty}: {text}");
    }
}

#[test]
fn the_answer_of_the_solver_is_shown() {
    let src = "model \"M\"\nvar n: 0..3 = 0\nexpect \"n\": always n == 0\n";
    let parsed = qedo_core::parse(src);
    let mut first = true;
    let mut ask = |scripts: &[String]| {
        let answer = match std::mem::take(&mut first) {
            true => Answer::Sat(String::new()),
            false => Answer::Unknown("too hard".into()),
        };
        Ok(vec![answer; scripts.len()])
    };
    let report = prove(src, &parsed.model, at_most(1), &mut ask, &mut |_, _| true);
    let report = report.unwrap().unwrap();
    assert_eq!(report.rules[0].verdict, Verdict::Unknown("too hard".into()));
}

#[test]
fn an_error_at_the_start_is_shown() {
    let src = "const N = 2\nvar n: int = 6 / N\nexpect \"n\": always n == n\n\
        check:\n    N in 1..2\n    deadlock off\n";
    assert_eq!(
        example(src, "no step fails"),
        "with N = 0\nline 2: division by zero"
    );
}

#[test]
fn steps_without_a_name_are_called_after_their_line() {
    let model = "var yes: bool = any
var n: 0..9 = 0
type U = X | Y
var u: U = X
actor A:
    process:
        then
        n = 1
        then
        if yes:
            n = 2
        then
        match u:
            case X:
                n = 3
            case Y:
                n = 0
        then
        for i in {1, 2}:
            n = 4
        then
        if yes:
            then
        else:
            then named
        n = 5
        if yes:
            then second
        else:
            then
        n = 6
        then
";
    let step = |n: i64| {
        let src = format!("{model}expect \"n\": always n != {n}\n");
        let text = example(&src, "n");
        let step = text.lines().find_map(|l| l.strip_prefix("step:   "));
        step.unwrap_or(&text).to_owned()
    };
    let steps: Vec<_> = (1..=6).map(step).collect();
    let lines = ["A.line 8", "A.line 10", "A.line 13", "A.line 19"];
    assert_eq!(steps[..4], lines);
    assert_eq!(steps[4..], ["A.named", "A.second"]);
}

const PROVED: [Verdict; 2] = [Verdict::Proved, Verdict::Proved];

/// A model with three nodes and one action, for the rule `always {rule}`.
fn messages(options: &str, action: &str, rule: &str) -> Vec<Verdict> {
    let src = format!(
        "type Msg = Data(n: 0..3) | Noise\nconst N = 3\nvar k: 0..5 = any\n\
         channel net: Msg max 2 {options}\nchannel box per Node: Msg max 1 {options}\n\
         actor Node count N:\n    var got: 0..3 = 0\n    {action}\n\
         expect \"rule\": always {rule}\ncheck:\n    deadlock off\n"
    );
    let every = src.replace("off\n", "off\n    N in 1..3\n");
    let of = |src: &str| {
        let report = report(src).unwrap();
        report.rules.into_iter().map(|o| o.verdict)
    };
    // The same for three nodes as for any number.
    let verdicts: Vec<_> = of(&src).collect();
    for (one, all) in verdicts.iter().zip(of(&every)) {
        let kind = std::mem::discriminant;
        assert_eq!(kind(one), kind(&all), "{action}: {rule}: {one:?} {all:?}");
    }
    verdicts
}

#[test]
fn what_a_broadcast_does() {
    let all = "action Call(n: 0..2):\n        broadcast Data(n: n) on box";
    let filled = "((all p in Node: box[p] == was box[p]) or (all p in Node: len(box[p]) == 1))";
    assert_eq!(messages("", all, filled), PROVED);
    let same = "(all p in Node: all q in Node: box[p] == box[q])";
    assert_eq!(messages("", all, same), PROVED);
    let empty = "(all p in Node: was box[p] == [] or box[p] == was box[p])";
    assert_eq!(messages("(drop when full)", all, empty), PROVED);
    assert_eq!(
        messages(
            "(drop when full)",
            all,
            "(all p in Node: Data(n: 3) not in box[p])"
        ),
        PROVED
    );
    // One full queue blocks the step, unless the channel drops.
    let all_or_none =
        "((all p in Node: was box[p] == []) or (all p in Node: box[p] == was box[p]))";
    assert_eq!(messages("", all, all_or_none), PROVED);
    let some = messages("(drop when full)", all, all_or_none);
    assert!(matches!(some[0], Verdict::NotInductive(_)), "{some:?}");
}

#[test]
fn what_can_fail_with_messages() {
    let fails = |action: &str| match messages("", action, "k == k").remove(1) {
        Verdict::Proved => String::new(),
        Verdict::NotInductive(text) => {
            let text = text.to_string();
            let (_, why) = text.split_once("fails:  ").unwrap();
            why.to_owned()
        }
        other => panic!("{other:?}"),
    };
    let type_error = "line 9: `n` gets a value outside its type";
    let cases = [
        ("action A:\n        send Data(n: k) on net", type_error),
        ("action A:\n        broadcast Data(n: k) on box", type_error),
        (
            "action A:\n        when k < 4\n        send Data(n: k) on net",
            "",
        ),
        (
            "action A:\n        when me.id == 1\n        send Noise on box[Node[k]]",
            "line 10: `Node` has no such copy",
        ),
        ("on Data(n: x) from net:\n        got = x", ""),
        (
            "on Data(n: x) from net:\n        got = x + 1",
            "line 9: `got` leaves its type",
        ),
        (
            "on Data(n: 1) from box[me]:\n        got = 1 / got",
            "line 9: division by zero",
        ),
    ];
    for (action, why) in cases {
        assert_eq!(fails(action), why, "{action}");
    }
}

#[test]
fn the_steps_of_a_channel_have_names() {
    let step = |options: &str, action: &str, rule: &str| {
        let verdicts = messages(options, action, rule);
        let Verdict::NotInductive(text) = &verdicts[0] else {
            panic!("{verdicts:?}");
        };
        let text = text.to_string();
        let step = text.lines().find_map(|l| l.strip_prefix("step:   "));
        step.unwrap().to_owned()
    };
    let shrinks = "len(box[Node[1]]) >= len(was box[Node[1]])";
    let quiet = "action A:\n        got = 0";
    let lost = step(
        "(lossy)",
        quiet,
        &format!("({shrinks} or was box[Node[1]] != [Noise])"),
    );
    assert_eq!(
        lost,
        "lose a message from box with queue = Node[1], message = Noise"
    );
    let grows = "(len(net) <= len(was net) or net[0] != Noise)";
    let twice = step("(duplicate)", quiet, grows);
    assert_eq!(twice, "duplicate a message in net with message = Noise");
    let ignores = "ignore Noise\n    on Data(n: x) from box[me]:\n        got = x";
    let ignored = step(
        "",
        ignores,
        &format!("({shrinks} or was box[Node[1]] != [Noise])"),
    );
    assert_eq!(ignored, "Node[1].ignores a message");
    let taken = step(
        "",
        ignores,
        &format!("({shrinks} or was box[Node[1]] == [Noise])"),
    );
    assert_eq!(taken, "Node[1].on Data");
}

#[test]
fn an_actor_ignores_only_what_it_lists() {
    let kept = "(Data(n: 2) not in was net or Data(n: 2) in net)";
    let other = "ignore Noise\n    on Data(n: 1) from net:\n        got = 1";
    assert_eq!(messages("", other, kept)[0], Verdict::Proved);
    let data = other.replace("ignore Noise", "ignore Data");
    assert!(matches!(
        messages("", &data, kept)[0],
        Verdict::NotInductive(_)
    ));
    // Names of something else match no message.
    let unknown = other.replace("ignore Noise", "ignore k, Node");
    assert_eq!(messages("", &unknown, kept)[0], Verdict::Proved);
}

#[test]
fn an_actor_ignores_messages_among_other_values() {
    // `none` and messages with fields are not names that `ignore` lists.
    let src = "type Sig = Ping | Pong\ntype Other = Stray | Known(n: 0..1)\ntype Far = Near(n: 0..1) | Lost\n\
         channel net: Sig or none max 1\nchannel far: Far max 1\n\
         actor A:\n    ignore Pong, Stray\n    on Ping from net:\n        stop\n\
         \x20   on Near from far:\n        stop\n\
         expect \"rule\": always (was net != [{kept}] or net == [{kept}])\n";
    let src = src.replace("        stop\n", "        assert true\n");
    let of = |kept| names(&src.replace("{kept}", kept), |v| *v == Verdict::Proved);
    assert_eq!(of("none"), ["rule", "no step fails"]);
    assert_eq!(of("Pong"), ["no step fails"]);
    assert_eq!(of("Ping"), ["no step fails"]);
}

#[test]
fn a_crashed_actor_takes_no_message() {
    let src = "channel net: 0..1 max 1\nvar x: 0..1 = 0\n\
         actor A (may crash):\n    on _ from net:\n        x = 1\n\
         expect \"rule\": always x == 0\n";
    let text = example(src, "rule");
    assert!(text.contains("A crashed = false"), "{text}");
}

#[test]
fn an_actor_hides_names_of_channels() {
    let src = "channel net: 0..1 max 1\nchannel box per A: 0..1 max 1\n\
         actor A count 2:\n    var net: list of 0..3 max 2 = [3]\n\
         \x20   var got: 0..3 = 0\n\
         \x20   def box = map i in 1..2: 3\n\
         \x20   action T:\n        when len(net) == 1 and net[0] == 3\n        got = box[1]\n\
         expect \"rule\": always (all a in A: a.got in {0, 3})\n\
         check:\n    deadlock off\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved, ["rule", "no step fails"]);
}

#[test]
fn long_queues_and_lists_in_messages_are_shown() {
    let src = "type Msg = Many(l: list of 0..3 max 2, s: set of 0..1) | One(n: 0..3) | Zero\n\
         type Box = { l: list of 0..3 max 1, b: bool }\n\
         type May = { s: set of 0..1 or none }\nvar may: May = May { s: {0} }\n\
         channel net: Msg max 20\nvar m: Msg or none = Many(l: [3, 1], s: {1})\n\
         var none_yet: Msg or none = none\nvar b: Box = Box { l: [2], b: true }\n\
         var l: list of 0..1 max 18 = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n\
         expect \"rule\": always false\n";
    let want = "state: may = { s: {0} }, m = Many(l: [3, 1], s: {1}), none_yet = none, b = { l: [2], b: true }, \
         l = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], net = []";
    assert_eq!(example(src, "rule"), want);
    let fields = src
        .replace("= Many(l: [3, 1], s: {1})", "= One(n: 2)")
        .replace(": Msg or none = none", ": Msg = Zero");
    let text = example(&fields, "rule");
    assert!(text.contains("m = One(n: 2), none_yet = Zero"), "{text}");
}

#[test]
fn values_in_an_order_that_is_not_known() {
    let of = |domain: &str| {
        let src = format!(
            "const N = 2\nvar x: 0..3 = 0\nvar y: 0..3 = 1\nvar big: int = 0\nvar p: (0..3, 0..3) = (0, 1)\nvar o: 0..1 or none = 0\n\
             var l: list of 0..3 max 20 = []\n\
             action A:\n    for {domain}:\n        x = 1\n\
             expect \"rule\": always x <= 3\ncheck:\n    N in 1..2\n    deadlock off\n"
        );
        let report = report(&src).unwrap();
        match report.rules.into_iter().next().unwrap().verdict {
            Verdict::Proved => String::new(),
            Verdict::Skipped(why) => why,
            other => panic!("{other:?}"),
        }
    };
    let order = "induction does not support `for` over values in an order that \
                 depends on the state, or over sets, records or variants yet (line 9)";
    assert_eq!(of("i in {x, big}"), order);
    // Each value that there can be has its turn.
    assert_eq!(of("i in {x, y}"), "");
    assert_eq!(of("i in {x}"), "");
    assert_eq!(of("i in {1, N}"), order);
    assert_eq!(of("i in {o, none}"), "");
    assert_eq!(of("i in {p, (0, 0)}"), "");
    let any = "induction does not support `for` over a set without a known list of at most 64 \
               possible members yet (line 9)";
    assert_eq!(of("i in 1..N"), any);
    let long = "induction does not support `for` over a list of any size yet (line 9)";
    assert_eq!(of("i in l"), long);
    let names = "induction does not support these names for the parts of a value yet (line 9)";
    assert_eq!(of("a, b, c in [p]"), names);
    assert_eq!(of("a, b in [p]"), "");
}

#[test]
fn an_actor_ignores_messages_of_each_channel_it_reads() {
    let src = "type Sig = Ping | Pong\nchannel a: Sig max 1\nchannel b: Sig max 1\n\
         actor A:\n    ignore Pong\n    on Ping from a:\n        assert true\n\
         \x20   on Ping from b:\n        assert true\n\
         expect \"a keeps\": always (was a != [Pong] or a == [Pong])\n\
         expect \"b keeps\": always (was b != [Pong] or b == [Pong])\n";
    let lost = names(src, |v| matches!(v, Verdict::NotInductive(_)));
    assert_eq!(lost[..2], ["a keeps", "b keeps"]);
}

#[test]
fn only_a_variable_that_can_be_none_takes_none() {
    let of = |to: &str| {
        let src = format!(
            "var x: 0..1 = 0\nvar y: 0..1 or none = none\nvar z: 0..1 or none = none\n\
             action A:\n    {to} = z\ncheck:\n    deadlock off\n\
             expect \"rule\": always x == x\n"
        );
        report(&src).unwrap().rules.remove(1).verdict
    };
    assert_eq!(of("y"), Verdict::Proved);
    let Verdict::NotInductive(text) = of("x") else {
        panic!()
    };
    let text = text.to_string();
    assert!(
        text.ends_with("fails:  line 5: the value is `none`"),
        "{text}"
    );
}

#[test]
fn the_size_of_a_set_can_grow() {
    let src = "channel net: 0..3 max 2\naction Tell(n: 0..3):\n    send n on net\n\
         expect \"rule\": always len({m for m in net}) <= 1\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved, ["no step fails"]);
}

#[test]
fn an_assumption_can_read_an_actor() {
    let src = "actor A count 2:\n    var k: 0..1 = any\n    process:\n        k = 1\n\
         assume all p in A: p.k == 0 {also}\n\
         expect \"rule\": all p in A: p.k == 0 {also}\n";
    for also in ["", "and p is at start", "and not (p is done)"] {
        let proved = names(&src.replace("{also}", also), |v| *v == Verdict::Proved);
        assert!(proved.contains(&"rule".to_owned()), "{also}: {proved:?}");
    }
    let never = report(&src.replace("{also}", "and p is done")).unwrap_err();
    assert_eq!(never.0, "the model has no initial state at a small size");
}

#[test]
fn a_count_that_depends_on_a_choice() {
    let src = "const N = 2\nactor A count N:\n    var v: 0..3 = 0\n\
         \x20   action Go(n: 0..3):\n        when (count p in A: p.v == n) == n\n        v = 0\n\
         check:\n    N in 1..3\n";
    let report = report(src).unwrap();
    let Verdict::Skipped(why) = &report.rules[1].verdict else {
        panic!("{report:?}");
    };
    assert!(
        why.contains("a count or sum of any size that depends on the choice of a step"),
        "{why}"
    );
}

#[test]
fn rules_can_share_a_name() {
    let src = "var x: 0..3 = 0\naction Up:\n    when x < 3\n    x += 1\n\
         check:\n    deadlock off\n\
         expect \"r\": always x < 2\nexpect \"r\": always x < 4\n\
         expect \"no step fails\": always x < 3\n";
    let want = "for every: \nr: not proved\nr: proved\n\
         no step fails: not proved\nno step fails: proved\n";
    assert_eq!(verdicts(&report(src)), want);
}

#[test]
fn a_constant_in_a_pattern_is_its_value() {
    let src = "const K = 1\nconst N = 2\nchannel net: 0..3 max 1\nvar x: 0..3 = 0\n\
         actor A:\n    on K from net:\n        x = 1\n    on N from net:\n        x = 2\n\
         expect \"rule\": always (was net != [0] or net == [0] or N == 0)\n\
         check:\n    N in 1..3\n    deadlock off\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved, ["rule", "no step fails"]);
}

#[test]
fn values_that_only_look_the_same() {
    // Numbers, names and copies are all numbers for the solver.
    let head =
        "type Name = ann | bob\ntype Two = 1..2\nactor A in Name:\n    var u: bool = false\n\
         actor B in Name:\n    var u: bool = false\n\
         actor C count 2:\n    var u: bool = false\n\
         actor D in Two:\n    var u: bool = false\n";
    let assign = |to: &str, from: &str| {
        let src = format!(
            "{head}var x: {to} = any\nvar y: {from} = any\n\
             action T:\n    x = y\nexpect \"rule\": always true\ncheck:\n    deadlock off\n"
        );
        match report(&src).unwrap().rules.remove(1).verdict {
            Verdict::Proved => true,
            Verdict::Skipped(_) => false,
            other => panic!("{to}, {from}: {other:?}"),
        }
    };
    let all = ["0..2", "Name", "A", "B", "C", "D"];
    // A copy is stored as its key.
    let stored = [("Name", "A"), ("Name", "B"), ("0..2", "D")];
    for to in all {
        for from in all {
            let want = to == from || stored.contains(&(to, from));
            for shape in [
                "{}",
                "{} or none",
                "set of {}",
                "({}, bool)",
                "map bool to {}",
                "map bool to (map bool to {})",
            ] {
                let (to, from) = (shape.replace("{}", to), shape.replace("{}", from));
                assert_eq!(assign(&to, &from), want, "{to} = {from}");
            }
        }
    }
    assert!(!assign(
        "map bool to (map 0..1 to bool)",
        "map bool to (map 0..2 to bool)"
    ));
}

#[test]
fn a_copy_inside_of_a_value_is_not_its_name() {
    let compare = |a: &str, op: &str, b: &str| {
        let src = format!(
            "type Name = ann | bob\nactor A in Name:\n    var u: bool = false\n\
             actor B in Name:\n    var u: bool = false\n\
             var x: {a} = any\nvar y: {b} = any\naction T:\n    skip\n\
             expect \"rule\": always (x {op} y) == (x {op} y)\n"
        )
        .replace("    skip\n", "    assert true\n");
        match report(&src).unwrap().rules.remove(0).verdict {
            Verdict::Proved => true,
            Verdict::Skipped(_) => false,
            other => panic!("{a}, {b}: {other:?}"),
        }
    };
    assert!(compare("A", "==", "Name"));
    assert!(compare("Name", "==", "A"));
    assert!(compare("A or none", "==", "Name or none"));
    assert!(compare("A", "in", "set of Name"));
    assert!(!compare("A", "==", "B"));
    assert!(compare("A", "in", "map Name to bool"));
    assert!(!compare("(A, bool)", "in", "set of (Name, bool)"));
    for shape in [
        "({}, bool)",
        "set of {}",
        "list of {} max 2",
        "map bool to {}",
        "map {} to bool",
        "(bool, {}) or none",
    ] {
        let (a, name) = (shape.replace("{}", "A"), shape.replace("{}", "Name"));
        assert!(compare(&a, "==", &a), "{a}");
        assert!(!compare(&a, "==", &name), "{a}");
        assert!(!compare(&name, "!=", &a), "{a}");
    }
    assert!(!compare("set of A", "subset of", "set of Name"));
}

#[test]
fn an_ending_that_hits_an_error_is_none() {
    let of = |done: &str| {
        let src = format!(
            "var o: 0..2 or none = none\nvar l: list of 0..2 max 1 = []\nvar k: 0..1 = 0\n\
             action T:\n    when k == 0\n    k = 1\n\
             done when {done}\nexpect \"rule\": always o == none\n"
        );
        let last = report(&src).unwrap().rules.pop().unwrap();
        assert_eq!(last.name, "a step is always possible");
        last.verdict == Verdict::Proved
    };
    assert!(of("k == 1"));
    assert!(!of("o < 5 or o >= 5"));
    assert!(!of("l[0] in 0..2"));
    assert!(of("l[0] in 0..2\ndone when k == 1"));
}

#[test]
fn a_restart_can_use_the_copy() {
    let src = "var y: bool = false\nactor W count 2 (may crash, restart resetting v):\n\
         \x20   var v: W = me\naction T:\n    y = not y\n\
         expect \"own\": always (all p in W: p.v == p)\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(
        proved,
        ["own", "no step fails", "a step is always possible"]
    );
}

#[test]
fn values_outside_their_type() {
    let of = |src: &str| {
        let src = format!("{src}expect \"rule\": always true\ncheck:\n    deadlock off\n");
        match report(&src).unwrap().rules.remove(1).verdict {
            Verdict::Proved => String::new(),
            Verdict::NotInductive(text) => text.to_string().lines().last().unwrap().to_owned(),
            other => panic!("{src}{other:?}"),
        }
    };
    let start = "line 1: an initial value is outside its type";
    assert_eq!(of("var x: 0..2 = any of 1..3\n"), start);
    assert_eq!(of("var x: 0..3 = any of 1..3\n"), "");
    assert_eq!(of("var x: 0..3 or none = any of {1, none}\n"), "");
    let record = |field: &str| {
        of(&format!(
            "type P = {{ a: 0..2, b: 0..2 or none }}\nvar x: 0..3 = 3\nvar o: 0..2 or none = none\n\
             var y: 0..2 = 0\naction T:\n    let p = P {{ {field} }}\n    y = 0\n"
        ))
    };
    assert_eq!(record("a: 1, b: none"), "");
    let outside = "fails:  line 6: `a` gets a value outside its type";
    assert_eq!(record("a: x, b: none"), outside);
    assert_eq!(record("a: o, b: 1"), "fails:  line 6: the value is `none`");
    assert_eq!(record("a: 1, b: o"), "");
}

/// The verdict of a rule that only looks at the initial state.
fn at_start(head: &str, rule: &str) -> Verdict {
    let src = format!("{head}action T:\n    assert true\nexpect \"rule\": {rule}\n");
    report(&src).unwrap().rules.remove(0).verdict
}

#[test]
fn copies_with_numbers_are_not_numbers() {
    let head = "const Two = {1, 2}\nactor A in Two:\n    var u: 0..1 = 0\n\
                actor B in Two:\n    var u: 0..1 = 0\nactor C count 2:\n    var u: 0..1 = 0\n\
                var l: list of 0..3 max 3 = [1, 2, 3]\n";
    for rule in [
        "A[1] + 1 == 2",
        "-A[1] == 0 - 1",
        "abs(A[1]) == 1",
        "A[1] < 2",
        "A[1] < A[2]",
        "(A[1], 1) < (A[2], 2)",
        "l[A[1]] == 2",
        "len({i for i in 1..A[1]}) == 1",
        "A[B[1]].u == 0",
        "A[C[1]].u == 0",
        "C[A[1]].u == 0",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            matches!(verdict, Verdict::Skipped(_)),
            "{rule}: {verdict:?}"
        );
    }
    for rule in [
        "A[1].id + 1 == 2",
        "A[1] == 1",
        "A[A[1]].u == 0",
        "l[1] == 2",
    ] {
        assert_eq!(at_start(head, rule), Verdict::Proved, "{rule}");
    }
    let assigns = |to: &str| {
        let src = format!("{head}action T:\n    {to} = 1\nexpect \"rule\": always true\n");
        report(&src).unwrap().rules.remove(1).verdict
    };
    assert!(matches!(assigns("l[A[1]]"), Verdict::Skipped(_)));
    assert!(matches!(assigns("A[B[1]].u"), Verdict::Skipped(_)));
    assert!(matches!(assigns("l[1]"), Verdict::NotInductive(_)));
    assert_eq!(assigns("A[A[1]].u"), Verdict::Proved);
}

#[test]
fn records_of_different_types() {
    let head =
        "type One = { a: 0..2 }\ntype Other = { b: 0..2 }\ntype Both = { a: 0..2, b: 0..2 }\n\
                var x: One = One { a: 0 }\nvar y: Other = Other { b: 0 }\n\
                var z: Both = Both { a: 0, b: 0 }\n";
    for rule in [
        "x != y",
        "z != x",
        "x != z",
        "(x, 1) != (y, 1)",
        "[x] != [y]",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            matches!(verdict, Verdict::Skipped(_)),
            "{rule}: {verdict:?}"
        );
    }
    assert_eq!(at_start(head, "x == One { a: 0 }"), Verdict::Proved);
}

#[test]
fn keys_of_a_map() {
    let of = |from: &str, value: &str| {
        let src = format!(
            "type Name = ann | bob\nactor A in Name:\n    var u: bool = false\n\
             var small: map 0..1 to bool = map i in 0..1: false\n\
             var large: map 0..2 to bool = map i in 0..2: false\n\
             var names: map Name to bool = map n in Name: false\n\
             var copies: map A to bool = map a in A: false\n\
             action T:\n    {from} = {value}\nexpect \"rule\": always true\n"
        );
        report(&src).unwrap().rules.remove(1).verdict
    };
    for (to, value) in [
        ("copies", "names"),
        ("copies", "map n in Name: true"),
        ("copies", "{ann: true, bob: true}"),
        ("copies", "map i in 0..1: true"),
    ] {
        let verdict = of(to, value);
        assert!(
            matches!(verdict, Verdict::Skipped(_)),
            "{value}: {verdict:?}"
        );
    }
    for (to, value) in [
        ("copies", "map a in A: true"),
        ("names", "copies"),
        ("names", "map a in A: true"),
        ("names", "{ann: true, bob: true}"),
    ] {
        assert_eq!(of(to, value), Verdict::Proved, "{to} = {value}");
    }
    for (to, value) in [("small", "large"), ("large", "small")] {
        let Verdict::NotInductive(text) = of(to, value) else {
            panic!("{to} = {value}");
        };
        let text = text.to_string();
        assert!(
            text.contains("the map needs a value for each key"),
            "{text}"
        );
    }
}

#[test]
fn values_that_no_variable_can_have() {
    let head = "type M = F(n: 0..2) | G\ntype Color = red | green\n\
                actor P count 2:\n    var col: Color = red\n\
                channel net: M max 2\nvar b: bool = true\nvar s: set of 0..2 = {}\n";
    for (rule, want) in [
        ("(first(net) if net != [] else none) != G", true),
        ("{1, none} != s", true),
        (
            "(all q in P: red in ({p: {p.col} for p in P}[q] if b else {red}))",
            true,
        ),
        ("(some t in {{p.col} for p in P}: red in t)", true),
        ("(all t in {{p.col} for p in P}: green in t)", false),
    ] {
        let verdict = at_start(head, rule);
        assert_eq!(verdict == Verdict::Proved, want, "{rule}: {verdict:?}");
        assert!(
            !matches!(verdict, Verdict::Unknown(_)),
            "{rule}: {verdict:?}"
        );
    }
    let verdict = at_start(head, "len({1: 5} if b else {none: 6}) == 1");
    assert!(matches!(verdict, Verdict::Skipped(_)), "{verdict:?}");
}

#[test]
fn an_example_shows_an_optional_list() {
    let head = "type P = { o: (list of 0..2 max 2) or none, n: 0..1 }\n\
                var p: P = P { o: [2], n: 0 }\n";
    let Verdict::Broken(text) = at_start(head, "p.n == 1") else {
        panic!()
    };
    let text = text.to_string();
    assert!(text.contains("{ o: [2], n: 0 }"), "{text}");
}

#[test]
fn lists_and_maps_are_not_sets() {
    let head = "channel net: 0..2 max 2\nvar l: list of 0..2 max 3 = [1]\n\
                var s: set of 0..2 = {1}\nvar m: map 0..1 to 0..2 = {0: 1, 1: 2}\n";
    for rule in [
        "0 not in (net | {1})",
        "0 not in ({1} | l)",
        "1 in l & {1}",
        "1 not in {1} - l",
        "1 not in m - {1}",
        "l subset of {1}",
        "{1} subset of l",
        "1 in with(net, 1)",
        "1 not in without(l, 1)",
        "len(keys(l)) == 1",
        "first(m) == 0",
        "last(m) == 1",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            matches!(verdict, Verdict::Skipped(_)),
            "{rule}: {verdict:?}"
        );
    }
    for rule in [
        "0 not in (s | {1})",
        "1 in s & {1}",
        "1 not in {1} - s",
        "s subset of {1}",
        "1 in with(s, 1)",
        "1 not in without(s, 1)",
        "0 in keys(m)",
        "min(m) == 0 and max(m) == 1",
        "first(s) == 1 and last(l) == 1",
    ] {
        assert_eq!(at_start(head, rule), Verdict::Proved, "{rule}");
    }
}

#[test]
fn a_field_has_the_type_of_its_declaration() {
    let head = "const Names = {ann, bob}\ntype R = { n: Names }\n\
                actor A in Names:\n    var u: bool = false\n";
    assert_eq!(
        at_start(head, "{R { n: A[ann] }.n} == {ann}"),
        Verdict::Proved
    );
    let verdict = at_start(head, "{R { n: A[ann] }.n} != {A[ann]}");
    assert!(matches!(verdict, Verdict::Skipped(_)), "{verdict:?}");
}

#[test]
fn types_from_constants() {
    let head = "actor P count 2:\n    var u: 0..1 = 0\nconst All = P\nconst One = {P[1]}\n\
                const Pairs = {(0, 1), (1, 0)}\nconst Maybe = {none, 1}\nconst Yes = {true}\n\
                const Low = {0, 1}\nconst Few = 0..1\ntype Twice = 0..1 or none\n";
    let of = |ty: &str, rule: &str| {
        let src =
            format!("{head}var x: {ty} = any\naction T:\n    x = x\nexpect \"rule\": {rule}\n");
        report(&src).map(|mut r| r.rules.remove(0).verdict)
    };
    assert_eq!(of("All", "x in P").unwrap(), Verdict::Proved);
    assert_eq!(of("All", "x.u == 0").unwrap(), Verdict::Proved);
    assert!(matches!(of("All", "x < 3").unwrap(), Verdict::Skipped(_)));
    for ty in ["One", "Pairs", "Maybe", "Yes"] {
        let why = of(ty, "x == x").unwrap_err().0;
        assert_eq!(
            why,
            "induction does not support a type from this constant yet"
        );
    }
    for ty in ["Low", "Few"] {
        assert_eq!(of(ty, "x + 1 <= 2").unwrap(), Verdict::Proved);
    }
    let twice = of("Twice or none", "x == none or x in 0..1");
    assert_eq!(twice.unwrap(), Verdict::Proved);
    let src = "const Pairs = {(0, 1), (1, 0)}\nactor P in Pairs:\n    var u: bool = false\n\
               action T:\n    assert true\nexpect \"rule\": true\n";
    let why = report(src).unwrap_err().0;
    assert_eq!(why, "induction does not support copies with these keys yet");
}

#[test]
fn maps_with_keys_of_different_types() {
    let head = "var m: map (0..1 or none) to 0..1 = {0: 1, 1: 0, none: 0}\n";
    let verdict = at_start(head, "{0: 1, 1: 0} != m");
    assert!(matches!(verdict, Verdict::Skipped(_)), "{verdict:?}");
    assert_eq!(
        at_start(head, "m == {0: 1, 1: 0, none: 0}"),
        Verdict::Proved
    );
}

/// An error for one item does not count if another item decides.
#[test]
fn errors_after_the_item_that_decides() {
    let of = |cond: &str, at: usize| {
        let src = format!(
            "var l: list of 0..2 max 2 = [0]\nvar x: 0..1 = 0\naction T:\n    when {cond}\n    x = 1\n\
             expect \"start\": {cond}\nexpect \"never\": never x == 1\n"
        );
        report(&src).unwrap().rules.remove(at).verdict
    };
    for cond in [
        "(some i in 0..1: l[i] == 0)",
        "(not (all i in 0..1: l[i] != 0))",
        "(some i in 0..1: some j in 0..1: l[i] == j)",
        "(some i, j in 0..1: l[i] == j)",
        "(some i in 0..100: l[i] == 0)",
    ] {
        // Neither proved nor broken, because the proof looks at every item.
        let start = of(cond, 0);
        assert!(matches!(start, Verdict::Unknown(_)), "{cond}: {start:?}");
        let never = of(cond, 1);
        assert!(!matches!(never, Verdict::Proved), "{cond}: {never:?}");
        // The step that it finds possible must not hit an error.
        assert!(!matches!(of(cond, 2), Verdict::Proved), "{cond}");
        assert!(!matches!(of(cond, 3), Verdict::Proved), "{cond}");
    }
    let sure = "(some i in 0..0: l[i] == 0)";
    assert_eq!(of(sure, 0), Verdict::Proved);
    // Every item is looked at.
    assert!(matches!(
        of("(all i in 0..1: l[i] == 0)", 0),
        Verdict::Broken(_)
    ));
}

#[test]
fn a_copy_of_a_copy_is_not_the_inner_name() {
    let head =
        "const Names = {ana, ben}\nconst Two = {1, 2}\nactor P in Names:\n    var u: 0..1 = 0\n\
                actor W in P:\n    var v: 0..1 = 0\nactor I in Two:\n    var u: 0..1 = 0\n\
                actor J in I:\n    var v: 0..1 = 0\nvar m: map Names to 0..2 = {ana: 1, ben: 2}\n";
    for rule in [
        "some w in W: w == ana",
        "some w in W: w in Names",
        "some j in J: j == 1",
        "some j in J: j in {1, 5}",
        "some w in W: m[w] == 1",
        "all w in W: w not in Names",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            matches!(verdict, Verdict::Skipped(_)),
            "{rule}: {verdict:?}"
        );
    }
    for rule in [
        "some p in P: p == ana",
        "some p in P: m[p] == 1",
        "some i in I: i in {1, 5}",
    ] {
        assert_eq!(at_start(head, rule), Verdict::Proved, "{rule}");
    }
}

#[test]
fn ids_are_not_copies() {
    let of = |rule: &str| {
        let src = format!(
            "const N = 2\nactor P count N:\n    var u: 0..1 = 0\naction T:\n    assert true\n\
             expect \"rule\": {rule}\ncheck:\n    N in 1..3\n"
        );
        report(&src).unwrap().rules.remove(0).verdict
    };
    for rule in [
        "{p.id for p in P} == P",
        "P[1] in {p.id for p in P}",
        "{P[i] for i in 1..N} == 1..N",
        "1 in {P[i] for i in 1..N}",
    ] {
        assert_ne!(of(rule), Verdict::Proved, "{rule}");
    }
    assert_eq!(of("{p.id for p in P} == 1..N"), Verdict::Proved);
    assert_eq!(of("{p for p in P if p.u == 0} == P"), Verdict::Proved);
}

#[test]
fn was_in_a_step_is_the_state_before_it() {
    let src =
        "var x: 0..5 = 0\nvar y: 0..5 = 0\naction T:\n    when x < 5\n    x = x + 1\n    x = x\n\
               \x20   y = was x\n    assert was x == x - 1\n\
               expect \"equal\": always x == y\nexpect \"less\": always (x == 0 or y == x - 1)\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved, ["less", "no step fails"]);
}

#[test]
fn assignments_through_a_variable() {
    let of = |to: &str| {
        let src = format!(
            "type R = {{ h: P, n: 0..2 }}\nvar h: P = P[1]\nvar r: R = R {{ h: P[1], n: 0 }}\n\
             var ps: map 0..1 to P = map i in 0..1: P[1]\nactor P count 2:\n    var own: 0..2 = 0\n\
             \x20   var other: P = P[2]\naction T:\n    pick q from P\n    let k = P[1]\n    {to} = 1\n\
             expect \"rule\": always true\n"
        );
        report(&src).unwrap().rules.remove(1).verdict
    };
    for to in ["h.own", "r.h.own", "ps[0].own", "q.other.own"] {
        let verdict = of(to);
        assert!(matches!(verdict, Verdict::Skipped(_)), "{to}: {verdict:?}");
    }
    for to in ["q.own", "k.own", "P[2].own", "r.n"] {
        assert_eq!(of(to), Verdict::Proved, "{to}");
    }
}

#[test]
fn wide_tuples() {
    let of = |n: usize| {
        let (ty, value) = (vec!["bool"; n].join(", "), vec!["true"; n].join(", "));
        let src = format!(
            "var t: ({ty}) = ({value})\naction T:\n    t = t\nexpect \"rule\": t == ({value})\n"
        );
        report(&src).map(|mut r| r.rules.remove(0).verdict)
    };
    assert_eq!(of(8).unwrap(), Verdict::Proved);
    let why = "induction does not support a tuple with more than 8 parts yet";
    assert_eq!(of(9).unwrap_err().0, why);
    let rule = format!("({}) == ({})", ["1"; 9].join(", "), ["1"; 9].join(", "));
    assert!(matches!(
        at_start("var x: 0..1 = 0\n", &rule),
        Verdict::Skipped(_)
    ));
}

/// Parts of a module have names with dots, and lines of another file.
#[test]
fn modules() {
    let module = "const N = 1
var x: 0..9 = 0
action Add:
    x += 1
actor P count N:
    var y: 0..9 = 0
    action Inc:
        when y < x
        y += 1
    process:
        when x > 2
        x -= 1
        then
        x = 0
";
    let read = |src: &str, module: &'static str| {
        let load = |_: &str| Ok(module.to_owned());
        let parsed = qedo_core::refine::parse(src, Some(&load));
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut ask = |scripts: &[String]| z3().ask(scripts);
        prove(
            src,
            &parsed.model,
            Limits::default(),
            &mut ask,
            &mut |_, _| true,
        )
        .unwrap()
    };
    let examples = |src: &str, module| -> Vec<String> {
        let rules = read(src, module).unwrap().rules.into_iter();
        let examples = rules.filter_map(|r| match r.verdict {
            Verdict::NotInductive(example) => Some(example.to_string()),
            _ => None,
        });
        examples.collect()
    };
    let src = "const Size = 2
use \"m.qed\" as M with N = Size
expect \"rule\": RULE
check:
    Size in 1..2
";
    let rule = |rule: &str| src.replace("RULE", rule);

    let found = examples(&rule("always M.x == was M.x or M.x < 3"), module);
    assert!(found[0].contains("step:   M.Add\n"), "{}", found[0]);
    assert!(
        found[1].contains("fails:  line 4 of m.qed: `M.x` leaves its type"),
        "{}",
        found[1]
    );

    let found = examples(&rule("always (all p in M.P: p.y < 3)"), module);
    assert!(
        found[0].contains(".Inc\n    after:  M.P[") || found[0].contains(".Inc\nafter:  M.P["),
        "{}",
        found[0]
    );
    assert!(found[0].contains("M.P[1].y = "), "{}", found[0]);
    assert!(
        found.iter().all(|e| !e.contains("is at line 2,")),
        "{found:?}"
    );

    let positions = examples(&rule("never (some p in M.P: p is done)"), module);
    assert!(
        positions[0].contains("is at line 14 of m.qed"),
        "{}",
        positions[0]
    );

    // The variable and the definition of an actor, not actors of the model.
    let own = "actor P count 2:
    var on_way: map 1..2 to bool = {i: false for i in 1..2}
    def seen = {i: on_way[i] for i in 1..2}
    var hit: bool = false
    action Go:
        when on_way[1] == seen[2]
        hit = true
";
    let around = "actor on_way count 2\nactor seen count 2\nuse \"m.qed\" as M\n";
    let hit = "expect \"no hit\": always (all p in M.P: not p.hit)\n";
    let found = examples(&format!("{around}{hit}"), own);
    assert!(found[0].contains("hit = true"), "{found:?}");

    // Only the module declares its values.
    let names = "const Names = {ana, ben}\nvar who: Names = ana\naction Go:\n    who = ben\n";
    let vip = "const Vip = {M.ana}\nuse \"m.qed\" as M\nexpect \"vip\": always M.who in Vip\n";
    let found = examples(vip, names);
    assert!(found[0].contains("M.who = M.ben"), "{found:?}");

    // Channels of a module, one of them for each copy.
    let queues = "type Msg = Hi(n: 0..2) | Bye\nchannel net: Msg max 2\nchannel box per P: Msg max 1\n\
                  actor P count 2:\n    var got: 0..2 = 0\n    on Hi(n) from net:\n        got = n\n\
                  \x20   action Tell:\n        send Bye on box[me]\n";
    let sends = "use \"m.qed\" as M\naction Go:\n    send M.Hi(n: 1) on M.net\n\
                 expect \"box\": always (all p in M.P: M.box[p] == [])\n\
                 expect \"net\": never M.Bye in M.net\n";
    let rules = read(sends, queues).unwrap().rules;
    assert_eq!(rules[1].verdict, Verdict::Proved);
    let Verdict::NotInductive(found) = &rules[0].verdict else {
        panic!("{rules:?}");
    };
    let found = found.to_string();
    assert!(found.contains("M.box[M.P[1]] = [M.Bye]"), "{found}");

    let refused = read(
        &rule("always true"),
        "var x: 0..1 = 0\nconst N = 1\nactor A pool 1:\n    var t: 0..1 = 0\n",
    );
    let why = "induction does not support pools yet (m.qed, line 3)";
    assert_eq!(refused.unwrap_err(), (why.to_owned(), 2));
    let kept = report("use \"m.qed\" as M\n").unwrap_err();
    assert_eq!(
        kept.0,
        "induction does not support `use` without its file yet"
    );
}

#[test]
fn every_list_of_variables_to_reset_counts() {
    let src = "actor A (may crash, restart resetting x, restart resetting y):\n    var x: 0..1 = 0\n\
               \x20   var y: 0..1 = 0\n    var z: 0..1 = 0\n    action Up:\n        x = 1\n        y = 1\n\
               \x20       z = 1\n\
               expect \"x\": always (was A.x == 1 implies A.x == 1)\n\
               expect \"y\": always (was A.y == 1 implies A.y == 1)\n\
               expect \"z\": always (was A.z == 1 implies A.z == 1)\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(&proved[..1], ["z"]);
}

#[test]
fn maps_with_some_of_the_keys() {
    let head =
        "type C = red | green\nvar c: C = red\nvar b: bool = false\nvar s: set of 0..2 = {1}\n";
    for rule in [
        "({1: 1, 3: 2} if c == red else none) != none or c == green",
        "({c: 1} if c == red else none) != none",
        "(((map k in s: 1), 1) if b else ((map k in s: 1), 2))[1] >= 1",
        "[{1: 1, 3: 2}] == [{1: 1, 3: 2}] or ([{1: 1, 3: 2}] if b else []) == []",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            matches!(verdict, Verdict::Skipped(_) | Verdict::Proved),
            "{rule}: {verdict:?}"
        );
    }
    let partial = at_start(head, "({c: 1} if c == red else none) != none");
    assert!(matches!(partial, Verdict::Skipped(_)));
    for rule in [
        "({1: 1, 2: 2} if c == red else none) != none",
        "((map k in C: 1) if c == red else none) != none",
        "({red: (map i in 0..1: 1)} if b else {1: (map i in 0..1: 1)}) != {}",
    ] {
        let verdict = at_start(head, rule);
        assert!(
            !matches!(verdict, Verdict::Broken(_)),
            "{rule}: {verdict:?}"
        );
    }
    assert_eq!(
        at_start(head, "((map k in C: 1) if c == red else none) != none"),
        Verdict::Proved
    );
}

#[test]
fn counts_in_an_assumption() {
    let src = "const N = 3\nvar x: 0..1 = 0\nassume len({i for i in 1..N if i mod 2 == 0}) >= 1\n\
               action T:\n    x = 1 - x\nexpect \"rule\": always x <= 1\ncheck:\n    N in 2..4\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(
        proved,
        ["rule", "no step fails", "a step is always possible"]
    );
}

/// `var x: 1..N` is an error for N = 0, but the constant `1..N` can be empty.
#[test]
fn a_constant_range_can_be_empty() {
    let of = |ty: &str| {
        let src = format!(
            "const N = 1\nconst S = 1..N\nvar free: set of {ty} = {{}}\nchannel net: {ty} max 1\n\
             action Take(i: S):\n    when i in free\n    free = free - {{i}}\n\
             action Give(i: S):\n    when i not in free\n    free = free | {{i}}\n\
             expect \"some place\": always (some i in S: i in free or i not in free)\n\
             check:\n    N in 0..2\n"
        );
        let rules = report(&src).unwrap().rules;
        [rules[0].verdict.clone(), rules[2].verdict.clone()]
    };
    let [place, deadlock] = of("S");
    assert!(
        matches!(&place, Verdict::Broken(e) if e.sizes["N"] == 0),
        "{place:?}"
    );
    assert!(
        matches!(&deadlock, Verdict::NotInductive(e) if e.sizes["N"] == 0),
        "{deadlock:?}"
    );
    assert_eq!(of("1..N"), [Verdict::Proved, Verdict::Proved]);
}

/// A size where a type has an error is left out, also next to a constant with
/// the same range.
#[test]
fn a_range_that_a_type_spells_out_has_a_value() {
    let of = |ty: &str| {
        let src = format!(
            "const N = 2\nconst S = 1..N\nvar free: set of S = {{}}\nvar other: {ty}\n\
             action Take(i: S):\n    free = free | {{i}}\n\
             expect \"some place\": always (some i in S: i in free or i not in free)\n\
             check:\n    N in 1..3\n"
        );
        report(&src).unwrap().rules.remove(0).verdict
    };
    for ty in [
        "1..N or none = none",
        "(1..N, bool) = any",
        "set of 1..N = {}",
        "map 1..N to bool = any",
        "map bool to 1..N = any",
        "list of 1..N max 1 = []",
        "Alias = any\ntype Alias = 1..N",
    ] {
        assert_eq!(of(ty), Verdict::Proved, "{ty}");
    }
    for ty in ["bool = any", "set of S = {}", "list of 0..1 max N = []"] {
        assert!(matches!(of(ty), Verdict::Broken(_)), "{ty}");
    }
}

/// `3..N` has no members at N = 1, not N - 2 of them.
#[test]
fn two_counts_over_an_empty_range() {
    let src = "const N = 4\nconst Extra = 3..N\nvar up: map Extra to bool = map i in Extra: false\n\
               action Up(i: Extra):\n    up[i] = true\n\
               def ups = count i in Extra: up[i]\ndef downs = count i in Extra: not up[i]\n\
               expect \"split\": always ups + downs == N - 2\ncheck:\n    N in 1..4\n    deadlock off\n";
    let split = report(src).unwrap().rules.remove(0).verdict;
    assert!(matches!(&split, Verdict::Broken(_)), "{split:?}");
}

/// The checker reports a size where some type has an error, also when nothing
/// uses the type.
#[test]
fn sizes_that_are_an_error_do_not_count() {
    let of = |part: &str| {
        let src = format!(
            "const N = 1\nconst S = 1..N\nvar k: 0..1 = 0\n{part}\naction T:\n    k = 1 - k\n\
             expect \"rule\": always N >= 1\ncheck:\n    N in 1..2\n"
        );
        report(&src).unwrap().rules.remove(0).verdict
    };
    for part in [
        "type Named = 1..N",
        "type Named = { a: 1..N }",
        "type Named = Ia(n: 1..N) | Ib",
        "type Named = list of 0..1 max N - 1",
        "action W(i: 1..N):\n    k = 0",
        "actor A:\n    action W(i: (1..N, bool)):\n        k = 0",
        "actor A:\n    var z: 1..N = any",
        "channel c: 1..N max 1",
        "channel c: 0..1 max N - 1",
    ] {
        assert_eq!(of(part), Verdict::Proved, "{part}");
    }
    for part in [
        "type Named = S",
        "action W(i: S):\n    k = 0",
        "channel c: S max 1",
    ] {
        assert!(matches!(of(part), Verdict::Broken(_)), "{part}");
    }
}

#[test]
fn many_messages_in_one_step() {
    let of = |n: usize| {
        let src = format!(
            "channel net: 0..20 max 12 (drop when full)\naction Fill:\n    for i in 1..{n}:\n\
             \x20       send i on net\nexpect \"rule\": always len(net) <= 12\n"
        );
        report(&src).unwrap().rules.remove(0).verdict
    };
    assert_eq!(of(3), Verdict::Proved);
    let why = "induction does not support a step that changes one queue or variable this many times yet (line 4)";
    assert_eq!(of(12), Verdict::Skipped(why.into()));
}

/// Each of these took gigabytes.
#[test]
fn long_expressions() {
    let messages = |n: usize| {
        format!(
            "type M = Data(n: 0..3) | Ack(k: 0..1)\nchannel net: M max 16\naction Go:\n\
             \x20   for n in 1..{n}:\n        send Data(n: 1) on net\n\
             expect \"rule\": always (all a, b in net: a == b)\ncheck:\n    deadlock off\n"
        )
    };
    let short = report(&messages(2)).unwrap().rules.remove(0).verdict;
    assert!(!matches!(short, Verdict::Skipped(_)), "{short:?}");
    let mut lets = String::from("    let a0 = l\n");
    for i in 1..=16 {
        lets += &format!("    let a{i} = append(a{}, 1)\n", i - 1);
    }
    let nested = format!("{}l{}", "append(".repeat(16), ", 1)".repeat(16));
    let list = |body: &str| {
        format!(
            "var l: list of 0..3 max 20 = []\naction Go:\n{body}\nexpect \"rule\": always len(l) <= 20\n"
        )
    };
    let mut pairs = String::from("var x: 0..1 = 0\ndef a0 = (x, x)\n");
    for i in 1..=18 {
        pairs += &format!("def a{i} = (a{0}, a{0})\n", i - 1);
    }
    pairs += "action Go:\n    x = 1\nexpect \"rule\": always a18 == a18\n";
    for src in [
        pairs,
        messages(10),
        list(&format!("{lets}    l = a16")),
        list(&format!("    l = {nested}")),
    ] {
        let verdict = report(&src).unwrap().rules.remove(0).verdict;
        assert!(matches!(verdict, Verdict::Skipped(_)), "{verdict:?}");
    }
    let sends =
        |n| format!("action Go{n}:\n    for n in 1..3:\n        send Data(n: {n}) on net\n");
    let src = format!(
        "type M = Data(n: 0..3) | Ack(k: 0..1)\nchannel net: M max 16\n{}{}expect \"rule\": always (all a, b, c in net: a == b or b == c)\n",
        sends(1),
        sends(2)
    );
    let long = "induction does not support an expression that gets this long yet (line 9)";
    let rule = report(&src).unwrap().rules.remove(0).verdict;
    assert_eq!(rule, Verdict::Skipped(long.into()));
}

#[test]
fn lists_of_a_type_whose_first_variant_has_no_fields() {
    let head = "type Msg = Ping | Data(n: 0..3)\ntype Pack = Batch(l: list of Msg max 2) | Off\n\
                channel net: Pack max 2\nvar log: list of Msg max 2 = []\naction Go:\n    log = [Ping]\n\
                action Put:\n    send Batch(l: [Data(n: 1)]) on net\n\
                expect \"log\": always (log == [] or log == [Ping])\n\
                expect \"net\": always (all p in net: p == Batch(l: [Data(n: 1)]))\n";
    let proved = names(head, |v| *v == Verdict::Proved);
    assert_eq!(proved[..2], ["log", "net"]);
}

/// The checker looks at `conserved` at each step only.
#[test]
fn a_conserved_value_with_an_error_at_the_start() {
    let of = |rule: &str| {
        let src = format!(
            "var x: 0..2 = 0\nvar go: bool = false\naction A:\n    when go\n    x = 1\n\
             expect \"go\": never go\nexpect \"rule\": {rule}\ncheck:\n    deadlock off\n"
        );
        report(&src).unwrap().rules.remove(1).verdict
    };
    assert_eq!(of("conserved 2 / x"), Verdict::Proved);
    assert_eq!(of("for each i in 1..2: conserved i / x"), Verdict::Proved);
    assert!(matches!(of("always 2 / x == 2"), Verdict::Broken(_)));
    assert!(matches!(
        of("for each i in 1..2: always i / x == i"),
        Verdict::Broken(_)
    ));
}

#[test]
fn an_assumption_with_an_error() {
    let src = "const N = 1\nvar x: 0..1 = 0\nassume 4 / N > 1\naction T:\n    x = 1 - x\n\
               expect \"rule\": always N >= 1\ncheck:\n    N in 1..2\n";
    let rule = report(src).unwrap().rules.remove(0).verdict;
    assert_eq!(rule, Verdict::Proved);
}

#[test]
fn examples_show_only_copies_that_there_are() {
    let src = "const S = {y for y in 0..3 if y != 1}\nchannel box per P: 0..1 max 1\nactor P in S:\n\
               \x20   var n: 0..1 = 0\n    var m: map S to 0..1 = map s in S: 0\n    var k: set of S = {}\n\
               \x20   action Go:\n        n = 1\nexpect \"rule\": always (all p in P: p.n == 0)\n";
    let Verdict::NotInductive(text) = report(src).unwrap().rules.remove(0).verdict else {
        panic!()
    };
    let text = text.to_string();
    for shown in ["P[0].n", "P[2].n", "box[P[2]]", "P[3].m[2]"] {
        assert!(text.contains(shown), "{shown}: {text}");
    }
    for hidden in ["P[1]", "m[1]"] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
}

/// What a skipped rule relies on says nothing about the others.
#[test]
fn a_rule_after_one_that_is_not_covered() {
    let src =
        "var x: 0..2 = 0\nvar bad: bool = false\naction A:\n    when x == 0\n    bad = true\n\
               expect \"skipped\": always (2 / x == 1 and last step is A)\n\
               expect \"x is one\": always x == 1\nexpect \"never bad\": never bad\n\
               check:\n    deadlock off\n";
    let rules = report(src).unwrap().rules;
    assert!(matches!(rules[0].verdict, Verdict::Skipped(_)));
    assert!(matches!(rules[1].verdict, Verdict::Broken(_)));
    assert!(matches!(rules[2].verdict, Verdict::NotInductive(_)));
}

/// The checker looks at the assumptions in order, and stops at a false one.
#[test]
fn assumptions_that_can_have_an_error() {
    let of = |first: &str, second: &str| {
        let src = format!(
            "const N = 1\nvar x: 0..1 = 0\nassume {first}\nassume {second}\naction T:\n    x = 1 - x\n\
             expect \"rule\": always N >= 1\ncheck:\n    N in 0..2\n"
        );
        let mut rules = report(&src).unwrap().rules;
        assert_eq!(rules[0].verdict, Verdict::Proved);
        assert_eq!(rules[1].name, "no step fails");
        rules.remove(1).verdict
    };
    assert_eq!(of("N >= 1", "4 / N > 1"), Verdict::Proved);
    for (first, second, why) in [
        ("4 / N > 1", "N >= 1", "line 3: division by zero"),
        ("4 / N > 1", "true", "line 3: division by zero"),
        ("true", "4 mod N == 0 and N >= 0", "line 4: "),
    ] {
        let Verdict::NotInductive(text) = of(first, second) else {
            panic!("{first}, {second}")
        };
        let text = text.to_string();
        assert!(text.contains("N = 0") && text.contains(why), "{text}");
    }
}

#[test]
fn types_that_are_not_covered() {
    let of = |head: &str, ty: &str| {
        let src = format!(
            "{head}\nactor P count 2:\n    var n: 0..1 = 0\n    action A:\n        n = 1\n\
             var x: {ty} = any\nexpect \"rule\": always (some p in P: p.n >= 0)\n"
        );
        report(&src).map(|r| r.rules.into_iter().next().unwrap().verdict)
    };
    assert_eq!(of("const S = P", "S").unwrap(), Verdict::Proved);
    let constant = "induction does not support a type from this constant yet";
    for set in ["{p for p in P if p != P[1]}", "{P[2]}", "{}"] {
        let result = of(&format!("const S = {set}"), "S");
        assert_eq!(result.unwrap_err(), (constant.into(), 6), "{set}");
    }
    // Of any size, only the range tells it from all copies.
    let src = "const N = 2\nconst S = {p for p in P if p != P[1]}\nactor P count N:\n\
               \x20   var n: 0..1 = 0\n    action A:\n        n = 1\nvar x: S = any\n\
               expect \"rule\": always x != P[1]\ncheck:\n    N in 2..3\n";
    assert_eq!(report(src).unwrap_err(), (constant.into(), 7));
    let bools = |n: usize| format!("({})", vec!["bool"; n].join(", "));
    assert_eq!(of("", &bools(8)).unwrap(), Verdict::Proved);
    let wide = "induction does not support a tuple with more than 8 parts yet";
    assert_eq!(of("", &bools(9)).unwrap_err(), (wide.into(), 6));
}

/// The solver shortens nested values unless it is told not to.
#[test]
fn examples_with_nested_values() {
    let after = |head: &str, message: &str| {
        let src = format!(
            "{head}\nchannel net: Msg max 1\naction Go:\n    send {message} on net\n\
             expect \"rule\": always net == []\n"
        );
        let Verdict::NotInductive(text) = report(&src).unwrap().rules.remove(0).verdict else {
            panic!()
        };
        let text = text.to_string();
        text.lines().last().unwrap().to_owned()
    };
    let entry = "type Entry = {term: 0..2, op: (0..2, 0..2) or none}\n\
                 type Msg = Append(prev: Entry or none, entry: Entry) | Vote";
    let one = "Entry {term: 2, op: (1, 2)}";
    assert_eq!(
        after(entry, &format!("Append(prev: {one}, entry: {one})")),
        "after:  net = [Append(prev: { term: 2, op: (1, 2) }, entry: { term: 2, op: (1, 2) })]"
    );
    assert_eq!(
        after(
            "type Msg = T(t: (0..1, set of 0..1)) | Off",
            "T(t: (1, {0, 1}))"
        ),
        "after:  net = [T(t: (1, {0, 1}))]"
    );
    // The solver has the names of variants with `C_` in front.
    assert_eq!(
        after("type Msg = C_a(n: 0..2) | C_b", "C_a(n: 2)"),
        "after:  net = [C_a(n: 2)]"
    );
}

#[test]
fn examples_with_long_lists() {
    let example = |head: &str, line: &str, rule: &str| {
        let src = format!("{head}\naction Go:\n    {line}\nexpect \"rule\": always {rule}\n");
        let verdict = report(&src).unwrap().rules.remove(0).verdict;
        let Verdict::NotInductive(text) = verdict else {
            panic!("{verdict:?}")
        };
        text.to_string()
    };
    let zeros = |n: usize| vec!["0"; n].join(", ");
    let grows = |n: usize| {
        let rule = format!("len(l) <= {n}");
        example("channel l: 0..0 max 80", "send 0 on l", &rule)
    };
    let step = |before: String, after: String| {
        format!("before: l = {before}\nstep:   Go\nafter:  {after}")
    };
    for n in [15, 16] {
        let after = format!("l = [{}, 0]", zeros(n));
        assert_eq!(grows(n), step(format!("[{}]", zeros(n)), after));
    }
    let after = format!("l = [{}, …, 0] with 18 items", zeros(16));
    assert_eq!(grows(17), step(format!("[{}]", zeros(17)), after));
    let before = format!("[{}, …, 0] with 64 items", zeros(16));
    let after = format!("l = [{}, …] with 65 items", zeros(16));
    assert_eq!(grows(64), step(before, after));
    // A change where nothing is shown.
    let hidden = |at: usize| {
        let rule = format!("(len(l) != 70 or ((all i in l: i == 0) and l[{at}] == 0))");
        let head = "var l: list of 0..9 max 80 = []";
        example(head, &format!("l[{at}] = 3"), &rule)
    };
    let shown = format!("[{}, …] with 70 items", zeros(16));
    assert_eq!(hidden(20), step(shown.clone(), format!("l = {shown}")));
    let unseen = "nothing that is shown here changes";
    assert_eq!(hidden(66), step(shown, unseen.into()));
}

#[test]
fn examples_with_sets_and_maps_inside() {
    let after = |head: &str, value: &str| {
        let src = format!(
            "{head}\nvar x: T or none = none\naction Go:\n    x = {value}\n\
             expect \"rule\": always x == none\n"
        );
        let Verdict::NotInductive(text) = report(&src).unwrap().rules.remove(0).verdict else {
            panic!()
        };
        let text = text.to_string();
        text.lines().last().unwrap().replace("after:  x = ", "")
    };
    let name = "type Name = ann | bob\ntype M = Req(n: 0..2, who: Name) | Off";
    let of = |ty: &str, value: &str| after(&format!("{name}\ntype T = {ty}"), value);
    assert_eq!(
        of("map Name to 0..3", "{ann: 1, bob: 2}"),
        "after:  x[ann] = 1, x[bob] = 2"
    );
    assert_eq!(
        of(
            "(0..1, map Name to set of 0..1)",
            "(1, {ann: {}, bob: {1}})"
        ),
        "(1, {ann: {}, bob: {1}})"
    );
    assert_eq!(
        of("set of M", "{Off, Req(n: 2, who: bob)}"),
        "{Req(n: 2, who: bob), Off}"
    );
    assert_eq!(of("set of M", "{}"), "{}");
    assert_eq!(of("set of 0..99", "{7, 70}"), "{7, 70}");
    assert_eq!(of("set of 0..99", "0..70"), "(not shown)");
    let large = |ty: &str, value: &str| {
        let value = format!("(map i in 0..99: {value})");
        of(&format!("map 0..99 to {ty}"), &value)
    };
    assert_eq!(large("0..2", "1 if i == 7 else 0"), "{7: 1, others: 0}");
    let list = "list of 0..3 max 20";
    assert_eq!(
        large(list, "([1, 2] if i == 7 else [])"),
        "{7: [1, 2], others: []}"
    );
    assert_eq!(large(list, "[2, 2, 1]"), "{others: [2, 2, 1]}");
}

/// The solver answers with a formula, or not at all, unless a constant stands
/// for a term that goes through values.
#[test]
fn examples_with_values_from_a_search() {
    let last = |src: &str| {
        let Verdict::NotInductive(text) = report(src).unwrap().rules.remove(0).verdict else {
            panic!()
        };
        let text = text.to_string();
        text.split_once("after:  ").unwrap().1.to_owned()
    };
    let list =
        "var w: 0..3 = 1\nvar b: bool = false\nvar l: list of 0..3 max 2 = [1]\naction Go:\n";
    assert_eq!(
        last(&format!(
            "{list}    b = w in l\nexpect \"rule\": always not b\n"
        )),
        "b = true"
    );
    let names = "const Names = {ana, ben}\nvar s: set of P = {}\nvar w: P = P[ana]\n\
                 var l: list of P max 2 = [P[ana]]\nactor P in Names:\n    action Go:\n\
                 \x20       s = {w for y in l}\nexpect \"rule\": always s == {}\n";
    let shown = last(names);
    assert!(
        ["s = {P[ana]}", "s = {P[ben]}"].contains(&&*shown),
        "{shown}"
    );
    // What is not shown may have changed.
    let map = "var m: map 0..99 to 0..2 = map i in 0..99: 0\nvar h: 0..1 = 0\naction Go:\n\
               \x20   m = map i in 0..99: 2 - m[i]\n    h = 1 - h\n\
               expect \"rule\": always m[3] != 2\n";
    let shown = last(map);
    assert!(shown.starts_with("m = (not shown), h = "), "{shown}");
}

#[test]
fn loops_that_end_with_a_match() {
    let of = |cases: &str| {
        let src = format!(
            "type M = A | B\nchannel net: M max 2\nvar x: 0..3 = 0\naction Send:\n    pick m from M\n\
             \x20   send m on net\nactor P:\n    process:\n        loop:\n            receive m from net\n\
             \x20           match m:\n{cases}expect \"rule\": always x <= 2\ncheck:\n    deadlock off\n"
        );
        report(&src).map(|r| r.rules.into_iter().next().unwrap().verdict)
    };
    let case = |name: &str, body: &str| format!("                case {name}:\n{body}");
    let ends = "                    x = 2\n                    then foo\n";
    let goes_on = "                    x = 1\n";
    let why = "induction does not support a `match` in a loop where each case ends a step yet";
    for (cases, covered) in [
        (case("A", goes_on) + &case("B", ends), true),
        (case("A", ends) + &case("B", goes_on), true),
        (case("A", ends) + &case("_", ends), true),
        (case("A", ends) + &case("B", ends), false),
    ] {
        match covered {
            true => assert_eq!(of(&cases).unwrap(), Verdict::Proved, "{cases}"),
            false => assert_eq!(of(&cases).unwrap_err(), (why.into(), 11)),
        }
    }
    let once = "type M = A | B\nvar m: M = any\nvar x: 0..3 = 0\nactor P:\n    process:\n        match m:\n\
                \x20           case A:\n                then a\n            case B:\n                then b\n\
                \x20       x = 1\nexpect \"rule\": always x <= 1\n";
    assert_eq!(names(once, |v| *v == Verdict::Proved)[0], "rule");
}

#[test]
fn examples_with_values_that_depend_on_a_search() {
    let src = "type T = A | B\ntype R = {b: T or none, n: 0..3, l: list of T max 2}\n\
               var seen: list of T max 4 = []\nvar o: T or none = none\n\
               var r: R = R {b: none, n: 0, l: []}\nvar x: 0..3 = 0\nvar z: bool = false\n\
               action Look:\n    when len(seen) == 1 and seen[0] == B and not z\n    z = true\n\
               \x20   x = 2 if B in seen else 1\n    o = A if B in seen else none\n\
               \x20   r = R {b: o, n: x, l: ([A] if B in seen else [])}\nexpect \"rule\": always not z\n";
    let Verdict::NotInductive(text) = report(src).unwrap().rules.remove(0).verdict else {
        panic!()
    };
    let text = text.to_string();
    let after = text.split_once("after:  ").unwrap().1;
    for shown in ["o = A", "r = { b: A, n: 2, l: [A] }", "x = 2", "z = true"] {
        assert!(after.contains(shown), "{after}");
    }
}

/// The solver only knows some facts about a count of a large set, so an
/// example leaves its value out.
#[test]
fn examples_with_large_counts() {
    let last = |src: &str| {
        let Verdict::NotInductive(text) = report(src).unwrap().rules.remove(0).verdict else {
            panic!()
        };
        let text = text.to_string();
        text.split_once("after:  ").unwrap().1.to_owned()
    };
    let head = "var votes: set of 1..100 = {}\nvar won: bool = false\nvar closed: bool = false\n\
                action Close:\n    closed = true\n    won = ";
    for won in [
        "len(votes) > 50",
        "some v in votes: v > 3 and len(votes) > 50",
    ] {
        let src = format!("{head}{won}\nexpect \"rule\": always not closed\n");
        assert_eq!(last(&src), "won = (not shown), closed = true");
    }
    let example = |head: &str, rule: &str| {
        let src = format!(
            "var d: bool = false\naction D:\n    d = true\n{head}:\n    var n: 0..2 = 0\n\
             \x20   action Go:\n        n = 1\nexpect \"rule\": always {rule}\n"
        );
        let verdict = report(&src).unwrap().rules.remove(0).verdict;
        let Verdict::NotInductive(text) = verdict else {
            panic!("{verdict:?}")
        };
        text.to_string()
    };
    let text = example("actor P count 70", "(all p in P: p.n != 1)");
    assert!(text.contains("P[…].n = (not shown)"), "{text}");
    assert!(
        text.ends_with("nothing that is shown here changes"),
        "{text}"
    );
    for (head, shown) in [
        ("actor P count 70 (may crash)", "P[…] crashed = (not shown)"),
        (
            "channel box per P: 0..1 max 1\nactor P count 70",
            "box[P[…]] = (not shown)",
        ),
    ] {
        let text = example(head, "not d");
        assert!(text.contains(shown), "{text}");
        assert!(text.ends_with("after:  d = true"), "{text}");
    }
    let process = "actor P count 70:\n    process:\n        then a\nactor Q";
    let text = example(process, "not d");
    assert!(text.contains("P[…] is at (not shown)"), "{text}");
}

#[test]
fn examples_show_no_copies_of_a_computed_set_that_are_not_there() {
    let src = "type R = {a: 0..3, b: 0..3}\nconst Rank = {1: 2, 2: 1, 3: 1}\n\
               const Pairs = {R {a: 1, b: 2}, R {a: 2, b: 3}}\nchannel box per P: 0..1 max 1\n\
               var sent: bool = false\nactor P in {x for x in 1..3 if Rank[x] < 2}\n\
               actor Q in {x for x in 1..3 if (some r in Pairs: r.a == x and r.b > 2)}:\n\
               \x20   var n: 0..1 = 0\nvar m: map Q to 0..2 = map x in Q: 0\nvar has: set of P = {}\n\
               action Say:\n    broadcast 1 on box\n    has = P\n    sent = true\n\
               expect \"rule\": always not sent and m[Q[2]] == 0 and Q[2].n == 0 and has == {}\n";
    let Verdict::NotInductive(text) = report(src).unwrap().rules.remove(0).verdict else {
        panic!()
    };
    let text = text.to_string();
    assert_eq!(
        text,
        "before: sent = false, m[Q[2]] = 0, has = {}, Q[2].n = 0, box[P[2]] = [], box[P[3]] = []\n\
         step:   Say\nafter:  sent = true, has = {P[2], P[3]}, box[P[2]] = [1], box[P[3]] = [1]"
    );
}

#[test]
fn time_passes_for_every_timer_at_once() {
    let src = "const N = 2\nactor A count N (may crash, restart resetting n):\n    var up: bool = false\n\
               \x20   timer t: -1..3\n    timer u: 0..4\n    var n: 0..9 or none = none\n\
               \x20   action Go:\n        when t == none and not up\n        start t for 2\n\
               \x20       start u for 3\n        n = 5\n        up = true\n\
               \x20   action Late:\n        when t expired\n        t = -1\n        u = none\n\
               check:\n    N in 1..3\n    deadlock off\n\
               expect \"together\": always (all a in A: a.t != none and a.t > 0 implies a.u == a.t + 1)\n\
               expect \"counts\": always (all a in A: a.up or (a.t == none and a.u == none))\n\
               expect \"others stay\": always (all a in A: a.n in {5, none})\n\
               expect \"stops at 0\": always (all a in A: a.t == none or a.t >= 0)\n\
               expect \"by one\": always (all a, b in A: (was a.t == 2 and was b.t == 1 and a.t == 1) \
               implies b.t == 0)\n\
               expect \"goes on\": always (all a in A: (was a.t == 2) implies a.t in {2, none})\n\
               expect \"both stop\": always (all a in A: was a.t != none and a.t == none implies a.u == none)\n\
               expect \"never stops\": always (all a in A: was a.t == 1 implies a.t != none)\n";
    let rules = report(src).unwrap().rules;
    let verdicts: Vec<_> = rules.iter().map(|r| r.verdict == Verdict::Proved).collect();
    assert_eq!(
        verdicts,
        [true, true, true, false, true, false, true, false, true],
        "{rules:?}"
    );
    for (rule, step) in [(5, "time passes"), (7, ".restart")] {
        let Verdict::NotInductive(text) = &rules[rule].verdict else {
            panic!("{rules:?}")
        };
        let text = text.to_string();
        assert!(text.contains(step), "{text}");
    }
}

#[test]
fn a_timer_can_be_started_with_a_time_that_does_not_fit() {
    for (body, why) in [
        ("start t for 4", "`t` leaves its type"),
        ("start t for m", "the value is `none`"),
        ("start t for 3", ""),
    ] {
        let src = format!(
            "var m: 0..3 or none = none\nactor A:\n    timer t: 0..3\n    action Go:\n        {body}\n"
        );
        let rules = report(&src).unwrap().rules;
        match &rules[0].verdict {
            Verdict::Proved => assert_eq!(why, "", "{body}"),
            other => assert!(
                format!("{other:?}").contains(why) && !why.is_empty(),
                "{other:?}"
            ),
        }
    }
}

#[test]
fn time_alone_can_keep_a_model_going() {
    let src = |timer: &str| {
        format!(
            "actor A:\n    timer t: 0..2\n    process:\n        {timer}\n        then wait\n\
             \x20       when t expired\n        then ready\n        when false\n\
             check:\n    deadlock on\nexpect \"waits\": always (A is at wait) implies A.t != none\n\
             expect \"starts\": always (A is at start) implies A.t == none\n\
             expect \"not ready\": never A is at ready\n"
        )
    };
    let report = report(&src("start t for 2").replace("when false", "stop")).unwrap();
    let last = report.rules.last().unwrap();
    assert_eq!(last.verdict, Verdict::Proved, "{:?}", report.rules);
}

/// Whether each rule holds in every state that the types allow.
fn hold(vars: &str, rules: &[(&str, bool)]) {
    let mut src = format!("{vars}var gone: bool = false\naction Go:\n    gone = true\n");
    for (i, (rule, _)) in rules.iter().enumerate() {
        src += &format!("expect \"{i}\": always {rule}\n");
    }
    src += "check:\n    deadlock off\n";
    for (outcome, (rule, holds)) in report(&src).unwrap().rules.iter().zip(rules) {
        assert_eq!(
            outcome.verdict == Verdict::Proved,
            *holds,
            "{rule}: {outcome:?}"
        );
    }
}

#[test]
fn subsets_of_a_set() {
    let vars = "type C = red | green | blue\nvar s: set of 0..2 = any\nvar x: 0..2 = any\n\
                var c: C = any\nvar w: set of 1..7 = any\n";
    hold(
        vars,
        &[
            ("(all q in powerset(s): q subset of s)", true),
            ("(all q in powerset(s): len(q) < len(s))", false),
            ("s in powerset(0..2)", true),
            ("{x} in powerset(s)", false),
            ("(x in s) == ({x} in powerset(s))", true),
            ("{} in powerset(s)", true),
            ("len(powerset(C)) == 8", true),
            ("len(powerset({x, 1})) == 4", false),
            ("(x == 1) == (len(powerset({x, 1})) == 2)", true),
            (
                "(all q in powerset(C) where 2 * len(q) > 3: (all r in powerset(C) where \
              2 * len(r) > 3: q & r != {}))",
                true,
            ),
            ("(some q in powerset({c}): red in q)", false),
            ("(all q in powerset(w): q subset of w)", true),
            ("w in powerset(1..7)", true),
            ("(all q in powerset(1..3): len(q) <= 3)", true),
            (
                "(all q, r in powerset(1..3) where len(q) > 1 and len(r) > 1: q & r != {})",
                true,
            ),
            ("1..7 in powerset(w)", false),
        ],
    );
    for set in ["0..16", "w"] {
        let src = format!(
            "const N = 3\nvar w: set of 0..N = {{}}\ncheck:\n    N in 1..3\n\
             expect \"r\": always {{}} in powerset({set})\n"
        );
        let Verdict::Skipped(why) = report(&src).unwrap().rules.remove(0).verdict else {
            panic!("{set}");
        };
        assert!(why.contains("at most 16 possible members"), "{why}");
    }
}

#[test]
fn lists_that_are_computed() {
    let vars = "var x: 0..2 = any\nvar y: 0..2 = any\nvar l: list of 0..2 max 2 = any\n";
    hold(
        vars,
        &[
            ("[i * 2 for i in {3, 1, 2}] == [2, 4, 6]", true),
            ("[i for i in [3, 1] if i > 2] == [3]", true),
            (
                "[1, 5, y][x] == (1 if x == 0 else 5 if x == 1 else y)",
                true,
            ),
            ("[i + x for i in 1..2] == [x + 1, x + 2]", true),
            ("[x] + [y, 1] == [x, y, 1]", true),
            ("[x] + [y] == [y] + [x]", false),
            ("len([i for i in 1..4 if i != 2] + [0]) == 4", true),
            (
                "(some r in [[(i, k) for k in 0..1] for i in 0..1]: (all c in r: c[0] == 1))",
                true,
            ),
            ("(all r in [[x, 1], [2]]: (some c in r: c > 0))", true),
            ("(all r in [[x], [2]]: (some c in r: c > 0))", false),
            ("(sum i in [x, x, 1]: i) == 2 * x + 1", true),
            ("(count i in [x, x, y]: i == x) >= 2", true),
            ("(count i in [x, x, y]: i == x) == 2", false),
            ("(all i, k in [x, x]: i == k)", true),
            ("(some i in [none, x]: i == none)", true),
            ("(all i in []: false)", true),
        ],
    );
    for (rule, why) in [
        (
            "[i for i in [x, y] if i > 0] != []",
            "a list with a length that depends on the state",
        ),
        (
            "[i for i in l] == l",
            "a list with a length that depends on the state",
        ),
        ("l + [x] != []", "`+` for lists of any size"),
        ("[][x] == 1", "this position"),
        ("[x] + l != []", "`+` for lists of any size"),
        (
            "[i for i in {x, 1}] != []",
            "a list with a length that depends on the state",
        ),
    ] {
        let src = format!("{vars}expect \"r\": always {rule}\n");
        let Verdict::Skipped(found) = report(&src).unwrap().rules.remove(0).verdict else {
            panic!("{rule}");
        };
        assert!(found.contains(why), "{rule}: {found}");
    }
}

#[test]
fn errors_in_computed_lists() {
    let vars = "var x: 0..2 = 0\nvar b: bool = false\n";
    for (value, fails) in [
        ("[1 mod x for i in 1..2] != []", true),
        ("[1 mod x for i in 1..2 if i > 2] != []", false),
        ("[1 mod i for i in 0..2 if i > 0] != []", false),
        ("(some i in [1, 1 mod x]: i == 1)", true),
        ("[1, 2][x] == 1", false),
        ("[1, 2][x + 1] == 1", false),
        ("[1, 2][x + 2] == 1", true),
        ("[1, 2][2] == 1", true),
        ("[1, 2][x - 1] == 1", true),
    ] {
        let src = format!("{vars}action Go:\n    when x == 0\n    b = {value}\n");
        let rules = report(&src).unwrap().rules;
        let verdict = &rules[0].verdict;
        assert_eq!(*verdict != Verdict::Proved, fails, "{value}: {verdict:?}");
    }
}

#[test]
fn main_rules_of_the_benchmark() {
    let models = concat!(env!("CARGO_MANIFEST_DIR"), "/../qedo-checker/bench/models");
    for (model, rule) in [
        ("bank3", "balances stay above the minimum"),
        ("failure_detector3", "suspects are exactly the silent nodes"),
        ("tictactoe", "both cannot win"),
    ] {
        let src = std::fs::read_to_string(format!("{models}/{model}.qed")).unwrap();
        let rules = report(&src).unwrap().rules;
        let found = rules.iter().find(|r| r.name == rule);
        let found = found.unwrap_or_else(|| panic!("{model}: {rules:?}"));
        assert_eq!(found.verdict, Verdict::Proved, "{model}");
    }
}

#[test]
fn a_copy_with_the_key_0_has_not_expired() {
    let src = "actor P in {0, 1}:\n    var o: P or none = any\n    action Go:\n        o = none\n\
               expect \"copy\": always (all p in P: not (p expired))\n\
               expect \"held\": always (all p in P: not (p.o expired))\n\
               expect \"numbers\": always 0 expired and not (1 expired)\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved[..3], ["copy", "held", "numbers"]);
}

#[test]
fn a_timer_can_have_the_numbers_of_a_constant() {
    let src = "const T = {0, 1, 2, -5}\nactor A:\n    timer t: T\n    action Go:\n        \
               start t for 2\nexpect \"t\": always A.t != 1 or was A.t in {1, 2}\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved, ["t", "no step fails", "a step is always possible"]);
}

#[test]
fn a_timer_can_have_the_type_int() {
    let src = "actor A:\n    timer t: int\n    action Go:\n        when t == none\n        \
               start t for 2\nexpect \"t\": always A.t in {none, 0, 1, 2}\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved[..2], ["t", "no step fails"]);
}

#[test]
fn rules_about_many_pairs() {
    // Every pair relies on two values that are not `none`.
    let rule = "(all i, j in 0..20 where b[i] != none and b[j] != none: b[i] + b[j] <= 2)";
    let src = format!(
        "var b: map 0..20 to (0..3 or none) = map i in 0..20: 0\naction Go(i: 0..20):\n    \
         when {rule}\n    b[i] = 1\nexpect \"sorted\": always {rule}\n"
    );
    let proved = names(&src, |v| *v == Verdict::Proved);
    assert_eq!(proved[..2], ["sorted", "no step fails"]);
}

#[test]
fn many_subsets_that_may_be_there() {
    let vars = "type C = a | b | c | d | e\nvar s: set of C = any\nvar x: 0..1 = any\n\
                var ss: set of (set of C) = any\n";
    hold(
        vars,
        &[
            (
                "(all q in (powerset(s) if x == 0 else {s}): q subset of s)",
                true,
            ),
            ("powerset(s) in {powerset(s)}", true),
            ("(powerset(s) - (ss - powerset(s))) == powerset(s)", true),
        ],
    );
    let src = "type C = a | b | c | d | e\nvar s: set of C = {}\nvar ss: set of (set of C) = {}\n\
               action Add(v: C):\n    s = with(s, v)\naction All:\n    ss = powerset(s)\n\
               action Less:\n    ss = ss - powerset(s)\naction More:\n    ss = ss | powerset(s)\n\
               expect \"r\": always (all q in ss: q subset of C)\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved[0], "r");
}

#[test]
fn a_timer_type_with_a_number_that_is_not_known() {
    for set in ["{0, 1, N}", "{0, 1, N + 1}", "{N, N - 1, 0}"] {
        let src = format!(
            "const N = 3\nconst T = {set}\nactor A:\n    var g: bool = false\n    timer t: T\n\
             \x20   action Go:\n        start t for N\n    action Late:\n        \
             when t == N - 1\n        g = true\nassume N >= 3\nexpect \"never\": never A.g\n\
             check:\n    N in 3..4\n"
        );
        match report(&src) {
            Err((why, _)) => assert!(why.contains("count down to 0"), "{why}"),
            Ok(report) => {
                let verdict = &report.rules[0].verdict;
                assert!(matches!(verdict, Verdict::Skipped(_)), "{set}: {verdict:?}");
            }
        }
    }
}

#[test]
fn sets_that_would_double_in_length() {
    let src = "var x: 0..9 = 0\nvar s: set of 0..99 = {}\naction Set(k: 0..9):\n    x = k\n\
               \x20   s = {(x + i if i mod 2 == 1 else i) for i in 0..50 if i mod 2 == 1 or i > x}\n\
               action More:\n    s = s | {(x + i if i mod 2 == 1 else i) for i in 0..50 if i mod 2 == 1 or i > x}\n\
               expect \"r\": always x >= 0\n";
    assert_eq!(report(src).unwrap().rules[0].verdict, Verdict::Proved);
    let src = "type C = a | b | c | d | e | f | g | h\ntype P = (0..4, C)\nvar x: 0..4 = 0\n\
               var s: set of P = {}\nvar t: set of P = {}\nvar u: set of P = {}\n\
               var v: set of P = {}\nvar w: set of P = {}\naction Go(k: P):\n    s = with(s, k)\n\
               expect \"r\": always (s - (t - (u - (v - w)))) subset of s\n";
    assert_eq!(report(src).unwrap().rules[0].verdict, Verdict::Proved);
}

#[test]
fn sets_of_copies_that_are_written_twice() {
    // 1 and 3 stand for the same copy, and 3 is not always there.
    for sweep in ["", "    K in 1..3\n"] {
        let src = format!(
            "const K = 2\nassume K >= 1\nvar s: set of W = {{}}\nvar bad: bool = false\n\
             actor W in {{i mod 2 for i in 1..3 if i <= K}}:\n    action Add:\n        \
             s = s | {{me}}\naction Look:\n    when W[1] in s\n    bad = true\n\
             expect \"r\": always not bad\ncheck:\n    deadlock off\n{sweep}"
        );
        let rules = report(&src).unwrap().rules;
        assert!(
            matches!(rules[0].verdict, Verdict::NotInductive(_)),
            "{rules:?}"
        );
        assert_eq!(rules[1].verdict, Verdict::Proved, "{rules:?}");
    }
}

#[test]
fn a_set_that_changes_several_times_in_one_step() {
    let src = "var s: set of 0..15 = {}\naction Go(i: 0..15):\n    s = s | {i}\n    \
               s = s - {(i + 1) mod 16}\n    s = s | {i}\nexpect \"r\": always len(s) >= 0\n";
    let proved = names(src, |v| *v == Verdict::Proved);
    assert_eq!(proved[..2], ["r", "no step fails"]);
}

#[test]
fn a_deadlock_question_without_and_with_lists() {
    // A solver that settles the question about deadlocks only in one form.
    let deadlock = |src: &str, lists: Option<bool>| {
        let mut asked = vec![];
        let mut first = true;
        let mut ask = |scripts: &[String]| {
            let answer = |script: &String| {
                // Only this question says that there is no choice to make.
                if !script.contains("(not (exists ") {
                    return Answer::Unsat;
                }
                let listed = script.contains("(store ((as const");
                asked.push(listed);
                match lists == Some(listed) {
                    true => Answer::Unsat,
                    false => Answer::Unknown("the solver found no answer".into()),
                }
            };
            // The first question is whether the model can start.
            let first = std::mem::take(&mut first);
            Ok(match first {
                true => vec![Answer::Sat(String::new()); scripts.len()],
                false => scripts.iter().map(answer).collect(),
            })
        };
        let parsed = qedo_core::parse(src);
        let report = prove(src, &parsed.model, at_most(0), &mut ask, &mut |_, _| true);
        let rules = report.unwrap().unwrap().rules;
        (rules.last().unwrap().verdict == Verdict::Proved, asked)
    };
    let sets = "var s: set of 1..3 = {}\naction Go(i: 1..3):\n    s = s | {i}\n";
    assert_eq!(deadlock(sets, Some(false)), (true, vec![false]));
    assert_eq!(deadlock(sets, Some(true)), (true, vec![false, true]));
    // The last two questions look for an example.
    let all = vec![false, true, false, true];
    assert_eq!(deadlock(sets, None), (false, all));
    // Without sets there is one form only.
    let none = "var n: 0..3 = 0\naction Go(i: 1..3):\n    n = i\n";
    assert_eq!(deadlock(none, None), (false, vec![false, false]));
}

#[test]
fn only_a_question_without_an_answer_is_asked_with_lists() {
    let src = "var s: set of 1..3 = {}\naction Add(i: 1..3):\n    s = s | {i}\n\
               action Clear:\n    s = s - {1}\nexpect \"r\": always len(s) <= 3\n\
               check:\n    deadlock off\n";
    let run = |helps: bool| {
        let mut asked = vec![];
        let mut first = true;
        let mut ask = |scripts: &[String]| {
            let answer = |script: &String| {
                let listed = script.contains("(store ((as const");
                let add = script.contains("pick!");
                asked.push((add, listed));
                match add && !(listed && helps) {
                    true => Answer::Unknown("the solver found no answer".into()),
                    false => Answer::Unsat,
                }
            };
            let first = std::mem::take(&mut first);
            Ok(match first {
                true => vec![Answer::Sat(String::new()); scripts.len()],
                false => scripts.iter().map(answer).collect(),
            })
        };
        let parsed = qedo_core::parse(src);
        let report = prove(src, &parsed.model, at_most(0), &mut ask, &mut |_, _| true);
        let rules = report.unwrap().unwrap().rules;
        let proved: Vec<_> = rules.iter().map(|r| r.verdict == Verdict::Proved).collect();
        (proved, asked)
    };
    let (proved, asked) = run(true);
    assert_eq!(proved, [true, true]);
    // Each question about `Add` in both forms, and none about `Clear` in the
    // second.
    let count = |what| asked.iter().filter(|a| **a == what).count();
    assert!(count((true, false)) > 0 && count((false, false)) > 0);
    assert_eq!(count((true, true)), count((true, false)));
    assert_eq!(count((false, true)), 0);
    // The search for an example leaves `Clear` out too.
    let (none, more) = run(false);
    assert_eq!(none, [false, false]);
    let clear = |asked: &[(bool, bool)]| asked.iter().filter(|a| !a.0).count();
    assert!(more.len() > asked.len());
    assert_eq!(clear(&more), clear(&asked));
}

#[test]
fn a_process_that_never_ends_is_never_done() {
    // `B` waits forever, so with `A` done, no step would be possible.
    let model = |body: &str| {
        let body = body.replace('\n', "\n        ");
        format!(
            "var n: 0..3 = 0\nactor A:\n    process:\n        {body}\n\
             actor B:\n    process:\n        when n > 3\n        n = 0\n"
        )
    };
    let never = [
        "if n <= 3:\n    loop:\n        n = (n + 1) mod 3\n        then\nelse:\n    fail \"x\"",
        "loop:\n    n = (n + 1) mod 3\n    then",
        "n = 1\nthen\nloop:\n    if n == 0:\n        n = 1\n    else:\n        n = 0\n    then",
        "loop:\n    match n:\n        case 0:\n            n = 1\n        case x:\n            n = 0\n    then\n    \
         for i in 1..2:\n        n = i\n    then",
    ];
    let ends = [
        "loop:\n    for i in 1..2:\n        stop\n    then",
        "loop:\n    for i in 1..2:\n        for k in 0..1:\n            if n == i + k:\n                stop\n    n = (n + 1) mod 3\n    then",
        "n = 1",
        "n = 1\nthen\nn = 2",
        "loop:\n    if n == 2:\n        stop\n    n = (n + 1) mod 3\n    then",
        "loop:\n    if n < 2:\n        n = n + 1\n    else:\n        stop\n    then",
        "loop:\n    match n:\n        case 0:\n            n = 1\n        case x:\n            stop\n    then",
        "loop:\n    n = 1\n    then\n    match n:\n        case 0:\n            stop\n        case x:\n            n = 0\n    then",
    ];
    for (bodies, forever) in [(&never[..], true), (&ends[..], false)] {
        for body in bodies {
            let src = model(body);
            let rules = report(&src).unwrap().rules;
            let last = rules.last().unwrap();
            assert_eq!(last.name, "a step is always possible");
            assert_eq!(last.verdict == Verdict::Proved, forever, "{src}\n{rules:?}");
        }
    }
}

#[test]
fn sizes_that_the_check_names() {
    let src = "const A = 4\nconst N = 5\nassume N >= A\nassume A > 3\nvar n: 0..9 = 0\n\
               action Go:\n    when n < 9\n    n = n + 1\nexpect \"r\": always n < N\n\
               check:\n    N in 5..6\n    A in {4}\n    deadlock off\n";
    let sizes = |n: i64, a: i64| [("N".to_owned(), n), ("A".to_owned(), a)].into();
    let run = |named| {
        let mut asked = vec![];
        let mut ask = |scripts: &[String]| {
            asked.push(scripts.len());
            z3().ask(scripts)
        };
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let ast = parsed.model;
        let report = prove(
            src,
            &ast,
            Limits {
                named,
                ..at_most(1)
            },
            &mut ask,
            &mut |_, _| true,
        )
        .unwrap();
        (report.map(|r| r.rules[0].verdict.clone()), asked)
    };
    // At 0 and 1 alone, the assumptions leave no state.
    let (none, asked) = run(vec![]);
    let why = "the model has no initial state at a small size".to_owned();
    assert_eq!((none, asked), (Err((why.clone(), 1)), vec![4, 0]));
    // The second is a small size, the third names no `A`, one is there twice,
    // and `assume` leaves out the last.
    let part = [("N".to_owned(), 7)].into();
    let named = vec![
        sizes(6, 4),
        sizes(1, 1),
        part,
        sizes(5, 4),
        sizes(5, 4),
        sizes(3, 4),
    ];
    let (found, asked) = run(named);
    assert_eq!(asked[..2], [4, 2]);
    let Ok(Verdict::NotInductive(example)) = found else {
        panic!("{found:?}");
    };
    let example = example.to_string();
    assert!(example.starts_with("with A = 4, N = 5\n"), "{example}");
    // The smallest eight that `assume` allows, whatever the order and however
    // many it leaves out.
    let many = |range: std::ops::Range<i64>| range.rev().map(|n| sizes(n, 4)).collect();
    assert_eq!(run(many(-20..30)).1[..2], [4, 8]);
    // Up to 12.
    assert_eq!(run(many(11..30)).1[..2], [4, 2]);
    let negative = vec![
        sizes(9, 4),
        sizes(-3, 4),
        sizes(8, i64::MAX),
        sizes(8, 4),
        sizes(13, 4),
    ];
    let Ok(Verdict::NotInductive(example)) = run(negative).0 else {
        panic!("no example");
    };
    let example = example.to_string();
    assert!(example.starts_with("with A = 4, N = 8\n"), "{example}");
}

#[test]
fn an_example_at_the_second_named_size() {
    let src = "const N = 5\nvar n: 0..9 = 0\naction Go:\n    when n < 9\n    n = n + 1\n\
               expect \"r\": always n < 9 or N < 8\ncheck:\n    N in 5..8\n    deadlock off\n";
    let ast = qedo_core::parse(src).model;
    let named = [5, 8].map(|n| [("N".to_owned(), n)].into()).to_vec();
    let mut ask = |scripts: &[String]| z3().ask(scripts);
    let report = prove(
        src,
        &ast,
        Limits {
            named,
            ..at_most(1)
        },
        &mut ask,
        &mut |_, _| true,
    )
    .unwrap();
    let verdict = &report.unwrap().rules[0].verdict;
    let Verdict::NotInductive(example) = verdict else {
        panic!("{verdict:?}");
    };
    let example = example.to_string();
    assert!(example.starts_with("with N = 8\n"), "{example}");
}

#[test]
fn when_the_search_at_named_sizes_ends() {
    let src = "const N = 2\nvar a: map 1..N to 0..5 = {i: 0 for i in 1..N}\n\
               action Go(i: 1..N):\n    when a[i] < 5\n    a[i] = a[i] + 1\n\
               expect \"x\": always (sum i in 1..N: a[i]) <= 5 * N\n\
               check:\n    N in 2..3\n    deadlock off\n";
    let run = |sizes: &[i64], tell: bool, writing: Duration| {
        let mut asked = 0;
        let mut first = true;
        let mut ask = |scripts: &[String]| {
            asked += scripts.len();
            Ok(scripts
                .iter()
                .map(|script| match std::mem::take(&mut first) {
                    true => Answer::Sat(String::new()),
                    // An example has values to show.
                    false if tell && script.contains("(get-value") => Answer::Unsat,
                    false => Answer::Unknown("no idea".into()),
                })
                .collect())
        };
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let named = sizes.iter().map(|n| [("N".to_owned(), *n)].into());
        let named = named.collect();
        let limits = Limits {
            size: 0,
            named,
            writing,
            ..Limits::default()
        };
        let rules = prove(src, &parsed.model, limits, &mut ask, &mut |_, _| true).unwrap();
        (rules.unwrap().rules[0].verdict.clone(), asked)
    };
    let long = Duration::MAX;
    let (_, one) = run(&[2], false, long);
    let (verdict, two) = run(&[2, 3], false, long);
    assert_eq!(one, two);
    assert_eq!(verdict, Verdict::Unknown("no idea".into()));
    let one = run(&[2], true, long).1;
    assert!(run(&[2, 3], true, long).1 > one);
    // Writing the questions at the small size has taken more than no time.
    let none = run(&[], true, long).1;
    assert!(none < one);
    assert_eq!(run(&[2, 3], true, Duration::ZERO).1, none);
}

#[test]
fn choosing_among_named_sizes_ends() {
    let src = "const N = 5\nvar n: 0..9 = 0\naction Go:\n    n = n\nassume N > 4\n\
               expect \"r\": always n < N\ncheck:\n    N in 4..5\n    deadlock off\n";
    let ast = qedo_core::parse(src).model;
    let run = |sizes: &[i64], writing| {
        let named = sizes.iter().map(|n| [("N".to_owned(), *n)].into());
        let named = named.collect();
        let limits = Limits {
            size: 3,
            named,
            writing,
            ..Limits::default()
        };
        let mut ask = |scripts: &[String]| z3().ask(scripts);
        prove(src, &ast, limits, &mut ask, &mut |_, _| true).unwrap()
    };
    let report = run(&[4, 5], Duration::MAX).unwrap();
    assert_eq!(report.rules[0].verdict, Verdict::Proved);
    // Finding out that 4 is excluded has taken more than no time. The other one
    // may have an initial state.
    assert!(run(&[4, 5], Duration::ZERO).is_ok());
    let (why, _) = run(&[4], Duration::ZERO).unwrap_err();
    assert_eq!(why, "the model has no initial state at a small size");
}

#[test]
fn why_there_is_no_example() {
    let src = "const N = 5\nvar n: 0..9 = 0\naction Go:\n    when n < 9\n    n = n + 1\n\
               expect \"r\": always n < 5 or N < 9\ncheck:\n    N in 1..5\n    deadlock off\n";
    let ast = qedo_core::parse(src).model;
    let run = |named: &[i64], writing| {
        let named = named.iter().map(|n| [("N".to_owned(), *n)].into());
        let limits = Limits {
            named: named.collect(),
            writing,
            ..Limits::default()
        };
        let report = prove(
            src,
            &ast,
            limits,
            &mut |scripts| z3().ask(scripts),
            &mut |_, _| true,
        );
        report.unwrap().unwrap().rules[0].verdict.clone()
    };
    let unknown = |why: &str| Verdict::Unknown(format!("it may fail, but {why}"));
    let none = unknown("no example at a small size does");
    assert!(matches!(
        run(&[10], Duration::MAX),
        Verdict::NotInductive(_)
    ));
    assert_eq!(run(&[4, 5], Duration::MAX), none);
    // There is no time for the sizes that are named, if there are any.
    let no_answer = unknown("the search for an example has no answer at some sizes");
    assert_eq!(run(&[10], Duration::ZERO), no_answer);
    assert_eq!(run(&[], Duration::ZERO), none);
}

#[test]
fn a_rule_that_may_fail_at_the_start() {
    // It does at the start of a size below 0, so no step is looked at, where it
    // fails at each size.
    let src = "const N = 5\nvar z: 0..9 = 0\naction Go:\n    when z < 9\n    z = z + 1\n\
               expect \"r\": always z <= N\ncheck:\n    N in 5..7\n    deadlock off\n";
    let ast = qedo_core::parse(src).model;
    let limits = Limits::default();
    let report = prove(
        src,
        &ast,
        limits,
        &mut |scripts| z3().ask(scripts),
        &mut |_, _| true,
    );
    let why = "it may fail at the start, but no example at a small size does";
    let rules = report.unwrap().unwrap().rules;
    assert_eq!(rules[0].verdict, Verdict::Unknown(why.into()));
}

#[test]
fn a_named_size_without_a_question() {
    let run = |rule: &str, size: i64| {
        let src = format!(
            "const N = 5\nvar n: 0..9 = 0\naction Go:\n    when n < 9\n    n = n + 1\n\
             expect \"r\": always {rule}\ncheck:\n    N in 5..6\n    deadlock off\n"
        );
        let ast = qedo_core::parse(&src).model;
        let limits = Limits {
            named: vec![[("N".to_owned(), size)].into()],
            ..Limits::default()
        };
        let report = prove(
            &src,
            &ast,
            limits,
            &mut |scripts| z3().ask(scripts),
            &mut |_, _| true,
        );
        report.unwrap().unwrap().rules[0].verdict.clone()
    };
    let unknown = |why: &str| Verdict::Unknown(why.into());
    // A count over more members than are listed.
    let inexact = run("(count k in 1..N * 20: k mod 7 < n) < 80", 5);
    let why = "it can fail for some counts of a large set, perhaps not for its real count";
    assert_eq!(inexact, unknown(why));
    // Without the quantifiers this has 6 to the power of 7 parts.
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let each: String = names.map(|x| format!("all {x} in 1..N: ")).concat();
    let sum = names.map(|x| format!("n * {x}")).join(" + ");
    let long = run(&format!("n < 9 or N < 6 or ({each}{sum} < 5)"), 6);
    let why = "it may fail, but the search for an example has no answer at some sizes";
    assert_eq!(long, unknown(why));
}

#[test]
fn a_size_that_is_too_much_to_write_out() {
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let each: String = names.map(|x| format!("all {x} in 1..N: ")).concat();
    let sum = names.map(|x| format!("z * {x}")).join(" + ");
    let src = format!(
        "const N = 5\nconst M = 4\nvar n: 0..9 = 0\nvar z: 0..9 = 0\naction Go:\n    \
         when n < 9\n    n = n + 1\nexpect \"r\": always n < 9 or (M < 4 and N < 6) or \
         (N == 6 and (z == 0 or ({each}{sum} < 5)))\n\
         check:\n    N in 4..6\n    M in 0..4\n    deadlock off\n"
    );
    let ast = qedo_core::parse(&src).model;
    let size = |n, m| [("N".to_owned(), n), ("M".to_owned(), m)].into();
    let limits = Limits {
        named: vec![size(6, 0), size(4, 4)],
        writing: Duration::MAX,
        ..Limits::default()
    };
    let report = prove(
        &src,
        &ast,
        limits,
        &mut |scripts| z3().ask(scripts),
        &mut |_, _| true,
    );
    let verdict = &report.unwrap().unwrap().rules[0].verdict;
    // The size after it has an example.
    let Verdict::NotInductive(shown) = verdict else {
        panic!("{verdict:?}");
    };
    assert!(shown.to_string().contains("M = 4, N = 4"), "{shown}");
}

#[test]
fn a_count_is_not_to_blame_without_an_answer() {
    let src = "const N = 5\nvar n: 0..9 = 0\naction Go:\n    when n < 9\n    n = n + 1\n\
               expect \"r\": always (count k in 1..N * 20: k mod 7 < n) < 80\n\
               check:\n    N in 5..6\n    deadlock off\n";
    let ast = qedo_core::parse(src).model;
    let limits = Limits {
        named: vec![[("N".to_owned(), 5)].into()],
        ..Limits::default()
    };
    // Whether the rule can fail at all is not known.
    let mut ask = |scripts: &[String]| {
        let answers = scripts.iter().zip(z3().ask(scripts)?);
        let answers = answers.map(|(script, answer)| match answer {
            Answer::Sat(_) if !script.contains("(get-value") => Answer::Unknown("why".into()),
            answer => answer,
        });
        Ok(answers.collect())
    };
    let report = prove(src, &ast, limits, &mut ask, &mut |_, _| true)
        .unwrap()
        .unwrap();
    assert_eq!(report.rules[0].verdict, Verdict::Unknown("why".into()));
}

#[test]
fn a_start_at_a_size_that_is_left_out() {
    // Only the ninth size has an initial state.
    let run = |sizes: std::ops::RangeInclusive<i64>| {
        let src = "const N = 5\nvar n: 0..20 = 0\nassume n + N > 11 or n > 0\naction Go:\n    \
                   when n < 5\n    n = n + 1\nexpect \"r\": always n < 6\n\
                   check:\n    N in 4..12\n    deadlock off\n";
        let ast = qedo_core::parse(src).model;
        let limits = Limits {
            named: sizes.map(|n| [("N".to_owned(), n)].into()).collect(),
            ..Limits::default()
        };
        let report = prove(
            src,
            &ast,
            limits,
            &mut |scripts| z3().ask(scripts),
            &mut |_, _| true,
        );
        report
            .unwrap()
            .map(|report| report.rules[0].verdict.clone())
    };
    assert_eq!(run(4..=12), Ok(Verdict::Proved));
    assert_eq!(run(5..=12), Ok(Verdict::Proved));
    assert_eq!(run(13..=13), Ok(Verdict::Proved));
    let (why, _) = run(4..=11).unwrap_err();
    assert_eq!(why, "the model has no initial state at a small size");
}

#[test]
fn no_more_than_a_hundred_sizes() {
    let run = |least: i64| {
        let src = "const N = 5\nconst M = 5\nassume N + M == 24\nvar n: 0..9 = 0\naction Go:\n    \
                   when n < 9\n    n = n + 1\nexpect \"r\": always n < 9\n\
                   check:\n    N in 4..12\n    M in 4..12\n    deadlock off\n";
        let ast = qedo_core::parse(src).model;
        let size = |n, m| [("N".to_owned(), n), ("M".to_owned(), m)].into();
        let sizes = (least..=12).flat_map(|n| (0..=12).map(move |m| size(n, m)));
        let limits = Limits {
            named: sizes.collect(),
            writing: Duration::MAX,
            ..Limits::default()
        };
        let report = prove(
            src,
            &ast,
            limits,
            &mut |scripts| z3().ask(scripts),
            &mut |_, _| true,
        );
        report.unwrap().unwrap().rules[0].verdict.clone()
    };
    // Only the largest one is allowed.
    assert!(matches!(run(6), Verdict::NotInductive(_)));
    let none = "it may fail, but no example at a small size does";
    assert_eq!(run(4), Verdict::Unknown(none.into()));
}

#[test]
fn questions_that_are_too_long() {
    // More members make the second question longer.
    let src = "var n: 0..9 = 0\naction Go:\n    when n < 9\n    n = n + 1\n\
               expect \"a\": always n < 9\nexpect \"b\": always n < 9 or n in {0, 1, 2, 3, 4}\n";
    let ast = qedo_core::parse(src).model;
    let run = |text| {
        let mut lens = vec![];
        let limits = Limits { text, ..at_most(1) };
        let mut ask = |scripts: &[String]| {
            let shown = scripts.iter().filter(|s| s.contains("(get-value"));
            lens.extend(shown.map(|script| script.len()));
            z3().ask(scripts)
        };
        let rules = prove(src, &ast, limits, &mut ask, &mut |_, _| true)
            .unwrap()
            .unwrap()
            .rules;
        let found = |i: usize| matches!(rules[i].verdict, Verdict::NotInductive(_));
        ((found(0), found(1)), lens, rules[1].verdict.clone())
    };
    let (found, lens, _) = run(usize::MAX);
    assert_eq!(found, (true, true));
    let (short, long) = (*lens.iter().min().unwrap(), *lens.iter().max().unwrap());
    assert!(short < long);
    assert_eq!(run(long).0, (true, true));
    let (found, lens, long_one) = run(long - 1);
    assert_eq!(found, (true, false));
    assert!(lens.iter().all(|len| *len < long));
    let why = "it may fail, but the search for an example has no answer at some sizes";
    assert_eq!(long_one, Verdict::Unknown(why.into()));
    // The questions about a start have the same limit.
    let (found, lens, _) = run(0);
    assert_eq!((found, lens), ((false, false), vec![]));
}

#[test]
fn a_start_that_is_not_confirmed() {
    let src = "const N = 1\nvar x: 0..9 = any\naction A:\n    x = x\n\
               expect \"low\": always x < N\nexpect \"high\": always x > N\n\
               check:\n    N in 1..3\n";
    let parsed = qedo_core::parse(src);
    let run = |real: &dyn Fn(&str, &Example) -> bool| {
        let mut seen = vec![];
        let mut confirm = |rule: Named, example: &Example| {
            let rule = rule.name;
            seen.push((rule.to_owned(), example.sizes["N"]));
            real(rule, example)
        };
        let mut ask = |scripts: &[String]| z3().ask(scripts);
        let report = prove(src, &parsed.model, at_most(2), &mut ask, &mut confirm);
        let rules = report.unwrap().unwrap().rules;
        (rules[0].verdict.clone(), rules[1].verdict.clone(), seen)
    };
    let (low, high, seen) = run(&|rule, example| rule == "low" && example.sizes["N"] == 1);
    assert!(
        matches!(&low, Verdict::Broken(e) if e.sizes["N"] == 1),
        "{low:?}"
    );
    let why = "the checker does not confirm the example that was found";
    assert_eq!(high, Verdict::Unknown(why.into()));
    // The search goes on until one is real.
    let of = |rule: &str| {
        let seen = seen.iter().filter(|(name, _)| name == rule);
        seen.map(|(_, n)| *n).collect::<Vec<_>>()
    };
    assert_eq!(of("low"), [0, 1]);
    assert_eq!(of("high"), [0, 1, 2]);
}

/// The verdicts if each rule may use all others, without some of them and with
/// some that count as proved.
fn together(src: &str, without: &[&str], proved: &[&str]) -> String {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}\n{src}", parsed.diagnostics);
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let limits = Limits {
        together: Some(Together {
            without: names(without),
            proved: names(proved),
        }),
        ..Limits::default()
    };
    let mut ask = |scripts: &[String]| z3().ask(scripts);
    let report = prove(src, &parsed.model, limits, &mut ask, &mut |_, _| true);
    let text = verdicts(&report.unwrap());
    text.lines().skip(1).collect::<Vec<_>>().join("\n")
}

#[test]
fn rules_that_are_proved_together() {
    let model = "var b: 0..3 = 0\nvar c: 0..3 = 0\nvar d: 0..3 = 0\n\
                 action Copy:\n    b = c\naction Next:\n    c = d\n\
                 action Break:\n    d = min(d + 1, 3)\n";
    let rule = |name: &str, rule: &str| format!("expect \"{name}\": {rule}\n");
    let (b, c) = (rule("b", "always b == 0"), rule("c", "always c == 0"));
    let d = rule("d", "always d == 0");
    let src = format!("{model}{b}{c}{d}");
    // Without this, one that is not proved takes the others with it.
    let alone = verdicts(&report(&src));
    assert!(alone.contains("b: not proved\nc: not proved\nd: not proved\n"));
    let get = |without: &[&str], proved: &[&str]| together(&src, without, proved);
    assert_eq!(get(&[], &[]), "b: proved\nc: proved\nd: not proved");
    assert_eq!(get(&[], &["d"]), "b: proved\nc: proved\nd: proved");
    assert_eq!(
        get(&["d"], &[]),
        "b: proved\nc: not proved\nd: skipped: it is left out"
    );
    // The others may use one that is not true at the start, where it fails.
    let src = format!("{src}{}", rule("e", "always d >= 1"));
    let want = "b: proved\nc: proved\nd: proved\ne: broken";
    assert_eq!(together(&src, &[], &[]), want);
    // A rule about the start says nothing about later states.
    let src = format!("{model}{c}{}", rule("s", "d == 0"));
    for proved in [&[][..], &["s"]] {
        let got = together(&src, &[], proved);
        assert_eq!(got, "c: not proved\ns: proved");
    }
    // Rules about two states.
    let (up, same) = (rule("up", "always d <= was d"), rule("same", "conserved b"));
    let src = format!("{model}{b}{c}{up}{same}");
    let want = "b: proved\nc: not proved\nup: not proved\nsame: proved";
    assert_eq!(together(&src, &[], &[]), want);
    let want = "b: proved\nc: not proved\nup: proved\nsame: proved";
    assert_eq!(together(&src, &[], &["up", "same"]), want);
    // One that is left out is not proved, whatever else is said of it. Names stand
    // for all rules that have them, and monitors are never covered.
    let monitor = "monitor \"m\":\n    var n: 0..1 = 0\n    on Copy:\n        n = 1\n";
    let src = format!("{model}{b}{c}{d}{}{monitor}", rule("d", "always d < 3"));
    let skipped = "d: skipped: it is left out";
    let end = "m: skipped: a proof by induction does not cover monitors";
    let want = format!("b: proved\nc: not proved\n{skipped}\n{skipped}\n{end}");
    assert_eq!(together(&src, &["d"], &["d"]), want);
}

/// The solver is not asked about steps for a rule that is too long after one, so
/// the others must not use it.
#[test]
fn a_rule_that_is_too_long_after_a_step_helps_no_other() {
    let src = "type M = Data(n: 0..3) | Ack(k: 0..1)\nchannel net: M max 16\n\
               var x: 0..1 = 0\naction One:\n    for n in 1..3:\n        \
               send Data(n: 1) on net\naction Two:\n    for n in 1..3:\n        \
               send Data(n: 2) on net\naction Bad:\n    \
               if not (all a, b, c in net: a == b or b == c):\n        x = 1\n\
               expect \"long\": always (all a, b, c in net: a == b or b == c)\n\
               expect \"x\": always x == 0\n";
    let found = together(src, &[], &[]);
    let (long, x) = found.split_once('\n').unwrap();
    assert!(long.starts_with("long: skipped: "), "{found}");
    assert_eq!(x, "x: not proved");
}
