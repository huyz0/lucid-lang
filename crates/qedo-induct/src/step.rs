//! The steps of a model: every path through every action and process step.

use crate::expr::{
    exists, is_none, part, short, some, sort, width, Cx, Duty, Env, State, LONGEST, R,
};
use crate::model::{Actor, Channel, Model, Name};
use crate::smt;
use crate::value::{Ty, Val};
use qedo_core::ast::{
    AssignOp, Expr, ExprKind as E, Handler, Ident, Init, Stmt, StmtKind, TypeExpr,
};
use qedo_core::Span;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Instant;

/// The position of a process that has ended.
const DONE: i64 = -1;
/// More paths than this are too many for one step.
const MOST_PATHS: usize = 2000;

/// One operation of a step. Positions are indexes into the code.
enum Op<'a> {
    Enter,
    Leave,
    Do(&'a Stmt),
    /// A parameter of an action.
    Param(&'a str, &'a TypeExpr),
    /// Takes a message that has the shape of a pattern from a channel.
    Receive(&'a Expr, &'a Expr),
    Test(&'a Expr, usize),
    Case(&'a Expr, &'a Expr, usize),
    For(&'a [qedo_core::ast::Ident], &'a Expr, Vec<Op<'a>>),
    Jump(usize),
    Then(usize),
    Stop,
    End,
}

/// One way through a step.
#[derive(Clone, Debug)]
pub struct Path {
    /// The action or process step, such as `Phil.eat`.
    pub name: String,
    /// The actor and the symbol of the copy that takes the step.
    pub me: Option<(usize, String)>,
    pub cond: Vec<String>,
    pub state: State,
    /// Choices of the step, with their types and names in the model.
    pub picks: Vec<Pick>,
    /// Positions the step may change, with their sorts.
    pub touched: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub symbol: String,
    pub ty: Ty,
    pub name: String,
    /// What an example shows instead of the choice, such as the message at a
    /// position, with its type.
    pub shown: Option<(Ty, String)>,
    /// Whether the model has a `pick` or a parameter for it.
    pub written: bool,
}

/// Something that must hold on the way through a step.
#[derive(Clone, Debug)]
pub struct Check {
    pub path: Path,
    pub duty: Duty,
}

#[derive(Default)]
struct Labels<'a> {
    /// Index of each `then`, and its label.
    thens: Vec<(usize, Option<&'a str>, Span)>,
    /// Nothing has run yet in the current step.
    fresh: bool,
    /// Whether there has been a loop, which never ends.
    looped: bool,
}

/// What a variable of the state holds.
#[derive(Clone, Debug)]
pub enum Holds {
    Value(Ty),
    /// The messages that wait in a channel, as a list. The checker sorts the
    /// messages of a channel with `reorder`, but nothing can see their order.
    Messages(Ty),
    /// The position of a process: one of these.
    Position(Vec<i64>),
    /// Whether a copy has crashed.
    Crashed,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub key: String,
    /// The actor that has one for each copy.
    pub actor: Option<usize>,
    pub holds: Holds,
}

impl Slot {
    pub fn sort(&self, cx: &Cx) -> String {
        let one = match &self.holds {
            Holds::Value(ty) | Holds::Messages(ty) => sort(cx.m, ty),
            Holds::Position(_) => "Int".into(),
            Holds::Crashed => "Bool".into(),
        };
        match self.actor {
            Some(_) => format!("(Array Int {one})"),
            None => one,
        }
    }
}

pub struct System<'a> {
    pub slots: Vec<Slot>,
    codes: Vec<Option<Process<'a>>>,
}

struct Process<'a> {
    code: Vec<Op<'a>>,
    entry: usize,
    /// The positions where steps start, with their labels.
    steps: Vec<(usize, String)>,
}

fn canon(code: &[Op], mut at: usize) -> Option<usize> {
    for _ in 0..=code.len() {
        match code[at] {
            Op::Jump(to) => at = to,
            Op::Enter | Op::Leave => at += 1,
            _ => return Some(at),
        }
    }
    None
}

/// Whether the body of a `for` has a `stop`. Its end does not end the process.
fn stops(body: &[Op]) -> bool {
    body.iter().any(|op| match op {
        Op::Stop => true,
        Op::For(_, _, body) => stops(body),
        _ => false,
    })
}

/// The positions that a process can have, from its entry on, and [`DONE`] if it
/// can end. Any branch counts, whatever its condition.
fn reached(code: &[Op], entry: usize) -> BTreeSet<i64> {
    let mut positions = BTreeSet::from([entry as i64]);
    let mut seen = vec![false; code.len()];
    let mut open = vec![entry];
    while let Some(at) = open.pop() {
        if std::mem::replace(&mut seen[at], true) {
            continue;
        }
        match &code[at] {
            Op::Jump(to) => open.push(*to),
            Op::Test(_, to) | Op::Case(_, _, to) => open.extend([at + 1, *to]),
            Op::Then(next) => {
                positions.insert(*next as i64);
                open.push(*next);
            }
            Op::Stop | Op::End => {
                positions.insert(DONE);
            }
            Op::For(_, _, body) => {
                if stops(body) {
                    positions.insert(DONE);
                }
                open.push(at + 1);
            }
            Op::Do(s) if matches!(s.kind, StmtKind::Fail(..)) => {}
            Op::Enter | Op::Leave | Op::Do(_) | Op::Param(..) | Op::Receive(..) => {
                open.push(at + 1);
            }
        }
    }
    positions
}

fn block<'a>(cx: &Cx, body: &'a [Stmt], code: &mut Vec<Op<'a>>, at: &mut Labels<'a>) -> R<()> {
    code.push(Op::Enter);
    for s in body {
        statement(cx, s, code, at)?;
    }
    code.push(Op::Leave);
    Ok(())
}

fn statement<'a>(cx: &Cx, s: &'a Stmt, code: &mut Vec<Op<'a>>, at: &mut Labels<'a>) -> R<()> {
    let fresh_before = std::mem::replace(&mut at.fresh, false);
    match &s.kind {
        StmtKind::If {
            branches,
            otherwise,
        } => {
            let mut ends = vec![];
            let mut fresh = fresh_before || otherwise.is_some();
            for (cond, body) in branches {
                let test = code.len();
                code.push(Op::Test(cond, 0));
                at.fresh = false;
                block(cx, body, code, at)?;
                fresh &= at.fresh;
                ends.push(code.len());
                code.push(Op::Jump(0));
                code[test] = Op::Test(cond, code.len());
            }
            if let Some(body) = otherwise {
                at.fresh = false;
                block(cx, body, code, at)?;
                fresh &= at.fresh;
            }
            at.fresh = fresh;
            for end in ends {
                code[end] = Op::Jump(code.len());
            }
        }
        StmtKind::Match { scrutinee, cases } => {
            let mut ends = vec![];
            let mut fresh = true;
            for case in cases {
                at.fresh = false;
                code.push(Op::Enter);
                let test = code.len();
                code.push(Op::Jump(0));
                block(cx, &case.body, code, at)?;
                fresh &= at.fresh;
                code.push(Op::Leave);
                ends.push(code.len());
                code.push(Op::Jump(0));
                code[test] = Op::Case(scrutinee, &case.pattern, code.len());
            }
            for end in ends {
                code[end] = Op::Jump(code.len());
            }
            let takes_all = |c: &qedo_core::ast::Case| matches!(&c.pattern.kind, E::Name(n) if !cx.m.names.contains_key(n.name.as_str()));
            // Whether the last case is reached is for the checker to say.
            if fresh && !fresh_before && at.looped && !cases.iter().any(takes_all) {
                return cx.stop(s.span, "a `match` in a loop where each case ends a step");
            }
            at.fresh = fresh;
        }
        StmtKind::For {
            names,
            domain,
            body,
        } => {
            let mut inner = vec![];
            let thens = at.thens.len();
            block(cx, body, &mut inner, at)?;
            if at.thens.len() > thens {
                return cx.stop(s.span, "`then` inside `for`");
            }
            inner.push(Op::End);
            code.push(Op::For(names, domain, inner));
            at.fresh = false;
        }
        StmtKind::Loop(body) => {
            let head = code.len();
            at.looped = true;
            block(cx, body, code, at)?;
            // Each pass ends a step, unless the body already does.
            if !at.fresh {
                at.thens.push((code.len(), None, s.span));
                code.push(Op::Then(0));
                at.fresh = true;
            }
            code.push(Op::Jump(head));
        }
        StmtKind::Then { label, .. } => {
            let label = label.as_ref().map(|l| l.name.as_str());
            at.thens.push((code.len(), label, s.span));
            code.push(Op::Then(0));
            at.fresh = true;
        }
        StmtKind::Stop => code.push(Op::Stop),
        StmtKind::Receive { pattern, channel } => code.push(Op::Receive(pattern, channel)),
        _ => code.push(Op::Do(s)),
    }
    Ok(())
}

