//! Exhaustive breadth-first exploration of the state graph, with the checks
//! that can be decided on the way: invariants, runtime errors, deadlock,
//! `possible`, then `always possible`, `conserved` and event patterns on the
//! finished graph.

use crate::eval::{self, as_bool, eval, Env, EvalError};
use crate::exec::{successors, Outcome};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use crate::store::StateStore;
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
    /// Every reachable state, encoded; [`Graph::state`] decodes one.
    pub states: StateStore,
    pub depth: Vec<u32>,
    /// How each state was first reached: previous state, unit, events.
    pub parent: Vec<(u32, u32, u32)>,
    /// `edges[edge_start[i]..edge_start[i + 1]]` leave state `i`.
    pub edge_start: Vec<u32>,
    pub edges: Vec<Edge>,
    /// The events of each kind of step, and whether it was a progress step.
    pub events: Vec<(Vec<Event>, bool)>,
    /// Kinds of step by hash.
    event_index: FxHashMap<u64, Vec<u32>>,
    pub init: Vec<u32>,
    /// Whether a state's successors were explored (not cut by a bound).
    pub expanded: Vec<bool>,
}

impl Graph {
    /// State `i`, decoded.
    pub fn state(&self, i: u32) -> State {
        self.states.get(i)
    }

    /// Memory held by the graph, in bytes (for statistics).
    pub fn memory(&self) -> usize {
        self.states.memory()
            + self.depth.capacity() * 4
            + self.parent.capacity() * 12
            + self.edge_start.capacity() * 4
            + self.edges.capacity() * std::mem::size_of::<Edge>()
            + self.expanded.capacity()
    }

    pub fn out(&self, s: u32) -> &[Edge] {
        let i = s as usize;
        // A state still being expanded has no end yet, so no edges to show.
        match self.edge_start.get(i + 1) {
            Some(&end) => &self.edges[self.edge_start[i] as usize..end as usize],
            None => &[],
        }
    }

    /// The number of a kind of step (its events and whether it is a
    /// progress step), adding it if new.
    fn intern_events(&mut self, ev: &[Event], progress: bool) -> u32 {
        let h = events_hash(ev, progress);
        if let Some(ids) = self.event_index.get(&h) {
            for &i in ids {
                let (e, p) = &self.events[i as usize];
                if *p == progress && e.as_slice() == ev {
                    return i;
                }
            }
        }
        let i = self.events.len() as u32;
        self.events.push((ev.to_vec(), progress));
        self.event_index.entry(h).or_default().push(i);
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

fn events_hash(ev: &[Event], progress: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = crate::fxhash::FxHasher::default();
    ev.hash(&mut h);
    progress.hash(&mut h);
    h.finish()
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
                    state: g.state(*s),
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
    /// Stopped by a time limit.
    pub time: bool,
}

impl Limits {
    pub fn any(&self) -> bool {
        self.depth || self.constraint || self.int_bound || self.max_states || self.time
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
    /// Threads the later checks may use (from [`Options::workers`]).
    pub workers: usize,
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

/// How to run an exploration. The default uses one thread and never stops
/// early, which is what the browser needs.
#[derive(Clone, Default)]
pub struct Options {
    /// Threads that compute successors and check properties (1 or less: the
    /// calling thread only). Results do not depend on the number.
    pub workers: usize,
    /// Called after each batch of states with the numbers so far.
    pub progress: Option<Arc<dyn Fn(&Progress) + Send + Sync>>,
    /// Asked after each batch; `true` stops the exploration (a time limit).
    pub stop: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field("workers", &self.workers)
            .finish_non_exhaustive()
    }
}

impl Options {
    /// One worker per available core (one where threads are not available).
    pub fn all_cores() -> Options {
        Options {
            workers: std::thread::available_parallelism().map_or(1, |n| n.get()),
            ..Options::default()
        }
    }
}

/// How far an exploration has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// States found so far.
    pub states: usize,
    /// States found but not yet expanded.
    pub queue: usize,
    /// Steps between states found so far.
    pub edges: usize,
    /// Depth of the state being expanded.
    pub depth: u32,
    /// Memory held by the stored states, in bytes.
    pub memory: usize,
}

/// Runs `f` on `0..n` on up to `workers` threads, `chunk` items at a time,
/// and returns the results in order.
pub fn par_map<T: Send>(
    workers: usize,
    n: usize,
    chunk: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let chunk = chunk.max(1);
    let threads = workers.min(n.div_ceil(chunk));
    if threads <= 1 {
        return (0..n).map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let c = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let start = c * chunk;
                        if start >= n {
                            return mine;
                        }
                        mine.push((c, (start..(start + chunk).min(n)).map(&f).collect()));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a worker thread panicked"))
            .collect()
    });
    parts.sort_unstable_by_key(|(c, _)| *c);
    parts.into_iter().flat_map(|(_, v)| v).collect()
}

/// Whether a state's successors are explored, and if not, why.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expand {
    Yes,
    Depth,
    Constraint,
}

