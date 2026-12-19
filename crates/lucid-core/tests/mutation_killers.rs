//! Tests added after mutation testing (`cargo mutants -p lucid-core`): each
//! pins down a behaviour that a surviving mutant showed no other test checked.

use lucid_core::ast::{sexpr, ItemKind};
use lucid_core::lexer::{lex, TokenKind as T};
use lucid_core::{outline, parse, parse_expr, Diagnostic, Span};

fn tokens(src: &str) -> Vec<(T, &str)> {
    let (toks, _) = lex(src);
    toks.into_iter()
        .map(|t| (t.kind, &src[t.span.range()]))
        .collect()
}

fn messages(src: &str) -> Vec<String> {
    parse(src)
        .diagnostics
        .into_iter()
        .map(|d| match d.help {
            Some(h) => format!("{} | {h}", d.message),
            None => d.message,
        })
        .collect()
}

fn expr_error(src: &str) -> String {
    let (_, d) = parse_expr(src);
    d.first().map(|d| d.message.clone()).unwrap_or_default()
}

#[track_caller]
fn expr_is(src: &str, want: &str) {
    let (e, d) = parse_expr(src);
    assert!(d.is_empty(), "{src}: {d:?}");
    assert_eq!(sexpr(&e.unwrap()), want, "{src}");
}

// --- Lexer: exact token text and spans --------------------------------------

#[test]
fn token_spans_are_exact() {
    assert_eq!(
        tokens("abc_1 42 < > <= >= = ==\n"),
        [
            (T::Ident, "abc_1"),
            (T::Int, "42"),
            (T::Lt, "<"),
            (T::Gt, ">"),
            (T::Le, "<="),
            (T::Ge, ">="),
            (T::Assign, "="),
            (T::EqEq, "=="),
            (T::Newline, "\n"),
            (T::Eof, ""),
        ]
    );
}

#[test]
fn indent_tokens_cover_the_indentation() {
    assert_eq!(
        tokens("a:\n    b\n"),
        [
            (T::Ident, "a"),
            (T::Colon, ":"),
            (T::Newline, "\n"),
            (T::Indent, "    "),
            (T::Ident, "b"),
            (T::Newline, "\n"),
            (T::Dedent, ""),
            (T::Eof, ""),
        ]
    );
}

#[test]
fn dedent_by_several_levels_mid_file() {
    let kinds: Vec<T> = tokens("a:\n  b:\n    c\nd\n")
        .into_iter()
        .map(|t| t.0)
        .collect();
    assert_eq!(
        kinds,
        [
            T::Ident,
            T::Colon,
            T::Newline,
            T::Indent,
            T::Ident,
            T::Colon,
            T::Newline,
            T::Indent,
            T::Ident,
            T::Newline,
            T::Dedent,
            T::Dedent,
            T::Ident,
            T::Newline,
            T::Eof
        ]
    );
}

#[test]
fn a_tab_counts_as_four_spaces() {
    // The tab is reported, but the line still lines up with 4-space lines.
    let src = "a:\n\tb\n    c\n";
    let (toks, diags) = lex(src);
    assert_eq!(&src[diags[0].span.range()], "\t");
    let kinds: Vec<T> = toks.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        [
            T::Ident,
            T::Colon,
            T::Newline,
            T::Indent,
            T::Ident,
            T::Newline,
            T::Ident,
            T::Newline,
            T::Dedent,
            T::Eof
        ]
    );
}

#[test]
fn crlf_blank_lines_do_not_affect_indentation() {
    let (toks, diags) = lex("a:\r\n    b\r\n\r\n  \r\n    c\r\n");
    assert!(diags.is_empty());
    assert_eq!(toks.iter().filter(|t| t.kind == T::Indent).count(), 1);
    assert_eq!(toks.iter().filter(|t| t.kind == T::Dedent).count(), 1);
}

#[test]
fn misaligned_dedent_is_reported_on_its_indentation() {
    let src = "a:\n        b\n    c\n";
    let (_, diags) = lex(src);
    assert_eq!(&src[diags[0].span.range()], "    ");
}

#[test]
fn bad_characters_have_exact_spans_and_help() {
    let src = "x = é + !y";
    let (_, diags) = lex(src);
    assert_eq!(&src[diags[0].span.range()], "é");
    assert_eq!(&src[diags[1].span.range()], "!");
    assert_eq!(
        diags[1].help.as_deref(),
        Some("write `not x`, or `!=` for not equal")
    );
    assert_eq!(diags[0].message, "unexpected character: 'é'");
}

// --- Diagnostics ---------------------------------------------------------------

