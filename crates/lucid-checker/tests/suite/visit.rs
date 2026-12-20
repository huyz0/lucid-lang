//! Walking every expression of a model (used by `ignore` and symmetry).

use lucid_checker::ir::{Model, K};
use lucid_checker::visit;

fn models() -> Vec<(String, Model)> {
    let dirs = [
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../lucid-core/tests/scenarios"),
    ];
    let mut out = Vec::new();
    for dir in dirs {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "lucid"))
            .collect();
        paths.sort();
        for p in paths {
            let src = std::fs::read_to_string(&p).unwrap();
            let parsed = lucid_core::parse(&src);
            if parsed.has_errors() {
                continue;
            }
            if let Ok(ms) = lucid_checker::compile::compile(&src, &parsed.model) {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                out.extend(ms.into_iter().map(|m| (name.clone(), m)));
            }
        }
    }
    out
}

/// Every global that some expression reads is found, and `steers` tells
/// apart variables only read to update themselves.
#[test]
fn reads_are_found_everywhere() {
    let mut kinds = std::collections::HashSet::new();
    let mut steering = 0;
    let mut models_seen = 0;
    for (name, m) in models() {
        models_seen += 1;
        let mut read = vec![false; m.slots.len()];
        visit::model(&m, &mut |e, _| {
            visit::walk(e, &mut |x| {
                kinds.insert(std::mem::discriminant(&x.k));
                if let K::Global(s) = x.k {
                    read[s as usize] = true;
                }
            })
        });
        for s in 0..m.slots.len() as u32 {
            let steers = visit::steers(&m, s);
            assert!(!steers || read[s as usize], "{name}: slot {s}");
            steering += usize::from(steers);
        }
    }
    assert!(models_seen > 50, "{models_seen}");
    assert!(steering > 50, "{steering}");
    // Most kinds of expression occur somewhere in the examples.
    assert!(kinds.len() >= 25, "{}", kinds.len());
}

#[test]
fn a_counter_only_read_to_update_itself_does_not_steer() {
    let src = "var x: 0..3 = 0\nvar count: 0..3 = 0\naction A:\n    when x < 3\n    x += 1\n    count = count + 1\nexpect \"small\": always x <= 3\n";
    let parsed = lucid_core::parse(src);
    let m = lucid_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0);
    assert!(visit::steers(&m, 0));
    assert!(!visit::steers(&m, 1));
}

/// Reads in temporal formulas and in assignment targets count too.
#[test]
fn reads_in_formulas_and_targets_steer() {
    let steers = |src: &str| {
        let parsed = lucid_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let m = lucid_checker::compile::compile(src, &parsed.model)
            .unwrap()
            .remove(0);
        let x = m.slots.iter().position(|s| s.name == "x").unwrap() as u32;
        visit::steers(&m, x)
    };
    let base = "var x: 0..1 = 0\nvar m: map 0..1 to bool = map k in 0..1: false\naction A:\n    x = 1 - x\n";
    assert!(!steers(base));
    assert!(steers(&format!(
        "{base}expect \"e\": always eventually x == 0\n"
    )));
    assert!(steers(&format!("{base}action B:\n    m[x] = true\n")));
}