/// A successor found by a worker, encoded.
struct Succ {
    unit: u32,
    /// Its bytes are `Expansion::bytes[start..end]`.
    start: usize,
    end: usize,
    hash: u64,
    events: Vec<Event>,
    progress: bool,
    /// What the watches that look at steps found on this step.
    hits: Vec<(usize, Hit)>,
}

/// What a worker found about one state of the queue.
struct Expansion {
    expand: Expand,
    succs: Vec<Succ>,
    bytes: Vec<u8>,
    /// The first runtime error, with the unit that hit it.
    error: Option<(u32, EvalError)>,
    int_bound: bool,
    /// No successors and the state is a legitimate end (`done when`, every
    /// process finished).
    legit_end: bool,
}

/// What a watch found at a state or step: it triggered (an invariant
/// failed or a `possible` was witnessed) or could not be evaluated.
enum Hit {
    Triggered,
    Error(String),
}

/// Evaluates watch `w` after a step (or in an initial state).
#[allow(clippy::too_many_arguments)]
fn watch_hit(
    m: &Model,
    w: &Watch,
    prev: &[Value],
    state: &[Value],
    events: &[Event],
    progress: bool,
) -> Option<Hit> {
    match (
        holds(m, &w.cond, w.frame, prev, state, events, progress),
        w.possible,
    ) {
        (Ok(true), true) | (Ok(false), false) => Some(Hit::Triggered),
        (Err(e), _) => Some(Hit::Error(e.message)),
        _ => None,
    }
}

/// Computes the successors of a state (on a worker thread). Watches that
/// look at the step (`was`, `last step is`) are evaluated here, on every
/// step, while its states are at hand; `step_watches` lists them.
fn expand_state(
    m: &Model,
    s: &[Value],
    depth: u32,
    watches: &[Watch],
    step_watches: &[usize],
) -> Expansion {
    let mut x = Expansion {
        expand: Expand::Yes,
        succs: vec![],
        bytes: vec![],
        error: None,
        int_bound: false,
        legit_end: false,
    };
    if m.settings.max_depth.is_some_and(|md| depth as usize >= md) {
        x.expand = Expand::Depth;
        return x;
    }
    if let Some(c) = &m.settings.constraint {
        if !matches!(holds(m, c, 64, s, s, &[], false), Ok(true)) {
            x.expand = Expand::Constraint;
            return x;
        }
    }
    for u in 0..m.units.len() {
        for o in successors(m, s, u) {
            match o {
                Outcome::Next {
                    state,
                    events,
                    progress,
                } => {
                    let start = x.bytes.len();
                    crate::store::encode(&state, &mut x.bytes);
                    let end = x.bytes.len();
                    let hits = step_watches
                        .iter()
                        .filter_map(|&w| {
                            watch_hit(m, &watches[w], s, &state, &events, progress).map(|h| (w, h))
                        })
                        .collect();
                    x.succs.push(Succ {
                        unit: u as u32,
                        start,
                        end,
                        hash: crate::store::hash(&x.bytes[start..end]),
                        events,
                        progress,
                        hits,
                    });
                }
                Outcome::Error(e) => {
                    if x.error.is_none() {
                        x.error = Some((u as u32, e));
                    }
                }
                Outcome::IntBound => x.int_bound = true,
            }
        }
    }
    if x.succs.is_empty() && x.error.is_none() && m.settings.deadlock {
        x.legit_end = legit_end(m, s);
    }
    x
}