fn process<'a>(cx: &Cx, body: &'a [Stmt], labels: &mut Vec<(String, usize)>) -> R<Process<'a>> {
    let mut at = Labels::default();
    let mut code = vec![];
    block(cx, body, &mut code, &mut at)?;
    code.push(Op::End);
    let forever = |line| crate::model::Stop {
        why: "this process loops forever without a `then`".into(),
        line,
    };
    let entry = canon(&code, 0).ok_or_else(|| forever(1))?;
    let mut steps = vec![(entry, "start".to_owned())];
    labels.push(("start".into(), entry));
    // Different labels may lead to the same code. Each has a position of its
    // own then, right after its `then`, as in the checker.
    let jump = |i: usize, code: &[Op]| {
        let is = |op: &Op| !matches!(op, Op::Enter | Op::Leave);
        code[i + 1..].iter().position(is).map_or(i, |n| i + 1 + n)
    };
    let mut label_of = HashMap::new();
    let mut shared = HashSet::new();
    for (i, label, _) in &at.thens {
        if let (Some(l), Some(next)) = (*label, canon(&code, i + 1)) {
            if *label_of.entry(next).or_insert(l) != l {
                shared.insert(next);
            }
        }
    }
    let mut places: HashMap<(usize, Option<&str>), usize> = HashMap::new();
    for (i, label, span) in at.thens {
        let code_at = canon(&code, i + 1).ok_or_else(|| forever(cx.m.line(span)))?;
        let to_start = code_at == entry && label.is_none_or(|l| l == "start");
        let next = match shared.contains(&code_at) && !to_start {
            true => *places
                .entry((code_at, label))
                .or_insert_with(|| jump(i, &code)),
            false => code_at,
        };
        code[i] = Op::Then(next);
        if let Some(label) = label {
            labels.push((label.into(), next));
        }
        let name = match (label, &code[code_at]) {
            (Some(label), _) => label.to_owned(),
            (None, Op::End) => "end".into(),
            (None, op) => cx.m.place(op.span().unwrap_or(span)),
        };
        match steps.iter_mut().find(|(p, _)| *p == next) {
            Some((_, old)) if label.is_some() => *old = name,
            Some(_) => {}
            None => steps.push((next, name)),
        }
    }
    Ok(Process { code, entry, steps })
}

impl Op<'_> {
    fn span(&self) -> Option<Span> {
        Some(match self {
            Op::Do(s) => s.span,
            Op::Test(e, _) | Op::Case(e, ..) | Op::For(_, e, _) | Op::Receive(e, _) => e.span,
            _ => return None,
        })
    }
}

impl<'a> System<'a> {
    pub fn new(cx: &mut Cx<'a>) -> R<Self> {
        let mut slots = vec![];
        for v in &cx.m.vars {
            let ty = cx.ty(&v.ty)?;
            slots.push(Slot {
                key: v.name.name.clone(),
                actor: None,
                holds: Holds::Value(ty),
            });
        }
        let mut codes = vec![];
        for (a, actor) in cx.m.actors.iter().enumerate() {
            for v in &actor.vars {
                let ty = cx.ty(&v.ty)?;
                slots.push(Slot {
                    key: format!("{}.{}", actor.name, v.name.name),
                    actor: Some(a),
                    holds: Holds::Value(ty),
                });
            }
            let mut labels = vec![];
            let process = match actor.process {
                Some(body) => Some(process(cx, body, &mut labels)?),
                None => None,
            };
            let mut table = std::collections::BTreeMap::<String, Vec<usize>>::new();
            for (label, at) in labels {
                let places = table.entry(label).or_default();
                if !places.contains(&at) {
                    places.push(at);
                }
            }
            cx.labels.push(table);
            if let Some(p) = &process {
                let reached = reached(&p.code, p.entry);
                let steps = p.steps.iter().map(|(at, _)| *at as i64).chain([DONE]);
                let positions = steps.filter(|at| reached.contains(at)).collect();
                slots.push(Slot {
                    key: format!("{}@", actor.name),
                    actor: Some(a),
                    holds: Holds::Position(positions),
                });
            }
            if actor.crash {
                slots.push(Slot {
                    key: format!("{}!", actor.name),
                    actor: Some(a),
                    holds: Holds::Crashed,
                });
            }
            codes.push(process);
        }
        for c in &cx.m.channels {
            slots.push(Slot {
                key: c.name.into(),
                actor: c.per,
                holds: Holds::Messages(cx.queue_type(c)?),
            });
        }
        Ok(System { slots, codes })
    }

    /// The label of the step a process is at, unless it is done.
    pub fn label(&self, actor: usize, at: i64) -> Option<String> {
        let steps = self.codes[actor].iter().flat_map(|p| &p.steps);
        steps
            .filter(|(p, _)| i64::try_from(*p) == Ok(at))
            .map(|(_, name)| name.clone())
            .next()
    }

    /// Each variable as a symbol of its own.
    pub fn state(&self) -> State {
        let symbol = |s: &Slot| (s.key.clone(), format!("v.{}", s.key));
        self.slots.iter().map(symbol).collect()
    }

    /// That each number of type `int` in a state is in a range, first without
    /// those that this needs a quantifier for. A timer can go below the range,
    /// so there is nothing about timers.
    pub fn numbers(&self, cx: &mut Cx, state: &State, range: (i64, i64)) -> R<[String; 2]> {
        let mut all = vec![];
        for slot in &self.slots {
            let (Holds::Value(ty) | Holds::Messages(ty)) = &slot.holds else {
                continue;
            };
            let mut timers = cx.m.actors.iter().flat_map(|actor| {
                let key = |timer| format!("{}.{timer}", actor.name);
                actor.timers.iter().map(key)
            });
            if timers.any(|timer| timer == slot.key) {
                continue;
            }
            let term = &state[&slot.key];
            let one = |cx: &mut Cx, range: Option<(i64, i64)>| {
                cx.int = range;
                let one = match slot.actor {
                    None => cx.assume_fits(ty, term),
                    Some(a) => {
                        let copies = cx.copies(a)?;
                        cx.each(&copies, "Int", |cx, id| {
                            cx.assume_fits(ty, &smt::select(term, id))
                        })
                    }
                };
                cx.int = None;
                one
            };
            let fits = one(cx, Some(range))?;
            if fits != one(cx, None)? {
                all.push(fits);
            }
        }
        let some = all.iter().filter(|fits| !fits.contains("(forall "));
        Ok([smt::and(some), smt::and(&all)])
    }

