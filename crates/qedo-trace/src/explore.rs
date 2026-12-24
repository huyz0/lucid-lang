//! Looking for a race: [`explore`] runs calls that happen at the same time in
//! every order and checks each run against a model.
//!
//! ```no_run
//! use qedo_trace::explore::{explore, Options, System};
//! use qedo_trace::Tracer;
//! use serde_json::json;
//! # struct Bank;
//! # impl Bank {
//! #     fn new(_: Tracer) -> Self { Bank }
//! #     fn transfer(&self, _: u32) -> bool { true }
//! #     fn alice(&self) -> i64 { 0 }
//! #     fn bob(&self) -> i64 { 0 }
//! # }
//!
//! # // In a test:
//! explore(
//!     "bank.qed",
//!     |tracer| {
//!         // Bank logs its steps with the tracer.
//!         System::new(Bank::new(tracer), |b| json!({"alice": b.alice(), "bob": b.bob()}))
//!             .call("Teller 1", |b| b.transfer(1))
//!             .call("Teller 2", |b| b.transfer(2))
//!     },
//!     &Options::default(),
//! );
//! ```
use crate::{Memory, Tracer};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::any::Any;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt::{Display, Write as _};
use std::io::Write as _;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

/// How many checkpoints a call may reach. One that waits for another in a
/// loop would reach them for ever.
const MAX_CHECKPOINTS: usize = 100;

const NO_VALUES: &str = "Without the values, a lost update would look right";
const MUST_REPEAT: &str = "The code must do the same each time, so it cannot depend on clocks, random numbers or threads of its own";

/// How many steps of the model a call took. A `bool` is one step or none,
/// `()` is one step, a number is itself, and an `Err` is none.
#[diagnostic::on_unimplemented(
    message = "a call must return whether it took its step, not `{Self}`",
    note = "return a `bool`, for example with `.is_ok()` or `.is_some()` at the end, or a `usize` if it takes several steps",
    note = "run async code with the `block_on` of your runtime"
)]
pub trait Steps {
    fn steps(&self) -> usize;
}

impl Steps for bool {
    fn steps(&self) -> usize {
        usize::from(*self)
    }
}

impl Steps for () {
    fn steps(&self) -> usize {
        1
    }
}

impl Steps for usize {
    fn steps(&self) -> usize {
        *self
    }
}

impl<T: Steps, E> Steps for Result<T, E> {
    fn steps(&self) -> usize {
        self.as_ref().map_or(0, Steps::steps)
    }
}

type Run<T> = Box<dyn FnOnce(&T) -> usize + Send>;
type State<T> = Box<dyn Fn(&T) -> serde_json::Result<Value> + Send + Sync>;

/// One fresh copy of the code under test, and the calls that happen at the
/// same time.
pub struct System<T> {
    code: Arc<T>,
    state: Arc<State<T>>,
    names: Vec<String>,
    calls: Vec<Run<T>>,
}

impl<T: Send + Sync + 'static> System<T> {
    /// `state` returns every variable of the model by name, as `json!` or a
    /// map. It is read before the first call and after the last one. A
    /// variable that it leaves out is checked only where a step logs it.
    pub fn new<S: Serialize>(code: T, state: impl Fn(&T) -> S + Send + Sync + 'static) -> Self {
        System {
            code: Arc::new(code),
            state: Arc::new(Box::new(move |code| serde_json::to_value(state(code)))),
            names: Vec::new(),
            calls: Vec::new(),
        }
    }

    /// Adds a call, which runs in a thread of its own. `run` returns whether
    /// it took its step, or how many it took ([`Steps`]). It must have logged
    /// that many. A failure says the name, such as "Teller 1".
    pub fn call<S: Steps>(
        mut self,
        name: impl Into<String>,
        run: impl FnOnce(&T) -> S + Send + 'static,
    ) -> Self {
        self.names.push(name.into());
        self.calls.push(Box::new(move |code| run(code).steps()));
        self
    }
}

