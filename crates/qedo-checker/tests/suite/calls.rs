//! Arguments of actions in generated tests: running an action with them, and
//! playing every test back against the model.

use crate::conform::model;
use qedo_checker::conform::jsonv::Json;
use qedo_checker::conform::testgen::{self, parameters, Cover};
use qedo_checker::conform::values::encode;
use qedo_checker::exec::{call, successors, Outcome};
use qedo_checker::explore::{self, Graph, STUTTER};
use qedo_checker::ir::Model;
use qedo_checker::value::Value;
use std::collections::HashSet;

const ARGUMENTS: &str = "arguments.qed";

fn inline(src: &str) -> Model {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    qedo_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0)
}

/// Every set of arguments of a unit, the last parameter changing fastest.
fn sets(m: &Model, u: usize) -> Vec<Vec<Value>> {
    let mut all = vec![vec![]];
    for (_, values) in parameters(m, u) {
        all = all
            .iter()
            .flat_map(|set| {
                values
                    .iter()
                    .map(|v| [set.as_slice(), std::slice::from_ref(v)].concat())
            })
            .collect();
    }
    all
}

fn graph(m: &Model) -> Graph {
    explore::explore(m, explore::initial_states(m).unwrap())
        .0
        .graph
}

fn next(o: &Outcome) -> &Vec<Value> {
    match o {
        Outcome::Next { state, .. } => state,
        _ => panic!("the model has no errors"),
    }
}

#[test]
fn calls_with_all_arguments_are_the_steps_of_the_action() {
    let monitored = inline(
        "var n: 0..2 = 0\naction add(k: 1..2):\n    when n + k <= 2\n    n += k\n\
         monitor \"count\":\n    var big: bool = false\n    on add:\n        big = n == 2\n",
    );
    for m in [model(ARGUMENTS), model("examples/wallet.qed"), monitored] {
        let g = graph(&m);
        for s in 0..g.states.len() as u32 {
            let state = g.state(s);
            for u in 0..m.units.len() {
                let one_by_one: Vec<_> = sets(&m, u)
                    .iter()
                    .flat_map(|args| call(&m, &state, u, args))
                    .collect();
                let all = successors(&m, &state, u);
                assert_eq!(one_by_one.len(), all.len());
                for (a, b) in one_by_one.iter().zip(&all) {
                    assert_eq!(next(a), next(b), "{}", m.units[u].name);
                }
            }
        }
    }
}