/// A place where watches look: a new state, or a step.
struct Job {
    /// The step that led here: from, unit, events (none for an initial state).
    from: Option<(u32, u32, u32)>,
    to: u32,
    is_new: bool,
    /// Hits of the step watches, found by the worker.
    hits: Vec<(usize, Hit)>,
}

/// Evaluates the watches that look only at states on the new states among
/// the jobs (on worker threads; every watch on initial states), then
/// settles each watch at its first hit in job order, as a sequential search
/// would.
fn run_watches(
    m: &Model,
    g: &Graph,
    workers: usize,
    watches: &mut [Watch],
    results: &mut [Vec<Early>],
    jobs: Vec<Job>,
) {
    let ws: &[Watch] = watches;
    let state_watches: Vec<usize> = (0..ws.len())
        .filter(|&w| !ws[w].done && !ws[w].on_edges)
        .collect();
    let all: Vec<usize> = (0..ws.len()).filter(|&w| !ws[w].done).collect();
    let found: Vec<Vec<(usize, Hit)>> = par_map(workers, jobs.len(), 128, |j| {
        let job = &jobs[j];
        let list = match job.from {
            None => &all,
            Some(_) if job.is_new => &state_watches,
            Some(_) => return vec![],
        };
        if list.is_empty() {
            return vec![];
        }
        let st = g.state(job.to);
        list.iter()
            .filter_map(|&w| watch_hit(m, &ws[w], &st, &st, &[], false).map(|h| (w, h)))
            .collect()
    });
    for (job, more) in jobs.into_iter().zip(found) {
        for (w, hit) in job.hits.into_iter().chain(more) {
            let watch = &mut watches[w];
            if watch.done {
                continue;
            }
            watch.done = true;
            let mut path = match job.from {
                Some((p, _, _)) => g.path_to(p),
                None => vec![],
            };
            path.push((job.to, job.from.map(|(_, u, ev)| (u, ev))));
            let mut t = Trace::from_path(g, &path);
            let verdict = match hit {
                Hit::Triggered if watch.possible => Verdict::Witnessed(t),
                Hit::Triggered => Verdict::Fails(t),
                Hit::Error(msg) => {
                    t.failure = Some(msg);
                    Verdict::Fails(t)
                }
            };
            results[watch.prop][watch.inst] = Some((verdict, String::new()));
        }
    }
}

/// Explores the model and decides the properties that need only reachability.
/// Returns the exploration and one result slot per property (filled for the
/// properties decided here).
pub fn explore(m: &Model, init: Vec<Vec<Value>>) -> (Exploration, Vec<Vec<Early>>) {
    explore_with(m, init, &Options::default())
}

