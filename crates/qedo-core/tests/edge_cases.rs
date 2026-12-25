//! Small cases that the larger model tests do not reach.

use qedo_core::ast::{sexpr, ExprKind};
use qedo_core::{parse, parse_expr, Diagnostic, LineIndex, Severity, Span};

fn errors(src: &str) -> Vec<String> {
    parse(src)
        .diagnostics
        .into_iter()
        .map(|d| d.message)
        .collect()
}

#[test]
fn spans() {
    let a = Span::new(2, 5);
    let b = Span::at(9);
    assert_eq!(a.len(), 3);
    assert!(!a.is_empty());
    assert!(b.is_empty());
    assert_eq!(a.to(b), Span::new(2, 9));
    assert_eq!(format!("{a:?}"), "2..5");
    assert_eq!(Span::default(), Span::new(0, 0));
}

#[test]
fn line_index() {
    let src = "ab\ncdé\n\nlast";
    let idx = LineIndex::new(src);
    assert_eq!(idx.line_col(src, 0), (1, 1));
    assert_eq!(idx.line_col(src, 4), (2, 2));
    assert_eq!(idx.line_col(src, 8), (3, 1));
    assert_eq!(idx.line_col(src, 9), (4, 1));
    assert_eq!(idx.line_text(src, 2), "cdé");
    assert_eq!(idx.line_text(src, 4), "last");
}

#[test]
fn rendering() {
    let src = "var x: bool = true\naction Go:\n    x = 1\n";
    let warn = Diagnostic::warning(Span::new(0, 3), "unused");
    assert_eq!(warn.severity, Severity::Warning);
    let r = warn.render(src);
    assert!(r.starts_with("warning: unused"), "{r}");
    assert!(r.contains("1 | var x"), "{r}");
    assert!(r.contains("^^^"), "{r}");
    // A span that runs over several lines is underlined to the end of its first line.
    let r = Diagnostic::error(Span::new(19, 35), "bad action").render(src);
    assert!(r.contains("^^^^^^^^^^"), "{r}");
    // An empty span still gets one caret.
    let r = Diagnostic::error(Span::at(18), "missing").render(src);
    assert!(r.ends_with("^"), "{r}");
}

#[test]
fn numbers() {
    let (e, _) = parse_expr("9223372036854775807");
    assert!(matches!(e.unwrap().kind, ExprKind::Int(i64::MAX)));
    let (_, d) = parse_expr("99999999999999999999");
    assert!(d[0].message.contains("too large"));
}

#[test]
fn literals_and_trailing_commas() {
    let check = |src: &str, want: &str| {
        let (e, d) = parse_expr(src);
        assert!(d.is_empty(), "{src}: {d:?}");
        assert_eq!(sexpr(&e.unwrap()), want);
    };
    check("\"hi\"", "\"hi\"");
    check("(1, 2,)", "(tuple 1 2)");
    check("{a: 1,}", "(map a: 1)");
    check("[1, 2,]", "(list 1 2)");
    check("f(a, b,)", "(call f a b)");
    check("Account { }", "(record Account)");
    check("next(x)", "(next x)");
    check("a and next x", "(and a (next x))");
    check("x == next", "(== x next)");
    check("--1", "1");
    check("-(a)", "(neg a)");
}

#[test]
fn expression_errors() {
    for (src, part) in [
        ("()", "empty parentheses"),
        ("a b", "end of the expression"),
        ("{a: 1, b}", "':'"),
        ("x.", "field or step name"),
        ("a then, b", "'without'"),
        ("a then, without b c", "','"),
        ("a if b", "'else'"),
        ("[x for]", "name to bind"),
        ("[x for y]", "'in'"),
        ("all x in S P", "':'"),
        ("all x S: P", "'in'"),
        ("last step is", "expression"),
    ] {
        let (_, d) = parse_expr(src);
        assert!(
            d.iter().any(|d| d.message.contains(part)),
            "{src}: expected {part:?} in {d:?}"
        );
    }
}

