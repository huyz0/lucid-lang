//! The report's API, as a library user sees it.

#[test]
fn results_are_found_by_name() {
    let src = "var x: 0..1 = 0\naction A:\n    x = 1\nexpect \"small\": always x <= 1\nexpect \"zero\": always x == 0\n";
    let reports = lucid_checker::check(src).expect("model compiles");
    let r = &reports[0];
    assert_eq!(r.result("zero").map(|p| p.name.as_str()), Some("zero"));
    assert_eq!(r.result("small").map(|p| p.name.as_str()), Some("small"));
    assert!(r.result("missing").is_none());
    assert!(!r.all_hold());
}

/// `{}` is both the empty set and the empty map; a map with entries is not a
/// set.
#[test]
fn an_empty_map_is_an_empty_set() {
    let model = |domain: &str| {
        format!("var x: 0..1 = 0\naction A:\n    x = 1 - x\nexpect \"e\": always (map k in {domain}: true) subset of {{1}}\n")
    };
    assert!(lucid_checker::check(&model("1..0")).unwrap()[0].all_hold());
    let r = &lucid_checker::check(&model("0..0")).unwrap()[0];
    let text = lucid_checker::render(r);
    assert!(text.contains("expected a set"), "{text}");
}
