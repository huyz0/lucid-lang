use qedo_core::{
    ast::{ActorItem, ItemKind},
    lexer::TokenKind,
    parse,
};

#[test]
fn annotations_keep_declaration_and_argument_spans() {
    assert_eq!(TokenKind::AtSign.describe(), "'@'");
    let src = r#"# π
@location("src", package="bank")
@location("lib")
@location(package="external")
@bind("Bank")
@reset("init")
@observe("balances")
model "Bank"
@field("from")
var x: 0..2 = 2
@bind("Teller")
actor Clerk:
    @ignore
    var other: bool = false
    @bind("Bank.java","Bank.withdraw")
    @commit("return")
    action debit:
        x -= 1
action tick:
    x = 0
"#;
    let p = parse(src);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let m = p.model;
    assert_eq!(m.annotations.len(), 5);
    let header = m.annotations_for(m.items[0].span);
    assert_eq!(header.len(), 6);
    assert_eq!(
        &src[header[0].span.range()],
        r#"@location("src", package="bank")"#
    );
    let (key, val) = &header[0].args[1];
    assert_eq!(&src[key.as_ref().unwrap().span.range()], "package");
    assert_eq!(&src[val.span.range()], r#""bank""#);
    assert_eq!(val.value, "bank");
    let ItemKind::Actor(actor) = &m.items[2].kind else {
        panic!()
    };
    let ActorItem::Action(action) = &actor.items[1] else {
        panic!()
    };
    assert!(src[action.span.range()].starts_with("action debit"));
    assert_eq!(
        m.annotations_for(action.span)[0].args[1].1.value,
        "Bank.withdraw"
    );
    assert!(m.annotations_for(m.items[3].span).is_empty());
    assert!(!parse("@location(url=\"https://offline.invalid\")\nmodel \"M\"").has_errors());
}

#[test]
fn invalid_annotations_have_local_diagnostics() {
    for (header, message) in [
        ("@bind", "invalid arguments"),
        ("@bind()", "invalid arguments"),
        ("@unknown(\"x\")", "unknown annotation"),
        ("@field(\"x\")", "cannot annotate"),
        ("@ignore", "cannot annotate"),
        ("@commit(\"return\")", "cannot annotate"),
        ("@bind(\"a\")\n@bind(\"a\")", "duplicate @bind"),
        ("@location(url=\"a\", package=\"b\")", "invalid arguments"),
        ("@location(path=\"a\")", "invalid arguments"),
        ("@reset(\" \")", "empty annotation"),
        ("@observe(named=\"x\")", "invalid arguments"),
        ("@action(\"a\", \"b\")", "cannot annotate"),
        ("@action(\"a\")", "invalid arguments"),
        ("@action(\"a\", \"b\", \"c\")", "invalid arguments"),
        ("@action(\"a\", to=\"b\")", "invalid arguments"),
        ("@action(\"a\", \"\")", "empty annotation"),
    ] {
        let p = parse(&format!("{header}\nmodel \"M\"\n"));
        assert!(
            p.diagnostics.iter().any(|d| d.message.contains(message)),
            "{header}: {:?}",
            p.diagnostics
        );
        assert_eq!(p.model.items.len(), 1);
    }
    for bad in [
        "@",
        "@bind(\"x\") model \"M\"",
        "@location(3)",
        "@location(name)",
        "@ignore(\"x\")\nvar x: bool",
        "@ignore\n@field(\"x\")\nvar x: bool",
        "@observe(\"x\")\nvar x: bool",
        "@location(\"x\")\nvar x: bool",
        "@bind(\"x\")\nvar x: bool",
        "@reset(\"x\")\naction act:\n    when true",
        "@bind(\"dangling\")",
        "@bind(\"x\",)\nmodel \"M\"",
    ] {
        assert!(parse(bad).has_errors(), "{bad}");
    }
}

#[test]
fn actions_of_a_module_are_named_before_its_use_or_an_actor() {
    let tags = "@action(\"a\", \"b\")\n@action(\"c\", \"d\")\n";
    let p = parse(&format!(
        "model \"M\"\n{tags}use \"m.qed\" as M\n{tags}@bind(\"X\")\nactor A is M.B\n"
    ));
    let found = |n: usize| p.model.annotations_for(p.model.items[n].span).len();
    assert_eq!((found(1), found(2)), (2, 3), "{:?}", p.diagnostics);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    for item in ["var x: bool", "action x:\n    when true"] {
        let p = parse(&format!("model \"M\"\n{tags}{item}\n"));
        assert!(
            p.diagnostics[0].message.contains("cannot annotate"),
            "{item}"
        );
    }
    let p = parse("model \"M\"\n@bind(\"X\")\nuse \"m.qed\" as M\n");
    assert!(p.diagnostics[0].message.contains("cannot annotate"));
}