/// [`explore`] with options: threads, progress reports and a stop signal.
/// States are numbered, and properties decided, exactly as with one thread.
pub fn explore_with(
    m: &Model,
    init: Vec<Vec<Value>>,
    opts: &Options,
) -> (Exploration, Vec<Vec<Early>>) {
    let workers = opts.workers.max(1);
    let mut results: Vec<Vec<Early>> = m
        .properties
        .iter()
        .map(|p| vec![None; p.instances.len()])
        .collect();
    let mut watches = Vec::new();
    for (pi, p) in m.properties.iter().enumerate() {
        for (ii, inst) in p.instances.iter().enumerate() {
            let (cond, possible) = match &inst.check {
                Check::Invariant(c) => (c, false),
                Check::Possible(c) => (c, true),
                _ => continue,
            };
            watches.push(Watch {
                prop: pi,
                inst: ii,
                cond: cond.clone(),
                frame: inst.frame,
                possible,
                on_edges: step_sensitive(cond),
                done: false,
            });
        }
    }
    let mut g = Graph {
        states: StateStore::new(m.slots.len()),
        depth: Vec::new(),
        parent: Vec::new(),
        edge_start: Vec::new(),
        edges: Vec::new(),
        events: Vec::new(),
        event_index: FxHashMap::default(),
        init: Vec::new(),
        expanded: Vec::new(),
    };
    let empty = g.intern_events(&[], false);
    let ended = g.intern_events(&[], true);
    let mut ex_limits = Limits::default();
    let mut runtime_error: Option<(u32, u32, EvalError)> = None;
    let mut deadlock = None;
    let mut fired = vec![0u64; m.units.len()];

    let mut jobs = Vec::new();
    let mut buf = Vec::new();
    for s in init {
        buf.clear();
        crate::store::encode(&s, &mut buf);
        let (id, new) = g.states.insert(&buf, crate::store::hash(&buf));
        if !new {
            continue;
        }
        g.depth.push(0);
        g.parent.push((u32::MAX, 0, empty));
        g.init.push(id);
        jobs.push(Job {
            from: None,
            to: id,
            is_new: true,
            hits: vec![],
        });
    }
    run_watches(m, &g, workers, &mut watches, &mut results, jobs);

    let mut i = 0usize;
    let mut max_depth = 0;
    let mut stopped = false;
    while i < g.states.len() {
        if stopped {
            // Out of time: the rest stays unexpanded.
            g.edge_start.push(g.edges.len() as u32);
            g.expanded.push(false);
            i += 1;
            continue;
        }
        let batch_end = g.states.len().min(i + 4096 * workers);
        let step_watches: Vec<usize> = (0..watches.len())
            .filter(|&w| !watches[w].done && watches[w].on_edges)
            .collect();
        let watching = watches.iter().any(|w| !w.done);
        let (gr, ws) = (&g, &watches);
        let expansions = par_map(workers, batch_end - i, 32, |k| {
            let s = gr.state((i + k) as u32);
            expand_state(m, &s, gr.depth[i + k], ws, &step_watches)
        });
        let mut jobs = Vec::new();
        for x in expansions {
            g.edge_start.push(g.edges.len() as u32);
            let d = g.depth[i];
            max_depth = max_depth.max(d);
            let mut expand = true;
            match x.expand {
                Expand::Depth => {
                    expand = false;
                    ex_limits.depth = true;
                }
                Expand::Constraint => {
                    expand = false;
                    ex_limits.constraint = true;
                }
                Expand::Yes => {}
            }
            if expand && g.states.len() >= m.settings.max_states {
                expand = false;
                ex_limits.max_states = true;
            }
            g.expanded.push(expand);
            if !expand {
                i += 1;
                continue;
            }
            let start = g.edges.len();
            for sc in x.succs {
                let u = sc.unit as usize;
                fired[u] += 1;
                let ev = g.intern_events(&sc.events, sc.progress);
                let (to, is_new) = g.states.insert(&x.bytes[sc.start..sc.end], sc.hash);
                if is_new {
                    g.depth.push(d + 1);
                    g.parent.push((i as u32, u as u32, ev));
                }
                let e = Edge {
                    to,
                    unit: u as u32,
                    ev,
                };
                if !g.edges[start..].contains(&e) {
                    g.edges.push(e);
                    if watching && (is_new || !sc.hits.is_empty()) {
                        jobs.push(Job {
                            from: Some((i as u32, u as u32, ev)),
                            to,
                            is_new,
                            hits: sc.hits,
                        });
                    }
                }
            }
            let any_error = x.error.is_some();
            if let Some((u, e)) = x.error {
                if runtime_error.is_none() {
                    runtime_error = Some((i as u32, u, e));
                }
            }
            if x.int_bound {
                ex_limits.int_bound = true;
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
                if m.settings.deadlock && deadlock.is_none() && !any_error && !x.legit_end {
                    deadlock = Some(i as u32);
                }
            }
            i += 1;
        }
        if watching {
            run_watches(m, &g, workers, &mut watches, &mut results, jobs);
        }
        if let Some(p) = &opts.progress {
            p(&Progress {
                states: g.states.len(),
                queue: g.states.len() - i,
                edges: g.edges.len(),
                depth: g.depth[i - 1],
                memory: g.memory(),
            });
        }
        if i < g.states.len() && opts.stop.as_ref().is_some_and(|s| s()) {
            stopped = true;
            ex_limits.time = true;
        }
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
            workers,
        },
        results,
    )
}

