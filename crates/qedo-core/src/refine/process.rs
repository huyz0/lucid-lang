//! The process of an actor in the simpler model. Its steps become one more
//! variable, which holds the number of the step that a copy is at.

use super::{given, Copies, Env, Part, Path, Res, Simple, MOST_PATHS};
use crate::ast::*;
use crate::Span;
use std::collections::{BTreeMap, BTreeSet};

/// The most paths of a process that end in `fail`. They cost only time.
const MOST_FAILED: usize = 16 * MOST_PATHS;

/// A process without its nesting. Positions are indexes into the code.
#[derive(Clone)]
pub(super) struct Process {
    code: Vec<Op>,
    pub entry: usize,
    /// The positions where steps start, with their names.
    steps: BTreeMap<usize, Vec<String>>,
    /// All these names, also of the steps that no way leads to.
    labels: BTreeSet<String>,
}

#[derive(Clone)]
enum Op {
    Enter,
    Leave,
    Do(Stmt),
    Test(Expr, usize),
    Case(Expr, Expr, usize),
    Jump(usize),
    Then(usize),
    /// The end of the process.
    Stop,
    /// No run comes here.
    Never,
}

#[derive(Default)]
struct Flat {
    code: Vec<Op>,
    /// The index of each `then`, with its label.
    thens: Vec<(usize, Option<String>)>,
    fresh: Fresh,
    /// A loop that needs a `then` at its end only if a `match` in it does not
    /// take every value.
    unclear: Option<Span>,
    /// The names that stand for a value in a pattern. Any other takes all.
    values: BTreeSet<String>,
    /// The variables whose type says what a `match` on them has to take.
    vars: BTreeMap<String, Whole>,
}

/// Whether nothing has run yet in the current step. `a.min(b)` is "a and b",
/// and `a.max(b)` is "a or b".
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Fresh {
    #[default]
    No,
    /// Only if the cases of a `match` take every value.
    Unclear,
    Yes,
}

/// The values of a type, for a `match` with a case for each of them.
#[derive(Clone)]
enum Whole {
    /// The names of the variants.
    Variants(Vec<String>),
    /// Only a case that takes everything does.
    Other,
}

/// The names that a process gives its steps.
pub(super) fn labels(body: &[Stmt], out: &mut BTreeSet<String>) {
    for s in body {
        match &s.kind {
            StmtKind::Then { label, .. } => out.extend(label.iter().map(|l| l.name.clone())),
            StmtKind::If {
                branches,
                otherwise,
            } => {
                branches.iter().for_each(|(_, b)| labels(b, out));
                labels(otherwise.as_deref().unwrap_or_default(), out);
            }
            StmtKind::Match { cases, .. } => cases.iter().for_each(|c| labels(&c.body, out)),
            StmtKind::For { body, .. } | StmtKind::Loop(body) => labels(body, out),
            _ => {}
        }
    }
}

/// Where a step starts: after plain jumps. Each loop ends a step, so that
/// they lead somewhere.
fn canon(code: &[Op], mut at: usize) -> usize {
    loop {
        match code[at] {
            Op::Jump(to) => at = to,
            Op::Enter | Op::Leave => at += 1,
            _ => return at,
        }
    }
}

impl Flat {
    fn block(&mut self, body: &[Stmt]) {
        self.code.push(Op::Enter);
        body.iter().for_each(|s| self.statement(s));
        self.code.push(Op::Leave);
    }

    fn takes_all(&self, pattern: &Expr) -> bool {
        matches!(&pattern.kind, ExprKind::Name(n) if !self.values.contains(&n.name))
    }

