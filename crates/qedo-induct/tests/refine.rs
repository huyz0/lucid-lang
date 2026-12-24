//! A rule that `refines` stands for is not covered if it compares different
//! kinds of values. No solver runs.

use qedo_induct::{prove, Answer, Limits, Verdict};

/// Models with up to one of everything.
fn small() -> Limits {
    Limits {
        size: 1,
        ..Limits::default()
    }
}

/// Why the steps are not covered, for a simpler model with this condition and
/// this meaning of `Boss`, which is `own` there. Another constant is always of
/// another kind in the detailed model.
fn skipped(own: &str, when: &str, boss: &str) -> Option<String> {
    let head = "const Names = {ana, ben}
type Pair = { a: 0..3, b: bool }
var x: 0..3 = 0
var s: set of 0..3 = {}
var m: map Names to 0..3 = map n in Names: 0
var l: list of 0..3 max 2 = []
var o: 0..3 or none = none
var p: Pair = Pair { a: 0, b: true }
actor Client count 2
actor Server count 2
actor Named in Names
actor Helper in Client
action Go:
";
    let simple = format!("const Other = 1\nconst Boss = {own}\n{head}    when {when}\n    x = 1\n");
    let means = format!("Other means Client[1], Boss means {boss}");
    let detailed = format!("{head}    x = 1\nrefines \"simple.qed\" where {means}\n");
    let load = |_: &str| Ok(simple.clone());
    let parsed = qedo_core::refine::parse(&detailed, Some(&load));
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let mut ask = |scripts: &[String]| Ok(vec![Answer::Sat(String::new()); scripts.len()]);
    let report = prove(&detailed, &parsed.model, small(), &mut ask, &mut |_, _| {
        true
    });
    let report = report.unwrap().unwrap();
    let mut rules = report.rules.into_iter();
    let step = rules.find(|r| r.name.starts_with("each step")).unwrap();
    match step.verdict {
        Verdict::Skipped(why) => Some(why),
        _ => None,
    }
}

#[test]
fn values_of_the_same_kind_are_compared() {
    for (own, when, boss) in [
        ("1", "x != Boss", "2"),
        ("1", "x != Boss", "none"),
        ("1", "o != Boss", "2"),
        ("1", "Boss not in s", "2"),
        ("1", "Boss not in {1, 2}", "3"),
        ("{1}", "not (Boss subset of s)", "{}"),
        ("{1}", "s != Boss", "{1}"),
        ("{1}", "s & Boss == {}", "{1}"),
        ("{1}", "len(s | Boss) > 0", "{1}"),
        ("{1}", "len(s - Boss) > 0", "{1}"),
        ("[1]", "l != Boss", "[1]"),
        ("{ana: 1, ben: 1}", "m != Boss", "(map n in Names: 1)"),
        (
            "Pair { a: 1, b: true }",
            "p != Boss",
            "Pair { a: 1, b: false }",
        ),
        ("(1, ana)", "(x, ana) != Boss", "(1, ben)"),
        ("ana", "ana != Boss", "ben"),
        ("{ana}", "Boss != {ben}", "{ana, ben}"),
        ("[ana]", "Boss != [ben]", "[ben, ana]"),
        ("(ana, 1)", "Boss != (ben, 1)", "(ana, 1)"),
        ("{ana: 1}", "Boss != {ben: 1}", "{ana: 1}"),
        ("{1: ana}", "Boss != {1: ben}", "{1: ana}"),
        ("Client[1]", "Client[1] != Boss", "Client[2]"),
        ("Client[1]", "Client[1] not in {Boss}", "Client[2]"),
        // A copy of `actor A in S` equals its member of `S`.
        ("ana", "ana != Boss", "Named[ana]"),
        ("ana", "Boss != ana", "Named[ana]"),
        ("ana", "Boss not in Names", "Named[ana]"),
        ("Client[1]", "Client[1] != Boss", "Helper[Client[1]]"),
        ("Client[1]", "Boss != Client[1]", "Helper[Client[1]]"),
        ("ana", "Boss not in m", "Named[ana]"),
        ("Client[1]", "Boss not in Client", "Helper[Client[1]]"),
    ] {
        assert_eq!(skipped(own, when, boss), None, "{own}, {when}, {boss}");
    }
}

