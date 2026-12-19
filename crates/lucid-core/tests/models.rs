//! Whole-model parsing: every construct, and the shape of the resulting tree.

use lucid_core::ast::*;
use lucid_core::parse;

const EVERYTHING: &str = include_str!("models/everything.lucid");

fn parse_ok(src: &str) -> Model {
    let result = parse(src);
    let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render(src)).collect();
    assert!(!result.has_errors(), "{}", rendered.join("\n"));
    result.model
}

fn find<'m, T>(model: &'m Model, f: impl Fn(&'m ItemKind) -> Option<T>) -> T {
    model
        .items
        .iter()
        .find_map(|i| f(&i.kind))
        .expect("item not found")
}

#[test]
fn everything_parses() {
    let model = parse_ok(EVERYTHING);
    assert_eq!(model.items.len(), 39);
}

#[test]
fn declarations_have_the_right_shape() {
    let m = parse_ok(EVERYTHING);

    let msg = find(&m, |k| match k {
        ItemKind::Type {
            name,
            def: TypeDef::Union(v),
        } if name.name == "Msg" => Some(v),
        _ => None,
    });
    let names: Vec<_> = msg.iter().map(|v| v.name.name.as_str()).collect();
    assert_eq!(names, ["Request", "Reply", "Ping"]);
    assert_eq!(msg[0].fields[0].name.name, "from");

    let small = find(&m, |k| match k {
        ItemKind::Type { name, def } if name.name == "Small" => Some(def),
        _ => None,
    });
    assert!(matches!(
        small,
        TypeDef::Alias(TypeExpr {
            kind: TypeKind::Range { .. },
            ..
        })
    ));

    let holder = find(&m, |k| match k {
        ItemKind::Var(v) if v.name.name == "holder" => Some(v),
        _ => None,
    });
    let TypeKind::Map { value, .. } = &holder.ty.kind else {
        panic!()
    };
    assert!(matches!(value.kind, TypeKind::Optional(_)));

    let client = find(&m, |k| match k {
        ItemKind::Actor(a) if a.name.name == "Client" => Some(a),
        _ => None,
    });
    assert!(matches!(client.multiplicity, Multiplicity::Count(_)));
    let mods: Vec<String> = client.modifiers.iter().map(|m| m.text()).collect();
    assert_eq!(
        mods,
        ["may crash", "restart resetting log total", "may pause"]
    );
    assert_eq!(client.items.len(), 4);

    let server = find(&m, |k| match k {
        ItemKind::Actor(a) if a.name.name == "Server" => Some(a),
        _ => None,
    });
    assert!(matches!(server.multiplicity, Multiplicity::In(_)));
    assert!(server.is.is_some());

    let worker = find(&m, |k| match k {
        ItemKind::Actor(a) if a.name.name == "Worker" => Some(a),
        _ => None,
    });
    assert!(matches!(worker.multiplicity, Multiplicity::Pool(_)));

    let net = find(&m, |k| match k {
        ItemKind::Channel(c) if c.name.name == "net" => Some(c),
        _ => None,
    });
    let mods: Vec<String> = net.modifiers.iter().map(|m| m.text()).collect();
    assert_eq!(mods, ["lossy", "reorder", "duplicate"]);
}

#[test]
fn actions_keep_params_and_modifiers_apart() {
    let m = parse_ok(EVERYTHING);
    let deposit = find(&m, |k| match k {
        ItemKind::Action(a) if a.name.name == "Deposit" => Some(a),
        _ => None,
    });
    assert_eq!(deposit.params.len(), 1);
    assert_eq!(deposit.params[0].name.name, "amount");
    let mods: Vec<String> = deposit.modifiers.iter().map(|m| m.text()).collect();
    assert_eq!(mods, ["unfair", "progress"]);

    let tick = find(&m, |k| match k {
        ItemKind::Action(a) if a.name.name == "Tick" => Some(a),
        _ => None,
    });
    assert!(tick.params.is_empty());
    assert_eq!(tick.modifiers[0].text(), "strongly fair");
    let kinds: Vec<&str> = tick
        .body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Let { .. } => "let",
            StmtKind::Pick {
                weights: Some(_), ..
            } => "pick-weighted",
            StmtKind::When(_) => "when",
            StmtKind::If {
                branches,
                otherwise: Some(_),
            } if branches.len() == 2 => "if-elif-else",
            StmtKind::For { .. } => "for",
            StmtKind::Assign {
                op: AssignOp::Sub, ..
            } => "-=",
            StmtKind::Assert {
                message: Some(_), ..
            } => "assert",
            StmtKind::Match { cases, .. } if cases.len() == 2 => "match",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "let",
            "pick-weighted",
            "when",
            "if-elif-else",
            "for",
            "-=",
            "assert",
            "match"
        ]
    );
}