    /// Whether the cases take every value, as the checker sees it.
    fn takes_every(&self, value: &Expr, cases: &[Case]) -> Fresh {
        if cases.iter().any(|c| self.takes_all(&c.pattern)) {
            return Fresh::Yes;
        }
        let whole = match &value.kind {
            ExprKind::Name(n) => self.vars.get(&n.name),
            _ => None,
        };
        // A case for all values of a variant.
        let variant = |pattern: &Expr| match &pattern.kind {
            ExprKind::Name(n) => Some(n.name.clone()),
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(n) if args.iter().all(|a| self.takes_all(&a.value)) => {
                    Some(n.name.clone())
                }
                _ => None,
            },
            _ => None,
        };
        let taken: BTreeSet<_> = cases.iter().filter_map(|c| variant(&c.pattern)).collect();
        match whole {
            Some(Whole::Variants(all)) if all.iter().all(|v| taken.contains(v)) => Fresh::Yes,
            Some(_) => Fresh::No,
            None => Fresh::Unclear,
        }
    }

    /// From here on, these names are not the variables.
    fn hide(&mut self, pattern: &Expr) {
        match &pattern.kind {
            ExprKind::Name(n) => {
                self.vars.remove(&n.name);
            }
            ExprKind::Call { args, .. } => args.iter().for_each(|a| self.hide(&a.value)),
            _ => {}
        }
    }

    /// A place for a jump forward.
    fn hole(&mut self) -> usize {
        self.code.push(Op::Jump(0));
        self.code.len() - 1
    }

    fn fill(&mut self, holes: Vec<usize>) {
        for hole in holes {
            self.code[hole] = Op::Jump(self.code.len());
        }
    }

    fn statement(&mut self, s: &Stmt) {
        let before = std::mem::take(&mut self.fresh);
        match &s.kind {
            StmtKind::If {
                branches,
                otherwise,
            } => {
                let mut ends = vec![];
                let mut fresh = match otherwise {
                    Some(_) => Fresh::Yes,
                    None => before,
                };
                for (cond, body) in branches {
                    let test = self.hole();
                    self.fresh = Fresh::No;
                    self.block(body);
                    fresh = fresh.min(self.fresh);
                    ends.push(self.hole());
                    self.code[test] = Op::Test(cond.clone(), self.code.len());
                }
                if let Some(body) = otherwise {
                    self.fresh = Fresh::No;
                    self.block(body);
                    fresh = fresh.min(self.fresh);
                }
                self.fresh = fresh;
                self.fill(ends);
            }
            StmtKind::Match { scrutinee, cases } => {
                let mut ends = vec![];
                // Without a case that fits, nothing ends the step.
                let every = self.takes_every(scrutinee, cases);
                let mut fresh = before.max(every);
                for case in cases {
                    self.hide(&case.pattern);
                    self.code.push(Op::Enter);
                    let test = self.hole();
                    self.fresh = Fresh::No;
                    self.block(&case.body);
                    fresh = fresh.min(self.fresh);
                    self.code.push(Op::Leave);
                    ends.push(self.hole());
                    let (value, pattern) = (scrutinee.clone(), case.pattern.clone());
                    self.code[test] = Op::Case(value, pattern, self.code.len());
                }
                if every == Fresh::Yes {
                    self.code.push(Op::Never);
                }
                self.fresh = fresh;
                self.fill(ends);
            }
            StmtKind::Loop(body) => {
                let head = self.code.len();
                self.block(body);
                // Each pass ends a step, unless the body already does.
                match self.fresh {
                    Fresh::No => self.then(None),
                    Fresh::Unclear => self.unclear = Some(s.span),
                    Fresh::Yes => {}
                }
                self.fresh = Fresh::Yes;
                self.code.push(Op::Jump(head));
            }
            StmtKind::Then { label, .. } => {
                self.then(label.as_ref().map(|l| l.name.clone()));
            }
            StmtKind::Stop => self.code.push(Op::Stop),
            kind => {
                let hidden = match kind {
                    StmtKind::Let { names, .. } => &names[..],
                    StmtKind::Pick { name, .. } => std::slice::from_ref(name),
                    _ => &[],
                };
                hidden.iter().for_each(|n| {
                    self.vars.remove(&n.name);
                });
                self.code.push(Op::Do(s.clone()));
            }
        }
    }

    fn then(&mut self, label: Option<String>) {
        self.thens.push((self.code.len(), label));
        self.code.push(Op::Then(0));
        self.fresh = Fresh::Yes;
    }
}

