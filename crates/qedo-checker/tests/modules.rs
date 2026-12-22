//! `use`: models with modules, through the whole checker.

use qedo_checker::explore::Options;
use qedo_checker::{check_with, Report, Verdict};
use qedo_core::ast::{CheckItem, ItemKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Files = &'static [(&'static str, &'static str)];

fn options(files: &[(&str, &str)]) -> Options {
    let owned = files.iter().map(|(n, t)| (n.to_string(), t.to_string()));
    let files: Vec<(String, String)> = owned.collect();
    Options {
        load: Some(Arc::new(move |path: &str| {
            let found = files.iter().find(|(name, _)| name == path);
            found.map(|f| f.1.clone()).ok_or("no such file".into())
        })),
        ..Options::default()
    }
}

fn check(src: &str, files: Files) -> Report {
    match check_with(src, &options(files)) {
        Ok(mut reports) => reports.remove(0),
        Err(errors) => {
            let errors: Vec<_> = errors.iter().map(|e| e.render(src)).collect();
            panic!("{}", errors.join("\n"))
        }
    }
}

fn errors(src: &str, files: Files) -> Vec<(u32, String)> {
    let errors = check_with(src, &options(files)).unwrap_err();
    let errors = errors.into_iter().map(|e| (e.span.start, e.message));
    errors.collect()
}

fn models(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            models(&path, out);
        } else if path.extension().is_some_and(|e| e == "qed") {
            out.push(path);
        }
    }
}

/// Settings and the end belong to the model, so a module leaves them out.
/// This keeps the ones that change the state space, with the names of `M`.
fn with_settings(source: &str) -> Option<(String, String)> {
    let model = qedo_core::parse(source).model;
    let mut alone = source.to_owned();
    let mut lines = vec![];
    for item in model.items.iter().rev() {
        match &item.kind {
            // `possible` and scenarios stay behind too.
            ItemKind::Refines { .. } | ItemKind::Use { .. } => return None,
            ItemKind::Check(items) => {
                let named = |i: &CheckItem| match i {
                    CheckItem::Sweep { name, .. } => name.name != "int",
                    CheckItem::Setting { words, .. } => {
                        matches!(words[0].name.as_str(), "ignore" | "explore")
                    }
                };
                if items.iter().any(named) {
                    return None;
                }
                let text = source[item.span.range()].trim_end();
                lines.push(format!("{text}\n"));
            }
            ItemKind::DoneWhen(_) => {
                alone.replace_range(item.span.range(), "");
            }
            _ => {}
        }
    }
    let used = format!("use \"m.qed\" as M\n{}", lines.concat());
    Some((alone, used))
}

/// A constant for each word of a source that can be the name of one.
fn constants(source: &str) -> String {
    let words = source.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let words: std::collections::BTreeSet<&str> = words.collect();
    let lines = words.iter().map(|word| format!("const {word} = 0\n"));
    let fine = |line: &String| check_with(&format!("{line}var x: 0..1 = 0\n"), &options(&[]));
    lines.filter(|line| fine(line).is_ok()).collect()
}

/// A model that only uses another one is the same model, whatever names it
/// declares itself.
#[test]
fn every_model_works_as_a_module() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    models(&root.join("examples"), &mut files);
    models(&root.join("crates/qedo-checker/tests/cases"), &mut files);
    models(&root.join("crates/qedo-core/tests/scenarios"), &mut files);
    files.sort();
    let limits = Options {
        max_states: Some(3000),
        ..Options::default()
    };
    let mut checked = 0;
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        let Some((alone, used)) = with_settings(&source) else {
            continue;
        };
        let Ok(alone) = check_with(&alone, &limits) else {
            continue;
        };
        let loaded = Options {
            max_states: Some(3000),
            ..options(&[("m.qed", &source)])
        };
        let used = constants(&source) + &used;
        let used =
            check_with(&used, &loaded).unwrap_or_else(|e| panic!("{}: {e:?}", file.display()));
        let (a, b) = (&alone[0], &used[0]);
        assert_eq!(
            (a.states, a.steps),
            (b.states, b.steps),
            "{}",
            file.display()
        );
        for result in &b.results {
            let Some(name) = result.name.strip_suffix(" (M)") else {
                continue;
            };
            let same = a.result(name).unwrap();
            let holds = |v: &Verdict| std::mem::discriminant(v);
            assert_eq!(
                holds(&result.verdict),
                holds(&same.verdict),
                "{}: {name}",
                file.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 60, "only {checked} models");
}

const LOCK: &str = r#"model "Lock"
const N = 2
var held: User or none = none
def free = held == none
actor User count N:
    var turns: 0..2 = 0
    process:
        loop:
            when free
            held = me
            then
            assert held == me
            held = none
            then
            when turns < 2
            turns += 1
expect "one": always (free or held in User)
expect "taken": possible not free
done when all u in User: u.turns == 2
"#;