    /// What the types say about a state.
    pub fn domain(&self, cx: &mut Cx, state: &State) -> R<String> {
        let mut all = vec![];
        for slot in &self.slots {
            let term = &state[&slot.key];
            let one = |cx: &mut Cx, term: &str| match &slot.holds {
                Holds::Value(ty) | Holds::Messages(ty) => cx.assume_fits(ty, term),
                Holds::Position(steps) => {
                    Ok(smt::or(steps.iter().map(|p| smt::eq(term, &smt::int(*p)))))
                }
                Holds::Crashed => Ok("true".into()),
            };
            all.push(match slot.actor {
                None => one(cx, term)?,
                Some(a) => {
                    let copies = cx.copies(a)?;
                    cx.each(&copies, "Int", |cx, id| one(cx, &smt::select(term, id)))?
                }
            });
        }
        Ok(smt::and(all))
    }

    /// The initial states.
    pub fn initial(&self, cx: &mut Cx<'a>, state: &State) -> R<String> {
        let empty = State::new();
        let mut all = vec![self.domain(cx, state)?];
        for v in &cx.m.vars {
            let env = Env::new(&empty);
            let ty = cx.ty(&v.ty)?;
            let value = Val::Term(ty, state[&v.name.name].clone());
            all.push(self.starts(cx, &env, v.init.as_ref(), &value, v.span)?);
        }
        for (a, actor) in cx.m.actors.iter().enumerate() {
            let copies = cx.copies(a)?;
            for v in &actor.vars {
                let ty = cx.ty(&v.ty)?;
                let array = state[&format!("{}.{}", actor.name, v.name.name)].clone();
                all.push(cx.each(&copies, "Int", |cx, id| {
                    let mut env = Env::new(&empty);
                    env.me = Some((a, id.into()));
                    let value = Val::Term(ty.clone(), smt::select(&array, id));
                    self.starts(cx, &env, v.init.as_ref(), &value, v.span)
                })?);
            }
            for (key, value) in [
                (
                    format!("{}@", actor.name),
                    self.codes[a].as_ref().map(|p| p.entry.to_string()),
                ),
                (format!("{}!", actor.name), Some("false".into())),
            ] {
                if let (Some(array), Some(value)) = (state.get(&key), value) {
                    all.push(cx.each(&copies, "Int", |_, id| {
                        Ok(smt::eq(&smt::select(array, id), &value))
                    })?);
                }
            }
        }
        for c in &cx.m.channels {
            let queues = &state[c.name];
            all.push(match c.per {
                None => smt::eq(&format!("(len {queues})"), "0"),
                Some(a) => {
                    let copies = cx.copies(a)?;
                    cx.each(&copies, "Int", |_, id| {
                        let queue = smt::select(queues, id);
                        Ok(smt::eq(&format!("(len {queue})"), "0"))
                    })?
                }
            });
        }
        let env = Env::new(state);
        for e in &cx.m.assumes {
            all.push(cx.truth(&env, e)?);
        }
        Ok(smt::and(all))
    }

    fn starts(
        &self,
        cx: &mut Cx,
        env: &Env,
        init: Option<&Init>,
        value: &Val,
        span: Span,
    ) -> R<String> {
        match init {
            None | Some(Init::Any(_)) => Ok("true".into()),
            Some(Init::Value(e)) => {
                let mut start = cx.eval(env, e)?;
                if let Val::Term(ty, _) = value {
                    let term = cx.store(&start, ty, span)?;
                    cx.must_fit(ty, &term, "an initial value is outside its type", span)?;
                    // From here on a copy is the name that it stands for.
                    start = Val::Term(ty.clone(), term);
                }
                cx.equal(value, &start, span)
            }
            Some(Init::AnyOf(e)) => {
                let set = cx.eval(env, e)?;
                let set = cx.set(set, span)?;
                if let Val::Term(ty, _) = value {
                    let own = cx.fit(&set, ty, span)?;
                    let sort = sort(cx.m, &own.elem);
                    let fits = cx.each(&own, &sort, |cx, x| cx.fits(ty, x))?;
                    cx.must(fits, "an initial value is outside its type", span);
                }
                cx.contains(&set, value, span)
            }
        }
    }

    /// Every path of every step from a state, and what must hold on the way.
    pub fn steps(&self, cx: &mut Cx<'a>, state: &State) -> R<(Vec<Path>, Vec<Check>)> {
        let mut run = Run {
            cx,
            done: vec![],
            checks: vec![],
            before: state.clone(),
            process: None,
        };
        let start = |name: String| Path {
            name,
            me: None,
            cond: vec![],
            state: state.clone(),
            picks: vec![],
            touched: vec![],
        };
        for action in &run.cx.m.actions {
            run.action(action, start(action.name.name.clone()))?;
        }
        for (a, actor) in run.cx.m.actors.iter().enumerate() {
            let me = format!("me!{}", actor.name);
            let copies = run.cx.copies(a)?;
            let start = |name: &str| {
                let mut path = start(format!("{}.{name}", actor.name));
                path.me = Some((a, me.clone()));
                path.cond.push(copies.has(&me));
                path.touched.push(("Int".into(), me.clone()));
                path
            };
            let flag = format!("{}!", actor.name);
            let crashed = state.get(&flag).map(|f| smt::select(f, &me));
            let up = |mut path: Path| {
                path.cond.extend(crashed.as_ref().map(|c| smt::not(c)));
                path
            };
            for action in &actor.actions {
                run.action(action, up(start(&action.name.name)))?;
            }
            for h in &actor.handlers {
                run.handler(h, up(start(&handler_name(&h.event))))?;
            }
            for queue in ignoring(run.cx.m, actor)? {
                run.ignore(actor, queue, up(start("ignores a message")))?;
            }
            let position = format!("{}@", actor.name);
            if let Some(p) = &self.codes[a] {
                run.process = Some(position.clone());
                for (at, label) in &p.steps {
                    let mut path = up(start(label));
                    let now = smt::select(&state[&position], &me);
                    path.cond.push(smt::eq(&now, &at.to_string()));
                    for path in run.run(&p.code, *at, path, vec![], vec![])? {
                        run.end(path);
                    }
                }
                run.process = None;
            }
            if let Some(crashed) = &crashed {
                let mut path = up(start("crash"));
                let set = |path: &mut Path, key: &str, value: &str| {
                    let new = smt::store(&path.state[key], &me, value);
                    path.state.insert(key.into(), new);
                };
                set(&mut path, &flag, "true");
                run.done.push(path);
                if let Some(names) = &actor.restart {
                    let mut path = start("restart");
                    path.cond.push(crashed.clone());
                    set(&mut path, &flag, "false");
                    if let Some(p) = &self.codes[a] {
                        set(&mut path, &position, &p.entry.to_string());
                    }
                    for var in &actor.vars {
                        if actor.timers.contains(&var.name.name.as_str()) {
                            let ty = run.cx.ty(&var.ty)?;
                            let key = format!("{}.{}", actor.name, var.name.name);
                            set(&mut path, &key, &run.cx.none(&ty));
                        }
                    }
                    for name in names {
                        run.reset(self, a, name, &me, &mut path)?;
                    }
                    run.done.push(path);
                }
            }
        }
        run.tick(start("time passes".into()))?;
        for channel in &run.cx.m.channels {
            if channel.lossy {
                run.fault(channel, false, start(String::new()))?;
            }
            if channel.duplicate {
                run.fault(channel, true, start(String::new()))?;
            }
        }
        Ok((run.done, run.checks))
    }