impl Simple<'_> {
    /// What the values of the variables are that an actor sees.
    fn wholes(&self, items: &[ActorItem]) -> BTreeMap<String, Whole> {
        let global = self.vars.iter().filter(|v| v.actor.is_none());
        let own = items.iter().filter_map(|i| match i {
            ActorItem::Var(v) => Some((&v.name.name, &v.ty)),
            _ => None,
        });
        let mut wholes = BTreeMap::new();
        for (name, ty) in global.map(|v| (&v.key, &v.ty)).chain(own) {
            let whole = match self.resolve(ty) {
                (_, Some(TypeDef::Union(all))) => {
                    Whole::Variants(all.iter().map(|v| v.name.name.clone()).collect())
                }
                (_, Some(_)) => Whole::Other,
                // The values of a constant can also be variants.
                (ty, None) => match ty.kind {
                    // The checker does not count the values.
                    TypeKind::Named(n) if matches!(n.name.as_str(), "bool" | "int") => Whole::Other,
                    TypeKind::Named(_) => {
                        wholes.remove(name);
                        continue;
                    }
                    _ => Whole::Other,
                },
            };
            wholes.insert(name.clone(), whole);
        }
        let own = items.iter().filter_map(|i| match i {
            ActorItem::Def(d) => Some(&d.name.name),
            _ => None,
        });
        for def in self.defs.keys().chain(own) {
            wholes.remove(def);
        }
        wholes
    }

    /// The process of an actor with these items.
    pub(super) fn flat(&self, body: &[Stmt], items: &[ActorItem]) -> Res<Process> {
        let variants = self.types.values().flat_map(|t| match t {
            TypeDef::Union(variants) => &variants[..],
            _ => &[],
        });
        let variants = variants.map(|v| v.name.name.clone());
        let mut flat = Flat {
            values: variants.chain(self.values.iter().cloned()).collect(),
            vars: self.wholes(items),
            ..Flat::default()
        };
        flat.block(body);
        if let Some(span) = flat.unclear {
            let what = "a loop where only the type of a value says if a `match` ends each pass";
            return self.unsupported(span, what);
        }
        flat.code.push(Op::Stop);
        let Flat {
            mut code, thens, ..
        } = flat;
        let entry = canon(&code, 0);
        let mut steps = BTreeMap::from([(entry, vec!["start".to_owned()])]);
        // Different labels may lead to the same code. Each has a position of its
        // own then, right after its `then`, as in the checker.
        let leads: Vec<_> = thens.iter().map(|(at, _)| canon(&code, at + 1)).collect();
        let mut names = BTreeMap::new();
        let mut shared = BTreeSet::new();
        for ((_, label), lead) in thens.iter().zip(&leads) {
            if let Some(label) = label {
                if *names.entry(*lead).or_insert(label) != label {
                    shared.insert(*lead);
                }
            }
        }
        let mut places = BTreeMap::new();
        for ((at, label), lead) in thens.iter().zip(leads) {
            let to_start = lead == entry && label.as_ref().is_none_or(|l| l == "start");
            let next = match shared.contains(&lead) && !to_start {
                true => *places.entry((lead, label)).or_insert(at + 1),
                false => lead,
            };
            code[*at] = Op::Then(next);
        }
        // No step starts after a `then` that no way leads to.
        let mut seen = BTreeSet::new();
        let mut todo = vec![entry];
        while let Some(at) = todo.pop() {
            if seen.insert(at) {
                match &code[at] {
                    Op::Jump(to) | Op::Then(to) => todo.push(*to),
                    Op::Test(_, to) | Op::Case(_, _, to) => todo.extend([at + 1, *to]),
                    Op::Stop | Op::Never => {}
                    Op::Enter | Op::Leave | Op::Do(_) => todo.push(at + 1),
                }
            }
        }
        for (at, _) in &thens {
            if let (true, Op::Then(next)) = (seen.contains(at), &code[*at]) {
                steps.entry(*next).or_default();
            }
        }
        // Each of the others has the names of all that would lead to it, as in
        // the checker, also of those that no way leads to.
        for (at, label) in thens {
            let Op::Then(next) = &code[at] else { continue };
            if let (Some(names), Some(label)) = (steps.get_mut(next), label) {
                if !names.contains(&label) {
                    names.push(label);
                }
            }
        }
        let mut names = BTreeSet::from(["start".to_owned()]);
        labels(body, &mut names);
        Ok(Process {
            code,
            entry,
            steps,
            labels: names,
        })
    }

    /// The number of a position, or of the end.
    pub(super) fn position_number(&self, at: Option<usize>) -> Expr {
        self.mk(ExprKind::Int(at.map_or(-1, |at| at as i64)))
    }

    /// The step that a copy is at, said about the detailed model. Adds what
    /// can have a meaning, such as `Client is at pay`, to `known`.
    pub(super) fn position(
        &mut self,
        name: &str,
        copies: &Copies,
        process: &Process,
        real: Option<&str>,
        means: &[(Ident, Expr)],
        known: &mut BTreeSet<String>,
    ) -> Res<Expr> {
        let end = format!("{name} is done");
        known.insert(end.clone());
        // No copy is ever at a label without a place, so its meaning says nothing.
        known.extend(
            process
                .labels
                .iter()
                .map(|step| format!("{name} is at {step}")),
        );
        let mut tests = vec![];
        for (&at, names) in &process.steps {
            let what = |step: &String| format!("{name} is at {step}");
            let mut twice = names.iter().filter(|s| given(means, &what(s)).is_some());
            if let (Some(first), Some(second)) = (twice.next(), twice.next()) {
                let message = format!(
                    "`{}` and `{}` are the same step in {}, so give one of them a meaning",
                    what(first),
                    what(second),
                    self.file.value
                );
                return Err(crate::Diagnostic::error(self.file.span, message));
            }
            // A name of two steps does not tell them apart.
            let alone = |step: &&String| {
                let same = |names: &&Vec<String>| names.contains(step);
                process.steps.values().filter(same).count() == 1
            };
            let several = names.iter().filter(|s| !alone(s));
            if let Some(name) = several.map(what).find(|s| given(means, s).is_some()) {
                let message = format!(
                    "`{name}` is the name of several steps in {}, so it cannot have a meaning",
                    self.file.value
                );
                return Err(crate::Diagnostic::error(self.file.span, message));
            }
            let own = |step: &&String| real.is_some_and(|r| self.real[r].steps.contains(*step));
            let mut alone = names.iter().filter(alone);
            let meant = alone.clone().find_map(|step| given(means, &what(step)));
            let test = match (meant, alone.clone().find(own), alone.next()) {
                (Some(meaning), ..) => Ok(meaning),
                (None, Some(step), _) => Err(Some(step.clone())),
                (None, None, Some(step)) => {
                    let what = what(step);
                    let when = format!("when `{what}` in {}", self.file.value);
                    return self.silent(&when, &what);
                }
                (None, None, None) => {
                    let message = format!(
                        "each step of `{name}` in {} needs a name of its own",
                        self.file.value
                    );
                    let error = crate::Diagnostic::error(self.file.span, message);
                    return Err(error.with_help("write `then` with a name"));
                }
            };
            tests.push((Some(at), test));
        }
        match (given(means, &end), real) {
            (Some(meaning), _) => tests.push((None, Ok(meaning))),
            (None, Some(real)) if !self.real[real].steps.is_empty() => {
                tests.push((None, Err(None)));
            }
            _ => {}
        }
        let many = copies.set.is_some();
        Ok(self.each_copy(copies, |s, copy| {
            // Somewhere that the simpler model never is.
            let nowhere = s.mk(ExprKind::Int(-2));
            tests.iter().rev().fold(nowhere, |rest, (at, test)| {
                let subject = Box::new(copy.clone());
                let test = match test {
                    Ok(meaning) if many => s.index(meaning.clone(), copy.clone()),
                    Ok(meaning) => meaning.clone(),
                    Err(Some(step)) => {
                        let step = s.ident(step);
                        s.mk(ExprKind::IsAt { subject, step })
                    }
                    Err(None) => s.mk(ExprKind::IsDone(subject)),
                };
                s.cond(test, s.position_number(*at), rest)
            })
        }))
    }

    /// `copy is at step`, or `copy is done`.
    pub(super) fn is_at(&mut self, copy: &Expr, step: Option<&Ident>, env: &Env) -> Res<Expr> {
        let ty = self.ty_of(copy, env).and_then(|ty| self.present(&ty));
        let actor = match ty.map(|ty| ty.kind) {
            Some(TypeKind::Named(n)) => self.actors.get_key_value(&n.name),
            _ => None,
        };
        let Some((name, copies)) = actor else {
            return self.unsupported(copy.span, "the step of this");
        };
        let Some(process) = &copies.process else {
            return self.unsupported(copy.span, "the step of an actor without a process");
        };
        let places: Vec<_> = match step {
            None => vec![None],
            Some(step) => {
                let named = |(_, names): &(&usize, &Vec<String>)| names.contains(&step.name);
                let steps = process.steps.iter().filter(named);
                steps.map(|(at, _)| Some(*at)).collect()
            }
        };
        if let Some(step) = step.filter(|_| places.is_empty()) {
            if !process.labels.contains(&step.name) {
                return self.stop(copy.span, &format!("no step is named `{}`", step.name));
            }
            // No way leads to it.
            return Ok(self.mk(ExprKind::Bool(false)));
        }
        let many = copies.set.is_some();
        let Some(all) = env.vars.get(&format!("{name}@")).cloned() else {
            return self.unsupported(copy.span, "the step of an actor here");
        };
        let at = match many {
            true => {
                let copy = self.expr(copy, env)?;
                self.index(all, copy)
            }
            false => all,
        };
        let any = places.into_iter().map(|place| {
            let place = self.position_number(place);
            self.eq(at.clone(), place)
        });
        let any = any.reduce(|a, b| self.binary(BinaryOp::Or, a, b));
        Ok(any.expect("a step has a place"))
    }

    /// The conditions for a step of a process, one for each way through one.
    pub(super) fn process(&mut self, actor: &str, path: &Path, step: bool) -> Res<Vec<Expr>> {
        let copies = self.actors[actor].clone();
        let process = copies.process.as_ref().expect("an actor with a process");
        let me = path.env.me.as_ref().expect("a copy").copy.clone();
        let key = format!("{actor}@");
        let all = path.env.vars[&key].clone();
        let mut ends = vec![];
        self.failed = 0;
        for &at in process.steps.keys() {
            let mut path = path.clone();
            let here = match copies.set {
                Some(_) => self.index(all.clone(), me.clone()),
                None => all.clone(),
            };
            let here = self.eq(here, self.position_number(Some(at)));
            path.parts.push(Part::Holds(here));
            self.run(&process.code, at, path, vec![], &mut ends)?;
        }
        let mut conditions = vec![];
        for (mut path, next) in ends {
            let next = self.position_number(next);
            let next = match &copies.set {
                Some(set) => self.replaced(all.clone(), set.clone(), me.clone(), next),
                None => next,
            };
            path.env.vars.insert(key.clone(), next);
            conditions.push(self.explains(path, step));
        }
        Ok(conditions)
    }

    /// Follows the code from `at` to the end of the step.
    fn run(
        &mut self,
        code: &[Op],
        mut at: usize,
        mut path: Path,
        mut scopes: Vec<usize>,
        out: &mut Vec<(Path, Option<usize>)>,
    ) -> Res<()> {
        loop {
            if out.len() == MOST_PATHS || self.failed == MOST_FAILED {
                let me = path.env.me.as_ref().expect("a copy");
                let (actor, file) = (&me.actor, &self.file.value);
                let message = format!("the process of `{actor}` in {file} has too many paths");
                return Err(crate::Diagnostic::error(self.file.span, message));
            }
            match &code[at] {
                Op::Enter => scopes.push(path.env.locals.len()),
                Op::Leave => {
                    // A step may start inside a block. It has no names yet.
                    let outside = scopes.pop().unwrap_or(0);
                    path.env.locals.truncate(outside);
                }
                Op::Do(s) => match self.statement(s, path)?.pop() {
                    Some(next) => path = next,
                    None => {
                        self.failed += 1;
                        return Ok(());
                    }
                },
                Op::Test(cond, otherwise) => {
                    let cond = self.expr(cond, &path.env)?;
                    let mut no = path.clone();
                    path.parts.push(Part::Holds(cond.clone()));
                    no.parts.push(Part::Holds(self.unary(UnaryOp::Not, cond)));
                    self.run(code, *otherwise, no, scopes.clone(), out)?;
                }
                Op::Case(value, pattern, otherwise) => {
                    let of = self.of(value, &path.env);
                    let value = self.expr(value, &path.env)?;
                    let mut no = path.clone();
                    let before = path.parts.len();
                    self.pattern(pattern, value, of, &mut path)?;
                    let matches = path.parts[before..].to_vec();
                    let matches = self.holds(matches, self.mk(ExprKind::Bool(true)));
                    no.parts
                        .push(Part::Holds(self.unary(UnaryOp::Not, matches)));
                    // The names of the case end with it.
                    let mut outside = scopes.clone();
                    outside.pop();
                    self.run(code, *otherwise, no, outside, out)?;
                }
                Op::Jump(to) => {
                    at = *to;
                    continue;
                }
                Op::Never => return Ok(()),
                Op::Then(next) => {
                    out.push((path, Some(*next)));
                    return Ok(());
                }
                Op::Stop => {
                    out.push((path, None));
                    return Ok(());
                }
            }
            at += 1;
        }
    }
}