/// Changes how [`explore`] works. The default tries every order.
#[derive(Clone, Debug)]
pub struct Options {
    /// How many orders to try at most: 1000. `explore` fails if there are
    /// more, unless `sample` is set.
    pub max: usize,
    /// Tries this many random orders instead of all.
    pub sample: Option<usize>,
    /// Changes which orders `sample` draws.
    pub seed: u64,
    /// Tries a single order, as a failure names it: `Some("1,2,2,1".into())`.
    pub only: Option<String>,
    /// How long a call may take between two checkpoints, how long the state
    /// may take, and how long it may take to drop the system: 10 seconds.
    pub timeout: Duration,
    /// Names the model, if the file has several.
    pub model: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            max: 1000,
            sample: None,
            seed: 0,
            only: None,
            timeout: Duration::from_secs(10),
            model: None,
        }
    }
}

/// Looks for a race. It runs the calls of a system in every order that their
/// checkpoints allow, each time on a new system, and checks with `qedo verify`
/// that every run follows the model. It panics with one of the orders that do
/// not.
///
/// The code logs its steps with the tracer it is given, and calls
/// [`Tracer::checkpoint`] where another thread may come in between, outside
/// any lock. Only one call runs at a time, up to its next checkpoint. The code
/// must do the same each time: it cannot depend on clocks, random numbers or
/// anything that outlives one order, such as a `static`. A call must not
/// wait for something that only another call does, and threads that the
/// code starts itself must not reach a checkpoint.
///
/// Since only one call runs at a time, it cannot find an atomic `Ordering`
/// that is too weak. Test for those with a tool such as `loom`.
///
/// It needs the `qedo` command: the one that the environment variable `QEDO`
/// names, or `qedo` on the `PATH`.
#[track_caller]
pub fn explore<T: Send + Sync + 'static>(
    model: &str,
    new_system: impl FnMut(Tracer) -> System<T>,
    options: &Options,
) {
    let named = std::env::var_os("QEDO").filter(|name| !name.is_empty());
    let qedo = named.unwrap_or_else(|| "qedo".into());
    let verify = |log: &str| verify_runs(&qedo, model, options.model.as_deref(), log);
    match check(new_system, options, verify) {
        // Shown with `cargo test -- --nocapture`.
        Ok(summary) => println!("{summary}"),
        Err(why) => panic!("explore: {why}"),
    }
}

/// What a check of a log found: the text of the result, and the names of the
/// runs that fail.
struct Verdict {
    text: String,
    failed: Vec<String>,
}

/// What happened in one order.
struct OrderRun {
    /// The calls that were let on, one after the other, from 0.
    order: Vec<usize>,
    names: Vec<String>,
    /// The calls that could have been let on at each place.
    live: Vec<Vec<usize>>,
    /// How many steps each call took.
    steps: Vec<usize>,
    events: Vec<Value>,
    /// Why the system could not be dropped. The order is checked nevertheless:
    /// a race may be the reason.
    dropped: Result<(), String>,
}

impl OrderRun {
    fn name(&self) -> String {
        token(&self.order)
    }

    /// The events as a log. They are in order, since one call ran at a time.
    fn log(&self) -> String {
        let run = self.name();
        let mut log = String::new();
        for (seq, event) in self.events.iter().enumerate() {
            let mut event = event.clone();
            event["run"] = json!(run);
            event["seq"] = json!(seq);
            let _ = writeln!(log, "{}", json!({ "qedo": event }));
        }
        log
    }
}

fn token(order: &[usize]) -> String {
    let calls: Vec<_> = order.iter().map(|c| (c + 1).to_string()).collect();
    calls.join(",")
}

