//! `use`: models with modules, through the whole checker.

use qedo_checker::explore::Options;
use qedo_checker::{check_with, Report, Verdict};
use qedo_core::ast::{CheckItem, ItemKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Files = &'static [(&'static str, &'static str)];

fn options(files: &[(&str, &str)]) -> Options {
    let owned = files.iter().map(|(n, t)| (n.to_string(), t.to_string()));
    let files: Vec<(String, String)> = owned.collect();
    Options {
        load: Some(Arc::new(move |path: &str| {
            let found = files.iter().find(|(name, _)| name == path);
            found.map(|f| f.1.clone()).ok_or("no such file".into())
        })),
        ..Options::default()
    }
}

fn check(src: &str, files: Files) -> Report {
    match check_with(src, &options(files)) {
        Ok(mut reports) => reports.remove(0),
        Err(errors) => {
            let errors: Vec<_> = errors.iter().map(|e| e.render(src)).collect();
            panic!("{}", errors.join("\n"))
        }
    }
}

fn errors(src: &str, files: Files) -> Vec<(u32, String)> {
    let errors = check_with(src, &options(files)).unwrap_err();
    let errors = errors.into_iter().map(|e| (e.span.start, e.message));
    errors.collect()
}

fn models(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            models(&path, out);
        } else if path.extension().is_some_and(|e| e == "qed") {
            out.push(path);
        }
    }
}

/// Settings and the end belong to the model, so a module leaves them out.
/// This keeps the ones that change the state space, with the names of `M`.
fn with_settings(source: &str) -> Option<(String, String)> {
    let model = qedo_core::parse(source).model;
    let mut alone = source.to_owned();
    let mut lines = vec![];
    for item in model.items.iter().rev() {
        match &item.kind {
            // `possible` and scenarios stay behind too.
            ItemKind::Refines { .. } | ItemKind::Use { .. } => return None,
            ItemKind::Check(items) => {
                let named = |i: &CheckItem| match i {
                    CheckItem::Sweep { name, .. } => name.name != "int",
                    CheckItem::Setting { words, .. } => {
                        matches!(words[0].name.as_str(), "ignore" | "explore")
                    }
                };
                if items.iter().any(named) {
                    return None;
                }
                let text = source[item.span.range()].trim_end();
                lines.push(format!("{text}\n"));
            }
            ItemKind::DoneWhen(_) => {
                alone.replace_range(item.span.range(), "");
            }
            _ => {}
        }
    }
    let used = format!("use \"m.qed\" as M\n{}", lines.concat());
    Some((alone, used))
}

/// A declaration for each word of a source that can be the name of one.
fn declarations(source: &str, before: &str, after: &str) -> String {
    let words = source.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let words: std::collections::BTreeSet<&str> = words.collect();
    let lines = words.iter().map(|word| format!("{before} {word}{after}\n"));
    let fine = |line: &String| check_with(&format!("{line}var x: 0..1 = 0\n"), &options(&[]));
    lines.filter(|line| fine(line).is_ok()).collect()
}

/// A model that only uses another one is the same model, whatever names it
/// declares itself.
#[test]
fn every_model_works_as_a_module() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    models(&root.join("examples"), &mut files);
    models(&root.join("crates/qedo-checker/tests/cases"), &mut files);
    models(&root.join("crates/qedo-core/tests/scenarios"), &mut files);
    files.sort();
    let limits = Options {
        max_states: Some(3000),
        ..Options::default()
    };
    let mut checked = 0;
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        let Some((alone, used)) = with_settings(&source) else {
            continue;
        };
        let Ok(alone) = check_with(&alone, &limits) else {
            continue;
        };
        let loaded = Options {
            max_states: Some(3000),
            ..options(&[("m.qed", &source)])
        };
        for (before, after) in [("const", " = 0"), ("actor", " count 2")] {
            let used = declarations(&source, before, after) + &used;
            let used =
                check_with(&used, &loaded).unwrap_or_else(|e| panic!("{}: {e:?}", file.display()));
            let (a, b) = (&alone[0], &used[0]);
            assert_eq!(
                (a.states, a.steps),
                (b.states, b.steps),
                "{}",
                file.display()
            );
            for result in &b.results {
                let Some(name) = result.name.strip_suffix(" (M)") else {
                    continue;
                };
                let same = a.result(name).unwrap();
                let holds = |v: &Verdict| std::mem::discriminant(v);
                assert_eq!(
                    holds(&result.verdict),
                    holds(&same.verdict),
                    "{}: {name}",
                    file.display()
                );
            }
        }
        checked += 1;
    }
    assert!(checked >= 60, "only {checked} models");
}

