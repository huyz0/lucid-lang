//! Small cases that the larger model tests do not reach.

use lucid_core::ast::{sexpr, ExprKind};
use lucid_core::{parse, parse_expr, Diagnostic, LineIndex, Severity, Span};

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
        ("use \"a.lucid\" as \"L\"\n", "name for the module"),
        ("use \"a.lucid\" with N 4\n", "'='"),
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
