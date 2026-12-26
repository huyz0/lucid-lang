//! `use`: what it puts into a model, as text.
//!
//! Each file in `tests/modules` holds a model, after a line `===== name` each
//! file that it can read, and after a line `=====>` what
//! [`qedo_core::refine::parse`] makes of it. `UPDATE_GOLDEN=1` writes the
//! last part. The file of modules is shared by models that a line of `-----`
//! separates.

use qedo_core::{modules::Sources, refine, Span};
use std::collections::BTreeMap;
use std::path::Path;

const NEXT: &str = "-----\n";

fn expanded(files: &BTreeMap<&str, &str>, model: &str) -> String {
    let load = |path: &str| match files.get(path) {
        Some(text) => Ok(text.to_string()),
        None => Err(format!("no file {path}")),
    };
    let parsed = refine::parse(model, Some(&load));
    match parsed.diagnostics.as_slice() {
        [] => qedo_core::outline(&parsed.model),
        errors => errors.iter().map(|e| e.render(model) + "\n").collect(),
    }
}

#[test]
fn golden() {
    let everything = include_str!("models/everything.qed");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/modules");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut wrong = vec![];
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    assert!(files.len() >= 5);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let (sources, _) = text.split_once("=====>\n").unwrap();
        let mut parts = sources.split("===== ");
        let models = parts.next().unwrap();
        let mut modules = BTreeMap::from([("everything.qed", everything)]);
        modules.extend(parts.map(|p| p.split_once('\n').unwrap()));
        let got = models.split(NEXT).map(|m| expanded(&modules, m));
        let got = got.collect::<Vec<_>>().join(NEXT);
        let new = format!("{sources}=====>\n{got}");
        if update {
            std::fs::write(&file, new).unwrap();
        } else if new != text {
            wrong.push(format!("{}:\n{got}", file.display()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_module_knows_where_its_declarations_are() {
    let load = |path: &str| match path {
        "lib/a.qed" => Ok("var x: 0..1 = 0\nuse \"b.qed\" as B\nvar y: 0..1 = 1\n".into()),
        "lib/b.qed" => Ok("\nvar z: 0..1 = 0".into()),
        _ => Err(path.to_string()),
    };
    let src = "var own: 0..1 = 0\nuse \"lib/a.qed\" as A\n";
    let parsed = refine::parse(src, Some(&load));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let model = parsed.model;
    let at = Span::new(22, 33);
    assert_eq!(&src[at.range()], "\"lib/a.qed\"");
    let places: Vec<_> = model.items.iter().map(|i| model.locate(i.span)).collect();
    assert_eq!(
        places,
        [
            (Span::new(0, 17), None),
            (at, Some(("lib/a.qed", 1))),
            (at, Some(("lib/a.qed", 3))),
            (at, Some(("lib/b.qed", 2))),
        ]
    );
    // The end of the model's own file is not in a module.
    let end = Span::at(src.len());
    assert_eq!(model.locate(end), (end, None));
}

#[test]
fn a_problem_at_the_end_of_a_file_is_in_that_file() {
    let load = |path: &str| Ok(["var x", "var x: 0..1"][usize::from(path == "b")].into());
    let parsed = refine::parse("use \"a\" as A\nuse \"b\" as B\n", Some(&load));
    let messages: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
    assert_eq!(messages, ["a, line 1: expected ':' and a type after `x`"]);
}

#[test]
fn without_files_only_built_in_modules_are_read() {
    let src = "use \"patterns/lock\" as Lock\nuse \"library/quorums\" as Q\nuse \"lock.qed\" as Other\nactor A is Other.User\n";
    let parsed = refine::parse(src, None);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let outline = qedo_core::outline(&parsed.model);
    assert!(outline.contains("var Lock.held:"), "{outline}");
    assert!(outline.contains("def Q.is_majority("), "{outline}");
    assert!(outline.contains("use \"lock.qed\" as Other"), "{outline}");
    assert!(outline.contains("actor A is (. Other User)"), "{outline}");
}

#[test]
fn values_belong_to_a_module() {
    let can = qedo_core::modules::can_list;
    assert!(can("Names", "ana") && can("A.Names", "ana"));
    assert!(can("A.Names", "A.ana") && can("A.B.Names", "A.ana"));
    assert!(!can("Names", "A.ana") && !can("A.Names", "A.B.ana"));
    assert!(!can("AB.Names", "A.ana") && !can("B.Names", "A.ana"));
}

/// The text of each declaration, from the file that has it.
#[test]
fn sources() {
    let load = |path: &str| {
        Ok(match path {
            "one.qed" => "# one\nvar a: 0..1 = 0\n".to_owned(),
            _ => "var b: 0..2 = 0\n\naction Go:\n    b = 1\n".to_owned(),
        })
    };
    let text = "use \"one.qed\" as A\nuse \"two.qed\" as B\nvar own: bool = true\n";
    let parsed = refine::parse(text, Some(&load));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let mut sources = Sources::new(text, &parsed.model);
    let read = |sources: &Sources| {
        let items = parsed.model.items.iter();
        let found = items.filter_map(|i| {
            let (text, place) = sources.read(i.span)?;
            Some((
                text.trim_end().to_owned(),
                place.unwrap_or("nowhere".into()),
            ))
        });
        found.collect::<std::collections::BTreeSet<_>>()
    };
    let all = |own: &str| {
        let all = [
            ("var a: 0..1 = 0", "one.qed, line 2"),
            ("var b: 0..2 = 0", "two.qed, line 1"),
            ("action Go:\n    b = 1", "two.qed, line 3"),
            ("var own: bool = true", own),
        ];
        all.map(|(text, place)| (text.to_owned(), place.to_owned()))
            .into()
    };
    assert_eq!(read(&sources), all("line 3"));
    sources.made = true;
    assert_eq!(read(&sources), all("nowhere"));
    // What the model does not write has no text.
    assert_eq!(sources.read(Span::default()), None);
}
