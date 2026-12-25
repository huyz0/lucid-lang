//! Finds the code that a model describes in a repository that a browser reads
//! file by file. The rules are those of `qedo bindings --resolve`.
//!
//! It is apart from `qedo-wasm-viz` because it brings a parser per language,
//! which most visits to Studio never need.

#![forbid(unsafe_code)]

use qedo_checker::conform::{
    native,
    sources::{Listing, Sources},
};
use serde_json::{json, Value};
use std::path::Path;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// The files of one commit. Texts are given when a lookup asks for them.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Repository {
    files: Listing,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Repository {
    /// Paths from the root of ordinary files, and of links and submodules.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(files: Vec<String>, links: Vec<String>) -> Self {
        Self {
            files: Listing::new(files, links),
        }
    }

    pub fn provide(&mut self, path: &str, text: String) {
        self.files.provide(path, Ok(text));
    }

    pub fn unavailable(&mut self, path: &str, why: String) {
        self.files.provide(path, Err(why));
    }

    /// Where each action of a model is implemented, as JSON: `null` if the model
    /// has no annotations, `{"wanted": [paths]}` if files must be provided
    /// first, `{"error"}`, or `{"actions"}` with a place or an error for each.
    pub fn bindings(&self, path: &str, source: &str) -> String {
        let found = self.find(Path::new(path), source);
        let wanted = self.files.wanted();
        if !wanted.is_empty() {
            return json!({ "wanted": wanted }).to_string();
        }
        match found {
            Ok(value) => value,
            Err(why) => json!({"error": with_lines(&why, source)}),
        }
        .to_string()
    }
}

impl Repository {
    fn find(&self, path: &Path, source: &str) -> Result<Value, String> {
        let parsed = qedo_core::parse(source);
        if parsed.model.annotations.is_empty() {
            return Ok(Value::Null);
        }
        if parsed.has_errors() {
            return Err("fix the model first".into());
        }
        let root = Path::new("");
        // The files of its modules are asked for like any other. One that is not
        // there, or has mistakes, does not hide the actions of the model itself.
        let load = |file: &str| {
            let file = path.parent().unwrap_or(root).join(file);
            self.files.read(&self.files.canonical(&file)?)
        };
        let mut whole = parsed.model.clone();
        let errors = qedo_core::modules::expand(&mut whole, source.len(), Some(&load));
        let known = errors.is_empty().then_some(&whole);
        let mut plan = native::bindings_in(&self.files, path, &parsed.model, known, Some(root))?;
        let results = plan.resolve_each(&self.files);
        let mut actions = results
            .into_iter()
            .map(|(action, result)| {
                let target = &plan.actions[&action];
                let mut row = json!({
                    "action": action,
                    "line": line(source, target.offset as usize),
                    "host": target.host,
                });
                let place = result.and_then(|()| {
                    let text = self.files.read(&target.files[0])?;
                    let at = target.definition.unwrap_or_default();
                    Ok(json!({
                        "method": target.method,
                        "file": target.files[0],
                        "line": line(&text, at),
                    }))
                });
                match place {
                    Ok(place) => row["found"] = place,
                    Err(why) => row["error"] = with_lines(&why, source).into(),
                }
                row
            })
            .collect::<Vec<_>>();
        // One mistake can lead to more, so only the first is shown.
        actions.extend(errors.into_iter().next().map(|e| {
            let e = whole.place(e);
            let line = line(source, e.span.start as usize);
            let why = format!("no action of a module is looked up: {}", e.message);
            json!({"action": "modules", "line": line, "host": "", "error": why})
        }));
        Ok(json!({"actions": actions, "ignored": plan.ignored}))
    }
}