    /// A state where no step has to be possible.
    pub fn ended(&self, cx: &mut Cx<'a>, state: &State) -> R<String> {
        let env = Env::new(state);
        let mut any = vec![];
        for e in &cx.m.done {
            // A condition that hits an error does not hold.
            let before = std::mem::take(&mut cx.duties);
            let holds = cx.truth(&env, e)?;
            let duties = std::mem::replace(&mut cx.duties, before);
            let duties = duties.into_iter().map(|d| d.cond);
            any.push(smt::and(duties.chain([holds])));
        }
        let mut all = vec![];
        for (a, actor) in cx.m.actors.iter().enumerate() {
            if self.codes[a].is_some() {
                let copies = cx.copies(a)?;
                let position = &state[&format!("{}@", actor.name)];
                all.push(cx.each(&copies, "Int", |_, id| {
                    Ok(smt::eq(&smt::select(position, id), &smt::int(DONE)))
                })?);
            }
        }
        if !all.is_empty() {
            any.push(smt::and(all));
        }
        Ok(smt::or(any))
    }
}

type Locals = Vec<(String, Val)>;

/// The name of a handler, as the checker writes it.
fn handler_name(event: &Expr) -> String {
    let name = match &event.kind {
        E::Call { callee, .. } => callee,
        _ => event,
    };
    match &name.kind {
        E::Name(n) => format!("on {}", n.name),
        _ => "on message".into(),
    }
}

/// The queues that an actor with `ignore` drops messages from.
fn ignoring<'a>(m: &'a Model<'a>, actor: &Actor<'a>) -> R<Vec<&'a Expr>> {
    let mut out: Vec<(&str, &Expr)> = vec![];
    if actor.ignored.is_empty() {
        return Ok(vec![]);
    }
    for queue in actor.handlers.iter().filter_map(|h| h.channel.as_ref()) {
        let channel = channel_named(m, queue)?;
        if !out.iter().any(|(c, _)| *c == channel.name) {
            out.push((channel.name, queue));
        }
    }
    Ok(out.into_iter().map(|(_, queue)| queue).collect())
}

/// A queue of a channel.
struct Queue<'a> {
    channel: &'a Channel<'a>,
    /// The copy it belongs to.
    copy: Option<String>,
    term: String,
    message: Ty,
    capacity: String,
}

impl Queue<'_> {
    fn len(&self) -> String {
        format!("(len {})", self.term)
    }

    fn item(&self, at: &str) -> String {
        smt::select(&format!("(items {})", self.term), at)
    }

    fn full(&self) -> String {
        smt::less(">=", &self.len(), &self.capacity)
    }

    /// The queue with a message at its end.
    fn with(&self, message: &str) -> String {
        let (len, items) = (self.len(), format!("(items {})", self.term));
        let items = smt::store(&items, &len, message);
        format!("(lst {} {items})", smt::math("+", &len, "1"))
    }

    /// The queue with each item from another position.
    fn moved(&self, cx: &mut Cx, len: &str, from: impl Fn(&str) -> String) -> String {
        if let Some(places) = short(&self.term, &self.capacity) {
            let mut items = format!("(items {})", self.term);
            for (i, _) in places {
                items = smt::store(&items, &i, &self.item(&from(&i)));
            }
            return format!("(lst {len} {items})");
        }
        let i = cx.fresh();
        let item = self.item(&from(&i));
        format!("(lst {len} (lambda (({i} Int)) {item}))")
    }

    /// The queue without the message at a position.
    fn without(&self, cx: &mut Cx, at: &str) -> String {
        self.moved(cx, &smt::math("-", &self.len(), "1"), |i| {
            let next = smt::math("+", i, "1");
            match at {
                "0" => next,
                _ => smt::ite(&smt::less("<", i, at), i, &next),
            }
        })
    }

    /// The queue with the message at a position twice.
    fn twice(&self, cx: &mut Cx, at: &str) -> String {
        self.moved(cx, &smt::math("+", &self.len(), "1"), |i| {
            let before = smt::math("-", i, "1");
            smt::ite(&smt::less("<=", i, at), i, &before)
        })
    }

    /// Replaces the queue in a state.
    fn put(&self, path: &mut Path, new: String) {
        let key = self.channel.name;
        let new = match &self.copy {
            Some(id) => {
                path.touched.push(("Int".into(), id.clone()));
                smt::store(&path.state[key], id, &new)
            }
            None => new,
        };
        path.state.insert(key.into(), new);
    }
}

/// The channel of `net` or `inbox[s]`.
fn channel_named<'a>(m: &'a Model<'a>, e: &Expr) -> R<&'a Channel<'a>> {
    let name = match &e.kind {
        E::Index { base, .. } => base,
        _ => e,
    };
    if let E::Name(n) = &name.kind {
        if let Some(Name::Channel(c)) = m.names.get(n.name.as_str()) {
            return Ok(&m.channels[*c]);
        }
    }
    Err(m.stop(e.span, "this channel"))
}

/// The queue `net` or `inbox[s]`.
fn queue<'a>(cx: &mut Cx<'a>, env: &Env, e: &Expr) -> R<Queue<'a>> {
    let channel = channel_named(cx.m, e)?;
    let index = match &e.kind {
        E::Index { index, .. } => Some(index),
        _ => None,
    };
    let copy = match (channel.per, index) {
        (None, None) => None,
        (Some(a), Some(index)) => {
            let key = cx.eval(env, index)?;
            Some(cx.copy(a, &key, index.span)?)
        }
        _ => return cx.stop(e.span, "this channel"),
    };
    one_queue(cx, env.state, channel, copy)
}

/// A value as a message of a channel.
fn message_term(cx: &mut Cx, to: &Channel, value: &Val, span: Span) -> R<String> {
    let ty = cx.ty(to.message)?;
    let message = cx.store(value, &ty, span)?;
    let why = format!("the message does not have the type of `{}`", to.name);
    cx.must_fit(&ty, &message, why, span)?;
    Ok(message)
}

fn one_queue<'a>(
    cx: &mut Cx<'a>,
    state: &State,
    channel: &'a Channel<'a>,
    copy: Option<String>,
) -> R<Queue<'a>> {
    let all = &state[channel.name];
    let empty = State::new();
    Ok(Queue {
        channel,
        term: match &copy {
            Some(id) => smt::select(all, id),
            None => all.clone(),
        },
        copy,
        message: cx.ty(channel.message)?,
        capacity: cx.int(&Env::new(&empty), channel.capacity)?,
    })
}

struct Run<'c, 'a> {
    cx: &'c mut Cx<'a>,
    done: Vec<Path>,
    checks: Vec<Check>,
    /// The state before the step.
    before: State,
    /// The variable with the position of the process that takes the step.
    process: Option<String>,
}

/// A part of a stored value.
enum Place {
    Key(String),
    Item(String),
    Part(usize, usize),
    Field(usize, usize),
}

