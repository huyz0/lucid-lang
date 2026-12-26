//! Error messages and recovery: every problem is reported once, in source
//! order, and the rest of the file still parses.

use qedo_core::ast::ItemKind;
use qedo_core::parse;

const BROKEN: &str = include_str!("models/broken.qed");

/// Each diagnostic's message, followed by its help text if it has one.
fn messages(src: &str) -> Vec<String> {
    parse(src)
        .diagnostics
        .into_iter()
        .map(|d| match d.help {
            Some(help) => format!("{} (help: {help})", d.message),
            None => d.message,
        })
        .collect()
}

#[track_caller]
fn has_error(src: &str, part: &str) {
    let msgs = messages(src);
    assert!(
        msgs.iter().any(|m| m.contains(part)),
        "expected an error containing {part:?} in {msgs:#?}"
    );
}

#[test]
fn broken_model_reports_every_problem_in_order() {
    let result = parse(BROKEN);
    let lines: Vec<usize> = result
        .diagnostics
        .iter()
        .map(|d| BROKEN[..d.span.start as usize].matches('\n').count() + 1)
        .collect();
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(lines, sorted, "diagnostics are not in source order");
    assert_eq!(
        lines,
        [4, 5, 7, 12, 14, 17, 19, 24, 26, 28, 29, 31, 31],
        "{:#?}",
        result.diagnostics
    );
}

#[test]
fn broken_model_still_produces_the_good_parts() {
    let result = parse(BROKEN);
    let summary: Vec<String> = result
        .model
        .items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Model(_) => "model".to_string(),
            ItemKind::Var(v) => format!("var {}", v.name.name),
            ItemKind::Action(a) => format!("action {}", a.name.name),
            ItemKind::Actor(a) => format!("actor {}", a.name.name),
            ItemKind::Expect { name, .. } => format!("expect {}", name.value),
            _ => "other".to_string(),
        })
        .collect();
    assert_eq!(
        summary,
        [
            "model",
            "var x",
            "action Fine",
            "actor A",
            "expect b",
            "expect ok"
        ]
    );
}

#[test]
fn helpful_messages() {
    has_error("var y 0..3\n", "expected ':' and a type after `y`");
    has_error("x = 2\n", "expected a declaration");
    has_error(
        "action Go\n    x = 1\n",
        "expected ':' after the action's name",
    );
    has_error(
        "action Go:\nvar x: bool = true\n",
        "expected an indented block",
    );
    has_error(
        "action Go:\n    x == 1\n",
        "a comparison on its own does nothing",
    );
    has_error("expect \"a\": always x = 3\n", "found '='");
    has_error("expect a: always x\n", "naming the property");
    has_error(
        "var x: 0..3 = 0\n  var y: bool = true\n",
        "not inside a block",
    );
    has_error(
        "action A:\n    x = 1\n        y = 2\n",
        "indented more than the line before",
    );
    has_error(
        "action A:\n    elif x:\n        y = 1\n",
        "without a matching 'if'",
    );
    has_error("actor A:\n    when x\n", "inside an actor");
    has_error(
        "var action: bool = true\n",
        "keywords cannot be used as names",
    );
    has_error("channel net: Msg 3\n", "'max'");
    has_error("expect \"x\": x % 2 == 0\n", "a mod b");
    has_error("var s: set 1..3 = {}\n", "'of'");
}

#[test]
fn help_text_is_rendered() {
    let src = "action Go:\n    when a < b < c\n";
    let d = &parse(src).diagnostics[0];
    let rendered = d.render(src);
    assert!(rendered.contains("--> 2:16"), "{rendered}");
    assert!(
        rendered.contains("help: write `a < b and b < c`"),
        "{rendered}"
    );
}

#[test]
fn no_cascades_after_a_bad_character() {
    assert_eq!(messages("action Go:\n    z = !z\n").len(), 1);
}

#[test]
fn garbage_does_not_hang() {
    for src in [
        ")))\n(((\n",
        ":\n    :\n        :\n",
        "action\n",
        "expect \"x\":\n",
        "actor A count:\n",
        "view:\n    as\n",
        "check:\n    42\n",
        "type T = \n",
        "\"unterminated\n",
        "for each\n",
        "    \n\t\n",
        "action A:\n    if x:\n    else:\n",
    ] {
        let _ = parse(src);
    }
}

/// Cutting a valid model off at any point must never panic or hang.
#[test]
fn every_prefix_of_a_valid_model_is_handled() {
    let src = include_str!("models/everything.qed");
    for end in (0..=src.len()).filter(|&i| src.is_char_boundary(i)) {
        let _ = parse(&src[..end]);
    }
}

/// Deleting any single line from a valid model must never panic or hang.
#[test]
fn every_line_deletion_is_handled() {
    let src = include_str!("models/everything.qed");
    let lines: Vec<&str> = src.lines().collect();
    for skip in 0..lines.len() {
        let text: String = lines
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, l)| format!("{l}\n"))
            .collect();
        let _ = parse(&text);
    }
}

#[test]
fn fair_lines() {
    let good = "action Go:\n    x = 1\n";
    for line in [
        "fair: Go",
        "strongly fair: Go or Go",
        "fair for each p in P: p.Go",
        "strongly fair for each p in P: p.Go",
        "fair for each p in P:\n    p.Go or Go",
    ] {
        assert_eq!(
            messages(&format!("{good}{line}\n{good}")),
            [""; 0],
            "{line}"
        );
    }
    let what = "expected ':' and the actions, like `fair: Take or Give`, or `for each`";
    has_error("fair\n", &format!("{what}, found end of line"));
    has_error("fair Go\n", &format!("{what}, found 'Go'"));
    has_error("strongly fair Go\n", &format!("{what}, found 'Go'"));
    has_error("fair:\n", "expected an expression, found end of line");
    has_error("fair: Go Go\n", "expected the end of the line, found 'Go'");
    has_error("strongly: Go\n", "expected a declaration");
    // Only at the start of a line at the top.
    let names = "var fair: 0..1 = 0\nvar strongly: 0..1 = 0\naction Go:\n    fair = strongly\n";
    assert_eq!(messages(names), [""; 0]);
}
