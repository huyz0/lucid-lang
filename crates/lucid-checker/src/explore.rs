//! Exhaustive breadth-first exploration of the state graph, with the checks
//! that can be decided on the way: invariants, runtime errors, deadlock,
//! `possible`, then `always possible`, `conserved` and event patterns on the
//! finished graph.

use crate::eval::{self, as_bool, eval, Env, EvalError};
use crate::exec::{successors, Outcome};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use crate::value::Value;
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::Arc;

pub type State = Arc<[Value]>;

/// The unit number of the stutter step added to states with no successor.
pub const STUTTER: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub to: u32,
    pub unit: u32,
    /// Index into [`Graph::events`].
    pub ev: u32,
}

/// The reachable state graph.
pub struct Graph {
    pub states: Vec<State>,
    pub index: FxHashMap<State, u32>,
    pub depth: Vec<u32>,
    /// How each state was first reached: previous state, unit, events.
    pub parent: Vec<(u32, u32, u32)>,
    /// `edges[edge_start[i]..edge_start[i + 1]]` leave state `i`.
    pub edge_start: Vec<u32>,
    pub edges: Vec<Edge>,
    /// The events of each kind of step, and whether it was a progress step.
    pub events: Vec<(Vec<Event>, bool)>,
    event_index: FxHashMap<(Vec<Event>, bool), u32>,
    pub init: Vec<u32>,
    /// Whether a state's successors were explored (not cut by a bound).
    pub expanded: Vec<bool>,
}

impl Graph {
    pub fn out(&self, s: u32) -> &[Edge] {
        let i = s as usize;
        if i + 1 >= self.edge_start.len() {
            return &[];
        }
        &self.edges[self.edge_start[i] as usize..self.edge_start[i + 1] as usize]
    }

    fn intern_events(&mut self, ev: Vec<Event>, progress: bool) -> u32 {
        let key = (ev, progress);
        if let Some(&i) = self.event_index.get(&key) {
            return i;
        }
        let i = self.events.len() as u32;
        self.events.push(key.clone());
        self.event_index.insert(key, i);
        i
    }

    /// The path from an initial state to `s`: states and the edges between.
    pub fn path_to(&self, s: u32) -> Vec<(u32, Option<(u32, u32)>)> {
        let mut out = Vec::new();
        let mut cur = s;
        loop {
            let (p, u, ev) = self.parent[cur as usize];
            if p == u32::MAX {
                out.push((cur, None));
                break;
            }
            out.push((cur, Some((u, ev))));
            cur = p;
        }
        out.reverse();
        out
    }
}

/// A step of a counterexample or witness.
#[derive(Clone, Debug)]
pub struct TraceStep {
    /// The unit that took the step (`None` for the initial state).
    pub unit: Option<u32>,
    pub events: Vec<Event>,
    pub state: State,
}

#[derive(Clone, Debug)]
pub struct Trace {
    pub steps: Vec<TraceStep>,
    /// For a lasso: the step the cycle returns to.
    pub loop_start: Option<usize>,
    /// What went wrong at the end, e.g. a runtime error message.
    pub failure: Option<String>,
}

