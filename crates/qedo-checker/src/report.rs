//! Running every check of a model and writing the results in plain language.

use crate::explore::{self, Exploration, Limits, PropResult, Trace, Verdict};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use crate::live;
use crate::places::Covered;
use crate::value::Value;
use crate::waiting::LINES;
use crate::{ignored, relies, symmetry, unreached};
use std::fmt::Write as _;

/// Everything found about one model (one combination of swept constants).
#[derive(Clone, Debug)]
pub struct Report {
    pub model: Model,
    pub results: Vec<PropResult>,
    pub states: usize,
    pub steps: usize,
    pub depth: u32,
    pub limits: Limits,
    /// Steps taken per unit, by unit name.
    pub fired: Vec<(String, u64)>,
    /// The steps that the model writes, and which of them happened.
    pub coverage: Vec<Covered>,
    /// A model error found while checking (for example a bad initial value).
    pub error: Option<String>,
    /// Whether orders of steps that cannot matter were skipped, so `states`
    /// and `steps` count only what was needed.
    pub skipped_orders: bool,
    /// The whole reachable graph, kept only for small models (for drawing).
    pub graph: Option<StateGraph>,
}

/// The reachable state graph of a small model.
#[derive(Clone, Debug)]
pub struct StateGraph {
    pub states: Vec<explore::State>,
    pub init: Vec<u32>,
    /// From, to and the unit that took the step.
    pub edges: Vec<(u32, u32, u32)>,
}

/// Inline JSON budget. Interactive clients can request the original compact
/// graph separately via [`run_interactive`]. Larger graphs keep their steps
/// only if a rule needs them (see [`explore::Options::all_steps`]).
pub const MAX_GRAPH_STATES: usize = 64;

fn small_graph(g: &explore::Graph) -> Option<StateGraph> {
    if g.states.len() > MAX_GRAPH_STATES {
        return None;
    }
    let mut edges = Vec::new();
    for s in 0..g.states.len() as u32 {
        for e in g.out(s) {
            if e.unit != explore::STUTTER {
                edges.push((s, e.to, e.unit));
            }
        }
    }
    Some(StateGraph {
        states: (0..g.states.len() as u32).map(|s| g.state(s)).collect(),
        init: g.init.clone(),
        edges,
    })
}

impl Report {
    /// A model that could not be checked.
    pub(crate) fn failed(model: Model, error: String) -> Report {
        Report {
            error: Some(error),
            model,
            results: vec![],
            states: 0,
            steps: 0,
            depth: 0,
            limits: Limits::default(),
            fired: vec![],
            coverage: vec![],
            skipped_orders: false,
            graph: None,
        }
    }

    /// Whether every property holds in the states that were explored. When
    /// `limits.any()`, some states were not, and this is not a proof.
    pub fn all_hold(&self) -> bool {
        self.error.is_none()
            && self
                .results
                .iter()
                .all(|r| matches!(r.verdict, Verdict::Holds | Verdict::Witnessed(_)))
    }

    /// Whether a property fails, or cannot be checked for a reason other than
    /// the limits of the exploration.
    pub fn breaks(&self) -> bool {
        self.error.is_some() || self.results.iter().any(PropResult::breaks)
    }

    /// Whether the check ran out of states or time before it was finished.
    /// (The other limits are bounds that the model itself sets.)
    pub fn cut_short(&self) -> bool {
        self.limits.max_states || self.limits.time
    }

    pub fn result(&self, name: &str) -> Option<&PropResult> {
        self.results.iter().find(|r| r.name == name)
    }
}

/// Why a model without initial states is not worth checking: everything would
/// hold in it.
pub(crate) const NO_START: &str =
    "no initial state satisfies the `assume` conditions, so there is nothing to check";

/// What it may take to find out which fairness the rules of all models of a
/// sweep rely on (see [`run_with`]). This does not depend on the computer, so
/// the same check always gives the same result.
pub const EFFORT: u64 = if cfg!(test) { 12_000 } else { 50_000_000 };