const LOCK: &str = r#"model "Lock"
const N = 2
var held: User or none = none
def free = held == none
actor User count N:
    var turns: 0..2 = 0
    process:
        loop:
            when free
            held = me
            then
            assert held == me
            held = none
            then
            when turns < 2
            turns += 1
expect "one": always (free or held in User)
expect "taken": possible not free
done when all u in User: u.turns == 2
"#;

#[test]
fn an_actor_takes_a_role() {
    let src = r#"
use "lock.qed" as Lock with N = Size
const Size = 1
var steals: 0..1 = 0
actor Client count Size is Lock.User:
    var seen: 0..2 = 0
    action Look:
        when seen != turns
        seen = turns
action Steal:
    when steals < LIMIT and not Lock.free
    steals += 1
    Lock.held = none
check:
    deadlock off
"#;
    let files: Files = &[("lock.qed", LOCK)];
    let report = check(&src.replace("LIMIT", "0"), files);
    assert!(report.all_hold());
    assert!(report.result("one (Lock)").is_some());
    assert!(report.result("taken").is_none());
    assert_eq!(report.model.actors.len(), 1);
    assert_eq!(report.model.actors[0].copies, 1);

    // The model can break what the module relies on.
    let src = src.replace("LIMIT", "1");
    let report = check(&src, files);
    let text = qedo_checker::render(&report);
    assert!(
        text.contains("assertion on line 12 of lock.qed failed"),
        "{text}"
    );
    assert!(text.contains("is at line 12 of lock.qed"), "{text}");
    // Positions are those of the model's own file.
    let json = qedo_checker::json::editor_document(&src, &[report]);
    for line in json.split("\"line\":").skip(1) {
        let line: String = line.chars().take_while(char::is_ascii_digit).collect();
        assert!(
            line.parse::<usize>().unwrap() < src.lines().count(),
            "{json}"
        );
    }
    let one = json.split("\"name\":\"one (Lock)\"").nth(1).unwrap();
    assert!(one.contains("\"line\":2,"), "{one}");
}

/// Models where a module and the model around it, or two parts of a module,
/// use one name for different things: what the module says, what the model
/// declares, and the rules that fail.
const NAMES: &[(&str, &str, &[&str])] = &[
    // A pattern binds a name.
    (
        "var x: 0..3 = 0
action Go:
    pick k from 0..3
    match k:
        case 0:
            x = 1
        case other:
            x = other
expect \"low\": always x < 3
",
        "const other = 2",
        &["low"],
    ),
    // An event binds a copy.
    (
        "channel net: 0..1 max 1
actor Client count 2:
    action Send:
        when me.id == 1
        send 1 on net
    on 1 from net:
        let y = 1
monitor \"never asked\":
    var c: 1..2 = 2
    var last: 0..2 = 0
    on Client[c] sends 1:
        last = c
    assert last == 0 or last == 2, \"asked\"
expect \"once\": never (Client[a] sends 1 then Client[b] sends 1)
",
        "const c = 1\nconst a = 2\nconst b = 2",
        &["never asked: asked", "once"],
    ),
    // Types do not see local names.
    (
        "const n = 1
const top = 2
var x: 0..3 = 0
actor A count 1:
    var top: 0..top = 1
    timer n: 0..n
    action Go(n: 0..3, m: 0..n):
        x = m
expect \"small\": always x < 1
expect \"small enough\": always x <= 1
monitor \"m\":
    var top: 0..3 = top
    assert top == 2
",
        "const n = 3\nconst top = 3",
        &["small"],
    ),
    // `last step is` binds a name for what follows it.
    (
        "channel net: 1..2 max 1
var last: 0..2 = 0
actor Client count 1:
    action Send:
        send 2 on net
        last = 2
    on _ from net:
        last = 0
expect \"last\": for each n in {1, 2}: always (last step is Client[1] sends n implies last == n)
",
        "const n = 1",
        &[],
    ),
    // Variables have the names of actors.
    (
        "actor User count 2:
    var node: map 1..2 to bool = {i: false for i in 1..2}
    var hit: bool = false
    action Go:
        when node[1] == node[2]
        hit = true
expect \"never hit\": always (all u in User: not u.hit)
monitor \"m\":
    var one: User = User[1]
    var hit: bool = false
    on one.Go:
        hit = true
    assert not hit, \"hit\"
",
        "actor node count 2\nactor one:\n    action Go:\n        when false",
        &["m: hit", "never hit"],
    ),
    (
        "type R = { n: 0..1 }
actor User count 2:
    var n: 0..3 = 1
    var node: R = R { n: 0 }
    action Go:
        node.n = 1
monitor \"m\":
    var User: map 1..2 to bool = {i: true for i in 1..2}
    assert not User[1], \"one\"
",
        "actor node:\n    var m: 0..1 = 0",
        &["m: one"],
    ),
    // An event has the name of a variable.
    (
        "var x: 0..2 = 0
action Go:
    when x < 2
    x += 1
monitor \"few\":
    var Go: 0..2 = 0
    on Go:
        Go += 1
    assert Go < 2
",
        "var y: 0..1 = 0\naction Go:\n    when y < 1\n    y = 1",
        &["few: assertion"],
    ),
];