fn check<T: Send + Sync + 'static>(
    new_system: impl FnMut(Tracer) -> System<T>,
    options: &Options,
    verify: impl Fn(&str) -> Result<Verdict, String>,
) -> Result<String, String> {
    if options.max == 0 || options.sample == Some(0) {
        return Err("`max` and `sample` must be at least 1".into());
    }
    if options.only.is_some() && options.sample.is_some() {
        return Err("set only one of `only` and `sample`".into());
    }
    let mut runs = Vec::new();
    let walked = walk(new_system, options, &mut runs);
    if runs.is_empty() {
        walked?;
        unreachable!("no order was tried");
    }
    let calls = runs[0].steps.len();
    let mut accepted = vec![0; calls];
    let mut checkpoints = 0;
    let mut all = String::new();
    for run in &runs {
        for (n, steps) in accepted.iter_mut().zip(&run.steps) {
            *n += usize::from(*steps > 0);
        }
        checkpoints += run.order.len() - calls;
        all += &run.log();
    }
    let failed = verify(&all)?.failed;
    if !failed.is_empty() {
        let mut why = describe_failure(&runs, &failed, verify)?;
        if let Err(stopped) = walked {
            let _ = write!(why, "\nNo other orders were tried: {stopped}");
        }
        return Err(why);
    }
    // Whatever could make a pass worthless is a failure.
    let whole = walked?;
    if !whole {
        return Err(format!("there are more than {0} orders; the first {0} follow the model. Raise `max`, make fewer calls, or set `sample`", options.max));
    }
    if accepted.iter().all(|n| *n == 0) {
        return Err("the code refused every call in every order, so nothing was checked".into());
    }
    if checkpoints == 0 {
        return Err("no call reached a checkpoint, so each ran as a whole and no race could show. Call `checkpoint` where another thread may come in between".into());
    }
    let mut summary = format!(
        "orders of {calls} calls that follow the model: {}",
        runs.len()
    );
    if let Some(n) = options.sample {
        let _ = write!(
            summary,
            ", from {n} random draws, not all that are possible"
        );
    } else if options.only.is_some() {
        summary += ", because `only` is set. The others were not tried";
    }
    for (i, _) in accepted.iter().enumerate().filter(|(_, n)| **n == 0) {
        let _ = write!(
            summary,
            "; the code refused {} in every order",
            who(&runs[0].names, i)
        );
    }
    let refused: usize = accepted.iter().map(|n| runs.len() - n).sum();
    if refused > 0 {
        let _ = write!(summary, "; the code refused {refused} of {} calls, and whether the model allows them was not checked", runs.len() * calls);
    }
    Ok(summary)
}

/// Tells about the order with the fewest switches between calls among those
/// that fail: it is the easiest to follow.
fn describe_failure(
    runs: &[OrderRun],
    failed: &[String],
    verify: impl Fn(&str) -> Result<Verdict, String>,
) -> Result<String, String> {
    const SHOWN: usize = 10;
    let switches = |run: &&OrderRun| run.order.windows(2).filter(|w| w[0] != w[1]).count();
    let by_name: HashMap<_, _> = runs.iter().map(|r| (r.name(), r)).collect();
    // The first of those with the fewest.
    let best = failed
        .iter()
        .filter_map(|name| by_name.get(name).copied())
        .min_by_key(switches)
        .ok_or("`qedo verify` named a run that is not in the log")?;
    let order = best.name();
    let mut text = format!(
        "{} of {} orders fail.\nIn the order {order}, where each number is a call that runs up to its next checkpoint or its end:\n",
        failed.len(),
        runs.len()
    );
    for (i, name) in best.names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        let _ = writeln!(text, "  {} is {name}", i + 1);
    }
    text += &verify(&best.log())?.text;
    let _ = write!(
        text,
        "To run only this order, set `only: Some(\"{order}\".into())`."
    );
    let others: Vec<_> = failed.iter().filter(|n| **n != order).cloned().collect();
    if !others.is_empty() {
        let shown = &others[..others.len().min(SHOWN)];
        let _ = write!(text, "\nOther orders that fail: {}", shown.join("  "));
        if others.len() > SHOWN {
            let _ = write!(text, "  and {} more", others.len() - SHOWN);
        }
    }
    Ok(text)
}

