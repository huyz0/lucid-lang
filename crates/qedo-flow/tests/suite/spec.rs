//! How models are read: each construct is compared with code that computes
//! the same value.
use crate::support::prove;
use qedo_flow::spec::Spec;

const NAMES: [(&str, &str); 3] = [("n", "n"), ("out", "out"), ("lit", "lit")];

fn model(items: &str, body: &str) -> String {
    format!(
        "model \"M\"
const LOW = 2
const SIZE = LOW * 5
var n: 0..SIZE = 4
var out: -100..100 = 0
var lit: bool = false
def twice(x: 0..9) = x * 2
def more(x: 0..9) = twice(x) + n
def ready = n > LOW
{items}
action go:
    {body}
check:
    deadlock off
"
    )
}

/// Compare the action's effect on `out` with an operation on `a`, which is `n`.
fn sets(items: &str, body: &str, code: &str) -> String {
    prove(
        &model(items, body),
        &NAMES,
        &format!(
            "go(self:ref) other
             -
             a = get i32 self n
             {code}
             put i32 self out r
             return"
        ),
    )
}

#[test]
fn expressions_have_the_meaning_the_checker_gives_them() {
    for (value, code) in [
        ("n + 1", "r = add i32 a 1"),
        ("n - 1", "r = sub i32 a 1"),
        ("n * 3", "r = mul i32 a 3"),
        ("-n", "r = sub i32 0 a"),
        ("twice(n)", "r = add i32 a a"),
        ("more(3)", "r = add i32 a 6"),
        ("SIZE", "r = let 10"),
        (
            "min(n, 5)",
            "c = le a 5\n branch c 1 2\n -\n r = let a\n jump 3\n -\n r = let 5\n jump 3\n -",
        ),
        (
            "max(5, n)",
            "c = le a 5\n branch c 1 2\n -\n r = let 5\n jump 3\n -\n r = let a\n jump 3\n -",
        ),
        ("1 if ready else 0", "r = gt a 2"),
        ("1 if n < 5 else 0", "r = lt a 5"),
        ("1 if n <= 5 else 0", "r = le a 5"),
        ("1 if n >= 5 else 0", "r = ge a 5"),
        ("1 if n == 5 else 0", "r = eq a 5"),
        ("1 if n != 5 else 0", "r = ne a 5"),
        ("1 if not lit else 0", "l = get bool self lit\n r = not l"),
        (
            "1 if n in 3..5 else 0",
            "c = ge a 3\n d = le a 5\n r = and c d",
        ),
        (
            "1 if n not in 3..5 else 0",
            "c = lt a 3\n d = gt a 5\n r = or c d",
        ),
        ("1 if n > 3 and n < 5 else 0", "r = eq a 4"),
        (
            "1 if n < 3 or n > 5 else 0",
            "c = lt a 3\n d = gt a 5\n r = or c d",
        ),
        (
            "1 if n > 3 implies n > 5 else 0",
            "c = le a 3\n d = gt a 5\n r = or c d",
        ),
        (
            "1 if lit == ready else 0",
            "l = get bool self lit\n c = gt a 2\n r = eq l c",
        ),
    ] {
        let body = format!("out = {value}");
        assert_eq!(sets("", &body, code), "proved", "{value}");
    }
}

#[test]
fn statements_run_in_order() {
    for (body, code) in [
        ("out = n\n    out += 3\n    out -= n", "r = let 3"),
        ("let x = n + 1\n    let y = x * 2\n    out = y - x", "r = add i32 a 1"),
        ("let x = 1\n    let x = 2\n    out = x", "r = let 2"),
        ("if n > 5:\n        out = 1\n    elif n > 3:\n        out = 2\n    else:\n        out = 3",
         "c = gt a 5\n branch c 1 2\n -\n r = let 1\n jump 5\n -\n c = gt a 3\n branch c 3 4\n -\n r = let 2\n jump 5\n -\n r = let 3\n jump 5\n -"),
        ("out = 7\n    if n > 5:\n        let z = 1\n        out += z\n    out += 1",
         "c = gt a 5\n branch c 1 2\n -\n r = let 9\n jump 3\n -\n r = let 8\n jump 3\n -"),
        ("if n > 5:\n        if n > 7:\n            out = 1\n        else:\n            out = 2\n    else:\n        out = 3",
         "c = gt a 7\n branch c 1 2\n -\n r = let 1\n jump 5\n -\n c = gt a 5\n branch c 3 4\n -\n r = let 2\n jump 5\n -\n r = let 3\n jump 5\n -"),
    ] {
        assert_eq!(sets("", body, code), "proved", "{body}");
    }
}