impl Trace {
    pub fn from_path(g: &Graph, path: &[(u32, Option<(u32, u32)>)]) -> Trace {
        Trace {
            steps: path
                .iter()
                .map(|(s, e)| TraceStep {
                    unit: e.map(|(u, _)| u),
                    events: e
                        .map(|(_, ev)| g.events[ev as usize].0.clone())
                        .unwrap_or_default(),
                    state: g.states[*s as usize].clone(),
                })
                .collect(),
            loop_start: None,
            failure: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Verdict {
    Holds,
    /// Holds, shown by a run that reaches it (`possible`, scenarios).
    Witnessed(Trace),
    Fails(Trace),
    /// Could not be decided (with why).
    Unknown(String),
}

/// The result of one property.
#[derive(Clone, Debug)]
pub struct PropResult {
    pub name: String,
    /// The `for each` values of the instance that failed, if any.
    pub binding: String,
    pub verdict: Verdict,
}

/// Why a check did not cover the whole state space.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub depth: bool,
    pub constraint: bool,
    pub int_bound: bool,
    pub max_states: bool,
}

impl Limits {
    pub fn any(&self) -> bool {
        self.depth || self.constraint || self.int_bound || self.max_states
    }
}

pub struct Exploration {
    pub graph: Graph,
    pub limits: Limits,
    /// First runtime error: path to the state, the unit, and the error.
    pub runtime_error: Option<(u32, u32, EvalError)>,
    /// First deadlock.
    pub deadlock: Option<u32>,
    /// Steps taken per unit.
    pub fired: Vec<u64>,
    pub max_depth: u32,
}

/// A model error found while computing initial states.
#[derive(Clone, Debug)]
pub struct InitError(pub EvalError);

/// Every initial state.
pub fn initial_states(m: &Model) -> Result<Vec<Vec<Value>>, InitError> {
    let mut choices: Vec<Vec<Value>> = Vec::with_capacity(m.slots.len());
    for slot in &m.slots {
        let vals = match &slot.init {
            SlotInit::Fixed(v) => vec![v.clone()],
            SlotInit::Var(init, me) => {
                let env = Env {
                    me: *me,
                    ..Env::new(m, &[])
                };
                let mut frame = Vec::new();
                let raw = match init {
                    Init::Value(e) => vec![eval(&env, e, &mut frame).map_err(InitError)?],
                    Init::Any => slot.ty.values().map_err(|e| {
                        InitError(EvalError::new(
                            Default::default(),
                            format!("`{}` = any: its type {e}", slot.name),
                        ))
                    })?,
                    Init::AnyOf(e) => {
                        let v = eval(&env, e, &mut frame).map_err(InitError)?;
                        eval::elements(&env, &v, e.span).map_err(InitError)?
                    }
                };
                let key = |a: u32, c: u32| {
                    m.actors[a as usize]
                        .keys
                        .as_ref()
                        .map(|k| k[c as usize].clone())
                };
                let mut out = Vec::with_capacity(raw.len());
                for v in raw {
                    let v = slot.ty.coerce(v, &key);
                    if slot.ty.check(&v, m.settings.int_bound).is_err() {
                        let span = match init {
                            Init::Value(e) | Init::AnyOf(e) => e.span,
                            Init::Any => Default::default(),
                        };
                        return Err(InitError(EvalError::new(
                            span,
                            format!(
                                "the initial value of `{}` is {}, outside its type {}",
                                slot.name,
                                m.show(&v),
                                slot.ty.show(m)
                            ),
                        )));
                    }
                    out.push(v);
                }
                out
            }
        };
        choices.push(vals);
    }
    let total: u128 = choices.iter().map(|c| c.len() as u128).product();
    if total > m.settings.max_states as u128 {
        return Err(InitError(EvalError::new(
            Default::default(),
            format!(
                "there are {total} initial states, more than the limit of {}",
                m.settings.max_states
            ),
        )));
    }
    let mut out = Vec::new();
    let mut idx = vec![0usize; choices.len()];
    if choices.iter().any(|c| c.is_empty()) {
        return Ok(out);
    }
    loop {
        let s: Vec<Value> = idx
            .iter()
            .enumerate()
            .map(|(i, &j)| choices[i][j].clone())
            .collect();
        let mut ok = true;
        for a in &m.assumes {
            let env = Env::new(m, &s);
            let mut frame = Vec::new();
            let v = eval(&env, a, &mut frame).map_err(InitError)?;
            if !as_bool(&env, &v, a.span).map_err(InitError)? {
                ok = false;
                break;
            }
        }
        if ok {
            out.push(s);
        }
        // Next combination.
        let mut k = choices.len();
        loop {
            if k == 0 {
                return Ok(out);
            }
            k -= 1;
            idx[k] += 1;
            if idx[k] < choices[k].len() {
                break;
            }
            idx[k] = 0;
        }
    }
}

/// Whether a state with no successors is a legitimate end.
pub fn legit_end(m: &Model, s: &[Value]) -> bool {
    if let Some(d) = &m.done_when {
        let env = Env::new(m, s);
        let mut frame = Vec::new();
        if let Ok(Value::Bool(true)) = eval(&env, d, &mut frame) {
            return true;
        }
    }
    m.has_processes
        && m.actors.iter().enumerate().all(|(a, actor)| {
            actor.process.is_none() || (0..actor.copies).all(|c| eval::copy_done(m, s, a as u32, c))
        })
}

/// Evaluates a condition after a step (or in an initial state when `prev` is
/// the state itself and there are no events).
pub fn holds(
    m: &Model,
    e: &E,
    frame: usize,
    prev: &[Value],
    state: &[Value],
    events: &[Event],
    progress: bool,
) -> Result<bool, EvalError> {
    let env = Env {
        m,
        state,
        prev,
        me: None,
        events,
        progress,
        depth: Cell::new(0),
    };
    let mut f = vec![Value::None; frame];
    let v = eval(&env, e, &mut f)?;
    as_bool(&env, &v, e.span)
}

/// Whether an expression looks at the step (`was`, `last step is`), so it
/// must be checked on every edge, not only on new states.
pub fn step_sensitive(e: &E) -> bool {
    fn go(e: &E) -> bool {
        match &e.k {
            K::Was(_) | K::LastStep(_) => true,
            K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me | K::Enabled(_) => false,
            K::Field(a, _)
            | K::Neg(a)
            | K::Not(a)
            | K::IsAt(a, _)
            | K::IsDone(a)
            | K::Expired(a)
            | K::ActorIndex(_, a) => go(a),
            K::Index(a, b) | K::Binary(_, a, b) => go(a) || go(b),
            K::Cond(a, b, c) => go(a) || go(b) || go(c),
            K::Call(_, xs) | K::Builtin(_, xs) | K::Tuple(xs) | K::List(xs) | K::Set(xs) => {
                xs.iter().any(go)
            }
            K::Variant(_, xs) => xs.iter().any(|(x, _)| go(x)),
            K::Record(xs) => xs.iter().any(|(_, x, _)| go(x)),
            K::MapLit(kvs) => kvs.iter().any(|(k, v)| go(k) || go(v)),
            K::Comprehension {
                element,
                value,
                domain,
                filter,
                ..
            } => {
                go(element)
                    || value.as_deref().is_some_and(go)
                    || go(domain)
                    || filter.as_deref().is_some_and(go)
            }
            K::Quant {
                domain,
                filter,
                body,
                ..
            } => go(domain) || filter.as_deref().is_some_and(go) || go(body),
        }
    }
    go(e)
}

/// Whether an expression reads no state at all (so it can be computed once).
/// Field access is allowed: on an actor copy it fails without a state, and
/// the caller then keeps the expression as it is.
pub fn state_free(e: &E) -> bool {
    fn go(e: &E) -> bool {
        match &e.k {
            K::Global(_)
            | K::Own { .. }
            | K::Me
            | K::Was(_)
            | K::LastStep(_)
            | K::Enabled(_)
            | K::IsAt(..)
            | K::IsDone(_)
            | K::Expired(_) => false,
            K::Lit(_) | K::Local(_) => true,
            K::Field(a, _) | K::Neg(a) | K::Not(a) | K::ActorIndex(_, a) => go(a),
            K::Index(a, b) | K::Binary(_, a, b) => go(a) && go(b),
            K::Cond(a, b, c) => go(a) && go(b) && go(c),
            K::Call(_, xs) | K::Builtin(_, xs) | K::Tuple(xs) | K::List(xs) | K::Set(xs) => {
                xs.iter().all(go)
            }
            K::Variant(_, xs) => xs.iter().all(|(x, _)| go(x)),
            K::Record(xs) => xs.iter().all(|(_, x, _)| go(x)),
            K::MapLit(kvs) => kvs.iter().all(|(k, v)| go(k) && go(v)),
            K::Comprehension {
                element,
                value,
                domain,
                filter,
                ..
            } => {
                go(element)
                    && value.as_deref().is_none_or(go)
                    && go(domain)
                    && filter.as_deref().is_none_or(go)
            }
            K::Quant {
                domain,
                filter,
                body,
                ..
            } => go(domain) && filter.as_deref().is_none_or(go) && go(body),
        }
    }
    go(e)
}

/// One state-level check run during exploration.
struct Watch {
    prop: usize,
    inst: usize,
    cond: E,
    frame: usize,
    possible: bool,
    on_edges: bool,
    done: bool,
}

/// Explores the model and decides the properties that need only reachability.
/// Returns the exploration and one result slot per property (filled for the
/// properties decided here).
pub fn explore(m: &Model, init: Vec<Vec<Value>>) -> (Exploration, Vec<Vec<Early>>) {
    let mut results: Vec<Vec<Early>> = m
        .properties
        .iter()
        .map(|p| vec![None; p.instances.len()])
        .collect();
    let mut watches = Vec::new();
    for (pi, p) in m.properties.iter().enumerate() {
        for (ii, inst) in p.instances.iter().enumerate() {
            match &inst.check {
                Check::Invariant(c) => watches.push(Watch {
                    prop: pi,
                    inst: ii,
                    cond: c.clone(),
                    frame: inst.frame,
                    possible: false,
                    on_edges: step_sensitive(c),
                    done: false,
                }),
                Check::Possible(c) => watches.push(Watch {
                    prop: pi,
                    inst: ii,
                    cond: c.clone(),
                    frame: inst.frame,
                    possible: true,
                    on_edges: step_sensitive(c),
                    done: false,
                }),
                _ => {}
            }
        }
    }
    let mut g = Graph {
        states: Vec::new(),
        index: FxHashMap::default(),
        depth: Vec::new(),
        parent: Vec::new(),
        edge_start: Vec::new(),
        edges: Vec::new(),
        events: Vec::new(),
        event_index: FxHashMap::default(),
        init: Vec::new(),
        expanded: Vec::new(),
    };
    let empty = g.intern_events(vec![], false);
    let ended = g.intern_events(vec![], true);
    let mut ex_limits = Limits::default();
    let mut runtime_error: Option<(u32, u32, EvalError)> = None;
    let mut deadlock = None;
    let mut fired = vec![0u64; m.units.len()];

    let check = |g: &Graph,
                 watches: &mut Vec<Watch>,
                 results: &mut Vec<Vec<Option<(Verdict, String)>>>,
                 from: Option<(u32, u32, u32)>,
                 to: u32,
                 is_new: bool| {
        let state = &g.states[to as usize];
        let (prev, events, progress) = match from {
            Some((p, _, ev)) => {
                let (e, pr) = &g.events[ev as usize];
                (&g.states[p as usize], e.as_slice(), *pr)
            }
            None => (state, &[][..], false),
        };
        for w in watches.iter_mut() {
            if w.done || (!is_new && !w.on_edges) {
                continue;
            }
            let r = holds(m, &w.cond, w.frame, prev, state, events, progress);
            let trace = || {
                let mut path = match from {
                    Some((p, _, _)) => g.path_to(p),
                    None => vec![],
                };
                path.push((to, from.map(|(_, u, ev)| (u, ev))));
                Trace::from_path(g, &path)
            };
            match (r, w.possible) {
                (Ok(true), true) => {
                    w.done = true;
                    results[w.prop][w.inst] = Some((Verdict::Witnessed(trace()), String::new()));
                }
                (Ok(false), false) => {
                    w.done = true;
                    results[w.prop][w.inst] = Some((Verdict::Fails(trace()), String::new()));
                }
                (Err(e), _) => {
                    w.done = true;
                    let mut t = trace();
                    t.failure = Some(e.message.clone());
                    results[w.prop][w.inst] = Some((Verdict::Fails(t), String::new()));
                }
                _ => {}
            }
        }
    };

    for s in init {
        let st: State = s.into();
        if g.index.contains_key(&st) {
            continue;
        }
        let id = g.states.len() as u32;
        g.index.insert(st.clone(), id);
        g.states.push(st);
        g.depth.push(0);
        g.parent.push((u32::MAX, 0, empty));
        g.init.push(id);
        check(&g, &mut watches, &mut results, None, id, true);
    }

    let mut i = 0usize;
    let mut max_depth = 0;
    while i < g.states.len() {
        g.edge_start.push(g.edges.len() as u32);
        let s = g.states[i].clone();
        let d = g.depth[i];
        max_depth = max_depth.max(d);
        let mut expand = true;
        if m.settings.max_depth.is_some_and(|md| d as usize >= md) {
            expand = false;
            ex_limits.depth = true;
        }
        if expand {
            if let Some(c) = &m.settings.constraint {
                if !matches!(holds(m, c, 64, &s, &s, &[], false), Ok(true)) {
                    expand = false;
                    ex_limits.constraint = true;
                }
            }
        }
        if g.states.len() >= m.settings.max_states {
            expand = false;
            ex_limits.max_states = true;
        }
        g.expanded.push(expand);
        if !expand {
            i += 1;
            continue;
        }
        let mut any_error = false;
        let start = g.edges.len();
        for (u, count) in fired.iter_mut().enumerate() {
            for o in successors(m, &s, u) {
                match o {
                    Outcome::Next {
                        state,
                        events,
                        progress,
                    } => {
                        *count += 1;
                        let ev = g.intern_events(events, progress);
                        let st: State = state.into();
                        let (to, is_new) = match g.index.get(&st) {
                            Some(&t) => (t, false),
                            None => {
                                let t = g.states.len() as u32;
                                g.index.insert(st.clone(), t);
                                g.states.push(st);
                                g.depth.push(d + 1);
                                g.parent.push((i as u32, u as u32, ev));
                                (t, true)
                            }
                        };
                        let e = Edge {
                            to,
                            unit: u as u32,
                            ev,
                        };
                        if !g.edges[start..].contains(&e) {
                            g.edges.push(e);
                            check(
                                &g,
                                &mut watches,
                                &mut results,
                                Some((i as u32, u as u32, ev)),
                                to,
                                is_new,
                            );
                        }
                    }
                    Outcome::Error(e) => {
                        any_error = true;
                        if runtime_error.is_none() {
                            runtime_error = Some((i as u32, u as u32, e));
                        }
                    }
                    Outcome::IntBound => ex_limits.int_bound = true,
                }
            }
        }
        if g.edges.len() == start {
            // Nothing can happen: the run stays here forever.
            // A run that has ended is not a livelock, so staying put counts
            // as progress (only `(progress)` checks look at this flag).
            g.edges.push(Edge {
                to: i as u32,
                unit: STUTTER,
                ev: ended,
            });
            if m.settings.deadlock && deadlock.is_none() && !any_error && !legit_end(m, &s) {
                deadlock = Some(i as u32);
            }
        }
        i += 1;
    }
    g.edge_start.push(g.edges.len() as u32);
    (
        Exploration {
            graph: g,
            limits: ex_limits,
            runtime_error,
            deadlock,
            fired,
            max_depth,
        },
        results,
    )
}

/// `always possible P`: from every explored state some path reaches P.
pub fn always_possible(m: &Model, ex: &Exploration, cond: &E, frame: usize) -> Verdict {
    let g = &ex.graph;
    let n = g.states.len();
    let mut good = vec![false; n];
    let mut queue = VecDeque::new();
    for (s, st) in g.states.iter().enumerate() {
        let ok = match holds(m, cond, frame, st, st, &[], false) {
            Ok(b) => b,
            Err(e) => {
                let mut t = Trace::from_path(g, &g.path_to(s as u32));
                t.failure = Some(e.message);
                return Verdict::Fails(t);
            }
        };
        // States whose successors were not explored might still reach P.
        if ok || !g.expanded[s] {
            good[s] = true;
            queue.push_back(s as u32);
        }
    }
    // Reverse edges.
    let mut rstart = vec![0u32; n + 1];
    for e in &g.edges {
        rstart[e.to as usize + 1] += 1;
    }
    for i in 0..n {
        rstart[i + 1] += rstart[i];
    }
    let mut fill = rstart.clone();
    let mut rev = vec![0u32; g.edges.len()];
    for s in 0..n {
        for e in g.out(s as u32) {
            rev[fill[e.to as usize] as usize] = s as u32;
            fill[e.to as usize] += 1;
        }
    }
    while let Some(t) = queue.pop_front() {
        for &p in &rev[rstart[t as usize] as usize..rstart[t as usize + 1] as usize] {
            if !good[p as usize] {
                good[p as usize] = true;
                queue.push_back(p);
            }
        }
    }
    // States are numbered in breadth-first order, so the first bad one is
    // among the closest to the start.
    match (0..n).find(|&s| !good[s]) {
        None => Verdict::Holds,
        Some(s) => {
            let mut t = Trace::from_path(g, &g.path_to(s as u32));
            t.failure = Some("from here, the condition can never become true again".into());
            Verdict::Fails(t)
        }
    }
}

/// `conserved e`: no step changes the value.
pub fn conserved(m: &Model, ex: &Exploration, e: &E, frame: usize) -> Verdict {
    let g = &ex.graph;
    let value = |s: &[Value]| -> Result<Value, EvalError> {
        let env = Env::new(m, s);
        let mut f = vec![Value::None; frame];
        eval(&env, e, &mut f)
    };
    let mut cache: Vec<Option<Value>> = vec![None; g.states.len()];
    for s in 0..g.states.len() {
        for edge in g.out(s as u32) {
            if edge.unit == STUTTER {
                continue;
            }
            for x in [s, edge.to as usize] {
                if cache[x].is_none() {
                    match value(&g.states[x]) {
                        Ok(v) => cache[x] = Some(v),
                        Err(err) => {
                            let mut t = Trace::from_path(g, &g.path_to(x as u32));
                            t.failure = Some(err.message);
                            return Verdict::Fails(t);
                        }
                    }
                }
            }
            if cache[s] != cache[edge.to as usize] {
                let mut path = g.path_to(s as u32);
                path.push((edge.to, Some((edge.unit, edge.ev))));
                let mut t = Trace::from_path(g, &path);
                t.failure = Some(format!(
                    "this step changes the value from {} to {}",
                    m.show(cache[s].as_ref().expect("cached")),
                    m.show(cache[edge.to as usize].as_ref().expect("cached"))
                ));
                return Verdict::Fails(t);
            }
        }
    }
    Verdict::Holds
}

/// A verdict settled during exploration, with its explanation, per instance.
type Early = Option<(Verdict, String)>;

/// Whether one step (its events and the state after it) matches an event.
#[allow(clippy::too_many_arguments)]
fn step_matches(
    m: &Model,
    pat: &EventPat,
    frame: &mut Vec<Value>,
    prev: &[Value],
    state: &[Value],
    events: &[Event],
    progress: bool,
) -> Result<bool, EvalError> {
    let env = Env {
        m,
        state,
        prev,
        me: None,
        events,
        progress,
        depth: Cell::new(0),
    };
    match pat {
        EventPat::State(c) => {
            let v = eval(&env, c, frame)?;
            as_bool(&env, &v, c.span)
        }
        // `any progress step` is only used by `last step is`, never in patterns.
        _ => {
            for ev in events {
                if eval::match_event(&env, pat, ev, frame)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

/// Advances the set of matched prefixes of a pattern by one step.
#[allow(clippy::too_many_arguments)]
fn advance(
    m: &Model,
    p: &Pattern,
    mask: u64,
    prev: &[Value],
    state: &[Value],
    events: &[Event],
    progress: bool,
) -> Result<u64, EvalError> {
    let n = p.events.len();
    let full = 1u64 << (n - 1);
    if mask & full != 0 {
        return Ok(mask);
    }
    let mut frame = vec![Value::None; p.frame.max(1)];
    let mut out = 0u64;
    for (i, event) in p.events.iter().enumerate() {
        let prior = i == 0 || mask & (1 << (i - 1)) != 0;
        if prior && step_matches(m, event, &mut frame, prev, state, events, progress)? {
            out |= 1 << i;
        }
    }
    for (i, link) in p.links.iter().enumerate() {
        if mask & (1 << i) == 0 {
            continue;
        }
        let keep = match link {
            Link::Then => true,
            Link::Immediately => false,
            Link::Without(w) => !step_matches(m, w, &mut frame, prev, state, events, progress)?,
        };
        if keep {
            out |= 1 << i;
        }
    }
    Ok(out)
}

/// Searches for the shortest run containing the pattern.
pub fn find_pattern(m: &Model, ex: &Exploration, p: &Pattern) -> Result<Option<Trace>, EvalError> {
    let g = &ex.graph;
    // A pattern has 1 to 63 events (checked when compiling).
    let full = 1u64 << (p.events.len() - 1);
    let mut seen: FxHashMap<(u32, u64), u32> = FxHashMap::default();
    // (state, matched-events mask, how many steps in, parent node and edge)
    type Node = (u32, u64, u32, Option<(u32, u32)>);
    let mut nodes: Vec<Node> = Vec::new();
    let mut queue = VecDeque::new();
    for &s in &g.init {
        let st = &g.states[s as usize];
        let mask = advance(m, p, 0, st, st, &[], false)?;
        if seen.contains_key(&(s, mask)) {
            continue;
        }
        let id = nodes.len() as u32;
        seen.insert((s, mask), id);
        nodes.push((s, mask, u32::MAX, None));
        queue.push_back(id);
    }
    while let Some(id) = queue.pop_front() {
        let (s, mask, _, _) = nodes[id as usize];
        if mask & full != 0 {
            let mut path = Vec::new();
            let mut cur = id;
            loop {
                let (st, _, parent, edge) = nodes[cur as usize];
                path.push((st, edge));
                if parent == u32::MAX {
                    break;
                }
                cur = parent;
            }
            path.reverse();
            return Ok(Some(Trace::from_path(g, &path)));
        }
        for e in g.out(s) {
            if e.unit == STUTTER {
                continue;
            }
            let (events, progress) = &g.events[e.ev as usize];
            let next = advance(
                m,
                p,
                mask,
                &g.states[s as usize],
                &g.states[e.to as usize],
                events,
                *progress,
            )?;
            if seen.contains_key(&(e.to, next)) {
                continue;
            }
            let nid = nodes.len() as u32;
            seen.insert((e.to, next), nid);
            nodes.push((e.to, next, id, Some((e.unit, e.ev))));
            queue.push_back(nid);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucid_core::ast::{BinaryOp, QuantKind};
    use lucid_core::Span;

    fn e(k: K) -> E {
        E::new(k, Span::default())
    }
    fn lit() -> E {
        e(K::Lit(Value::Bool(true)))
    }
    fn was() -> E {
        e(K::Was(Box::new(lit())))
    }
    fn b(x: E) -> Box<E> {
        Box::new(x)
    }

    /// Each form is step-sensitive exactly when one of its parts is, wherever
    /// that part sits.
    #[test]
    fn step_sensitive_looks_into_every_part() {
        assert!(!step_sensitive(&lit()));
        assert!(step_sensitive(&was()));
        for (x, y) in [(was(), lit()), (lit(), was())] {
            assert!(step_sensitive(&e(K::Binary(
                BinaryOp::And,
                b(x.clone()),
                b(y.clone())
            ))));
            assert!(step_sensitive(&e(K::Index(b(x.clone()), b(y.clone())))));
            assert!(step_sensitive(&e(K::MapLit(vec![(x.clone(), y.clone())]))));
        }
        assert!(!step_sensitive(&e(K::Binary(
            BinaryOp::And,
            b(lit()),
            b(lit())
        ))));
        for c in [
            e(K::Cond(b(was()), b(lit()), b(lit()))),
            e(K::Cond(b(lit()), b(was()), b(lit()))),
            e(K::Cond(b(lit()), b(lit()), b(was()))),
        ] {
            assert!(step_sensitive(&c));
        }
        assert!(!step_sensitive(&e(K::Cond(b(lit()), b(lit()), b(lit())))));
        let comp = |el: E, value: Option<E>, domain: E, filter: Option<E>| {
            e(K::Comprehension {
                kind: Comp::Set,
                element: b(el),
                value: value.map(b),
                binds: vec![],
                domain: b(domain),
                filter: filter.map(b),
            })
        };
        assert!(step_sensitive(&comp(was(), None, lit(), None)));
        assert!(step_sensitive(&comp(lit(), Some(was()), lit(), None)));
        assert!(step_sensitive(&comp(lit(), None, was(), None)));
        assert!(step_sensitive(&comp(lit(), None, lit(), Some(was()))));
        assert!(!step_sensitive(&comp(
            lit(),
            Some(lit()),
            lit(),
            Some(lit())
        )));
        let quant = |domain: E, filter: Option<E>, body: E| {
            e(K::Quant {
                kind: QuantKind::All,
                binds: vec![],
                domain: b(domain),
                filter: filter.map(b),
                body: b(body),
            })
        };
        assert!(step_sensitive(&quant(was(), None, lit())));
        assert!(step_sensitive(&quant(lit(), Some(was()), lit())));
        assert!(step_sensitive(&quant(lit(), None, was())));
        assert!(!step_sensitive(&quant(lit(), Some(lit()), lit())));
    }
}
