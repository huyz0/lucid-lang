//! Test generation: paths through the model that together cover its steps,
//! states or transitions, written as the step events a correct
//! implementation would log (§8.5 of the spec).

use super::jsonv::Json;
use super::values::{describe, encode};
use super::verify::short_name;
use crate::exec::{successors, Outcome};
use crate::explore::{self, Graph, STUTTER};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use crate::value::Value;
use std::collections::HashSet;

/// What every test together must reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Each step of each actor copy that can happen.
    Steps,
    /// Each reachable state.
    States,
    /// Each step from each reachable state.
    Transitions,
}

impl Cover {
    pub fn parse(s: &str) -> Option<Cover> {
        match s {
            "steps" => Some(Cover::Steps),
            "states" => Some(Cover::States),
            "transitions" => Some(Cover::Transitions),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Cover::Steps => "steps",
            Cover::States => "states",
            Cover::Transitions => "transitions",
        }
    }
}

/// The generated test file and what to tell the user about it.
#[derive(Clone, Debug)]
pub struct Generated {
    pub doc: Json,
    /// Tells these tests from others: a hash of the rest of the document.
    pub id: String,
    /// The name of each test.
    pub names: Vec<String>,
    /// More tests were needed than `max` allowed.
    pub truncated: bool,
    /// The model's state space was not fully explored (a bound was hit).
    pub incomplete: bool,
    /// A step that hits an error in the model, such as a failed `assert`, and
    /// the error. No test takes such a step.
    pub error: Option<String>,
}

type Path = Vec<(u32, Option<(u32, u32)>)>;

/// A step as tests name it: the copy that takes it and its name.
type StepKey = (Option<(u32, u32)>, String);

/// Generates tests covering the model.
pub fn generate(m: &Model, cover: Cover, max: usize) -> Result<Generated, String> {
    generate_cases(m, cover, max, false)
}

/// Add one independent refusal probe per disabled action copy and state.
pub fn generate_cases(
    m: &Model,
    cover: Cover,
    max: usize,
    negative: bool,
) -> Result<Generated, String> {
    let init = explore::initial_states(m).map_err(|e| e.0.message.clone())?;
    let (ex, _) = explore::explore(m, init);
    let g = &ex.graph;
    let mut paths = match cover {
        Cover::Transitions => cover_transitions(g),
        Cover::States => cover_states(g),
        Cover::Steps => cover_steps(m, g),
    };
    if paths.is_empty() {
        // Nothing can happen: the initial state is the whole behaviour.
        paths.push(vec![(g.init[0], None)]);
    }
    let truncated = paths.len() > max;
    paths.truncate(max);
    let hidden = hidden_slots(m);
    let types = Json::Obj(
        m.slots
            .iter()
            .enumerate()
            .filter(|(i, _)| !hidden.contains(i))
            .map(|(_, s)| (s.name.clone(), describe(m, &s.ty)))
            .collect(),
    );
    let mut names: Vec<String> = (1..=paths.len()).map(|i| format!("test {i}")).collect();
    let mut tests: Vec<Vec<Json>> = paths.iter().map(|p| steps(m, g, p, &hidden)).collect();
    if negative {
        if truncated || ex.limits.any() {
            return Err(
                "negative tests require complete exploration and enough --max budget".into(),
            );
        }
        for s in 0..g.states.len() as u32 {
            let state = g.state(s);
            for (u, unit) in m.units.iter().enumerate() {
                if !matches!(unit.kind, UnitKind::Program { event: Some(_), .. }) {
                    return Err("negative tests require ordinary actions".into());
                }
                let outcomes = successors(m, &state, u);
                if outcomes.iter().any(|o| !matches!(o, Outcome::Next { .. })) {
                    return Err(format!("{} hit an error or integer bound", unit.name));
                }
                if outcomes.len() > 1 {
                    return Err(format!(
                        "{} has multiple outcomes; negative tests require deterministic actions",
                        unit.name
                    ));
                }
                if !outcomes.is_empty() {
                    continue;
                }
                if tests.len() >= max {
                    return Err("raise --max to include all negative tests".into());
                }
                let name = format!("refuse {} at state {}", unit.name, s);
                let mut prefix = steps(m, g, &g.path_to(s), &hidden);
                let mut probe = action_fields(m, unit.owner, short_name(m, unit));
                probe.push(("refuse".into(), Json::Bool(true)));
                probe.push(("state".into(), state_json(m, &state, &hidden)));
                prefix.push(Json::Obj(probe));
                names.push(name);
                tests.push(prefix);
            }
        }
    }
    let cases = names.iter().zip(tests).map(|(name, steps)| {
        Json::Obj(vec![
            ("name".into(), Json::Str(name.clone())),
            ("steps".into(), Json::Arr(steps)),
        ])
    });
    let mut fields = vec![
        ("qedo_tests".into(), Json::Int(1)),
        ("model".into(), Json::Str(m.name.clone())),
        ("cover".into(), Json::Str(cover.name().into())),
        ("types".into(), types),
        ("tests".into(), Json::Arr(cases.collect())),
    ];
    let id = hash(&Json::Obj(fields.clone()).text());
    fields.insert(3, ("id".into(), Json::Str(id.clone())));
    Ok(Generated {
        doc: Json::Obj(fields),
        id,
        names,
        truncated,
        incomplete: ex.limits.any(),
        error: ex
            .runtime_error
            .as_ref()
            .map(|(_, u, e)| format!("{}: {}", m.units[*u as usize].name, e.message)),
    })
}