#[test]
fn other_values_are_not() {
    for (own, when, boss) in [
        ("1", "x != Boss", "Client[1]"),
        ("1", "Boss != x", "Client[1]"),
        ("1", "x != Boss", "ana"),
        ("1", "o != Boss", "Client[1]"),
        ("1", "Boss not in s", "Client[1]"),
        ("1", "not (Boss in {1, 2})", "Client[1]"),
        ("{1}", "not (Boss subset of s)", "Client"),
        ("{1}", "s != Boss", "Client"),
        ("{1}", "s & Boss == {}", "Client"),
        ("{1}", "len(s | Boss) > 0", "Client"),
        ("{1}", "len(s - Boss) > 0", "Client"),
        ("[1]", "l != Boss", "[Client[1]]"),
        (
            "{ana: 1, ben: 1}",
            "m != Boss",
            "(map n in Names: Client[1])",
        ),
        ("{ana: 1}", "Boss != {ana: 1}", "{Client[1]: 1}"),
        ("1", "[2, Boss] != [2]", "Client[1]"),
        ("1", "([2, Boss], 1) != ([2], 1)", "Client[1]"),
        ("1", "[2] != [2, Boss]", "Client[1]"),
        ("(1, ana)", "(x, ana) != Boss", "(Client[1], ben)"),
        ("(1, ana)", "(x, ana) != Boss", "(1, ben, 1)"),
        ("Client[1]", "Client[1] != Boss", "Server[1]"),
        ("Client[1]", "Client[1] not in {Boss}", "Server[1]"),
        ("Server[1]", "Server[1] != Boss", "Helper[Client[1]]"),
        ("Server[1]", "Boss != Server[1]", "Helper[Client[1]]"),
        // Only a copy is looked up by its member of `S`.
        ("ana", "ana not in {Boss}", "Named[ana]"),
        ("ana", "ana not in {Boss: 1}", "Named[ana]"),
        ("Client[1]", "Client[1] not in {Boss}", "Helper[Client[1]]"),
    ] {
        let why = skipped(own, when, boss).unwrap_or_default();
        let kinds = [
            "different kinds of values",
            "sets of different types",
            "values of these two types together",
            "the type of this value",
        ];
        let kinds = kinds.iter().any(|kind| why.contains(kind));
        assert!(kinds, "{own}, {when}, {boss}: {why}");
    }
}