#[test]
fn declaration_errors() {
    for (src, part) in [
        (
            "expect \"x\": for each p in P:\n    a\n    b\n",
            "end of the indented expression",
        ),
        ("model Crossing\n", "after 'model'"),
        ("const = 3\n", "name for the constant"),
        ("type T\n", "'='"),
        ("type T = 1 + 2\n", "expected a type"),
        ("type T = ,\n", "a type such as"),
        ("type T = { a 1 }\n", "':'"),
        ("type T = A(x: 1..2\n", "')'"),
        ("type T = a\n    | b\n  | c\n", "indentation"),
        ("type T = A\n    | B\n    C\n", "another `| Variant`"),
        ("var x: list of 1..3 = []\n", "'max'"),
        ("var x: map 1..3 bool = {}\n", "'to'"),
        ("var x: (1..3, bool = none\n", "')'"),
        ("def f(x 1..3) = x\n", "':' and a type"),
        ("def f = \n", "expression"),
        ("action A(x: 1..3:\n    pass = 1\n", "')'"),
        ("action A (unfair:\n    x = 1\n", "')'"),
        ("action A ():\n    x = 1\n", "a word such as"),
        (
            "actor A count:\n    var x: bool = true\n",
            "a number, a constant or a set",
        ),
        ("actor A count 2 x\n", "end of the line"),
        ("actor A:\n    timer t 0..3\n", "':'"),
        ("actor A:\n    on X from\n", "expression"),
        ("channel c Msg max 2\n", "':'"),
        ("channel c per: Msg max 2\n", "actor name"),
        ("monitor \"m\":\n    x = 1\n", "inside a monitor"),
        ("monitor \"m\":\n    assert x, 3\n", "message"),
        ("view:\n    x\n", "'as'"),
        ("view:\n    x as\n", "a widget"),
        ("check:\n    42\n", "a setting"),
        ("use lock as L\n", "file to use"),
        ("use \"a.qed\" as \"L\"\n", "name for the module"),
        ("use \"a.qed\" with N 4\n", "'='"),
        ("done x\n", "declaration"),
        ("scenario \"s\" x\n", "':'"),
    ] {
        let msgs = errors(src);
        assert!(
            msgs.iter().any(|m| m.contains(part)),
            "{src:?}: expected {part:?} in {msgs:#?}"
        );
    }
}

#[test]
fn statement_errors() {
    for (src, part) in [
        ("let = 1", "name after 'let'"),
        ("let (a, b = t", "')'"),
        ("let x 1", "'='"),
        ("pick from S", "name after 'pick'"),
        ("pick x S", "'from'"),
        ("if x\n        y = 1", "':'"),
        ("if x:\n        y = 1\n    elif z\n        y = 2", "':'"),
        ("if x:\n        y = 1\n    else\n        y = 2", "':'"),
        ("match x\n        case a: y = 1", "':'"),
        ("match x:\n        a: y = 1", "'case'"),
        ("match x:\n        case a\n            y = 1", "':'"),
        ("for in S: x = 1", "loop variable"),
        ("for x S: y = 1", "'in'"),
        ("for x in S y = 1", "':'"),
        ("loop\n        x = 1", "':'"),
        ("then 3", "end of the line"),
        ("fail", "failure"),
        ("assert x, y", "message"),
        ("send m to c", "'on'"),
        ("receive m on c", "'from'"),
        ("start t in 3", "'for'"),
        ("x", "'=' (an assignment)"),
        ("x = 1 2", "end of the line"),
    ] {
        let model = format!("action A:\n    {src}\n");
        let msgs = errors(&model);
        assert!(
            msgs.iter().any(|m| m.contains(part)),
            "{model:?}: expected {part:?} in {msgs:#?}"
        );
    }
}

#[test]
fn stray_tokens_between_items() {
    // A dedent that does not line up leaves the parser at top level mid-block.
    let r =
        parse("actor A:\n        var x: bool = true\n    var y: bool = true\nvar z: bool = true\n");
    assert!(r.has_errors());
    assert!(r.model.items.len() >= 2);
}

