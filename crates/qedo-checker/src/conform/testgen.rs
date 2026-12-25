//! Test generation: paths through the model that together cover its steps,
//! states or transitions, written as the step events a correct
//! implementation would log (§8.5 of the spec).

use super::jsonv::Json;
use super::values::{describe, encode};
use super::verify::short_name;
use crate::exec::{call, Outcome};
use crate::explore::{self, Graph, STUTTER};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use crate::value::Value;
use std::collections::HashSet;

mod calls;
mod real;
pub use calls::{different_names, parameters};
use calls::{open, Calls};
use real::Real;

/// What every test together must reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Each step of each actor copy that can happen, with each set of
    /// arguments.
    Steps,
    /// Each reachable state.
    States,
    /// Each step from each reachable state, with each set of arguments.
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

/// A step of a test: the unit, its events and which of its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Taken {
    unit: u32,
    ev: u32,
    args: usize,
}

type Path = Vec<(u32, Option<Taken>)>;

/// A step as tests name it: the copy that takes it, its name and which of its
/// arguments.
type StepKey = (Option<(u32, u32)>, String, usize);

/// Generates tests covering the model.
pub fn generate(m: &Model, cover: Cover, max: usize) -> Result<Generated, String> {
    generate_cases(m, cover, max, false)
}