/// Runs the orders that the options ask for and adds them to `runs`. Returns
/// whether they were all tried.
fn walk<T: Send + Sync + 'static>(
    mut new_system: impl FnMut(Tracer) -> System<T>,
    options: &Options,
    runs: &mut Vec<OrderRun>,
) -> Result<bool, String> {
    let timeout = options.timeout;
    if let Some(only) = &options.only {
        let order = parse_order(only)?;
        let run = run_order(&mut new_system, timeout, |at, live| match order.get(at) {
            Some(call) if live.contains(call) => Ok(*call),
            _ => Err(format!("the calls cannot run in the order {only}")),
        })?;
        if run.order.len() != order.len() {
            return Err(format!("the calls ended before the order {only} did"));
        }
        let dropped = run.dropped.clone();
        runs.push(run);
        return dropped.map(|()| true);
    }
    if let Some(n) = options.sample {
        let mut draw = options.seed;
        let mut seen = HashMap::new();
        for _ in 0..n {
            let run = run_order(&mut new_system, timeout, |_, live| {
                Ok(live[(random(&mut draw) % live.len() as u64) as usize])
            })?;
            let (name, dropped) = (run.name(), run.dropped.clone());
            let mut events = Value::from(run.events.clone());
            for event in events.as_array_mut().into_iter().flatten() {
                sort_lists(event);
            }
            match seen.get(&name) {
                None => {
                    seen.insert(name, events);
                    runs.push(run);
                }
                Some(before) if *before != events => {
                    return Err(format!(
                        "the order {name} gave other events the second time. {MUST_REPEAT}"
                    ));
                }
                Some(_) => {}
            }
            dropped?;
        }
        return Ok(true);
    }
    // Every order: take the first call that is live, and in the next run
    // another call at the last place that has one left to try.
    let mut prefix: Vec<usize> = Vec::new();
    let mut known: Vec<Vec<usize>> = Vec::new();
    while runs.len() < options.max {
        let run = run_order(&mut new_system, timeout, |at, live| {
            if known.get(at).is_some_and(|before| before != live) {
                return Err(format!("the same order of calls did not end or stop at the same places twice. {MUST_REPEAT}"));
            }
            Ok(prefix.get(at).copied().unwrap_or(live[0]))
        })?;
        let next = (0..run.order.len()).rev().find_map(|at| {
            let later = run.live[at].iter().find(|c| **c > run.order[at]);
            later.map(|call| (at, *call))
        });
        if let Some((at, call)) = next {
            prefix = run.order[..at].to_vec();
            prefix.push(call);
            known = run.live[..=at].to_vec();
        }
        let dropped = run.dropped.clone();
        runs.push(run);
        dropped?;
        if next.is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Puts the lists in a value in one order: a set may have been written in the
/// order that a hash table gave.
fn sort_lists(value: &mut Value) {
    match value {
        Value::Array(list) => {
            list.iter_mut().for_each(sort_lists);
            list.sort_by_cached_key(Value::to_string);
        }
        Value::Object(fields) => fields.values_mut().for_each(sort_lists),
        _ => {}
    }
}

/// SplitMix64: good enough to draw orders, and needs no other crate.
fn random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn parse_order(only: &str) -> Result<Vec<usize>, String> {
    only.split(',')
        .map(|call| {
            call.trim()
                .parse::<usize>()
                .ok()
                .and_then(|c| c.checked_sub(1))
        })
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{only:?} is not an order of calls, such as \"1,2,2,1\""))
}