/// `always possible P`: from every explored state some path reaches P.
/// `workers` threads evaluate the condition.
pub fn always_possible(
    m: &Model,
    ex: &Exploration,
    cond: &E,
    frame: usize,
    workers: usize,
) -> Verdict {
    let g = &ex.graph;
    let n = g.states.len();
    let mut good = vec![false; n];
    let mut queue = VecDeque::new();
    let values = par_map(workers, n, 256, |s| {
        let st = g.state(s as u32);
        holds(m, cond, frame, &st, &st, &[], false)
    });
    for (s, v) in values.into_iter().enumerate() {
        let ok = match v {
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
/// `workers` threads evaluate the expression.
pub fn conserved(m: &Model, ex: &Exploration, e: &E, frame: usize, workers: usize) -> Verdict {
    let g = &ex.graph;
    let value = |s: &[Value]| -> Result<Value, EvalError> {
        let env = Env::new(m, s);
        let mut f = vec![Value::None; frame];
        eval(&env, e, &mut f)
    };
    // Values of states that some step leaves or enters (others are never
    // looked at, so their errors do not count).
    let n = g.states.len();
    let mut used = vec![false; n];
    for s in 0..n {
        for edge in g.out(s as u32) {
            if edge.unit != STUTTER {
                used[s] = true;
                used[edge.to as usize] = true;
            }
        }
    }
    let cache: Vec<Option<Result<Value, EvalError>>> = par_map(workers, n, 256, |s| {
        used[s].then(|| value(&g.state(s as u32)))
    });
    for s in 0..n {
        for edge in g.out(s as u32) {
            if edge.unit == STUTTER {
                continue;
            }
            for x in [s, edge.to as usize] {
                if let Some(Err(err)) = &cache[x] {
                    let mut t = Trace::from_path(g, &g.path_to(x as u32));
                    t.failure = Some(err.message.clone());
                    return Verdict::Fails(t);
                }
            }
            let val = |x: usize| match &cache[x] {
                Some(Ok(v)) => v,
                _ => unreachable!("values of both ends were computed"),
            };
            if val(s) != val(edge.to as usize) {
                let mut path = g.path_to(s as u32);
                path.push((edge.to, Some((edge.unit, edge.ev))));
                let mut t = Trace::from_path(g, &path);
                t.failure = Some(format!(
                    "this step changes the value from {} to {}",
                    m.show(val(s)),
                    m.show(val(edge.to as usize))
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
        let st = g.state(s);
        let mask = advance(m, p, 0, &st, &st, &[], false)?;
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
        let from = g.state(s);
        for e in g.out(s) {
            if e.unit == STUTTER {
                continue;
            }
            let (events, progress) = &g.events[e.ev as usize];
            let next = advance(m, p, mask, &from, &g.state(e.to), events, *progress)?;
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
