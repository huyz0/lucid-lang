//! `refines`: what it stands for, as text.
//!
//! Each file in `tests/refine` holds a simpler model, a line of `=====`, a
//! detailed model that refines it, and after another line what
//! [`qedo_core::refine::parse`] makes of it. `UPDATE_GOLDEN=1` writes the
//! last part.

use qedo_core::ast::ItemKind;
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

/// The rules for a `refines` in a module are those that the whole model would
/// get if it said the same itself, whatever `with` and `is` replace.
#[test]
fn refines_in_a_module() {
    let simple = "const Boss = 1
const Names = {ana, ben}
type Slot = 0..2
type Rec = {a: Slot}
type Col = red | green
type Seen = {who: Client, all: list of set of Client max 2, by: map Client to Slot, two: (Client or none, Slot)}
var held: Slot = 0
var one: Rec = Rec {a: 0}
actor Client count 2:
    var got: Slot = 0
    action Go(n: Slot):
        when n <= Boss and len([n]) == 1
        held = n
        got = n
actor Other count 2:
    action Same(c: Client):
        when c != me
        held = 0
actor Named in Names:
    process:
        held = 1
        then rest
        held = 0
expect \"small\": always held <= 2
expect \"M.low\": always held <= 2
expect \"can\": possible held == 2
";
    let module = format!("{simple}refines \"simple.qed\" (progress)\n");
    let load = |path: &str| match path {
        "dir/module.qed" => Ok(module.clone()),
        "dir/simple.qed" => Ok(simple.to_owned()),
        "outer.qed" => {
            Ok("const Top = 1\nuse \"dir/module.qed\" as In with Boss = Top\n".to_owned())
        }
        "more.qed" => Ok("var held: 0..2 = 0
var other: 0..2 = 0
var extra: 0..2 = 0
actor P in {ana, ben}
refines \"few.qed\" where held means other
"
        .into()),
        "few.qed" => Ok("var held: 0..2 = 0\n".into()),
        "lost.qed" => Ok("var x: 0..2 = 0\nrefines \"few.qed\"\n".into()),
        "wrong.qed" => Ok("refines \"none.qed\"\n".into()),
        "far.qed" => Ok("use \"wrong.qed\" as W\n".into()),
        _ => Err("no such file".into()),
    };
    let outside = "const Kids = {cy, dan}
type Kid = cy | dan
type Pair = {a: M.Slot}
type Same = Pair
type Level = 0..2
type Short = {a: bool}
actor Server count 2:
    var got: 0..2 = 0
var taken: 0..2 = 0
";
    let model = |with: &str| format!("use \"dir/module.qed\" as M{with}\n{outside}");
    let rules = |src: &str| {
        let parsed = qedo_core::refine::parse(src, Some(&load));
        let mut names = vec![];
        for item in &parsed.model.items {
            if let ItemKind::Expect { name, .. } = &item.kind {
                names.push(name.value.clone());
            }
        }
        let errors = parsed.diagnostics.iter();
        let errors = errors.map(|d| (d.message.clone(), d.help.clone()));
        (names, errors.collect::<Vec<_>>())
    };
    let (names, errors) = rules(&model(""));
    assert_eq!(errors, []);
    let all = [
        "small (M)",
        "M.low (M)",
        "starts like simple.qed (M)",
        "each step is a step of simple.qed (M)",
        "Client.Go happens as in simple.qed (M)",
        "Other.Same happens as in simple.qed (M)",
        "Named happens as in simple.qed (M)",
        "small (simple.qed) (M)",
        "M.low (simple.qed) (M)",
    ];
    assert_eq!(names, all);
    let (names, errors) = rules("use \"outer.qed\" as Out with Top = 2\n");
    assert_eq!(errors, []);
    let inside = all.map(|name| name.replace("(M)", "(In) (Out)"));
    assert_eq!(names, inside);

    let fine = [
        " with Boss = 2",
        " with Boss = Server[1]",
        " with held = taken",
        " with Slot = Level",
        " with Rec = Pair",
        " with Rec = Same",
        "\nactor P is M.Client",
        "\nactor P count 3 is M.Client",
        "\nactor P is M.Named",
        "\nactor P in {1, 2} is M.Client",
        " with Other = Server\nactor P is M.Client",
        " with Client = Server",
    ];
    for with in fine {
        let (names, errors) = rules(&model(with));
        assert_eq!((names.len(), errors), (all.len(), vec![]), "{with}");
    }
    let copies = "`refines` does not support a comparison of copies of an actor with ids that \
                  they do not equal";
    let refused = [
        (" with Client = Server, Other = Server", copies),
        (" with Other = P\nactor P is M.Client", copies),
        (" with Col = Kid", "simple.qed declares `M.Col` differently"),
        (
            " with Rec = Short",
            "simple.qed declares `M.Rec` differently",
        ),
        ("\ndef len(x: int) = x", "`len` is built in here"),
    ];
    for (with, message) in refused {
        let (_, errors) = rules(&model(with));
        let found = errors.iter().any(|(m, _)| m.contains(message));
        assert!(found, "{with}: {errors:?}");
    }
    let (_, errors) = rules(&model(" with Col = Kid"));
    let help = "the file is fine alone, but not with what `M` is given here";
    assert_eq!(errors[0].1.as_deref(), Some(help));
    // A meaning that the module gives itself, and a variable that only it has.
    let more = "use \"more.qed\" as M with held = a, extra = b\nvar a: 0..2 = 0\nvar b: 0..2 = 0\n";
    let parsed = qedo_core::refine::parse(more, Some(&load));
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let text = qedo_core::outline(&parsed.model);
    assert!(text.contains("(== M.other 0)"), "{text}");
    // A mistake in a module is reported in the words of the module.
    let (_, errors) = rules("use \"lost.qed\" as M\n");
    let message =
        "lost.qed, line 2: `refines` does not say what the variable `held` of few.qed means";
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, message);
    // What a file that cannot be read declares is not known.
    let given = "use \"no.qed\" as X\nuse \"more.qed\" as M with P = X.P\n";
    let (_, errors) = rules(given);
    assert_eq!(errors.len(), 1, "{errors:?}");
    // It is reported once.
    let (_, errors) = rules("use \"far.qed\" as F\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].0.contains("no such file"), "{errors:?}");
}

