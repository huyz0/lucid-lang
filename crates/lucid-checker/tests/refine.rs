//! `refines`: a detailed model against a simpler one.

use lucid_checker::explore::Options;
use lucid_checker::{check_with, Verdict};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Whether the detailed model starts like the simpler one, and whether its
/// steps are steps of that model, or the first error.
fn refines(simple: &str, detailed: &str) -> Result<[bool; 2], String> {
    let simple = simple.to_owned();
    let opts = Options {
        load: Some(Arc::new(move |_| Ok(simple.clone()))),
        max_states: Some(3000),
        ..Options::default()
    };
    let detailed = format!("{detailed}\nrefines \"simple.lucid\"\n");
    let reports = check_with(&detailed, &opts).map_err(|errors| errors[0].message.clone())?;
    // A model without a valid initial state has no results.
    if reports.iter().any(|r| r.results.is_empty()) {
        return Err("no initial state".into());
    }
    let holds = |name: &str| {
        let results = reports.iter().map(|r| r.result(name).expect("the rule"));
        // A search that stops early holds as far as it went.
        let mut verdicts = results.map(|r| !matches!(r.verdict, Verdict::Fails(_)));
        verdicts.all(|holds| holds)
    };
    Ok([
        holds("starts like simple.lucid"),
        holds("each step is a step of simple.lucid"),
    ])
}

fn models(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            models(&path, out);
        } else if path.extension().is_some_and(|e| e == "lucid") {
            out.push(path);
        }
    }
}

/// The translation of each action explains at least the steps it takes.
#[test]
fn every_model_refines_itself() {
    let mut files = vec![];
    for dir in ["examples", "crates"] {
        models(&root().join(dir), &mut files);
    }
    let mut checked = 0;
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        match refines(&source, &source) {
            Ok(holds) => {
                assert_eq!(holds, [true, true], "{}", file.display());
                checked += 1;
            }
            // Models with channels, processes or errors.
            Err(_) => continue,
        }
    }
    assert!(checked >= 40, "only {checked} models");
}

/// A change to a model that adds steps or initial states is found.
#[test]
fn changes_that_add_behaviour_are_found() {
    let simple = "
type Light = red | green | Dim(level: 0..2)
type P = {at: 0..2, ok: bool}
var light: Light = red
var p: P = P { at: 0, ok: false }
var x: 0..3 = 0
var m: map 0..1 to 0..2 = {0: 0, 1: 0}
action Up(n: 1..2):
    when x + n <= 3 and light != green
    x += n
action Switch:
    match light:
        case red: light = Dim(1)
        case Dim(l):
            if l == 2:
                light = green
            else:
                light = Dim(l + 1)
        case green:
            pick l from {0, 2}
            light = Dim(l)
action Part(i: 0..1):
    when m[i] == 0
    m[i] = 2
    p.at = i
action Reset:
    when p.at == 1
    x = 0
    p.ok = true
";
    assert_eq!(refines(simple, simple), Ok([true, true]));
    let cases = [
        ("light: Light = red", "light: Light = green", [false, true]),
        ("x: 0..3 = 0", "x: 0..3 = any", [false, true]),
        ("x: 0..3 = 0", "x: 0..3 = any of {0}", [true, true]),
        ("Up(n: 1..2)", "Up(n: 1..3)", [true, false]),
        ("Up(n: 1..2)", "Up(n: 2..2)", [true, true]),
        (" and light != green", "", [true, false]),
        ("x += n", "x = n", [true, false]),
        ("if l == 2", "if l == 1", [true, false]),
        ("Dim(l + 1)", "Dim(l)", [true, true]),
        ("from {0, 2}", "from {0, 1}", [true, false]),
        ("from {0, 2}", "from {0}", [true, true]),
        ("m[i] = 2", "m[i] = 1", [true, false]),
        ("m[i] = 2", "m[1 - i] = 2", [true, false]),
        ("p.at = i", "p.at = 0", [true, false]),
        ("    x = 0\n", "", [true, false]),
        ("p.at == 1", "p.at == 1 and x == 2", [true, true]),
        ("p.at == 1", "p.at != 2", [true, false]),
    ];
    for (old, new, holds) in cases {
        assert!(simple.contains(old), "{old}");
        let detailed = simple.replacen(old, new, 1);
        assert_eq!(refines(simple, &detailed), Ok(holds), "{old} -> {new}");
    }
}

#[test]
fn a_step_must_keep_to_the_simpler_types() {
    let simple = "var x: 0..2 = 0\naction Up:\n    x += 1\n";
    let detailed = simple.replace("0..2", "0..3") + "check:\n    deadlock off\n";
    assert_eq!(refines(simple, &detailed), Ok([true, false]));
}

#[test]
fn mistakes_name_the_simpler_file() {
    assert_eq!(
        refines("var y: 0..1 = 0\n", "var x: 0..1 = 0\n"),
        Err("`refines` does not say what the variable `y` of simple.lucid means".into())
    );
    assert_eq!(
        refines(
            "var x: 0..1\naction A:\n    for i in 0..1:\n        x = i\n",
            "var x: 0..1\n"
        ),
        Err("simple.lucid, line 3: `refines` does not support this statement".into())
    );
}

#[test]
fn without_the_file_a_note_says_so() {
    let src = "var x: 0..1 = 0\nrefines \"simple.lucid\"\n";
    let reports = check_with(src, &Options::default()).unwrap();
    assert!(reports[0].result("starts like simple.lucid").is_none());
    let text = lucid_checker::render(&reports[0]);
    let note = "`refines` is not checked here: cannot read simple.lucid";
    assert!(text.contains(note), "{text}");
}

fn lucid(args: &[&str]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lucid"));
    let out = command.args(args).current_dir(root()).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn the_command_reads_the_file_next_to_the_model() {
    let (code, out) = lucid(&["check", "examples/two_step.lucid"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("✓ \"each step is a step of bank.lucid\" holds"),
        "{out}"
    );

    let dir = std::env::temp_dir().join(format!("lucid-refine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = std::fs::read_to_string(root().join("examples/two_step.lucid")).unwrap();
    let file = dir.join("two_step.lucid");
    let path = file.to_str().unwrap();
    std::fs::write(&file, &source).unwrap();
    let (code, out) = lucid(&["check", path]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("cannot read this file"), "{out}");

    std::fs::copy(root().join("examples/bank.lucid"), dir.join("bank.lucid")).unwrap();
    assert_eq!(lucid(&["check", path]).0, Some(0));
    let twice = source.replace("on_the_way += 10", "on_the_way += 20");
    std::fs::write(&file, twice).unwrap();
    let (code, out) = lucid(&["check", path]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("✗ \"each step is a step of bank.lucid\" fails after 1 step:"),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
