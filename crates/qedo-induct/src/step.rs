//! The steps of a model: every path through every action and process step.

use crate::expr::{part, sort, Cx, Duty, Env, State, R};
use crate::model::Name;
use crate::smt;
use crate::value::{Ty, Val};
use qedo_core::ast::{AssignOp, Expr, ExprKind as E, Init, Stmt, StmtKind, TypeExpr};
use qedo_core::Span;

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
    /// The flag says whether this runs a statement, and not just looks for the
    /// next `then`: that of an `if` or `match` with a `then` in it does not.
    Test(&'a Expr, usize, bool),
    Case(&'a Expr, &'a Expr, usize, bool),
    For(&'a [qedo_core::ast::Ident], &'a Expr, Vec<Op<'a>>),
    Jump(usize),
    /// The end of a `loop:` that starts there. If the pass ended a step and
    /// nothing has run since, the next pass goes on in the same step.
    /// Otherwise this ends the step, as `Then` does.
    Again(usize),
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
    /// Where the step started, or the start of the `loop:` that it went back
    /// to since.
    from: usize,
    /// Something has run since.
    ran: bool,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub symbol: String,
    pub ty: Ty,
    pub name: String,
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
    thens: Vec<(usize, Option<&'a str>, usize)>,
    /// The end of each `loop:` that seems to end a step in every pass.
    ends: Vec<(usize, usize)>,
    /// Nothing has run yet in the current step.
    fresh: bool,
}

/// What a variable of the state holds.
#[derive(Clone, Debug)]
pub enum Holds {
    Value(Ty),
    /// The position of a process: one of these.
    Position(Vec<usize>),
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
            Holds::Value(ty) => sort(cx.m, ty),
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
            Op::Jump(to) | Op::Again(to) => at = to,
            Op::Enter | Op::Leave => at += 1,
            _ => return Some(at),
        }
    }
    None
}

