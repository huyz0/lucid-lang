//! Classic models from other tools, ported to Lucid (see the header comment in
//! each file for its source). Each must parse without errors and match its
//! golden outline in `tests/scenarios/<name>.outline`, which pins down the
//! tree the parser builds, including operator precedence.
//!
//! After an intended parser change, regenerate the outlines with
//! `UPDATE_OUTLINES=1 cargo test -p lucid-core --test scenarios` and review
//! the diff.

use std::fs;
use std::path::PathBuf;

fn scenario_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/scenarios")
}

#[test]
fn scenarios_parse_and_match_their_outlines() {
    let update = std::env::var_os("UPDATE_OUTLINES").is_some();
    let mut paths: Vec<PathBuf> = fs::read_dir(scenario_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "lucid"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 25, "only {} scenarios", paths.len());

    let mut failures = Vec::new();
    for path in &paths {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        let result = lucid_core::parse(&src);
        if result.has_errors() {
            let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render(&src)).collect();
            failures.push(format!(
                "{name}.lucid does not parse:\n{}",
                rendered.join("\n")
            ));
            continue;
        }
        let actual = lucid_core::outline(&result.model);
        let golden = path.with_extension("outline");
        if update {
            fs::write(&golden, &actual).unwrap();
            continue;
        }
        match fs::read_to_string(&golden) {
            Ok(expected) if expected == actual => {}
            Ok(expected) => failures.push(format!(
                "{name}: outline changed\n--- expected\n{expected}\n--- actual\n{actual}"
            )),
            Err(_) => failures.push(format!(
                "{name}: no {name}.outline; run with UPDATE_OUTLINES=1 to create it"
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Every scenario names where it came from, so the corpus can be checked
/// against the original tools later.
#[test]
fn scenarios_cite_their_source() {
    for entry in fs::read_dir(scenario_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "lucid") {
            let src = fs::read_to_string(&path).unwrap();
            let header: String = src.lines().take_while(|l| l.starts_with('#')).collect();
            assert!(
                ["Ported from", "Exercises", "From"]
                    .iter()
                    .any(|w| header.contains(w)),
                "{} does not say where it comes from",
                path.display()
            );
        }
    }
}
