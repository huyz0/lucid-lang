//! `refines`: what it stands for, as text.
//!
//! Each file in `tests/refine` holds a simpler model, a line of `=====`, a
//! detailed model that refines it, and after another line what
//! [`qedo_core::refine::parse`] makes of it. `UPDATE_GOLDEN=1` writes the
//! last part.

use std::path::Path;

const LINE: &str = "=====\n";
const NEXT: &str = "-----\n";

fn load<'a>(simple: &'a str) -> impl Fn(&str) -> Result<String, String> + 'a {
    move |path| match path {
        "simple.qed" => Ok(simple.into()),
        _ => Err("no such file".into()),
    }
}

fn expanded(simple: &str, detailed: &str) -> String {
    let parsed = qedo_core::refine::parse(detailed, Some(&load(simple)));
    match parsed.diagnostics.as_slice() {
        [] => {
            let model = &parsed.model;
            // A check looks at the kinds of values in expressions at an empty
            // place, which the text does not show.
            let empty = |span: &&str| {
                let ends = span.split([' ', ',', '}']).next().unwrap().split_once("..");
                ends.is_some_and(|(start, end)| start == end)
            };
            let all = format!("{:?}", model.items);
            let looks = all.split("span: ").filter(empty).count();
            let looks = match looks {
                0 => String::new(),
                n => format!("looks at the kinds of values {n} times\n"),
            };
            qedo_core::outline(model) + &looks
        }
        errors => {
            let errors = errors.iter().map(|e| e.render(detailed) + "\n");
            errors.collect()
        }
    }
}

#[test]
fn golden() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/refine");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut wrong = vec![];
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    assert!(files.len() > 6);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut parts = text.split(LINE);
        let (simple, detailed) = (parts.next().unwrap(), parts.next().unwrap());
        // A part can hold several models. Each pair is a case.
        let mut got = vec![];
        for simple in simple.split(NEXT) {
            got.extend(detailed.split(NEXT).map(|d| expanded(simple, d)));
        }
        let got = got.join(NEXT);
        let new = [simple, detailed, &got].join(LINE);
        if update {
            std::fs::write(&file, new).unwrap();
        } else if new != text {
            wrong.push(format!("{}:\n{}", file.display(), got));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_model_without_refines_stays_as_it_is() {
    let src = "var x: 0..3 = 0\nexpect \"small\": always x < 3\n";
    let parsed = qedo_core::refine::parse(src, Some(&load("")));
    assert_eq!(parsed.model, qedo_core::parse(src).model);
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn syntax_errors_come_first() {
    let src = "var x 0\nrefines \"missing.qed\"\n";
    let parsed = qedo_core::refine::parse(src, Some(&load("")));
    assert_eq!(
        parsed.diagnostics,
        qedo_core::parse(src).diagnostics,
        "the simpler model is not read"
    );
}

#[test]
fn paths_through_an_action_are_limited() {
    let model = |n: usize| {
        let body = "    if x == 0:\n        x = 1\n".repeat(n);
        format!("var x: 0..1 = 0\naction A:\n{body}")
    };
    let errors = |n: usize| {
        let simple = model(n);
        let detailed = "var x: 0..1 = 0\nrefines \"simple.qed\"\n";
        let parsed = qedo_core::refine::parse(detailed, Some(&load(&simple)));
        let errors = parsed.diagnostics.into_iter().map(|d| d.message);
        errors.collect::<Vec<_>>()
    };
    assert_eq!(errors(7), Vec::<String>::new());
    assert_eq!(
        errors(8),
        ["simple.qed, line 17: `refines` does not support an action with this many paths"]
    );
}

#[test]
fn a_definition_can_be_used_often() {
    let uses = "    when f(x) == x\n".repeat(60);
    let simple = format!("var x: 0..1 = 0\ndef f(i: int) = i\naction A:\n{uses}");
    let detailed = "var x: 0..1 = 0\nrefines \"simple.qed\"\n";
    let parsed = qedo_core::refine::parse(detailed, Some(&load(&simple)));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
}

#[test]
fn patterns_need_no_file() {
    use qedo_core::patterns;
    let src = "var x: bool = false\nrefines \"patterns/once\" where Requests means 1..1, effects means {1: 0}\nrefines \"once.qed\"\n";
    let parsed = qedo_core::refine::parse(src, None);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let outline = qedo_core::outline(&parsed.model);
    // The other one stays, since its file cannot be read.
    assert!(outline.contains("\nrefines \"once.qed\"\n"), "{outline}");
    assert!(
        outline.contains("\"starts like patterns/once\""),
        "{outline}"
    );
    assert!(!outline.contains("refines \"patterns/once\""), "{outline}");

    assert_eq!(patterns::source("none"), None);
    let lock = patterns::source("lock").unwrap();
    assert!(lock.contains("model \"Lock\""));
    let retry = patterns::source("retry").unwrap();
    assert_eq!(
        patterns::about(retry),
        "A request is tried a limited number of times, and never after it succeeded."
    );
}