#[test]
fn an_actor_takes_a_role() {
    let src = r#"
use "lock.qed" as Lock with N = Size
const Size = 1
var steals: 0..1 = 0
actor Client count Size is Lock.User:
    var seen: 0..2 = 0
    action Look:
        when seen != turns
        seen = turns
action Steal:
    when steals < LIMIT and not Lock.free
    steals += 1
    Lock.held = none
check:
    deadlock off
"#;
    let files: Files = &[("lock.qed", LOCK)];
    let report = check(&src.replace("LIMIT", "0"), files);
    assert!(report.all_hold());
    assert!(report.result("one (Lock)").is_some());
    assert!(report.result("taken").is_none());
    assert_eq!(report.model.actors.len(), 1);
    assert_eq!(report.model.actors[0].copies, 1);

    // The model can break what the module relies on.
    let src = src.replace("LIMIT", "1");
    let report = check(&src, files);
    let text = qedo_checker::render(&report);
    assert!(
        text.contains("assertion on line 12 of lock.qed failed"),
        "{text}"
    );
    assert!(text.contains("is at line 12 of lock.qed"), "{text}");
    // Positions are those of the model's own file.
    let json = qedo_checker::json::editor_document(&src, &[report]);
    for line in json.split("\"line\":").skip(1) {
        let line: String = line.chars().take_while(char::is_ascii_digit).collect();
        assert!(
            line.parse::<usize>().unwrap() < src.lines().count(),
            "{json}"
        );
    }
    let one = json.split("\"name\":\"one (Lock)\"").nth(1).unwrap();
    assert!(one.contains("\"line\":2,"), "{one}");
}

#[test]
fn a_restart_resets_what_the_actor_and_its_role_say() {
    let files: Files = &[(
        "m.qed",
        "actor Role count 1 (may crash, restart resetting a):\n    var a: 0..1 = 0\n    action Up:\n        a = 1\n",
    )];
    let src = "
use \"m.qed\" as M
actor C is M.Role (may crash, restart resetting b):
    var b: 0..1 = 0
    var kept: 0..1 = 0
    action Set:
        b = 1
        kept = 1
expect \"a\": always C[1].a >= was C[1].a
expect \"b\": always C[1].b >= was C[1].b
expect \"kept\": always C[1].kept >= was C[1].kept
";
    let report = check(src, files);
    let holds = ["a", "b", "kept"]
        .map(|name| matches!(report.result(name).unwrap().verdict, Verdict::Holds));
    assert_eq!(holds, [false, false, true]);
}

#[test]
fn notes_and_errors_of_a_module_name_its_file() {
    let files: Files = &[
        ("a.qed", "var x: 0..1 = 0\naction A:\n    x = y\n    x = z\n"),
        ("b.qed", "use \"a.qed\" as A\n"),
        (
            "c.qed",
            "channel c: 0..1 max 1 (lossy)\nactor P:\n    process:\n        receive 0 from c\nexpect \"e\": eventually P is done\ncheck:\n    deadlock off\n",
        ),
    ];
    let src = "# first\nuse \"b.qed\" as B\nvar q: 0..1 = 2 + none\n";
    let got = errors(src, files);
    let undefined = |line, name| {
        (
            12,
            format!("a.qed, line {line}: `B.A.{name}` is not defined"),
        )
    };
    assert_eq!(got, [undefined(3, "y"), undefined(4, "z")]);

    let src = "# first\nuse \"c.qed\" as C\n";
    let report = check(src, files);
    assert_eq!(report.model.notes.len(), 1);
    assert!(report.model.notes[0].contains("`C.P`"));
    assert_eq!(report.model.note_spans[0].start, 12);
}

#[test]
fn the_example_holds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let options = options(&[("lock.qed", &read("lock.qed"))]);
    let source = read("transfer.qed");
    let report = check_with(&source, &options).unwrap().remove(0);
    assert!(report.all_hold());
    assert_eq!(report.states, 21);

    // In the opposite order each transfer can wait for the other.
    let locks = [
        "when Alice.free\n        Alice.held = me",
        "when Bob.free\n        Bob.held = me",
    ];
    let start = "    process:\n        ";
    let swapped = source
        .replace(start, &format!("{start}pick first from {{true, false}}\n        way = first\n        then\n        when way or Bob.free\n        when not way or Alice.free\n        if way: Alice.held = me\n        else: Bob.held = me\n        then\n        when way or Alice.free\n        when not way or Bob.free\n        if way: Bob.held = me\n        else: Alice.held = me\n        then read\n        "))
        .replace(&format!("{}\n        then lock_bob\n        {}\n        then read\n        ", locks[0], locks[1]), "")
        .replace("    var seen", "    var way: bool = true\n    var seen");
    let text = match check_with(&swapped, &options) {
        Ok(reports) => qedo_checker::render(&reports[0]),
        Err(e) => panic!("{e:?}\n{swapped}"),
    };
    assert!(text.contains("✗ no deadlock"), "{text}");
}