/// The rules hold for each value that `check` tries.
#[test]
fn refines_with_values_to_check() {
    let load = |_: &str| {
        Ok("const Boss = 1
var held: 0..2 = 0
actor Client count 2:
    action Go:
        when Boss == 1 or me == Client[1]
        held = 1
"
        .to_owned())
    };
    let rules = |value: &str, check: &str| {
        let src = format!(
            "const Boss = {value}
const Few = {{Server[1], Server[2]}}
var held: 0..2 = 0
actor Server count 2:
    action Go:
        held = 1
refines \"simple.qed\" where Client means Few
check:
    {check}
"
        );
        let parsed = qedo_core::refine::parse(&src, Some(&load));
        let error = parsed.diagnostics.first().map(|d| d.message.clone());
        let ItemKind::Expect { formula, name } = &parsed.model.items.last().unwrap().kind else {
            return (error, false);
        };
        // A check of the kinds is at the empty place before the name.
        let empty = name.span.start;
        let kinds = format!("{formula:?}").contains(&format!("{empty}..{empty}"));
        (error, kinds)
    };
    assert_eq!(rules("1", "int in 0..3"), (None, false));
    assert_eq!(rules("1", "Boss in 1..3"), (None, false));
    assert_eq!(rules("1", "Boss in {1, 2}"), (None, false));
    assert_eq!(rules("1", "Boss in {1, ana}"), (None, true));
    assert_eq!(rules("1", "Boss in {x | x in {ana}}"), (None, true));
    assert_eq!(rules("1", "Other in {ana}"), (None, false));
    // Another number, and what has no kind.
    assert_eq!(rules("1", "Boss in {2, none}"), (None, true));
    assert_eq!(rules("none", "Boss in {1, 2}"), (None, true));
    // The same copies, in another order, and other ones.
    let many = "Few in {{Server[2], Server[1]}, {Server[1]}}";
    assert_eq!(rules("1", many), (None, false));
    let (error, _) = rules("1", "Few in {{1, 2}}");
    let message = "it is not clear which copies of `Server` `Client` means";
    assert_eq!(error.as_deref(), Some(message));
}

