//! `refines`: what it stands for, as text.
//!
//! Each file in `tests/refine` holds a simpler model, a line of `=====`, a
//! detailed model that refines it, and after another line what
//! [`qedo_core::refine::parse`] makes of it. `UPDATE_GOLDEN=1` writes the
//! last part.

use std::path::Path;

const LINE: &str = "=====\n";
const NEXT: &str = "-----\n";

fn load<'a>(simple: &'a str) -> impl Fn(&str) -> Result<String, String> + 'a {
    move |path| match path {
        "simple.qed" => Ok(simple.into()),
        _ => Err("no such file".into()),
    }
}

/// How many expressions a check looks at the kinds of values in. They are at an
/// empty place before the name of a file, which the text does not show.
fn looks(detailed: &str, model: &qedo_core::ast::Model) -> usize {
    let looked = |span: &&str| {
        let ends = span.split([' ', ',', '}']).next().unwrap().split_once("..");
        ends.is_some_and(|(start, end)| {
            start == end && detailed[start.parse().unwrap()..].starts_with('"')
        })
    };
    let all = format!("{:?}", model.items);
    all.split("span: ").filter(looked).count()
}

fn expanded(simple: &str, detailed: &str) -> String {
    let parsed = qedo_core::refine::parse(detailed, Some(&load(simple)));
    match parsed.diagnostics.as_slice() {
        [] => {
            let model = &parsed.model;
            let looks = looks(detailed, model);
            let looks = match looks {
                0 => String::new(),
                n => format!("looks at the kinds of values {n} times\n"),
            };
            qedo_core::outline(model) + &looks
        }
        errors => {
            let errors = errors.iter().map(|e| e.render(detailed) + "\n");
            errors.collect()
        }
    }
}