fn line(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

/// The command line reports byte offsets in the model. People count lines.
/// Other messages quote names from the repository, which can say anything.
fn with_lines(message: &str, source: &str) -> String {
    let before = [
        "no matching source for @location ",
        "conflicting @location and @bind file ",
        "ambiguous @bind file ",
        "@action ",
    ];
    let Some((before, rest)) = before.iter().find_map(|text| {
        let rest = message.strip_prefix(text)?;
        Some((text, rest.strip_prefix("at byte ")?))
    }) else {
        return message.into();
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let offset = rest[..digits].parse::<usize>().unwrap_or_default();
    format!(
        "{before}on line {}{}",
        line(source, offset),
        &rest[digits..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const JAVA: &str = "package a;\n\nclass Bank {\n    boolean pay() { return true; }\n}\n";
    const MODEL: &str = "# The bank\n@location(\"../src\")\nmodel \"Bank\"\nvar n: 0..1 = 0\naction pay:\n    when n == 0\n    n = 1\naction refund:\n    when n == 1\n    n = 0\n@ignore\naction audit:\n    when n == 1\n";

    fn repository() -> Repository {
        let files = [
            "src/Bank.java",
            "src/Help.java",
            "src/build/X.java",
            "Top.java",
            "m/bank.qed",
        ];
        let mut repo = Repository::new(files.map(String::from).into(), vec!["src/link".into()]);
        repo.provide("src/Help.java", "class Help {}".into());
        repo
    }

    fn ask(repo: &Repository, source: &str) -> Value {
        serde_json::from_str(&repo.bindings("m/bank.qed", source)).unwrap()
    }

    #[test]
    fn asks_for_files_and_then_finds_the_methods() {
        let mut repo = repository();
        // The build folder is skipped, and what is known is not asked again.
        assert_eq!(ask(&repo, MODEL), json!({"wanted": ["src/Bank.java"]}));
        repo.provide("src/Bank.java", JAVA.into());
        assert_eq!(
            ask(&repo, MODEL),
            json!({
                "ignored": ["audit"],
                "actions": [
                    {"action": "pay", "line": 5, "host": "Bank",
                     "found": {"method": "pay", "file": "src/Bank.java", "line": 4}},
                    {"action": "refund", "line": 8, "host": "Bank",
                     "error": "missing method Bank.refund"},
                ],
            })
        );
        repo.unavailable("src/Bank.java", "src/Bank.java is too large".into());
        let answer = ask(&repo, MODEL);
        assert_eq!(answer["actions"][0]["error"], "src/Bank.java is too large");
    }

    #[test]
    fn stays_inside_the_repository() {
        let mut repo = repository();
        repo.provide("Top.java", JAVA.into());
        let at = |place: &str| MODEL.replace("../src", place);
        assert_eq!(
            ask(&repo, &at("../Top.java"))["actions"][0]["found"]["file"],
            "Top.java"
        );
        for (place, why) in [
            ("../../src", "source outside workspace"),
            ("/src", "workspace navigation requires relative paths"),
            ("../src/link", "workspace navigation cannot follow symlinks"),
            (
                "../gone",
                "no matching source for @location on line 2 (../gone, package *)",
            ),
        ] {
            assert_eq!(ask(&repo, &at(place)), json!({"error": why}), "{place}");
        }
    }

    #[test]
    fn names_that_look_like_places_stay_as_they_are() {
        let mut repo = repository();
        repo.provide("src/Bank.java", JAVA.into());
        let name = "at byte 99999999";
        let answer = ask(&repo, &MODEL.replace("Bank", name));
        assert_eq!(
            answer["actions"][0]["error"],
            format!("missing host {name} for pay")
        );
        let answer = ask(&repo, &MODEL.replace("src", name));
        assert_eq!(
            answer["error"],
            format!("no matching source for @location on line 2 (../{name}, package *)")
        );
    }

    #[test]
    fn asks_only_for_files_of_the_package() {
        let with_model = |files: [String; 2]| {
            let files = files.into_iter().chain(["m/bank.qed".into()]);
            Repository::new(files.collect(), vec![])
        };
        for name in ["rs", "ts"] {
            let files = ["a", "b"].map(|dir| format!("src/{dir}/Bank.{name}"));
            let repo = with_model(files);
            let wanted = json!({"wanted": [format!("src/a/Bank.{name}")]});
            // In the location, or in the name of the type.
            for (from, to) in [
                ("../src\"", "../src\", package=\"a\""),
                ("model", "@bind(\"a.Bank\")\nmodel"),
            ] {
                assert_eq!(ask(&repo, &MODEL.replacen(from, to, 1)), wanted, "{to}");
            }
        }
        // Java names its package in the text.
        let files = ["a", "b"].map(|dir| format!("src/{dir}/Bank.java"));
        let repo = with_model(files.clone());
        let source = MODEL.replacen("model", "@bind(\"a.Bank\")\nmodel", 1);
        assert_eq!(ask(&repo, &source), json!({ "wanted": files }));
    }

    #[test]
    fn asks_for_modules_and_finds_their_actions() {
        let files = ["src/Bank.java", "lib/part.qed", "m/bank.qed"];
        let mut repo = Repository::new(files.map(String::from).into(), vec![]);
        repo.provide("src/Bank.java", JAVA.into());
        let model = "@location(\"../src\")\nmodel \"Bank\"\n@action(\"spend\", \"pay\")\nuse \"../lib/part.qed\" as L\n";
        assert_eq!(ask(&repo, model), json!({"wanted": ["lib/part.qed"]}));
        let part = "model \"Part\"\nvar n: 0..1 = 0\naction spend:\n    n = 1\n";
        repo.provide("lib/part.qed", part.into());
        assert_eq!(
            ask(&repo, model)["actions"],
            json!([{"action": "L.spend", "line": 4, "host": "Bank",
                    "found": {"method": "pay", "file": "src/Bank.java", "line": 4}}])
        );
        let wrong = model.replace("spend", "gone");
        assert_eq!(
            ask(&repo, &wrong)["error"],
            "@action on line 3 names gone, but the actions that L has from a module are {\"spend\"}. Those of an actor with `is` are named before that actor"
        );
        // The actions of the model itself are found without the module.
        let model = MODEL.replace("var n", "use \"gone.qed\" as L\nvar n");
        let actions = &ask(&repo, &model)["actions"];
        assert_eq!(actions[0]["found"]["method"], "pay");
        assert_eq!(
            actions[2],
            json!({"action": "modules", "line": 4, "host": "",
                   "error": "no action of a module is looked up: cannot read this file: m/gone.qed: no such file"})
        );
        repo.provide("lib/part.qed", "model \"Part\"\nvar ?\nvar ?\n".into());
        let actions = &ask(&repo, &model.replace("gone", "../lib/part"))["actions"];
        let error = "no action of a module is looked up: ../lib/part.qed, line 2: unexpected character: '?'";
        assert_eq!(actions[2]["error"], error);
        assert_eq!(actions[3], Value::Null);
    }

    #[test]
    fn needs_annotations_and_a_valid_model() {
        let repo = repository();
        assert_eq!(ask(&repo, "var n: 0..1 = 0"), Value::Null);
        assert_eq!(
            ask(&repo, &format!("{MODEL}var ?")),
            json!({"error": "fix the model first"})
        );
    }
}