#[test]
fn a_name_means_the_same_in_a_module() {
    let end = "check:\n    deadlock off\n";
    let failing = |report: &Report| {
        let fails = |r: &&qedo_checker::explore::PropResult| matches!(r.verdict, Verdict::Fails(_));
        let names = report.results.iter().filter(fails);
        let names = names.map(|r| r.name.replace(" (M)", ""));
        names.collect::<Vec<_>>()
    };
    for (module, around, fails) in NAMES {
        assert_eq!(
            failing(&check(&format!("{module}{end}"), &[])),
            *fails,
            "{module}"
        );
        for around in ["", around] {
            let src = format!("use \"m.qed\" as M\n{around}\n{end}");
            let reports = check_with(&src, &options(&[("m.qed", module)]));
            let reports = reports.unwrap_or_else(|e| panic!("{e:?}\n{module}"));
            assert_eq!(failing(&reports[0]), *fails, "{around}\n{module}");
        }
    }
    // The name of a `for each` value is the one in the module.
    let (module, ..) = NAMES[3];
    let module = module.replace("last == n", "last == 3 - n");
    let src = format!("use \"m.qed\" as M\n{end}");
    let report = &check_with(&src, &options(&[("m.qed", &module)])).unwrap()[0];
    assert_eq!(report.result("last (M)").unwrap().binding, "n = 2");
}

#[test]
fn an_actor_can_have_a_copy_for_each_copy_of_another() {
    let files: Files = &[("m.qed", "actor Watch in User\nactor User count 2\n")];
    let src = "
use \"m.qed\" as M
const All = {u for u in M.User if u != M.User[1]}
actor First in M.User
actor Second in All
actor Third in Second
actor Fourth is M.Watch
";
    let report = check(src, files);
    let copies = |name: &str| {
        let actor = report.model.actors.iter().find(|a| a.name == name);
        actor.unwrap().copies
    };
    let names = ["First", "Second", "Third", "Fourth", "M.User"];
    assert_eq!(names.map(copies), [2, 1, 1, 2, 2]);

    use qedo_checker::conform::schedules::{plans, Mode};
    let step = "actor Watch count 2:\n    action Look:\n        when 1 == 1\n";
    let look = check_with("use \"w.qed\" as W\n", &options(&[("w.qed", step)]));
    let model = &look.unwrap()[0].model;
    let order = plans(model, "W.Watch.Look", 0, 9, Mode::All).unwrap();
    assert_eq!(order, ["1,2", "2,1"]);

    let got = errors("actor A in {x for x in 1..2 if x > 5}\n", &[]);
    assert_eq!(got, [(11, "`actor A in S` needs a non-empty set".into())]);
    let got = errors("actor A in B\nactor B in A\n", &[]);
    assert!(
        got.contains(&(6, "the copies of `A` depend on themselves".into())),
        "{got:?}"
    );
}

#[test]
fn a_restart_resets_what_the_actor_and_its_role_say() {
    let files: Files = &[(
        "m.qed",
        "actor Role count 1 (may crash, restart resetting a):\n    var a: 0..1 = 0\n    action Up:\n        a = 1\n",
    )];
    let src = "
use \"m.qed\" as M
actor C is M.Role (may crash, restart resetting b):
    var b: 0..1 = 0
    var kept: 0..1 = 0
    action Set:
        b = 1
        kept = 1
expect \"a\": always C[1].a >= was C[1].a
expect \"b\": always C[1].b >= was C[1].b
expect \"kept\": always C[1].kept >= was C[1].kept
";
    let report = check(src, files);
    let holds = ["a", "b", "kept"]
        .map(|name| matches!(report.result(name).unwrap().verdict, Verdict::Holds));
    assert_eq!(holds, [false, false, true]);
}