/// Why a call stopped.
enum Signal {
    Checkpoint,
    /// The call returned, after so many steps.
    Done(usize),
    /// The call can never return.
    Problem(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// The system is being made, or its first state read.
    Before,
    /// This call was let on last.
    Call(usize),
    /// All calls have returned.
    After,
}

struct Shared {
    phase: Phase,
    /// Set when a thread that is not ours reached a checkpoint.
    stray: bool,
    /// The thread that reads the state.
    reader: Option<ThreadId>,
    /// The thread of each call.
    threads: Vec<Option<ThreadId>>,
}

/// Lets one call run at a time.
struct Conductor {
    shared: Mutex<Shared>,
    gates: Mutex<Vec<Arc<Mutex<mpsc::Receiver<()>>>>>,
    signals: mpsc::Sender<Signal>,
}

/// No code of the user runs while one of our locks is held.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// When an order is given up, the calls that are stopped stay so for ever.
/// Unwinding them would run code of theirs that expects to go on.
fn stay() -> ! {
    loop {
        thread::park();
    }
}

impl Conductor {
    fn shared(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }

    /// Returns when the call is let on.
    fn wait(&self, call: usize) {
        let gate = lock(&self.gates)[call].clone();
        let let_on = lock(&gate).recv();
        if let_on.is_err() {
            stay();
        }
    }

    /// Stops the call that is running. The number that the code gives is not
    /// needed: no other call can be here.
    fn checkpoint(&self) {
        let me = Some(thread::current().id());
        let (phase, stray) = {
            let mut shared = self.shared();
            let stray = match shared.phase {
                Phase::Before => false,
                Phase::Call(call) => shared.threads[call] != me,
                Phase::After => shared.reader != me,
            };
            shared.stray |= stray;
            (shared.phase, stray)
        };
        let Phase::Call(call) = phase else { return };
        let _ = self.signals.send(Signal::Checkpoint);
        if stray {
            stay();
        }
        self.wait(call);
    }

    /// Begins a phase, and tells whether another thread reached a checkpoint
    /// until now.
    fn enter(&self, phase: Phase) -> bool {
        let mut shared = self.shared();
        shared.phase = phase;
        shared.stray
    }
}

/// Runs code of the user.
fn guard<R>(run: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|cause| format!("panicked: {}", message(&*cause)))
}

fn message(cause: &(dyn Any + Send)) -> &str {
    if let Some(text) = cause.downcast_ref::<String>() {
        text
    } else {
        cause
            .downcast_ref::<&str>()
            .unwrap_or(&"with a value that is no text")
    }
}

/// Runs code of the user in a thread of its own. Returns nothing if it takes
/// too long. What it owns is dropped before this returns.
fn within<R: Send + 'static>(
    timeout: Duration,
    run: impl FnOnce() -> R + Send + 'static,
) -> Option<Result<R, String>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || send.send(guard(run)));
    receive.recv_timeout(timeout).ok()
}

/// Reads the state, which may wait for a lock that a call never released.
fn read<T: Send + Sync + 'static>(
    conductor: &Arc<Conductor>,
    code: &Arc<T>,
    state: &Arc<State<T>>,
    timeout: Duration,
) -> Result<Map<String, Value>, String> {
    let (conductor, code, state) = (conductor.clone(), code.clone(), state.clone());
    let read = within(timeout, move || {
        conductor.shared().reader = Some(thread::current().id());
        state(&code)
    });
    let Some(read) = read else {
        return Err(format!("the state could not be read within {timeout:?}. It may wait for a lock that a call never released. If it is only slow, raise `timeout`"));
    };
    let values = read.map_err(|why| format!("reading the state {why}"))?;
    match values.map_err(|why| format!("the state cannot be written as JSON: {why}"))? {
        Value::Object(values) if values.is_empty() => {
            Err(format!("the state has no variables. {NO_VALUES}"))
        }
        Value::Object(values) => Ok(values),
        other => Err(format!(
            "the state must be an object with the variables by name, not {other}"
        )),
    }
}