/// If there are more temporal rules, or values of their `for each`, none gets a
/// line about fairness: their automata take much memory.
const INSTANCES: usize = 500;

/// Checks a compiled model.
pub fn run(m: Model) -> Report {
    run_with(m, &explore::Options::default(), &mut { EFFORT })
}

/// Checks a compiled model with options: threads, progress, a stop signal,
/// and settings that override the model's `check:` block. All models of a sweep
/// take from the same `left`, which starts with [`EFFORT`].
pub fn run_with(m: Model, opts: &explore::Options, left: &mut u64) -> Report {
    run_inner(m, opts, left, None)
}

/// Keep the encoded exploration for interactive grouping and on-demand queries.
/// Batch checks still release their graph immediately after each model.
pub fn run_interactive(m: Model, left: &mut u64) -> (Report, Option<explore::Graph>) {
    let mut graph = None;
    let opts = explore::Options {
        all_steps: true,
        ..Default::default()
    };
    let report = run_inner(m, &opts, left, Some(&mut graph));
    (report, graph)
}

fn run_inner(
    mut m: Model,
    opts: &explore::Options,
    left: &mut u64,
    retained: Option<&mut Option<explore::Graph>>,
) -> Report {
    opts.apply(&mut m.settings);
    let init = match explore::initial_states(&m) {
        // In a sweep, `assume` may rule out some combinations of constants.
        Ok(i) if i.is_empty() && m.sweep.is_empty() => return Report::failed(m, NO_START.into()),
        Ok(i) => i,
        Err(e) => return Report::failed(m, e.0.message),
    };
    if init.is_empty() {
        m.notes.push(format!("{NO_START}."));
    }
    let mut init = init;
    if m.settings.symmetry {
        let found = crate::symmetry::detect(&m, &init);
        m.notes.extend(found.note);
        if let Some(sym) = found.symmetry {
            let mut seen = std::collections::HashSet::new();
            init = init
                .into_iter()
                .map(|s| sym.canon(s))
                .filter(|s| seen.insert(s.clone()))
                .collect();
            m.symmetry = Some(std::sync::Arc::new(sym));
        }
    }
    // A checkpoint also depends on the settings (after the overrides).
    let with_settings;
    let opts = match &opts.disk {
        Some(d) => {
            let mut d = d.clone();
            let id = format!(
                "{}\0{:?}\0{}\0{}",
                d.model,
                m.settings,
                m.symmetry.is_some(),
                opts.all_steps
            );
            d.model = crate::store::hash(id.as_bytes());
            with_settings = explore::Options {
                disk: Some(d),
                ..opts.clone()
            };
            &with_settings
        }
        None => opts,
    };
    let (ex, mut found) = match explore::explore_with(&m, init, opts) {
        Ok(r) => r,
        Err(e) => return Report::failed(m, e),
    };
    m.notes.extend(ex.notes.iter().cloned());
    // Properties not settled during exploration are decided now, several at
    // a time, sharing the workers between them.
    let pending: Vec<(usize, usize)> = m
        .properties
        .iter()
        .enumerate()
        .flat_map(|(pi, p)| (0..p.instances.len()).map(move |ii| (pi, ii)))
        .filter(|&(pi, ii)| found[pi][ii].is_none())
        .collect();
    let products = pending
        .iter()
        .filter(|&&(pi, ii)| matches!(m.properties[pi].instances[ii].check, Check::Ltl(_)))
        .count();
    let complete = unreached::complete(&m, &ex);
    let outer = property_threads(ex.workers, pending.len(), products, ex.graph.states.len());
    let inner = (ex.workers / outer).max(1);
    let decided = explore::par_map(outer, pending.len(), 1, |k| {
        let (pi, ii) = pending[k];
        let inst = &m.properties[pi].instances[ii];
        let automaton = match &inst.check {
            Check::Ltl(f) => Some(live::negated_automaton(f)),
            _ => None,
        };
        let automaton_of = automaton.as_ref();
        let v = decide(&m, &ex, inst, automaton_of, complete, inner, (pi, ii));
        // For the fairness that the rule relies on.
        match v {
            Verdict::Holds if products <= INSTANCES => (v, automaton),
            _ => (v, None),
        }
    });
    let mut automata = FxHashMap::default();
    for ((pi, ii), (v, automaton)) in pending.into_iter().zip(decided) {
        automata.extend(automaton.map(|b| ((pi, ii), b)));
        found[pi][ii] = Some((v, String::new()));
    }
    let mut results = Vec::new();
    let mut goals = Vec::new();
    let mut unreal = Vec::new();
    let mut real_run = |t: Trace, name: &str, rule: Option<&Instance>| {
        if let Some(sym) = &m.symmetry {
            return symmetry::real_run(&m, sym, &t, rule);
        }
        if m.settings.ignored().is_empty() {
            return t;
        }
        ignored::real_run(&m, &t, rule).unwrap_or_else(|why| {
            unreal.push(format!(
                "`ignore`: the run shown for \"{name}\" leaves out what happens to the ignored \
                 variables, and {why}. Without `ignore`, the result may be another one."
            ));
            Trace {
                waiting: vec![],
                ..t
            }
        })
    };
    for (pi, p) in m.properties.iter().enumerate() {
        let verdicts = (0..p.instances.len()).map(|ii| {
            let decided = found[pi][ii].take();
            decided.expect("every instance is decided").0
        });
        let (ii, verdict) = worst(verdicts).unwrap_or((0, Verdict::Holds));
        let inst = p.instances.get(ii);
        let verdict = match verdict {
            Verdict::Fails(t) => Verdict::Fails(real_run(t, &p.name, inst)),
            Verdict::Witnessed(t) => Verdict::Witnessed(real_run(t, &p.name, inst)),
            v => v,
        };
        if let (Verdict::Fails(_), Some(inst), true) = (&verdict, inst, complete) {
            if let Check::Possible(e) = &inst.check {
                goals.push((results.len(), (e, inst.frame)));
            }
        }
        let relies_on = match verdict {
            Verdict::Holds if complete => {
                let rule = |(ii, inst): (usize, &Instance)| {
                    let key = (pi, ii);
                    automata.get(&key).map(|b| (b, inst.frame, key))
                };
                let rules: Vec<_> = p.instances.iter().enumerate().filter_map(rule).collect();
                relies::relies(&m, &ex, &rules, ex.workers, left)
            }
            _ => None,
        };
        let binding = match (&verdict, inst) {
            (Verdict::Fails(_) | Verdict::Unknown(_), Some(inst)) => inst.binding.clone(),
            _ => String::new(),
        };
        results.push(PropResult {
            relies: relies_on,
            name: p.name.clone(),
            binding,
            verdict,
        });
    }
    let (failed, conditions): (Vec<usize>, Vec<_>) = goals.into_iter().unzip();
    let whys = unreached::possible(&m, &ex, &conditions);
    for (k, why) in failed.into_iter().zip(whys) {
        if let (Verdict::Fails(t), Some(why)) = (&mut results[k].verdict, why) {
            t.failure = Some(format!("{NEVER}: {why}"));
        }
    }
    let vacuous = crate::vacuity::notes(&m, &ex, &results, ex.workers);
    if let Some((s, u, e)) = &ex.runtime_error {
        let g = &ex.graph;
        let mut t = real_run(
            Trace::from_path(g, &g.path_to(*s)),
            "no runtime errors",
            None,
        );
        let (mut unit, mut message) = (*u as usize, e.message.clone());
        if m.symmetry.is_some() {
            // The same error, as some copy hits it in the real last state.
            let last = &t.steps.last().expect("a path has a state").state;
            if let Some((v, msg)) = (0..m.units.len()).find_map(|v| {
                crate::exec::successors(&m, last, v)
                    .into_iter()
                    .find_map(|o| match o {
                        crate::exec::Outcome::Error(e) => Some((v, e.message)),
                        _ => None,
                    })
            }) {
                (unit, message) = (v, msg);
            }
        }
        t.failure = Some(format!(
            "{} tried a step and hit an error: {}",
            m.units[unit].name, message
        ));
        results.push(PropResult {
            relies: None,
            name: "no runtime errors".into(),
            binding: String::new(),
            verdict: Verdict::Fails(t),
        });
    } else {
        results.push(PropResult {
            relies: None,
            name: "no runtime errors".into(),
            binding: String::new(),
            verdict: Verdict::Holds,
        });
    }
    if m.settings.deadlock {
        let v = match ex.deadlock {
            Some(s) => {
                let g = &ex.graph;
                let mut t = Trace::from_path(g, &g.path_to(s));
                t.failure =
                    Some("no step is possible here, and this is not a finished state".into());
                let mut t = real_run(t, "no deadlock", None);
                t.waiting = crate::waiting::waiting(&m, &t.steps);
                Verdict::Fails(t)
            }
            None => Verdict::Holds,
        };
        results.push(PropResult {
            relies: None,
            name: "no deadlock".into(),
            binding: String::new(),
            verdict: v,
        });
    }
    m.notes.extend(vacuous.into_iter().chain(unreal));
    let mut fired_n = ex.fired.clone();
    if let Some(sym) = &m.symmetry {
        sym.share_fired(&mut fired_n);
    }
    let fired = m
        .units
        .iter()
        .zip(&fired_n)
        .map(|(u, n)| (u.name.clone(), *n))
        .collect();
    let mut coverage = crate::places::coverage(&m, &fired_n, &ex.graph.events);
    // In a deadlock, what each one waits for is there, and comes first.
    if complete && ex.deadlock.is_none() {
        unreached::steps(&m, &ex, &mut coverage);
    }
    let report = Report {
        results,
        coverage,
        states: ex.graph.states.len(),
        steps: ex.graph.steps,
        depth: ex.max_depth,
        limits: ex.limits.clone(),
        fired,
        error: None,
        skipped_orders: ex.skipped_orders,
        graph: match ex.skipped_orders {
            true => None,
            false => small_graph(&ex.graph),
        },
        model: m,
    };
    if let Some(out) = retained {
        *out = Some(ex.graph);
    }
    report
}

