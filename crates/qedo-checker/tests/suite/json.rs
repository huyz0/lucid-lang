//! Qedo View JSON golden tests. The saved documents double as the fixtures of
//! the browser renderer (`web/qedo-react/test/fixtures`), so the renderer is
//! always tested against what the checker writes today. `UPDATE_GOLDEN=1`
//! rewrites them; review the diff (and the renderer's snapshots).

use qedo_checker::json;
use std::path::{Path, PathBuf};

fn doc(src: &str) -> String {
    match qedo_checker::check(src) {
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
        "../qedo-core/tests/scenarios",
        "tests/json",
    ] {
        for e in std::fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            let slow = p.file_stem().is_some_and(|s| s == "paxos");
            if p.extension().is_some_and(|e| e == "qed") && !slow {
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
        out.push(root.join(format!("tests/cases/{case}.qed")));
    }
    out.sort();
    out
}

#[test]
fn fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = root.join("../../web/qedo-react/test/fixtures");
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
fn shown_values_are_checked() {
    let model = |view: &str| {
        doc(&format!(
            "var x: 0..1 = 0\naction Up:\n    when x < 1\n    x += 1\nview:\n{view}"
        ))
    };
    let d = model("    show next = x + 1\n    show half = 1 / x\n");
    let int = |v| format!(r#"{{"k":"int","v":{v}}}"#);
    // `half` has no value while x is 0.
    assert!(
        d.contains(&format!(r#""shown":{{"next":{}}}"#, int(1))),
        "{d}"
    );
    let both = format!(r#""shown":{{"next":{},"half":{}}}"#, int(2), int(1));
    assert!(d.contains(&both), "{d}");
    let d = model("    show a = x\n    show a = 1\n");
    assert!(d.contains("`a` is already shown"), "{d}");
    let d = model("    show x = 1\n");
    assert!(d.contains("`x` is already a variable"), "{d}");
    let d = model("    show ready = enabled(Up)\n");
    assert!(
        d.contains(r#""shown":{"ready":{"k":"bool","v":true}}"#),
        "{d}"
    );
    assert!(
        d.contains(r#""shown":{"ready":{"k":"bool","v":false}}"#),
        "{d}"
    );
    // Only the state is known, not the step to it.
    let d = model("    show a = just_up\ndef just_up = last step is Up\n");
    assert!(d.contains("`show` is about one state"), "{d}");
    let d = model("    state when just_up as colour \"red\"\ndef just_up = last step is Up\n");
    assert!(d.contains("`state when` is about one state"), "{d}");
    let d = model("    show a = missing\n");
    assert!(d.contains("`missing` is not defined"), "{d}");
}

#[test]
fn only_enum_types_are_named_in_a_view() {
    let d = doc(
        "const S = {1, 2}\ntype T = S\ntype U = u(n: 0..1) | v\ntype E = a | b\n\
         var x: T = 1\nview:\n    T, U, x as colours {1: \"red\"}\n    T, E as colours {a: \"red\"}\n",
    );
    assert_eq!(d.matches(r#""types":"#).count(), 1, "{d}");
    assert!(d.contains(r#""types":["{a, b}"]"#), "{d}");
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

/// Steps with names of their own that go on with the same code start at its
/// line, not at the `if` or `loop:` before it.
#[test]
fn steps_that_share_code_have_its_line() {
    let src = "var up: bool = false
var n: 0..2 = 0
actor A:
    process:
        loop:
            up = not up
            if up:
                then rose
            else:
                then fell
            n = 1
            then tail
            if up:
                then p
            else:
                then q
";
    let d = doc(src);
    let step = |s: &str, line: usize| format!("\"label\":\"{s}\",\"line\":{line},");
    let place = |s: &str, line: usize, lines: &str| {
        format!("{{\"name\":\"A.{s}\",\"line\":{line},\"lines\":[{lines}],")
    };
    for want in [
        step("start", 6),
        step("rose", 11),
        step("fell", 11),
        step("tail", 13),
        step("p", 6),
        step("q", 6),
        place("rose", 11, "[11,12]"),
        place("fell", 11, "[11,12]"),
        place("p", 6, "[6,8],[10,10]"),
        place("q", 6, "[6,8],[10,10]"),
    ] {
        assert!(d.contains(&want), "{want}\n{d}");
    }
}

/// The end of a process is no step to cover, whatever its label.
#[test]
fn labels_at_the_end_are_not_covered() {
    let src = "var b: bool = any
actor A:
    process:
        if b:
            then p
        else:
            then q
";
    let d = doc(src);
    assert!(d.contains("\"name\":\"A.start\""), "{d}");
    assert!(!d.contains("\"name\":\"A.p\""), "{d}");
    assert!(!d.contains("\"name\":\"A.q\""), "{d}");
}
