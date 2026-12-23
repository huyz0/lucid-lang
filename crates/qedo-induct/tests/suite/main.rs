//! Proofs of whole models with Z3, from its directory in `QEDO_TEST_SOLVER`
//! or from `PATH`.

use qedo_induct::{prove, Answer, Limits, Report, Verdict, Z3};
use std::path::{Path, PathBuf};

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

fn report(src: &str) -> Result<Report, (String, usize)> {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}\n{src}", parsed.diagnostics);
    let mut ask = |scripts: &[String]| z3().ask(scripts);
    prove(src, &parsed.model, Limits::default(), &mut ask).unwrap()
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
        Verdict::Broken(text) | Verdict::NotInductive(text) => text,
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
        ("channel net: int max 1", "channels"),
        ("actor A pool 2:\n    process:\n        then x", "pools"),
        (
            "actor A:\n    timer t: 0..5\n    process:\n        start t for 3\n        then x",
            "timers",
        ),
        (
            "actor A:\n    process:\n        for i in {1, 2}:\n            then x",
            "`then` inside `for`",
        ),
        (
            "actor A:\n    process:\n        for i in (1..99):\n            n = 1",
            "`for` over a set of any size",
        ),
        (
            "action A:\n    for i in {n, 1}:\n        n = i",
            "`for` over a set with items in an unknown order",
        ),
        (
            "type T = { a: 0..2 }\nvar t: T = T { a: 1 }\n\
             action A:\n    for i in {t, T { a: 0 }}:\n        n = i.a",
            "`for` over a set with items in an unknown order",
        ),
        (
            "action A:\n    for i in 1..14:\n        n = n * n + n",
            "steps with terms this large",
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
        Verdict::NotInductive(state) => state,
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
    let report = prove(src, &parsed.model, Limits { size: 1 }, &mut ask);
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
        prove(src, &parsed.model, Limits::default(), &mut ask).unwrap()
    };
    let examples = |src: &str, module| -> Vec<String> {
        let rules = read(src, module).unwrap().rules.into_iter();
        let examples = rules.filter_map(|r| match r.verdict {
            Verdict::NotInductive(example) => Some(example),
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

    let refused = read(
        &rule("always true"),
        "var x: 0..1 = 0\nconst N = 1\nchannel c: 0..1 max 1\n",
    );
    let why = "induction does not support channels yet (m.qed, line 3)";
    assert_eq!(refused.unwrap_err(), (why.to_owned(), 2));
    let kept = report("use \"m.qed\" as M\n").unwrap_err();
    assert_eq!(
        kept.0,
        "induction does not support `use` without its file yet"
    );
}
