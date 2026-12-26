//! Parses a `.qed` file and prints its errors, or a summary of its items.
//!
//! ```text
//! cargo run -p qedo-core --example parse -- model.qed
//! ```

use qedo_core::ast::{sexpr, ItemKind};

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: parse <file.qed>");
        std::process::exit(2);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            std::process::exit(2);
        }
    };
    let result = qedo_core::parse(&src);
    for d in &result.diagnostics {
        eprintln!("{}\n", d.render(&src));
    }
    for item in &result.model.items {
        let line = match &item.kind {
            ItemKind::Model(name) => format!("model {:?}", name.value),
            ItemKind::Const { name, value } => format!("const {} = {}", name.name, sexpr(value)),
            ItemKind::Type { name, .. } => format!("type {}", name.name),
            ItemKind::Var(v) => format!("var {}", v.name.name),
            ItemKind::Def(d) => format!("def {} = {}", d.name.name, sexpr(&d.body)),
            ItemKind::Action(a) => format!("action {} ({} statements)", a.name.name, a.body.len()),
            ItemKind::Actor(a) => format!("actor {} ({} items)", a.name.name, a.items.len()),
            ItemKind::Channel(c) => format!("channel {}", c.name.name),
            ItemKind::Monitor(m) => format!("monitor {:?}", m.name.value),
            ItemKind::Expect { name, formula } => {
                format!("expect {:?}: {}", name.value, sexpr(formula))
            }
            ItemKind::Scenario { name, pattern, .. } => {
                format!("scenario {:?}: {}", name.value, sexpr(pattern))
            }
            ItemKind::DoneWhen(e) => format!("done when {}", sexpr(e)),
            ItemKind::Assume(e) => format!("assume {}", sexpr(e)),
            ItemKind::Fair { steps, .. } => format!("fair {}", sexpr(steps)),
            ItemKind::View(v) => format!("view ({} lines)", v.len()),
            ItemKind::Check(c) => format!("check ({} settings)", c.len()),
            ItemKind::Use { path, .. } => format!("use {:?}", path.value),
            ItemKind::Refines { path, .. } => format!("refines {:?}", path.value),
        };
        println!("{line}");
    }
    if result.has_errors() {
        std::process::exit(1);
    }
}