#[test]
fn process_steps() {
    let m = parse_ok(EVERYTHING);
    let server = find(&m, |k| match k {
        ItemKind::Actor(a) if a.name.name == "Server" => Some(a),
        _ => None,
    });
    let body = server
        .items
        .iter()
        .find_map(|i| match i {
            ActorItem::Process {
                body, modifiers, ..
            } => {
                assert_eq!(modifiers[0].text(), "unfair");
                Some(body)
            }
            _ => None,
        })
        .unwrap();
    let kinds: Vec<String> = body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::StartTimer { .. } => "start".into(),
            StmtKind::Then { label: Some(l), .. } => format!("then {}", l.name),
            StmtKind::Then { label: None, .. } => "then".into(),
            StmtKind::When(_) => "when".into(),
            StmtKind::Receive { .. } => "receive".into(),
            StmtKind::Broadcast { .. } => "broadcast".into(),
            StmtKind::Loop(b) => format!("loop({})", b.len()),
            StmtKind::Stop => "stop".into(),
            _ => "other".into(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "start",
            "then wait",
            "when",
            "receive",
            "broadcast",
            "then",
            "loop(2)",
            "stop"
        ]
    );
}

#[test]
fn view_and_check_blocks() {
    let m = parse_ok(EVERYTHING);
    let view = find(&m, |k| match k {
        ItemKind::View(v) => Some(v),
        _ => None,
    });
    assert_eq!(view.len(), 5);
    let ViewItem::Layout {
        widget, options, ..
    } = &view[2]
    else {
        panic!()
    };
    assert_eq!(widget.len(), 2);
    assert!(matches!(
        options.as_ref().unwrap().kind,
        ExprKind::MapLit(_)
    ));
    let ViewItem::Layout { targets, .. } = &view[3] else {
        panic!()
    };
    assert_eq!(targets.len(), 2);
    assert!(matches!(view[4], ViewItem::Show { .. }));

    let check = find(&m, |k| match k {
        ItemKind::Check(c) => Some(c),
        _ => None,
    });
    assert_eq!(check.len(), 8);
    assert!(matches!(check[0], CheckItem::Sweep { .. }));
    assert!(matches!(check[1], CheckItem::Sweep { .. }));
    let CheckItem::Setting { words, value, .. } = &check[5] else {
        panic!()
    };
    let words: Vec<_> = words.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(words, ["explore", "only", "where"]);
    assert_eq!(sexpr(value.as_ref().unwrap()), "(<= (call len log) 3)");
    let CheckItem::Setting { words, value, .. } = &check[4] else {
        panic!()
    };
    // `deadlock off`: the last word is the value.
    assert_eq!(words.len(), 1);
    assert_eq!(sexpr(value.as_ref().unwrap()), "off");
}

#[test]
fn spans_point_at_source() {
    let src = "var x: 0..3 = 0\naction Go:\n    x = 1\n";
    let m = parse_ok(src);
    assert_eq!(&src[m.items[0].span.range()], "var x: 0..3 = 0");
    assert_eq!(&src[m.items[1].span.range()], "action Go:\n    x = 1");
    let ItemKind::Action(a) = &m.items[1].kind else {
        panic!()
    };
    assert_eq!(&src[a.body[0].span.range()], "x = 1");
}

#[test]
fn empty_and_comment_only_files() {
    assert!(parse_ok("").items.is_empty());
    assert!(parse_ok("# nothing here\n\n   # still nothing\n")
        .items
        .is_empty());
}

/// The whole tree for `everything.lucid`, pinned as text. Regenerate with
/// `UPDATE_OUTLINES=1 cargo test -p lucid-core --test models` after an
/// intended change and review the diff.
#[test]
fn everything_matches_its_outline() {
    let actual = lucid_core::outline(&parse_ok(EVERYTHING));
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/models/everything.outline"
    );
    if std::env::var_os("UPDATE_OUTLINES").is_some() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).unwrap();
    assert_eq!(expected, actual);
}