/// FNV-1a, which gives the same on every system and in every version.
fn hash(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The real steps leaving a state, with their index in `g.out`.
fn real_edges(g: &Graph, s: u32) -> impl Iterator<Item = (usize, &explore::Edge)> {
    g.out(s)
        .iter()
        .enumerate()
        .filter(|(_, e)| e.unit != STUTTER)
}

/// States from deepest to shallowest, so long paths go first and cover the
/// short ones on their way.
fn deepest_first(g: &Graph) -> Vec<u32> {
    let mut order: Vec<u32> = (0..g.states.len() as u32).collect();
    order.sort_by_key(|&s| std::cmp::Reverse(g.depth(s)));
    order
}

fn cover_transitions(g: &Graph) -> Vec<Path> {
    let mut covered: HashSet<(u32, u32, u32, u32)> = HashSet::new();
    let mut paths = Vec::new();
    for s in deepest_first(g) {
        for (_, e) in real_edges(g, s) {
            if covered.contains(&(s, e.to, e.unit, e.ev)) {
                continue;
            }
            let mut path = g.path_to(s);
            path.push((e.to, Some((e.unit, e.ev))));
            mark(&path, &mut covered);
            // Keep walking along steps no test has taken yet.
            let mut at = e.to;
            while let Some((_, next)) =
                real_edges(g, at).find(|(_, n)| !covered.contains(&(at, n.to, n.unit, n.ev)))
            {
                covered.insert((at, next.to, next.unit, next.ev));
                path.push((next.to, Some((next.unit, next.ev))));
                at = next.to;
            }
            paths.push(path);
        }
    }
    paths
}

fn mark(path: &Path, covered: &mut HashSet<(u32, u32, u32, u32)>) {
    for w in path.windows(2) {
        let (from, _) = w[0];
        let (to, step) = w[1];
        let (u, ev) = step.expect("every state after the first is reached by a step");
        covered.insert((from, to, u, ev));
    }
}

fn cover_states(g: &Graph) -> Vec<Path> {
    let mut covered: HashSet<u32> = HashSet::new();
    let mut paths = Vec::new();
    for s in deepest_first(g) {
        if covered.contains(&s) {
            continue;
        }
        let path = g.path_to(s);
        covered.extend(path.iter().map(|(x, _)| *x));
        paths.push(path);
    }
    paths
}

/// The name a step is logged under, and its copy.
fn step_key(m: &Model, g: &Graph, u: u32, ev: u32) -> StepKey {
    let unit = &m.units[u as usize];
    let name = match unit.kind {
        UnitKind::Process => g.events[ev as usize]
            .0
            .iter()
            .find_map(|e| match e {
                Event::Step { name, .. } => Some(m.syms.name(*name).to_string()),
                _ => None,
            })
            .expect("a process step names its label"),
        _ => short_name(m, unit),
    };
    (unit.owner, name)
}

fn cover_steps(m: &Model, g: &Graph) -> Vec<Path> {
    // The shallowest place each step can happen.
    let mut first: FxHashMap<StepKey, (u32, explore::Edge)> = FxHashMap::default();
    let mut order = Vec::new();
    let mut by_depth: Vec<u32> = (0..g.states.len() as u32).collect();
    by_depth.sort_by_key(|&s| g.depth(s));
    for s in by_depth {
        for (_, e) in real_edges(g, s) {
            let key = step_key(m, g, e.unit, e.ev);
            if let std::collections::hash_map::Entry::Vacant(v) = first.entry(key.clone()) {
                order.push(key);
                v.insert((s, *e));
            }
        }
    }
    let mut covered = HashSet::new();
    let mut paths = Vec::new();
    for key in order.into_iter().rev() {
        if covered.contains(&key) {
            continue;
        }
        let (s, e) = first[&key];
        let mut path = g.path_to(s);
        path.push((e.to, Some((e.unit, e.ev))));
        for (_, step) in &path {
            if let Some((u, ev)) = step {
                covered.insert(step_key(m, g, *u, *ev));
            }
        }
        paths.push(path);
    }
    paths.reverse();
    paths
}

/// Process positions and locals: not part of what code can observe.
fn hidden_slots(m: &Model) -> HashSet<usize> {
    let mut out = HashSet::new();
    for a in &m.actors {
        if let Some(pc) = a.pc {
            for c in 0..a.copies {
                out.insert(a.slot(c, pc));
            }
        }
        if let Some((base, n)) = a.frame {
            for i in 0..a.copies * n {
                out.insert((base + i) as usize);
            }
        }
    }
    out
}

fn state_json(m: &Model, s: &[Value], hidden: &HashSet<usize>) -> Json {
    Json::Obj(
        s.iter()
            .enumerate()
            .filter(|(i, _)| !hidden.contains(i))
            .map(|(i, v)| (m.slots[i].name.clone(), encode(m, v)))
            .collect(),
    )
}

fn steps(m: &Model, g: &Graph, path: &Path, hidden: &HashSet<usize>) -> Vec<Json> {
    let mut out = Vec::new();
    for (i, (s, step)) in path.iter().enumerate() {
        let state = state_json(m, &g.state(*s), hidden);
        let Some((u, ev)) = step else {
            out.push(Json::Obj(vec![
                ("init".into(), Json::Bool(true)),
                ("state".into(), state),
            ]));
            continue;
        };
        let (owner, name) = step_key(m, g, *u, *ev);
        let mut fields = action_fields(m, owner, name);
        fields.push(("state".into(), state));
        let from = &g.state(path[i - 1].0);
        let outcomes: HashSet<Vec<Value>> = successors(m, from, *u as usize)
            .into_iter()
            .filter_map(|o| match o {
                Outcome::Next { state, .. } => Some(state),
                _ => None,
            })
            .collect();
        if outcomes.len() > 1 {
            fields.push(("open".into(), Json::Bool(true)));
        }
        out.push(Json::Obj(fields));
    }
    out
}

fn action_fields(m: &Model, owner: Option<(u32, u32)>, name: String) -> Vec<(String, Json)> {
    let mut fields = vec![("step".into(), Json::Str(name))];
    if let Some((a, c)) = owner {
        let actor = &m.actors[a as usize];
        fields.push(("actor".into(), Json::Str(actor.name.clone())));
        if !actor.single {
            let id = match &actor.keys {
                Some(keys) => encode(m, &keys[c as usize]),
                None => Json::Int(i64::from(c) + 1),
            };
            fields.push(("id".into(), id));
        }
    }
    fields
}