/// A type with an actor in it is the same if the actor only has another name.
#[test]
fn types_with_actors_of_other_names() {
    let load = |_: &str| {
        Ok(
            "actor Client count 2\ntype Seen = {who: Client}\nvar seen: Seen or none = none\n"
                .into(),
        )
    };
    let differs = |means: &str| {
        let src = format!(
            "const Names = {{ana, ben}}
actor Server count 2
type Seen = {{who: {means}}}
var seen: Seen or none = none
refines \"simple.qed\" where Client means {means}
"
        );
        let parsed = qedo_core::refine::parse(&src, Some(&load));
        let found: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
        match found.as_slice() {
            [] => false,
            [one] => {
                let why = "it uses `Client`, which is something else here";
                assert_eq!(
                    *one,
                    &format!("simple.qed declares `Seen` differently: {why}")
                );
                true
            }
            _ => panic!("{found:?}"),
        }
    };
    assert!(!differs("Server"));
    assert!(differs("Names"));

    // A range that uses the actor needs the same name in both.
    let simple = "actor Client count 2\ntype Tally = {n: 0..len(Client)}\n";
    let load = |_: &str| Ok(format!("{simple}var tally: Tally or none = none\n"));
    let src = "actor Server count 2\ntype Tally = {n: 0..len(Server)}\n\
               var tally: Tally or none = none\n\
               refines \"simple.qed\" where Client means Server\n";
    let parsed = qedo_core::refine::parse(src, Some(&load));
    let found: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
    let why = "it uses `Client`, which is something else here";
    assert_eq!(
        found,
        [&format!("simple.qed declares `Tally` differently: {why}")]
    );
}