// Each concurrent LTL check builds its own graph product. Use the number
// of input states as a proxy for its working set. Keep at least two checks
// eligible on large graphs, and leave small sets of LTL checks alone.
fn property_threads(workers: usize, pending: usize, products: usize, states: usize) -> usize {
    const STATE_BUDGET: usize = 4_000_000;
    let limit = (STATE_BUDGET / states.max(1)).max(2);
    let jobs = if products > limit { limit } else { pending };
    workers.min(jobs).max(1)
}

const NEVER: &str = "no reachable state satisfies it";

fn decide(
    m: &Model,
    ex: &Exploration,
    inst: &Instance,
    automaton: Option<&live::Buchi>,
    complete: bool,
    workers: usize,
    key: (usize, usize),
) -> Verdict {
    let frame = inst.frame;
    let missing = |what: &str, why: &dyn Fn() -> Option<String>| match ex.limits.any() {
        true => Verdict::Unknown(explore::NOT_FOUND.into()),
        false => Verdict::Fails(Trace {
            steps: vec![],
            loop_start: None,
            failure: Some(match complete.then(why).flatten() {
                Some(why) => format!("{what}: {why}"),
                None => what.into(),
            }),
            waiting: vec![],
        }),
    };
    match &inst.check {
        // Invariants not broken during exploration hold.
        Check::Invariant(_) | Check::Start(_) => Verdict::Holds,
        // Its reason comes later, for all of them together.
        Check::Possible(_) => missing(NEVER, &|| None),
        Check::AlwaysPossible(_) => explore::always_possible(ex, key),
        Check::Conserved(e) => explore::conserved(m, ex, e, frame, workers),
        Check::Never(p) => match explore::find_pattern(m, ex, p) {
            Ok(Some(mut t)) => {
                t.failure = Some("the pattern is complete here".into());
                Verdict::Fails(t)
            }
            Ok(None) => Verdict::Holds,
            Err(e) => Verdict::Unknown(e.message),
        },
        Check::Witness(p) => match explore::follow_pattern(m, ex, p) {
            Ok(Ok(t)) => Verdict::Witnessed(t),
            Ok(Err(partly)) => missing("no run contains this sequence of events", &|| {
                unreached::scenario(m, ex, p, &partly)
            }),
            Err(e) => Verdict::Unknown(e.message),
        },
        Check::Ltl(_) => {
            let b = automaton.expect("the automaton of the formula");
            live::check_ltl(m, ex, b, frame, workers, key)
        }
    }
}

