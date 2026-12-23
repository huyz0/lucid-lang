//! The language guide that agents read, as a tool and as resources.
use serde_json::{json, Value};

macro_rules! skill {
    ($path:literal) => {
        include_str!(concat!("../../../../../../skills/qedo/", $path))
    };
}

const SCHEME: &str = "qedo://guide/";

/// Name, what it is for, and the text.
const PAGES: [(&str, &str, &str); 13] = [
    (
        "start",
        "The core syntax, the workflow and the mistakes that agents make. Read this first.",
        skill!("SKILL.md"),
    ),
    (
        "language",
        "Types, records, unions, collections, operators, statements, `match`, `def`, kinds of actors",
        skill!("references/language.md"),
    ),
    (
        "properties",
        "`always`, `eventually`, `leads to`, `possible`, fairness, event patterns, scenarios, monitors, deadlock",
        skill!("references/properties.md"),
    ),
    (
        "messaging",
        "Channels, `send` and `receive`, lost, reordered and repeated messages, crashes, timers",
        skill!("references/messaging.md"),
    ),
    (
        "checking",
        "The `check:` block, limits, reading results, error messages",
        skill!("references/checking.md"),
    ),
    (
        "views",
        "The `view:` block, for drawings in Studio",
        skill!("references/views.md"),
    ),
    (
        "conformance",
        "Checking real code against a model with logs and generated tests",
        skill!("references/conformance.md"),
    ),
    (
        "examples/peterson",
        "Example: mutual exclusion with a `process`, `loop`, labelled steps and `leads to`",
        skill!("examples/peterson.qed"),
    ),
    (
        "examples/dining_philosophers",
        "Example: `def`, strong fairness, `progress`, `always possible`, `for each`",
        skill!("examples/dining_philosophers.qed"),
    ),
    (
        "examples/alternating_bit",
        "Example: lossy channels, message handlers, `scenario`",
        skill!("examples/alternating_bit.qed"),
    ),
    (
        "examples/two_phase_commit",
        "Example: `actor A in Set`, a channel for each actor, `broadcast`, `done when`",
        skill!("examples/two_phase_commit.qed"),
    ),
    (
        "examples/client_server_bank",
        "Example: records, `pick`, `receive` with `match`, a `monitor`",
        skill!("examples/client_server_bank.qed"),
    ),
    (
        "examples/lost_update_bug",
        "Example: a model that fails on purpose, and how to read its run",
        skill!("examples/lost_update_bug.qed"),
    ),
];

/// Every page, with the patterns and the library that a model can name.
fn pages() -> Vec<(String, String, &'static str)> {
    let own = PAGES.map(|(name, about, text)| (name.to_string(), about.to_string(), text));
    let built_in = |kind, folder, all: &[(&str, &'static str)]| {
        let pages = all.iter().map(|(name, text)| {
            let about = format!("{kind}: {}", qedo_core::patterns::about(text));
            (format!("{folder}/{name}"), about, *text)
        });
        pages.collect::<Vec<_>>()
    };
    let patterns = built_in("Pattern", "patterns", &qedo_core::patterns::ALL);
    let library = built_in("Library", "library", &qedo_core::library::ALL);
    own.into_iter().chain(patterns).chain(library).collect()
}

/// A page's text. The names in the skill's links work too, such as
/// `references/language.md#types`.
pub(super) fn page(name: &str) -> Option<&'static str> {
    let name = name.split('#').next().unwrap_or_default();
    let name = name.strip_prefix("references/").unwrap_or(name);
    let name = name.strip_suffix(".md").unwrap_or(name);
    let name = name.strip_suffix(".qed").unwrap_or(name);
    let page = pages().into_iter().find(|(known, _, _)| known == name)?;
    Some(page.2)
}

/// The names of the pages and what they are for.
pub(super) fn contents() -> String {
    let lines = pages().into_iter();
    lines
        .map(|(name, about, _)| format!("{name}: {about}\n"))
        .collect()
}

pub(super) fn resources() -> Vec<Value> {
    let pages = pages().into_iter();
    pages
        .map(|(name, about, text)| {
            json!({
                "uri": format!("{SCHEME}{name}"),
                "name": name,
                "description": about,
                "mimeType": kind(text),
            })
        })
        .collect()
}

pub(super) fn read(uri: &str) -> Option<Value> {
    let text = page(uri.strip_prefix(SCHEME)?)?;
    Some(json!({"uri": uri, "mimeType": kind(text), "text": text}))
}

/// Models are plain text. The skill begins with its properties, and the
/// other documents with a title.
fn kind(text: &str) -> &'static str {
    let title = text.lines().any(|line| line.starts_with("## "));
    if title {
        "text/markdown"
    } else {
        "text/plain"
    }
}