#[test]
fn golden() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/refine");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut wrong = vec![];
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    assert!(files.len() > 6);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut parts = text.split(LINE);
        let (simple, detailed) = (parts.next().unwrap(), parts.next().unwrap());
        // A part can hold several models. Each pair is a case.
        let mut got = vec![];
        for simple in simple.split(NEXT) {
            got.extend(detailed.split(NEXT).map(|d| expanded(simple, d)));
        }
        let got = got.join(NEXT);
        let new = [simple, detailed, &got].join(LINE);
        if update {
            std::fs::write(&file, new).unwrap();
        } else if new != text {
            wrong.push(format!("{}:\n{}", file.display(), got));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_model_without_refines_stays_as_it_is() {
    let src = "var x: 0..3 = 0\nexpect \"small\": always x < 3\n";
    let parsed = qedo_core::refine::parse(src, Some(&load("")));
    assert_eq!(parsed.model, qedo_core::parse(src).model);
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn syntax_errors_come_first() {
    let src = "var x 0\nrefines \"missing.qed\"\n";
    let parsed = qedo_core::refine::parse(src, Some(&load("")));
    assert_eq!(
        parsed.diagnostics,
        qedo_core::parse(src).diagnostics,
        "the simpler model is not read"
    );
}

#[test]
fn paths_through_an_action_are_limited() {
    let model = |n: usize| {
        let body = "    if x == 0:\n        x = 1\n".repeat(n);
        format!("var x: 0..1 = 0\naction A:\n{body}")
    };
    let errors = |n: usize| {
        let simple = model(n);
        let detailed = "var x: 0..1 = 0\nrefines \"simple.qed\"\n";
        let parsed = qedo_core::refine::parse(detailed, Some(&load(&simple)));
        let errors = parsed.diagnostics.into_iter().map(|d| d.message);
        errors.collect::<Vec<_>>()
    };
    assert_eq!(errors(7), Vec::<String>::new());
    assert_eq!(
        errors(8),
        ["simple.qed, line 17: `refines` does not support an action with this many paths"]
    );
}

#[test]
fn a_definition_can_be_used_often() {
    let uses = "    when f(x) == x\n".repeat(60);
    let simple = format!("var x: 0..1 = 0\ndef f(i: int) = i\naction A:\n{uses}");
    let detailed = "var x: 0..1 = 0\nrefines \"simple.qed\"\n";
    let parsed = qedo_core::refine::parse(detailed, Some(&load(&simple)));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
}

#[test]
fn patterns_need_no_file() {
    use qedo_core::patterns;
    let src = "var x: bool = false\nrefines \"patterns/once\" where Requests means 1..1, effects means {1: 0}\nrefines \"once.qed\"\n";
    let parsed = qedo_core::refine::parse(src, None);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let outline = qedo_core::outline(&parsed.model);
    // The other one stays, since its file cannot be read.
    assert!(outline.contains("\nrefines \"once.qed\"\n"), "{outline}");
    assert!(
        outline.contains("\"starts like patterns/once\""),
        "{outline}"
    );
    assert!(!outline.contains("refines \"patterns/once\""), "{outline}");

    assert_eq!(patterns::source("none"), None);
    let lock = patterns::source("lock").unwrap();
    assert!(lock.contains("model \"Lock\""));
    let retry = patterns::source("retry").unwrap();
    assert_eq!(
        patterns::about(retry),
        "A request is tried a limited number of times, and never after it succeeded."
    );
}

/// If a constant is of another kind in the detailed model, a check looks at the
/// kinds of values that the simpler model compares, unless they are of several
/// kinds there.
#[test]
fn comparisons_of_several_kinds() {
    let head = "const Other = 1
const Nodes = Client | Server
type Msg = { src: Nodes, note: 0..1 }
type Plain = { src: Client, to: Server }
type Deep = { n: 0..1, m: Msg }
type Ask = Ask(n: 0..1, from: Nodes) | Ok
type Tell = Tell(to: Server) | Done
def alike(a: Nodes, b: Nodes) = a == b
def same(a: Client) = a == a
def abs(a: 0..1) = Server
actor Server count 2
var busy: set of Nodes = {}
var m: Msg = any
var p: Plain = any
var deep: Deep = any
var ask: Ask = Ok
var tell: Tell = Done
var votes: map Nodes to 0..1 = {n: 0 for n in Nodes}
var held: map 0..1 to Nodes = any
var pair: (0..1, Nodes) = any
var two: (Client, Server) = any
var n: 0..2 = 0
var cs: set of Client = {}
var cc: set of (Client, Client) = {}
var nn: set of (Nodes, Nodes) = {}
var q: list of Client max 1 = []
var ns: list of Nodes max 1 = []
actor Client count 2:
    var own: Client = any
    var hides: Server = any
    def odd = Server
    def min(a: 0..1, b: 0..1) = Server
";
    let conditions = [
        // A server is not a client. A set that is written out counts too.
        ("me == s", 0),
        ("me != s", 0),
        ("me in {s}", 1),
        ("me not in Server", 0),
        ("Client == Server", 0),
        ("{me} subset of Server", 1),
        ("len(Client & Server) == 0", 1),
        ("{me, s} == {}", 0),
        ("me == me", 1),
        ("s in Server", 1),
        ("{me, me} == {}", 2),
        ("me in Client", 1),
        // Of several kinds.
        ("busy == {me}", 1),
        ("me in busy", 0),
        ("m.src == me", 0),
        ("m == m", 0),
        ("p == p", 1),
        ("deep == deep", 0),
        ("ask == Ok", 0),
        ("ask == Ask(1, me)", 0),
        ("tell == Done", 1),
        ("tell == Tell(s)", 1),
        ("votes == votes", 0),
        ("held == held", 0),
        ("held[0] == me", 0),
        ("pair == pair", 0),
        ("two == two", 1),
        ("pair[0] == 1", 1),
        ("ns == [me]", 0),
        ("q == [me]", 1),
        ("[me, s] == ns", 0),
        ("(some x, y in Nodes: x == y)", 0),
        ("(some x, y in Client: x == y)", 1),
        ("(all x in busy: x == me)", 0),
        ("{x for x in Nodes if x == me} == {}", 0),
        (
            "(fold r from me for x in Nodes: x if r == me else r) == me",
            1,
        ),
        ("alike(me, s)", 0),
        ("same(me)", 1),
        // Names that hide others.
        ("own == me", 1),
        ("own == s", 0),
        ("hides == s", 1),
        ("(some n in Client: n == me)", 1),
        ("odd == Server", 1),
        ("a == me", 1),
        ("b == s", 1),
        ("a == s", 0),
        ("c == me", 0),
        ("d == s", 0),
        // Other values.
        ("n == 1", 1),
        ("was n == n", 1),
        ("was busy == busy", 0),
        ("(1 == 1) == true", 2),
        ("len(q) == 1", 1),
        ("max(n, 1) == 1", 1),
        ("abs(1) == {s}", 2),
        ("{(n, me)} == {(1, me)}", 3),
        ("{1: me} == {1: s}", 0),
        ("{me: 1} == {s: 1}", 0),
        ("{1: me, 0: s} == held", 1),
        ("{me: 1, s: 0} == {}", 0),
        ("{me: 1, me: 0} == {}", 2),
        ("{held[0]} == {}", 0),
        ("{[], [me]} == {}", 2),
        ("{me, none, s} == {}", 0),
        ("len(map x in [me, me]: 1) == 1", 2),
        ("len(map x in [me, s]: 1) == 1", 1),
        // A set and the keys of a map count equal values once.
        ("len({x for x in Client}) == 1", 2),
        ("len({x for x in Nodes}) == 1", 1),
        ("len([x for x in Client]) == 1", 1),
        ("len({x: 1 for x in Client}) == 1", 2),
        ("len({x: 1 for x in Nodes}) == 1", 1),
        ("len(map x in Client: 1) == 1", 1),
        ("(fold r from me for x in Client: x) == me", 1),
        ("(fold r from {me} for x in Client: r) == {s}", 2),
        ("(fold r from {} for x in Client: {x}) == {s}", 2),
        ("(fold r from {} for x in {1}: {s}) == {me}", 3),
        ("[[me], [s]] == [ns]", 0),
        ("[{1: me}, {1: s}] == []", 0),
        ("[(1, me), (1, s)] == [pair]", 0),
        ("[(1, me), (0, me)] == []", 1),
        ("[(1, me), (1, me, 1)] == []", 0),
        ("(1, me) == (1, me, 1)", 0),
        ("e == 1", 1),
        ("f == me", 0),
        // What an empty collection holds fits all.
        ("[[]] == [[me]]", 1),
        ("({}, 1) == ([me], 1)", 1),
        ("({}, me) == ([me], s)", 0),
        ("{1: {}} == {1: [me]}", 1),
        ("{[]: 1} == {[me]: 1}", 1),
        ("{[]: me} == {[me]: s}", 0),
        ("n == none", 1),
        // Collections of several kinds whose first part has one.
        ("[me, len(q)] == [me]", 0),
        ("[me, alike(me, s)] == [me]", 0),
        ("[Server, abs(1)] == [Server]", 1),
        ("[me, was s] == [me]", 0),
        ("[me, (choose x in Server: true)] == [me]", 0),
        ("[s, (choose x in Server: true)] == [s]", 1),
        // The actor's own `min` hides that of the language.
        ("[Server, min(1, 1)] == [Server]", 1),
        ("[s, me.own] == [s]", 0),
        ("[me, me.own] == [me]", 1),
        ("(some x in ([me] if true else [s]): x == me)", 0),
        ("(some x in ({me: 1} if true else {s: 1}): x == me)", 0),
        ("((1, me) if true else (1, s))[1] == me", 0),
        // Functions that look for a value.
        ("with(cs, me) == cs", 2),
        ("with(cs, s) == cs", 0),
        ("without(cs, me) == cs", 2),
        ("with(busy, me) == busy", 0),
        ("reachable(cc, me, me)", 1),
        ("reachable(cc, me, s)", 0),
        ("reachable(nn, me, me)", 0),
        ("reachable({(1, me)}, me, me)", 1),
        ("len(closure(cc)) == 1", 2),
        ("len(closure(nn)) == 1", 1),
        ("len(closure({(me, me)})) == 1", 3),
        ("len(closure({(1, me)})) == 1", 2),
    ];
    let detailed =
        format!("{head}actor Zed count 1\nrefines \"simple.qed\" where Other means Zed\n");
    let count = |condition: &str| {
        let simple = format!(
            "{head}    action Go:
        pick s from Server
        let (a, b) = two
        let c = held[0]
        let d = pair[1]
        let (e, f) = (1, me) if true else (1, s)
        when {condition}
        n = 1
"
        );
        let parsed = qedo_core::refine::parse(&detailed, Some(&load(&simple)));
        assert!(
            parsed.diagnostics.is_empty(),
            "{condition}: {:?}",
            parsed.diagnostics
        );
        looks(&detailed, &parsed.model)
    };
    let without = count("true");
    // The first values of `p`, `pair` and `two` (one and two parts), those of
    // the variables of the actor, the keys of its map, and the new value of `n`.
    assert_eq!(without, 8);
    let wrong = conditions.map(|(condition, wanted)| {
        let found = count(condition) - without;
        (found != wanted).then(|| format!("{condition}: {found} instead of {wanted}"))
    });
    let wrong: Vec<_> = wrong.into_iter().flatten().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn rules_that_refines_made() {
    let at = |start: u32, end: u32| {
        let mut span = qedo_core::Span::at(start as usize);
        span.end = end;
        span
    };
    let name = at(10, 20);
    for (formula, made) in [
        (at(10, 20), true),
        (at(10, 10), true),
        (at(20, 20), true),
        (at(15, 15), false),
        (at(10, 19), false),
        (at(11, 20), false),
        (at(30, 40), false),
    ] {
        assert_eq!(qedo_core::refine::made(name, formula), made, "{formula:?}");
    }
}

/// The rules for a `refines` go by the kinds of values. So a module with one
/// cannot be given others, and `check` cannot try others.
#[test]
fn values_stay_of_their_kind() {
    let module = "const Boss = 1
const Names = {ana, ben}
const Odd = {1, true}
const Deep = (fold x from {} for i in 1..2: {x})
const Owner = Boss
type Slot = 0..2
type Rec = {a: Slot}
var held: Slot = 0
var one: Rec = Rec {a: 0}
actor Client count 2:
    var got: Slot = 0
    action Go:
        held = 1
actor Named in Names
actor Alone
refines \"simple.qed\"
";
    let load = |path: &str| match path {
        "module.qed" => Ok(module.to_owned()),
        "outer.qed" => Ok("const Top = 1\nuse \"module.qed\" as In with Boss = Top\n".into()),
        "plain.qed" => Ok("const Boss = 1\n".into()),
        _ => Ok("var held: 0..2 = 0\naction Go:\n    held = 1\n".to_owned()),
    };
    let outside = "const Kids = {cy, dan}
const Two = {1, 2}
type Kid = cy | dan
type Pair = {a: 0..2}
type Other = {a: bool}
actor Server count 2
var taken: 0..2 = 0
var name: Kid = cy
var other: Other = Other {a: true}
";
    let used = |file: &str, with: &str| (format!("use \"{file}.qed\" as M{with}\n{outside}"), 0);
    let checked = |values: &str| (format!("{module}check:\n    {values}\n"), 1);
    let given = |with: &str| used("module", &format!(" with {with}"));
    let is = |actor: &str| used("module", &format!("\n{actor}"));
    let cases = [
        // The same values, or others of the same kind.
        (used("module", ""), None),
        (given("Boss = 2"), None),
        (given("Boss = 2, Names = Kids"), None),
        (given("Names = {}"), None),
        (given("Slot = 0..1, held = taken"), None),
        (given("Rec = Pair"), None),
        (is("actor P is M.Client"), None),
        (is("actor P count 3 is M.Client"), None),
        (is("actor P in {cy, dan} is M.Named"), None),
        (is("actor P is M.Alone"), None),
        (used("outer", " with Top = 2"), None),
        (used("plain", " with Boss = Server[1]"), None),
        // Copies in place of numbers, and so on.
        (given("Boss = Server[1]"), Some("Boss")),
        (given("Names = {1, 2}"), Some("Names")),
        (given("Slot = Kid"), Some("Slot")),
        (given("held = name"), Some("held")),
        (given("Rec = Other"), Some("Rec")),
        (used("outer", " with Top = Server[1]"), Some("Top")),
        (given("Odd = {2}"), None),
        // It is not clear what they are.
        (given("Odd = what(1)"), Some("Odd")),
        (
            given("Deep = (fold x from {} for i in 1..3: {x})"),
            Some("Deep"),
        ),
        // Copies with other ids, or one in place of several.
        (is("actor P in {1, 2} is M.Client"), Some("Client")),
        (is("actor P in {cy, dan} is M.Client"), Some("Client")),
        (is("actor P in {1, 2} is M.Named"), Some("Named")),
        (is("actor P count 2 is M.Alone"), Some("Alone")),
        (checked("Boss in 1..3"), None),
        (checked("Names in {{ana}, {ben}, {}}"), None),
        (checked("int in 0..3"), None),
        (checked("Boss in {Client[1], Client[2]}"), Some("Boss")),
        (checked("Boss in {1, ana}"), Some("Boss")),
        (checked("Names in {{1, 2}}"), Some("Names")),
        (checked("Odd in {{1, false}}"), None),
        (checked("Odd in {{1, ana}}"), Some("Odd")),
    ];
    for ((model, check), refused) in &cases {
        let parsed = qedo_core::refine::parse(model, Some(&load));
        let found: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
        let name = |name: &str| match check {
            1 => format!("with `refines`, `{name}` must have the same kind of values here"),
            _ => format!("has a `refines`, so its `{name}` must have the same kind of values here"),
        };
        match (refused, found.as_slice()) {
            (None, []) => {}
            (Some(n), [message]) if message.contains(&name(n)) => {}
            _ => panic!("{refused:?} {found:?}\n{model}"),
        }
    }
    // Without `refines`, all kinds will do.
    let src = "const Boss = 1\nactor P count 2\ncheck:\n    Boss in {P[1], P[2]}\n";
    let parsed = qedo_core::refine::parse(src, Some(&load));
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
}