/// Copies of different actors are not told apart by their numbers.
#[test]
fn copies_of_different_actors() {
    let covered = |rule: &str| {
        let src = format!(
            "const Boss = Server[1]
actor Client count 2:
    var up: bool = false
    action Go:
        up = true
actor Server count 2
actor Helper in Client
actor Second in Helper
const Names = {{ana, ben}}
actor Named in Names
actor Under in Named
var maybe: Helper or none = none
var name: Names = ana
var pair: (Names, bool) = (ana, true)
var mine: (Named, bool) = (Named[ana], true)
expect \"r\": always {rule}
"
        );
        let parsed = qedo_core::parse(&src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut ask = |scripts: &[String]| Ok(vec![Answer::Sat(String::new()); scripts.len()]);
        let report = prove(&src, &parsed.model, small(), &mut ask, &mut |_, _| true);
        let report = report.unwrap().unwrap();
        let mut rules = report.rules.iter();
        let rule = rules.find(|r| r.name == "r").unwrap();
        !matches!(rule.verdict, Verdict::Skipped(_))
    };
    for rule in [
        "Boss != Server[2]",
        "(all c in Client: c in {Client[1], Client[2]})",
        "Helper[Client[1]] == Client[1]",
        "Client[1] == Helper[Client[1]]",
        "(all h in Helper: h in Client)",
        "Second[Helper[Client[1]]] == Helper[Client[1]]",
        "maybe != Client[1]",
        "Client[1] != maybe",
        "Helper[Client[1]] in {none, Client[1]}",
        "Named[ana] == name",
        "name == Named[ana]",
        "Named[ana] in {ana: 1}",
        "Named[ana] in {none, ana}",
        "Named[ana] in {Under[Named[ana]].id}",
        "pair in {(ana, true)}",
        "pair in {none, (ana, true)}",
        "({} | {}) in {Names}",
    ] {
        assert!(covered(rule), "{rule}");
    }
    // The same for the members of sets, the keys of maps, and what is in others.
    for rule in [
        "Client == Client",
        "Client != {}",
        "{} != Server",
        "{c for c in Client if c.up} subset of Client",
        "{1: Client} == {1: {}}",
        "(map c in Client: 1) == (map c in Client: 1)",
        "[Client[1]] == [Client[2]]",
        "(Client[1], 1) in {(Client[2], 1)}",
        "{Client[1]} in {Client}",
        "{} in {Client}",
        "{(Client[1], 1): 1}[(Client[1], 1)] == 1",
        "{Client[1]: 1}[Helper[Client[1]]] == 1",
    ] {
        assert!(covered(rule), "{rule}");
    }
    for rule in [
        "Client != Server",
        "Client == {1, 2}",
        "{c for c in Client if c.up} != Server",
        "Client & Server == {}",
        "len(Client | {Boss}) == 3",
        "Client != Helper",
        "{1: Client} != {1: Server}",
        "(map c in Client: 1) != (map s in Server: 1)",
        // A copy is its member of `S` only if it is compared itself.
        "[Helper[Client[1]]] == [Client[1]]",
        "(Helper[Client[1]], 1) == (Client[1], 1)",
        "{1: Helper[Client[1]]} == {1: Client[1]}",
        "(Helper[Client[1]], 1) in {(Client[1], 1)}",
        "{Helper[Client[1]]} in {{Client[1]}}",
        "(all h in Helper: (h, {(1, h)}) in {(Client[1], {(1, Client[1])})})",
        "{(Client[1], 1): 1}[(Helper[Client[1]], 1)] == 1",
    ] {
        assert!(!covered(rule), "{rule}");
    }
    for rule in [
        "(some c in Client: c == Boss)",
        "(all c in Client: Boss != c)",
        "(all c in Client: c not in {Boss})",
        "Helper[Client[1]] != Boss",
        "Boss != Helper[Client[1]]",
        "Second[Helper[Client[1]]] != Boss",
        // The checker looks for the member of `S` just once.
        "Second[Helper[Client[1]]] == Client[1]",
        "Under[Named[ana]] == name",
        "name == Under[Named[ana]]",
        "Under[Named[ana]] in Names",
        "Under[Named[ana]] in {ana: 1}",
        "{ana: 1}[Under[Named[ana]]] == 1",
        // Nor in others.
        "mine in {(ana, true)}",
        "(Named[ana], true) in {none, (ana, true)}",
        "Named in {Names}",
    ] {
        assert!(!covered(rule), "{rule}");
    }
}

/// Each `match` makes the value that the next one looks at longer, and the
/// conditions of all paths together would need several gigabytes.
#[test]
fn many_long_conditions() {
    let simple = "type Msg = Idle | Req(c: C, k: 0..1)
var m: Msg = Idle
var t: 0..2 = 0
actor C count 2:
    action X:
        match m:
            case Idle:
                m = Req(me, 0)
            case Req(c, k):
                m = Req(me, 1 - k)
        match m:
            case Idle:
                t = 0
            case Req(c, k):
                m = Req(c, 1 - k)
                t = k
        match m:
            case Idle:
                t = 0
            case Req(c, k):
                m = Req(c, 1 - k)
";
    let detailed = format!("{simple}refines \"simple.qed\"\n");
    let load = |_: &str| Ok(simple.to_string());
    let parsed = qedo_core::refine::parse(&detailed, Some(&load));
    // The model has a first state, and nothing breaks a rule.
    let mut asked = false;
    let mut ask = |scripts: &[String]| {
        let one = match std::mem::replace(&mut asked, true) {
            false => Answer::Sat(String::new()),
            true => Answer::Unsat,
        };
        Ok(vec![one; scripts.len()])
    };
    let report = prove(&detailed, &parsed.model, small(), &mut ask, &mut |_, _| {
        true
    });
    let rules = report.unwrap().unwrap().rules;
    assert_eq!(rules[0].verdict, Verdict::Proved);
    let why = "induction does not support an expression that gets this long yet (line 22)";
    assert_eq!(rules[1].verdict, Verdict::Skipped(why.into()));
}
