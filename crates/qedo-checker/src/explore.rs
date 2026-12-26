//! Exhaustive breadth-first exploration of the state graph, with the checks
//! that can be decided on the way: invariants, runtime errors, deadlock,
//! `possible`, then `always possible`, `conserved` and event patterns on the
//! finished graph.

use crate::checkpoint::{In, Out};
use crate::column::{Column, Plain};
use crate::eval::{self, as_bool, eval, Env, EvalError};
use crate::exec::{Patience, Step};
use crate::fxhash::{FxHashMap, FxHashSet};
use crate::ir::*;
use crate::reduce::Plan;
use crate::store::StateStore;
use crate::value::Value;
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub type State = Arc<[Value]>;

/// The unit number of the stutter step added to states with no successor.
pub const STUTTER: u32 = u32::MAX;

/// The kind of step of a run that stays where it is: no events. It counts as
/// progress, because a run that has ended is not a livelock. The graph
/// builder makes it the second kind it knows.
pub(crate) const STAY_EVENTS: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Edge {
    pub to: u32,
    pub unit: u32,
    /// Index into [`Graph::events`].
    pub ev: u32,
}

// SAFETY: three numbers in a fixed order.
unsafe impl Plain for Edge {}

/// Tells the steps of one state apart. Looking through them is fastest while
/// they are few.
#[derive(Default)]
struct Distinct(FxHashSet<Edge>);

impl Distinct {
    const FEW: usize = 64;

    /// Whether `e` is not among the steps `so_far`, to which it is then added.
    fn is_new(&mut self, so_far: &[Edge], e: Edge) -> bool {
        if so_far.len() < Self::FEW {
            return !so_far.contains(&e);
        }
        if self.0.is_empty() {
            self.0.extend(so_far);
        }
        self.0.insert(e)
    }
}

/// The files of a graph on disk, besides those of its states: how each state
/// was found, the steps, and where the steps of each state start.
const FOUND: &str = "found.bin";
const STEPS: &str = "steps.bin";
const FIRST_STEPS: &str = "first_steps.bin";

/// The reachable state graph.
pub struct Graph {
    /// Every reachable state, encoded; [`Graph::state`] decodes one.
    pub states: StateStore,
    /// Runs of states with the same depth: the first state of each and its
    /// depth (see [`Graph::depth`]).
    depths: Vec<(u32, u32)>,
    /// How each state was first reached: previous state, unit, events.
    parent: Column<[u32; 3]>,
    /// The number of different steps between states, without stutter steps.
    pub steps: usize,
    /// Whether every step is stored. A large graph whose rules look only at
    /// single states and steps does without: then `edge_start`, `edges`,
    /// `expanded` and `cut` are empty.
    pub complete: bool,
    /// `edges[edge_start[i]..edge_start[i + 1]]` leave state `i`.
    pub edge_start: Column<u32>,
    pub edges: Column<Edge>,
    /// The events of each kind of step, and whether it was a progress step.
    pub events: Vec<(Vec<Event>, bool)>,
    /// Kinds of step by hash.
    event_index: FxHashMap<u64, Vec<u32>>,
    pub init: Vec<u32>,
    /// Whether a state's successors were explored (not cut by a bound).
    pub expanded: Vec<bool>,
    /// Units with steps that are possible but have no edge, because they
    /// leave the `int` range or hit an error: state and unit, in order, and
    /// whether all of these steps hit an error.
    pub cut: Vec<(u32, u32, bool)>,
    /// The claim on its directory, if it is on disk (see `disk::claim`).
    #[cfg(unix)]
    claim: Option<crate::disk::Claim>,
}

impl Graph {
    /// State `i`, decoded.
    pub fn state(&self, i: u32) -> State {
        self.states.get(i)
    }

    /// Memory held by the graph, in bytes (for statistics).
    pub fn memory(&self) -> usize {
        self.states.memory()
            + self.depths.capacity() * 8
            + self.parent.memory()
            + self.edge_start.memory()
            + self.edges.memory()
            + self.expanded.capacity()
            + self.cut.capacity() * std::mem::size_of::<(u32, u32, bool)>()
    }

    /// The length of the path that first found state `s`: a shortest one, but
    /// not in a simulation or after a time limit.
    pub fn depth(&self, s: u32) -> u32 {
        self.depths[self.depths.partition_point(|&(first, _)| first <= s) - 1].1
    }

    /// The number of the next step to be stored.
    fn next_step(&self) -> u32 {
        u32::try_from(self.edges.len()).expect("too many steps to number")
    }

    /// Records the depth of state `s`, the next one.
    fn push_depth(&mut self, s: u32, depth: u32) {
        if self.depths.last().is_none_or(|&(_, last)| last != depth) {
            self.depths.push((s, depth));
        }
    }

    /// Forgets the steps, and stores none from now on.
    fn drop_steps(&mut self) {
        self.complete = false;
        self.edge_start = Column::default();
        self.edges = Column::default();
        self.expanded = Vec::new();
        self.cut = Vec::new();
    }

    /// Keeps the graph in files in `dir`, with the steps if `steps`.
    #[cfg(unix)]
    fn store_in(&mut self, dir: &std::path::Path, steps: bool) -> std::io::Result<()> {
        self.states.store_in(dir)?;
        self.parent.store_in(&dir.join(FOUND))?;
        if steps {
            self.edges.store_in(&dir.join(STEPS))?;
            self.edge_start.store_in(&dir.join(FIRST_STEPS))?;
        }
        Ok(())
    }

    /// Moves lists that have grown enough to disk, if they live there.
    #[cfg(unix)]
    fn settle(&mut self) {
        self.states.settle();
        for r in [
            self.parent.settle(),
            self.edges.settle(),
            self.edge_start.settle(),
        ] {
            self.states.disk_result(r);
        }
    }

    /// The units with a step of state `s` that has no edge, and whether all
    /// of these steps hit an error.
    pub fn cut_units(&self, s: u32) -> impl Iterator<Item = (u32, bool)> + '_ {
        let first = self.cut.partition_point(|cut| cut.0 < s);
        self.cut[first..]
            .iter()
            .take_while(move |cut| cut.0 == s)
            .map(|&(_, unit, fails)| (unit, fails))
    }

    /// The numbers of the steps that [`Graph::out`] gives.
    pub fn out_range(&self, s: u32) -> std::ops::Range<u32> {
        let i = s as usize;
        match self.edge_start.get(i + 1) {
            Some(end) => self.edge_start[i]..end,
            None => 0..0,
        }
    }

    pub fn out(&self, s: u32) -> &[Edge] {
        assert!(self.complete, "the steps were not stored");
        let i = s as usize;
        // A state still being expanded has no end yet, so no edges to show.
        match self.edge_start.get(i + 1) {
            Some(end) => self.edges.slice(self.edge_start[i] as usize..end as usize),
            None => &[],
        }
    }

    /// The number of a kind of step (its events and whether it is a
    /// progress step), adding it if new.
    fn intern_events(&mut self, ev: &[Event], progress: bool) -> u32 {
        self.intern_hashed(events_hash(ev, progress), ev, progress)
    }

    /// The number of a kind of step already seen, with its hash `h`.
    fn find_events(&self, h: u64, ev: &[Event], progress: bool) -> Option<u32> {
        let ids = self.event_index.get(&h)?;
        ids.iter().copied().find(|&i| {
            let (e, p) = &self.events[i as usize];
            (e.as_slice(), *p) == (ev, progress)
        })
    }

    /// [`Graph::intern_events`] with the hash already computed (on a
    /// worker).
    fn intern_hashed(&mut self, h: u64, ev: &[Event], progress: bool) -> u32 {
        if let Some(i) = self.find_events(h, ev, progress) {
            return i;
        }
        let i = self.events.len() as u32;
        self.events.push((ev.to_vec(), progress));
        self.event_index.entry(h).or_default().push(i);
        i
    }

    /// The step by which state `s` was first reached (none for an initial
    /// state): previous state, unit, events.
    pub fn edge_to(&self, s: u32) -> Option<(u32, u32, u32)> {
        let [p, u, ev] = self.parent[s as usize];
        (p != u32::MAX).then_some((p, u, ev))
    }

    /// The path from an initial state to `s`: states and the edges between.
    pub fn path_to(&self, s: u32) -> Vec<(u32, Option<(u32, u32)>)> {
        let mut out = Vec::new();
        let mut cur = s;
        loop {
            let [p, u, ev] = self.parent[cur as usize];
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
    /// What each part of the model waits for at the end, in a deadlock. For a
    /// lasso: what could happen in the cycle, but nothing forces it.
    pub waiting: Vec<String>,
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
            waiting: vec![],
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
    /// For a temporal rule that holds: the fairness that it relies on.
    pub relies: Option<String>,
}

/// Why a goal that was not reached is undecided when some states were left out.
pub(crate) const NOT_FOUND: &str = "not found in the part that was explored";

impl PropResult {
    /// Whether the property fails, or cannot be checked for a reason other
    /// than the limits of the exploration.
    pub fn breaks(&self) -> bool {
        match &self.verdict {
            Verdict::Fails(_) => true,
            Verdict::Unknown(why) => why != NOT_FOUND,
            Verdict::Holds | Verdict::Witnessed(_) => false,
        }
    }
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
    /// Runs simulated to their end, with `engine simulate`.
    pub runs: Option<usize>,
}

impl Limits {
    pub fn any(&self) -> bool {
        self.depth
            || self.constraint
            || self.int_bound
            || self.max_states
            || self.time
            || self.runs.is_some()
    }
}

pub struct Exploration {
    pub graph: Graph,
    /// What happened with disk storage and checkpoints, if used.
    pub notes: Vec<String>,
    pub limits: Limits,
    /// First runtime error: path to the state, the unit, and the error.
    pub runtime_error: Option<(u32, u32, EvalError)>,
    /// First deadlock.
    pub deadlock: Option<u32>,
    /// Steps taken per unit.
    pub fired: Vec<u64>,
    /// Whether orders of steps that cannot matter were skipped.
    pub skipped_orders: bool,
    pub max_depth: u32,
    /// Threads the later checks may use (from [`Options::workers`]).
    pub workers: usize,
    /// State conditions evaluated for the later checks.
    pub conds: StateConds,
    /// For the rules about whole runs, once one asks: see `live::changes`.
    pub changes: std::sync::OnceLock<Vec<bool>>,
}

/// A model error found while computing initial states.
#[derive(Clone, Debug)]
pub struct InitError(pub EvalError);

/// Every value that a part of the state can start with.
pub fn initial_values(m: &Model, slot: &SlotInfo) -> Result<Vec<Value>, InitError> {
    let (init, me) = match &slot.init {
        SlotInit::Fixed(v) => return Ok(vec![v.clone()]),
        SlotInit::Var(init, me) => (init, me),
    };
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
    Ok(out)
}

/// Every initial state.
pub fn initial_states(m: &Model) -> Result<Vec<Vec<Value>>, InitError> {
    let choices = m.slots.iter().map(|slot| initial_values(m, slot));
    let choices = choices.collect::<Result<Vec<_>, _>>()?;
    let mut counts = choices.iter().map(|c| c.len() as u128);
    let total = match choices.iter().any(|c| c.is_empty()) {
        true => Some(0),
        false => counts.try_fold(1u128, |total, n| total.checked_mul(n)),
    };
    if total.is_none_or(|total| total > m.settings.max_states as u128) {
        let total = total.map_or("over 10^38".into(), |total| total.to_string());
        return Err(InitError(EvalError::new(
            Default::default(),
            format!(
                "there are {total} initial states, more than the limit of {}",
                m.settings.max_states
            ),
        )));
    }
    let mut out = Vec::new();
    for state in combinations(&choices) {
        if assumed(m, &state).map_err(InitError)? {
            out.push(state);
        }
    }
    Ok(out)
}

/// Every state with one of these values for each part, the last part first to
/// change.
pub fn combinations<C: AsRef<Vec<Value>>>(choices: &[C]) -> impl Iterator<Item = Vec<Value>> + '_ {
    let mut next = Some(vec![0usize; choices.len()]);
    if choices.iter().any(|c| c.as_ref().is_empty()) {
        next = None;
    }
    std::iter::from_fn(move || {
        let mut idx = next.take()?;
        let state = idx.iter().zip(choices).map(|(&j, c)| c.as_ref()[j].clone());
        let state = state.collect();
        for k in (0..choices.len()).rev() {
            idx[k] += 1;
            if idx[k] < choices[k].as_ref().len() {
                next = Some(idx);
                break;
            }
            idx[k] = 0;
        }
        Some(state)
    })
}

/// Whether a state follows every `assume`.
pub fn assumed(m: &Model, state: &[Value]) -> Result<bool, EvalError> {
    for e in &m.assumes {
        if !holds(m, e, 0, state, state, &[], false)? {
            return Ok(false);
        }
    }
    Ok(true)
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
pub fn holds<'a>(
    m: &Model,
    e: &E,
    frame: usize,
    prev: &[Value],
    state: impl Into<eval::St<'a>>,
    events: &[Event],
    progress: bool,
) -> Result<bool, EvalError> {
    let env = Env {
        m,
        state: state.into(),
        prev,
        me: None,
        events,
        progress,
        int_bound: m.settings.int_bound,
        depth: Cell::new(0),
        reads: None,
    };
    let mut f = vec![Value::None; frame];
    let v = eval(&env, e, &mut f)?;
    as_bool(&env, &v, e.span)
}

/// Whether an expression looks at the step (`was`, `last step is`), itself or
/// through the definitions it calls, so it must be checked on every edge, not
/// only on new states.
pub fn step_sensitive(defs: &[Def], e: &E) -> bool {
    reaches(defs, e, &|e| matches!(e.k, K::Was(_) | K::LastStep(_)))
}

/// Whether an expression asks what is `enabled`, itself or through the
/// definitions it calls.
pub fn asks_enabled(defs: &[Def], e: &E) -> bool {
    reaches(defs, e, &|e| matches!(e.k, K::Enabled(_)))
}

/// Whether an expression reads no state at all, itself or through the
/// definitions it calls (so it can be computed once). Field access is
/// allowed: on an actor copy it fails without a state, and the caller then
/// keeps the expression as it is.
pub fn state_free(defs: &[Def], e: &E) -> bool {
    !reaches(defs, e, &|e| {
        matches!(
            e.k,
            K::Global(_)
                | K::Queue(..)
                | K::Own { .. }
                | K::Me
                | K::Was(_)
                | K::LastStep(_)
                | K::Enabled(_)
                | K::IsAt(..)
                | K::IsDone(_)
                | K::Expired(_)
        )
    })
}

/// Whether an expression reads the messages in a channel, itself or through
/// the definitions it calls.
pub fn reads_queue(defs: &[Def], e: &E) -> bool {
    reaches(defs, e, &|e| matches!(e.k, K::Queue(..)))
}