#[test]
fn notes_and_errors_of_a_module_name_its_file() {
    let files: Files = &[
        ("a.qed", "var x: 0..1 = 0\naction A:\n    x = y\n    x = z\n"),
        ("b.qed", "use \"a.qed\" as A\n"),
        (
            "c.qed",
            "channel c: 0..1 max 1 (lossy)\nactor P:\n    process:\n        receive 0 from c\nexpect \"e\": eventually P is done\ncheck:\n    deadlock off\n",
        ),
    ];
    let src = "# first\nuse \"b.qed\" as B\nvar q: 0..1 = 2 + none\n";
    let got = errors(src, files);
    let undefined = |line, name| {
        (
            12,
            format!("a.qed, line {line}: `B.A.{name}` is not defined"),
        )
    };
    assert_eq!(got, [undefined(3, "y"), undefined(4, "z")]);

    let src = "# first\nuse \"c.qed\" as C\n";
    let report = check(src, files);
    assert_eq!(report.model.notes.len(), 1);
    assert!(report.model.notes[0].contains("`C.P`"));
    assert_eq!(report.model.note_spans[0].start, 12);
}

#[test]
fn only_a_module_declares_its_values() {
    let files: Files = &[(
        "m.qed",
        "const Names = {ana, ben}\nvar who: Names = ana\naction Go:\n    who = ben\n",
    )];
    let src = "
use \"m.qed\" as A with Names = {B.ben}
use \"m.qed\" as B
use \"m.qed\" as C with Names = {ana, ben}
const Vip = {B.ana}
const Seats = {guest, other}
var seat: Seats = guest
expect \"vip\": always B.who in Vip
check:
    deadlock off
";
    let without = src.replace("use \"m.qed\" as A with Names = {B.ben}\n", "");
    let without = without.replace("use \"m.qed\" as C with Names = {ana, ben}\n", "");
    let report = check(&without, files);
    assert_eq!(report.states, 2);
    assert!(matches!(
        report.result("vip").unwrap().verdict,
        Verdict::Fails(_)
    ));

    // New values for a module, in a module.
    let files: Files = &[
        ("m.qed", "const Names = {ana, ben}\nvar who: Names = any\n"),
        (
            "mid.qed",
            "use \"m.qed\" as M with Names = {cat, dan, eve}\nvar last: M.Names = cat\n",
        ),
    ];
    assert_eq!(check("use \"mid.qed\" as Mid\n", files).states, 3);

    let any: Files = &[("m.qed", "const Names = {ana, ben}\nvar who: Names = any\n")];
    assert_eq!(check(src, any).states, 2 * 2);
    let got = errors(&src.replace("{B.ben}", "{B.bob}"), any);
    assert_eq!(got, [(32, "`B.bob` is not defined".into())]);
}

#[test]
fn a_view_colours_the_values_of_a_module() {
    let files: Files = &[("m.qed", "type P = low | high\nvar p: P = low\n")];
    let src =
        "use \"m.qed\" as M\nview:\n    M.p as chip colours {M.low: \"red\", M.N.on: \"blue\", M[1].x: \"mint\"}\n";
    let json = qedo_checker::json::editor_document(src, &[check(src, files)]);
    assert!(
        json.contains("\"options\":{\"M.low\":\"red\",\"M.N.on\":\"blue\"}"),
        "{json}"
    );
}

#[test]
fn the_example_holds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let options = options(&[("lock.qed", &read("lock.qed"))]);
    let source = read("transfer.qed");
    let report = check_with(&source, &options).unwrap().remove(0);
    assert!(report.all_hold());
    assert_eq!(report.states, 21);

    // In the opposite order each transfer can wait for the other.
    let locks = [
        "when Alice.free\n        Alice.held = me",
        "when Bob.free\n        Bob.held = me",
    ];
    let start = "    process:\n        ";
    let swapped = source
        .replace(start, &format!("{start}pick first from {{true, false}}\n        way = first\n        then\n        when way or Bob.free\n        when not way or Alice.free\n        if way: Alice.held = me\n        else: Bob.held = me\n        then\n        when way or Alice.free\n        when not way or Bob.free\n        if way: Bob.held = me\n        else: Alice.held = me\n        then read\n        "))
        .replace(&format!("{}\n        then lock_bob\n        {}\n        then read\n        ", locks[0], locks[1]), "")
        .replace("    var seen", "    var way: bool = true\n    var seen");
    let text = match check_with(&swapped, &options) {
        Ok(reports) => qedo_checker::render(&reports[0]),
        Err(e) => panic!("{e:?}\n{swapped}"),
    };
    assert!(text.contains("✗ no deadlock"), "{text}");
}

