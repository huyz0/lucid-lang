//! Lucid View JSON golden tests. The saved documents double as the fixtures of
//! the browser renderer (`web/lucid-react/test/fixtures`), so the renderer is
//! always tested against what the checker writes today. `UPDATE_GOLDEN=1`
//! rewrites them; review the diff (and the renderer's snapshots).

use lucid_checker::json;
use std::path::{Path, PathBuf};

fn doc(src: &str) -> String {
    match lucid_checker::check(src) {
        Ok(reports) => json::document(src, &reports),
        Err(diags) => json::errors(src, &diags),
    }
}

/// Models whose documents are saved: the examples, every ported classic that
/// is quick in a debug build, and the feature cases that exercise the rest of
/// the format.
fn models() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for dir in [
        "../../examples",
        "../lucid-core/tests/scenarios",
        "tests/json",
    ] {
        for e in std::fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            let slow = p.file_stem().is_some_and(|s| s == "paxos");
            if p.extension().is_some_and(|e| e == "lucid") && !slow {
                out.push(p);
            }
        }
    }
    for case in [
        "monitors",
        "pools",
        "faults",
        "timers",
        "channel_options",
        "liveness",
        "sweep_int",
        "limits",
        "unsupported",
        "errors_types",
        "bad_init",
        "types",
        "too_many_conditions",
        "settings",
    ] {
        out.push(root.join(format!("tests/cases/{case}.lucid")));
    }
    out.sort();
    out
}

#[test]
fn fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = root.join("../../web/lucid-react/test/fixtures");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let files = models();
    let failures: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = files
            .iter()
            .map(|path| {
                let fixtures = &fixtures;
                s.spawn(move || {
                    let src = std::fs::read_to_string(path).unwrap();
                    let got = doc(&src);
                    let name = path.file_stem().unwrap().to_str().unwrap();
                    let out = fixtures.join(format!("{name}.json"));
                    if update {
                        std::fs::create_dir_all(fixtures).unwrap();
                        std::fs::write(&out, &got).unwrap();
                        return None;
                    }
                    let want = std::fs::read_to_string(&out).unwrap_or_default();
                    (got != want).then(|| name.to_string())
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().unwrap())
            .collect()
    });
    assert!(
        failures.is_empty(),
        "JSON changed for {} (UPDATE_GOLDEN=1 to accept)",
        failures.join(", ")
    );
}

#[test]
fn strings_are_escaped() {
    let src = "model \"a \\\"quoted\\\" \\\\ name\"\nvar x: 0..1 = 0\naction Up:\n    when x < 1\n    x += 1\n";
    let d = doc(src);
    assert!(d.contains(r#""name":"a \"quoted\" \\ name""#), "{d}");
}

#[test]
fn control_characters_are_escaped() {
    // Diagnostics render with line breaks and tabs.
    let d = doc("var x: 0..3 = \n\tbad\r\n");
    assert!(d.contains("\\n"), "{d}");
    assert!(!d.contains('\t') && !d.contains('\r'), "{d}");
    let start = d.find("\"text\":\"").unwrap();
    assert!(
        !d[start..].lines().nth(1).is_some_and(|l| !l.is_empty()),
        "{d}"
    );
}

#[test]
fn every_document_is_one_line_of_json() {
    for path in models() {
        let src = std::fs::read_to_string(&path).unwrap();
        let d = doc(&src);
        assert!(d.ends_with("}\n"), "{}", path.display());
        assert_eq!(d.lines().count(), 1, "{}", path.display());
        assert!(
            d.starts_with("{\"version\":1,\"models\":"),
            "{}",
            path.display()
        );
    }
}