fn who(names: &[String], call: usize) -> String {
    match names[call].as_str() {
        "" => format!("call {}", call + 1),
        name => format!("call {} ({name})", call + 1),
    }
}

fn plural(n: usize) -> String {
    format!("{n} step{}", if n == 1 { "" } else { "s" })
}

/// Makes a new system and runs its calls, one at a time. `choose` picks the
/// call to let on among those that are live, from the lowest number.
fn run_order<T: Send + Sync + 'static>(
    new_system: &mut impl FnMut(Tracer) -> System<T>,
    timeout: Duration,
    mut choose: impl FnMut(usize, &[usize]) -> Result<usize, String>,
) -> Result<OrderRun, String> {
    let log = Arc::new(Memory::default());
    let (signals, stops) = mpsc::channel();
    let conductor = Arc::new(Conductor {
        shared: Mutex::new(Shared {
            phase: Phase::Before,
            stray: false,
            reader: None,
            threads: Vec::new(),
        }),
        gates: Mutex::default(),
        signals,
    });
    let mut tracer = Tracer::new(log.clone());
    let checkpoints = conductor.clone();
    tracer.checkpoint = Some(Box::new(move |_| checkpoints.checkpoint()));
    let System {
        code,
        state,
        names,
        calls,
    } = new_system(tracer);
    // Dropped only if the order ends: after a failure a `drop` may panic or
    // wait for ever, which would hide what happened.
    let code = ManuallyDrop::new(code);
    let state = ManuallyDrop::new(state);
    let count = calls.len();
    if count < 2 {
        return Err("the system needs two calls or more: a call on its own has no race".into());
    }
    let first = read(&conductor, &code, &state, timeout)?;
    if !log.events().is_empty() {
        return Err("the system logged an event before its first call; `explore` logs the initial and the final state itself".into());
    }

    conductor.shared().threads = vec![None; count];
    let mut gates = Vec::new();
    for _ in 0..count {
        let (open, gate) = mpsc::channel();
        gates.push(open);
        lock(&conductor.gates).push(Arc::new(Mutex::new(gate)));
    }
    for (i, run) in calls.into_iter().enumerate() {
        let (conductor, code) = (conductor.clone(), Arc::clone(&code));
        thread::spawn(move || {
            conductor.shared().threads[i] = Some(thread::current().id());
            conductor.wait(i);
            let end = guard(|| run(&code)).map_or_else(Signal::Problem, Signal::Done);
            // So that nothing of this order is left when the next one begins.
            drop(code);
            let _ = conductor.signals.send(end);
        });
    }

    let mut run = OrderRun {
        order: Vec::new(),
        names,
        live: Vec::new(),
        steps: vec![0; count],
        events: Vec::new(),
        dropped: Ok(()),
    };
    let mut live: Vec<usize> = (0..count).collect();
    let mut logged = vec![0; count];
    let mut reached = vec![0; count];
    let mut total = 0;
    while !live.is_empty() {
        let call = choose(run.order.len(), &live)?;
        run.live.push(live.clone());
        run.order.push(call);
        conductor.enter(Phase::Call(call));
        let _ = gates[call].send(());
        let mut signal = stops.recv_timeout(timeout).unwrap_or_else(|_| {
            Signal::Problem(format!("did not go on within {timeout:?}. It may wait for a lock that another call holds at a checkpoint (move that checkpoint out of the lock), for a lock that a call never released, or for something else that another call does, which cannot be explored. If it is only slow, raise `timeout`"))
        });
        if conductor.enter(Phase::Call(call)) {
            signal = Signal::Problem("is not alone: a thread that the code started reached a checkpoint. Only the thread of the call itself may, and it must wait for those that it starts".into());
        }
        let before = std::mem::replace(&mut total, log.events().len());
        logged[call] += total - before;
        let wrong = |what: &dyn Display| {
            format!(
                "in the order {}, {} {what}",
                token(&run.order),
                who(&run.names, call)
            )
        };
        match signal {
            Signal::Problem(why) => return Err(wrong(&why)),
            Signal::Checkpoint => {
                reached[call] += 1;
                if reached[call] > MAX_CHECKPOINTS {
                    return Err(format!("{} reached more than {MAX_CHECKPOINTS} checkpoints. If it waits for another call in a loop, it cannot be explored", who(&run.names, call)));
                }
            }
            Signal::Done(steps) => {
                if logged[call] != steps {
                    return Err(wrong(&format!(
                        "returned that it took {}, but it logged {}. `true`, `()` and `Ok(())` mean one step, `false` and an `Err` none. For several, return a `usize`",
                        plural(steps),
                        logged[call]
                    )));
                }
                live.retain(|c| *c != call);
                run.steps[call] = steps;
            }
        }
    }
    conductor.enter(Phase::After);
    let order = run.name();
    let last = read(&conductor, &code, &state, timeout)
        .map_err(|why| format!("in the order {order}, {why}"))?;
    let events = log.events();
    if conductor.enter(Phase::After) {
        return Err(format!("in the order {order}, a thread that the code started reached a checkpoint after the calls had returned. A call must wait for the threads that it starts"));
    }
    if events.len() != total {
        return Err(format!("in the order {order}, an event was logged after the calls had returned. A call must log its steps before it returns, and the state must log none"));
    }
    run.events.push(json!({"init": true, "state": first}));
    run.events.extend(events);
    run.events.push(json!({"end": true, "state": last}));
    let system = (
        ManuallyDrop::into_inner(code),
        ManuallyDrop::into_inner(state),
    );
    let dropped = match within(timeout, move || drop(system)) {
        None => Err(format!("the system was not dropped within {timeout:?}")),
        Some(dropped) => dropped.map_err(|why| format!("dropping the system {why}")),
    };
    run.dropped = dropped.map_err(|why| format!("in the order {order}, {why}"));
    Ok(run)
}