/// Prove a method that refuses when `n` is `refuse` to its end.
fn guarded(body: &str, refuse: &str) -> String {
    prove(
        &model("", body),
        &NAMES,
        &format!(
            "go(self:ref) bool
             -
             a = get i32 self n
             {refuse}
             branch c 1 2
             -
             return false
             -
             return true"
        ),
    )
}

#[test]
fn guards_anywhere_in_the_action_decide_whether_it_runs() {
    assert_eq!(
        guarded(
            "when n > 3\n    when n < 7",
            "c = le a 3\n d = ge a 7\n c = or c d"
        ),
        "proved"
    );
    assert_eq!(
        guarded(
            "if n > 3:\n        when n > 5",
            "c = gt a 3\n d = le a 5\n c = and c d"
        ),
        "proved"
    );
    assert_eq!(
        guarded("if n > 6:\n        out = out\n    elif n > 3:\n        when n == 5\n    else:\n        when n == 1",
        "c = gt a 6\n d = eq a 5\n c = or c d\n d = eq a 1\n c = or c d\n c = not c"),
        "proved"
    );
    assert_eq!(guarded("when n > 3", "c = lt a 3"), "wrong guard-2 at 9");
    assert_eq!(guarded("when n > SIZE", "c = let true"), "never enabled");
}

#[test]
fn the_action_must_keep_ranges_and_invariants() {
    let same = "r = get i32 self out";
    assert_eq!(sets("", "out = 101", same), "wrong invariant at 0");
    assert_eq!(sets("", "out = -101", same), "wrong invariant at 0");
    assert_eq!(sets("", "out = 100", "r = let 100"), "proved");
    // The value leaves its range between two statements.
    assert_eq!(
        sets("", "out = 101\n    out = 0", "r = let 0"),
        "wrong invariant at 0"
    );
    assert_eq!(
        sets(
            "",
            "if n > 3:\n        out = 101\n        out = 0\n    out = 0",
            "r = let 0"
        ),
        "wrong invariant at 0"
    );
    assert_eq!(
        sets(
            "",
            "if n > SIZE:\n        out = 101\n        out = 0\n    out = 0",
            "r = let 0"
        ),
        "proved"
    );

    let small = "expect \"small\": always out <= 5";
    assert_eq!(sets(small, "out = n", "r = let a"), "wrong invariant at 0");
    assert_eq!(
        sets(
            small,
            "out = min(n, 5)",
            "c = lt a 5\n branch c 1 2\n -\n r = let a\n jump 3\n -\n r = let 5\n jump 3\n -"
        ),
        "proved"
    );
    // Code may rely on an invariant of the state before the call.
    let paired = "expect \"paired\": always out == n";
    let code =
        "go(self:ref) bool\n -\n a = get i32 self n\n b = get i32 self out\n r = eq a b\n return r";
    assert_eq!(
        prove(&model("", "out = out"), &NAMES, code),
        "wrong guard-1 at 6"
    );
    assert_eq!(
        prove(&model(paired, "out = out"), &NAMES, code),
        "wrong initial-domain at 0"
    );
    let from = model(paired, "out = out").replace("= 4", "= 0");
    assert_eq!(prove(&from, &NAMES, code), "proved");
}

#[test]
fn constants_of_the_check_block_are_arbitrary_but_integer_bounds_are_not() {
    let swept = |assume: &str| {
        let text = model(assume, "out = SIZE")
            .replace(
                "    deadlock off",
                "    SIZE in 4..6\n    int in 0..9\n    deadlock off",
            )
            .replace("LOW * 5", "10");
        prove(
            &text,
            &NAMES,
            "go(self:ref) other\n -\n put i32 self out 10\n return",
        )
    };
    assert_eq!(swept(""), "wrong initial-domain at 0");
    assert_eq!(
        swept("assume SIZE > 9\nassume SIZE < 101"),
        "wrong update-1 at 3"
    );
    assert_eq!(swept("assume SIZE > 9\nassume SIZE < 11"), "proved");
    assert_eq!(swept("assume SIZE > 9\nassume SIZE < 10"), "never enabled");
    let spec = Spec::read(
        &model("", "out = 1").replace("deadlock off", "int in 0..9\n    LOW in 1..2"),
        "go",
    )
    .unwrap();
    assert_eq!(spec.swept, ["LOW"]);
}