/// Whether some part of `e`, or of a definition it calls (directly or not),
/// satisfies `hit`.
pub(crate) fn reaches(defs: &[Def], e: &E, hit: &dyn Fn(&E) -> bool) -> bool {
    let mut seen = vec![false; defs.len()];
    let mut todo = vec![e];
    while let Some(e) = todo.pop() {
        let mut found = false;
        crate::visit::walk(e, &mut |x| {
            found |= hit(x);
            if let K::Call(id, _) = x.k {
                if !std::mem::replace(&mut seen[id as usize], true) {
                    todo.push(&defs[id as usize].body);
                }
            }
        });
        if found {
            return true;
        }
    }
    false
}

/// One state-level check run during exploration.
struct Watch {
    prop: usize,
    inst: usize,
    cond: E,
    frame: usize,
    possible: bool,
    on_edges: bool,
    /// Only about the initial states.
    start: bool,
    done: bool,
    /// Where it was settled: the step into the state, the state, and what
    /// was found (kept for checkpoints, which replay it).
    settled: Option<Settled>,
}

/// Where a watch was settled (see [`Watch::settled`]).
type Settled = (Option<(u32, u32, u32)>, u32, Hit);

/// Receives progress reports.
pub type ProgressFn = Arc<dyn Fn(&Progress) + Send + Sync>;
/// Says whether to stop.
pub type StopFn = Arc<dyn Fn() -> bool + Send + Sync>;

/// Reads another model file, given its path as the model writes it.
pub type LoadFn = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

/// How to run an exploration. The default uses one thread and never stops
/// early, which is what the browser needs.
#[derive(Clone, Default)]
pub struct Options {
    /// Threads that compute successors and check properties (1 or less: the
    /// calling thread only). Results do not depend on the number.
    pub workers: usize,
    /// Called after each batch of states with the numbers so far.
    pub progress: Option<ProgressFn>,
    /// Asked often: before each state, and between the choices of a step that
    /// has many. `true` stops the exploration (a time limit), and it must stay
    /// so. A state whose steps are not all known by then counts as not explored.
    pub stop: Option<StopFn>,
    /// Settings that replace the model's own (from the command line).
    pub engine: Option<Engine>,
    pub runs: Option<usize>,
    pub seed: Option<u64>,
    pub max_depth: Option<usize>,
    pub max_states: Option<usize>,
    /// `Some(false)` turns symmetry reduction off.
    pub symmetry: Option<bool>,
    /// `Some(true)` skips orders of steps that cannot matter.
    pub skip_orders: Option<bool>,
    /// Keep states and steps on disk and write checkpoints (Unix only;
    /// elsewhere states stay in memory and no checkpoint is written).
    pub disk: Option<DiskOptions>,
    /// Store every step, even in a large graph whose rules do not need them.
    pub all_steps: bool,
    /// Reads the file that `refines` names. Without it, `refines` is not
    /// checked.
    pub load: Option<LoadFn>,
    /// The source was put together from annotations in code. Results then do
    /// not name its lines, which nobody has seen.
    pub made: bool,
}

/// Where and how to keep states and steps on disk (see [`Options::disk`]).
#[derive(Clone, Debug)]
pub struct DiskOptions {
    /// The directory for the files with states and steps and the checkpoint
    /// (`checkpoint.bin`). Resuming needs all of them.
    pub dir: std::path::PathBuf,
    /// Continue from the checkpoint in `dir` instead of starting over.
    pub resume: bool,
    /// How often to write a checkpoint. One is also written at the start, and
    /// when a stop signal (a time limit) ends the search.
    pub every: std::time::Duration,
    /// Identifies the model and settings: a checkpoint written for another
    /// is refused.
    pub model: u64,
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field("workers", &self.workers)
            .finish_non_exhaustive()
    }
}

impl Options {
    /// Replaces the model's settings with those given here.
    pub fn apply(&self, s: &mut Settings) {
        if let Some(e) = self.engine {
            s.engine = e;
        }
        if let Some(n) = self.runs {
            s.runs = n;
        }
        if let Some(n) = self.seed {
            s.seed = n;
        }
        if let Some(n) = self.max_depth {
            s.max_depth = Some(n);
        }
        if let Some(n) = self.max_states {
            s.max_states = n;
        }
        if let Some(b) = self.symmetry {
            s.symmetry = b;
        }
        if let Some(b) = self.skip_orders {
            s.skip_orders = b;
        }
    }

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
    /// Different steps between states found so far.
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
    Stopped,
}

type StepHits = (usize, Box<[(usize, Hit)]>);

/// Only successors not already in the store need encoded bytes.
/// Entries follow unresolved edges in order. Their encodings are contiguous,
/// so the previous end is the next start, even across states in a run.
struct Unresolved {
    end: usize,
    view: usize,
    hash: u64,
}

/// What workers found about a run of states, shared by their
/// [`Expansion`]s, so a run of states needs a few allocations, not a few
/// per state.
#[derive(Default)]
struct Bufs {
    bytes: Vec<u8>,
    // Workers write edges in final graph format. MAX means unresolved. Sparse side tables hold
    // only the information still needed by the ordered merge.
    succs: Vec<Edge>,
    /// How often a simulation takes each of `succs`, if `Ctx::shares`.
    shares: Vec<f64>,
    unresolved: Vec<Unresolved>,
    pending: Vec<(usize, u64, crate::exec::Events, bool)>,
    step_hits: Vec<StepHits>,
    // Batch offset during preparation, then the next unresolved transition
    // during the ordered fallback.
    cursor: usize,
    prepared: bool,
    parents: Vec<[u32; 3]>,
    fired: Vec<u64>,
    conds: Vec<Result<bool, EvalError>>,
}

impl Bufs {
    /// Give each run a disjoint slice of the numbered targets. The coordinator
    /// handles small batches and models requiring large firing-count arrays.
    fn plan_edges(runs: &mut [(Self, Vec<Expansion>)], units: usize) -> Option<usize> {
        if runs.len() < 64 || units > 64 {
            return None;
        }
        let mut offset = 0;
        let mut edges = 0usize;
        for (bufs, _) in runs {
            edges += bufs.succs.len();
            bufs.cursor = offset;
            offset += bufs.unresolved.len();
        }
        // One job per 16K edges. Zero keeps the pass on the caller.
        Some(edges / 16384)
    }

    fn encoding(&self, index: usize) -> &[u8] {
        let start = if index == 0 {
            0
        } else {
            self.unresolved[index - 1].end
        };
        &self.bytes[start..self.unresolved[index].end]
    }

    /// Patch targets, collect BFS parents and remove duplicate edges within
    /// each state. Events to intern and watch hits must stay in encounter
    /// order, so leave runs containing them to the coordinator.
    fn prepare_edges(
        &mut self,
        xs: &mut [Expansion],
        numbered: &[(u32, bool)],
        from: usize,
        units: usize,
    ) {
        let ids = &numbered[self.cursor..][..self.unresolved.len()];
        self.cursor = 0;
        if !self.pending.is_empty() || !self.step_hits.is_empty() {
            return;
        }
        self.fired.resize(units, 0);
        let mut ids = ids.iter();
        let mut end = 0;
        for (j, x) in xs.iter_mut().enumerate() {
            let start = end;
            let mut distinct = Distinct::default();
            for k in x.succs.clone() {
                let mut edge = self.succs[k];
                if edge.to == u32::MAX {
                    let &(to, fresh) = ids.next().expect("unresolved edge has a target");
                    edge.to = to;
                    if fresh {
                        self.parents.push([(from + j) as u32, edge.unit, edge.ev]);
                    }
                }
                self.fired[edge.unit as usize] += 1;
                if distinct.is_new(&self.succs[start..end], edge) {
                    self.succs[end] = edge;
                    end += 1;
                }
            }
            x.succs = start..end;
        }
        debug_assert_eq!(ids.len(), 0);
        self.prepared = true;
    }

    /// How much was found so far, for [`Bufs::back_to`].
    fn mark(&self) -> [usize; 6] {
        [
            self.bytes.len(),
            self.succs.len(),
            self.shares.len(),
            self.unresolved.len(),
            self.pending.len(),
            self.step_hits.len(),
        ]
    }

    /// Forgets the steps found after the mark.
    fn back_to(&mut self, mark: [usize; 6]) {
        let [bytes, succs, shares, unresolved, pending, step_hits] = mark;
        self.bytes.truncate(bytes);
        self.succs.truncate(succs);
        self.shares.truncate(shares);
        self.unresolved.truncate(unresolved);
        self.pending.truncate(pending);
        self.step_hits.truncate(step_hits);
    }

    fn clear(&mut self) {
        self.bytes.clear();
        self.succs.clear();
        self.shares.clear();
        self.unresolved.clear();
        self.cursor = 0;
        self.prepared = false;
        self.parents.clear();
        self.fired.clear();
        self.step_hits.clear();
        self.pending.clear();
        self.conds.clear();
    }
}

/// What a worker found about one state of the queue.
struct Expansion {
    expand: Expand,
    /// Its successors, `Bufs::succs[succs]`.
    succs: std::ops::Range<usize>,
    /// The first runtime error, with the unit that hit it.
    error: Option<(u32, EvalError)>,
    int_bound: bool,
    /// The units with a step that was cut or failed (see [`Graph::cut`]).
    cut: Vec<(u32, bool)>,
    /// No successors and the state is a legitimate end (`done when`, every
    /// process finished).
    legit_end: bool,
    /// What the watches that look only at states found in this state.
    hits: Box<[(usize, Hit)]>,
    /// The state conditions (see [`StateConds`]) in this state,
    /// `Bufs::conds[conds]`.
    conds: std::ops::Range<usize>,
}

/// What a watch found at a state or step: it triggered (an invariant
/// failed or a `possible` was witnessed) or could not be evaluated.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Hit {
    Triggered,
    Error(String),
}

/// The condition of a check that the exploration decides, and whether it asks
/// for a state or step where that is true.
pub(crate) fn watched(check: &Check) -> Option<(&E, bool)> {
    match check {
        Check::Invariant(c) | Check::Start(c) => Some((c, false)),
        Check::Possible(c) => Some((c, true)),
        _ => None,
    }
}

/// Evaluates watch `w` after a step (or in an initial state).
fn watch_hit(
    m: &Model,
    w: &Watch,
    prev: &[Value],
    state: eval::St,
    events: &[Event],
    progress: bool,
) -> Option<Hit> {
    let cond = (&w.cond, w.possible);
    hit(m, cond, w.frame, prev, state, events, progress)
}

/// The same for a condition from [`watched`].
pub(crate) fn hit(
    m: &Model,
    (cond, possible): (&E, bool),
    frame: usize,
    prev: &[Value],
    state: eval::St,
    events: &[Event],
    progress: bool,
) -> Option<Hit> {
    match (
        holds(m, cond, frame, prev, state, events, progress),
        possible,
    ) {
        (Ok(true), true) | (Ok(false), false) => Some(Hit::Triggered),
        (Err(e), _) => Some(Hit::Error(e.message)),
        _ => None,
    }
}

/// Conditions on single states that the checks after the exploration need:
/// the condition of `always possible`, and the conditions of temporal
/// formulas that do not look at steps. They are evaluated during the
/// exploration, while each state is decoded anyway.
#[derive(Default)]
pub struct StateConds {
    /// For each property instance (property, instance): the number of the
    /// condition behind each of its conditions, `None` for one that looks at
    /// steps (for a temporal formula, in the order of its automaton's atoms).
    pub of: FxHashMap<(usize, usize), Vec<Option<usize>>>,
    exprs: Vec<(E, usize)>,
    /// Per condition, one bit per state.
    bits: Vec<Vec<u64>>,
    /// Conditions that could not be evaluated, by (condition, state).
    errors: FxHashMap<(u32, u32), EvalError>,
}

impl StateConds {
    fn plan(m: &Model) -> StateConds {
        let mut c = StateConds::default();
        for (pi, p) in m.properties.iter().enumerate() {
            for (ii, inst) in p.instances.iter().enumerate() {
                let atoms: Vec<E> = match &inst.check {
                    Check::AlwaysPossible(e) => vec![e.clone()],
                    Check::Ltl(f) => crate::live::negated_automaton(f).atoms,
                    _ => continue,
                };
                let ids = atoms
                    .into_iter()
                    .map(|e| {
                        (!step_sensitive(&m.defs, &e)).then(|| {
                            c.exprs.push((e, inst.frame));
                            c.exprs.len() - 1
                        })
                    })
                    .collect();
                c.of.insert((pi, ii), ids);
            }
        }
        c.bits = vec![Vec::new(); c.exprs.len()];
        c
    }

    /// Condition `c` in state `s`.
    pub fn value(&self, c: usize, s: u32) -> Result<bool, &EvalError> {
        match self.errors.get(&(c as u32, s)) {
            Some(e) => Err(e),
            None => Ok(self.bits[c]
                .get(s as usize / 64)
                .is_some_and(|w| w & (1 << (s % 64)) != 0)),
        }
    }

    fn record(&mut self, s: u32, values: impl Iterator<Item = Result<bool, EvalError>>) {
        for (c, v) in values.enumerate() {
            let bits = &mut self.bits[c];
            let word = s as usize / 64;
            if word >= bits.len() {
                bits.resize(word + 1, 0);
            }
            match v {
                Ok(true) => bits[word] |= 1 << (s % 64),
                Ok(false) => {}
                Err(e) => {
                    self.errors.insert((c as u32, s), e);
                }
            }
        }
    }
}

/// What a worker needs besides the state.
struct Ctx<'a> {
    watches: &'a [Watch],
    /// Watches still open that look at steps, and those that look only at
    /// states.
    step_watches: Vec<usize>,
    state_watches: Vec<usize>,
    conds: &'a [(E, usize)],
    layout: &'a crate::store::Layout,
    /// The kinds of step found so far, to look steps up in on the workers.
    graph: &'a Graph,
    /// Resolve stored successors immediately during parallel BFS. Simulation
    /// needs their bytes even when the state already exists.
    lookup: bool,
    /// Note the share of each step, for a simulation.
    shares: bool,
    /// Out of time: only evaluate, do not expand.
    stopped: AtomicBool,
    /// Says whether the time is up.
    stop: Option<&'a StopFn>,
    /// Which steps to follow first, when the others may wait.
    plan: Option<&'a Plan>,
}

impl Ctx<'_> {
    fn out_of_time(&self) -> bool {
        if !self.stopped.load(Ordering::Relaxed) {
            if !self.stop.is_some_and(|stop| stop()) {
                return false;
            }
            self.stopped.store(true, Ordering::Relaxed);
        }
        true
    }
}

/// Computes the successors of a state (on a worker thread), and evaluates
/// what needs the state or its steps while they are at hand: the watches
/// (those that look at steps on every step) and the state conditions.
/// Keep one decoded state for this run. Only the empty scratch buffers
/// survive the run, even if the next batch uses the same worker.
fn expand_run(
    m: &Model,
    g: &Graph,
    range: std::ops::Range<usize>,
    cx: &Ctx,
    b: &mut Bufs,
    mut emit: impl FnMut(Expansion),
) {
    thread_local! {
        static SCRATCH: std::cell::RefCell<(Vec<usize>, Vec<Step>)> =
            const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
    }
    let mut s = crate::exec::pool::take();
    SCRATCH.with(|scratch| {
        let (ends, outs) = &mut *scratch.borrow_mut();
        ends.clear();
        let mut previous = None;
        for i in range {
            let bytes = g.states.bytes(i as u32);
            if let Some(prev) = previous {
                crate::store::decode_next(prev, bytes, cx.layout, &mut s, ends);
            } else {
                crate::store::decode_into(bytes, cx.layout, &mut s, ends);
            }
            previous = Some(bytes);
            let parent = crate::store::SlotBytes::new(&s, cx.layout, bytes, ends);
            let at = (i as u32, g.depth(i as u32));
            emit(expand_state(m, &s, &parent, at, cx, b, outs));
        }
    });
    crate::exec::pool::give(s);
}

