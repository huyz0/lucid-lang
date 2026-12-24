//! Walking every expression of a model (used by `ignore` and symmetry).

use qedo_checker::ir::{Model, K};
use qedo_checker::visit;

fn models() -> Vec<(String, Model)> {
    let dirs = [
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../qedo-core/tests/scenarios"),
    ];
    let mut out = Vec::new();
    for dir in dirs {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "qed"))
            .collect();
        paths.sort();
        for p in paths {
            let src = std::fs::read_to_string(&p).unwrap();
            let parsed = qedo_core::parse(&src);
            if parsed.has_errors() {
                continue;
            }
            if let Ok(ms) = qedo_checker::compile::compile(&src, &parsed.model) {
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
    let parsed = qedo_core::parse(src);
    let m = qedo_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0);
    assert!(visit::steers(&m, 0));
    assert!(!visit::steers(&m, 1));
}

/// Reads in temporal formulas and in assignment targets count too.
#[test]
fn reads_in_formulas_and_targets_steer() {
    let steers = |src: &str| {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let m = qedo_checker::compile::compile(src, &parsed.model)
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

/// Whether `ignore j` gets a note in a model that only has this step.
fn steered(declare: &str, step: &str) -> bool {
    let src = format!(
        "type M = Data(p: P, n: 0..2) | Ping
type R = {{ q: S, l: list of 0..1 max 1 }}
type S = {{ n: 0..2 }}
type T = {{ p: P, s: S }}
const Two = {{P[1], P[2]}}
type X = {{ x: 0..2 }}
const Named = {{X {{ x: 0 }}, X {{ x: 1 }}, 1}}
const Mixed = {{S {{ n: 0 }}, S {{ n: 1 }}, 1, P[1]}}
const Records = {{T {{ p: P[1], s: S {{ n: 0 }} }}, 1}}
var {declare}
actor P count 2:
    var x: 0..2 = 0
action Set:
    {step}
expect \"p2\": never P[2].x == 1
check:
    ignore j
"
    );
    let parsed = qedo_core::parse(&src);
    let models = qedo_checker::compile::compile(&src, &parsed.model);
    let model = models.unwrap_or_else(|e| panic!("{e:?}\n{src}")).remove(0);
    model.notes.iter().any(|n| n.contains("`ignore j`"))
}

#[test]
fn a_change_through_a_copy_reads_the_variable_that_holds_it() {
    let union = "j: M = Data(p: P[1], n: 0)";
    assert!(steered(union, "j.p.x = 1"));
    assert!(steered(union, "j.p.x = j.n"));
    assert!(steered("j: Two = P[1]", "j.x = 1"));
    assert!(steered("j: P = P[1]", "j.x = 1"));
    assert!(steered("j: list of M max 1 = [Ping]", "j[0].p.x = 1"));
    // These change the variable itself.
    let record = "j: R = R { q: S { n: 0 }, l: [0] }";
    assert!(!steered(record, "j.q.n = 1"));
    assert!(!steered(record, "j.l[0] = 1"));
    assert!(!steered(record, "j.q.n = 1 - j.q.n"));
    assert!(!steered("j: P = P[1]", "j = P[2]"));
    // The parts of the tuple have different types, but none is a copy.
    let parts = "j: (S, 0..1) = (S { n: 0 }, 0)";
    assert!(!steered(parts, "let i = 0\n    j[i].n = 1"));
    let i = |rest: &str| format!("let i = 0\n    {rest}");
    let keys = "j: (map P to S, set of P) = (map p in P: S { n: 0 }, {})";
    assert!(!steered(keys, &i("j[i][P[1]].n = 1")));
    let beside = "j: (T, 0..1) = (T { p: P[1], s: S { n: 0 } }, 0)";
    assert!(!steered(beside, &i("j[i].s.n = 1")));
    assert!(steered(beside, &i("j[i].p.x = 1")));
    let deep = "j: (list of M max 1, map 0..1 to (P or none)) = ([Ping], map k in 0..1: P[1])";
    assert!(steered(deep, &i("j[i][0].p.x = 1")));
    let pair = "j: (map 0..1 to (P or none), 0..1) = (map k in 0..1: P[1], 0)";
    assert!(steered(pair, &i("j[i][0].x = 1")));
    let mixed = "j: (Two, 0..1) = (P[1], 0)";
    assert!(steered(mixed, &i("j[i].x = 1")));
    // No copy has a variable of this name.
    assert!(!steered("j: (S, P) = (S { n: 0 }, P[1])", &i("j[i].n = 1")));
    assert!(!steered(
        "j: (list of S max 1, P) = ([S { n: 0 }], P[1])",
        &i("j[i][0].n = 1")
    ));
    let sets = "j: (Records, P) = (T { p: P[1], s: S { n: 0 } }, P[1])";
    assert!(!steered(sets, "j[0].s.n = 1"));
    assert!(steered(sets, "j[0].p.x = 1"));
    assert!(steered(sets, "j[1].x = 1"));
    // `x` is a field here, and only the other part is a copy.
    let named = "j: (Named, P) = (X { x: 0 }, P[1])";
    assert!(!steered(named, "j[0].x = 1"));
    assert!(steered(named, "j[1].x = 1"));
    let direct = "j: Mixed = S { n: 0 }";
    assert!(!steered(direct, "j.n = 1"));
    assert!(steered(direct, "j.x = 1"));
    let parts = "j: (P, 0..1) = (P[1], 0)";
    assert!(steered(parts, "let i = 0\n    j[i].x = 1"));
}