#[test]
fn same_line_spans_get_one_caret_per_character() {
    let src = "var abc: bool\n";
    let r = Diagnostic::error(Span::new(4, 7), "here").render(src);
    assert_eq!(
        r,
        "error: here\n --> 1:5\n  |\n1 | var abc: bool\n  |     ^^^"
    );
}

#[test]
fn multi_line_spans_are_underlined_to_the_end_of_the_first_line() {
    let src = "action Go:\n    x = 1\n";
    let r = Diagnostic::error(Span::new(7, 20), "here").render(src);
    // Starts at column 8 ("Go:"), so three carets.
    assert!(r.ends_with("1 | action Go:\n  |        ^^^"), "{r}");
}

// --- Parser: how tokens are named in messages ----------------------------------

#[test]
fn found_names_the_token() {
    assert_eq!(
        expr_error("a b"),
        "expected the end of the expression, found 'b'"
    );
    assert_eq!(
        expr_error("a 3"),
        "expected the end of the expression, found '3'"
    );
    assert_eq!(
        expr_error("a \"s\""),
        "expected the end of the expression, found the text \"s\""
    );
    assert_eq!(
        expr_error("a when"),
        "expected the end of the expression, found the keyword 'when'"
    );
    assert_eq!(
        expr_error("a :"),
        "expected the end of the expression, found ':'"
    );
}

#[test]
fn assignment_inside_an_expect_gets_a_hint() {
    assert_eq!(
        messages("expect \"a\": x = 3\n"),
        ["expected the end of the line, found '=' | to compare two values write `==`"]
    );
}

#[test]
fn statements_at_top_level_get_a_hint() {
    let hint = "statements belong inside an `action` or a `process`";
    for src in ["when x\n", "x.y = 1\n", "x[1] = 2\n", "x += 1\n"] {
        assert!(
            messages(src)[0].ends_with(hint),
            "{src}: {:?}",
            messages(src)
        );
    }
    for src in ["foo bar\n", "x\n"] {
        assert!(!messages(src)[0].contains(hint), "{src}");
    }
}

// --- Parser: lookahead at the end of the input ---------------------------------

#[test]
fn lookahead_past_the_end_is_safe() {
    for src in [
        "type T = A",
        "type T = a",
        "x = for",
        "actor A:\n    timer",
        "view:\n    show",
    ] {
        let _ = parse(src);
    }
    for src in [
        "for",
        "count",
        "map",
        "last",
        "last step",
        "next",
        "a not",
        "a subset",
    ] {
        let _ = parse_expr(src);
    }
}

// --- Parser: words that are keywords only in some places -----------------------

#[test]
fn quantifier_words_used_as_names() {
    expr_is("count + 1", "(+ count 1)");
    expr_is("sum(l)", "(call sum l)");
    expr_is("count == x", "(== count x)");
    expr_is("last(l)", "(call last l)");
    expr_is("last + step", "(+ last step)");
    assert_eq!(
        expr_error("last step"),
        "expected the end of the expression, found 'step'"
    );
    assert_eq!(
        expr_error("some + 1"),
        "expected an expression, found the keyword 'some'"
    );
    assert_eq!(
        expr_error("all"),
        "expected an expression, found the keyword 'all'"
    );
    assert_eq!(
        expr_error("map x"),
        "expected an expression, found the keyword 'map'"
    );
    assert_eq!(
        expr_error("for x in S: x"),
        "expected an expression, found the keyword 'for'"
    );
}

#[test]
fn comparison_words_that_do_not_complete_an_operator() {
    assert_eq!(
        expr_error("a not b"),
        "expected the end of the expression, found the keyword 'not'"
    );
    assert_eq!(
        expr_error("a subset b"),
        "expected the end of the expression, found 'subset'"
    );
    assert_eq!(
        expr_error("a == b not c"),
        "expected the end of the expression, found the keyword 'not'"
    );
    assert_eq!(
        expr_error("a == b subset c"),
        "expected the end of the expression, found 'subset'"
    );
}

#[test]
fn every_comparison_form_refuses_to_chain() {
    for src in [
        "a == b is at s",
        "a == b is done",
        "a == b in S",
        "a == b not in S",
        "a == b subset of S",
        "a == b sends X",
        "a == b receives X",
        "a == b expired",
        "a in S == b",
    ] {
        assert_eq!(expr_error(src), "comparisons do not chain", "{src}");
    }
}

// --- Parser: declarations ------------------------------------------------------

#[test]
fn modifier_lists() {
    let r = parse(
        "actor A (may crash, custom, restart resetting x, y, lossy, restart resetting z, may pause):\n    var x: bool = true\n",
    );
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert_eq!(
        outline(&r.model).lines().next().unwrap(),
        "actor A (may crash, custom, restart resetting x y, lossy, restart resetting z, may pause):"
    );
}