/// Deep nesting is an error, not a stack overflow that would abort the browser
/// tab. At the depth limit a release build needs under 512 KiB of stack (wasm
/// gets 1 MiB); this debug-build test allows 4 MiB.
#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let run = |src: String| {
        std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                parse(&src)
                    .diagnostics
                    .into_iter()
                    .map(|d| d.message)
                    .collect::<Vec<_>>()
            })
            .unwrap()
            .join()
            .expect("parser overflowed its stack")
    };
    let deep = 100_000;
    for src in [
        format!("expect \"x\": {}x{}\n", "(".repeat(deep), ")".repeat(deep)),
        format!("expect \"x\": {}x\n", "not ".repeat(deep)),
        format!("expect \"x\": {}x\n", "- ".repeat(deep)),
        format!("expect \"x\": {}x\n", "was ".repeat(deep)),
        format!("expect \"x\": {}x\n", "always ".repeat(deep)),
        format!("expect \"x\": {}1{}\n", "[".repeat(deep), "]".repeat(deep)),
        format!("expect \"x\": {}1{}\n", "{".repeat(deep), "}".repeat(deep)),
        format!("expect \"x\": {}x\n", "a if b else ".repeat(deep)),
        format!("expect \"x\": x{}\n", " implies x".repeat(deep)),
        format!("expect \"x\": {}s: x\n", "all x in ".repeat(deep)),
        format!("expect \"x\": {}s: x\n", "all x in s where ".repeat(deep)),
        format!("expect \"x\": {}0\n", "fold t from ".repeat(deep)),
        format!("var x: {}bool\n", "set of ".repeat(deep)),
        format!("var x: {}bool{}\n", "(".repeat(deep), ")".repeat(deep)),
    ] {
        let msgs = run(src);
        assert!(
            msgs.iter().any(|m| m.contains("nested too deeply")),
            "{msgs:?}"
        );
    }
    // A chain of operators nests to the left, one level each.
    for (first, next) in [
        ("x", " + x"),
        ("x", " * x"),
        ("x", " and x"),
        ("x", " or x"),
        ("never (A", " then A"),
        ("x", ".x"),
        ("x", "[0]"),
        ("x", "()"),
    ] {
        let chain = |n: usize| {
            let close = if first.starts_with("never") { ")" } else { "" };
            format!("expect \"x\": {first}{}{close}\n", next.repeat(n))
        };
        let msgs = run(chain(deep));
        assert!(
            msgs.iter().any(|m| m.contains("expression is too long")),
            "{msgs:?}"
        );
        // Each line may have as many as is allowed.
        let msgs = run(chain(1000).repeat(2));
        assert!(msgs.is_empty(), "{next}: {msgs:?}");
        assert_eq!(run(chain(1001)).len(), 1);
    }
    let msgs = run(format!("var x: bool{}\n", " or none".repeat(deep)));
    assert!(msgs[0].contains("expression is too long"), "{msgs:?}");
    let mut block = String::from("action A:\n");
    for i in 1..200 {
        block.push_str(&format!("{}if x:\n", "    ".repeat(i)));
    }
    block.push_str(&format!("{}x = 1\n", "    ".repeat(200)));
    let msgs = run(block);
    assert!(
        msgs.iter().any(|m| m.contains("nested too deeply")),
        "{msgs:?}"
    );

    // Ordinary nesting is fine.
    let msgs = run(format!(
        "expect \"x\": {}x{}\n",
        "(".repeat(20),
        ")".repeat(20)
    ));
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn review_fixes() {
    let check = |src: &str, want: &str| {
        let (e, d) = parse_expr(src);
        assert!(d.is_empty(), "{src}: {d:?}");
        assert_eq!(sexpr(&e.unwrap()), want);
    };
    // `next` as a variable in front of `[` and `not in`.
    check("next[0]", "([] next 0)");
    check("next not in S", "(not-in next S)");
    check("next not x", "(next (not x))");

    // A backslash at the end of a line does not swallow the line break.
    let r = parse("expect \"a\\\nvar y: 0..1 = 0\n");
    assert!(r.diagnostics[0].message.contains("missing its closing"));
    assert!(r
        .model
        .items
        .iter()
        .any(|i| matches!(i.kind, qedo_core::ast::ItemKind::Var(_))));

    // `type Flag = bool` is an alias, not an enum with a value called `bool`.
    let r = parse("type Flag = bool\ntype Id = int\ntype On = on_only\n");
    let defs: Vec<String> = r
        .model
        .items
        .iter()
        .map(|i| match &i.kind {
            qedo_core::ast::ItemKind::Type { def, .. } => {
                format!("{def:?}").chars().take(5).collect()
            }
            _ => String::new(),
        })
        .collect();
    assert_eq!(defs, ["Alias", "Alias", "Union"]);
}

#[test]
fn check_setting_values() {
    let r = parse("check:\n    max depth N\n    max depth N + 1\n    seed SEED\n    symmetry auto\n    deadlock on\n    max depth 40\n    explore only where x\n");
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    let out = qedo_core::outline(&r.model);
    assert_eq!(
        out,
        "check:\n  max depth N\n  max depth (+ N 1)\n  seed SEED\n  symmetry auto\n  deadlock on\n  max depth 40\n  explore only where x\n"
    );
    let qedo_core::ast::ItemKind::Check(items) = &r.model.items[0].kind else {
        panic!()
    };
    let shape: Vec<(usize, bool)> = items
        .iter()
        .map(|i| match i {
            qedo_core::ast::CheckItem::Setting { words, value, .. } => {
                (words.len(), value.is_some())
            }
            _ => (0, false),
        })
        .collect();
    assert_eq!(
        shape,
        [
            (2, true),
            (2, true),
            (1, true),
            (1, true),
            (2, false),
            (2, true),
            (3, true)
        ]
    );
}

#[test]
fn view_keywords_can_still_be_layout_targets() {
    // A new directive needs the whole prefix. In particular, "show" also
    // has an identifier and an equals sign after the first word.
    let source = r#"view:
  state as chip
  group as card
  show total = state
  group ByState = state, group
  state when active as colour "blue"
"#;
    let parsed = parse(source);
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    assert_eq!(qedo_core::outline(&parsed.model), source);
}

/// `next(…)` right after a name calls the definition, if there is one.
#[test]
fn a_definition_named_next() {
    let outline = |src: &str| {
        let parsed = qedo_core::parse(src);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        qedo_core::outline(&parsed.model)
    };
    let rule = "var x: 0..2 = 0\nexpect \"a\": always (next(x) == 1 or next (x == 1))\n";
    let with = outline(&format!("def next(i: 0..2) = i\n{rule}"));
    assert!(
        with.contains("(== (call next x) 1) (next (== x 1))"),
        "{with}"
    );
    let without = outline(rule);
    assert!(without.contains("(next (== x 1))"), "{without}");
    assert!(!without.contains("call"), "{without}");
    // Another definition, or a variable of that name, changes nothing.
    let other = outline(&format!(
        "def last(i: 0..2) = i\nvar next: 0..2 = 0\n{rule}"
    ));
    assert!(!other.contains("call"), "{other}");
}