/// The verdict of a rule with `for each`: that of the instance with the
/// shortest failure, or else the worst, and which one that is.
fn worst(verdicts: impl Iterator<Item = Verdict>) -> Option<(usize, Verdict)> {
    let rank = |v: &Verdict| match v {
        Verdict::Fails(t) => (0, t.steps.len()),
        Verdict::Unknown(_) => (1, 0),
        Verdict::Witnessed(_) => (2, 0),
        Verdict::Holds => (3, 0),
    };
    verdicts.enumerate().min_by_key(|(_, v)| rank(v))
}

/// Whether a slot is shown in traces. Process locals are not; they are laid
/// out after every other slot.
fn visible(m: &Model, slot: usize) -> bool {
    let first_local = m
        .actors
        .iter()
        .filter_map(|a| a.frame)
        .map(|(base, _)| base as usize)
        .min();
    first_local.is_none_or(|f| slot < f)
}

/// How a slot's value is written: a process position as its step name.
pub(crate) fn show_slot(m: &Model, slot: usize, v: &Value) -> String {
    for (ai, a) in m.actors.iter().enumerate() {
        let Some(pc) = a.pc else { continue };
        for c in 0..a.copies {
            if a.slot(c, pc) == slot {
                let who = m.actor_copy_name(ai as u32, c);
                return match v {
                    Value::Int(-1) => format!("{who} is done"),
                    Value::Int(p) => {
                        let label = a
                            .process
                            .as_ref()
                            .and_then(|pr| pr.label_at.get(&(*p as usize)))
                            .map_or("?".to_string(), |s| m.syms.name(*s).to_string());
                        format!("{who} is at {label}")
                    }
                    _ => format!("{who} at ?"),
                };
            }
        }
    }
    format!("{} = {}", m.slots[slot].name, m.show(v))
}