/// Whether a step that starts at `start` may end at the end of a loop, by
/// having the next one start at `head`.
fn may_end(code: &[Op], start: usize, head: usize) -> bool {
    let mut seen = std::collections::HashSet::new();
    // With each place, whether something has run, and where the step started
    // or the loop that it went back to since.
    let mut todo = vec![(start, false, start)];
    while let Some((at, ran, from)) = todo.pop() {
        if !seen.insert((at, ran, from)) {
            continue;
        }
        match code[at] {
            Op::Then(_) | Op::Stop | Op::End => {}
            Op::Again(to) if ran || from <= to => {
                if to == head {
                    return true;
                }
            }
            Op::Again(to) => todo.push((to, ran, to)),
            Op::Jump(to) => todo.push((to, ran, from)),
            Op::Test(_, to, acts) | Op::Case(_, _, to, acts) => {
                todo.extend([to, at + 1].map(|to| (to, ran || acts, from)))
            }
            Op::Do(_) | Op::For(..) => todo.push((at + 1, true, from)),
            Op::Enter | Op::Leave | Op::Param(..) => todo.push((at + 1, ran, from)),
        }
    }
    false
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
    let line = cx.m.line(s.span);
    let (start, thens) = (code.len(), at.thens.len());
    match &s.kind {
        StmtKind::If {
            branches,
            otherwise,
        } => {
            let mut ends = vec![];
            let mut fresh = fresh_before || otherwise.is_some();
            for (cond, body) in branches {
                let test = code.len();
                code.push(Op::Jump(0));
                at.fresh = false;
                block(cx, body, code, at)?;
                fresh &= at.fresh;
                ends.push(code.len());
                code.push(Op::Jump(0));
                code[test] = Op::Test(cond, code.len(), false);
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
                code.push(Op::Enter);
                let test = code.len();
                code.push(Op::Jump(0));
                at.fresh = false;
                block(cx, &case.body, code, at)?;
                fresh &= at.fresh;
                code.push(Op::Leave);
                ends.push(code.len());
                code.push(Op::Jump(0));
                code[test] = Op::Case(scrutinee, &case.pattern, code.len(), false);
            }
            at.fresh = fresh;
            for end in ends {
                code[end] = Op::Jump(code.len());
            }
        }
        StmtKind::For {
            names,
            domain,
            body,
        } => {
            let mut inner = vec![];
            block(cx, body, &mut inner, at)?;
            if at.thens.len() > thens {
                return cx.stop(s.span, "`then` inside `for`");
            }
            inner.push(Op::End);
            code.push(Op::For(names, domain, inner));
        }
        StmtKind::Loop(body) => {
            let head = code.len();
            block(cx, body, code, at)?;
            // Each pass ends a step, unless the body already does.
            if !at.fresh {
                at.thens.push((code.len(), None, line));
                code.push(Op::Then(0));
                at.fresh = true;
                code.push(Op::Jump(head));
            } else {
                at.ends.push((code.len(), line));
                code.push(Op::Again(head));
            }
        }
        StmtKind::Then { label, .. } => {
            let label = label.as_ref().map(|l| l.name.as_str());
            at.thens.push((code.len(), label, line));
            code.push(Op::Then(0));
            at.fresh = true;
        }
        StmtKind::Stop => code.push(Op::Stop),
        _ => code.push(Op::Do(s)),
    }
    let first = code[start..].iter_mut().find_map(|op| match op {
        Op::Test(.., acts) | Op::Case(.., acts) => Some(acts),
        _ => None,
    });
    if let Some(acts) = first.filter(|_| at.thens.len() == thens) {
        *acts = true;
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
    for (i, label, line) in at.thens {
        let next = canon(&code, i + 1).ok_or_else(|| forever(line))?;
        code[i] = Op::Then(next);
        if let Some(label) = label {
            labels.push((label.into(), next));
        }
        let name = match (label, &code[next]) {
            (Some(label), _) => label.to_owned(),
            (None, Op::End) => "end".into(),
            (None, op) => format!("line {}", op.line(cx).unwrap_or(line)),
        };
        match steps.iter_mut().find(|(p, _)| *p == next) {
            Some((_, old)) if label.is_some() => *old = name,
            Some(_) => {}
            None => steps.push((next, name)),
        }
    }
    let mut heads = vec![];
    for (end, line) in at.ends {
        let Op::Again(head) = code[end] else { continue };
        let head = canon(&code, head).ok_or_else(|| forever(line))?;
        code[end] = Op::Again(head);
        heads.push((head, line));
    }
    // A loop never ends, so none comes after another one, and one round is
    // enough.
    for (head, line) in heads {
        let new = steps.iter().all(|(p, _)| *p != head);
        if new && steps.iter().any(|(p, _)| may_end(&code, *p, head)) {
            steps.push((
                head,
                format!("line {}", code[head].line(cx).unwrap_or(line)),
            ));
        }
    }
    Ok(Process { code, entry, steps })
}

impl Op<'_> {
    fn line(&self, cx: &Cx) -> Option<usize> {
        let span = match self {
            Op::Do(s) => s.span,
            Op::Test(e, ..) | Op::Case(e, ..) | Op::For(_, e, _) => e.span,
            _ => return None,
        };
        Some(cx.m.line(span))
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
                slots.push(Slot {
                    key: format!("{}@", actor.name),
                    actor: Some(a),
                    holds: Holds::Position(p.steps.iter().map(|(at, _)| *at).collect()),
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

    /// What the types say about a state.
    pub fn domain(&self, cx: &mut Cx, state: &State) -> R<String> {
        let mut all = vec![];
        for slot in &self.slots {
            let term = &state[&slot.key];
            let one = |cx: &mut Cx, term: &str| match &slot.holds {
                Holds::Value(ty) => cx.fits(ty, term),
                Holds::Position(steps) => Ok(smt::or(
                    steps
                        .iter()
                        .map(|p| *p as i64)
                        .chain([DONE])
                        .map(|p| smt::eq(term, &smt::int(p))),
                )),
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
                let start = cx.eval(env, e)?;
                if let Val::Term(ty, _) = value {
                    let term = cx.store(&start, ty, span)?;
                    let fits = cx.fits(ty, &term)?;
                    cx.must(fits, "an initial value is outside its type", span);
                }
                cx.equal(value, &start, span)
            }
            Some(Init::AnyOf(e)) => {
                let set = cx.eval(env, e)?;
                let set = cx.set(set, span)?;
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
            process: None,
        };
        let start = |name: String| Path {
            name,
            me: None,
            cond: vec![],
            state: state.clone(),
            picks: vec![],
            touched: vec![],
            from: 0,
            ran: false,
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
            let position = format!("{}@", actor.name);
            if let Some(p) = &self.codes[a] {
                run.process = Some(position.clone());
                for (at, label) in &p.steps {
                    let mut path = up(start(label));
                    path.from = *at;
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
                    for name in names {
                        run.reset(self, a, name, &me, &mut path)?;
                    }
                    run.done.push(path);
                }
            }
        }
        Ok((run.done, run.checks))
    }

    /// A state where no step has to be possible.
    pub fn ended(&self, cx: &mut Cx<'a>, state: &State) -> R<String> {
        let env = Env::new(state);
        let mut any = vec![];
        for e in &cx.m.done {
            any.push(cx.truth(&env, e)?);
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

struct Run<'c, 'a> {
    cx: &'c mut Cx<'a>,
    done: Vec<Path>,
    checks: Vec<Check>,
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
        let mut env = Env::new(&state);
        env.me = path.me.clone();
        env.locals = locals.clone();
        let result = part(self.cx, &env);
        for duty in std::mem::take(&mut self.cx.duties) {
            self.checks.push(Check {
                path: path.clone(),
                duty: duty.clone(),
            });
            path.cond.push(duty.cond);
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
            if self.done.len() > MOST_PATHS {
                return self.cx.stop(Span::default(), "steps with this many paths");
            }
            match &code[at] {
                Op::Enter => scopes.push(locals.len()),
                Op::Leave => locals.truncate(scopes.pop().unwrap_or(0)),
                Op::Jump(to) => {
                    at = *to;
                    continue;
                }
                Op::Again(head) if path.from > *head && !path.ran => {
                    path.from = *head;
                    at = *head;
                    continue;
                }
                Op::Then(next) | Op::Again(next) => {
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
                    let fits = self.cx.fits(&ty, &symbol)?;
                    path.cond.push(fits);
                    locals.push(((*name).into(), Val::Term(ty, symbol)));
                }
                Op::Test(cond, to, acts) => {
                    path.ran |= acts;
                    let cond = self.eval(&mut path, &locals, |cx, env| cx.truth(env, cond))?;
                    let mut yes = path.clone();
                    yes.cond.push(cond.clone());
                    let mut out = self.run(code, at + 1, yes, locals.clone(), scopes.clone())?;
                    path.cond.push(smt::not(&cond));
                    out.extend(self.run(code, *to, path, locals, scopes)?);
                    return Ok(out);
                }
                Op::Case(value, pattern, to, acts) => {
                    path.ran |= acts;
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
                    return Ok(out);
                }
                Op::For(names, domain, body) => {
                    path.ran = true;
                    let set = self.eval(&mut path, &locals, |cx, env| {
                        let value = cx.eval(env, domain)?;
                        cx.set(value, domain.span)
                    })?;
                    let Some(items) = set.items else {
                        return self.cx.stop(domain.span, "`for` over a set of any size");
                    };
                    let mut paths = vec![path];
                    for (item, held) in items {
                        let value = Val::Term(set.elem.clone(), item);
                        let mut inner = locals.clone();
                        match *names {
                            [name] => inner.push((name.name.clone(), value)),
                            names => {
                                for (i, name) in names.iter().enumerate() {
                                    inner.push((name.name.clone(), part(&value, i)));
                                }
                            }
                        }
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
                    path.ran = true;
                    if !self.simple(s, &mut path, &mut locals)? {
                        return Ok(vec![]);
                    }
                }
            }
            at += 1;
        }
    }

    fn pick(&mut self, path: &mut Path, name: &str, ty: Ty) -> String {
        let symbol = format!("pick!{}!{name}", path.picks.len());
        path.touched.push((sort(self.cx.m, &ty), symbol.clone()));
        path.picks.push(Pick {
            symbol: symbol.clone(),
            ty,
            name: name.into(),
        });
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
                match names.as_slice() {
                    [name] => locals.push((name.name.clone(), value)),
                    names => {
                        for (i, name) in names.iter().enumerate() {
                            locals.push((name.name.clone(), part(&value, i)));
                        }
                    }
                }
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
            _ => return self.cx.stop(s.span, "this statement"),
        }
        Ok(true)
    }

    /// Gives a variable of a copy one of its initial values.
    fn reset(&mut self, sys: &System, a: usize, name: &str, me: &str, path: &mut Path) -> R<()> {
        let actor = &self.cx.m.actors[a];
        let Some(var) = actor.vars.iter().find(|v| v.name.name == name) else {
            return Ok(());
        };
        let ty = self.cx.ty(&var.ty)?;
        let symbol = self.pick(path, name, ty.clone());
        let fits = self.cx.fits(&ty, &symbol)?;
        let empty = State::new();
        let mut env = Env::new(&empty);
        env.me = Some((a, me.into()));
        let value = Val::Term(ty, symbol.clone());
        let start = sys.starts(self.cx, &env, var.init.as_ref(), &value, var.span)?;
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

/// Whether a value has the shape of a pattern, and the names it binds.
fn matches(cx: &mut Cx, env: &Env, pattern: &Expr, value: &Val) -> R<(String, Locals)> {
    let span = pattern.span;
    let (name, args) = match &pattern.kind {
        E::Name(n) if n.name == "_" => return Ok(("true".into(), vec![])),
        E::Name(n) => match cx.m.names.get(n.name.as_str()) {
            Some(Name::Variant(..)) => (n, &[][..]),
            Some(Name::Sym(_) | Name::Const(_) | Name::Any) => {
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
    let (Some(Name::Variant(at, v)), Val::Term(Ty::Union(of), term)) =
        (cx.m.names.get(name.name.as_str()), value)
    else {
        return cx.stop(span, "this pattern");
    };
    if at != of {
        return cx.stop(span, "this pattern");
    }
    let mut cond = vec![format!("((_ is C_{}) {term})", name.name)];
    let mut bound = vec![];
    let types = cx.field_types(*at, *v)?;
    let fields = cx.m.fields(*at, *v);
    for (i, arg) in args.iter().enumerate() {
        let field = match &arg.name {
            Some(n) => fields.iter().position(|f| f.name.name == n.name),
            None => Some(i),
        };
        let Some(field) = field.filter(|f| *f < fields.len()) else {
            return cx.stop(span, "this pattern");
        };
        let select = format!("(f_{}_{} {term})", name.name, fields[field].name.name);
        let part = Val::Term(types[field].clone(), select);
        let (c, b) = matches(cx, env, &arg.value, &part)?;
        cond.push(c);
        bound.extend(b);
    }
    Ok((smt::and(cond), bound))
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
                (Place::Item(cx.store(&i, &Ty::Int, e.span)?), next)
            }
            (E::Index { index, .. }, Ty::Tuple(ts)) => {
                let i = cx.eval(env, index)?;
                let next = cx.index(&now, &i, e.span)?;
                let i = cx.store(&i, &Ty::Int, e.span)?;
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
            let value = cx.eval(env, value)?;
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
    let fits = cx.fits(&ty, &value)?;
    let shown = key.split('.').next_back().unwrap_or(&key).to_owned();
    cx.must(fits, format!("`{shown}` leaves its type"), span);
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
                    false => format!("(f_{name}_{} {old})", f.name.name),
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