#[test]
fn ignore_and_defer_need_their_word() {
    let r = parse("actor A:\n    ignored Ping\n");
    assert!(r.has_errors());
    let r = parse("actor A:\n    ignore Ping, Pong\n    defer Ping\n");
    assert_eq!(
        outline(&r.model),
        "actor A:\n  ignore Ping, Pong\n  defer Ping\n"
    );
}

#[test]
fn monitor_pending_needs_when() {
    assert!(parse("monitor \"m\":\n    pending x\n").has_errors());
    assert!(parse("monitor \"m\":\n    open when x\n").has_errors());
    assert!(!parse("monitor \"m\":\n    pending when x\n").has_errors());
}

#[test]
fn view_show_needs_a_name_and_equals() {
    assert!(parse("view:\n    show x as bar\n").has_errors());
    let r = parse("view:\n    show y = 1\n    show as chip\n    show, y as bars\n");
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert_eq!(
        outline(&r.model),
        "view:\n  show y = 1\n  show as chip\n  show, y as bars\n"
    );
}

#[test]
fn start_is_a_statement_only_before_a_name() {
    let r = parse("actor A:\n    process:\n        start = 1\n        start t for 2\n");
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert_eq!(
        outline(&r.model),
        "actor A:\n  process:\n    start = 1\n    start t for 2\n"
    );
}

#[test]
fn empty_expect_body_is_reported_and_the_next_line_still_parses() {
    let r = parse("expect \"a\":\nvar x: bool = true\n");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert!(matches!(r.model.items[0].kind, ItemKind::Var(_)));
}

#[test]
fn union_detection() {
    let shape = |src: &str| -> String {
        let r = parse(src);
        assert!(!r.has_errors(), "{src}: {:?}", r.diagnostics);
        outline(&r.model)
    };
    assert_eq!(shape("type T = Colour\n"), "type T = Colour\n");
    assert_eq!(shape("type T = A | B\n"), "type T = A | B\n");
    assert_eq!(shape("type T = A(x: bool)\n"), "type T = A(x: bool)\n");
    assert_eq!(shape("type T = only\n"), "type T = only\n");
    assert_eq!(shape("type T = A\n    | B\n"), "type T = A | B\n");
    assert_eq!(
        shape("type T = A\nvar x: T = A\n"),
        "type T = A\nvar x: T = A\n"
    );
    // An indented line after an alias that does not start with `|` is an error,
    // and the type stays an alias.
    let r = parse("type T = A\n    B\n");
    assert!(r.has_errors());
    let ItemKind::Type { def, .. } = &r.model.items[0].kind else {
        panic!()
    };
    assert!(matches!(def, lucid_core::ast::TypeDef::Alias(_)));
    // After a finished union, an indented line is an indentation error.
    assert!(messages("type T = a | b\n    c\n")[0].contains("indented"));
    // A union that continues must keep starting lines with `|`.
    assert_eq!(
        shape("type T = a\n    | b\n    | c\nvar x: T = a\n")
            .lines()
            .count(),
        2
    );
}

// --- Parser: error recovery ----------------------------------------------------

#[test]
fn recovery_skips_exactly_the_broken_line_and_its_block() {
    let src = "action A\n    if x:\n        y = 1\n    z = 2\nvar ok: bool = true\naction B:\n    q = = 1\n    r = 2\nvar ok2: bool = true\n";
    let r = parse(src);
    assert_eq!(r.diagnostics.len(), 2, "{:?}", r.diagnostics);
    assert_eq!(
        outline(&r.model),
        "var ok: bool = true\naction B:\n  r = 2\nvar ok2: bool = true\n"
    );
}

#[test]
fn recovery_inside_a_nested_block() {
    let src = "action A:\n    if x:\n        y = = 1\n        w = 3\n    z = 2\n";
    let r = parse(src);
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(
        outline(&r.model),
        "action A:\n  if x:\n    w = 3\n  z = 2\n"
    );
}

#[test]
fn recovery_of_a_broken_header_with_nested_blocks() {
    let src =
        "action A x\n    if x:\n        if y:\n            z = 1\n    w = 2\nvar ok: bool = true\n";
    let r = parse(src);
    assert_eq!(outline(&r.model), "var ok: bool = true\n");
}

#[test]
fn a_missing_block_does_not_swallow_the_next_line() {
    let r = parse("action Go:\nvar x: bool = true\n");
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(outline(&r.model), "var x: bool = true\n");
}