impl Model {
    pub fn actor_copy_name(&self, a: u32, c: u32) -> String {
        crate::value::Names::actor_copy(self, a, c)
    }
}

/// A one-line description of a step.
pub fn describe_step(m: &Model, unit: Option<u32>, events: &[Event]) -> String {
    let Some(u) = unit else {
        return "nothing more happens (the run stays here)".into();
    };
    let unit = &m.units[u as usize];
    let mut parts = Vec::new();
    let mut named = false;
    for ev in events {
        match ev {
            Event::Step { who, name, .. } => {
                if matches!(unit.kind, UnitKind::Process) {
                    let who = who
                        .map(|(a, c)| m.actor_copy_name(a, c))
                        .unwrap_or_default();
                    parts.push(format!("{who} ran step {}", m.syms.name(*name)));
                } else {
                    parts.push(unit.name.clone());
                }
                named = true;
            }
            Event::Receive { who, msg } => {
                let who = who
                    .map(|(a, c)| m.actor_copy_name(a, c))
                    .unwrap_or_default();
                parts.push(format!("{who} received {}", m.show(msg)));
                named = true;
            }
            Event::Send { .. } => {}
        }
    }
    if !named {
        parts.push(unit.name.clone());
    }
    for ev in events {
        if let Event::Send { msg, .. } = ev {
            parts.push(format!("sent {}", m.show(msg)));
        }
    }
    parts.join(", ")
}