/// Types are the same if they have the same values, whatever names they go by.
#[test]
fn types_by_what_they_are() {
    // What the simpler model declares, the detailed one, and what differs.
    let cases = [
        ("type S = 0..2\ntype R = {a: S}", "type S = 0..2\ntype R = {a: S}", None),
        ("type S = 0..2\ntype R = {a: S}", "type O = 0..2\ntype S = O\ntype R = {a: O}", None),
        ("type S = 0..2\ntype R = {a: S}", "type S = 0..2\ntype R = {a: 0..2}", None),
        (
            "type S = 0..2\ntype T = (S, S)\ntype R = {a: list of set of T max 2, b: map S to (T or none)}",
            "type S = 0..2\ntype T = (S, 0..2)\ntype R = {a: list of set of (0..2, S) max 2, b: map 0..2 to (T or none)}",
            None,
        ),
        // Another range, also of a type that another one uses.
        ("type R = {a: 0..2}", "type R = {a: 0..3}", Some("`R` differently")),
        (
            "type S = 0..2\ntype T = set of S\ntype R = {a: T}",
            "type S = 0..3\ntype T = set of S\ntype R = {a: T}",
            Some("`R` differently: it uses `S`, which is something else here"),
        ),
        ("type R = {a: list of 0..1 max 2}", "type R = {a: list of 0..1 max 1}", Some("`R` differently")),
        // A name for a type that nothing uses may differ.
        ("type S = 0..2\ntype R = {a: 0..1}", "type S = 0..3\ntype R = {a: 0..1}", None),
        // Records by another name.
        ("type R = {a: 0..1}\ntype Q = {r: R}", "type O = {a: 0..1}\ntype R = O\ntype Q = {r: O}", None),
        (
            "type R = {a: 0..1}\ntype Q = {r: R}",
            "type O = {a: 0..1}\ntype R = {a: 0..1}\ntype Q = {r: O}",
            Some("`Q` differently"),
        ),
        (
            "type R = {a: 0..1}\ntype Q = {r: R}",
            "type R = {a: 0..2}\ntype Q = {r: R}",
            Some("`Q` differently: it uses `R`, which is something else here"),
        ),
        ("type U = no | yes(r: 0..1)", "type U = no | yes(r: 0..2)", Some("`U` differently")),
        ("type R = {a: 0..1}", "const Few = {0, 1}\ntype R = Few", Some("`R` differently")),
        ("type R = {a: 0..1}", "type R = {b: 0..1}", Some("`R` differently")),
        ("type R = {a: 0..1}", "type R = {a: 0..1, b: 0..1}", Some("`R` differently")),
        ("type R = {a: 0..1}", "type R = no | yes(a: 0..1)", Some("`R` differently")),
        ("type U = no | yes", "type U = no | yes | maybe", Some("`U` differently")),
        ("type U = no | yes", "type U = no | maybe", Some("`U` differently")),
        ("type R = {a: (bool, bool)}", "type R = {a: (bool, bool, bool)}", Some("`R` differently")),
        ("type R = {a: 0..2}", "type R = {a: 1..2}", Some("`R` differently")),
        ("type R = {a: map bool to 0..1}", "type R = {a: map 0..1 to 0..1}", Some("`R` differently")),
        ("type R = {a: map bool to 0..1}", "type R = {a: map bool to bool}", Some("`R` differently")),
        ("type R = {a: set of bool}", "type R = {a: set of 0..1}", Some("`R` differently")),
        ("type R = {a: list of bool max 1}", "type R = {a: list of int max 1}", Some("`R` differently")),
        ("type R = {a: bool or none}", "type R = {a: bool}", Some("`R` differently")),
        // `S` is another type here, but that makes no difference in `R`.
        (
            "type S = 0..1\ntype R = {a: S, b: 0..2}",
            "type S = 0..5\ntype R = {a: 0..1, b: 0..3}",
            Some("`R` differently"),
        ),
        (
            "type S = 0..1\ntype R = {a: S, b: 0..2}",
            "type S = 0..5\ntype R = {a: 0..1, b: 0..2}",
            None,
        ),
        (
            "type R = {a: 0..1}\ntype O = R\ntype Q = {r: O}",
            "type O = {a: 0..1}\ntype R = O\ntype Q = {r: O}",
            None,
        ),
        // A range that uses a type.
        (
            "type S = 0..1\ntype R = {a: 0..len(S)}",
            "type S = 0..1\ntype R = {a: 0..len(S)}",
            None,
        ),
        (
            "type S = 0..1\ntype R = {a: 0..len(S)}",
            "type S = 0..3\ntype R = {a: 0..len(S)}",
            Some("`R` differently: it uses `S`, which is something else here"),
        ),
        (
            "type P = {b: bool}\ntype O = P\ntype R = {a: 0..len(O)}",
            "type O = {b: bool}\ntype P = O\ntype R = {a: 0..len(O)}",
            None,
        ),
        (
            "type P = {b: bool}\ntype O = P\ntype R = {a: 0..len(O)}",
            "type O = {b: bool}\ntype P = {b: bool}\ntype R = {a: 0..len(O)}",
            Some("`R` differently: it uses `O`, which is something else here"),
        ),
        (
            "const Few = {0, 1}\ntype O = Few\ntype R = {a: 0..len(O)}",
            "const Few = {0, 1}\ntype O = Few\ntype R = {a: 0..len(O)}",
            None,
        ),
        // A constant can be a type in the other model.
        (
            "type Ids = 1..2\ntype R = {a: Ids}",
            "const Ids = 1..2\ntype R = {a: Ids}",
            Some("`R` differently: it uses `Ids`, which is a constant here"),
        ),
        ("const Ids = 1..2\ntype R = {a: Ids}", "type Ids = 1..2\ntype R = {a: Ids}", None),
        ("const Ids = 1..2\ntype R = {a: Ids}", "type Ids = 1..2\ntype R = {a: 0..2}", Some("`R` differently")),
        ("const Ids = 1..2\ntype R = {a: Ids}", "const Ids = 1..2\ntype R = {a: 1..2}", Some("`R` differently")),
        // Other names for the same record or constant are not what differs.
        (
            "type R = {a: 0..1}\ntype O = R\ntype Q = {r: O, b: 0..1}",
            "type R = {a: 0..1}\ntype O = R\ntype Q = {r: O, b: 0..2}",
            Some("`Q` differently"),
        ),
        (
            "const Few = {0, 1}\ntype O = Few\ntype Q = {r: O, b: 0..1}",
            "const Few = {0, 1}\ntype O = Few\ntype Q = {r: O, b: 0..2}",
            Some("`Q` differently"),
        ),
        // `N means N` says nothing new.
        ("const N = 2\ntype R = {a: 0..N}", "const N = 2\ntype R = {a: 0..N}", None),
        // A field that has the name of a constant with a meaning.
        ("const n = 2\ntype R = {n: 0..2}", "type R = {n: 0..2}", None),
        (
            "const n = 2\ntype R = {a: 0..n}",
            "const n = 2\ntype R = {a: 0..n}",
            Some("`R` differently: it uses `n`, which is something else here"),
        ),
        (
            "const n = 2\ntype R = {a: 0..n}",
            "type R = {a: 0..2}",
            Some("`R` differently: it uses `n`, which is something else here"),
        ),
        (
            "const n = 2\ntype R = {a: list of bool max n}",
            "const n = 2\ntype R = {a: list of bool max n}",
            Some("`R` differently: it uses `n`, which is something else here"),
        ),
    ];
    for (simple, detailed, refused) in cases {
        let load = |_: &str| Ok(format!("{simple}\nvar x: 0..1 = 0\n"));
        let same = simple.contains("const N");
        let means = if same {
            " where N means N"
        } else if simple.contains("const n") {
            " where n means 2"
        } else {
            ""
        };
        let src = format!("{detailed}\nvar x: 0..1 = 0\nrefines \"simple.qed\"{means}\n");
        let parsed = qedo_core::refine::parse(&src, Some(&load));
        let found: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
        let wanted = refused.map(|what| format!("simple.qed declares {what}"));
        assert_eq!(found, wanted.iter().collect::<Vec<_>>(), "{src}");
    }
}