fn expand_stored(m: &Model, g: &Graph, i: u32, cx: &Ctx, b: &mut Bufs) -> Expansion {
    let i = i as usize;
    let mut result = None;
    expand_run(m, g, i..i + 1, cx, b, |x| result = Some(x));
    result.expect("one state was expanded")
}

/// Expands state `s` (whose encoding is `parent`), with number `i` and depth
/// `depth`. (A simulation has no numbers, and does not ask for them.)
fn expand_state(
    m: &Model,
    s: &[Value],
    parent: &crate::store::SlotBytes,
    (i, depth): (u32, u32),
    cx: &Ctx,
    b: &mut Bufs,
    outs: &mut Vec<Step>,
) -> Expansion {
    let c0 = b.conds.len();
    b.conds.extend(
        cx.conds
            .iter()
            .map(|(e, frame)| holds(m, e, *frame, s, s, &[], false)),
    );
    let first = b.succs.len();
    let mut x = Expansion {
        expand: Expand::Yes,
        succs: first..first,
        error: None,
        int_bound: false,
        cut: Vec::new(),
        legit_end: false,
        hits: cx
            .state_watches
            .iter()
            .filter_map(|&w| watch_hit(m, &cx.watches[w], s, s.into(), &[], false).map(|h| (w, h)))
            .collect(),
        conds: c0..b.conds.len(),
    };
    if cx.out_of_time() {
        x.expand = Expand::Stopped;
        return x;
    }
    if m.settings.max_depth.is_some_and(|md| depth as usize >= md) {
        x.expand = Expand::Depth;
        return x;
    }
    if let Some(c) = &m.settings.constraint {
        // Constraint locals grow on first binding via set_local.
        if !matches!(holds(m, c, 0, s, s, &[], false), Ok(true)) {
            x.expand = Expand::Constraint;
            return x;
        }
    }
    debug_assert!(outs.is_empty());
    let out_of_time = || cx.out_of_time();
    let patience = Patience::new(&out_of_time);
    let before = b.mark();
    // The steps of each unit, if some of them may wait.
    let mut waiting: Vec<Vec<Step>> = Vec::new();
    for u in 0..m.units.len() {
        // A unit without steps can take long to find that out.
        if !patience.ends() {
            crate::exec::steps(m, s, u, &patience, outs);
        }
        if patience.gave_up.get() {
            break;
        }
        let mut lost = outs.iter().filter(|o| !matches!(o, Step::Next { .. }));
        if let Some(first) = lost.next() {
            let error = |o: &Step| matches!(o, Step::Error(_));
            x.cut.push((u as u32, error(first) && lost.all(error)));
        }
        for o in outs.iter() {
            match o {
                Step::Next { .. } => {}
                Step::Error(e) => {
                    if x.error.is_none() {
                        x.error = Some((u as u32, e.clone()));
                    }
                }
                Step::IntBound => x.int_bound = true,
            }
        }
        outs.retain(|o| matches!(o, Step::Next { .. }));
        if cx.plan.is_some() {
            waiting.push(std::mem::take(outs));
        } else {
            for o in outs.drain(..) {
                if patience.ends() {
                    break;
                }
                add_step(m, s, parent, u, o, cx, b);
            }
        }
    }
    if let (Some(plan), false) = (cx.plan, patience.gave_up.get()) {
        if let Some(chosen) = plan.choose(m, s, &waiting) {
            // The others may only wait if one of these steps leads to a state
            // that comes later, and so on: they are taken there at the latest.
            let mut later = false;
            for (u, steps) in waiting.iter_mut().enumerate().filter(|&(u, _)| chosen[u]) {
                for o in steps.drain(..) {
                    if patience.ends() {
                        break;
                    }
                    later |= add_step(m, s, parent, u, o, cx, b).is_none_or(|to| to > i);
                }
            }
            if later {
                waiting.clear();
            }
        }
        for (u, steps) in waiting.into_iter().enumerate() {
            for o in steps {
                if patience.ends() {
                    break;
                }
                add_step(m, s, parent, u, o, cx, b);
            }
        }
    }
    if patience.gave_up.get() {
        // Some steps are missing, so none count. What the state itself says does.
        outs.clear();
        b.back_to(before);
        x.expand = Expand::Stopped;
        return x;
    }
    // Whether a state with no steps is a proper end (only asked about
    // states with no steps; errors and `deadlock off` are handled later).
    x.succs = first..b.succs.len();
    if x.succs.is_empty() {
        x.legit_end = legit_end(m, s);
    }
    x
}

/// Adds step `o` of unit `u` from state `s` to what the worker found. Returns
/// the number of the state it leads to, if that is stored already.
fn add_step(
    m: &Model,
    s: &[Value],
    parent: &crate::store::SlotBytes,
    u: usize,
    o: Step,
    cx: &Ctx,
    b: &mut Bufs,
) -> Option<u32> {
    let Step::Next {
        mut changes,
        events,
        progress,
        share,
    } = o
    else {
        return None;
    };
    // Watches see the real step; the state is then stored as
    // the representative of its symmetry class.
    let after = eval::St {
        base: s,
        over: &changes,
    };
    let hits: Box<[_]> = cx
        .step_watches
        .iter()
        .filter_map(|&w| {
            watch_hit(m, &cx.watches[w], s, after, events.as_slice(), progress).map(|h| (w, h))
        })
        .collect();
    let start = b.bytes.len();
    let view = match &m.symmetry {
        Some(sym) => {
            let mut full = crate::exec::pool::copy(s);
            for (slot, v) in changes.drain(..) {
                full[slot as usize] = v;
            }
            let full = sym.canon(full);
            let view = parent.encode_next(&full, &mut b.bytes);
            crate::exec::pool::give(full);
            view
        }
        None => parent.encode_changes(&mut changes, &mut b.bytes),
    };
    let end = b.bytes.len();
    crate::exec::pool::give_changes(changes);
    let hash = crate::store::hash(&b.bytes[start..start + view]);
    let known = if cx.lookup {
        cx.graph.states.find(&b.bytes[start..end], view, hash)
    } else {
        None
    };
    let edge = b.succs.len();
    if known.is_some() {
        b.bytes.truncate(start);
    } else {
        b.unresolved.push(Unresolved { end, view, hash });
    }
    let eh = events_hash(events.as_slice(), progress);
    let ev = cx
        .graph
        .find_events(eh, events.as_slice(), progress)
        .unwrap_or_else(|| {
            b.pending.push((edge, eh, events, progress));
            u32::MAX
        });
    if !hits.is_empty() {
        b.step_hits.push((edge, hits));
    }
    if cx.shares {
        b.shares.push(share);
    }
    b.succs.push(Edge {
        unit: u as u32,
        to: known.unwrap_or(u32::MAX),
        ev,
    });
    known
}

/// Settles watch `w` with a hit after the step `from` into state `to`
/// (unless an earlier hit settled it).
fn settle(
    g: &Graph,
    watch: &mut Watch,
    results: &mut [Vec<Early>],
    from: Option<(u32, u32, u32)>,
    to: u32,
    hit: Hit,
) {
    if watch.done {
        return;
    }
    watch.done = true;
    watch.settled = Some((from, to, hit.clone()));
    let mut path = match from {
        Some((p, _, _)) => g.path_to(p),
        None => vec![],
    };
    path.push((to, from.map(|(_, u, ev)| (u, ev))));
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

/// Explores the model and decides the properties that need only reachability.
/// Returns the exploration, with every step stored, and one result slot per
/// property (filled for the properties decided here).
pub fn explore(m: &Model, init: Vec<Vec<Value>>) -> (Exploration, Vec<Vec<Early>>) {
    let opts = Options {
        all_steps: true,
        ..Options::default()
    };
    explore_with(m, init, &opts).expect("nothing on disk")
}

/// Whether a check that runs after the search follows the steps between
/// states. The others were decided on the way, or look only at the states.
fn needs_steps(m: &Model, init: &[Vec<Value>]) -> bool {
    m.properties
        .iter()
        .flat_map(|p| &p.instances)
        .any(|i| match &i.check {
            Check::Invariant(_) | Check::Start(_) | Check::Possible(_) => false,
            // If every run starts with the same value, it is enough to
            // compare each state with that (see `conserved_from_start`).
            Check::Conserved(e) => {
                let value = |s: &Vec<Value>| state_value(m, e, i.frame, s).ok();
                let first = init.first().and_then(value);
                first.is_none() || init.iter().any(|s| value(s) != first)
            }
            Check::AlwaysPossible(_) | Check::Never(_) | Check::Witness(_) | Check::Ltl(_) => true,
        })
}

/// The exploration being built: the graph so far and what was found.
struct Builder<'m> {
    m: &'m Model,
    batch: crate::store::BatchScratch,
    g: Graph,
    /// Whether to store every step, however large the graph gets.
    keep_steps: bool,
    /// How to choose which steps to follow first, or why all are followed
    /// (`None` if that was not asked for).
    plan: Option<Result<Plan, &'static str>>,
    watches: Vec<Watch>,
    results: Vec<Vec<Early>>,
    conds: StateConds,
    limits: Limits,
    runtime_error: Option<(u32, u32, EvalError)>,
    deadlock: Option<u32>,
    fired: Vec<u64>,
    max_depth: u32,
}

impl<'m> Builder<'m> {
    /// An empty graph with the initial states added.
    fn new(m: &'m Model, init: Vec<Vec<Value>>) -> Builder<'m> {
        let mut watches = Vec::new();
        for (pi, p) in m.properties.iter().enumerate() {
            for (ii, inst) in p.instances.iter().enumerate() {
                let Some((cond, possible)) = watched(&inst.check) else {
                    continue;
                };
                let start = matches!(inst.check, Check::Start(_));
                watches.push(Watch {
                    prop: pi,
                    inst: ii,
                    cond: cond.clone(),
                    frame: inst.frame,
                    possible,
                    on_edges: start || step_sensitive(&m.defs, cond),
                    start,
                    done: false,
                    settled: None,
                });
            }
        }
        let layout = crate::store::Layout::new(m.slots.len(), m.settings.ignored());
        let keep_steps = needs_steps(m, &init);
        let mut b = Builder {
            m,
            keep_steps,
            plan: m.settings.skip_orders.then(|| match keep_steps {
                true => Err("a rule follows the steps between states"),
                false => Plan::new(m),
            }),
            batch: Default::default(),
            g: Graph {
                states: StateStore::new(layout),
                depths: Vec::new(),
                parent: Column::default(),
                steps: 0,
                complete: true,
                edge_start: Column::default(),
                edges: Column::default(),
                events: Vec::new(),
                event_index: FxHashMap::default(),
                init: Vec::new(),
                expanded: Vec::new(),
                cut: Vec::new(),
                #[cfg(unix)]
                claim: None,
            },
            watches,
            results: m
                .properties
                .iter()
                .map(|p| vec![None; p.instances.len()])
                .collect(),
            conds: StateConds::plan(m),
            limits: Limits::default(),
            runtime_error: None,
            deadlock: None,
            fired: vec![0u64; m.units.len()],
            max_depth: 0,
        };
        let empty = b.g.intern_events(&[], false);
        let stay = b.g.intern_events(&[], true);
        assert_eq!(stay, STAY_EVENTS);
        let mut buf = Vec::new();
        for s in init {
            let s = match &m.symmetry {
                Some(sym) => sym.canon(s),
                None => s,
            };
            buf.clear();
            let view = crate::store::encode(&s, b.g.states.layout(), &mut buf);
            let (id, new) =
                b.g.states
                    .insert(&buf, view, crate::store::hash(&buf[..view]));
            if !new {
                continue;
            }
            b.g.push_depth(id, 0);
            b.g.parent.push([u32::MAX, 0, empty]);
            b.g.init.push(id);
            // Watches that look at steps see an initial state as a step from
            // itself; the others see it when it is expanded.
            for w in b.watches.iter_mut().filter(|w| w.on_edges) {
                if let Some(hit) = watch_hit(m, w, &s, (&s).into(), &[], false) {
                    settle(&b.g, w, &mut b.results, None, id, hit);
                }
            }
        }
        b
    }

    /// What workers need to expand states now.
    fn ctx(&self, stopped: bool) -> Ctx<'_> {
        let open = |step: bool| -> Vec<usize> {
            (0..self.watches.len())
                .filter(|&w| {
                    let w = &self.watches[w];
                    !w.done && !w.start && w.on_edges == step
                })
                .collect()
        };
        Ctx {
            watches: &self.watches,
            step_watches: open(true),
            state_watches: open(false),
            conds: &self.conds.exprs,
            layout: self.g.states.layout(),
            graph: &self.g,
            lookup: false,
            shares: false,
            stopped: AtomicBool::new(stopped),
            stop: None,
            plan: self.plan.as_ref().and_then(|p| p.as_ref().ok()),
        }
    }