#[test]
fn parameters_have_names_and_values() {
    let m = model(ARGUMENTS);
    let of = |name: &str| {
        let u = m.units.iter().position(|u| u.name == name).unwrap();
        parameters(&m, u)
            .into_iter()
            .map(|(name, values)| {
                let values: Vec<_> = values.iter().map(|v| encode(&m, v).text()).collect();
                format!("{name}: {}", values.join(" "))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(of("Child[2].add"), ["a: 0 1", "b: 0 1"]);
    assert_eq!(of("Child[1].cheer"), [r#"m: "Calm" "Wild""#]);
    assert_eq!(of("Boss.watch"), [r#"c: "Child[1]" "Child[2]""#]);
    // A `pick` in the body is not a parameter.
    assert_eq!(of("guess"), ["top: 1 2"]);
    assert_eq!(of("push"), ["p: [0,false] [0,true] [1,false] [1,true]"]);
    let processes = model("process.qed");
    for u in 0..processes.units.len() {
        assert!(parameters(&processes, u).is_empty());
    }
}

/// Plays a test file against the model. Returns each call it makes, as state,
/// unit, arguments and the state after it (none for a refused call).
type Played = HashSet<(Vec<Value>, usize, Vec<Value>, Option<Vec<Value>>)>;

fn play(m: &Model, doc: &Json) -> Played {
    let mut played = Played::new();
    let list = |j: &Json, key: &str| match j.get(key) {
        Some(Json::Arr(items)) => items.clone(),
        _ => panic!("no {key} in {}", j.text()),
    };
    let shown = |state: &[Value]| {
        Json::Obj(
            m.slots
                .iter()
                .zip(state)
                .map(|(slot, v)| (slot.name.clone(), encode(m, v)))
                .collect(),
        )
    };
    for test in list(doc, "tests") {
        let steps = list(&test, "steps");
        let mut at = explore::initial_states(m)
            .unwrap()
            .into_iter()
            .find(|s| Some(&shown(s)) == steps[0].get("state"))
            .expect("the test starts in an initial state");
        for step in &steps[1..] {
            let (u, args) = named(m, step);
            let outcomes = call(m, &at, u, &args);
            if step.get("refuse").is_some() {
                assert!(outcomes.is_empty(), "{}", step.text());
                assert_eq!(Some(&shown(&at)), step.get("state"));
                played.insert((at.clone(), u, args, None));
                continue;
            }
            let ends: HashSet<_> = outcomes.iter().map(next).collect();
            assert_eq!(
                step.get("open").is_some(),
                ends.len() > 1,
                "{}",
                step.text()
            );
            let to = ends
                .into_iter()
                .find(|s| Some(&shown(s)) == step.get("state"))
                .unwrap_or_else(|| panic!("no such outcome: {}", step.text()))
                .clone();
            played.insert((at, u, args, Some(to.clone())));
            at = to;
        }
    }
    played
}

/// The unit and the arguments that a step names.
fn named(m: &Model, step: &Json) -> (usize, Vec<Value>) {
    let text = |key: &str| {
        step.get(key)
            .map(|j| j.as_str().map_or(j.text(), str::to_owned))
    };
    let name = text("step").unwrap();
    let full = match (text("actor"), text("id")) {
        (None, _) => name,
        (Some(actor), None) => format!("{actor}.{name}"),
        (Some(actor), Some(id)) => format!("{actor}[{id}].{name}"),
    };
    let u = m.units.iter().position(|u| u.name == full).expect(&full);
    let args = parameters(m, u)
        .iter()
        .map(|(name, values)| {
            let given = step.get("args").and_then(|a| a.get(name)).expect(name);
            values
                .iter()
                .find(|v| encode(m, v) == *given)
                .unwrap()
                .clone()
        })
        .collect::<Vec<_>>();
    assert_eq!(step.get("args").is_some(), !args.is_empty());
    (u, args)
}

/// Every call that changes the state or is refused, from every state.
fn every_call(m: &Model, refused: bool) -> Played {
    let g = graph(m);
    let mut all = Played::new();
    for s in 0..g.states.len() as u32 {
        let state = g.state(s).to_vec();
        for u in 0..m.units.len() {
            for args in sets(m, u) {
                let outcomes = call(m, &state, u, &args);
                for o in &outcomes {
                    all.insert((state.clone(), u, args.clone(), Some(next(o).clone())));
                }
                if outcomes.is_empty() && refused {
                    all.insert((state.clone(), u, args, None));
                }
            }
        }
    }
    all
}

#[test]
fn transitions_and_refusals_cover_every_call() {
    // `guess` has several outcomes, which refusals do not allow.
    let source = std::fs::read_to_string(format!(
        "{}/tests/conform/{ARGUMENTS}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let certain = inline(&source.replace("    pick x from 0..top\n", "    let x = top\n"));
    for (m, negative) in [
        (model(ARGUMENTS), false),
        (certain, true),
        (model("examples/wallet.qed"), true),
    ] {
        let g = testgen::generate_cases(&m, Cover::Transitions, 100_000, negative).unwrap();
        assert!(!g.truncated);
        assert_eq!(play(&m, &g.doc), every_call(&m, negative));
    }
}

#[test]
fn steps_and_states_with_arguments() {
    let m = model(ARGUMENTS);
    let calls = |played: &Played| -> HashSet<_> {
        played
            .iter()
            .map(|(_, u, args, _)| (*u, args.clone()))
            .collect()
    };
    let steps = testgen::generate(&m, Cover::Steps, 1000).unwrap();
    assert_eq!(calls(&play(&m, &steps.doc)), calls(&every_call(&m, false)));
    let states = testgen::generate(&m, Cover::States, 10_000).unwrap();
    let reached: HashSet<_> = play(&m, &states.doc)
        .into_iter()
        .filter_map(|p| p.3)
        .collect();
    // All but the initial state, which other states may lead back to.
    assert!(reached.len() + 1 >= graph(&m).states.len());
}

/// The way to a state takes arguments that lead only there, if there are any.
#[test]
fn certain_arguments_come_first() {
    let m = inline(
        "var n: 0..2 = 0\naction go(k: 0..1):\n    when n == 0\n    pick x from {1, 2 - k}\n    n = x\n\
         action end:\n    when n == 1\n    n = 2\n",
    );
    let text = testgen::generate(&m, Cover::States, 10).unwrap().doc.text();
    assert!(
        text.contains(r#"{"step":"go","args":{"k":1},"state":{"n":1}}"#),
        "{text}"
    );
    // With `k` = 0, the step can also hit an error.
    let m = inline(
        "var n: 0..2 = 0\naction go(k: 0..1):\n    when n == 0\n    pick x from {1, 5 - 4 * k}\n    n = x\n\
         action end:\n    when n == 1\n    n = 2\n",
    );
    let text = testgen::generate(&m, Cover::States, 10).unwrap().doc.text();
    assert!(
        text.contains(r#"{"step":"go","args":{"k":1},"state":{"n":1}}"#),
        "{text}"
    );
    // Two choices with the same result are certain too.
    let m = inline(
        "var n: 0..2 = 0\naction go(k: 0..1):\n    when n == 0\n    pick x from 1..2\n    \
         n = (x if k == 0 else 1)\naction end:\n    when n == 1\n    n = 0\n",
    );
    let text = testgen::generate(&m, Cover::States, 10).unwrap().doc.text();
    assert!(
        text.contains(r#"{"step":"go","args":{"k":1},"state":{"n":1}}"#),
        "{text}"
    );
}

#[test]
fn parameters_need_different_names() {
    let m = inline("var n: 0..2 = 0\naction go(_: 1..2, _: bool):\n    n = 1\n");
    assert_eq!(
        testgen::generate(&m, Cover::States, 10).unwrap_err(),
        "go: two parameters are called _; give them different names"
    );
}

#[test]
fn ignored_variables_do_not_hide_arguments() {
    let m = inline(
        "var n: 0..2 = 0\nvar last: 0..2 = 0\naction add(k: 1..2):\n    when n + k <= 2\n    n += k\n    \
         last = k\naction clear:\n    n = 0\ncheck:\n    ignore last\n",
    );
    let g = graph(&m);
    assert_eq!(g.states.len(), 3);
    assert!(g.out(0).iter().any(|e| e.unit != STUTTER));
    let text = testgen::generate(&m, Cover::Transitions, 10)
        .unwrap()
        .doc
        .text();
    for args in [r#""args":{"k":1}"#, r#""args":{"k":2}"#] {
        assert!(text.contains(args), "{text}");
    }
}

#[test]
fn refusals_name_the_arguments() {
    let m = model("examples/wallet.qed");
    let run = |max| testgen::generate_cases(&m, Cover::Transitions, max, true);
    let all = run(1000).unwrap();
    let text = all.doc.text();
    assert!(
        text.contains(r#""name":"refuse earn(n: 2, lucky: true) at state "#),
        "{text}"
    );
    assert!(text.contains(r#"{"step":"earn","args":{"n":2,"lucky":true},"refuse":true,"state":"#));
    assert!(run(all.names.len()).is_ok());
    let positive = testgen::generate(&m, Cover::Transitions, 1000)
        .unwrap()
        .names
        .len();
    assert!(positive < all.names.len() - 1);
    let expected = format!(
        "raise --max to {} to include all negative tests",
        all.names.len()
    );
    assert_eq!(run(all.names.len() - 1).unwrap_err(), expected);
    assert_eq!(run(positive).unwrap_err(), expected);

    let bad = |src: &str| {
        testgen::generate_cases(&inline(src), Cover::Transitions, 100, true).unwrap_err()
    };
    assert_eq!(
        bad("var n: 0..2 = 0\naction go(k: 1..2):\n    pick x from 1..k\n    n = x\n"),
        "go(k: 2) has multiple outcomes; negative tests require deterministic actions"
    );
    assert_eq!(
        bad("var n: 0..2 = 0\naction go(k: 2..3):\n    n = k\n"),
        "go(k: 3) hit an error or integer bound"
    );
}

/// Qedo knows by its name which test passed.
#[test]
fn no_two_tests_share_a_name() {
    let m = inline(
        "type Mood = null | Wild\nvar n: 0..2 = 0\naction go(m: Mood or none):\n    \
         when n == 1\n    n = 0\naction up:\n    when n == 0\n    n = 1\n",
    );
    let all = testgen::generate_cases(&m, Cover::Transitions, 100, true).unwrap();
    let refused: Vec<_> = all.names.iter().filter(|n| n.contains("go")).collect();
    assert_eq!(
        refused,
        [
            "refuse go(m: null) at state 0",
            "refuse go(m: \"null\") at state 0",
            "refuse go(m: Wild) at state 0"
        ]
    );
}

#[test]
fn a_smaller_budget_keeps_the_first_tests() {
    let m = model("examples/wallet.qed");
    for cover in [Cover::Transitions, Cover::States] {
        let all = testgen::generate(&m, cover, 1000).unwrap();
        assert!(!all.truncated);
        let text = all.doc.text();
        let max = all.names.len() - 1;
        let fewer = testgen::generate(&m, cover, max).unwrap();
        assert!(fewer.truncated);
        assert_eq!(fewer.names.len(), max);
        let last = format!(r#",{{"name":"test {}""#, all.names.len());
        let (kept, _) = text.split_once(&last).unwrap();
        // Other tests have another id.
        let kept = kept.replace(&all.id, &fewer.id);
        assert_eq!(fewer.doc.text(), format!("{kept}]}}"));
    }
}

#[test]
fn a_model_without_initial_states_has_no_tests() {
    let m = inline("const N = 0\nvar n: 0..2 = 0\nassume N > 0\naction go(k: 1..2):\n    n = k\n");
    let failure = testgen::generate(&m, Cover::Transitions, 10).unwrap_err();
    assert_eq!(failure, "the model has no initial state");
}

#[test]
fn arguments_that_send_in_another_order_are_told_apart() {
    let m = inline(
        "channel a: 1..1 max 1\nchannel b: 2..2 max 1\naction go(k: 1..2):\n    if k == 1:\n        \
         send 1 on a\n        send 2 on b\n    else:\n        send 2 on b\n        send 1 on a\n",
    );
    let all = testgen::generate(&m, Cover::Transitions, 10).unwrap();
    assert_eq!(all.names.len(), 2, "{}", all.doc.text());
}

/// The tests of a model that starts with `n`, `m` and `h` at 0 and ignores `h`,
/// each as its steps with the values of `m` and `h` after them.
fn with_ignore(actions: &str, negative: bool) -> Result<Vec<String>, String> {
    let model = inline(&format!(
        "var n: 0..2 = 0\nvar m: 0..2 = 0\nvar h: 0..2 = 0\n{actions}\
         done when n == 2\ncheck:\n    ignore h\n"
    ));
    let doc = testgen::generate_cases(&model, Cover::Transitions, 20, negative)?.doc;
    let list = |j: &Json, key: &str| match j.get(key) {
        Some(Json::Arr(items)) => items.clone(),
        other => panic!("{other:?}"),
    };
    let show = |event: &Json| {
        let state = event.get("state").unwrap();
        let [m, h] = ["m", "h"].map(|v| state.get(v).unwrap().text());
        let step = event.get("step").and_then(Json::as_str).unwrap_or("start");
        let refused = event.get("refuse").map_or("", |_| "no ");
        format!("{refused}{step} {m}{h}")
    };
    let tests = list(&doc, "tests").into_iter();
    let mut tests: Vec<_> = tests
        .map(|t| {
            let steps: Vec<_> = list(&t, "steps").iter().map(show).collect();
            steps.join(", ")
        })
        .collect();
    tests.sort();
    Ok(tests)
}

#[test]
fn ignored_variables_have_the_values_that_the_steps_give_them() {
    let a = "action A:\n    when n == 0\n    n = 1\n    h = 1\n";
    let b = "action B:\n    when n == 0\n    n = 1\n    h = 2\n";
    let c = "action C:\n    when n == 1\n    n = 2\n";
    // The graph has one state after `A` and `B`, with the value of `A`.
    let tests = with_ignore(&[a, b, c].concat(), false).unwrap();
    assert_eq!(tests, ["start 00, A 01, C 01", "start 00, B 02"]);
    // The steps that are refused are asked about in the real state.
    let d = "action D:\n    when n == 1 and m == 1\n    n = 2\n";
    let tests = with_ignore(&[b, d].concat(), true).unwrap();
    assert_eq!(
        tests,
        [
            "start 00, B 02",
            "start 00, B 02, no B 02",
            "start 00, B 02, no D 02",
            "start 00, no D 00"
        ]
    );
}

#[test]
fn tests_end_where_ignored_variables_make_the_next_step_impossible() {
    // `B` leads back to the state after `A`, where `h` was 1.
    let a = "action A:\n    when n == 0\n    n = 1\n    h = 1\n";
    let b = "action B:\n    when n == 1\n    h = 2\n";
    for c in [
        "    when n == 1 and h == 1\n    n = 2\n",
        "    when n == 1\n    n = 2\n    m = h\n",
    ] {
        let tests = with_ignore(&format!("{a}{b}action C:\n{c}"), false).unwrap();
        let m = u8::from(c.contains("m = h"));
        let last = format!("start 00, A 01, C {m}1");
        assert_eq!(tests, ["start 00, A 01, B 02", &last]);
    }
    // The type of `h` ends at 2.
    let up = "action Up:\n    n = 1 - n\n    h += 1\n\
         action Down:\n    n = 1 - n\n    h += 1\n";
    let tests = with_ignore(up, false).unwrap();
    assert_eq!(
        tests,
        [
            "start 00, Down 01",
            "start 00, Up 01, Down 02",
            "start 00, Up 01, Up 02"
        ]
    );
}

#[test]
fn ignored_variables_go_on_past_the_bound_for_int() {
    let model = inline(
        "var busy: bool = false\nvar served: int = 0\n\
         action Go(k: 1..20):\n    busy = not busy\n    served += 1\n\
         check:\n    int in 0..3\n    ignore served\n",
    );
    let doc = testgen::generate(&model, Cover::Transitions, 20)
        .unwrap()
        .doc;
    let text = doc.text();
    assert!(text.contains("\"served\":40}"), "{text}");
}

/// The arguments on the way to a state are those that gave it the values that
/// the graph keeps.
#[test]
fn arguments_that_only_ignored_variables_show() {
    let actions = "action A(k: 1..2):\n    when n == 0\n    n = 1\n    h = 3 - k\n\
         action C:\n    when n == 1\n    n = 2\n    m = h\n";
    let tests = with_ignore(actions, false).unwrap();
    assert_eq!(tests, ["start 00, A 01", "start 00, A 02, C 22"]);
}
