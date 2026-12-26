//! Contracts shared by the native checker and Studio's WebAssembly bindings.
use qedo_checker::{
    compile::{
        compile,
        references::{complete, resolve, Completions},
    },
    json, report,
};
use serde_json::Value;

fn query(source: &str) -> Completions {
    let (before, after) = source.split_once('|').unwrap();
    let text = format!("{before}cursor{after}");
    complete(&text, before.len(), before.len() + 6)
        .unwrap_or_else(|| panic!("no completion for {source:?}"))
}
fn names(q: &Completions) -> Vec<&str> {
    q.symbols.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn logical_lines_and_headers() {
    for (src, mode, word) in [
        ("|", "top", "actor"),
        ("var |", "name", ""),
        ("send |", "message", ""),
        ("actor A |", "modifier", "count"),
        ("actor A:\n    |", "actor", "timer"),
        ("monitor \"M\":\n    |", "monitor", "on"),
        ("view:\n    |", "view", "group"),
        ("check:\n    |", "check", "max depth"),
        ("action A:\n    match x:\n        |", "case", "case"),
        ("action A:\n    |", "statement", "pick"),
        ("actor A:\n    process:\n        |", "process", "loop"),
        ("var x: |", "type", "bool"),
        ("type X = |", "type", "bool"),
        ("def x = |", "expression", "not"),
        ("def x = a: |", "expression", "not"),
        ("send x on |", "channel", ""),
        ("receive x from |", "channel", ""),
        ("view:\n    x as |", "widget", "colours"),
        ("expect \"ok\": |", "property", "always"),
        ("send x |", "operator", "on"),
        ("receive x |", "operator", "from"),
        ("for x |", "operator", "in"),
        ("pick x |", "operator", "from"),
        ("channel net: Msg |", "operator", "max"),
        ("view:\n    x |", "operator", "as"),
        ("channel net |", "operator", "and"),
        ("let x = true |", "operator", "and"),
        ("send x on net |", "operator", "and"),
        ("receive x from net |", "operator", "and"),
        ("for x in domain |", "operator", "and"),
        ("pick x from domain |", "operator", "and"),
        ("assert x as |", "expression", "not"),
        ("actor A count 2 |", "operator", "and"),
        ("type X |", "operator", "and"),
        ("expect \"ok\" |", "expression", "not"),
    ] {
        let q = query(src);
        assert_eq!(q.context, mode, "{src}");
        if word == "in" {
            assert_eq!(q.keywords, ["in"]);
        } else if !word.is_empty() {
            assert!(q.keywords.contains(&word), "{src} {:?}", q.keywords);
        }
        assert!(!q.keywords.contains(&"else"), "{src}");
    }
    assert!(complete("ab", 1, 0).is_none());
    assert!(complete("foobar", 2, 6).is_none());
    let q = query("actor A:\n    process:\n        if true:\n            stop\n        |");
    assert!(q.keywords.contains(&"else"));
}

#[test]
fn candidates_are_filtered_by_use() {
    let pre = r#"const Limit = 2
type Msg = Ping | Pong
channel net: Msg max 1
var x: bool = true
action Go:
    assert true
"#;
    let get = |suffix: &str| {
        let (before, after) = suffix.split_once('|').unwrap();
        let from = pre.len() + before.len();
        complete(&format!("{pre}{before}{after}"), from, from).unwrap()
    };
    for (suffix, want) in [
        ("var y: |", vec!["Limit", "Msg"]),
        ("action Send:\n    send Ping on |", vec!["net"]),
        ("action Send:\n    send |", vec!["Ping", "Pong"]),
        ("action Read:\n    receive |", vec!["Ping", "Pong"]),
        ("action Read:\n    |", vec!["x"]),
        ("check:\n    |", vec!["Limit"]),
        (
            "view:\n    |",
            vec!["Go", "Limit", "Msg", "Ping", "Pong", "net", "x"],
        ),
    ] {
        assert_eq!(names(&get(suffix)), want, "{suffix}");
    }
    let q = get("action Update:\n    x = |");
    assert_eq!(q.expected.as_deref(), Some("bool"));
    assert_eq!(q.keywords, ["true", "false", "not"]);
    assert_eq!(names(&q), ["x", "Limit", "net"]);
    assert!(q.symbols[0].preferred);
    let q = get("def test = |");
    assert!(names(&q).contains(&"len"));
    assert!(!names(&q).contains(&"Go"));
    assert!(!q.keywords.contains(&"me"));
    let q = get("var msg: Msg = |");
    assert!(q.keywords.is_empty());
    assert_eq!(names(&q)[..2], ["Ping", "Pong"]);
    assert!(!names(&q).contains(&"len"));
}

#[test]
fn member_and_fallback_scopes() {
    let src = r#"actor A:
    var flag: bool = false
    timer delay: 0..2
    def local = flag
    action Run:
        assert me.flag
"#;
    for suffix in [
        "A.|",
        "action Act:\n    A.|",
        "def f = (A if true else A).|",
    ] {
        let q = query(&format!("{src}{suffix}"));
        assert_eq!(names(&q), ["Run", "delay", "flag"], "{suffix}");
        assert_eq!(q.keywords, ["id"]);
    }
    for suffix in [
        "    action Act:\n        if |",
        "    action Act:\n        assert (|",
        "    action Act:\n        assert [|",
        "    action Act:\n        assert {|",
    ] {
        let q = query(&format!("{src}{suffix}"));
        assert!(names(&q).contains(&"local"), "{suffix}");
        assert!(q.keywords.contains(&"me"));
    }
    let q = query("monitor \"M\":\n    var count: bool = false\n    assert |");
    assert!(names(&q).contains(&"count"));
    assert!(!q.keywords.contains(&"me"));
    let q=query("type Row = { owner: Client, active: bool }\ntype Alias = Row\nvar r: Alias = none\ndef get = r.|");
    assert_eq!(names(&q), ["active", "owner"]);
    assert_eq!(q.symbols[0].line, 1);
    let q=query("actor Client:\n    var x: bool = false\ntype Row = { active: bool, owner: Client }\nvar r: Row = none\ndef f = r.owner.|");
    assert_eq!(names(&q), ["x"]);
}

#[test]
fn declaration_and_use_spans() {
    let src = r#"type Msg = Ping | Pong
actor A (may crash, restart resetting flag):
    var flag: bool = false
    process:
        if me.flag:
            match Ping:
                case Ping:
                    then resume
                case _:
                    then waiting
        else:
            then skip
expect "test": always A is at resume
view:
    Msg as colours {Ping: "blue"}
"#;
    let refs = resolve(src).unwrap();
    let find = |name: &str| {
        refs.iter()
            .find(|s| &src[s.declaration.start as usize..s.declaration.end as usize] == name)
    };
    assert!(find("_").is_none());
    assert_eq!(find("flag").unwrap().uses.len(), 2);
    assert_eq!(find("Ping").unwrap().uses.len(), 3);
    assert_eq!(find("resume").unwrap().uses.len(), 1);
    assert_eq!(find("waiting").unwrap().kind, "then");
    assert_eq!(find("skip").unwrap().kind, "then");
    assert!(refs.iter().any(|s| s.kind == "property"));
    let src = "action A:\n    match (1, 2):\n        case (left, right): assert left < right";
    let refs = resolve(src).unwrap();
    assert_eq!(
        refs.iter()
            .filter(|s| s.kind == "local" && s.uses.len() == 1)
            .count(),
        2
    );
}

#[test]
fn interactive_states_and_diagnostics() {
    let src = r#"var x: bool = true
view:
    x as colours {true: "blue", -1: "red"}
    group X = x
    state when x as colour "blue"
check:
    engine fancy
    strategy other
    memory approximate
"#;
    let mut models = compile(src, &qedo_core::parse(src).model).unwrap();
    let (r, graph) = report::run_interactive(models.pop().unwrap(), &mut 0);
    let state: Value =
        serde_json::from_str(&json::editor_state(&r.model, &graph.unwrap().state(0))).unwrap();
    assert_eq!(state["globals"]["x"]["v"], true);
    let doc: Value = serde_json::from_str(&json::editor_document(src, &[r])).unwrap();
    let m = &doc["models"][0];
    assert_eq!(m["warnings"].as_array().unwrap().len(), 3);
    assert_eq!(m["warnings"][0]["line"], 7);
    assert_eq!(m["view"][0]["options"]["-1"], "red");
    assert_eq!(m["view"][0]["options"]["true"], "blue");
    let bad = "view:\n    group A = true\n    group A = false\n";
    let diags = qedo_checker::check(bad).err().unwrap();
    let errors: Value = serde_json::from_str(&json::editor_errors(bad, &diags)).unwrap();
    assert_eq!(errors["errors"][0]["line"], 3);
    assert!(errors["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("duplicate view group"));
}

#[test]
fn completions_keep_scope_during_recovery() {
    let src = r#"actor Client:
    var ready: bool = false
var clients: list of Client max 3 = []
def firstClient = clients[1]
"#;
    let q = query(&format!("{src}def f = firstClient.|"));
    assert_eq!(names(&q), ["ready"]);
    let q = query(&format!("{src}def f = clients[1].|"));
    assert_eq!(names(&q), ["ready"]);
    let q = query("actor A:\n    var ready: bool = false\n    action Run:\n        ready = me.|");
    assert_eq!(names(&q), ["Run", "ready"]);
    let q = query("var a: bool = false\nvar a: bool = true\ndef f = |");
    assert!(!names(&q).contains(&"a"));
    let q = query("var len: bool = true\ndef f = |");
    assert_eq!(q.symbols.iter().filter(|s| s.name == "len").count(), 1);
    assert!(q.symbols.iter().any(|s| s.name == "len" && s.kind == "var"));
    let q =
        query("actor Worker:\n    action Run:\n        let local = true\n        if (true) and |");
    assert!(names(&q).contains(&"local"));
    let q = query("actor Worker:\n    var flag: bool = false\n    process:\n        flag = |");
    assert_eq!(q.keywords, ["true", "false", "not"]);
    let q = query("def f = x + |\nvar later: bool = false");
    assert!(q.symbols.iter().any(|s| s.name == "later" && s.line == 2));
}

#[test]
fn settings_preserve_exact_warning_sites() {
    let src = r#"var active: bool = true
actor Server (may crash, may pause):
    var online: bool = false
expect "live": possible active
check:
    engine simulate
    memory exact
    strategy random
    ignore active
"#;
    let model = compile(src, &qedo_core::parse(src).model)
        .unwrap()
        .pop()
        .unwrap();
    assert!(matches!(
        model.settings.engine,
        qedo_checker::ir::Engine::Simulate
    ));
    assert!(model.actors[0].crashed.is_some());
    assert_eq!(model.settings.ignore.len(), 1);
    let texts = model
        .note_spans
        .iter()
        .map(|s| src[s.start as usize..s.end as usize].trim())
        .collect::<Vec<_>>();
    assert_eq!(texts, ["active"]);
}

#[test]
fn type_references_and_restart_keywords_are_distinct() {
    let source = r#"type Phase = Start | End
actor Worker (may crash, restart resetting flag):
    var flag: Phase = Start
    var resetting: bool = false
    var restart: bool = false
    var history: list of Phase max 3 = []
    action Reset:
        flag = End
"#;
    let groups = resolve(source).unwrap();
    let uses = |name: &str| {
        let symbol = groups
            .iter()
            .find(|s| &source[s.declaration.start as usize..s.declaration.end as usize] == name)
            .unwrap();
        symbol
            .uses
            .iter()
            .map(|span| span.start as usize)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        uses("Phase"),
        [
            source.find(": Phase").unwrap() + 2,
            source.find("of Phase").unwrap() + 3
        ]
    );
    assert_eq!(
        uses("flag"),
        [source.find("flag").unwrap(), source.rfind("flag").unwrap()]
    );
    assert!(uses("restart").is_empty());
    assert!(uses("resetting").is_empty());
}

/// Renaming finds what a `fair` line names, and tells the `k`s apart.
#[test]
fn fair_lines_name_actions_and_copies() {
    let source = "fair for each k in Kid where k != Kid[1]: k.Up or Kid[2].Up or Go\n\
        actor Kid count 2:\n    var n: 0..1 = 0\n    action Up:\n        n = 1\n\
        action Go(k: 1..2):\n    assert k > 0\n";
    let groups = resolve(source).unwrap();
    let uses = |declared: usize| {
        let symbol = groups
            .iter()
            .find(|s| s.declaration.start as usize == declared);
        let uses = symbol.unwrap().uses.iter();
        uses.map(|span| span.start as usize).collect::<Vec<_>>()
    };
    let at = |text: &str| source.find(text).unwrap();
    assert_eq!(uses(at("k in")), [at("k != "), at("k.Up")]);
    assert_eq!(uses(at("Up:")), [at("Up or"), at("Up or Go")]);
    assert_eq!(
        uses(at("Kid count")),
        [at("Kid where"), at("Kid[1]"), at("Kid[2]")]
    );
    assert_eq!(uses(at("Go(")), [at("Go\n")]);
    assert_eq!(uses(at("k: 1")), [at("k > 0")]);
}

#[test]
fn incomplete_message_and_channel_arguments_keep_actor_scope() {
    let pre = r#"actor A:
    var flag: bool = false
    process:
        let local = flag
"#;
    for line in [
        "send Ping(|",
        "broadcast Ping(|",
        "receive Ping(|",
        "send Ping on net[|",
        "receive Ping from net[|",
    ] {
        let q = query(&format!("{pre}        {line}"));
        assert!(names(&q).contains(&"local"), "{line}");
    }
}

#[test]
fn internal_spellings_are_not_reserved_names() {
    let q = query("var __probe: bool = true\nvar __qedo_cursor: bool = true\ndef f = |");
    assert!(names(&q).contains(&"__probe"));
    assert!(names(&q).contains(&"__qedo_cursor"));
    let empty = query("def f = |");
    assert!(!names(&empty).contains(&"__probe"));
    assert!(!names(&empty).contains(&"__qedo_cursor"));
}

/// The explorer in Studio follows steps, whatever the rules need.
#[test]
fn an_interactive_check_keeps_every_step() {
    let src = "var x: 0..99 = 0\naction Up:\n    when x < 99\n    x += 1\n";
    let mut models = compile(src, &qedo_core::parse(src).model).unwrap();
    let (_, graph) = report::run_interactive(models.pop().unwrap(), &mut 0);
    assert_eq!(graph.unwrap().out(98)[0].to, 99);
}

/// A `then` in one branch does not end the names of another.
#[test]
fn uses_in_every_branch() {
    let source = "var x: 0..3 = 0\nactor P:\n    process:\n        pick kind from 0..1\n\
                  \x20       if kind == 1:\n            then b\n        elif kind == 0:\n            x = kind\n\
                  \x20       else:\n            x = kind\n        match x:\n            case 1:\n                x = kind\n";
    let uses = |source: &str| {
        let groups = resolve(source).unwrap();
        let name = |s: &qedo_core::Span| &source[s.start as usize..s.end as usize];
        let found = groups.iter().find(|s| name(&s.declaration) == "kind");
        found.unwrap().uses.len()
    };
    // The last one is after the step that `then` ends.
    assert_eq!(uses(source), 4);
    let cases = "var x: 0..3 = 0\nactor P:\n    process:\n        pick kind from 0..1\n\
                 \x20       match kind:\n            case 1:\n                then b\n            case _:\n\
                 \x20               x = kind\n        x = kind\n";
    assert_eq!(uses(cases), 2);
}

#[test]
fn a_message_in_a_rule_uses_the_values_around_it() {
    let source = r#"type M = Hi(n: 0..1)
channel c: M max 1
actor A:
    action Send:
        send Hi(n: 1) on c
    on Hi(n: v) from c:
        assert v == 1
expect "each": for each v in 0..1: never (A receives Hi(n: v))
expect "all": always (all w in 0..1: not (last step is A receives Hi(n: w)))
expect "own": always not (last step is A receives Hi(n: k) and k == 0)
"#;
    let groups = resolve(source).unwrap();
    let uses = |at: usize| {
        let s = groups.iter().find(|s| s.declaration.start as usize == at);
        s.map(|s| s.uses.iter().map(|u| u.start as usize).collect::<Vec<_>>())
    };
    let each = source.find("each v").unwrap() + 5;
    let sent = source[each..].find("(n: v").unwrap() + each + 4;
    assert_eq!(uses(each), Some(vec![sent]));
    let all = source.find("all w").unwrap() + 4;
    assert_eq!(uses(all), Some(vec![source.find("(n: w").unwrap() + 4]));
    // A name without a value is set by the message.
    let own = source.find("(n: k").unwrap() + 4;
    assert_eq!(uses(own), Some(vec![source.find("k ==").unwrap()]));
}

#[test]
fn the_copy_of_an_event_is_a_name_for_its_message() {
    let source = r#"use "lock.qed" as Lock
type M = Hi(n: 0..1)
channel c: M max 1
const one = 1
actor A count 2:
    var k: 0..1 = 0
    action Send:
        send Hi(n: 1) on c
    on Hi(n: v) from c:
        assert v == 1
expect "m": never (A[p] receives Hi(n: p))
expect "s": never (A[q].Send then A[one].Send)
monitor "w":
    var s: 0..2 = 0
    on A[r] receives _:
        s = r
    on A[s] receives Hi(n: s):
        assert s == 1
    on [A[s].k == 0]:
        s = 2
    on Lock.A[l] receives Hi(n: l):
        assert l == 1
monitor "own":
    var A: map 1..2 to B = {i: B for i in 1..2}
    var u: 1..2 = 1
    on A[u] receives Hi(n: u):
        assert u == 1
"#;
    let groups = resolve(source).unwrap();
    let uses = |at: usize| {
        let s = groups.iter().find(|s| s.declaration.start as usize == at);
        s.map(|s| s.uses.iter().map(|u| u.start as usize).collect::<Vec<_>>())
    };
    let find = |s: &str| source.find(s).unwrap();
    assert_eq!(uses(find("A[p]") + 2), Some(vec![find("(n: p") + 4]));
    assert_eq!(uses(find("A[q]") + 2), Some(vec![]));
    assert_eq!(uses(find("A[one]") + 2), None);
    assert_eq!(uses(find("one =")), Some(vec![find("A[one]") + 2]));
    // A new name, also where a variable has it.
    let own = vec![find("(n: s") + 4, find("s == 1")];
    assert_eq!(uses(find("A[s]") + 2), Some(own));
    // A condition reads the variable.
    let read = vec![find("s = r"), find("A[s].k") + 2, find("s = 2")];
    assert_eq!(uses(find("s: 0..2")), Some(read));
    let own = vec![find("(n: l") + 4, find("l == 1")];
    assert_eq!(uses(find("A[l]") + 2), Some(own));
    // `A` is a variable here, so only the message sets a name.
    assert_eq!(uses(find("u: 1..2")), Some(vec![find("A[u]") + 2]));
    assert_eq!(uses(find("(n: u") + 4), Some(vec![find("u == 1")]));
    assert_eq!(uses(find("A[r]") + 2), Some(vec![find("s = r") + 4]));
}

#[test]
fn each_member_of_a_monitor_has_its_own_names() {
    let source = r#"type M = Hi(n: 1..2)
channel c: M max 1
actor A count 2:
    action Send:
        send Hi(n: 1) on c
monitor "v":
    var p: 1..2 = 1
    assert last step is A receives Hi(n: p) implies p > 0
    assert p != 0
    on A[p] receives _:
        assert p < 3
"#;
    let groups = resolve(source).unwrap();
    let uses = |at: usize| {
        let s = groups.iter().find(|s| s.declaration.start as usize == at);
        s.map(|s| s.uses.iter().map(|u| u.start as usize).collect::<Vec<_>>())
    };
    let find = |s: &str| source.find(s).unwrap();
    assert_eq!(uses(find("(n: p") + 4), Some(vec![find("p > 0")]));
    assert_eq!(uses(find("p: 1..2")), Some(vec![find("p != 0")]));
    assert_eq!(uses(find("A[p]") + 2), Some(vec![find("p < 3")]));
}

#[test]
fn a_name_in_one_event_is_not_for_the_others() {
    let source = r#"type M = Hi(n: 0..1)
channel c: M max 1
var x: 0..1 = 0
actor A:
    action Send:
        send Hi(n: 1) on c
    on Hi(n: v) from c:
        assert v == 1
expect "e": never (A.Send then, without A receives Hi(n: x), A.Send then [x == 1])
"#;
    let groups = resolve(source).unwrap();
    let uses = |at: usize| {
        let s = groups.iter().find(|s| s.declaration.start as usize == at);
        s.map(|s| s.uses.iter().map(|u| u.start as usize).collect::<Vec<_>>())
    };
    let find = |s: &str| source.find(s).unwrap();
    assert_eq!(uses(find("x: 0..1")), Some(vec![find("x ==")]));
    // The event after `without` counts too, and has a name of its own.
    assert_eq!(uses(find("(n: x") + 4), Some(vec![]));
    let sends = [find("A.Send") + 2, source.rfind("A.Send").unwrap() + 2];
    assert_eq!(uses(find("Send:")), Some(sends.to_vec()));
}

#[test]
fn only_a_copy_of_an_actor_names_the_message() {
    let source = r#"type M = Hi(n: 1..2)
type Colour = red | green
channel c: M max 1
var q: map 1..2 to A = {i: A[i] for i in 1..2}
actor A count 2:
    action Send:
        send Hi(n: 1) on c
actor B in Colour:
    var x: 0..1 = 0
const Names = {ana, ben}
actor D in Names:
    var x: 0..1 = 0
var k: 1..2 = 1
expect "constant": always not (last step is D[ana] receives _ and D[ana].x == 1)
expect "local": always (all A in {q}: not (last step is A[1] receives Hi(n: _)))
expect "map": always not (last step is q[k] receives Hi(n: k) and k == 1)
expect "hidden": always all A in {q}: not (last step is A[j] receives Hi(n: j) and j == 2)
expect "literal": always not (last step is B[red] receives _)
expect "variable": always (last step is A[k] receives _ implies k > 0)
monitor "m":
    var v: 1..2 = 1
    assert last step is A[v] receives _ implies v > 0
"#;
    let groups = resolve(source).unwrap();
    let uses = |at: usize| {
        let s = groups.iter().find(|s| s.declaration.start as usize == at);
        s.map(|s| s.uses.iter().map(|u| u.start as usize).collect::<Vec<_>>())
    };
    let find = |s: &str| source.find(s).unwrap();
    // `q` is no actor: the message has a name of its own.
    assert_eq!(uses(find("(n: k") + 4), Some(vec![find("k == 1")]));
    let read = vec![find("q[k]") + 2, find("A[k]") + 2, find("k > 0")];
    assert_eq!(uses(find("k: 1..2")), Some(read));
    // This `A` is the name of `all`, so its index sets nothing.
    assert_eq!(uses(find("A[j]") + 2), None);
    assert_eq!(uses(find("(n: j") + 4), Some(vec![find("j == 2")]));
    // A value of a constant set has no declaration, and sets nothing either.
    assert_eq!(uses(find("D[ana]") + 2), None);
    // A variable of the monitor, read in an `assert`.
    let read = vec![find("A[v]") + 2, find("v > 0")];
    assert_eq!(uses(find("v: 1..2")), Some(read));
    assert_eq!(uses(find("red | green")), Some(vec![find("B[red]") + 2]));
}