    /// Takes in what a worker found about state `i`: records its state
    /// conditions and watch hits, and, if it is to be expanded, adds its
    /// successors and (unless the graph stores no steps) appends its steps
    /// to the graph's edge buffer, with a stutter step if it has none.
    /// Returns whether it was expanded. `numbered` holds numbers only for
    /// successors the workers couldn't resolve, in encounter order. It is
    /// empty during serial insertion.
    fn absorb(
        &mut self,
        i: u32,
        x: Expansion,
        b: &mut Bufs,
        numbered: &mut std::slice::Iter<(u32, bool)>,
    ) -> bool {
        let first_edge = self.g.edges.len();
        let m = self.m;
        self.conds.record(
            i,
            x.conds
                .map(|c| std::mem::replace(&mut b.conds[c], Ok(false))),
        );
        for (w, hit) in x.hits {
            let from = self.g.edge_to(i);
            settle(
                &self.g,
                &mut self.watches[w],
                &mut self.results,
                from,
                i,
                hit,
            );
        }
        let d = self.g.depth(i);
        self.max_depth = self.max_depth.max(d);
        match x.expand {
            Expand::Depth => self.limits.depth = true,
            Expand::Constraint => self.limits.constraint = true,
            Expand::Stopped | Expand::Yes => {}
        }
        if x.expand != Expand::Yes {
            return false;
        }
        if self.g.states.len() >= m.settings.max_states {
            self.limits.max_states = true;
            return false;
        }
        let mut steps = 0;
        if b.prepared {
            steps = x.succs.len();
            if self.g.complete {
                self.g.edges.extend_from_slice(&b.succs[x.succs]);
            }
        } else {
            let mut distinct = Distinct::default();
            for k in x.succs {
                let mut e = b.succs[k];
                self.fired[e.unit as usize] += 1;
                if e.ev == u32::MAX {
                    let p = b.pending.binary_search_by_key(&k, |p| p.0).unwrap();
                    let (_, hash, events, progress) = &b.pending[p];
                    e.ev = self.g.intern_hashed(*hash, events.as_slice(), *progress);
                }
                if e.to == u32::MAX {
                    let index = b.cursor;
                    let sc = &b.unresolved[index];
                    b.cursor += 1;
                    let (to, is_new) = numbered.next().copied().unwrap_or_else(|| {
                        if let Some(next) = b.unresolved[b.cursor..].get(7) {
                            self.g.states.prefetch(next.hash);
                        }
                        self.g.states.insert(b.encoding(index), sc.view, sc.hash)
                    });
                    e.to = to;
                    if is_new {
                        self.g.push_depth(to, d + 1);
                        self.g.parent.push([i, e.unit, e.ev]);
                    }
                }
                let so_far = self.g.edges.slice(first_edge..self.g.edges.len());
                if distinct.is_new(so_far, e) {
                    self.g.edges.push(e);
                    steps += 1;
                }
                // With symmetry, different real steps can be the same step
                // here, and only one of them may break a rule.
                if let Ok(p) = b.step_hits.binary_search_by_key(&k, |p| p.0) {
                    for (w, hit) in std::mem::take(&mut b.step_hits[p].1) {
                        settle(
                            &self.g,
                            &mut self.watches[w],
                            &mut self.results,
                            Some((i, e.unit, e.ev)),
                            e.to,
                            hit,
                        );
                    }
                }
            }
        }
        self.g.steps += steps;
        if self.g.complete {
            self.g
                .cut
                .extend(x.cut.iter().map(|&(u, fails)| (i, u, fails)));
        }
        let any_error = x.error.is_some();
        if let Some((u, e)) = x.error {
            if self.runtime_error.is_none() {
                self.runtime_error = Some((i, u, e));
            }
        }
        if x.int_bound {
            self.limits.int_bound = true;
        }
        if steps == 0 {
            // Nothing can happen: the run stays here forever.
            self.g.edges.push(Edge {
                to: i,
                unit: STUTTER,
                ev: STAY_EVENTS,
            });
            // A step cut off by the `int` range exists in the model, so
            // the state is not a deadlock (the result is incomplete).
            let stuck = !any_error && !x.int_bound && !x.legit_end;
            if m.settings.deadlock && self.deadlock.is_none() && stuck {
                self.deadlock = Some(i);
            }
        }
        if !self.g.complete {
            // They were needed only to tell repeated steps apart.
            self.g.edges.clear();
        }
        true
    }

    /// Adds, with many threads, the new states that a batch of expansions
    /// found, numbering them as [`Builder::absorb`] would one by one: in
    /// order of the expanded states and their steps. Skipped if the batch
    /// could reach the state limit, since then which states are expanded
    /// depends on the count as it grows.
    fn number_new(
        &mut self,
        runs: &[(Bufs, Vec<Expansion>)],
        workers: &mut crate::workers::Workers,
    ) -> Vec<(u32, bool)> {
        // Only expanded states append successors. Workers already counted
        // misses, so a batch near the limit needs no candidate allocation.
        let count: usize = runs.iter().map(|(b, _)| b.unresolved.len()).sum();
        if self.g.states.len() + count >= self.m.settings.max_states {
            return Vec::new();
        }
        let mut cands = Vec::with_capacity(count);
        for (b, _) in runs {
            let mut start = 0;
            for sc in &b.unresolved {
                cands.push((&b.bytes[start..sc.end], sc.view, sc.hash));
                start = sc.end;
            }
        }
        debug_assert_eq!(cands.len(), count);
        // For small merges, skip partitioning the candidates by shard.
        if cands.len() <= 4096 {
            return cands
                .into_iter()
                .map(|(bytes, view, hash)| self.g.states.insert(bytes, view, hash))
                .collect();
        }
        self.g
            .states
            .insert_batch_with(&cands, workers, &mut self.batch)
    }

    fn progress(&self, opts: &Options, done: usize) {
        if let Some(p) = &opts.progress {
            p(&Progress {
                states: self.g.states.len(),
                queue: self.g.states.len() - done,
                edges: self.g.steps,
                depth: self.max_depth,
                memory: self.g.memory(),
            });
        }
    }

    /// Writes everything found so far to a checkpoint, at a point where
    /// states `0..done` are expanded and no others: the states, the graph,
    /// where watches were settled, state conditions and counts. `model`
    /// identifies the model and settings.
    #[cfg_attr(not(unix), allow(dead_code))]
    fn save<W: std::io::Write>(
        &self,
        o: &mut Out<W>,
        model: u64,
        done: usize,
    ) -> std::io::Result<()> {
        let g = &self.g;
        o.u64(u64::from_le_bytes(*crate::checkpoint::MAGIC))?;
        o.u64(model)?;
        o.len(done)?;
        g.states.save(o)?;
        o.u32s_from(
            g.depths.len() * 2,
            g.depths.iter().flat_map(|&(s, d)| [s, d]),
        )?;
        g.parent.save(o)?;
        o.len(g.steps)?;
        o.bool(g.complete)?;
        g.edge_start.save(o)?;
        g.edges.save(o)?;
        o.len(g.events.len())?;
        for (evs, progress) in &g.events {
            o.len(evs.len())?;
            for e in evs {
                o.event(e)?;
            }
            o.bool(*progress)?;
        }
        o.u32s(&g.init)?;
        o.bytes(&g.expanded.iter().map(|&x| x as u8).collect::<Vec<_>>())?;
        o.len(g.cut.len())?;
        for &(s, u, fails) in &g.cut {
            o.u32(s)?;
            o.u32(u)?;
            o.bool(fails)?;
        }
        o.len(self.watches.len())?;
        for w in &self.watches {
            match &w.settled {
                None => o.u8(0)?,
                Some((from, to, hit)) => {
                    o.u8(1)?;
                    match from {
                        Some((p, u, ev)) => {
                            o.bool(true)?;
                            o.u32s(&[*p, *u, *ev])?;
                        }
                        None => o.bool(false)?,
                    }
                    o.u32(*to)?;
                    match hit {
                        Hit::Triggered => o.u8(0)?,
                        Hit::Error(msg) => {
                            o.u8(1)?;
                            o.str(msg)?;
                        }
                    }
                }
            }
        }
        o.len(self.conds.bits.len())?;
        for b in &self.conds.bits {
            o.u64s(b)?;
        }
        let mut errors: Vec<_> = self.conds.errors.iter().collect();
        errors.sort_unstable_by_key(|(k, _)| **k);
        o.len(errors.len())?;
        for (&(c, st), e) in errors {
            o.u32(c)?;
            o.u32(st)?;
            o.error(e)?;
        }
        let l = &self.limits;
        for flag in [l.depth, l.constraint, l.int_bound, l.max_states] {
            o.bool(flag)?;
        }
        match &self.runtime_error {
            Some((st, u, e)) => {
                o.bool(true)?;
                o.u32(*st)?;
                o.u32(*u)?;
                o.error(e)?;
            }
            None => o.bool(false)?,
        }
        o.opt_u32(self.deadlock)?;
        o.u64s(&self.fired)?;
        o.u32(self.max_depth)
    }

    /// Reads a checkpoint written by [`Builder::save`] for `model`, with
    /// the files of its lists in `dir`. Returns
    /// the builder and how many states were expanded.
    #[cfg_attr(not(unix), allow(dead_code))]
    fn load<R: std::io::Read>(
        m: &'m Model,
        init: Vec<Vec<Value>>,
        i: &mut In<R>,
        model: u64,
        dir: &std::path::Path,
    ) -> std::io::Result<(Builder<'m>, usize)> {
        use crate::checkpoint::bad;
        if i.u64()? != u64::from_le_bytes(*crate::checkpoint::MAGIC) {
            return Err(bad("not a checkpoint of this version"));
        }
        if i.u64()? != model {
            return Err(std::io::Error::other(
                "the checkpoint is for another model or other settings",
            ));
        }
        let done = i.len(u32::MAX as u64)?;
        let mut b = Builder::new(m, init);
        let layout = b.g.states.layout().clone();
        let mut g = Graph {
            states: StateStore::load(layout, i, dir)?,
            depths: i
                .u32s()?
                .as_chunks()
                .0
                .iter()
                .map(|&[s, d]| (s, d))
                .collect(),
            parent: Column::load(i, &dir.join(FOUND))?,
            steps: i.len(u64::MAX)?,
            complete: i.bool()?,
            edge_start: Column::load(i, &dir.join(FIRST_STEPS))?,
            edges: Column::load(i, &dir.join(STEPS))?,
            events: Vec::new(),
            event_index: FxHashMap::default(),
            init: Vec::new(),
            expanded: Vec::new(),
            cut: Vec::new(),
            #[cfg(unix)]
            claim: None,
        };
        for _ in 0..i.len(u32::MAX as u64)? {
            let n = i.len(u32::MAX as u64)?;
            let evs = (0..n)
                .map(|_| i.event())
                .collect::<std::io::Result<Vec<_>>>()?;
            let progress = i.bool()?;
            g.intern_events(&evs, progress);
        }
        g.init = i.u32s()?;
        g.expanded = i.bytes()?.into_iter().map(|x| x != 0).collect();
        for _ in 0..i.len(u32::MAX as u64)? {
            g.cut.push((i.u32()?, i.u32()?, i.bool()?));
        }
        // The checksum vouches for the data and the model hash (which
        // includes the checker's version) for its meaning, so the graph is
        // taken as written; the kinds of step the builder interned first
        // come first in it as well.
        b.g = g;
        i.len(u32::MAX as u64)?;
        for r in b.results.iter_mut().flatten() {
            *r = None;
        }
        for w in 0..b.watches.len() {
            b.watches[w].done = false;
            b.watches[w].settled = None;
            if i.u8()? == 0 {
                continue;
            }
            let from = if i.bool()? {
                match i.u32s()?[..] {
                    [p, u, ev] => Some((p, u, ev)),
                    _ => return Err(bad("watch")),
                }
            } else {
                None
            };
            let to = i.u32()?;
            let hit = match i.u8()? {
                0 => Hit::Triggered,
                1 => Hit::Error(i.str()?),
                _ => return Err(bad("watch")),
            };
            settle(&b.g, &mut b.watches[w], &mut b.results, from, to, hit);
        }
        i.len(u32::MAX as u64)?;
        for bits in &mut b.conds.bits {
            *bits = i.u64s()?;
        }
        for _ in 0..i.len(u32::MAX as u64)? {
            let key = (i.u32()?, i.u32()?);
            b.conds.errors.insert(key, i.error()?);
        }
        b.limits.depth = i.bool()?;
        b.limits.constraint = i.bool()?;
        b.limits.int_bound = i.bool()?;
        b.limits.max_states = i.bool()?;
        b.runtime_error = if i.bool()? {
            Some((i.u32()?, i.u32()?, i.error()?))
        } else {
            None
        };
        b.deadlock = i.opt_u32()?;
        b.fired = i.u64s()?;
        b.max_depth = i.u32()?;
        Ok((b, done))
    }

    fn finish(self, workers: usize) -> (Exploration, Vec<Vec<Early>>) {
        let mut notes = Vec::new();
        if let Some(e) = self.g.states.disk_error() {
            notes.push(format!(
                "some states or steps were kept in memory after writing them to disk failed: {e}"
            ));
        }
        if let Some(Err(why)) = &self.plan {
            notes.push(format!("no orders of steps were skipped, because {why}."));
        }
        (
            Exploration {
                notes,
                graph: self.g,
                limits: self.limits,
                runtime_error: self.runtime_error,
                deadlock: self.deadlock,
                fired: self.fired,
                skipped_orders: matches!(self.plan, Some(Ok(_))),
                max_depth: self.max_depth,
                workers,
                conds: self.conds,
                changes: Default::default(),
            },
            self.results,
        )
    }
}

/// [`explore`] with options: threads, progress reports and a stop signal.
/// States are numbered, and properties decided, exactly as with one thread:
/// a watch that looks only at states is settled at the first state (by
/// number) where it triggers, one that looks at steps at the first step (in
/// the order steps are added). With `engine simulate`, random runs replace
/// the breadth-first search (see [`simulate`]).
///
/// With [`Options::disk`], states and steps are kept on disk and checkpoints
/// written; the only error is a checkpoint that cannot be resumed from (or a
/// directory that cannot be used).
pub fn explore_with(
    m: &Model,
    init: Vec<Vec<Value>>,
    opts: &Options,
) -> Result<(Exploration, Vec<Vec<Early>>), String> {
    if m.settings.engine == Engine::Simulate {
        return Ok(simulate(m, init, opts));
    }
    let workers = opts.workers.max(1);
    #[cfg(unix)]
    let (mut b, mut i, mut disk) = match &opts.disk {
        Some(d) => {
            let (b, i, c) = Checkpoints::start(m, init, d, opts.all_steps)?;
            (b, i, Some(c))
        }
        None => (Builder::new(m, init), 0, None),
    };
    #[cfg(not(unix))]
    let (mut b, mut i) = (Builder::new(m, init), 0usize);
    let keep_steps = b.keep_steps || opts.all_steps;
    if opts.all_steps && b.plan.is_some() {
        b.plan = Some(Err("every step is kept to show the whole graph"));
    }
    let mut stopped = false;
    // Reuse each run's allocations across batches and worker threads.
    let mut pool = crate::workers::Workers::new(workers);
    let mut buffers: Vec<(Bufs, Vec<Expansion>)> = Vec::new();
    while i < b.g.states.len() {
        // Bound the high-water mark of the reusable expansion buffers.
        let batch_end = b.g.states.len().min(i + 2048 * workers);
        let mut cx = b.ctx(stopped);
        // Choosing steps asks whether they lead to states known already.
        cx.lookup = workers > 1 || cx.plan.is_some();
        cx.stop = opts.stop.as_ref();
        let g = &b.g;
        const RUN: usize = 32;
        let n = (i..batch_end).len().div_ceil(RUN);
        buffers.resize_with(n.max(buffers.len()), Default::default);
        let runs = &mut buffers[..n];
        pool.for_each_mut(runs, |r, (bufs, xs)| {
            let from = i + r * RUN;
            let range = from..batch_end.min(from + RUN);
            xs.reserve(range.len());
            expand_run(m, g, range, &cx, bufs, |x| xs.push(x));
        });
        let cut = !stopped && cx.stopped.into_inner();
        if cut && opts.disk.is_some() {
            // A checkpoint needs every state before it to be expanded, and no
            // other. The rest of the batch is done again, now or by a later run.
            drop_after_cut(runs);
        }
        let numbered = if workers > 1 {
            b.number_new(runs, &mut pool)
        } else {
            Vec::new()
        };
        let serial = numbered.is_empty();
        // When all targets have numbers and adding this batch cannot hit
        // the state bound, resolve edges in parallel in their original slots.
        if !serial {
            if let Some(jobs) = Bufs::plan_edges(runs, m.units.len()) {
                pool.for_each_with(
                    runs,
                    jobs,
                    |r, (bufs, xs)| {
                        bufs.prepare_edges(xs, &numbered, i + r * RUN, m.units.len());
                    },
                    || {},
                );
            }
        }
        let mut numbered = numbered.iter();
        for (bufs, xs) in runs {
            if bufs.prepared {
                // This run consumed its own slice during parallel preparation.
                // Append parents in run order, then let absorb handle watches,
                // state conditions, deadlocks and errors as in the serial path.
                numbered = numbered.as_slice()[bufs.unresolved.len()..].iter();
                for (id, &[from, _, _]) in (b.g.parent.len() as u32..).zip(&bufs.parents) {
                    b.g.push_depth(id, b.g.depth(from) + 1);
                }
                b.g.parent.extend_from_slice(&bufs.parents);
                for (count, &n) in b.fired.iter_mut().zip(&bufs.fired) {
                    *count += n;
                }
            } else if serial {
                for sc in bufs.unresolved.iter().take(8) {
                    b.g.states.prefetch(sc.hash);
                }
            }
            for x in xs.drain(..) {
                let first_edge = b.g.next_step();
                let expanded = b.absorb(i as u32, x, bufs, &mut numbered);
                if b.g.complete {
                    b.g.edge_start.push(first_edge);
                    b.g.expanded.push(expanded);
                }
                i += 1;
            }

            bufs.clear();
        }
        // Small graphs keep their steps for the report.
        if b.g.complete && !keep_steps && b.g.states.len() > crate::report::MAX_GRAPH_STATES {
            b.g.drop_steps();
        }
        #[cfg(unix)]
        b.g.settle();
        b.progress(opts, i);
        let left = !stopped && i < b.g.states.len();
        let stop = cut || left && opts.stop.as_ref().is_some_and(|s| s());
        #[cfg(unix)]
        if let Some(c) = &mut disk {
            if !stopped && (stop || c.due()) {
                c.save(&b, i);
            }
        }
        if stop {
            // Out of time: the rest is only evaluated, not expanded.
            stopped = true;
            b.limits.time = true;
        }
    }
    if b.g.complete {
        b.g.edge_start.push(b.g.next_step());
    }
    #[cfg_attr(not(unix), allow(unused_mut))]
    let (mut ex, early) = b.finish(workers);
    #[cfg(unix)]
    if let Some(c) = disk {
        ex.notes.splice(0..0, c.notes);
    }
    Ok((ex, early))
}