/// What a state holds that `prev` does not, such as `x = 3`: all of it
/// without `prev`.
pub fn changes(m: &Model, prev: Option<&[Value]>, state: &[Value]) -> Vec<String> {
    let slots = state.iter().enumerate();
    slots
        .filter(|&(slot, v)| visible(m, slot) && prev.is_none_or(|p| p[slot] != *v))
        .map(|(slot, v)| show_slot(m, slot, v))
        .collect()
}

/// Writes a trace, one step per line with the variables it changed.
pub fn render_trace(m: &Model, t: &Trace, out: &mut String) {
    let mut prev: Option<&[Value]> = None;
    for (i, step) in t.steps.iter().enumerate() {
        let changes = changes(m, prev, &step.state);
        let what = if i == 0 {
            "initial state".to_string()
        } else {
            describe_step(m, step.unit, &step.events)
        };
        let back = match t.loop_start {
            // The last step closes the cycle back to step `l`.
            Some(l) if i + 1 == t.steps.len() => {
                format!(" (back to step {l}; repeats forever)")
            }
            _ => String::new(),
        };
        let _ = write!(out, "    {i}. {what}{back}");
        if !changes.is_empty() && back.is_empty() {
            let _ = write!(out, ": {}", changes.join(", "));
        }
        out.push('\n');
        prev = Some(&step.state);
    }
    if let Some(f) = &t.failure {
        let _ = writeln!(out, "    {f}");
    }
    for line in &t.waiting {
        let _ = writeln!(out, "      {line}");
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    let words = if n == 1 { one } else { many };
    format!("{} {words}", group(n))
}

/// 4812 → "4,812".
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The whole report in plain text.
pub fn render(r: &Report) -> String {
    let m = &r.model;
    let mut out = String::new();
    let title = if m.name.is_empty() {
        "model".to_string()
    } else {
        format!("\"{}\"", m.name)
    };
    let sweep = if m.sweep.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = m
            .sweep
            .iter()
            .map(|(n, v)| format!("{n} = {}", m.show(v)))
            .collect();
        format!(" ({})", parts.join(", "))
    };
    let _ = writeln!(out, "Checking {title}{sweep}");
    if let Some(e) = &r.error {
        let _ = writeln!(out, "  Model error: {e}");
        return out;
    }
    for res in &r.results {
        let label = if res.binding.is_empty() {
            format!("\"{}\"", res.name)
        } else {
            format!("\"{}\" (for {})", res.name, res.binding)
        };
        let label = if res.name == "no runtime errors" || res.name == "no deadlock" {
            res.name.clone()
        } else {
            label
        };
        match &res.verdict {
            Verdict::Holds if label == res.name => {
                let _ = writeln!(out, "  ✓ {label}");
            }
            Verdict::Holds => {
                let _ = writeln!(out, "  ✓ {label} holds");
                if let Some(relies) = &res.relies {
                    let _ = writeln!(out, "      relies on fairness: {relies}");
                }
            }
            Verdict::Witnessed(t) => {
                let _ = writeln!(
                    out,
                    "  ✓ {label} holds; it is reached in {}:",
                    plural(t.steps.len() - 1, "step", "steps")
                );
                render_trace(m, t, &mut out);
            }
            Verdict::Fails(t) if t.steps.is_empty() => {
                let why = t.failure.clone().unwrap_or_default();
                let _ = writeln!(out, "  ✗ {label} fails: {why}");
            }
            Verdict::Fails(t) => {
                let kind = if t.loop_start.is_some() {
                    " (a run that repeats forever)"
                } else {
                    ""
                };
                let _ = writeln!(
                    out,
                    "  ✗ {label} fails after {}{kind}:",
                    plural(t.steps.len() - 1, "step", "steps")
                );
                render_trace(m, t, &mut out);
            }
            Verdict::Unknown(why) => {
                let _ = writeln!(out, "  ? {label} could not be checked: {why}");
            }
        }
    }
    let passed = r.all_hold();
    let n_props = r.results.len();
    let states = |n: usize| format!("{} {}", group(n), if n == 1 { "state" } else { "states" });
    if let Some(runs) = r.limits.runs {
        let _ = writeln!(
            out,
            "Simulated {} (seed {}): {} and {} seen, up to {} steps deep.",
            plural(runs, "random run", "random runs"),
            m.settings.seed,
            states(r.states),
            plural(r.steps, "step", "steps"),
            r.depth
        );
    } else if r.skipped_orders {
        if passed && !r.limits.any() {
            let _ = writeln!(
                out,
                "All {} hold in all reachable states{sweep}.",
                plural(n_props, "property", "properties")
            );
        }
        let _ = writeln!(
            out,
            "Looked at {} and {}, and skipped orders of steps that cannot matter.",
            states(r.states),
            plural(r.steps, "step", "steps")
        );
    } else if passed && !r.limits.any() {
        let _ = writeln!(
            out,
            "All {} hold in all {} reachable {}{sweep}.",
            plural(n_props, "property", "properties"),
            group(r.states),
            if r.states == 1 { "state" } else { "states" }
        );
    } else {
        let _ = writeln!(
            out,
            "{} reachable {}, {}, longest shortest path {}.",
            group(r.states),
            if r.states == 1 { "state" } else { "states" },
            plural(r.steps, "step", "steps"),
            r.depth
        );
    }
    if r.limits.any() {
        let mut why = Vec::new();
        if r.limits.depth {
            why.push("the maximum depth");
        }
        if r.limits.constraint {
            why.push("`explore only where`");
        }
        if r.limits.int_bound {
            why.push("the `int` range");
        }
        if r.limits.max_states {
            why.push("the maximum number of states");
        }
        if r.limits.time {
            why.push("the time limit");
        }
        if r.limits.runs.is_some() {
            let _ = writeln!(
                out,
                "Incomplete: a simulation follows only some runs. Each failure shown is real; a pass is not a proof."
            );
        }
        if !why.is_empty() {
            let _ = writeln!(
                out,
                "Incomplete: exploration stopped at {}. Results cover only the explored part; a pass is not a proof.",
                why.join(" and ")
            );
        }
    }
    let never: Vec<&str> = r
        .fired
        .iter()
        .filter(|(_, n)| *n == 0)
        .map(|(name, _)| name.as_str())
        .collect();
    let whys = r.coverage.iter();
    let whys: Vec<_> = whys.filter_map(|c| Some((c, c.why.as_ref()?))).collect();
    if !never.is_empty() {
        let _ = writeln!(out, "Never happened: {}.", never.join(", "));
    } else if !whys.is_empty() {
        // Steps of a process that does others.
        out.push_str("Never happened:\n");
    }
    let shown = if whys.len() > LINES + 1 {
        LINES
    } else {
        whys.len()
    };
    for (c, why) in &whys[..shown] {
        let _ = writeln!(out, "  {}{} {why}", c.place.name, c.at);
    }
    if shown < whys.len() {
        let _ = writeln!(out, "  and {} more", whys.len() - shown);
    }
    for n in &m.notes {
        let _ = writeln!(out, "Note: {n}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::property_threads;

    #[test]
    fn limit_concurrent_products_on_large_graphs() {
        assert_eq!(property_threads(20, 38, 7, 692_224), 5);
        assert_eq!(property_threads(20, 38, 7, 10_000_000), 2);
        assert_eq!(property_threads(1, 38, 7, 692_224), 1);
        assert_eq!(property_threads(20, 38, 2, 10_000_000), 20);
        assert_eq!(property_threads(20, 7, 7, 100), 7);
        assert_eq!(property_threads(20, 0, 0, 0), 1);
    }
}
