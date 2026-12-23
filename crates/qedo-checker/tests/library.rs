//! The definitions that come with Qedo, for `use "library/quorums" as Q`.

use qedo_checker::check_with;
use qedo_checker::explore::Options;
use qedo_core::library;

/// A group of many nodes costs nothing until the model asks for all groups.
#[test]
fn a_majority_of_many() {
    let uses = "use \"library/quorums\" as Q with Nodes = 1..99";
    let rules = ["Q.is_majority(1..50) and not Q.is_majority(1..49)"];
    assert_eq!(broken(uses, &rules), Vec::<String>::new());
}

/// The rules among `rules` that do not hold, with `uses` before them.
fn broken(uses: &str, rules: &[&str]) -> Vec<String> {
    let mut source = format!("{uses}\n");
    for rule in rules {
        source.push_str(&format!("expect \"{rule}\": {rule}\n"));
    }
    source.push_str("check:\n    deadlock off\n");
    let reports = match check_with(&source, &Options::default()) {
        Ok(reports) => reports,
        Err(errors) => panic!("{}", errors[0].render(&source)),
    };
    let results = reports.iter().flat_map(|r| &r.results);
    let failed = results.filter(|r| r.breaks());
    failed.map(|r| r.name.clone()).collect()
}

#[test]
fn every_part_is_a_model_that_holds() {
    let mut files: Vec<_> = std::fs::read_dir("../qedo-core/src/library")
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    files.sort();
    assert_eq!(files, library::ALL.map(|(name, _)| name));
    for (name, source) in library::ALL {
        let reports = check_with(source, &Options::default()).unwrap();
        assert!(reports[0].all_hold(), "{name}");
        let about = qedo_core::patterns::about(source);
        assert!(about.ends_with('.'), "{about}");
    }
    let source = "use \"library/quorum\" as Q\n";
    let errors = check_with(source, &Options::default()).unwrap_err();
    let message = "there is no `library/quorum`; the library has clocks, graphs, quorums";
    assert_eq!(errors[0].message, message);
}

/// `library/` can also be a folder of the model.
#[test]
fn a_file_in_a_folder_called_library() {
    let load = |path: &str| match path {
        "library/lock.qed" => Ok("const Two = 2".to_owned()),
        _ => Err(path.to_owned()),
    };
    let opts = Options {
        load: Some(std::sync::Arc::new(load)),
        ..Options::default()
    };
    let source = "use \"library/lock.qed\" as Lock\nexpect \"two\": Lock.Two == 2\n";
    let reports = check_with(source, &opts).unwrap();
    assert!(!reports[0].result("two").unwrap().breaks());
}

#[test]
fn quorums() {
    let uses = "use \"library/quorums\" as Q with Nodes = 1..4
use \"library/quorums\" as S with Nodes = Server
actor Server count 5:
    var up: bool = any
    action Change:
        up = not up";
    let rules = [
        "Q.majorities == {{1, 2, 3}, {1, 2, 4}, {1, 3, 4}, {2, 3, 4}, {1, 2, 3, 4}}",
        "not Q.is_majority({1, 2}) and Q.is_majority({4, 2, 1}) and not Q.is_majority({})",
        "Q.all_meet({{1, 2}, {2, 3}}) and not Q.all_meet({{1, 2}, {2, 3}, {3}})",
        "Q.all_meet({}) and not Q.all_meet({{}})",
        "always S.is_majority({s for s in Server if s.up}) == ((count s in Server: s.up) >= 3)",
        "len(S.majorities) == 16",
        "Q.all_meet(Q.majorities) and S.all_meet(S.majorities)",
    ];
    assert_eq!(broken(uses, &rules), Vec::<String>::new());
}

#[test]
fn clocks() {
    let uses = "use \"library/clocks\" as C with Procs = {ana, ben}, Max = 2
def a = C.tick(C.zero, ana)
def b = C.tick(C.zero, ben)
var clock: C.Clock = C.zero
action Tick:
    pick p from {ana, ben}
    when clock[p] < C.Max
    clock = C.tick(clock, p)";
    let rules = [
        "C.after(3, 5) == 6 and C.after(5, 3) == 6",
        "a == {ana: 1, ben: 0} and C.merge(a, b) == {ana: 1, ben: 1}",
        "C.concurrent(a, b) and not C.concurrent(a, a) and not C.concurrent(a, C.zero)",
        "C.before(C.zero, a) and not C.before(a, C.zero) and not C.before(a, a)",
        "C.at_most(a, a) and C.at_most(a, C.merge(a, b)) and not C.at_most(a, b)",
        "always (last step is Tick implies C.before(was clock, clock))",
        "possible clock == {ana: 2, ben: 2}",
    ];
    assert_eq!(broken(uses, &rules), Vec::<String>::new());
}

#[test]
fn graphs() {
    let uses = "use \"library/graphs\" as G
def line = {(1, 2), (2, 3), (3, 4)}
def fork = {(1, 2), (1, 3), (3, 4)}";
    let rules = [
        "G.targets(fork, 1) == {2, 3} and G.sources(fork, 4) == {3} and G.sources(fork, 1) == {}",
        "G.both_ways({(1, 2), (3, 3)}) == {(1, 2), (2, 1), (3, 3)}",
        "G.within(line, 1, 0) == {1} and G.within(line, 1, 2) == {1, 2, 3}",
        "G.all_from(line, 1) == G.Nodes and G.all_from(line, 3) == {3, 4}",
        "G.distance(line, 1, 4) == 3 and G.distance(line, 2, 2) == 0 and G.distance(line, 2, 1) == none",
        "G.distance(line | {(1, 4)}, 1, 4) == 1",
        "G.has_cycle(line | {(4, 2)}) and G.has_cycle({(1, 1)}) and not G.has_cycle(fork)",
        "G.connected(line) and G.connected(fork) and not G.connected({(1, 2), (3, 4)})",
        "G.is_tree(fork, 1) and G.is_tree(line, 1) and not G.is_tree(line, 2)",
        "not G.is_tree(fork | {(2, 4)}, 1) and not G.is_tree({(1, 2)}, 1) and not G.is_tree(line | {(4, 1)}, 1)",
    ];
    assert_eq!(broken(uses, &rules), Vec::<String>::new());
}