/// Checks a log with the `qedo` command. Runs that could not be checked (`?`)
/// are named only if no run is wrong (`✗`).
fn verify_runs(
    qedo: &OsStr,
    file: &str,
    model: Option<&str>,
    log: &str,
) -> Result<Verdict, String> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let shown = qedo.to_string_lossy().into_owned();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("qedo-explore-{}-{count}.log", std::process::id()));
    let output = std::fs::File::create_new(&path)
        .and_then(|mut f| f.write_all(log.as_bytes()))
        .map_err(|why| format!("could not write {}: {why}", path.display()))
        .and_then(|()| {
            let mut command = std::process::Command::new(qedo);
            command.args(["verify", "--complete", file]).arg(&path);
            if let Some(model) = model {
                command.args(["--model", model]);
            }
            command.output().map_err(|why| {
                format!("the qedo command is needed to check the runs: put it on the PATH, or name it in the environment variable QEDO ({shown}: {why})")
            })
        });
    let _ = std::fs::remove_file(&path);
    let output = output?;
    // The file is gone when the text is read.
    let readable =
        |text: &[u8]| String::from_utf8_lossy(text).replace(&*path.to_string_lossy(), "the log");
    let text = readable(&output.stdout);
    let named = |mark: &str| -> Vec<String> {
        text.lines()
            .filter_map(|line| line.strip_prefix(mark)?.split_once('"'))
            .map(|(name, _)| name.to_string())
            .collect()
    };
    let mut failed = named("  ✗ run \"");
    if failed.is_empty() {
        failed = named("  ? run \"");
    }
    match output.status.code() {
        Some(0) if failed.is_empty() => {}
        Some(1) if !failed.is_empty() => {}
        _ => {
            return Err(format!(
                "{shown} verify could not check the runs ({}): {text}{}",
                output.status,
                readable(&output.stderr)
            ))
        }
    }
    Ok(Verdict { text, failed })
}

#[cfg(test)]
mod tests;
