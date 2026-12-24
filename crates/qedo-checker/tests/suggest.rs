//! Helper rules that make a proof possible, with the real solver.
#![cfg(unix)]
use qedo_checker::suggest::{suggest, Question, Task};
use qedo_induct::{prove, Limits, Report, Verdict, Z3};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn ask(text: &str, q: Question) -> std::io::Result<Report> {
    // The mutation job keeps the solver off `PATH`, and names its directory.
    let dir = std::env::var_os("QEDO_TEST_SOLVER").map(PathBuf::from);
    let z3 = Z3 {
        program: dir.map_or("z3".into(), |dir| dir.join("z3")),
        timeout: if q.quick { 1000 } else { 20_000 },
    };
    let limits = Limits {
        named: q.sizes.to_vec(),
        together: q.together,
        ..Limits::default()
    };
    let model = qedo_core::parse(text).model;
    let report = prove(text, &model, limits, &mut |s| z3.ask(s), &mut |_, _| true)?;
    Ok(report.unwrap_or_else(|why| panic!("{why:?}")))
}

/// None of these rules is proved alone, and each one is with what is found.
#[test]
fn rules_that_need_help() {
    for name in ["lock", "forks", "votes"] {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/suggest/models");
        let src = std::fs::read_to_string(format!("{dir}/{name}.qed")).unwrap();
        // More than half of any number is too hard for the solver.
        let src = src.replace("    N in 2..3\n", "");
        let alone = Question {
            text: &src,
            sizes: &[],
            together: None,
            quick: false,
        };
        assert_ne!(ask(&src, alone).unwrap().rules[0].verdict, Verdict::Proved);
        let task = Task {
            src: &src,
            parse: &qedo_core::parse,
            workers: 2,
            seed: 1,
            skip: &BTreeSet::new(),
            end: Instant::now() + Duration::from_secs(120),
        };
        let mut said = vec![];
        let mut prove = |q: Question| ask(q.text, q);
        let found = suggest(&task, &mut prove, &mut |text| said.push(text)).unwrap();
        let report = found.report.unwrap_or_else(|| panic!("{name}: {said:?}"));
        assert_eq!(report.rules[0].verdict, Verdict::Proved, "{name}: {said:?}");
        assert!(!found.rules.is_empty() && !found.late);
        // The text of each rule goes into the model as it is.
        let mut text = src.trim_end().to_owned() + "\n";
        for (name, rule) in &found.rules {
            text += &format!("expect \"{name}\": {rule}\n");
        }
        let all = Question {
            text: &text,
            sizes: &[],
            together: None,
            quick: false,
        };
        let report = ask(&text, all).unwrap();
        let n = 1 + found.rules.len();
        assert!(report.rules[..n]
            .iter()
            .all(|one| one.verdict == Verdict::Proved));
    }
}