/// Add one independent refusal probe per state, action copy and set of
/// arguments that is refused there.
pub fn generate_cases(
    m: &Model,
    cover: Cover,
    max: usize,
    negative: bool,
) -> Result<Generated, String> {
    (0..m.units.len()).try_for_each(|u| different_names(m, u))?;
    let init = explore::initial_states(m).map_err(|e| e.0.message.clone())?;
    let (ex, _) = explore::explore(m, init);
    let g = &ex.graph;
    let calls = &Calls::new(m, g);
    let mut paths = match cover {
        Cover::Transitions => cover_transitions(calls, max),
        Cover::States => cover_states(calls, max),
        Cover::Steps => cover_steps(calls),
    };
    if paths.is_empty() {
        // Nothing can happen: the initial state is the whole behaviour.
        let first = g.init.first().ok_or("the model has no initial state")?;
        paths.push(vec![(*first, None)]);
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
    let real = &Real::new(calls)?;
    let mut tests = Vec::new();
    for path in &paths {
        tests.push(steps(calls, path, &real.states(path)?, &hidden));
    }
    if negative {
        if truncated || ex.limits.any() {
            return Err(
                "negative tests require complete exploration and enough --max budget".into(),
            );
        }
        // Refused calls beyond the budget are only counted, to say how many there are.
        let mut needed = tests.len();
        for s in 0..g.states.len() as u32 {
            let path = calls.path_to(s);
            let states = real.states(&path)?;
            let state = states.last().expect("a path has a state");
            for (u, unit) in m.units.iter().enumerate() {
                if !matches!(unit.kind, UnitKind::Program { event: Some(_), .. }) {
                    return Err("negative tests require ordinary actions".into());
                }
                for args in 0..calls.count(u) {
                    let name = || format!("{}{}", unit.name, calls.show(u, args));
                    let outcomes = call(m, state, u, calls.args(u, args));
                    if outcomes.iter().any(|o| !matches!(o, Outcome::Next { .. })) {
                        return Err(format!("{} hit an error or integer bound", name()));
                    }
                    if outcomes.len() > 1 {
                        return Err(format!(
                            "{} has multiple outcomes; negative tests require deterministic actions",
                            name()
                        ));
                    }
                    if !outcomes.is_empty() {
                        continue;
                    }
                    needed += 1;
                    if needed > max {
                        continue;
                    }
                    let mut prefix = steps(calls, &path, &states, &hidden);
                    let mut probe = action_fields(calls, u, short_name(m, unit), args);
                    probe.push(("refuse".into(), Json::Bool(true)));
                    probe.push(("state".into(), state_json(m, state, &hidden)));
                    prefix.push(Json::Obj(probe));
                    names.push(format!("refuse {} at state {s}", name()));
                    tests.push(prefix);
                }
            }
        }
        if needed > max {
            return Err(format!(
                "raise --max to {needed} to include all negative tests"
            ));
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

/// All paths, or the first `max` and one more.
fn cover_transitions(calls: &Calls, max: usize) -> Vec<Path> {
    let mut covered: HashSet<(u32, u32, Taken)> = HashSet::new();
    let mut paths = Vec::new();
    for s in deepest_first(calls.g) {
        for &(to, step) in calls.leaving(s).iter() {
            if covered.contains(&(s, to, step)) {
                continue;
            }
            let mut path = calls.path_to(s);
            path.push((to, Some(step)));
            mark(&path, &mut covered);
            // Keep walking along steps no test has taken yet.
            let mut at = to;
            while let Some((to, step)) = calls
                .leaving(at)
                .iter()
                .copied()
                .find(|(to, step)| !covered.contains(&(at, *to, *step)))
            {
                covered.insert((at, to, step));
                path.push((to, Some(step)));
                at = to;
            }
            paths.push(path);
            if paths.len() > max {
                return paths;
            }
        }
    }
    paths
}

fn mark(path: &Path, covered: &mut HashSet<(u32, u32, Taken)>) {
    for w in path.windows(2) {
        let (from, _) = w[0];
        let (to, step) = w[1];
        let step = step.expect("every state after the first is reached by a step");
        covered.insert((from, to, step));
    }
}

/// All paths, or the first `max` and one more.
fn cover_states(calls: &Calls, max: usize) -> Vec<Path> {
    let mut covered: HashSet<u32> = HashSet::new();
    let mut paths = Vec::new();
    for s in deepest_first(calls.g) {
        if covered.contains(&s) {
            continue;
        }
        let path = calls.path_to(s);
        covered.extend(path.iter().map(|(x, _)| *x));
        paths.push(path);
        if paths.len() > max {
            break;
        }
    }
    paths
}

/// The name a step is logged under.
fn step_name(m: &Model, g: &Graph, step: Taken) -> String {
    let unit = &m.units[step.unit as usize];
    match unit.kind {
        UnitKind::Process => g.events[step.ev as usize]
            .0
            .iter()
            .find_map(|e| match e {
                Event::Step { name, .. } => Some(m.syms.name(*name).to_string()),
                _ => None,
            })
            .expect("a process step names its label"),
        _ => short_name(m, unit),
    }
}

fn cover_steps(calls: &Calls) -> Vec<Path> {
    let (m, g) = (calls.m, calls.g);
    let key = |step: Taken| -> StepKey {
        let owner = m.units[step.unit as usize].owner;
        (owner, step_name(m, g, step), step.args)
    };
    // The shallowest place each step can happen.
    let mut first: FxHashMap<StepKey, (u32, u32, Taken)> = FxHashMap::default();
    let mut order = Vec::new();
    let mut by_depth: Vec<u32> = (0..g.states.len() as u32).collect();
    by_depth.sort_by_key(|&s| g.depth(s));
    for s in by_depth {
        for &(to, step) in calls.leaving(s).iter() {
            let key = key(step);
            if let std::collections::hash_map::Entry::Vacant(v) = first.entry(key.clone()) {
                order.push(key);
                v.insert((s, to, step));
            }
        }
    }
    let mut covered = HashSet::new();
    let mut paths = Vec::new();
    for k in order.into_iter().rev() {
        if covered.contains(&k) {
            continue;
        }
        let (s, to, step) = first[&k];
        let mut path = calls.path_to(s);
        path.push((to, Some(step)));
        covered.extend(path.iter().filter_map(|(_, step)| step.map(key)));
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

/// The steps of a test. `states` are the real ones along the path.
fn steps(
    calls: &Calls,
    path: &Path,
    states: &[explore::State],
    hidden: &HashSet<usize>,
) -> Vec<Json> {
    let (m, g) = (calls.m, calls.g);
    let mut out = Vec::new();
    for (i, (_, step)) in path.iter().enumerate() {
        let state = state_json(m, &states[i], hidden);
        let Some(step) = *step else {
            out.push(Json::Obj(vec![
                ("init".into(), Json::Bool(true)),
                ("state".into(), state),
            ]));
            continue;
        };
        let u = step.unit as usize;
        let mut fields = action_fields(calls, u, step_name(m, g, step), step.args);
        fields.push(("state".into(), state));
        if open(&call(m, &states[i - 1], u, calls.args(u, step.args))) {
            fields.push(("open".into(), Json::Bool(true)));
        }
        out.push(Json::Obj(fields));
    }
    out
}

fn action_fields(calls: &Calls, u: usize, name: String, args: usize) -> Vec<(String, Json)> {
    let m = calls.m;
    let mut fields = vec![("step".into(), Json::Str(name))];
    if let Some((a, c)) = m.units[u].owner {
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
    if let Some(args) = calls.json(u, args) {
        fields.push(("args".into(), args));
    }
    fields
}