/// Leaves only what was found before the first state that was not expanded for
/// lack of time.
fn drop_after_cut(runs: &mut [(Bufs, Vec<Expansion>)]) {
    let mut cut = false;
    for (bufs, xs) in runs {
        if cut {
            bufs.clear();
            xs.clear();
        } else if let Some(at) = xs.iter().position(|x| x.expand == Expand::Stopped) {
            // One worker took the run in order, so nothing after it has steps.
            xs.truncate(at);
            cut = true;
        }
    }
}

/// Writing checkpoints for [`explore_with`].
#[cfg(unix)]
struct Checkpoints<'o> {
    d: &'o DiskOptions,
    last: std::time::Instant,
    notes: Vec<String>,
    failed: bool,
}

#[cfg(unix)]
impl<'o> Checkpoints<'o> {
    /// A new run keeping its states in `d.dir`, or one resumed from the
    /// checkpoint there; also returns how many states are expanded.
    fn start<'m>(
        m: &'m Model,
        init: Vec<Vec<Value>>,
        d: &'o DiskOptions,
        all_steps: bool,
    ) -> Result<(Builder<'m>, usize, Checkpoints<'o>), String> {
        let dir = &d.dir;
        let checkpoint = dir.join(crate::checkpoint::FILE);
        let mut c = Checkpoints {
            d,
            last: std::time::Instant::now(),
            notes: vec![],
            failed: false,
        };
        if d.resume {
            let err =
                |e: std::io::Error| format!("cannot resume from {}: {e}", checkpoint.display());
            let open = || std::fs::File::open(&checkpoint).map(std::io::BufReader::new);
            let claim = crate::disk::claim(dir).map_err(err)?;
            crate::checkpoint::verify(open().map_err(err)?).map_err(err)?;
            let (mut b, done) =
                Builder::load(m, init, &mut In(open().map_err(err)?), d.model, dir).map_err(err)?;
            c.notes.push(match done {
                0 => {
                    "started over, because the earlier run had not saved any explored states".into()
                }
                _ => format!(
                    "resumed from a checkpoint with {} states, {} of them explored",
                    crate::report::group(b.g.states.len()),
                    crate::report::group(done)
                ),
            });
            b.g.claim = Some(claim);
            return Ok((b, done, c));
        }
        let err = |e: std::io::Error| format!("cannot keep states in {}: {e}", dir.display());
        std::fs::create_dir_all(dir).map_err(err)?;
        let claim = crate::disk::claim(dir).map_err(err)?;
        // An older checkpoint no longer matches the other files, some of
        // which this run may not write.
        let old = [crate::store::VIEWS, STEPS, FIRST_STEPS].map(|name| dir.join(name));
        for path in old.iter().chain([&checkpoint]) {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(err(e)),
                _ => {}
            }
        }
        let mut b = Builder::new(m, init);
        let steps = b.keep_steps || all_steps;
        b.g.store_in(dir, steps).map_err(err)?;
        b.g.claim = Some(claim);
        // Even a run that ends before a checkpoint is due can be resumed.
        c.save(&b, 0);
        Ok((b, 0, c))
    }

    fn due(&self) -> bool {
        self.last.elapsed() >= self.d.every
    }

    /// Writes a checkpoint (to a new file, then renamed over the old one, so
    /// a crash while writing leaves the previous one).
    fn save(&mut self, b: &Builder, done: usize) {
        let tmp = self.d.dir.join("checkpoint.tmp");
        let write = || -> std::io::Result<()> {
            let f = std::fs::File::create(&tmp)?;
            let mut o = Out::new(std::io::BufWriter::with_capacity(1 << 20, f));
            b.save(&mut o, self.d.model, done)?;
            let f = o.finish()?.into_inner().map_err(|e| e.into_error())?;
            f.sync_all()?;
            std::fs::rename(&tmp, self.d.dir.join(crate::checkpoint::FILE))
        };
        if let Err(e) = write() {
            let _ = std::fs::remove_file(&tmp);
            if !self.failed {
                self.notes
                    .push(format!("a checkpoint could not be written: {e}"));
                self.failed = true;
            }
        }
        self.last = std::time::Instant::now();
    }
}

/// A small, fast random number generator (SplitMix64), so simulations are
/// reproducible from their seed on every platform.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (`n > 0`).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_u64() as u128 * n as u128) >> 64) as usize
    }

    /// The place of one of `shares`, each as often as its size says. With
    /// equal ones it is that of [`Rng::below`].
    fn weighted(&mut self, shares: &[f64]) -> usize {
        // The 53 bits that an `f64` holds, from 0 up to but not including 1.
        place((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64, shares)
    }
}

/// Where `part` of the way through `shares`, put one after the other, is.
fn place(part: f64, shares: &[f64]) -> usize {
    let mut left = part * shares.iter().sum::<f64>();
    let at = shares.iter().position(|share| {
        left -= share;
        left < 0.0
    });
    // Rounding may leave a little after the last one.
    at.unwrap_or(shares.len() - 1)
}

/// One step of a simulated run: the state (encoded, with its view length
/// and hash) and what expanding it found.
struct RunStep {
    bytes: Vec<u8>,
    view: usize,
    hash: u64,
    x: Expansion,
    bufs: Bufs,
}