impl<'a> Run<'_, 'a> {
    fn action(&mut self, action: &'a qedo_core::ast::ActionDecl, path: Path) -> R<()> {
        let mut code: Vec<Op> = action
            .params
            .iter()
            .map(|p| Op::Param(&p.name.name, &p.ty))
            .collect();
        let mut at = Labels::default();
        block(self.cx, &action.body, &mut code, &mut at)?;
        if !at.thens.is_empty() {
            return self.cx.stop(action.span, "`then` in an action");
        }
        code.push(Op::End);
        for path in self.run(&code, 0, path, vec![], vec![])? {
            self.end(path);
        }
        Ok(())
    }

    fn handler(&mut self, h: &'a Handler, path: Path) -> R<()> {
        let Some(channel) = &h.channel else {
            return self.cx.stop(h.span, "a handler without a channel");
        };
        let mut code = vec![Op::Receive(&h.event, channel)];
        block(self.cx, &h.body, &mut code, &mut Labels::default())?;
        code.push(Op::End);
        for path in self.run(&code, 0, path, vec![], vec![])? {
            self.end(path);
        }
        Ok(())
    }

    /// Drops a message that the actor ignores.
    fn ignore(&mut self, actor: &Actor<'a>, name: &'a Expr, mut path: Path) -> R<()> {
        let queue = self.eval(&mut path, &vec![], |cx, env| queue(cx, env, name))?;
        let (at, message) = self.deliver(&mut path, &queue);
        let mut any = vec![];
        for e in &actor.ignored {
            let E::Name(n) = &e.kind else {
                return self.cx.stop(e.span, "this message in `ignore`");
            };
            any.push(named(self.cx, &message, &n.name)?);
        }
        path.cond.push(smt::or(any));
        let rest = queue.without(self.cx, &at);
        queue.put(&mut path, rest);
        self.done.push(path);
        Ok(())
    }

    /// Loses a message of a channel, or copies it.
    fn fault(&mut self, channel: &'a Channel<'a>, twice: bool, mut path: Path) -> R<()> {
        path.name = match twice {
            true => format!("duplicate a message in {}", channel.name),
            false => format!("lose a message from {}", channel.name),
        };
        let copy = match channel.per {
            None => None,
            Some(a) => {
                let copy = self.unwritten(&mut path, "queue", Ty::Actor(a));
                let has = self.cx.copies(a)?.has(&copy);
                path.cond.push(has);
                Some(copy)
            }
        };
        let state = path.state.clone();
        let queue = one_queue(self.cx, &state, channel, copy)?;
        let at = self.position(&mut path, &queue);
        let new = match twice {
            true => {
                path.cond.push(smt::not(&queue.full()));
                queue.twice(self.cx, &at)
            }
            false => queue.without(self.cx, &at),
        };
        queue.put(&mut path, new);
        self.done.push(path);
        Ok(())
    }

    /// Any position of a queue that has a message.
    fn position(&mut self, path: &mut Path, queue: &Queue) -> String {
        let at = self.unwritten(path, "message", Ty::Int);
        let shown = (queue.message.clone(), queue.item(&at));
        if let Some(pick) = path.picks.last_mut() {
            pick.shown = Some(shown);
        }
        let inside = [smt::less("<=", "0", &at), smt::less("<", &at, &queue.len())];
        path.cond.extend(inside);
        at
    }

    /// The position of a message that can arrive next, and the message.
    fn deliver(&mut self, path: &mut Path, queue: &Queue) -> (String, Val) {
        let at = match queue.channel.reorder {
            true => self.position(path, queue),
            false => {
                path.cond.push(smt::less("<", "0", &queue.len()));
                "0".into()
            }
        };
        let message = Val::Term(queue.message.clone(), queue.item(&at));
        (at, message)
    }

    fn receive(
        &mut self,
        path: &mut Path,
        locals: &mut Locals,
        pattern: &'a Expr,
        channel: &'a Expr,
    ) -> R<()> {
        let queue = self.eval(path, locals, |cx, env| queue(cx, env, channel))?;
        let (at, message) = self.deliver(path, &queue);
        let (cond, bound) =
            self.eval(path, locals, |cx, env| matches(cx, env, pattern, &message))?;
        path.cond.push(cond);
        locals.extend(bound);
        let rest = queue.without(self.cx, &at);
        queue.put(path, rest);
        Ok(())
    }

    fn send(
        &mut self,
        path: &mut Path,
        locals: &Locals,
        message: &'a Expr,
        channel: &'a Expr,
    ) -> R<()> {
        let (queue, message) = self.eval(path, locals, |cx, env| {
            let value = cx.eval(env, message)?;
            let to = channel_named(cx.m, channel)?;
            let message = message_term(cx, to, &value, message.span)?;
            Ok((queue(cx, env, channel)?, message))
        })?;
        let new = queue.with(&message);
        let new = match queue.channel.drop_when_full {
            true => smt::ite(&queue.full(), &queue.term, &new),
            false => {
                path.cond.push(smt::not(&queue.full()));
                new
            }
        };
        queue.put(path, new);
        Ok(())
    }

    /// Sends a message to the queue of every copy.
    fn broadcast(
        &mut self,
        path: &mut Path,
        locals: &Locals,
        message: &'a Expr,
        channel: &'a Expr,
        span: Span,
    ) -> R<()> {
        let (channel, message) = self.eval(path, locals, |cx, env| {
            let value = cx.eval(env, message)?;
            let channel = channel_named(cx.m, channel)?;
            Ok((channel, message_term(cx, channel, &value, message.span)?))
        })?;
        let Some(a) = channel.per else {
            return self.cx.stop(span, "this channel");
        };
        let state = path.state.clone();
        let copies = self.cx.copies(a)?;
        let after = |cx: &mut Cx<'a>, id: &str| -> R<(String, String)> {
            let queue = one_queue(cx, &state, channel, Some(id.into()))?;
            let new = queue.with(&message);
            Ok(match channel.drop_when_full {
                true => ("true".into(), smt::ite(&queue.full(), &queue.term, &new)),
                false => (smt::not(&queue.full()), new),
            })
        };
        let room = |cx: &mut Cx<'a>, id: &str| Ok(after(cx, id)?.0);
        let room = self.cx.each(&copies, "Int", room)?;
        path.cond.push(room);
        let old = state[channel.name].clone();
        let new = match &copies.items {
            Some(items) => {
                let mut new = old;
                for (id, _) in items {
                    path.touched.push(("Int".into(), id.clone()));
                    new = smt::store(&new, id, &after(self.cx, id)?.1);
                }
                new
            }
            None => {
                let (_, new) = after(self.cx, &copies.var)?;
                let new = smt::ite(&copies.cond, &new, &smt::select(&old, &copies.var));
                format!("(lambda (({} Int)) {new})", copies.var)
            }
        };
        path.state.insert(channel.name.into(), new);
        Ok(())
    }

    /// Ends the step, and the process if this is one.
    fn end(&mut self, path: Path) {
        self.goto(path, DONE);
    }

    fn goto(&mut self, mut path: Path, to: i64) {
        if let (Some(position), Some((_, me))) = (&self.process, &path.me) {
            let new = smt::store(&path.state[position], me, &smt::int(to));
            path.state.insert(position.clone(), new);
        }
        self.done.push(path);
    }

    /// Evaluates a part, and adds what it relies on to the path.
    fn eval<T>(
        &mut self,
        path: &mut Path,
        locals: &Locals,
        part: impl FnOnce(&mut Cx<'a>, &Env) -> R<T>,
    ) -> R<T> {
        let state = path.state.clone();
        let before = self.before.clone();
        let mut env = Env::new(&state);
        env.before = Some(&before);
        env.me = path.me.clone();
        env.locals = locals.clone();
        let result = part(self.cx, &env);
        for duty in std::mem::take(&mut self.cx.duties) {
            let known = match self.cx.strict {
                true => duty.cond,
                false => {
                    let sure = duty.sure.clone();
                    let path = path.clone();
                    self.checks.push(Check { path, duty });
                    sure
                }
            };
            if known != "true" {
                path.cond.push(known);
            }
        }
        result
    }

    /// Runs the code from a position. Returns the paths that reach its end.
    /// `scopes` has the number of locals outside of each open scope.
    fn run(
        &mut self,
        code: &[Op<'a>],
        mut at: usize,
        mut path: Path,
        mut locals: Locals,
        mut scopes: Vec<usize>,
    ) -> R<Vec<Path>> {
        loop {
            if path.cond.iter().any(|c| c == "false") {
                return Ok(vec![]);
            }
            self.few(&self.done)?;
            if self.cx.until.is_some_and(|until| Instant::now() >= until) {
                return self.cx.stop(self.cx.at, "steps that there is no time for");
            }
            if path.state.values().any(|term| term.len() > LONGEST) {
                let what = "a step that changes one queue or variable this many times";
                return self.cx.stop(self.cx.at, what);
            }
            match &code[at] {
                Op::Enter => scopes.push(locals.len()),
                Op::Leave => locals.truncate(scopes.pop().unwrap_or(0)),
                Op::Jump(to) => {
                    at = *to;
                    continue;
                }
                Op::Then(next) => {
                    self.goto(path, *next as i64);
                    return Ok(vec![]);
                }
                Op::Stop => {
                    self.end(path);
                    return Ok(vec![]);
                }
                Op::End => return Ok(vec![path]),
                Op::Param(name, ty) => {
                    let ty = self.cx.ty(ty)?;
                    let symbol = self.pick(&mut path, name, ty.clone());
                    let fits = self.cx.assume_fits(&ty, &symbol)?;
                    path.cond.push(fits);
                    locals.push(((*name).into(), Val::Term(ty, symbol)));
                }
                Op::Receive(pattern, channel) => {
                    self.receive(&mut path, &mut locals, pattern, channel)?
                }
                Op::Test(cond, to) => {
                    let cond = self.eval(&mut path, &locals, |cx, env| cx.truth(env, cond))?;
                    let mut yes = path.clone();
                    yes.cond.push(cond.clone());
                    let mut out = self.run(code, at + 1, yes, locals.clone(), scopes.clone())?;
                    path.cond.push(smt::not(&cond));
                    out.extend(self.run(code, *to, path, locals, scopes)?);
                    self.few_yet(&out)?;
                    return Ok(out);
                }
                Op::Case(value, pattern, to) => {
                    let (cond, bound) = self.eval(&mut path, &locals, |cx, env| {
                        let value = cx.eval(env, value)?;
                        matches(cx, env, pattern, &value)
                    })?;
                    let mut yes = path.clone();
                    yes.cond.push(cond.clone());
                    let mut inner = locals.clone();
                    inner.extend(bound);
                    let mut out = self.run(code, at + 1, yes, inner, scopes.clone())?;
                    path.cond.push(smt::not(&cond));
                    // The scope of the case closes before the next one.
                    scopes.pop();
                    out.extend(self.run(code, *to, path, locals, scopes)?);
                    self.few_yet(&out)?;
                    return Ok(out);
                }
                Op::For(names, domain, body) => {
                    let items = self.eval(&mut path, &locals, |cx, env| {
                        let value = cx.eval(env, domain)?;
                        cx.in_order(value, domain.span)
                    })?;
                    let mut paths = vec![path];
                    for (value, held) in items {
                        let mut inner = locals.clone();
                        self.name(&mut inner, names, value, domain.span)?;
                        let mut next = vec![];
                        for mut path in paths {
                            let before = path.clone();
                            let mut after = vec![];
                            if held != "true" {
                                let mut skip = path.clone();
                                skip.cond.push(smt::not(&held));
                                after.push(skip);
                            }
                            path.cond.push(held.clone());
                            after.extend(self.run(body, 0, path, inner.clone(), vec![])?);
                            next.extend(join(&before, after));
                            self.few(&next)?;
                        }
                        paths = next;
                    }
                    let mut out = vec![];
                    for path in paths {
                        out.extend(self.run(code, at + 1, path, locals.clone(), scopes.clone())?);
                    }
                    return Ok(out);
                }
                Op::Do(s) => {
                    if !self.simple(s, &mut path, &mut locals)? {
                        return Ok(vec![]);
                    }
                    self.cx.at = s.span;
                }
            }
            at += 1;
        }
    }

    /// The same for paths that a `for` can still join. A search with a time
    /// limit does without them.
    fn few_yet(&self, paths: &[Path]) -> R<()> {
        match self.cx.until {
            Some(_) => self.few(paths),
            None => Ok(()),
        }
    }

    /// Fails if these paths through a step are too many.
    fn few(&self, paths: &[Path]) -> R<()> {
        match paths.get(MOST_PATHS) {
            Some(_) => self.cx.stop(self.cx.at, "steps with this many paths"),
            None => Ok(()),
        }
    }

    /// Gives a value a name, or each part of a tuple.
    fn name(&self, locals: &mut Locals, names: &[Ident], value: Val, span: Span) -> R<()> {
        if let [name] = names {
            locals.push((name.name.clone(), value));
            return Ok(());
        }
        if width(&value) != Some(names.len()) {
            return self.cx.stop(span, "these names for the parts of a value");
        }
        let parts = names.iter().enumerate();
        locals.extend(parts.map(|(i, name)| (name.name.clone(), part(&value, i))));
        Ok(())
    }

    fn pick(&mut self, path: &mut Path, name: &str, ty: Ty) -> String {
        let symbol = format!("pick!{}!{name}", path.picks.len());
        path.touched.push((sort(self.cx.m, &ty), symbol.clone()));
        path.picks.push(Pick {
            symbol: symbol.clone(),
            ty,
            name: name.into(),
            shown: None,
            written: true,
        });
        symbol
    }

    /// The same for a choice without a `pick` in the model.
    fn unwritten(&mut self, path: &mut Path, name: &str, ty: Ty) -> String {
        let symbol = self.pick(path, name, ty);
        path.picks
            .iter_mut()
            .for_each(|pick| pick.written &= pick.symbol != symbol);
        symbol
    }

    /// Runs a statement without parts. False if the path ends here.
    fn simple(&mut self, s: &'a Stmt, path: &mut Path, locals: &mut Locals) -> R<bool> {
        match &s.kind {
            StmtKind::When(e) => {
                let cond = self.eval(path, locals, |cx, env| cx.truth(env, e))?;
                path.cond.push(cond);
            }
            StmtKind::Assert { cond, message } => {
                let why = match message {
                    Some(m) => m.value.clone(),
                    None => "the assertion fails".into(),
                };
                self.eval(path, locals, |cx, env| {
                    let cond = cx.truth(env, cond)?;
                    cx.must(cond, why, s.span);
                    Ok(())
                })?;
            }
            StmtKind::Fail(m) => {
                self.eval(path, locals, |cx, _| {
                    cx.must("false".into(), m.value.clone(), s.span);
                    Ok(())
                })?;
                return Ok(false);
            }
            StmtKind::Let { names, value } => {
                let value = self.eval(path, locals, |cx, env| cx.eval(env, value))?;
                self.name(locals, names, value, s.span)?;
            }
            StmtKind::Pick { name, domain, .. } => {
                let set = self.eval(path, locals, |cx, env| {
                    let value = cx.eval(env, domain)?;
                    cx.set(value, domain.span)
                })?;
                let symbol = self.pick(path, &name.name, set.elem.clone());
                path.cond.push(set.has(&symbol));
                locals.push((name.name.clone(), Val::Term(set.elem, symbol)));
            }
            StmtKind::Assign { target, op, value } => {
                let (key, term, touched) = self.eval(path, locals, |cx, env| {
                    assign(cx, env, target, *op, value, s.span)
                })?;
                path.state.insert(key, term);
                path.touched.extend(touched);
            }
            StmtKind::StartTimer { timer, duration } => {
                let (key, term, touched) = self.eval(path, locals, |cx, env| {
                    cx.int(env, duration)?;
                    assign(cx, env, timer, AssignOp::Set, duration, s.span)
                })?;
                path.state.insert(key, term);
                path.touched.extend(touched);
            }
            StmtKind::Send { message, channel } => self.send(path, locals, message, channel)?,
            StmtKind::Broadcast { message, channel } => {
                self.broadcast(path, locals, message, channel, s.span)?
            }
            _ => return self.cx.stop(s.span, "this statement"),
        }
        Ok(true)
    }

    /// Every timer that still has time left has one less, in one step.
    fn tick(&mut self, mut path: Path) -> R<()> {
        let mut any = vec![];
        for (a, actor) in self.cx.m.actors.iter().enumerate() {
            if actor.timers.is_empty() {
                continue;
            }
            let copies = self.cx.copies(a)?;
            for var in &actor.vars {
                let name = var.name.name.as_str();
                if !actor.timers.contains(&name) {
                    continue;
                }
                let Ty::Opt(time) = self.cx.ty(&var.ty)? else {
                    unreachable!("a timer can be `none`");
                };
                let key = format!("{}.{name}", actor.name);
                // Time passes one by one, so nothing below 0 or left out.
                match &*time {
                    Ty::Int => {}
                    Ty::Range(lo, _) if smt::less("<=", lo, "0") == "true" => {}
                    Ty::OneOf {
                        names: false,
                        items,
                    } if items.iter().all(|i| {
                        let next = |n: i64| n <= 0 || items.contains(&(n - 1).to_string());
                        smt::number(i).is_some_and(next)
                    }) => {}
                    _ => {
                        return self
                            .cx
                            .stop(var.span, "a timer that cannot count down to 0")
                    }
                }
                let old = path.state[&key].clone();
                let runs = |id: &str| {
                    let left = smt::select(&old, id);
                    let more = smt::less(">", &some(&left), "0");
                    smt::and([smt::not(&is_none(&left)), more])
                };
                any.push(match &copies.items {
                    Some(items) => smt::or(
                        items
                            .iter()
                            .map(|(id, _)| smt::and([copies.has(id), runs(id)])),
                    ),
                    None => exists(
                        &copies.var,
                        "Int",
                        &smt::and([copies.cond.clone(), runs(&copies.var)]),
                    ),
                });
                let less = |id: &str| {
                    let left = smt::select(&old, id);
                    let less = format!("(some {})", smt::math("-", &some(&left), "1"));
                    smt::ite(&runs(id), &less, &left)
                };
                let new = match &copies.items {
                    Some(items) => items.iter().fold(old.clone(), |new, (id, _)| {
                        path.touched.push(("Int".into(), id.clone()));
                        smt::store(&new, id, &less(id))
                    }),
                    None => format!("(lambda (({} Int)) {})", copies.var, less(&copies.var)),
                };
                path.state.insert(key, new);
            }
        }
        if !any.is_empty() {
            path.cond.push(smt::or(any));
            self.done.push(path);
        }
        Ok(())
    }

    /// Gives a variable of a copy one of its initial values.
    fn reset(&mut self, sys: &System, a: usize, name: &str, me: &str, path: &mut Path) -> R<()> {
        let actor = &self.cx.m.actors[a];
        let Some(var) = actor.vars.iter().find(|v| v.name.name == name) else {
            return Ok(());
        };
        let ty = self.cx.ty(&var.ty)?;
        let symbol = self.unwritten(path, name, ty.clone());
        let fits = self.cx.assume_fits(&ty, &symbol)?;
        let value = Val::Term(ty, symbol.clone());
        let start = self.eval(path, &vec![], |cx, _| {
            let empty = State::new();
            let mut env = Env::new(&empty);
            env.me = Some((a, me.into()));
            sys.starts(cx, &env, var.init.as_ref(), &value, var.span)
        })?;
        path.cond.extend([fits, start]);
        let key = format!("{}.{name}", actor.name);
        let new = smt::store(&path.state[&key], me, &symbol);
        path.state.insert(key, new);
        Ok(())
    }
}

/// The paths that leave `before` as one path, unless one of them makes a
/// choice. Without this, each item of a `for` would double the paths.
fn join(before: &Path, after: Vec<Path>) -> Vec<Path> {
    let same = |p: &Path| p.picks.len() == before.picks.len();
    if after.len() < 2 || !after.iter().all(same) {
        return after;
    }
    let mut out = before.clone();
    let taken = |p: &Path| smt::and(&p.cond[before.cond.len()..]);
    out.cond.push(smt::or(after.iter().map(taken)));
    for (key, term) in &mut out.state {
        // The conditions of the paths exclude each other.
        let mut paths = after.iter().rev();
        *term = paths.next().map_or(String::new(), |p| p.state[key].clone());
        for p in paths {
            *term = smt::ite(&taken(p), &p.state[key], term);
        }
    }
    for p in after {
        out.touched
            .extend(p.touched.into_iter().skip(before.touched.len()));
    }
    vec![out]
}

/// A value that is not `none`, and the condition for that.
fn inside(value: &Val) -> (String, Val) {
    match value {
        Val::Term(Ty::Opt(ty), term) => {
            let inner = Val::Term((**ty).clone(), some(term));
            let (cond, value) = inside(&inner);
            (smt::and([smt::not(&is_none(term)), cond]), value)
        }
        _ => ("true".into(), value.clone()),
    }
}

/// Whether a value is this name, or this variant with any fields. A copy of
/// an `actor A in Names` is stored as the name that it stands for.
fn named(cx: &mut Cx, value: &Val, name: &str) -> R<String> {
    let (cond, mut value) = inside(value);
    if let Val::Term(Ty::Actor(a), term) = &value {
        let keyed = matches!(cx.m.actors[*a].copies, qedo_core::ast::Multiplicity::In(_));
        if let (true, keys @ Ty::OneOf { .. }) = (keyed, cx.copies(*a)?.elem) {
            value = Val::Term(keys, term.clone());
        }
    }
    let same = match (cx.m.names.get(name), &value) {
        (Some(Name::Variant(at, _)), Val::Term(Ty::Union(of), term)) if at == of => {
            format!("((_ is C_{name}) {term})")
        }
        (Some(Name::Sym(n)), Val::Term(Ty::OneOf { names: true, .. }, term)) => {
            smt::eq(term, &smt::int(*n))
        }
        _ => "false".into(),
    };
    Ok(smt::and([cond, same]))
}

/// Whether a value has the shape of a pattern, and the names it binds.
fn matches(cx: &mut Cx, env: &Env, pattern: &Expr, value: &Val) -> R<(String, Locals)> {
    let span = pattern.span;
    let (name, args) = match &pattern.kind {
        E::Name(n) if n.name == "_" => return Ok(("true".into(), vec![])),
        E::Name(n) => match cx.m.names.get(n.name.as_str()) {
            Some(Name::Variant(..) | Name::Sym(_)) => {
                return Ok((named(cx, value, &n.name)?, vec![]))
            }
            Some(Name::Const(_) | Name::Any) => {
                let wanted = cx.eval(env, pattern)?;
                return Ok((cx.equal(value, &wanted, span)?, vec![]));
            }
            _ => return Ok(("true".into(), vec![(n.name.clone(), value.clone())])),
        },
        E::Call { callee, args } => match &callee.kind {
            E::Name(n) => (n, args.as_slice()),
            _ => return cx.stop(span, "this pattern"),
        },
        _ => {
            let wanted = cx.eval(env, pattern)?;
            return Ok((cx.equal(value, &wanted, span)?, vec![]));
        }
    };
    let Some(Name::Variant(at, v)) = cx.m.names.get(name.name.as_str()) else {
        return cx.stop(span, "this pattern");
    };
    let (at, v) = (*at, *v);
    let mut cond = named(cx, value, &name.name)?;
    let term = match inside(value).1 {
        // Of another type, the condition is already false.
        Val::Term(Ty::Union(_), term) => term,
        _ => return cx.stop(span, "this pattern"),
    };
    // The names and conditions of a part count for the parts after it.
    let mut env = env.clone();
    let mut bound = vec![];
    let types = cx.field_types(at, v)?;
    let fields = cx.m.fields(at, v);
    for (i, arg) in args.iter().enumerate() {
        let field = match &arg.name {
            Some(n) => fields.iter().position(|f| f.name.name == n.name),
            None => Some(i),
        };
        let Some(field) = field.filter(|f| *f < fields.len()) else {
            return cx.stop(span, "this pattern");
        };
        let select = format!("(f!{}!{} {term})", name.name, fields[field].name.name);
        let part = Val::Term(types[field].clone(), select);
        let (c, b) = cx.under(cond.clone(), |cx| matches(cx, &env, &arg.value, &part))?;
        cond = smt::and([cond, c]);
        env.locals.extend(b.iter().cloned());
        bound.extend(b);
    }
    Ok((cond, bound))
}

/// The variable an assignment changes, its new term, and the positions it
/// writes to.
#[allow(clippy::type_complexity)]
fn assign(
    cx: &mut Cx,
    env: &Env,
    target: &Expr,
    op: AssignOp,
    value: &Expr,
    span: Span,
) -> R<(String, String, Vec<(String, String)>)> {
    // From the variable to the part that changes.
    let mut parts = vec![];
    let mut root = target;
    let (key, copy, mut ty) = loop {
        match &root.kind {
            E::Name(n) => {
                let own = env.me.as_ref().and_then(|(a, id)| {
                    let actor = &cx.m.actors[*a];
                    let var = actor.vars.iter().find(|v| v.name.name == n.name)?;
                    Some((format!("{}.{}", actor.name, n.name), id.clone(), &var.ty))
                });
                break match (own, cx.m.names.get(n.name.as_str())) {
                    (Some((key, id, ty)), _) => (key, Some(id), cx.ty(ty)?),
                    (None, Some(Name::Var(v))) => (n.name.clone(), None, cx.ty(&v.ty)?),
                    _ => return cx.stop(root.span, "an assignment to this"),
                };
            }
            E::Field { base, field } => {
                let quiet = cx.duties.len();
                let of = cx.eval(env, base)?;
                if let Val::Term(Ty::Actor(a), id) = of {
                    // The checker changes the copy that the variable holds,
                    // which the proof does not follow.
                    if in_variable(cx, env, base) {
                        return cx.stop(root.span, "an assignment through this variable");
                    }
                    let actor = &cx.m.actors[a];
                    let var = actor.vars.iter().find(|v| v.name.name == field.name);
                    let Some(var) = var else {
                        return cx.stop(root.span, "an assignment to this");
                    };
                    let key = format!("{}.{}", actor.name, field.name);
                    break (key, Some(id), cx.ty(&var.ty)?);
                }
                cx.duties.truncate(quiet);
                parts.push(root);
                root = base;
            }
            E::Index { base, .. } => {
                parts.push(root);
                root = base;
            }
            _ => return cx.stop(root.span, "an assignment to this"),
        }
    };
    let mut touched = vec![];
    let whole = env.state[&key].clone();
    let mut term = match &copy {
        Some(id) => {
            touched.push(("Int".into(), id.clone()));
            smt::select(&whole, id)
        }
        None => whole.clone(),
    };
    // The value around each part, from the outside in.
    let mut around = vec![];
    for e in parts.iter().rev() {
        let now = Val::Term(ty.clone(), term.clone());
        let (place, next) = match (&e.kind, &ty) {
            (E::Index { index, .. }, Ty::Map(k, _)) => {
                let i = cx.eval(env, index)?;
                let next = cx.index(&now, &i, e.span)?;
                let i = cx.store(&i, k, e.span)?;
                touched.push((sort(cx.m, k), i.clone()));
                (Place::Key(i), next)
            }
            (E::Index { index, .. }, Ty::List(..)) => {
                let i = cx.eval(env, index)?;
                let next = cx.index(&now, &i, e.span)?;
                (Place::Item(cx.number(&i, e.span)?), next)
            }
            (E::Index { index, .. }, Ty::Tuple(ts)) => {
                let i = cx.eval(env, index)?;
                let next = cx.index(&now, &i, e.span)?;
                let i = cx.number(&i, e.span)?;
                let i = smt::number(&i).unwrap_or(0) as usize;
                (Place::Part(i, ts.len()), next)
            }
            (E::Field { field, .. }, Ty::Record(at)) => {
                let fields = cx.m.fields(*at, 0);
                let Some(i) = fields.iter().position(|f| f.name.name == field.name) else {
                    return cx.stop(e.span, "an assignment to this");
                };
                (Place::Field(*at, i), cx.record_part(&now, i, e.span)?)
            }
            _ => return cx.stop(e.span, "an assignment to this"),
        };
        let Val::Term(next_ty, next_term) = next else {
            return cx.stop(e.span, "an assignment to this");
        };
        around.push((place, term));
        (ty, term) = (next_ty, next_term);
    }
    let value = match op {
        AssignOp::Set => {
            let mut value = cx.eval(env, value)?;
            if !matches!(ty, Ty::Opt(_)) {
                value = cx.present(&value, span);
            }
            cx.store(&value, &ty, span)?
        }
        AssignOp::Add | AssignOp::Sub => {
            let change = cx.int(env, value)?;
            if !ty.is_int() {
                return cx.stop(span, "this change of a value");
            }
            let op = if op == AssignOp::Add { "+" } else { "-" };
            smt::math(op, &term, &change)
        }
    };
    let global = cx.m.vars.iter().any(|v| v.name.name == key);
    let own = key.rsplit('.').next().filter(|_| !global);
    let shown = own.unwrap_or(&key).to_owned();
    cx.must_fit(&ty, &value, format!("`{shown}` leaves its type"), span)?;
    let mut new = value;
    for (place, old) in around.into_iter().rev() {
        new = match place {
            Place::Key(i) => smt::store(&old, &i, &new),
            Place::Item(i) => {
                let items = smt::store(&format!("(items {old})"), &i, &new);
                format!("(lst (len {old}) {items})")
            }
            Place::Part(at, n) => {
                let part = |i| match i == at {
                    true => new.clone(),
                    false => format!("(at{i}of{n} {old})"),
                };
                let parts: Vec<_> = (0..n).map(part).collect();
                format!("(tup{n} {})", parts.join(" "))
            }
            Place::Field(of, at) => {
                let name = cx.m.types[of].0;
                let field = |(i, f): (usize, &qedo_core::ast::Field)| match i == at {
                    true => new.clone(),
                    false => format!("(f!{name}!{} {old})", f.name.name),
                };
                let fields: Vec<_> = cx.m.fields(of, 0).iter().enumerate().map(field).collect();
                format!("(C_{name} {})", fields.join(" "))
            }
        };
    }
    let new = match &copy {
        Some(id) => smt::store(&whole, id, &new),
        None => new,
    };
    Ok((key, new, touched))
}

/// Whether an expression reads a part of a variable.
fn in_variable(cx: &Cx, env: &Env, e: &Expr) -> bool {
    match &e.kind {
        E::Name(n) => {
            let name = n.name.as_str();
            let own = env.me.as_ref().map(|(a, _)| &cx.m.actors[*a].vars);
            let own = own.is_some_and(|vars| vars.iter().any(|v| v.name.name == name));
            let var = matches!(cx.m.names.get(name), Some(Name::Var(_)));
            !env.locals.iter().any(|(l, _)| l == name) && (own || var)
        }
        E::Index { base, .. } => in_variable(cx, env, base),
        E::Field { .. } => true,
        _ => false,
    }
}