#[test]
fn actions_of_actors_are_named_after_the_actor() {
    let text = model("", "out = 1").replace(
        "action go:\n    out = 1",
        "actor User count 2:\n    action go:\n        out = 1\naction stay:\n    out = 2",
    );
    let read = |action: &str| Spec::read(&text, action).map(|s| s.vars.len());
    assert_eq!(read("User.go"), Ok(3));
    assert_eq!(read("stay"), Ok(3));
    assert_eq!(read("go"), Err("the model has no action go".into()));
    assert_eq!(
        read("User.stay"),
        Err("the model has no action User.stay".into())
    );
}

#[test]
fn unsupported_models_say_what_is_missing() {
    let code = "go(self:ref) other\n -\n return";
    for (items, body, why) in [
        (
            "",
            "out = (",
            "invalid model: expected an expression, found the keyword 'check'",
        ),
        (
            "var m: set of 0..3 = {}",
            "out = 1",
            "m must be a whole number or a truth value",
        ),
        (
            "actor A count 2:\n    var x: 0..3 = 0\n    action b:\n        out = 1",
            "out = 1",
            "A.x belongs to one actor copy",
        ),
        (
            "type Color = Red | Blue\nvar m: Color = Red",
            "out = 1",
            "m must be a whole number or a truth value",
        ),
        (
            "",
            "let (a, b) = (1, 2)\n    out = a",
            "the action uses a statement proofs do not support",
        ),
        ("", "out = lit", "out gets a value of another type"),
        (
            "",
            "out = n if lit else lit",
            "both sides of a condition need one type",
        ),
        ("", "when n == lit", "compares two types"),
        ("", "when n", "expected a truth value"),
        ("", "out = lit + 1", "expected a whole number"),
        ("", "out = later", "proofs do not support later"),
        ("", "out = twice(n, n)", "proofs do not support twice"),
        (
            "def loops(x: 0..9) = loops(x)",
            "out = loops(1)",
            "loops is recursive",
        ),
        (
            "",
            "out = [1, 2]",
            "proofs support whole numbers and truth values only",
        ),
        ("", "nope = 1", "nope is not a variable"),
        ("", "out[1] = 1", "the action assigns to part of a variable"),
        (
            "",
            "pick x from 0..1\n    out = x",
            "the action uses a statement proofs do not support",
        ),
        (
            "",
            "when {n} subset of {4}",
            "proofs do not support the operator Subset",
        ),
    ] {
        assert_eq!(
            prove(&model(items, body), &NAMES, code),
            format!("error: {why}"),
            "{items} {body}"
        );
    }
    let open = model("", "out = 1").replace("var n: 0..SIZE = 4", "var n: 0..SIZE");
    assert_eq!(
        prove(&open, &NAMES, code),
        "error: n needs one initial value"
    );
}

#[test]
fn a_variable_may_have_no_range() {
    let text = model("var k: int = 0", "k = n * 1000");
    let names = [("n", "n"), ("out", "out"), ("lit", "lit"), ("k", "k")];
    let code = "go(self:ref) other
                -
                a = get i32 self n
                b = mul i32 a 1000
                put i32 self k b
                return";
    assert_eq!(prove(&text, &names, code), "proved");
}

#[test]
fn definitions_may_nest_up_to_a_limit() {
    let chain = |depth: usize| {
        let mut items = format!("def d{depth}(x: 0..9) = x");
        for i in 0..depth {
            items.push_str(&format!("\ndef d{i}(x: 0..9) = d{}(x)", i + 1));
        }
        sets(&items, "out = d0(n)", "r = let a")
    };
    assert_eq!(chain(32), "proved");
    assert_eq!(chain(33), "error: d33 is recursive");
}

#[test]
fn properties_that_cannot_be_used_are_listed() {
    let items = "expect \"kept\": always n >= 0
expect \"reach\": possible out == 1
expect \"eventual\": n == 4 leads to out == 1
expect \"foreign\": always {n} subset of {4}";
    let spec = Spec::read(&model(items, "out = 1"), "go").unwrap();
    assert_eq!(spec.skipped, ["eventual", "foreign"]);
}

#[test]
fn rules_from_other_files_are_not_forgotten() {
    let refines = model("refines \"bank.qed\"", "out = 1");
    let spec = Spec::read(&refines, "go").unwrap();
    assert_eq!(spec.skipped, ["refines bank.qed"]);
    let uses = model("use \"floor.qed\" as Floor", "out = 1");
    let error = Spec::read(&uses, "go").err().unwrap();
    assert_eq!(error, "cannot prove a model that uses floor.qed yet");
}