/// Simulated run number `r`: from a random initial state, a random step at a
/// time, until `max depth` steps, a state with no steps, or an error.
fn walk(m: &Model, init: &[State], cx: &Ctx, seed: u64, r: usize, depth: usize) -> Vec<RunStep> {
    let mut rng = Rng::new(seed ^ (r as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let mut s: Vec<Value> = init[rng.below(init.len())].to_vec();
    // The same representative as `Builder::new` stored. That of a
    // representative can be another one, so `init` may hold others.
    if let Some(sym) = &m.symmetry {
        s = sym.canon(s);
    }
    let mut out = Vec::new();
    for d in 0..=depth {
        let mut bytes = Vec::new();
        let mut ends = Vec::new();
        let view = crate::store::encode_slots(&s, cx.layout, &mut bytes, &mut ends);
        let hash = crate::store::hash(&bytes[..view]);
        let parent = crate::store::SlotBytes::new(&s, cx.layout, &bytes, &ends);
        let mut bufs = Bufs::default();
        let x = expand_state(
            m,
            &s,
            &parent,
            (0, d as u32),
            cx,
            &mut bufs,
            &mut Vec::new(),
        );
        let next = (!x.succs.is_empty() && x.error.is_none()).then(|| {
            let index = x.succs.start + rng.weighted(&bufs.shares[x.succs.clone()]);
            crate::store::decode(bufs.encoding(index), cx.layout)
        });
        out.push(RunStep {
            bytes,
            view,
            hash,
            x,
            bufs,
        });
        match next {
            Some(n) => s = n,
            None => break,
        }
    }
    out
}

/// `engine simulate`: random runs instead of every state. The runs are
/// computed on the workers (run `r` from a generator seeded by the seed and
/// `r`, so results do not depend on the number of workers) and merged in
/// order into a graph of the states they visited. Every visited state is
/// expanded fully, so each failure found is real: a path to a bad state, a
/// state with no steps, a cycle every one of whose states had all its
/// steps explored. A pass only means no run found a failure.
pub fn simulate(
    m: &Model,
    init: Vec<Vec<Value>>,
    opts: &Options,
) -> (Exploration, Vec<Vec<Early>>) {
    let workers = opts.workers.max(1);
    let starts: Vec<State> = init.iter().map(|s| State::from(s.as_slice())).collect();
    let mut b = Builder::new(m, init);
    let depth = m.settings.max_depth.unwrap_or(DEFAULT_SIM_DEPTH);
    let runs = m.settings.runs;
    // Steps of each state, once expanded.
    let mut out: Vec<Option<Vec<Edge>>> = Vec::new();
    let mut done = 0;
    // Runs stop at `depth` steps.
    let mut ms = m.clone();
    ms.settings.max_depth = Some(depth);
    let ms = &ms;
    while done < runs && !starts.is_empty() {
        let batch = (runs - done).min(16 * workers);
        let mut cx = b.ctx(false);
        cx.stop = opts.stop.as_ref();
        cx.shares = true;
        let walks = par_map(workers, batch, 1, |k| {
            walk(ms, &starts, &cx, m.settings.seed, done + k, depth)
        });
        drop(cx);
        // A run that was cut ends in a state that was not expanded.
        done += walks
            .iter()
            .filter(|run| run.last().is_some_and(|s| s.x.expand != Expand::Stopped))
            .count();
        'merge: for run in walks {
            for step in run {
                if b.limits.max_states {
                    break 'merge;
                }
                // The first state is initial; every later one was added as a
                // successor when the state before it was expanded.
                let (id, new) = b.g.states.insert(&step.bytes, step.view, step.hash);
                assert!(!new, "a run only visits states already found");
                out.resize(b.g.states.len(), None);
                if out[id as usize].is_none() {
                    let (mut x, mut bufs) = (step.x, step.bufs);
                    if x.expand == Expand::Depth {
                        // The run's last state (runs are cut only at
                        // `depth`): evaluated, not a search limit.
                        x.expand = Expand::Stopped;
                    }
                    if b.absorb(id, x, &mut bufs, &mut [].iter()) {
                        out.resize(b.g.states.len(), None);
                        // Simulation visits states out of order. Stage each
                        // edge list until the final pass in state order.
                        out[id as usize] = Some(std::mem::take(&mut b.g.edges).into_vec());
                    }
                }
            }
        }
        b.progress(opts, b.g.states.len());
        if b.limits.max_states || opts.stop.as_ref().is_some_and(|s| s()) {
            b.limits.time |= !b.limits.max_states;
            break;
        }
    }
    // States found but never visited by a run: evaluate their watches and
    // conditions too.
    let n = b.g.states.len();
    out.resize(n, None);
    let todo: Vec<u32> = (0..n as u32)
        .filter(|&s| out[s as usize].is_none())
        .collect();
    let cx = b.ctx(true);
    let g = &b.g;
    let rest = par_map(workers, todo.len(), 32, |k| {
        let mut bufs = Bufs::default();
        (expand_stored(m, g, todo[k], &cx, &mut bufs), bufs)
    });
    drop(cx);
    for (s, (x, mut bufs)) in todo.into_iter().zip(rest) {
        b.absorb(s, x, &mut bufs, &mut [].iter());
    }
    for edges in out {
        b.g.edge_start.push(b.g.next_step());
        b.g.expanded.push(edges.is_some());
        b.g.edges.extend_from_slice(&edges.unwrap_or_default());
    }
    b.g.edge_start.push(b.g.next_step());
    b.g.cut.sort_unstable();
    b.limits.runs = Some(done);
    b.finish(workers)
}

/// `always possible P`: from every explored state some path reaches P.
/// `key` names the property instance (its condition was evaluated during
/// the exploration).
pub fn always_possible(ex: &Exploration, key: (usize, usize)) -> Verdict {
    let g = &ex.graph;
    let n = g.states.len();
    let c = ex.conds.of[&key][0].expect("the condition looks only at states");
    let mut good = vec![false; n];
    let mut queue = VecDeque::new();
    for (s, good) in good.iter_mut().enumerate() {
        let ok = match ex.conds.value(c, s as u32) {
            Ok(b) => b,
            Err(e) => {
                let mut t = Trace::from_path(g, &g.path_to(s as u32));
                t.failure = Some(e.message.clone());
                return Verdict::Fails(t);
            }
        };
        // States whose successors were not explored might still reach P.
        if ok || !g.expanded[s] {
            *good = true;
            queue.push_back(s as u32);
        }
    }
    if queue.len() == n {
        return Verdict::Holds;
    }
    // Only unknown predecessors can become good. Count their edges, then
    // fill backwards so the end offsets become starts without a second array.
    let mut rstart = vec![0u32; n + 1];
    for (s, &known) in good.iter().enumerate() {
        if !known {
            for e in g.out(s as u32) {
                rstart[e.to as usize] += 1;
            }
        }
    }
    for i in 0..n {
        rstart[i + 1] += rstart[i];
    }
    let mut rev = vec![0u32; rstart[n] as usize];
    for (s, &known) in good.iter().enumerate().rev() {
        if !known {
            for e in g.out(s as u32) {
                let offset = &mut rstart[e.to as usize];
                *offset -= 1;
                rev[*offset as usize] = s as u32;
            }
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

/// The value of an expression in a state.
fn state_value(m: &Model, e: &E, frame: usize, s: &[Value]) -> Result<Value, EvalError> {
    eval(&Env::new(m, s), e, &mut vec![Value::None; frame])
}

/// Why `conserved` fails at a step that changes the value.
fn changed(m: &Model, from: &Value, to: &Value) -> String {
    format!(
        "this step changes the value from {} to {}",
        m.show(from),
        m.show(to)
    )
}

/// [`conserved`] for a graph without its steps, where the value is the same
/// in all initial states. A state with another value was then first reached
/// by a step that changes it. The first such state (or one where the value
/// cannot be worked out) also comes from the first such step, since states
/// are numbered in the order of the steps that found them.
fn conserved_from_start(
    m: &Model,
    ex: &Exploration,
    e: &E,
    frame: usize,
    workers: usize,
) -> Verdict {
    let g = &ex.graph;
    let value = |s: u32| state_value(m, e, frame, &g.state(s));
    let start = value(0).expect("it was worked out before the search");
    let same = par_map(workers, g.states.len(), 256, |s| {
        value(s as u32).is_ok_and(|v| v == start)
    });
    let Some(s) = same.iter().position(|same| !same) else {
        return Verdict::Holds;
    };
    let s = s as u32;
    let mut t = Trace::from_path(g, &g.path_to(s));
    t.failure = Some(match value(s) {
        Ok(v) => changed(m, &start, &v),
        Err(err) => err.message,
    });
    Verdict::Fails(t)
}

/// `conserved e`: no step changes the value.
/// `workers` threads evaluate the expression.
pub fn conserved(m: &Model, ex: &Exploration, e: &E, frame: usize, workers: usize) -> Verdict {
    let g = &ex.graph;
    if !g.complete {
        return conserved_from_start(m, ex, e, frame, workers);
    }
    let value = |s: &[Value]| state_value(m, e, frame, s);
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
                t.failure = Some(changed(m, val(s), val(edge.to as usize)));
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
        state: state.into(),
        prev,
        me: None,
        events,
        progress,
        int_bound: m.settings.int_bound,
        depth: Cell::new(0),
        reads: None,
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
            Link::Without(w, _) => !step_matches(m, w, &mut frame, prev, state, events, progress)?,
        };
        if keep {
            out |= 1 << i;
        }
    }
    Ok(out)
}

/// Searches for the shortest run containing the pattern.
pub fn find_pattern(m: &Model, ex: &Exploration, p: &Pattern) -> Result<Option<Trace>, EvalError> {
    Ok(follow_pattern(m, ex, p)?.ok())
}

/// How far runs get in a pattern that none completes.
pub(crate) struct Partly {
    /// How many events some run gets to.
    pub events: usize,
    /// The states after the last of them, or later in its run.
    pub states: Vec<u32>,
}

/// As [`find_pattern`]; without such a run, how far some run gets.
pub(crate) fn follow_pattern(
    m: &Model,
    ex: &Exploration,
    p: &Pattern,
) -> Result<Result<Trace, Partly>, EvalError> {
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
            return Ok(Ok(Trace::from_path(g, &path)));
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
    // Bit `i` says that a run got to the first `i + 1` events.
    let got = nodes.iter().fold(0, |got, (_, mask, _, _)| got | mask);
    let events = (u64::BITS - got.leading_zeros()) as usize;
    let there = nodes
        .iter()
        .filter(|(_, mask, _, _)| mask.leading_zeros() == got.leading_zeros());
    Ok(Err(Partly {
        events,
        states: there.map(|(s, _, _, _)| *s).collect(),
    }))
}

/// Whether `event` happens in some step after one of the states `from`.
pub(crate) fn happens_after(
    m: &Model,
    ex: &Exploration,
    event: &EventPat,
    frame: usize,
    from: &[u32],
) -> Result<bool, EvalError> {
    let g = &ex.graph;
    let mut frame = vec![Value::None; frame.max(1)];
    let mut seen = vec![false; g.states.len()];
    let mut todo = from.to_vec();
    while let Some(s) = todo.pop() {
        if std::mem::replace(&mut seen[s as usize], true) {
            continue;
        }
        let state = g.state(s);
        for e in g.out(s).iter().filter(|e| e.unit != STUTTER) {
            let (events, progress) = &g.events[e.ev as usize];
            let to = g.state(e.to);
            if step_matches(m, event, &mut frame, &state, &to, events, *progress)? {
                return Ok(true);
            }
            todo.push(e.to);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_core::ast::{BinaryOp, QuantKind};
    use qedo_core::Span;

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

    #[test]
    fn too_many_initial_states() {
        let count = |copies: usize, more: &str| {
            let src = format!("actor P count {copies}:\n    var v: 0..3 = any\n{more}");
            let ast = qedo_core::parse(&src).model;
            let m = crate::compile::compile(&src, &ast);
            initial_states(&m.expect("a model")[0])
                .map(|states| states.len())
                .map_err(|e| e.0.message)
        };
        let error = |n: &str| {
            let error = "initial states, more than the limit of 5000000";
            Err(format!("there are {n} {error}"))
        };
        assert_eq!(count(3, ""), Ok(64));
        assert_eq!(count(12, ""), error("16777216"));
        // As many as the limit are fine.
        let limit = "check:\n    max states 64\n";
        assert_eq!(count(3, limit), Ok(64));
        // 2 to the power of 128, which is one more than the largest number.
        assert_eq!(count(64, ""), error("over 10^38"));
        assert_eq!(count(64, "var gone: 0..1 = any of {}\n"), Ok(0));
    }

    /// Each form is step-sensitive exactly when one of its parts is, wherever
    /// that part sits.
    #[test]
    fn step_sensitive_looks_into_every_part() {
        assert!(!step_sensitive(&[], &lit()));
        assert!(step_sensitive(&[], &was()));
        for (x, y) in [(was(), lit()), (lit(), was())] {
            assert!(step_sensitive(
                &[],
                &e(K::Binary(BinaryOp::And, b(x.clone()), b(y.clone())))
            ));
            assert!(step_sensitive(
                &[],
                &e(K::Index(b(x.clone()), b(y.clone())))
            ));
            assert!(step_sensitive(
                &[],
                &e(K::MapLit(vec![(x.clone(), y.clone())]))
            ));
        }
        assert!(!step_sensitive(
            &[],
            &e(K::Binary(BinaryOp::And, b(lit()), b(lit())))
        ));
        for c in [
            e(K::Cond(b(was()), b(lit()), b(lit()))),
            e(K::Cond(b(lit()), b(was()), b(lit()))),
            e(K::Cond(b(lit()), b(lit()), b(was()))),
        ] {
            assert!(step_sensitive(&[], &c));
        }
        assert!(!step_sensitive(
            &[],
            &e(K::Cond(b(lit()), b(lit()), b(lit())))
        ));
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
        assert!(step_sensitive(&[], &comp(was(), None, lit(), None)));
        assert!(step_sensitive(&[], &comp(lit(), Some(was()), lit(), None)));
        assert!(step_sensitive(&[], &comp(lit(), None, was(), None)));
        assert!(step_sensitive(&[], &comp(lit(), None, lit(), Some(was()))));
        assert!(!step_sensitive(
            &[],
            &comp(lit(), Some(lit()), lit(), Some(lit()))
        ));
        let quant = |domain: E, filter: Option<E>, body: E| {
            e(K::Quant {
                kind: QuantKind::All,
                binds: vec![],
                domain: b(domain),
                filter: filter.map(b),
                body: b(body),
            })
        };
        assert!(step_sensitive(&[], &quant(was(), None, lit())));
        assert!(step_sensitive(&[], &quant(lit(), Some(was()), lit())));
        assert!(step_sensitive(&[], &quant(lit(), None, was())));
        assert!(!step_sensitive(&[], &quant(lit(), Some(lit()), lit())));
        // Definitions, called directly or through others, once or in a circle.
        let def = |body: E| Def {
            name: String::new(),
            params: 0,
            frame: 0,
            names: vec![],
            body,
        };
        let call = |i: u32| e(K::Call(i, vec![]));
        let defs = [def(was()), def(call(0)), def(call(2)), def(lit())];
        let of = [0, 1, 2, 3].map(|i| step_sensitive(&defs, &call(i)));
        assert_eq!(of, [true, true, false, false]);
        let of = [0, 1, 2, 3].map(|i| state_free(&defs, &call(i)));
        assert_eq!(of, [false, false, true, true]);
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use std::sync::Mutex;

    fn model(src: &str) -> Model {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        crate::compile::compile(src, &parsed.model)
            .expect("compiles")
            .remove(0)
    }

    const COUNTER: &str = "var x: 0..200 = 0\nvar y: 0..3 = 0\naction Up:\n    when x < 200\n    x += 1\naction Spin:\n    y = (y + 1) mod 4\nexpect \"small\": always x <= 200\n";

    #[test]
    fn map_domains_iterate_keys_and_bind_every_pair() {
        use qedo_core::ast::{BinaryOp, QuantKind};
        let m = model(COUNTER);
        let env = Env::new(&m, &[]);
        let span = qedo_core::Span::default();
        let domain = Value::map([
            (Value::Int(2), Value::Bool(true)),
            (Value::Int(1), Value::Bool(false)),
        ]);
        assert_eq!(
            eval::elements(&env, &domain, span).unwrap(),
            [Value::Int(1), Value::Int(2)]
        );
        let expr = |k| Box::new(E::new(k, span));
        let count = expr(K::Quant {
            kind: QuantKind::Count,
            binds: vec![0, 1],
            domain: expr(K::Lit(domain)),
            filter: None,
            body: expr(K::Binary(
                BinaryOp::Ne,
                expr(K::Local(0)),
                expr(K::Local(1)),
            )),
        });
        assert_eq!(eval(&env, &count, &mut Vec::new()).unwrap(), Value::Int(2));
    }

    #[test]
    fn folded_collections_are_borrowed_only_for_valid_zero_argument_calls() {
        use std::borrow::Cow;
        let e = |kind| E::new(kind, qedo_core::Span::default());
        let mut m = model(COUNTER);
        let id = m.defs.len() as u32;
        m.defs.push(Def {
            name: "items".into(),
            params: 0,
            frame: 0,
            names: vec![],
            body: e(K::Lit(Value::list(vec![Value::Int(42)]))),
        });
        let env = Env::new(&m, &[]);
        let call = e(K::Call(id, vec![]));
        let mut frame = Vec::new();
        assert!(matches!(
            eval::eval_ref(&env, &call, &mut frame),
            Ok(Cow::Borrowed(Value::List(_)))
        ));
        env.depth.set(201);
        assert!(eval::eval_ref(&env, &call, &mut frame).is_err());
        // A literal body still has to evaluate its arguments.
        m.defs[id as usize].params = 1;
        let env = Env::new(&m, &[]);
        let call = e(K::Call(id, vec![e(K::Me)]));
        assert!(eval::eval_ref(&env, &call, &mut frame).is_err());
    }

    #[test]
    fn edge_plan_bounds_scratch_space_and_worker_wakeups() {
        let mut runs = Vec::new();
        runs.resize_with(64, Default::default);
        assert_eq!(Bufs::plan_edges(&mut runs[..63], 1), None);
        assert_eq!(Bufs::plan_edges(&mut runs, 65), None);
        assert_eq!(Bufs::plan_edges(&mut runs, 64), Some(0));
        for (b, _) in &mut runs {
            b.succs.resize(
                512,
                Edge {
                    to: 0,
                    unit: 0,
                    ev: 0,
                },
            );
            b.unresolved.push(Unresolved {
                end: 1,
                view: 1,
                hash: 0,
            });
        }
        assert_eq!(Bufs::plan_edges(&mut runs, 64), Some(2));
        assert_eq!(runs[63].0.cursor, 63);
        runs[0].0.succs.pop();
        assert_eq!(Bufs::plan_edges(&mut runs, 1), Some(1));
    }

    #[test]
    fn deferred_events_and_step_hits_each_require_ordered_absorption() {
        let mut bufs = Bufs::default();
        bufs.pending.push((0, 0, Default::default(), false));
        bufs.prepare_edges(&mut [], &[], 0, 0);
        assert!(!bufs.prepared);
        bufs.clear();
        bufs.step_hits.push((0, Box::new([(0, Hit::Triggered)])));
        bufs.prepare_edges(&mut [], &[], 0, 0);
        assert!(!bufs.prepared);
        bufs.clear();
        bufs.prepare_edges(&mut [], &[], 0, 0);
        assert!(bufs.prepared);
    }

    #[test]
    fn field_assignment_errors_keep_the_full_path() {
        let m = model(
            "type Point = { x: 0..1 }\n\
             var p: Point = Point { x: 0 }\n\
             action Overflow:\n    p.x = 3\n",
        );
        let (ex, _) = explore(&m, initial_states(&m).unwrap());
        let (_, _, error) = ex.runtime_error.unwrap();
        assert_eq!(error.message, "`p.x` would become 3; its type is 0..1");
    }

    #[test]
    fn assignment_error_keeps_the_evaluated_index() {
        let m = model(
            "var hits: map 1..2 to 0..1 = map i in 1..2: 0\n\
             action Overflow:\n    let i = 2\n    hits[i] = 3\n",
        );
        let (ex, _) = explore(&m, initial_states(&m).unwrap());
        let (_, _, error) = ex.runtime_error.unwrap();
        assert_eq!(error.message, "`hits[2]` would become 3; its type is 0..1");
    }

    #[test]
    fn forked_loops_keep_independent_tails_in_discovery_order() {
        let m = model(
            "var x: 0..9999 = 0\n\
             action Expand:\n    when x == 0\n    for i in [1, 2]:\n        pick j from {3, 4}\n        x = x * 100 + i * 10 + j\n",
        );
        let (ex, _) = explore(&m, initial_states(&m).unwrap());
        let g = &ex.graph;
        let reached: Vec<_> = g.out(0).iter().map(|e| g.state(e.to)[0].clone()).collect();
        assert_eq!(reached, [1323, 1324, 1423, 1424].map(Value::Int));
    }

    #[test]
    fn random_numbers_are_reproducible() {
        let mut r = Rng::new(42);
        let first: Vec<u64> = (0..3).map(|_| r.next_u64()).collect();
        let mut again = Rng::new(42);
        assert_eq!(first, (0..3).map(|_| again.next_u64()).collect::<Vec<_>>());
        assert_eq!(first, PRINTED.to_vec());
        let mut r = Rng::new(7);
        for n in [1, 2, 3, 10, 1000] {
            for _ in 0..50 {
                assert!(r.below(n) < n);
            }
        }
    }

    const PRINTED: [u64; 3] = [
        13679457532755275413,
        2949826092126892291,
        5139283748462763858,
    ];

    #[test]
    fn limits_say_whether_anything_was_cut() {
        assert!(!Limits::default().any());
        assert!(Limits {
            runs: Some(3),
            ..Limits::default()
        }
        .any());
        assert!(Limits {
            time: true,
            ..Limits::default()
        }
        .any());
    }

    #[test]
    fn options_show_their_workers() {
        let o = Options {
            workers: 3,
            ..Options::default()
        };
        assert!(format!("{o:?}").contains("workers: 3"));
    }

    /// The first batch of COUNTER: its one state has two new successors.
    fn first_batch(m: &Model, stopped: bool) -> Vec<(u32, bool)> {
        let mut b = Builder::new(m, initial_states(m).unwrap());
        let cx = b.ctx(stopped);
        let mut bufs = Bufs::default();
        let x = expand_stored(m, &b.g, 0, &cx, &mut bufs);
        drop(cx);
        let result = b.number_new(&[(bufs, vec![x])], &mut crate::workers::Workers::new(2));
        assert_eq!(b.batch.capacity(), 0, "small batches need no shard scratch");
        result
    }

    #[test]
    fn new_states_are_numbered_by_batch_unless_the_limit_is_near() {
        let mut m = model(COUNTER);
        assert_eq!(first_batch(&m, false), vec![(1, true), (2, true)]);
        // States that are not expanded add nothing.
        assert_eq!(first_batch(&m, true), vec![]);
        // One stored and two found reach a limit of 3: numbered one by one.
        m.settings.max_states = 3;
        assert_eq!(first_batch(&m, false), vec![]);
        m.settings.max_states = 4;
        assert_eq!(first_batch(&m, false).len(), 2);
    }

    #[test]
    fn parallel_repeats_keep_serial_numbering_at_the_limit() {
        // Every layer has back edges and many ways to reach each new state.
        // Middle layers are wide enough to exercise parallel insertion.
        let mut m = model(
            "var bits: map 1..14 to bool = map i in 1..14: false\n\
             action Flip(i: 1..14):\n    bits[i] = not bits[i]\n",
        );
        for limit in [17, 1500, 10000, 100000] {
            m.settings.max_states = limit;
            let run = |workers| {
                let opts = Options {
                    workers,
                    ..Default::default()
                };
                explore_with(&m, initial_states(&m).unwrap(), &opts)
                    .unwrap()
                    .0
            };
            let serial = run(1);
            let parallel = run(3);
            assert_eq!(serial.fired, parallel.fired);
            let a = &serial.graph;
            let b = &parallel.graph;
            assert_eq!(a.events, b.events);
            assert_eq!(a.depths, b.depths);
            assert_eq!(a.states.len(), b.states.len());
            assert_eq!(a.parent, b.parent);
            assert_eq!(a.expanded, b.expanded);
            assert_eq!(a.cut, b.cut);
            assert_eq!(a.edge_start, b.edge_start);
            assert_eq!(a.edges, b.edges);
            for i in 0..a.states.len() as u32 {
                assert_eq!(a.states.bytes(i), b.states.bytes(i));
            }
        }
    }

    #[test]
    fn always_possible_propagates_through_unknown_predecessors() {
        for condition in ["x == 200", "x <= 200"] {
            let m = model(&format!(
                "{COUNTER}expect \"reachable\": always possible {condition}\n"
            ));
            let (ex, _) = explore(&m, initial_states(&m).unwrap());
            assert!(matches!(always_possible(&ex, (1, 0)), Verdict::Holds));
        }
    }

    #[test]
    fn graph_memory_counts_every_part() {
        // The last step leaves the `int` range, so it is kept as cut.
        let m = model("var n: int = 0\naction Up:\n    n = n + 1\n");
        let (ex, _) = explore(&m, initial_states(&m).unwrap());
        let g = &ex.graph;
        assert_eq!(g.cut, [(8, 0, false)]);
        assert_eq!(
            g.memory(),
            g.states.memory()
                + g.depths.capacity() * 8
                + g.parent.memory()
                + g.edge_start.memory()
                + g.edges.memory()
                + g.expanded.capacity()
                + g.cut.capacity() * 12
        );
    }

    /// Explores with and without storing every step.
    fn both(m: &Model) -> [Exploration; 2] {
        [true, false].map(|all_steps| {
            let opts = Options {
                all_steps,
                ..Options::default()
            };
            explore_with(m, initial_states(m).unwrap(), &opts)
                .unwrap()
                .0
        })
    }

    #[test]
    fn steps_are_stored_only_for_rules_that_follow_them() {
        let with = |n: u32, rules: &str| {
            let m = model(&format!(
                "var x: 0..{n} = 0\naction Up:\n    when x < {n}\n    x += 1\n{rules}"
            ));
            let [all, some] = both(&m);
            assert!(all.graph.complete);
            assert_eq!(all.graph.edges.len(), n as usize + 1);
            assert_eq!(
                (all.graph.steps, some.graph.steps),
                (n as usize, n as usize)
            );
            some.graph
        };
        let g = with(
            200,
            "expect \"a\": always x >= was x\nexpect \"b\": possible x == 9\n",
        );
        assert!(!g.complete);
        assert_eq!((g.edges.len(), g.edge_start.memory()), (0, 0));
        assert!(
            g.edges.memory() < 1000,
            "only room for the steps of a state"
        );
        assert_eq!((g.expanded.capacity(), g.cut.capacity()), (0, 0));
        assert_eq!((g.depth(0), g.depth(200)), (0, 200));
        assert!(!with(200, "expect \"c\": conserved x - x\n").complete);
        for rule in [
            "always possible x == 9",
            "eventually x == 9",
            "never (Up then Up)",
            "conserved x / x",
        ] {
            assert!(
                with(200, &format!("expect \"r\": {rule}\n")).complete,
                "{rule}"
            );
        }
        // Up to 64 states, the steps are kept for the report.
        assert!(with(63, "").complete);
        assert!(!with(64, "").complete);
        // Runs that start with different values need the steps.
        let m = model("var x: 0..99 = any\naction Same:\n    x = x\nexpect \"c\": conserved x\n");
        assert!(both(&m)[1].graph.complete);
    }

    #[test]
    #[should_panic(expected = "the steps were not stored")]
    fn asking_for_steps_that_were_not_stored_panics() {
        let m = model("var x: 0..99 = 0\naction Up:\n    when x < 99\n    x += 1\n");
        both(&m)[1].graph.out(0);
    }

    #[test]
    fn depths_are_the_same_as_shortest_paths() {
        let m = model(COUNTER);
        for ex in both(&m) {
            for s in 0..ex.graph.states.len() as u32 {
                assert_eq!(ex.graph.depth(s) as usize, ex.graph.path_to(s).len() - 1);
            }
        }
    }

    /// `conserved` gives the same verdict and trace without the steps.
    #[test]
    fn conserved_does_not_need_the_steps() {
        let base = "var x: 0..99 = 0\nvar y: 0..99 = 0\naction X:\n    when x < 99\n    \
                    x += 1\naction Y:\n    when y < 99\n    y += 1\n";
        for (rule, shown) in [
            ("x - x", None),
            ("1 if x + y > 150 else 0", Some("from 0 to 1")),
            ("5 if x == 70 and y == 3 else 2", Some("from 2 to 5")),
            ("1 / (0 if y == 60 else 1)", Some("zero")),
        ] {
            let m = model(&format!("{base}expect \"c\": conserved {rule}\n"));
            let Check::Conserved(e) = &m.properties[0].instances[0].check else {
                panic!("not a conserved rule");
            };
            let frame = m.properties[0].instances[0].frame;
            let [all, some] = both(&m);
            assert!(!some.graph.complete);
            let want = format!("{:?}", conserved(&m, &all, e, frame, 1));
            for workers in [1, 3] {
                assert_eq!(
                    format!("{:?}", conserved(&m, &some, e, frame, workers)),
                    want
                );
            }
            match shown {
                Some(text) => assert!(want.contains(text), "{want}"),
                None => assert_eq!(want, "Holds"),
            }
        }
    }

    /// A graph kept on disk, stopped and resumed, is the graph in memory. In
    /// unit tests, lists move to disk after a few entries.
    #[cfg(unix)]
    #[test]
    fn graphs_on_disk_are_the_same() {
        let dir = crate::disk::tests::temp_dir("graph");
        let all = "expect \"back\": always possible x == 200\n";
        for (rules, workers) in [("", 1), ("", 3), (all, 1), (all, 3)] {
            let m = model(&format!("{COUNTER}{rules}"));
            let disk = |resume| DiskOptions {
                dir: dir.clone(),
                resume,
                every: std::time::Duration::from_secs(3600),
                model: 0,
            };
            let run = |resume, batches: usize| {
                let left = std::sync::atomic::AtomicUsize::new(batches);
                let opts = Options {
                    workers,
                    stop: Some(Arc::new(move || {
                        left.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) == 1
                    })),
                    disk: Some(disk(resume)),
                    ..Options::default()
                };
                let init = initial_states(&m).unwrap();
                explore_with(&m, init, &opts).unwrap().0
            };
            for name in [STEPS, FIRST_STEPS] {
                std::fs::write(dir.join(name), "from an older run").unwrap();
            }
            let on_disk = run(false, usize::MAX);
            assert_eq!(on_disk.notes.len(), 0, "{:?}", on_disk.notes);
            let init = initial_states(&m).unwrap();
            let want = explore_with(&m, init, &Options::default()).unwrap().0;
            assert_eq!(want.graph.complete, rules == all);
            assert!(on_disk.graph.parent.memory() < want.graph.parent.memory());
            for name in [STEPS, FIRST_STEPS] {
                assert_eq!(dir.join(name).exists(), rules == all);
            }
            let same = |ex: Exploration| {
                let (a, b) = (&ex.graph, &want.graph);
                assert_eq!(a.states.len(), b.states.len());
                for s in 0..a.states.len() as u32 {
                    assert_eq!(a.states.bytes(s), b.states.bytes(s));
                }
                assert_eq!((&a.parent, &a.edges), (&b.parent, &b.edges));
                assert_eq!((&a.edge_start, &a.depths), (&b.edge_start, &b.depths));
                assert_eq!((a.steps, a.complete), (b.steps, b.complete));
                assert_eq!(ex.fired, want.fired);
            };
            // No other run may write the files that this one still uses.
            let init = initial_states(&m).unwrap();
            for resume in [false, true] {
                let opts = Options {
                    disk: Some(disk(resume)),
                    ..Options::default()
                };
                let e = explore_with(&m, init.clone(), &opts).err().unwrap();
                assert!(e.contains("another run is using"), "{e}");
            }
            same(on_disk);
            // Stopped before anything is on disk, and with half of it there.
            for batches in [1, 100] {
                drop(run(false, batches));
                let used = |name| std::fs::metadata(dir.join(name)).is_ok_and(|f| f.len() > 0);
                assert_eq!(used(FOUND), batches > 1);
                for name in [STEPS, FIRST_STEPS] {
                    assert_eq!(used(name), batches > 1 && rules == all);
                }
                let resumed = run(true, usize::MAX);
                assert!(resumed.graph.states.len() > 800);
                same(resumed);
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn progress_is_reported_and_ends_with_nothing_left() {
        let m = model(COUNTER);
        let seen: Arc<Mutex<Vec<Progress>>> = Arc::default();
        let log = seen.clone();
        let opts = Options {
            workers: 1,
            progress: Some(Arc::new(move |p: &Progress| log.lock().unwrap().push(*p))),
            ..Options::default()
        };
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &opts).unwrap();
        let seen = seen.lock().unwrap();
        let last = seen.last().expect("some progress");
        assert_eq!(last.states, ex.graph.states.len());
        assert_eq!(last.queue, 0);
        assert_eq!(last.edges, ex.graph.steps);
        assert!(last.memory > 0);
        assert_eq!(last.depth, ex.max_depth);
    }

    #[test]
    fn stopping_cuts_only_unfinished_searches() {
        // Time for `n` states.
        let after = |n: usize| {
            let asked = std::sync::atomic::AtomicUsize::new(0);
            Options {
                stop: Some(Arc::new(move || asked.fetch_add(1, Ordering::Relaxed) >= n)),
                all_steps: true,
                ..Options::default()
            }
        };
        let m = model("var x: 0..1 = 0\naction A:\n    x = 0\n");
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &after(1)).unwrap();
        assert!(!ex.limits.time);
        assert_eq!(ex.graph.edges.len(), 1);
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &after(0)).unwrap();
        assert!(ex.limits.time);
        assert_eq!(ex.graph.edges.len(), 0);
        // The states of one batch are not all expanded.
        let m = model("var x: 0..99 = any\naction A:\n    x = 0\n");
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &after(7)).unwrap();
        assert!(ex.limits.time);
        assert_eq!((ex.graph.states.len(), ex.graph.edges.len()), (100, 7));
        let few = Options {
            all_steps: false,
            ..after(7)
        };
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &few).unwrap();
        assert!(ex.limits.time && !ex.graph.complete);
        assert_eq!((ex.graph.steps, ex.graph.edges.len()), (7, 0));
        // Also in a later batch, when steps are no longer stored.
        let wide = model("var x: 0..4999 = any\naction A:\n    x = 0\n");
        let later = Options {
            all_steps: false,
            ..after(4000)
        };
        let (ex, _) = explore_with(&wide, initial_states(&wide).unwrap(), &later).unwrap();
        assert!(ex.limits.time && !ex.graph.complete);
        assert!((2048..4000).contains(&ex.graph.steps), "{}", ex.graph.steps);
        let stop = after(0);
        // A bigger search is cut too.
        let m = model("var x: 0..9999 = 0\naction Up:\n    when x < 9999\n    x += 1\n");
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &stop).unwrap();
        assert!(ex.limits.time);
        assert!(ex.graph.states.len() < 10000);
    }
}

#[cfg(test)]
mod simulation_tests {
    use super::*;

    fn model(src: &str) -> Model {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut m = crate::compile::compile(src, &parsed.model)
            .expect("compiles")
            .remove(0);
        m.settings.engine = Engine::Simulate;
        m
    }

    const LINE: &str = "var x: 0..500 = 0\naction Up:\n    when x < 500\n    x += 1\n";

    #[test]
    fn runs_end_after_the_default_depth_without_a_search_limit() {
        let mut m = model(LINE);
        m.settings.runs = 1;
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &Options::default()).unwrap();
        // States 0..=100 are visited; the last is not expanded.
        assert_eq!(ex.graph.states.len(), DEFAULT_SIM_DEPTH + 1);
        assert!(!ex.limits.depth && !ex.limits.time && !ex.limits.max_states);
        assert_eq!(ex.limits.runs, Some(1));
    }

    #[test]
    fn simulation_stops_on_request_or_at_the_state_limit() {
        let mut m = model(LINE);
        m.settings.runs = 100;
        let stop = Options {
            stop: Some(Arc::new(|| true)),
            ..Options::default()
        };
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &stop).unwrap();
        assert!(ex.limits.time && !ex.limits.max_states);
        assert_eq!(ex.limits.runs, Some(0));
        // Time for one run of 100 steps, which asks once more at its end, and
        // for a part of the next one.
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let later = Options {
            stop: Some(Arc::new(move || {
                asked.fetch_add(1, Ordering::Relaxed) >= 110
            })),
            ..Options::default()
        };
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &later).unwrap();
        assert!(ex.limits.time);
        assert_eq!(ex.limits.runs, Some(1));
        assert!(ex.graph.edges.iter().any(|e| e.unit != STUTTER));
        m.settings.max_states = 10;
        let (ex, _) = explore_with(&m, initial_states(&m).unwrap(), &Options::default()).unwrap();
        assert!(ex.limits.max_states && !ex.limits.time);
        assert!(ex.limits.runs.is_some_and(|n| n < 100));
    }

    fn simulated(src: &str) -> Model {
        let mut m = model(src);
        m.settings.engine = Engine::Simulate;
        m
    }

    /// How many of 4,000 simulated runs of `src` start with a step to each
    /// value of the first variable.
    fn first_steps(src: &str) -> std::collections::BTreeMap<i64, usize> {
        let m = simulated(src);
        let init = initial_states(&m).unwrap();
        let starts: Vec<State> = init.iter().map(|s| State::from(s.as_slice())).collect();
        let b = Builder::new(&m, init);
        let mut cx = b.ctx(false);
        cx.shares = true;
        let mut out = std::collections::BTreeMap::new();
        for r in 0..4000 {
            let run = walk(&m, &starts, &cx, 1, r, 1);
            let state = crate::store::decode(&run[1].bytes, cx.layout);
            let Value::Int(v) = state[0] else {
                panic!("a number")
            };
            *out.entry(v).or_default() += 1;
        }
        out
    }

    /// Whether each value came up about as often as said, in 4,000 runs.
    fn about(src: &str, want: &[(i64, usize)]) {
        let got = first_steps(src);
        assert_eq!(got.len(), want.len(), "{src}: {got:?}");
        for (v, n) in want {
            assert!(got[v].abs_diff(*n) < 130, "{src}: {got:?}");
        }
    }

    #[test]
    fn weights_say_how_often_a_simulation_takes_a_value() {
        let go = |pick: &str| format!("var x: 0..9 = 0\naction Go:\n    {pick}\n    x = v\n");
        about(&go("pick v from {1, 2}"), &[(1, 2000), (2, 2000)]);
        about(
            &go("pick v from {1, 2} weighted {1: 9, 2: 1}"),
            &[(1, 3600), (2, 400)],
        );
        // One without a weight counts as 1.
        about(
            &go("pick v from {1, 2, 3} weighted {2: 6}"),
            &[(1, 500), (2, 3000), (3, 500)],
        );
        // Of values that come up twice, each counts.
        about(
            &go("pick v from [1, 1, 2] weighted {1: 2, 2: 4}"),
            &[(1, 2000), (2, 2000)],
        );
        // Weights of two choices multiply.
        about(
            &go("pick a from {1, 2} weighted {1: 3}\n    pick b from {0, 3} weighted {0: 3}\n    let v = a + b"),
            &[(1, 2250), (2, 750), (4, 750), (5, 250)],
        );
        // What a guard refuses is no step.
        about(
            &go("pick v from {1, 2, 3} weighted {1: 90, 2: 3}\n    when v > 1"),
            &[(2, 3000), (3, 1000)],
        );
        // A value with more steps after it does not come up more often.
        about(
            &go("pick a from {1, 2} weighted {1: 3}\n    pick b from {0, 2, 4, 6}\n    when a == 1 or b == 0\n    let v = a if a == 2 else a + b"),
            &[(1, 750), (2, 1000), (3, 750), (5, 750), (7, 750)],
        );
    }

    /// A weighted action has as many steps as without weights, whatever the
    /// size of the weights.
    #[test]
    fn weights_do_not_make_an_action_more_frequent() {
        for weights in ["", " weighted {1: 900, 2: 100}", " weighted {1: 9, 2: 1}"] {
            let src = format!(
                "var x: 0..9 = 0\naction A:\n    pick v from {{1, 2}}{weights}\n    x = v\naction B:\n    pick v from {{3, 4}}\n    x = v\n"
            );
            let got = first_steps(&src);
            assert!((got[&1] + got[&2]).abs_diff(2000) < 130, "{got:?}");
            assert!(got[&3].abs_diff(1000) < 130, "{got:?}");
        }
        // Not either when the guard leaves only a light or a heavy value.
        for weights in ["{9: 100}", "{1: 100}"] {
            about(
                &format!("var x: 0..9 = 0\naction A:\n    pick v from 1..9 weighted {weights}\n    when v == 9\n    x = v\naction B:\n    x = 3\n"),
                &[(3, 2000), (9, 2000)],
            );
        }
    }

    #[test]
    fn weights_count_in_processes_and_for_copies() {
        let copies = "type Name = ana | ben\nactor C in Name:\n    var z: 0..1 = 0\n";
        about(
            &format!("var x: 0..9 = 0\n{copies}action Go:\n    pick c from C weighted {{ana: 9}}\n    x = 1 if c == C[ana] else 2\n"),
            &[(1, 3600), (2, 400)],
        );
        about(
            "var x: 0..9 = 0\nactor P:\n    process:\n        pick v from {1, 2} weighted {1: 9}\n        x = v\n        then\n        x = 0\n",
            &[(1, 3600), (2, 400)],
        );
    }

    /// A weight counts for each value that is `==` to it, and for no other,
    /// and a note names the weights that count for none.
    #[test]
    fn weights_of_copies_and_their_names() {
        let values = ["ana", "B[ana]", "A[B[ana]]", "D[B[ana]]"];
        let others = ["ben", "B[ben]", "A[B[ben]]", "D[B[ben]]"];
        for (value, other) in values.iter().zip(others) {
            for key in values {
                let src = format!(
                    "type Name = ana | ben\nactor B in Name:\n    var y: 0..1 = 0\nactor A in B:\n    var y: 0..1 = 0\nactor D in B:\n    var y: 0..1 = 0\nvar x: 0..9 = 0\naction Go:\n    pick v from {{{value}, {other}}} weighted {{{key}: 3}}\n    x = 1\nexpect \"same\": always {value} == {key}\n"
                );
                let last = |src: &str| {
                    let m = simulated(src);
                    let state = initial_states(&m).unwrap().remove(0);
                    let mut out = vec![];
                    let go = m.units.iter().position(|u| u.owner.is_none()).unwrap();
                    crate::exec::steps(&m, &state, go, &Patience::new(&|| false), &mut out);
                    let shares: Vec<f64> = out
                        .iter()
                        .map(|s| match s {
                            Step::Next { share, .. } => *share,
                            other => panic!("{other:?}"),
                        })
                        .collect();
                    (shares, m.notes.iter().any(|n| n.contains("never takes")))
                };
                // The compiler refuses some of the rules that never hold.
                let same = crate::check(&src)
                    .is_ok_and(|r| matches!(r[0].results[0].verdict, Verdict::Holds));
                let src = src.split("expect").next().unwrap();
                let (mut shares, note) = last(src);
                shares.sort_by(f64::total_cmp);
                let want = if same { [0.5, 1.5] } else { [1.0, 1.0] };
                assert_eq!(shares, want, "{value} {key}");
                assert_eq!(note, !same, "{value} {key}");
            }
        }
    }

    /// The choice of a monitor and the one of the step before it both count.
    #[test]
    fn weights_of_monitors_and_steps_multiply() {
        let shares = shares_after(
            0,
            "var x: 0..9 = 0\naction Go:\n    pick v from {1, 2} weighted {1: 3}\n    x = v\nmonitor \"m\":\n    var y: 0..2 = 0\n    on Go:\n        pick w from {1, 2} weighted {1: 3}\n        y = w\n    on Go:\n        when y == 0\n        y = 0\n",
        );
        assert_eq!(shares, [2.25, 0.75, 0.75, 0.25]);
    }

    /// Each message that can come keeps the share of the choice before it.
    #[test]
    fn weights_count_before_a_message() {
        let shares = shares_after(
            1,
            "type M = Hi(n: 0..1)\nvar x: 0..9 = 0\nchannel c: M max 2 (reorder)\nactor P:\n    process:\n        send Hi(n: 0) on c\n        send Hi(n: 1) on c\n        then\n        pick v from {1, 2} weighted {1: 3}\n        receive Hi(n: k) from c\n        x = v\n",
        );
        assert_eq!(shares, [1.5, 1.5, 0.5, 0.5]);
    }

    /// The shares of the steps of the first unit, after it took `n` steps.
    fn shares_after(n: usize, src: &str) -> Vec<f64> {
        let m = simulated(src);
        let mut state = initial_states(&m).unwrap().remove(0);
        for _ in 0..n {
            let Some(crate::exec::Outcome::Next { state: next, .. }) =
                crate::exec::successors(&m, &state, 0).pop()
            else {
                panic!("a step")
            };
            state = next;
        }
        let mut out = vec![];
        crate::exec::steps(&m, &state, 0, &Patience::new(&|| false), &mut out);
        out.iter()
            .map(|s| match s {
                Step::Next { share, .. } => *share,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_share_is_taken_as_often_as_its_size_says() {
        let mut rng = Rng::new(3);
        let mut n = [0usize; 4];
        for _ in 0..8000 {
            n[rng.weighted(&[0.5, 1.5, 0.0, 2.0])] += 1;
        }
        assert!(n[0].abs_diff(1000) < 150, "{n:?}");
        assert!(n[1].abs_diff(3000) < 200, "{n:?}");
        assert_eq!(n[2], 0);
        for n in 1..9 {
            let mut other = rng.clone();
            assert_eq!(rng.weighted(&vec![1.0; n]), other.below(n));
        }
        // Each share has its start but not its end.
        assert_eq!(place(0.0, &[1.0, 3.0]), 0);
        assert_eq!(place(0.25, &[1.0, 3.0]), 1);
        assert_eq!(place(1.0, &[1.0, 3.0]), 1);
    }
}

#[cfg(test)]
mod patience_tests {
    use super::*;

    /// How often a search asks whether to stop, and what it finds if the
    /// answer is yes from question `n`.
    fn search(src: &str, n: usize) -> (usize, Exploration) {
        search_with(src, n, false)
    }

    fn search_with(src: &str, n: usize, skip: bool) -> (usize, Exploration) {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut m = crate::compile::compile(src, &parsed.model).expect("compiles");
        m[0].settings.skip_orders = skip;
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = asked.clone();
        let opts = Options {
            stop: Some(Arc::new(move || {
                count.fetch_add(1, Ordering::Relaxed) + 1 >= n
            })),
            all_steps: !skip,
            ..Options::default()
        };
        let init = initial_states(&m[0]).unwrap();
        let (ex, _) = explore_with(&m[0], init, &opts).unwrap();
        (asked.load(Ordering::Relaxed), ex)
    }

    #[test]
    fn long_steps_ask_whether_to_stop() {
        // One question before each state, and one for each 65
        // actions and choices in it.
        for (model, states, asks) in [
            ("action go(a: 0..62):\n    when a > 99\n", 1, 1),
            ("action go(a: 0..63):\n    when a > 99\n", 1, 2),
            ("action go(a: 0..99, b: 0..99):\n    when a > 99\n", 1, 1 + 10100 / 65),
            (
                "action go:\n    for a in 0..9999:\n        assert a < 10000\n    when x > 0\n",
                1,
                1 + 10001 / 65,
            ),
            // The choices of `go`, a step for each, those of the monitor for each,
            // and the results for the graph.
            (
                "action go(a: 0..99):\n    x = 0\nmonitor \"M\":\n    on go:\n        pick b from 0..9\n        when b > 9\n",
                1,
                1 + (100 + 100 + 100 + 1000 + 100) / 65,
            ),
            // The second monitor runs for each choice of the first.
            (
                "action go:\n    x = 0\nmonitor \"M\":\n    var s: 0..9999 = 0\n    on go:\n        pick b from 0..9999\n        s = b\nmonitor \"N\":\n    var t: 0..9 = 0\n    on go:\n        assert t > 0\n",
                1,
                1 + (1 + 1 + 10000 + 10000) / 65,
            ),
            // Four of seven messages, in every order. One question between the
            // two states.
            (
                "type M = D(n: 0..6)\nchannel net: M max 7 (reorder)\nactor A:\n    process:\n        for i in 0..6:\n            send D(n: i) on net\n        then work\n        receive D(n: a) from net\n        receive D(n: b) from net\n        receive D(n: c) from net\n        receive D(n: d) from net\n        when a > 6\n",
                2,
                2 + 1 + (7 + 7 * 6 + 7 * 6 * 5 + 7 * 6 * 5 * 4) / 65,
            ),
            // From each of 100 states, a step to one of 100 others, which have
            // as many choices and as many results. One question between them.
            (
                "actor A (may crash, restart resetting v):\n    var v: 0..99 = any\n",
                200,
                200 + 100 * 3 + 1,
            ),
            (
                "actor A pool 1:\n    var v: 0..99 = any\n    process:\n        when true\naction go:\n    spawn A()\n",
                200,
                200 + 100 * 3 + 1,
            ),
        ] {
            let model = format!("var x: 0..9 = 0\n{model}");
            let (asked, ex) = search(&model, usize::MAX);
            assert_eq!((ex.graph.states.len(), asked), (states, asks), "{model}");
            assert!(!ex.limits.time);
        }
    }

    #[test]
    fn asks_too_when_orders_are_skipped() {
        let go = "var x: 0..3 = 0\naction go(a: 0..999):\n    when x == 0\n    x = 1 + a mod 3\n";
        let turn = "var y: 0..1 = 0\naction turn:\n    when y == 0\n    y = 1\n";
        // The choices of `go` and, once, as many results: alone, and with
        // `turn`, which waits in the first state. One question for each
        // round of new states.
        let first = 2000 / 65;
        let later = 1000 / 65;
        for (model, states, asks) in [
            (go.to_string(), 4, 4 + first + 3 * later + 1),
            (format!("{go}{turn}"), 7, 7 + first + 6 * later + 2),
        ] {
            let (asked, ex) = search_with(&model, usize::MAX, true);
            assert_eq!((ex.graph.states.len(), asked), (states, asks), "{model}");
        }
    }

    #[test]
    fn a_cut_step_leaves_nothing() {
        let model = "var x: 0..9 = 0
action fine:
    x = 1
action go(a: 0..99):
    when a > 50
    x = a mod 10
    assert a < 90
expect \"small\": always x - was x < 9
expect \"start\": possible x == 0
";
        // Before the state, among the choices of `go`, and among its results.
        for n in 1..=3 {
            let (_, ex) = search(model, n);
            assert!(ex.limits.time && ex.deadlock.is_none(), "{n}");
            assert!(ex.runtime_error.is_none() && ex.fired == [0, 0], "{n}");
            assert_eq!((ex.graph.states.len(), ex.graph.edges.len()), (1, 0));
            assert_eq!(ex.graph.expanded, [false]);
        }
        let (_, ex) = search(model, usize::MAX);
        assert_eq!(ex.graph.states.len(), 10);
        assert!(ex.runtime_error.is_some() && ex.fired[1] > 0);
    }

    #[test]
    fn equal_steps_are_kept_once_however_many_there_are() {
        // 200 results, each 10 times.
        let model =
            "var x: 0..199 = 0\naction go(a: 0..1999):\n    when x == 0\n    x = a mod 200\n";
        let (_, ex) = search(model, usize::MAX);
        let from_first = ex.graph.out(0);
        assert_eq!((from_first.len(), ex.fired[0]), (200, 2000));
        let to: Vec<u32> = from_first.iter().map(|e| e.to).collect();
        assert_eq!(to, (0..200).collect::<Vec<_>>());
    }
}