#[test]
fn selected_models_find_their_modules() {
    let dir = std::env::temp_dir().join(format!("qedo-select-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("part.qed"), "var n: 0..2 = any\n").unwrap();
    let main = "model \"Read/Write\"\nuse \"part.qed\" as P\ncheck:\n    deadlock off\n";
    std::fs::write(dir.join("main.qed"), main).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
        .args(["check", "--all", "main.qed"])
        .current_dir(&dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn steps_of_a_module_with_one_label_are_told_apart() {
    let src = "use \"w.qed\" as L\nvar y: 0..1 = 0\n";
    let module = "var x: 0..2 = 0\nactor W:\n    process:\n        x = 1\n        \
                  then again\n        when x == 1\n        x = 2\n        then again\n        \
                  when x == 0\n        x = 1\n";
    let report = check_with(src, &options(&[("w.qed", module)]))
        .unwrap()
        .remove(0);
    let steps = report.coverage.iter();
    let steps: Vec<_> = steps.map(|c| (c.place.name.as_str(), c.happened)).collect();
    let expected = [
        ("L.W.start", true),
        ("L.W.again", true),
        ("L.W.again", false),
    ];
    assert_eq!(steps, expected);
}

/// A `refines` in a module is about the module as the model uses it.
#[test]
fn a_refinement_of_what_a_module_is_given() {
    let files: Files = &[
        (
            "simple.qed",
            "type Small = 0..3\nvar x: 0..9 = 0\naction Go(n: 0..9):\n    when n in Small\n    x = n\n",
        ),
        (
            "m.qed",
            "type Small = 0..3\nconst Top = {}\nvar x: 0..9 = 0\naction Go(n: Small):\n    \
             when n not in Top\n    x = n\nrefines \"simple.qed\"\n",
        ),
        (
            "pair.qed",
            "actor A count 2\nactor B count 2\nvar x: 0..3 = 0\naction Go(p: A, q: B):\n    \
             x = 3 if p == q else 1\n",
        ),
        (
            "two.qed",
            "actor A count 2\nactor B count 2\nvar x: 0..3 = 0\naction Go(p: A, q: B):\n    \
             x = 3 if p == q else 1\nrefines \"pair.qed\"\n",
        ),
    ];
    let step = "each step is a step of simple.qed (M)";
    let holds = |with: &str| {
        let src = format!(
            "use \"m.qed\" as M with {with}\nconst Up = 5\naction More(n: M.Small):\n    M.x = n\n"
        );
        matches!(
            check(&src, files).result(step).unwrap().verdict,
            Verdict::Holds
        )
    };
    assert!(holds("Top = {1}"));
    assert!(holds("Small = 0..2"));
    assert!(!holds("Small = 0..Up"));
    let src = "use \"two.qed\" as M with A = Server, B = Server\nactor Server count 2\n";
    let found = errors(src, files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("a comparison of copies of an actor"),
        "{found:?}"
    );
}

/// `with` can replace what goes by the name of something in the simpler model
/// that no `refines` can give a meaning, or that is no actor.
#[test]
fn a_refinement_where_a_name_is_something_else() {
    let step = "action Up:\n    when n < 1 and";
    let simple = [
        ("def low = n < 1", "low"),
        ("type low = 0..1", "n in low"),
        ("actor low count 2", "len(low) == 2"),
        ("var low: bool = true", "low"),
    ];
    for (declares, needs) in simple {
        let simple = format!("var n: 0..2 = 0\n{declares}\n{step} {needs}\n    n += 1\n");
        let module = format!(
            "var n: 0..2 = 0\nvar low: bool = true\n{step} low\n    n += 1\nrefines \"simple.qed\"\n"
        );
        let files = [
            ("simple.qed", simple.as_str()),
            ("mod.qed", module.as_str()),
        ];
        for src in [
            "use \"mod.qed\" as M\n",
            "var l: bool = true\nuse \"mod.qed\" as M with low = l\n",
        ] {
            let report = check_with(src, &options(&files)).unwrap().remove(0);
            for rule in ["starts like", "each step is a step of"] {
                let rule = format!("{rule} simple.qed (M)");
                let result = report.result(&rule).unwrap();
                assert!(matches!(result.verdict, Verdict::Holds), "{simple}{src}");
            }
        }
    }
}