/// Advice that can be followed: a module cannot say what an actor that takes
/// the place of its own does.
#[test]
fn a_meaning_that_a_module_cannot_give() {
    let actor = "actor Boss:\n    var got: 0..1 = 0\n";
    let load = |path: &str| {
        Ok(match path {
            "m.qed" => format!("{actor}refines \"simple.qed\"\n"),
            _ => actor.to_owned(),
        })
    };
    let src = "use \"m.qed\" as M with Boss = Other\nactor Other\n";
    let parsed = qedo_core::refine::parse(src, Some(&load));
    let help = "the file is fine alone, but not with what `M` is given here: what takes the \
                place of an actor needs its variables and steps too";
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
    assert_eq!(parsed.diagnostics[0].help.as_deref(), Some(help));
}

/// Types that are written out in other places, and very often. Each level has
/// the one below twice, so there are far more ways through it than types.
#[test]
fn types_with_many_parts() {
    let deep = |names: [&str; 2], last: &str| {
        let mut src = format!("type T0 = {last}\n");
        for i in 1..40 {
            let [a, b] = names.map(|n| n.replace('#', &(i - 1).to_string()));
            src += &format!("type S{i} = ({a}, {b})\ntype T{i} = (S{i}, S{i})\n");
        }
        src + "type R = {all: T39}\nvar x: 0..1 = 0\n"
    };
    let errors = |simple: String, detailed: String| {
        let load = |_: &str| Ok(simple.clone());
        let src = detailed + "refines \"simple.qed\"\n";
        let parsed = qedo_core::refine::parse(&src, Some(&load));
        let found = parsed.diagnostics.iter().map(|d| d.message.clone());
        found.collect::<Vec<_>>()
    };
    let one = |last| deep(["T#", "T#"], last);
    assert_eq!(errors(one("0..1"), one("0..1")), [""; 0]);
    let differs = "simple.qed declares `R` differently: it uses `T0`, which is something else here";
    assert_eq!(errors(one("0..1"), one("0..2")), [differs]);
}

/// An actor that `with` replaces stands for the simpler model's constant of that
/// name, as the actor of the module does.
#[test]
fn an_actor_for_a_constant_in_a_module() {
    let action = "var x: Few or none = none\naction Go(n: Few):\n    x = n\n";
    let load = |path: &str| match path {
        "module.qed" => Ok(format!(
            "actor Few count 2\n{action}refines \"simple.qed\"\n"
        )),
        "simple.qed" => Ok(format!("const Few = {{1, 2}}\n{action}")),
        _ => Err("no such file".into()),
    };
    let step = |src: &str| {
        let parsed = qedo_core::refine::parse(src, Some(&load));
        assert_eq!(parsed.diagnostics, []);
        let rules = qedo_core::outline(&parsed.model);
        let step = rules.lines().find(|line| line.contains("each step is"));
        step.unwrap().to_owned()
    };
    let alone = step("use \"module.qed\" as M\n");
    let given = step("actor Server count 2\nuse \"module.qed\" as M with Few = Server\n");
    assert!(alone.contains("in M.Few]"), "{alone}");
    assert_eq!(given, alone.replace("M.Few", "Server"));
}

/// A value gets deeper with each assignment that uses it.
#[test]
fn values_that_get_deep() {
    let errors = |parts: usize| {
        let line = |parts| format!("    x = x{}\n", " + 1".repeat(parts));
        let simple = format!(
            "var x: int = 0\naction Up:\n    when x == 0\n{}{}",
            line(500),
            line(parts)
        );
        let src = "var x: int = 0\nrefines \"simple.qed\"\n";
        let parsed = qedo_core::refine::parse(src, Some(&load(&simple)));
        let all = parsed.diagnostics.into_iter().map(|d| d.message);
        all.collect::<Vec<_>>()
    };
    // Code that is not optimized needs more room than a test has.
    let work = move || {
        // The variable itself, before the step, is two more levels.
        assert_eq!(errors(598), [""; 0]);
        assert_eq!(
            errors(599),
            ["simple.qed, line 5: `refines` does not support values that grow this deep"]
        );
    };
    let thread = std::thread::Builder::new().stack_size(256 << 20);
    thread.spawn(work).unwrap().join().unwrap();
}
