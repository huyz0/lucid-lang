//! Contracts shared by the native checker and Studio's WebAssembly bindings.
use lucid_checker::{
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
        if !word.is_empty() {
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
    let pre="const Limit = 2\ntype Msg = Ping | Pong\nchannel net: Msg max 1\nvar x: bool = true\naction Go:\n    assert true\n";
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
    let src="actor A:\n    var flag: bool = false\n    timer delay: 0..2\n    def local = flag\n    action Run:\n        assert me.flag\n";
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
    let src="type Msg = Ping | Pong\nactor A (may crash, restart resetting flag):\n    var flag: bool = false\n    process:\n        if me.flag:\n            match Ping:\n                case Ping:\n                    then resume\n                case _:\n                    then waiting\n        else:\n            then skip\nexpect \"test\": always A is at resume\nview:\n    Msg as colours {Ping: \"blue\"}\n";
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
    let src="var x: bool = true\nview:\n    x as colours {true: \"blue\", -1: \"red\"}\n    group X = x\n    state when x as colour \"blue\"\ncheck:\n    engine fancy\n    strategy other\n    memory approximate\n";
    let mut models = compile(src, &lucid_core::parse(src).model).unwrap();
    let (r, graph) = report::run_interactive(models.pop().unwrap());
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
    let diags = lucid_checker::check(bad).err().unwrap();
    let errors: Value = serde_json::from_str(&json::editor_errors(bad, &diags)).unwrap();
    assert_eq!(errors["errors"][0]["line"], 3);
    assert!(errors["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("duplicate view group"));
    let ordinary="var state: bool = true\nview:\n    state as chip\n    group as card\n    show total = state\n";
    assert!(!lucid_core::parse(ordinary).has_errors());
}
