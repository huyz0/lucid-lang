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
