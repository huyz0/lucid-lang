//! Refinement: `refines "simple.qed" where money means alice + bob`.
//!
//! A detailed model refines a simpler one if it starts like the simpler model
//! and each of its steps is a step of the simpler model or changes nothing
//! there. [`expand`] turns that into two ordinary properties, so that every
//! engine can check them. An action of the simpler model becomes a condition
//! on the states before and after a step:
//!
//! ```text
//! action Pay(n: 1..5):          some n in 1..5:
//!     when n <= money               n <= was (alice + bob) and
//!     money -= n                    alice + bob == was (alice + bob) - n
//! ```

mod process;
mod progress;
mod steady;
mod types;

use crate::ast::*;
use crate::{Diagnostic, LineIndex, Span};
use process::Process;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use steady::{room, Detailed, From, Kind, Not};
use types::{types, Both, Types};

/// Reads another model file, given its path as the model writes it.
pub type Load<'l> = &'l dyn Fn(&str) -> Result<String, String>;

/// An action with more paths than this gives a property that is too large.
const MOST_PATHS: usize = 128;

/// A larger expression takes too long to check.
const MOST_PARTS: usize = 20_000;

/// The most definitions that finding one type can go through.
const MOST_NAMES: usize = 100;

/// Expressions are not written out if they get deeper than this. One that the
/// parser takes is never that deep on its own.
const MOST_DEPTH: usize = 1100;

/// How much deeper a name goes that stands for something else.
const NAME: usize = 14;

/// [`crate::parse`], and then, if the source has no errors, the modules that
/// it uses and [`expand`].
pub fn parse(source: &str, load: Option<Load>) -> crate::ParseResult {
    let mut parsed = crate::parse(source);
    if !parsed.has_errors() {
        let model = &mut parsed.model;
        let mut errors = crate::modules::expand(model, source.len(), load);
        if errors.is_empty() {
            errors = expand(model, load);
        }
        let placed = errors.into_iter().map(|e| model.place(e));
        parsed.diagnostics.extend(placed);
    }
    parsed
}

/// Replaces each `refines` by the two properties that it stands for. Without
/// `load`, those that name a file stay.
pub fn expand(model: &mut Model, load: Option<Load>) -> Vec<Diagnostic> {
    let mut errors = vec![];
    let mut added = vec![];
    for item in &model.items {
        let ItemKind::Refines {
            path,
            progress,
            means,
            within,
        } = &item.kind
        else {
            continue;
        };
        let file = match within {
            Some(within) => crate::modules::join(&within.file, &path.value),
            None => path.value.clone(),
        };
        let within = within.as_ref().filter(|w| !w.module.is_empty());
        let source = match (path.value.strip_prefix("patterns/"), load) {
            (Some(name), _) => pattern(name),
            (None, Some(load)) => {
                load(&file).map_err(|why| (format!("cannot read this file: {why}"), None))
            }
            (None, None) => continue,
        };
        let properties = match source {
            Ok(source) => match within {
                None => refines(
                    model,
                    path,
                    *progress,
                    means,
                    crate::parse(&source),
                    &source,
                ),
                Some(within) => refines_within(within, model, path, *progress, means, &source),
            },
            Err((message, help)) => {
                let error = Diagnostic::error(path.span, message);
                Err(match help {
                    Some(help) => error.with_help(help),
                    None => error,
                })
            }
        };
        match properties {
            Ok(properties) => added.extend(properties.into_iter().map(|(name, formula)| Item {
                kind: ItemKind::Expect {
                    name: StrLit {
                        value: name,
                        span: path.span,
                    },
                    formula,
                },
                span: item.span,
            })),
            Err(e) => errors.push(e),
        }
    }
    let done = |i: &Item| match &i.kind {
        ItemKind::Refines { path, .. } => load.is_some() || path.value.starts_with("patterns/"),
        _ => false,
    };
    model.items.retain(|i| !done(i));
    model.items.extend(added);
    errors
}

/// A pattern, or a message and help.
fn pattern(name: &str) -> Result<String, (String, Option<String>)> {
    crate::patterns::source(name)
        .map(str::to_owned)
        .ok_or_else(|| {
            let known: Vec<_> = crate::patterns::ALL.iter().map(|(n, _)| *n).collect();
            let help = format!("the patterns are {}", known.join(", "));
            (format!("there is no pattern `{name}`"), Some(help))
        })
}

/// How an error about a missing meaning starts.
const SILENT: &str = "`refines` does not say";

type Res<T> = Result<T, Diagnostic>;

/// [`refines`] for one that comes from a module. What `with` and `is` replaced
/// there gets a meaning, so it is as if the model said all of it itself.
fn refines_within(
    within: &Within,
    model: &Model,
    path: &StrLit,
    progress: bool,
    means: &[(Ident, Expr)],
    source: &str,
) -> Res<Vec<(String, Expr)>> {
    let mut parsed = crate::parse(source);
    let errors = crate::modules::rename_as_in(&within.module, &mut parsed.model, model);
    if let Some(error) = errors.into_iter().next() {
        let message = format!("{}: {}", path.value, error.message);
        return Err(Diagnostic::error(path.span, message));
    }
    let known = can_mean(&parsed.model);
    let mut all = means.to_vec();
    for (name, _) in &mut all {
        name.name = format!("{}.{}", within.module, name.name);
    }
    for Placed {
        name,
        is_actor,
        now,
    } in &within.names
    {
        // An actor is the same as one of the same name, and nothing else.
        let same = known
            .get(name.as_str())
            .is_some_and(|actor| !actor || *is_actor);
        if *name != now.name && same && given(&all, name).is_none() {
            let name = Ident {
                name: name.clone(),
                span: path.span,
            };
            let now = Expr::new(ExprKind::Name(now.clone()), path.span);
            all.push((name, now));
        }
    }
    let rules = refines(model, path, progress, &all, parsed, source).map_err(|error| {
        // A meaning in the file could not be about what is around it.
        let module = &within.module;
        let mut help =
            format!("the file is fine alone, but not with what `{module}` is given here");
        if error.message.starts_with(SILENT) {
            help += ": what takes the place of an actor needs its variables and steps too";
        }
        error.with_help(help)
    })?;
    // What can happen is about the module alone.
    let stays = |(_, rule): &(String, Expr)| !crate::modules::asks_possible(rule);
    let modules = within.module.rsplit('.');
    let place: String = modules.map(|name| format!(" ({name})")).collect();
    let rules = rules.into_iter().filter(stays);
    // `Lock.Take happens as in simple.qed` already says `(Lock)` at its end.
    let inner = format!("{}.", within.module);
    let end = progress::ends(path);
    let named = |name: String| match name.strip_prefix(&inner) {
        Some(short) if name.ends_with(&end) => short.to_owned() + &place,
        _ => name + &place,
    };
    Ok(rules.map(|(name, rule)| (named(name), rule)).collect())
}

fn refines(
    detailed: &Model,
    path: &StrLit,
    progress: bool,
    means: &[(Ident, Expr)],
    parsed: crate::ParseResult,
    source: &str,
) -> Res<Vec<(String, Expr)>> {
    let mut simple = Simple {
        file: path,
        lines: LineIndex::new(source),
        source,
        declared: declared(detailed),
        detailed: Detailed::checked(detailed),
        own: Detailed::new(&parsed.model),
        same: types(detailed),
        real: actors(detailed),
        actors: BTreeMap::new(),
        other: BTreeSet::new(),
        given: BTreeMap::new(),
        consts: BTreeMap::new(),
        types: BTreeMap::new(),
        defs: BTreeMap::new(),
        vars: vec![],
        names: declared(&parsed.model),
        calls: callable(&parsed.model),
        hidden: callable(detailed),
        values: parsed.model.items.iter().flat_map(fixed).collect(),
        fresh: 0,
        before: false,
        typed: Cell::new(MOST_NAMES),
        open: RefCell::default(),
        failed: 0,
        strict: false,
        loose: false,
        unclear: false,
        lacks: false,
        busy: vec![],
        depth: 0,
    };
    if let Some(first) = parsed.diagnostics.first() {
        return simple.stop(first.span, &first.message);
    }
    simple.declare(&parsed.model, means)?;
    simple.strict = simple.other_kinds();
    simple.loose = simple.other_copies();
    simple.copies_among_others()?;
    let start = simple.start(&parsed.model)?;
    let steps = simple.steps(&parsed.model)?;
    let always = simple.unary(UnaryOp::Always, steps);
    let path = &path.value;
    let mut all = vec![
        (format!("starts like {path}"), start),
        (format!("each step is a step of {path}"), always),
    ];
    if progress {
        all.extend(simple.progress(&parsed.model)?);
    }
    all.extend(simple.rules(&parsed.model, progress));
    Ok(all)
}

/// What the detailed model declares in an actor.
struct Real {
    vars: BTreeSet<String>,
    steps: BTreeSet<String>,
}

fn actors(model: &Model) -> BTreeMap<String, Real> {
    let mut all = BTreeMap::new();
    for item in &model.items {
        let ItemKind::Actor(a) = &item.kind else {
            continue;
        };
        let mut real = Real {
            vars: BTreeSet::new(),
            steps: BTreeSet::new(),
        };
        for item in &a.items {
            match item {
                ActorItem::Var(v) => drop(real.vars.insert(v.name.name.clone())),
                ActorItem::Process { body, .. } => {
                    real.steps.insert("start".into());
                    process::labels(body, &mut real.steps);
                }
                _ => {}
            }
        }
        all.insert(a.name.name.clone(), real);
    }
    all
}

/// The names with a fixed value that an item declares: a constant, and what
/// it, an enum or a union lists.
fn fixed(item: &Item) -> Vec<String> {
    let mut names = vec![];
    match &item.kind {
        ItemKind::Const { name, value } => {
            names.push(name.name.clone());
            // `const Names = {ana, ben}` declares the names it lists.
            if let ExprKind::Set(es) = &value.kind {
                names.extend(es.iter().filter_map(|e| match &e.kind {
                    ExprKind::Name(n) => Some(n.name.clone()),
                    _ => None,
                }));
            }
        }
        ItemKind::Type {
            def: TypeDef::Union(variants),
            ..
        } => names.extend(variants.iter().map(|v| v.name.name.clone())),
        _ => {}
    }
    names
}

/// Which model a value is from.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// The simpler one, which makes only values of the right kind.
    Simple,
    /// The detailed one, so it can be anything.
    Detailed,
    /// The detailed one, but of the same kind: the same sort of collection, with
    /// the same sort of values in it.
    Alike,
}

/// The names of a model that a `refines` can give a meaning, and whether each
/// is an actor. The others keep their own, whatever goes by that name in the
/// detailed model.
fn can_mean(model: &Model) -> BTreeMap<&str, bool> {
    let names = model.items.iter().filter_map(|item| match &item.kind {
        ItemKind::Const { name, .. } => Some((name, false)),
        ItemKind::Var(v) => Some((&v.name, false)),
        ItemKind::Actor(a) => Some((&a.name, true)),
        _ => None,
    });
    names.map(|(n, actor)| (n.name.as_str(), actor)).collect()
}

/// The names that hide a function of the language where they are called:
/// definitions, variants and other listed values.
fn callable(model: &Model) -> BTreeSet<String> {
    let of = |item: &Item| match &item.kind {
        ItemKind::Def(d) => vec![d.name.name.clone()],
        ItemKind::Const { name, .. } => {
            let mut listed = fixed(item);
            listed.retain(|n| *n != name.name);
            listed
        }
        _ => fixed(item),
    };
    model.items.iter().flat_map(of).collect()
}

/// Every name that expressions of a model can use.
fn declared(model: &Model) -> BTreeSet<String> {
    let mut names: BTreeSet<_> = model.items.iter().flat_map(fixed).collect();
    for item in &model.items {
        let name = match &item.kind {
            ItemKind::Type { name, .. } => name,
            ItemKind::Var(v) => &v.name,
            ItemKind::Def(d) => &d.name,
            ItemKind::Actor(a) => &a.name,
            _ => continue,
        };
        names.insert(name.name.clone());
    }
    names
}

/// The items of a model, with each actor after the one whose copies its own
/// copies belong to: `actor Helper in Client`.
fn in_order<'m>(model: &'m Model, names: &Detailed) -> Vec<&'m Item> {
    let actor = |item: &Item| match &item.kind {
        ItemKind::Actor(a) => Some(a.name.name.clone()),
        _ => None,
    };
    let needs = |item: &Item| match &item.kind {
        ItemKind::Actor(ActorDecl {
            multiplicity: Multiplicity::In(e),
            ..
        }) => names.about(e),
        _ => None,
    };
    let mut left: Vec<&Item> = model.items.iter().collect();
    let mut all = vec![];
    while !left.is_empty() {
        let later: BTreeSet<_> = left.iter().filter_map(|i| actor(i)).collect();
        let ready = |i: &&Item| needs(i).is_none_or(|name| !later.contains(&name));
        // If all of them wait for another, the model is wrong.
        let next = left.iter().position(ready).unwrap_or(0);
        all.push(left.remove(next));
    }
    all
}

/// The names in a type.
fn type_names(ty: &TypeExpr) -> Vec<&str> {
    match &ty.kind {
        TypeKind::Named(n) => vec![&n.name],
        TypeKind::Range { .. } => vec![],
        TypeKind::Tuple(ts) => ts.iter().flat_map(type_names).collect(),
        TypeKind::Set(t) | TypeKind::Optional(t) | TypeKind::List { elem: t, .. } => type_names(t),
        TypeKind::Map { key, value } => [type_names(key), type_names(value)].concat(),
    }
}

/// The names of types in the definition of a type.
fn names_inside(def: &TypeDef) -> Vec<&str> {
    types_of(def).into_iter().flat_map(type_names).collect()
}

/// The names that the definition of a type needs, also for its ranges and the
/// lengths of its lists.
fn names_needed(def: &TypeDef) -> Vec<&str> {
    let mut all = names_inside(def);
    let mut todo = types_of(def);
    while let Some(ty) = todo.pop() {
        match &ty.kind {
            TypeKind::Named(_) => {}
            TypeKind::Range { lo, hi } => {
                all.extend([lo, hi].into_iter().flat_map(|e| steady::free(e)))
            }
            TypeKind::Tuple(ts) => todo.extend(ts),
            TypeKind::Set(t) | TypeKind::Optional(t) => todo.push(t),
            TypeKind::List { elem, max } => {
                all.extend(steady::free(max));
                todo.push(elem);
            }
            TypeKind::Map { key, value } => todo.extend([&**key, &**value]),
        }
    }
    all
}

/// The types that the definition of a type is made of.
fn types_of(def: &TypeDef) -> Vec<&TypeExpr> {
    match def {
        TypeDef::Alias(t) => vec![t],
        TypeDef::Record(fs) => fs.iter().map(|f| &f.ty).collect(),
        TypeDef::Union(vs) => {
            let fields = vs.iter().flat_map(|v| &v.fields);
            fields.map(|f| &f.ty).collect()
        }
    }
}

/// The simpler model, seen from the detailed one.
struct Simple<'a> {
    file: &'a StrLit,
    source: &'a str,
    lines: LineIndex,
    /// The names of the detailed model.
    declared: BTreeSet<String>,
    detailed: Detailed,
    /// The same about the simpler model.
    own: Detailed,
    /// The types of the detailed model.
    same: Types,
    /// The actors of the detailed model.
    real: BTreeMap<String, Real>,
    /// The names of the simpler model.
    names: BTreeSet<String>,
    /// Those of them that can be called.
    calls: BTreeSet<String>,
    /// The functions of the language, and others, that a call in the detailed
    /// model does not mean.
    hidden: BTreeSet<String>,
    /// Those that a pattern compares with. It binds any other name.
    values: BTreeSet<String>,
    actors: BTreeMap<String, Copies>,
    /// The names that mean something else in the detailed model.
    other: BTreeSet<String>,
    /// Constants with a meaning in the detailed model.
    given: BTreeMap<String, Expr>,
    consts: BTreeMap<String, Expr>,
    types: BTreeMap<String, TypeDef>,
    defs: BTreeMap<String, DefDecl>,
    vars: Vec<Var>,
    fresh: usize,
    /// The detailed model does not declare a name that an expression needs.
    lacks: bool,
    /// The definitions being written out.
    busy: Vec<String>,
    /// How deep the expression is that is being written out.
    depth: usize,
    /// A step can come, so `was` is about this state.
    before: bool,
    /// How many more names [`Simple::ty_of`] may look up.
    typed: Cell<usize>,
    /// The names whose types it looks for now.
    open: RefCell<BTreeSet<String>>,
    /// The paths of a process so far that end in `fail`.
    failed: usize,
    /// Something is of another kind in the detailed model, so a rule must not
    /// compare different kinds of values.
    strict: bool,
    /// Copies of an actor may equal other values in the detailed model that
    /// they do not equal in the simpler one.
    loose: bool,
    /// Whether the last value that a variable got may have to change.
    unclear: bool,
}

/// A variable of the simpler model. An actor with several copies has a map
/// from them.
#[derive(Clone)]
struct Var {
    /// `x`, `Client.x`, or `Client@` for the step that its process is at.
    key: String,
    /// The type of one copy's variable.
    ty: TypeExpr,
    init: Option<Init>,
    actor: Option<String>,
    /// What it is in the detailed model.
    meaning: Expr,
}

/// An actor of the simpler model, seen from the detailed one.
#[derive(Clone)]
struct Copies {
    /// All of them, or nothing if there is just one.
    set: Option<Expr>,
    /// The one.
    one: Expr,
    /// Where their ids are.
    ids: Ids,
    /// The type of their ids, if it is plain to see.
    id: Option<TypeExpr>,
    defs: BTreeMap<String, DefDecl>,
    process: Option<Process>,
}

#[derive(Clone)]
enum Ids {
    /// The copies are values, or copies of the actor that the ids belong to.
    Own,
    /// `.id` of a copy in the detailed model.
    Field,
    /// They are of another kind in the detailed model, which this says.
    Differ(String),
}

/// The copy that takes a step.
#[derive(Clone)]
struct Me {
    actor: String,
    copy: Expr,
}

#[derive(Clone)]
struct Local {
    name: String,
    value: Expr,
    of: Of,
}

/// What a value is in the simpler model, where that is plain to see. The kind
/// says more about a collection of different kinds.
#[derive(Clone, Default)]
struct Of {
    ty: Option<TypeExpr>,
    kind: Option<Kind>,
    /// Whether these may be wrong: only a part of the value was looked at.
    guess: bool,
}

impl std::convert::From<TypeExpr> for Of {
    fn from(ty: TypeExpr) -> Of {
        Of {
            ty: Some(ty),
            ..Of::default()
        }
    }
}

/// What the names of the simpler model stand for at some point of a step.
#[derive(Clone, Default)]
struct Env {
    vars: BTreeMap<String, Expr>,
    locals: Vec<Local>,
    me: Option<Me>,
    /// Variables that an earlier statement gave a value with copies in it that
    /// may have to turn into their ids.
    unclear: BTreeSet<String>,
}

#[derive(Clone)]
enum Part {
    Holds(Expr),
    /// `some name in domain:`
    Some(Ident, Expr),
}

/// One way through the statements of an action.
#[derive(Clone, Default)]
struct Path {
    parts: Vec<Part>,
    env: Env,
}

impl Env {
    fn local(&mut self, name: &str, value: Expr, of: Of) {
        let name = name.to_owned();
        self.locals.push(Local { name, value, of });
    }
}

/// Whether [`parse`] made this rule for a `refines` at `name`. Its parts are at
/// the place of `name`, or at the empty place where that starts or ends.
pub fn made(name: Span, formula: Span) -> bool {
    formula == name
        || formula.is_empty() && (formula.start == name.start || formula.end == name.end)
}

impl std::convert::From<Env> for Path {
    fn from(env: Env) -> Path {
        Path { env, parts: vec![] }
    }
}

/// Whether an expression is plainly a truth value or a number, not a map.
fn plain(e: &Expr) -> bool {
    matches!(
        &e.kind,
        ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::IsAt { .. }
            | ExprKind::IsDone(_)
    )
}

/// The meaning that `refines` gives a name.
fn given(means: &[(Ident, Expr)], name: &str) -> Option<Expr> {
    let found = means.iter().find(|(n, _)| n.name == name);
    found.map(|(_, meaning)| meaning.clone())
}

impl Simple<'_> {
    fn stop<T>(&self, span: Span, what: &str) -> Res<T> {
        let (line, _) = self.lines.line_col(self.source, span.start);
        let message = format!("{}, line {line}: {what}", self.file.value);
        Err(Diagnostic::error(self.file.span, message))
    }

    fn unsupported<T>(&self, span: Span, what: &str) -> Res<T> {
        self.stop(span, &format!("`refines` does not support {what}"))
    }

    // ---- Building expressions ----

    fn mk(&self, kind: ExprKind) -> Expr {
        Expr::new(kind, self.file.span)
    }

    fn ident(&self, name: &str) -> Ident {
        Ident {
            name: name.into(),
            span: self.file.span,
        }
    }

    fn name(&self, name: &str) -> Expr {
        self.mk(ExprKind::Name(self.ident(name)))
    }

    fn unary(&self, op: UnaryOp, operand: Expr) -> Expr {
        let operand = Box::new(operand);
        self.mk(ExprKind::Unary { op, operand })
    }

    fn binary(&self, op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
        let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
        self.mk(ExprKind::Binary { op, lhs, rhs })
    }

    /// An expression that compares values. If something is of another kind in
    /// the detailed model, it is at an empty place before the name of the file,
    /// and a check fails if the kinds of these values differ.
    fn looked(&self, mut e: Expr) -> Expr {
        if self.strict {
            e.span.end = e.span.start;
        }
        e
    }

    fn eq(&self, a: Expr, b: Expr) -> Expr {
        self.binary(BinaryOp::Eq, a, b)
    }

    /// Whether a variable has this value. It is at an empty place after the name
    /// of the file: a variable takes the member of `S` for a copy of
    /// `actor A in S`, also inside a collection.
    fn settled(&self, var: Expr, value: Expr) -> Expr {
        let mut e = self.eq(var, value);
        e.span.start = e.span.end;
        e
    }

    /// Whether there are copies that equal a member of `S`. For a value inside
    /// a collection, only [`Self::settled`] says so.
    fn copies(&self) -> bool {
        !self.own.members.is_empty() || !self.detailed.members.is_empty()
    }

    /// Two values to compare. A value that stands in place of a name may never
    /// be `none`, and then the checker does not compare it with `none`.
    fn comparable(&self, a: Expr, b: Expr) -> (Expr, Expr) {
        let none = |e: &Expr| matches!(e.kind, ExprKind::None);
        if let (ExprKind::Tuple(x), ExprKind::Tuple(y)) = (&a.kind, &b.kind) {
            if x.len() == y.len() {
                let parts = x.iter().zip(y);
                let parts = parts.map(|(x, y)| self.comparable(x.clone(), y.clone()));
                let (x, y) = parts.unzip();
                return (self.mk(ExprKind::Tuple(x)), self.mk(ExprKind::Tuple(y)));
            }
        }
        match (none(&a), none(&b)) {
            (true, false) => (a, self.maybe(b)),
            (false, true) => (self.maybe(a), b),
            _ => (a, b),
        }
    }

    /// A value that the checker compares with anything.
    fn maybe(&self, e: Expr) -> Expr {
        let yes = self.mk(ExprKind::Bool(true));
        self.cond(yes, e, self.mk(ExprKind::None))
    }

    /// What a value of the simpler model is there, if that is plain to see and
    /// something depends on it.
    fn kind(&self, e: &Expr, env: &Env) -> Option<Kind> {
        if self.strict || self.loose {
            return self.sure(e, env);
        }
        if self.own.members.is_empty() {
            return None;
        }
        let whole = || self.own.typed(&self.ty_of(e, env)?);
        self.own.seeing(e, &self.seen(env, true)).or_else(whole)
    }

    /// The same without a guess.
    fn sure(&self, e: &Expr, env: &Env) -> Option<Kind> {
        self.own.seeing(e, &self.seen(env, false))
    }

    /// The kinds of the names that a copy sees.
    fn seen(&self, env: &Env, guess: bool) -> Vec<(String, Option<Kind>)> {
        let typed = |ty: &TypeExpr| self.own.typed(ty);
        let mut names = match &env.me {
            Some(Me { actor, .. }) => self.own.sees(actor),
            None => vec![],
        };
        for Local { name, of, .. } in &env.locals {
            let kind = || of.ty.as_ref().and_then(typed);
            let kind = of.kind.clone().or_else(kind);
            names.push((name.clone(), kind.filter(|_| guess || !of.guess)));
        }
        names
    }

    /// The kind that is known of a value.
    fn kind_of(&self, of: &Of) -> Option<Kind> {
        let typed = || self.own.typed(of.ty.as_ref()?);
        let kind = of.kind.clone().or_else(typed);
        kind.filter(|_| !of.guess || !self.strict && !self.loose)
    }

    fn of(&self, e: &Expr, env: &Env) -> Of {
        Of {
            ty: self.ty_of(e, env),
            kind: self.kind(e, env),
            guess: self.sure(e, env).is_none(),
        }
    }

    /// The same for what a collection holds.
    fn item(&self, collection: &Expr, env: &Env) -> Of {
        Of {
            ty: self.element(collection, env),
            kind: self.kind(collection, env).and_then(Kind::inside),
            guess: self.sure(collection, env).is_none(),
        }
    }

    /// Whether the simpler model itself compares values of different kinds,
    /// such as `Limit == unlimited` for `const Limit = 3`, or a value that can
    /// be of several kinds. It may, and any other comparison like that is a
    /// mistake in a meaning.
    ///
    /// Copies in a set are not equal to their ids. That may be different for
    /// what a variable means, so a comparison like that is refused.
    fn odd(&self, op: BinaryOp, lhs: &Expr, rhs: &Expr, env: &Env) -> Res<bool> {
        let member = matches!(op, BinaryOp::In | BinaryOp::NotIn);
        let equal = matches!(
            op,
            BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Subset
                | BinaryOp::Union
                | BinaryOp::Intersect
                | BinaryOp::Sub
        );
        let kinds = [lhs, rhs].map(|e| self.kind(e, env));
        // Nothing depends on what is equal in `a and b` or `a < b`.
        if !member && !equal && kinds.contains(&None) {
            return Ok(true);
        }
        self.odd_kinds(member, kinds, lhs.span)
    }

    /// The same for values of these kinds: whether they are equal, or one is a
    /// `member` of the other.
    fn odd_kinds(&self, member: bool, kinds: [Option<Kind>; 2], span: Span) -> Res<bool> {
        let [Some(a), Some(b)] = kinds else {
            self.clear(None, span)?;
            return Ok(kinds.iter().flatten().any(|kind| self.own.mixed(kind)));
        };
        let Some(b) = (if member { b.inside() } else { Some(b) }) else {
            return Ok(true);
        };
        let (a, b) = (a.parts(), b.parts());
        let mut fine = !a.is_empty() && !b.is_empty();
        // Whether a copy that equals its id does not in the detailed model.
        let mut lost = false;
        for a in &a {
            for b in &b {
                // A copy of `actor A in S` equals its member of `S`.
                let is = |of: &Detailed, a, b| of.stands_in(a, b) || !member && of.stands_in(b, a);
                let there = [a, b].map(|kind| self.translated(kind.clone()));
                let [Some(x), Some(y)] = &there else {
                    self.clear(None, span)?;
                    continue;
                };
                if is(&self.own, a, b) {
                    lost |= !is(&self.detailed, x, y) && !x.fits(y);
                    continue;
                }
                fine &= a.fits(b) && ![a, b].iter().any(|k| self.own.mixed(k));
                if is(&self.detailed, x, y) || self.confuses(a, b) {
                    let what = "a comparison of copies of an actor with ids that they do not equal";
                    return self.unsupported(span, what);
                }
            }
        }
        if lost && !fine {
            let what = "copies of an actor among values of several kinds";
            return self.unsupported(span, what);
        }
        Ok(!fine)
    }

    /// Whether values of these kinds may be equal in the detailed model where
    /// the simpler model has a copy of an actor and another value.
    fn confuses(&self, a: &Kind, b: &Kind) -> bool {
        let ids = |kind: &Kind| self.own.ids_in(kind.clone());
        let there = |kind: &Kind| self.translated(kind.clone());
        let equal = |a: &Kind, b: &Kind| {
            // A variable with ids may mean one with copies.
            self.strict && ids(a).fits(&ids(b))
                || there(a).zip(there(b)).is_none_or(|(a, b)| a.fits(&b))
        };
        (self.strict || self.loose)
            && Detailed::confuses(a, b, &|a, b| {
                a.unknown() || b.unknown() || !a.fits(b) && equal(a, b)
            })
    }

    /// The same for values that the simpler model puts in one set, where a copy
    /// is never equal to its id.
    fn apart(&self, kinds: impl IntoIterator<Item = Option<Kind>>, span: Span) -> Res<bool> {
        let mut known: Vec<Kind> = vec![];
        let mut odd = false;
        for kind in kinds {
            self.clear(kind.as_ref(), span)?;
            let Some(kind) = kind else { continue };
            odd |= self.own.mixed(&kind) || known.iter().any(|k| !kind.fits(k));
            if known.iter().any(|k| self.confuses(&kind, k)) {
                return self.unsupported(span, "copies of an actor in a set with their ids");
            }
            if !known.contains(&kind) {
                known.push(kind);
            }
        }
        Ok(odd)
    }

    /// An error if a value may be a copy of an actor or its id where these
    /// differ, and nothing says which one it is.
    fn clear(&self, kind: Option<&Kind>, span: Span) -> Res<()> {
        let differ = self.loose || self.strict && !self.own.members.is_empty();
        if kind.is_none() && differ {
            return self.unsupported(span, "a value here that may be a copy of an actor");
        }
        Ok(())
    }

    /// The same for a set of many values of one kind.
    fn many(&self, kind: Option<Kind>, span: Span) -> Res<bool> {
        self.apart([kind.clone(), kind], span)
    }

    /// The same for the ends of the pairs in a relation, and `others`.
    fn pairs(&self, edges: &Expr, env: &Env, others: &[&Expr]) -> Res<bool> {
        let mut kinds: Vec<_> = others.iter().map(|e| self.kind(e, env)).collect();
        match self.kind(edges, env).and_then(Kind::inside) {
            Some(Kind::Tuple(ends)) => {
                kinds.extend(ends.iter().chain(&ends).cloned().map(Some));
            }
            other => kinds.push(other),
        }
        self.apart(kinds, edges.span)
    }

    /// Whether some constant or variable is of another kind in the detailed
    /// model, or the ids of an actor are, or the copies of an `actor A in S` do
    /// not equal their members of `S` there.
    fn other_kinds(&self) -> bool {
        let own = |kind: Option<Kind>| kind.and_then(|k| self.translated(k));
        let constant = |name: &String| {
            let given = self.given.get(name);
            if given.is_none() && !self.declared.contains(name) {
                return false;
            }
            let meaning = given.cloned().unwrap_or_else(|| self.name(name));
            let kinds = [
                own(self.own.kind(&self.name(name))),
                self.detailed.kind(&meaning),
            ];
            if let [Some(own), Some(_)] = &kinds {
                return !self.detailed.always(&meaning, own);
            }
            let same = match (self.own.constant(name), self.detailed.constant(name)) {
                (Some(own), Some(there)) => {
                    self.text(own) == self.text(there) && !self.means_other(own)
                }
                _ => false,
            };
            given.is_some() || !same
        };
        let var = |v: &Var| {
            let [own, there] = self.meant(v);
            !own.is_some_and(|own| there.is_some_and(|there| own.takes(&there)))
        };
        let copies = |(name, copies): (&String, &Copies)| {
            let keyed = || match copies.set.as_ref().map(|set| self.detailed.copies(set)) {
                Some(From::Actor { name, .. }) => self.detailed.members(&name).is_some(),
                _ => true,
            };
            match copies.ids {
                Ids::Own => false,
                Ids::Field => self.own.members(name).is_some() && !keyed(),
                Ids::Differ(_) => true,
            }
        };
        self.consts.keys().any(constant)
            || self.vars.iter().any(var)
            || self.actors.iter().any(copies)
    }

    /// What a variable of one copy holds in the detailed model: by its type, and
    /// by what it means.
    fn meant(&self, v: &Var) -> [Option<Kind>; 2] {
        let copies = v.actor.as_ref().and_then(|a| self.actors[a].set.as_ref());
        let there = match (copies, self.detailed.kind(&v.meaning)) {
            (Some(_), Some(Kind::Map(both))) => Some(both.1),
            (Some(_), _) => None,
            (None, kind) => kind,
        };
        let own = self.own.typed(&v.ty).and_then(|k| self.translated(k));
        [own, there]
    }

    /// Whether a variable means just a variable of the detailed model whose type
    /// is of the same kind all through. The checker holds that one to its type.
    fn typed_alike(&self, v: &Var) -> bool {
        let field = |e: &Expr| match &e.kind {
            ExprKind::Field { base, .. } => matches!(base.kind, ExprKind::Name(_)),
            _ => false,
        };
        let var = match &v.meaning.kind {
            ExprKind::Name(n) => self.detailed.is_var(&n.name),
            ExprKind::Quantifier {
                kind: QuantKind::Map,
                body,
                ..
            } => v.actor.is_some() && field(body),
            _ => v.actor.is_some() && field(&v.meaning),
        };
        let [own, there] = self.meant(v);
        var && own.is_some() && own == there
    }

    /// An error if a variable that can have ids or other values means copies
    /// in place of the ids. A rule could not tell then why two values differ.
    fn copies_among_others(&self) -> Res<()> {
        for v in &self.vars {
            let [Some(own), Some(there)] = self.meant(v) else {
                continue;
            };
            let copy = |a: &Kind, b: &Kind| !a.fits(b) && self.detailed.stands_in(b, a);
            if self.detailed.mixed(&own)
                && !own.takes(&there)
                && Detailed::confuses(&own, &there, &copy)
            {
                let what = "a variable that means copies of an actor for some of its values";
                return self.unsupported(v.ty.span, what);
            }
        }
        Ok(())
    }

    /// Whether a copy may equal another value in the detailed model that it does
    /// not equal in the simpler one: it is a plain value there, a copy that
    /// equals its id, or a copy of the same actor as that of another actor.
    fn other_copies(&self) -> bool {
        let mut seen = BTreeSet::new();
        self.actors
            .keys()
            .any(|name| match self.translated(Kind::Copy(name.clone())) {
                Some(Kind::Copy(there)) => {
                    let keyed = self.detailed.members(&there).is_some();
                    keyed && self.own.members(name).is_none() || !seen.insert(there)
                }
                _ => true,
            })
    }

    /// The same kind in the detailed model, if that is plain to see.
    fn translated(&self, kind: Kind) -> Option<Kind> {
        kind.copies(&|actor| {
            let copies = self.actors.get(actor)?;
            let all = copies.set.as_ref().unwrap_or(&copies.one);
            match (self.detailed.copies(all), &copies.set) {
                (From::Actor { name, .. }, _) => Some(Kind::Copy(name)),
                (_, Some(set)) => self.detailed.kind(set)?.inside(),
                (_, None) => self.detailed.kind(all),
            }
        })
    }

    /// A value and a set that it may be in, as for [`Simple::comparable`].
    fn member(&self, mut one: Expr, mut set: Expr) -> (Expr, Expr) {
        if let ExprKind::Set(es) = &mut set.kind {
            for e in es {
                (one, *e) = self.comparable(one, e.clone());
            }
        }
        (one, set)
    }

    fn all_of(&self, parts: Vec<Expr>) -> Expr {
        let both = |a, b| self.binary(BinaryOp::And, a, b);
        let all = parts.into_iter().reduce(both);
        all.unwrap_or_else(|| self.mk(ExprKind::Bool(true)))
    }

    fn index(&self, base: Expr, index: Expr) -> Expr {
        let (base, index) = (Box::new(base), Box::new(index));
        self.mk(ExprKind::Index { base, index })
    }

    fn field(&self, base: Expr, field: &str) -> Expr {
        self.mk(ExprKind::Field {
            base: Box::new(base),
            field: self.ident(field),
        })
    }

    fn call(&self, name: &str, args: Vec<Expr>) -> Expr {
        let arg = |value| Arg { name: None, value };
        self.mk(ExprKind::Call {
            callee: Box::new(self.name(name)),
            args: args.into_iter().map(arg).collect(),
        })
    }

    fn over(&self, kind: QuantKind, name: Ident, domain: Expr, body: Expr) -> Expr {
        self.mk(ExprKind::Quantifier {
            kind,
            names: vec![name],
            domain: Box::new(domain),
            filter: None,
            body: Box::new(body),
        })
    }

    /// A name that no source can contain, so it hides nothing.
    fn new_name(&mut self, like: &str) -> Ident {
        self.fresh += 1;
        self.ident(&format!("{like}'{}", self.fresh))
    }

    // ---- Declarations ----

    fn declare(&mut self, model: &Model, means: &[(Ident, Expr)]) -> Res<()> {
        for (i, (name, meaning)) in means.iter().enumerate() {
            let message = if given(&means[..i], &name.name).is_some() {
                format!("`{}` has two meanings", name.name)
            } else if let Some(what) = self.detailed.finds(meaning, Not::Steps) {
                format!("a meaning is about one state, so it cannot use {what}")
            } else {
                continue;
            };
            return Err(Diagnostic::error(name.span, message));
        }
        self.differ(model, means)?;
        self.ends(model)?;
        let mut steps = BTreeSet::new();
        for item in &model.items {
            match &item.kind {
                ItemKind::Const { name, value } => {
                    if let Some(meaning) = given(means, &name.name) {
                        self.steady(&name.name, &meaning)?;
                        self.given.insert(name.name.clone(), meaning);
                    }
                    self.consts.insert(name.name.clone(), value.clone());
                }
                ItemKind::Type { name, def } => {
                    self.types.insert(name.name.clone(), def.clone());
                }
                ItemKind::Def(d) => {
                    self.defs.insert(d.name.name.clone(), d.clone());
                }
                ItemKind::Channel(_) => return self.unsupported(item.span, "a channel"),
                ItemKind::Use { .. } => return self.unsupported(item.span, "`use`"),
                ItemKind::Refines { .. } => return self.unsupported(item.span, "`refines`"),
                _ => {}
            }
        }
        for item in in_order(model, &self.own) {
            match &item.kind {
                ItemKind::Var(v) => {
                    let name = v.name.name.as_str();
                    let own = || self.declared.contains(name).then(|| self.name(name));
                    let meaning = given(means, name).or_else(own);
                    self.var(name.into(), v.ty.clone(), v.init.clone(), None, meaning)?;
                }
                ItemKind::Actor(a) => self.actor(a, means, &mut steps)?,
                _ => {}
            }
        }
        for (name, _) in means {
            let known = self.vars.iter().any(|v| v.key == name.name)
                || self.given.contains_key(&name.name)
                || self.actors.contains_key(&name.name)
                || steps.contains(&name.name);
            if !known {
                let message = format!(
                    "{} has no variable, constant, actor or step `{}`",
                    self.file.value, name.name
                );
                return Err(Diagnostic::error(name.span, message));
            }
        }
        Ok(())
    }

    /// Finds the types that both models declare in different ways. Only those
    /// that stand for another type may do so.
    fn differ(&mut self, model: &Model, means: &[(Ident, Expr)]) -> Res<()> {
        // `N means N` is no other meaning.
        let itself = |name: &str| {
            let own = |e: Expr| matches!(e.kind, ExprKind::Name(n) if n.name == name);
            given(means, name).is_none_or(own)
        };
        // The same text means something else if a name in it does.
        let other = |i: &Item| match &i.kind {
            ItemKind::Const { name, .. } => (!itself(&name.name)).then(|| name.name.clone()),
            ItemKind::Actor(a) => {
                let name = &a.name.name;
                let same = self.real.contains_key(name) && itself(name);
                (!same).then(|| name.clone())
            }
            _ => None,
        };
        self.other = model.items.iter().filter_map(other).collect();
        // An actor can have another name in the detailed model.
        let actors = model.items.iter().filter_map(|i| match &i.kind {
            ItemKind::Actor(a) => match given(means, &a.name.name)?.kind {
                ExprKind::Name(n) if self.real.contains_key(&n.name) => {
                    Some((a.name.name.clone(), n.name))
                }
                _ => None,
            },
            _ => None,
        });
        let actors: BTreeMap<_, _> = actors.collect();
        let types = types(model);
        let text = |e: &Expr| self.text(e);
        let mut both = Both {
            own: &types,
            there: &self.same,
            actors: &actors,
            other: &self.other,
            text: &text,
            known: BTreeMap::new(),
            named: BTreeMap::new(),
        };
        let mut other = vec![];
        for (name, def) in &types {
            if !self.declared.contains(name) {
                continue;
            }
            let Err(why) = both.declared(name) else {
                continue;
            };
            if !matches!(def, TypeDef::Alias(_)) {
                let mut message = format!("{} declares `{name}` differently", self.file.value);
                if let Some(why) = why.filter(|why| why != name) {
                    let what = match self.detailed.constant(&why) {
                        Some(_) if types.contains_key(&why) && !self.same.contains_key(&why) => {
                            "a constant"
                        }
                        _ => "something else",
                    };
                    message += &format!(": it uses `{why}`, which is {what} here");
                }
                return Err(Diagnostic::error(self.file.span, message));
            }
            other.push(name.clone());
        }
        self.other.extend(other);
        Ok(())
    }

    /// Reports a type, a constant or the copies of an actor that need
    /// themselves. To write such a one out would never end.
    fn ends(&self, model: &Model) -> Res<()> {
        let mut needs = BTreeMap::new();
        for item in &model.items {
            let (name, all) = match &item.kind {
                ItemKind::Type { name, def } => (name, names_needed(def)),
                ItemKind::Const { name, value } => (name, steady::free(value)),
                ItemKind::Actor(a) => match &a.multiplicity {
                    Multiplicity::Single => continue,
                    Multiplicity::Count(e) | Multiplicity::In(e) | Multiplicity::Pool(e) => {
                        (&a.name, steady::free(e))
                    }
                },
                _ => continue,
            };
            needs.insert(name.name.as_str(), all);
        }
        // Without those that need nothing that is left, until none goes.
        let mut left: BTreeMap<&str, usize> = BTreeMap::new();
        let mut users: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (name, all) in &needs {
            let known = all.iter().filter(|n| needs.contains_key(*n));
            let known: BTreeSet<_> = known.collect();
            left.insert(name, known.len());
            for n in known {
                users.entry(n).or_default().push(name);
            }
        }
        let none = left.iter().filter(|(_, n)| **n == 0);
        let mut done: Vec<&str> = none.map(|(name, _)| *name).collect();
        while let Some(name) = done.pop() {
            left.remove(name);
            for user in users.get(name).into_iter().flatten() {
                let count = left.get_mut(user).expect("it needs this one");
                *count -= 1;
                if *count == 0 {
                    done.push(user);
                }
            }
        }
        // Each one that is left needs another one that is left.
        let Some(mut name) = left.keys().next().copied() else {
            return Ok(());
        };
        let mut way = vec![];
        while !way.contains(&name) {
            way.push(name);
            let next = needs[name].iter().find(|n| left.contains_key(*n));
            name = next.expect("one is left");
        }
        let circle = &way[way.iter().position(|n| *n == name).expect("it was there")..];
        let first = model.items.iter().find_map(|item| {
            match &item.kind {
                ItemKind::Type { name, .. } => Some((name, "this type contains itself".to_owned())),
                ItemKind::Const { name, .. } => {
                    let what = "this constant is defined in terms of itself";
                    Some((name, what.to_owned()))
                }
                ItemKind::Actor(a) => {
                    let what = format!("the copies of `{}` depend on themselves", a.name.name);
                    Some((&a.name, what))
                }
                _ => None,
            }
            .filter(|(name, _)| circle.contains(&name.name.as_str()))
        });
        let (name, what) = first.expect("the circle is of these");
        self.stop(name.span, &what)
    }

    /// Reports a meaning that can change, for something that cannot.
    fn steady(&self, name: &str, meaning: &Expr) -> Res<()> {
        let Some(what) = self.detailed.finds(meaning, Not::Change) else {
            return Ok(());
        };
        let message = format!(
            "`{name}` cannot change in {}, but its meaning uses {what}, which can",
            self.file.value
        );
        Err(Diagnostic::error(self.file.span, message))
    }

    fn var(
        &mut self,
        key: String,
        ty: TypeExpr,
        init: Option<Init>,
        actor: Option<String>,
        meaning: Option<Expr>,
    ) -> Res<()> {
        let Some(meaning) = meaning else {
            let what = format!("what the variable `{key}` of {} means", self.file.value);
            return self.silent(&what, &key);
        };
        self.vars.push(Var {
            key,
            ty,
            init,
            actor,
            meaning,
        });
        Ok(())
    }

    /// Reports that `name` needs a meaning.
    fn silent<T>(&self, what: &str, name: &str) -> Res<T> {
        let error = Diagnostic::error(self.file.span, format!("{SILENT} {what}"));
        Err(error.with_help(format!("add `{name} means` and an expression")))
    }

    fn actor(
        &mut self,
        a: &ActorDecl,
        means: &[(Ident, Expr)],
        steps: &mut BTreeSet<String>,
    ) -> Res<()> {
        let name = a.name.name.as_str();
        let single = a.multiplicity == Multiplicity::Single;
        let own = self.real.contains_key(name).then(|| self.name(name));
        let meaning = given(means, name).or(own);
        if let Some(meaning) = &meaning {
            self.steady(name, meaning)?;
        }
        // The actor of the detailed model that has the copies.
        let from = meaning.as_ref().map(|e| self.detailed.copies(e));
        let real = match from {
            None | Some(From::Values) => None,
            Some(From::Actor { name: real, one }) => {
                if one != single {
                    let (has, means) = match single {
                        true => ("one copy", "several copies"),
                        false => ("several copies", "one copy"),
                    };
                    let message = format!(
                        "`{name}` of {} has {has}, but it means {means} of `{real}`",
                        self.file.value
                    );
                    return Err(Diagnostic::error(self.file.span, message));
                }
                Some(real)
            }
            Some(From::Unclear(real)) => {
                let message = format!("it is not clear which copies of `{real}` `{name}` means");
                let help = format!(
                    "write `{real}`, one copy such as `{real}[1]`, or a list of them in braces"
                );
                return Err(Diagnostic::error(self.file.span, message).with_help(help));
            }
        };
        self.lacks = false;
        let ids = match &a.multiplicity {
            Multiplicity::Single => None,
            Multiplicity::Count(n) => {
                let n = self.expr(n, &Env::default())?;
                Some(self.binary(BinaryOp::Range, self.mk(ExprKind::Int(1)), n))
            }
            Multiplicity::In(e) => match (self.expr(e, &Env::default()), &meaning) {
                (Ok(ids), _) => Some(ids),
                // The copies are those of the detailed model anyway, but it
                // cannot say what their ids are.
                (Err(_), Some(meaning)) if self.lacks => Some(meaning.clone()),
                (Err(e), _) => return Err(e),
            },
            Multiplicity::Pool(_) => return self.unsupported(a.span, "a pool"),
        };
        let about = [format!("{name}."), format!("{name} is ")];
        let single = means.iter().find(|(n, meaning)| {
            let about = about.iter().any(|a| n.name.starts_with(a));
            ids.is_some() && about && plain(meaning)
        });
        if let Some((n, _)) = single {
            let message = format!(
                "`{name}` has several copies in {}, so this needs a map from them",
                self.file.value
            );
            let help = match self.real.contains_key(name) {
                true => format!("write `{} means map c in {name}: …`", n.name),
                false => format!(
                    "write `{} means map c in S: …`, where `S` has the copies of `{name}`",
                    n.name
                ),
            };
            return Err(Diagnostic::error(n.span, message).with_help(help));
        }
        let one = meaning.clone().unwrap_or_else(|| self.mk(ExprKind::Int(1)));
        // The ids of the copies, in the simpler and in the detailed model.
        let wants = match &ids {
            _ if self.lacks => None,
            Some(ids) => self.detailed.kind(ids).and_then(Kind::inside),
            None => Some(Kind::Number),
        };
        let has = match (&real, &meaning) {
            (Some(real), _) => self.detailed.ids(real),
            (None, Some(e)) => self.detailed.kind(e).and_then(Kind::inside),
            (None, None) => None,
        };
        let [wants, has] = [wants, has].map(|kind| kind.filter(|k| !self.detailed.mixed(k)));
        let copy = real.clone().map(Kind::Copy);
        let same = |s: &Self| real.as_ref().is_some_and(|real| s.same_ids(name, real));
        let ids_are = match (wants, has) {
            // They are what the simpler model says.
            _ if meaning.is_none() => Ids::Own,
            (Some(wants), _) if Some(&wants) == copy.as_ref() => Ids::Own,
            (Some(wants), Some(has)) if wants != has => Ids::Differ(format!(
                "the ids of `{name}` are {wants} here, but {has} in the detailed model"
            )),
            (wants, has) if wants != has || wants.is_none() && !same(self) => Ids::Differ(format!(
                "it is not clear that the ids of `{name}` are the same in both models"
            )),
            _ if copy.is_some() => Ids::Field,
            _ => Ids::Own,
        };
        let mut copies = Copies {
            set: ids.map(|ids| meaning.unwrap_or(ids)),
            one,
            ids: ids_are,
            id: match &a.multiplicity {
                Multiplicity::In(e) => self.element(e, &Env::default()),
                _ => Some(self.int()),
            },
            defs: BTreeMap::new(),
            process: None,
        };
        for item in &a.items {
            match item {
                ActorItem::Def(d) => {
                    copies.defs.insert(d.name.name.clone(), d.clone());
                }
                ActorItem::Process { body, .. } => {
                    copies.process = Some(self.flat(body, &a.items)?)
                }
                // Outside of the copy, `.id` is what the copy is for.
                ActorItem::Var(v) if v.name.name == "id" => {
                    return self.unsupported(v.name.span, "a variable of an actor named `id`")
                }
                ActorItem::Var(_) | ActorItem::Action(_) => {}
                ActorItem::Handler(h) => return self.unsupported(h.span, "a message handler"),
                ActorItem::Timer { span, .. } => return self.unsupported(*span, "a timer"),
                ActorItem::Ignore { span, .. } | ActorItem::Defer { span, .. } => {
                    return self.unsupported(*span, "messages")
                }
            }
        }
        let has_state = |i: &ActorItem| matches!(i, ActorItem::Var(_) | ActorItem::Process { .. });
        let crashes = a.modifiers.iter().any(|m| m.text() == "may crash");
        if crashes && a.items.iter().any(has_state) {
            return self.unsupported(a.span, "a variable or process of an actor that can crash");
        }
        self.actors.insert(name.into(), copies.clone());
        for item in &a.items {
            let ActorItem::Var(v) = item else { continue };
            let key = format!("{name}.{}", v.name.name);
            let has = real.as_ref().map(|real| &self.real[real].vars);
            let has = has.is_some_and(|vars| vars.contains(&v.name.name));
            let own = |s: &mut Self| {
                let field = |s: &mut Self, copy| s.field(copy, &v.name.name);
                has.then(|| s.each_copy(&copies, field))
            };
            let meaning = given(means, &key).or_else(|| own(self));
            self.var(
                key,
                v.ty.clone(),
                v.init.clone(),
                Some(name.into()),
                meaning,
            )?;
        }
        if let Some(process) = &copies.process {
            let meaning = self.position(name, &copies, process, real.as_deref(), means, steps)?;
            let int = TypeExpr {
                kind: TypeKind::Named(self.ident("int")),
                span: self.file.span,
            };
            let entry = Init::Value(self.position_number(Some(process.entry)));
            let key = format!("{name}@");
            self.var(key, int, Some(entry), Some(name.into()), Some(meaning))?;
        }
        Ok(())
    }

    /// `of` a copy: for the one, or a map from all of them.
    fn each_copy(&mut self, copies: &Copies, mut of: impl FnMut(&mut Self, Expr) -> Expr) -> Expr {
        let Some(set) = &copies.set else {
            return of(self, copies.one.clone());
        };
        let c = self.new_name("c");
        let value = of(self, self.name(&c.name));
        self.over(QuantKind::Map, c, set.clone(), value)
    }

    /// The initial states of the simpler model.
    fn start(&mut self, model: &Model) -> Res<Expr> {
        let now = self.state(|_, meaning| meaning);
        let mut parts = vec![];
        for var in self.vars.clone() {
            let Some(actor) = &var.actor else {
                parts.extend(self.starts(&var, var.meaning.clone(), &now)?);
                continue;
            };
            let (copy, env) = self.copy(actor, &now);
            let Some((name, set)) = copy else {
                parts.extend(self.starts(&var, var.meaning.clone(), &env)?);
                continue;
            };
            let value = self.index(var.meaning.clone(), self.name(&name.name));
            if let Some(starts) = self.starts(&var, value, &env)? {
                parts.push(self.over(QuantKind::All, name, set, starts));
            }
        }
        for item in &model.items {
            if let ItemKind::Assume(e) = &item.kind {
                parts.push(self.expr(e, &now)?);
            }
        }
        Ok(self.all_of(parts))
    }

    /// The condition for `value` to be an initial value of `var`.
    fn starts(&mut self, var: &Var, value: Expr, env: &Env) -> Res<Option<Expr>> {
        Ok(Some(match &var.init {
            Some(Init::Value(e)) => {
                let first = self.expr(e, env)?;
                let (value, first) = self.comparable(value, first);
                self.settled(value, first)
            }
            Some(Init::AnyOf(e)) => {
                let set = self.expr(e, env)?;
                if self.copies() {
                    let one = self.new_name("one");
                    let (value, first) = self.comparable(value, self.name(&one.name));
                    let is = self.settled(value, first);
                    self.over(QuantKind::Some, one, set, is)
                } else {
                    let (value, set) = self.member(value, set);
                    self.binary(BinaryOp::In, value, set)
                }
            }
            Some(Init::Any(_)) | None => {
                let by = match self.typed_alike(var) {
                    true => By::Alike,
                    false => By::Detailed,
                };
                return self.fits(&var.ty, value, by);
            }
        }))
    }

    /// The rules of the simpler model about every state and step. They follow
    /// from the other two, and help a proof by induction. With `progress`,
    /// also those about what happens later. A rule about steps is only about
    /// those that change something in the simpler model.
    fn rules(&mut self, model: &Model, progress: bool) -> Vec<(String, Expr)> {
        let env = self.state(|_, meaning| meaning);
        let mut all = vec![];
        for item in &model.items {
            if let ItemKind::Expect { name, formula } = &item.kind {
                // One that cannot be said here is left out.
                if let Ok(formula) = self.rule(formula, &env, progress) {
                    all.push((format!("{} ({})", name.value, self.file.value), formula));
                }
            }
        }
        all
    }

    fn rule(&mut self, e: &Expr, env: &Env, progress: bool) -> Res<Expr> {
        match &e.kind {
            _ if progress && progress::temporal(e) => self.formula(e, env),
            ExprKind::Unary { op, operand } if matches!(op, UnaryOp::Always | UnaryOp::Never) => {
                let mut operand = self.expr(operand, env)?;
                // Meanings do not look back, so this is the rule's own `was`.
                if self.detailed.finds(&operand, Not::Steps).is_some() {
                    let before = self.state(|s, meaning| s.unary(UnaryOp::Was, meaning));
                    let same = self.becomes(&before);
                    operand = match op {
                        UnaryOp::Always => self.binary(BinaryOp::Or, same, operand),
                        _ => {
                            let step = self.unary(UnaryOp::Not, same);
                            self.binary(BinaryOp::And, step, operand)
                        }
                    };
                }
                Ok(self.unary(*op, operand))
            }
            ExprKind::Quantifier {
                kind: QuantKind::ForEach,
                names,
                domain,
                filter,
                body,
            } => {
                let item = self.item(domain, env);
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, item, env);
                let filter = filter.as_ref().map(|e| self.boxed(e, &inner));
                let filter = filter.transpose()?;
                let body = self.rule(body, &inner, progress)?;
                Ok(self.mk(ExprKind::Quantifier {
                    kind: QuantKind::ForEach,
                    names,
                    domain,
                    filter,
                    body: Box::new(body),
                }))
            }
            _ => self.unsupported(e.span, "this rule"),
        }
    }

    fn state(&self, term: impl Fn(&Self, Expr) -> Expr) -> Env {
        let vars = self.vars.iter();
        let vars = vars.map(|v| (v.key.clone(), term(self, v.meaning.clone())));
        Env {
            vars: vars.collect(),
            ..Env::default()
        }
    }

    /// Whether a step is one of the simpler model or changes nothing there.
    fn steps(&mut self, model: &Model) -> Res<Expr> {
        let before = self.state(|s, meaning| s.unary(UnaryOp::Was, meaning));
        let mut any = vec![self.becomes(&before)];
        for item in &model.items {
            match &item.kind {
                ItemKind::Action(a) => any.extend(self.action(a, before.clone().into(), true)?),
                ItemKind::Actor(a) => {
                    let (copy, env) = self.copy(&a.name.name, &before);
                    let mut path = Path::from(env);
                    path.parts
                        .extend(copy.map(|(name, set)| Part::Some(name, set)));
                    for item in &a.items {
                        any.extend(self.unit(&a.name.name, item, &path, true)?);
                    }
                }
                _ => {}
            }
        }
        let either = |a, b| self.binary(BinaryOp::Or, a, b);
        Ok(any.into_iter().reduce(either).expect("one part"))
    }

    /// The conditions for a step of an action or process of an actor.
    fn unit(&mut self, actor: &str, item: &ActorItem, path: &Path, step: bool) -> Res<Vec<Expr>> {
        match item {
            ActorItem::Action(a) => self.action(a, path.clone(), step),
            ActorItem::Process { .. } => self.process(actor, path, step),
            _ => Ok(vec![]),
        }
    }

    /// The variables have these values after the step.
    fn becomes(&self, env: &Env) -> Expr {
        let same = |v: &Var| {
            let (is, new) = self.comparable(v.meaning.clone(), env.vars[&v.key].clone());
            self.settled(is, new)
        };
        self.all_of(self.vars.iter().map(same).collect())
    }

    /// Any copy of an actor: its name and the set that it is from, unless
    /// there is just one, and what it sees.
    fn copy(&mut self, actor: &str, env: &Env) -> (Option<(Ident, Expr)>, Env) {
        let copies = self.actors[actor].clone();
        let mut env = env.clone();
        let name = copies.set.map(|set| (self.new_name("me"), set));
        let copy = match &name {
            Some((name, _)) => self.name(&name.name),
            None => copies.one,
        };
        let actor = actor.to_owned();
        env.me = Some(Me { actor, copy });
        (name, env)
    }

    /// The conditions under which an action explains a step, one for each
    /// path through it. Without `step`, those under which it can happen.
    fn action(&mut self, a: &ActionDecl, mut path: Path, step: bool) -> Res<Vec<Expr>> {
        for p in &a.params {
            let domain = self.values(&p.ty)?;
            self.choose(&mut path, &p.name.name, domain, p.ty.clone().into());
        }
        let paths = self.block(&a.body, vec![path])?;
        Ok(paths.into_iter().map(|p| self.explains(p, step)).collect())
    }

    fn explains(&self, path: Path, step: bool) -> Expr {
        let last = match step {
            true => self.becomes(&path.env),
            false => self.mk(ExprKind::Bool(true)),
        };
        self.holds(path.parts, last)
    }

    /// The parts of a path hold, and then `last` does.
    fn holds(&self, parts: Vec<Part>, last: Expr) -> Expr {
        parts.into_iter().rev().fold(last, |rest, part| match part {
            Part::Holds(e) => self.binary(BinaryOp::And, e, rest),
            Part::Some(name, domain) => self.over(QuantKind::Some, name, domain, rest),
        })
    }

    fn choose(&mut self, path: &mut Path, name: &str, domain: Expr, of: Of) {
        let new = self.new_name(name);
        path.env.local(name, self.name(&new.name), of);
        path.parts.push(Part::Some(new, domain));
    }

    // ---- Statements ----

    fn block(&mut self, body: &[Stmt], mut paths: Vec<Path>) -> Res<Vec<Path>> {
        for s in body {
            let mut next = vec![];
            for path in paths {
                next.extend(self.statement(s, path)?);
            }
            paths = next;
            if paths.len() > MOST_PATHS {
                return self.unsupported(s.span, "an action with this many paths");
            }
        }
        Ok(paths)
    }

    /// A block with its own names.
    fn scope(&mut self, body: &[Stmt], path: Path, outside: usize) -> Res<Vec<Path>> {
        let mut paths = self.block(body, vec![path])?;
        for path in &mut paths {
            path.env.locals.truncate(outside);
        }
        Ok(paths)
    }

    fn statement(&mut self, s: &Stmt, mut path: Path) -> Res<Vec<Path>> {
        let outside = path.env.locals.len();
        match &s.kind {
            StmtKind::When(cond) | StmtKind::Assert { cond, .. } => {
                let cond = self.expr(cond, &path.env)?;
                path.parts.push(Part::Holds(cond));
            }
            StmtKind::Fail(_) => return Ok(vec![]),
            StmtKind::Let { names, value } => {
                let of = self.of(value, &path.env);
                let value = self.expr(value, &path.env)?;
                self.small(&value, s.span)?;
                match names.as_slice() {
                    [name] => path.env.local(&name.name, value, of),
                    names => {
                        let types = match of.ty.and_then(|ty| self.present(&ty)).map(|ty| ty.kind) {
                            Some(TypeKind::Tuple(types)) => types,
                            _ => vec![],
                        };
                        let mut kinds = match of.kind {
                            Some(Kind::Tuple(kinds)) => kinds.into_iter(),
                            _ => vec![].into_iter(),
                        };
                        let mut types = types.into_iter();
                        for (name, i) in names.iter().zip(0..) {
                            let part = self.index(value.clone(), self.mk(ExprKind::Int(i)));
                            let (ty, kind) = (types.next(), kinds.next());
                            let guess = of.guess;
                            path.env.local(&name.name, part, Of { ty, kind, guess });
                        }
                    }
                }
            }
            StmtKind::Pick { name, domain, .. } => {
                let of = self.item(domain, &path.env);
                let domain = self.expr(domain, &path.env)?;
                self.choose(&mut path, &name.name, domain, of);
            }
            StmtKind::If {
                branches,
                otherwise,
            } => {
                let mut out = vec![];
                for (cond, body) in branches {
                    let cond = self.expr(cond, &path.env)?;
                    let mut yes = path.clone();
                    yes.parts.push(Part::Holds(cond.clone()));
                    out.extend(self.scope(body, yes, outside)?);
                    let no = self.unary(UnaryOp::Not, cond);
                    path.parts.push(Part::Holds(no));
                }
                let body = otherwise.as_deref().unwrap_or_default();
                out.extend(self.scope(body, path, outside)?);
                return Ok(out);
            }
            StmtKind::Match { scrutinee, cases } => {
                let value = self.expr(scrutinee, &path.env)?;
                let mut out = vec![];
                for case in cases {
                    let mut yes = path.clone();
                    let before = yes.parts.len();
                    let of = self.of(scrutinee, &path.env);
                    self.pattern(&case.pattern, value.clone(), of, &mut yes)?;
                    let parts = yes.parts[before..].to_vec();
                    out.extend(self.scope(&case.body, yes, outside)?);
                    let matches = self.holds(parts, self.mk(ExprKind::Bool(true)));
                    let no = self.unary(UnaryOp::Not, matches);
                    path.parts.push(Part::Holds(no));
                }
                out.push(path);
                return Ok(out);
            }
            StmtKind::Assign { target, op, value } => {
                let kind = self.sure(value, &path.env);
                let value = self.expr(value, &path.env)?;
                self.assign(target, *op, (value, kind), &mut path)?;
            }
            _ => return self.unsupported(s.span, "this statement"),
        }
        Ok(vec![path])
    }

    fn pattern(&mut self, pattern: &Expr, value: Expr, of: Of, path: &mut Path) -> Res<()> {
        let bare = |t: &TypeDef, n: &Ident| match t {
            TypeDef::Union(variants) => variants
                .iter()
                .any(|v| v.name.name == n.name && !v.fields.is_empty()),
            _ => false,
        };
        let (name, args) = match &pattern.kind {
            // `case Dot:` fits every `Dot`.
            ExprKind::Name(n) if self.types.values().any(|t| bare(t, n)) => (n, &vec![]),
            ExprKind::Name(n) if !self.values.contains(&n.name) => {
                path.env.local(&n.name, value, of);
                return Ok(());
            }
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(n) => (n, args),
                _ => return self.unsupported(pattern.span, "this pattern"),
            },
            _ => {
                let wanted = self.expr(pattern, &path.env)?;
                let (value, wanted) = self.comparable(value, wanted);
                let kinds = [self.kind_of(&of), self.kind(pattern, &path.env)];
                let odd = self.odd_kinds(false, kinds, pattern.span)?;
                let same = self.eq(value, wanted);
                let same = if odd { same } else { self.looked(same) };
                path.parts.push(Part::Holds(same));
                return Ok(());
            }
        };
        let mut unions = self.types.values().filter_map(|t| match t {
            TypeDef::Union(variants) => variants.iter().find(|v| v.name.name == name.name),
            _ => None,
        });
        let Some(variant) = unions.next_back().cloned() else {
            return self.unsupported(pattern.span, "this pattern");
        };
        // `case Dot(x)` is `some x in …: value == Dot(x)`.
        let mut fields = vec![];
        for f in &variant.fields {
            let new = self.new_name(&f.name.name);
            fields.push(self.name(&new.name));
            let field = &f.name.name;
            let what = format!(
                "a `case` for `{}`: its field `{field}` has a type that is no range, name or `bool`",
                name.name
            );
            let domain = self.values_of(&f.ty, pattern.span, &what)?;
            path.parts.push(Part::Some(new, domain));
        }
        let whole = self.known(name, pattern.span)?;
        let ExprKind::Name(whole) = whole.kind else {
            return self.unsupported(pattern.span, "this pattern");
        };
        self.odd_kinds(false, [self.kind_of(&of), Some(Kind::Name)], pattern.span)?;
        let whole = self.call(&whole.name, fields.clone());
        path.parts.push(Part::Holds(self.eq(value, whole)));
        for (i, arg) in args.iter().enumerate() {
            let at = match &arg.name {
                Some(n) => variant.fields.iter().position(|f| f.name.name == n.name),
                None => Some(i),
            };
            let fields = fields.iter().zip(&variant.fields);
            let Some((field, f)) = at.and_then(|at| fields.clone().nth(at)) else {
                return self.unsupported(pattern.span, "this pattern");
            };
            self.pattern(&arg.value, field.clone(), Of::from(f.ty.clone()), path)?;
        }
        Ok(())
    }

    fn assign(
        &mut self,
        target: &Expr,
        op: AssignOp,
        value: (Expr, Option<Kind>),
        path: &mut Path,
    ) -> Res<()> {
        // From the variable to the part that changes.
        let mut places = vec![];
        let mut root = target;
        let (var, copy) = loop {
            if let Some((var, copy)) = self.variable(root, &path.env)? {
                break (var, copy);
            }
            let (ExprKind::Index { base, .. } | ExprKind::Field { base, .. }) = &root.kind else {
                return self.unsupported(target.span, "an assignment to this");
            };
            places.push(root);
            root = base;
        };
        places.reverse();
        let old = path.env.vars[&var.key].clone();
        if places.is_empty() && copy.is_none() && matches!(op, AssignOp::Set) {
            path.env.unclear.remove(&var.key);
        }
        self.unclear = false;
        let new = match copy {
            None => self.change(old, &var.ty, &places, op, value, path)?,
            Some((copy, set)) => {
                let known = self.one_of(copy.clone(), set.clone(), None);
                path.parts.push(Part::Holds(known));
                let part = self.index(old.clone(), copy.clone());
                let new = self.change(part, &var.ty, &places, op, value, path)?;
                self.replaced(old, set, copy, new)
            }
        };
        self.small(&new, target.span)?;
        if self.unclear {
            path.env.unclear.insert(var.key.clone());
        }
        path.env.vars.insert(var.key, new);
        Ok(())
    }

    /// Values stand in place of names, so they can grow with each use.
    fn small(&self, value: &Expr, span: Span) -> Res<()> {
        match room(value, MOST_PARTS) {
            Some(_) if steady::shallow(value, MOST_DEPTH) => Ok(()),
            Some(_) => self.unsupported(span, "values that grow this deep"),
            None => self.unsupported(span, "values that grow this large"),
        }
    }

    /// The map `old` from `keys` with `new` for `at`.
    fn replaced(&mut self, old: Expr, keys: Expr, at: Expr, new: Expr) -> Expr {
        let k = self.new_name("k");
        let here = self.eq(self.name(&k.name), at);
        let other = self.index(old, self.name(&k.name));
        let each = self.cond(here, new, other);
        self.over(QuantKind::Map, k, keys, each)
    }

    /// The variable that an expression names, and for one of an actor with
    /// several copies, the copy and the set of all of them.
    #[allow(clippy::type_complexity)]
    fn variable(&mut self, e: &Expr, env: &Env) -> Res<Option<(Var, Option<(Expr, Expr)>)>> {
        let (actor, name, copy) = match &e.kind {
            ExprKind::Name(n) if env.locals.iter().any(|l| l.name == n.name) => return Ok(None),
            ExprKind::Name(n) => {
                let me = env.me.as_ref();
                let own = me.map(|me| (format!("{}.{}", me.actor, n.name), me));
                match own.filter(|(key, _)| env.vars.contains_key(key)) {
                    Some((_, me)) => (Some(me.actor.clone()), n, Some(me.copy.clone())),
                    None => (None, n, None),
                }
            }
            ExprKind::Field { base, field } => match self.actor_of(base, &field.name, env) {
                Some(actor) => {
                    let copy = self.expr(base, env)?;
                    (Some(actor), field, Some(copy))
                }
                None => {
                    // If this is wrong about the type, a plain field would be
                    // that of the detailed model.
                    let has = |v: &Var| v.key.ends_with(&format!(".{}", field.name));
                    if self.vars.iter().any(has) && !self.in_record(base, &field.name, env) {
                        let what = format!("`.{}` here: its type is not clear", field.name);
                        return self.unsupported(base.span, &what);
                    }
                    return Ok(None);
                }
            },
            _ => return Ok(None),
        };
        let key = match &actor {
            Some(actor) => format!("{actor}.{}", name.name),
            None => name.name.clone(),
        };
        let Some(var) = self.vars.iter().find(|v| v.key == key).cloned() else {
            return match copy {
                Some(_) => self.undeclared(name),
                None => Ok(None),
            };
        };
        let set = actor.and_then(|actor| self.actors[&actor].set.clone());
        Ok(Some((var, copy.zip(set))))
    }

    /// The actor whose copy `e` is, if it can have a variable `field`.
    fn actor_of(&self, e: &Expr, field: &str, env: &Env) -> Option<String> {
        if let Some(ty) = self.ty_of(e, env) {
            return match self.present(&ty)?.kind {
                TypeKind::Named(n) if self.actors.contains_key(&n.name) => Some(n.name),
                _ => None,
            };
        }
        // The type is not plain to see, but only one actor has this variable.
        let record = |t: &TypeDef| match t {
            TypeDef::Record(fs) => fs.iter().any(|f| f.name.name == field),
            _ => false,
        };
        if self.types.values().any(record) {
            return None;
        }
        let has = |v: &&Var| {
            v.key
                .rsplit_once('.')
                .is_some_and(|(_, name)| name == field)
        };
        let mut owners = self.vars.iter().filter(has).filter_map(|v| v.actor.clone());
        owners.next().filter(|_| owners.next().is_none())
    }

    /// Whether `e` is a record with this field.
    fn in_record(&self, e: &Expr, field: &str, env: &Env) -> bool {
        let ty = self.ty_of(e, env).and_then(|ty| self.present(&ty));
        let def = ty.and_then(|ty| self.resolve(&ty).1);
        matches!(def, Some(TypeDef::Record(fs)) if fs.iter().any(|f| f.name.name == field))
    }

    /// A type without aliases and without `or none`. For a constant set, the
    /// type of its members. None if that is not plain to see.
    fn present(&self, ty: &TypeExpr) -> Option<TypeExpr> {
        let (ty, def) = self.resolve(ty);
        match &ty.kind {
            TypeKind::Optional(t) => self.present(t),
            TypeKind::Named(n) if def.is_none() && self.consts.contains_key(&n.name) => {
                let set = self.returns(&n.name, &Env::default())?;
                match self.present(&set)?.kind {
                    TypeKind::Set(t) => self.present(&t),
                    _ => None,
                }
            }
            _ => Some(ty),
        }
    }

    fn a(&self, kind: TypeKind) -> TypeExpr {
        let span = self.file.span;
        TypeExpr { kind, span }
    }

    /// The type of an expression of the simpler model, if it is plain to see.
    fn ty_of(&self, e: &Expr, env: &Env) -> Option<TypeExpr> {
        self.typed.set(MOST_NAMES);
        self.find_type(e, env)
    }

    fn find_type(&self, e: &Expr, env: &Env) -> Option<TypeExpr> {
        let var = |key: &str| {
            self.vars
                .iter()
                .find(|v| v.key == key)
                .map(|v| v.ty.clone())
        };
        match &e.kind {
            ExprKind::Name(n) => {
                if let Some(local) = env.locals.iter().rev().find(|l| l.name == n.name) {
                    return local.of.ty.clone();
                }
                if let Some(me) = &env.me {
                    if n.name == "me" {
                        return Some(self.a(TypeKind::Named(self.ident(&me.actor))));
                    }
                    if let Some(ty) = var(&format!("{}.{}", me.actor, n.name)) {
                        return Some(ty);
                    }
                }
                // As in `meaning`, a definition comes before the rest.
                if self.def(&n.name, env).is_some() {
                    return self.returns(&n.name, env);
                }
                if let Some(copies) = self.actors.get(&n.name) {
                    let one = self.a(TypeKind::Named(n.clone()));
                    return Some(match copies.set {
                        Some(_) => self.set(one),
                        None => one,
                    });
                }
                if let Some(ty) = var(&n.name) {
                    return Some(ty);
                }
                if self.types.contains_key(&n.name) || n.name == "bool" {
                    let one = self.a(TypeKind::Named(n.clone()));
                    return Some(self.set(one));
                }
                self.returns(&n.name, env)
            }
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(n) if self.def(&n.name, env).is_some() => self.returns(&n.name, env),
                ExprKind::Name(n) => self.function(&n.name, args, env),
                _ => None,
            },
            ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::IsAt { .. }
            | ExprKind::IsDone(_)
            | ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                ..
            }
            | ExprKind::Quantifier {
                kind: QuantKind::All | QuantKind::Some | QuantKind::Count | QuantKind::Sum,
                ..
            } => Some(self.scalar()),
            ExprKind::Record { name, .. } => Some(self.a(TypeKind::Named(name.clone()))),
            ExprKind::Tuple(es) => {
                let types = es.iter().map(|e| self.find_type(e, env));
                Some(self.a(TypeKind::Tuple(types.collect::<Option<_>>()?)))
            }
            ExprKind::Set(es) => {
                let one = self.common_type(es, env)?;
                Some(self.set(one))
            }
            ExprKind::List(es) => {
                let one = self.common_type(es, env)?;
                Some(self.list(one))
            }
            ExprKind::MapLit(pairs) => {
                let key = self.common_type(pairs.iter().map(|(k, _)| k), env)?;
                let value = self.common_type(pairs.iter().map(|(_, v)| v), env)?;
                Some(self.map(key, value))
            }
            ExprKind::Comprehension {
                kind,
                element,
                value,
                names,
                domain,
                ..
            } => {
                let inner = self.inside(names, domain, env);
                let one = self.find_type(element, &inner);
                Some(match kind {
                    CollectionKind::Set => self.set(one?),
                    CollectionKind::List => self.list(one?),
                    CollectionKind::Map => self.map(one?, self.find_type(value.as_ref()?, &inner)?),
                })
            }
            ExprKind::Quantifier {
                kind: QuantKind::Map,
                names,
                domain,
                body,
                ..
            } => {
                let value = self.find_type(body, &self.inside(names, domain, env))?;
                Some(self.map(self.element_of(domain, env)?, value))
            }
            ExprKind::Fold { first, .. } => self.find_type(first, env),
            ExprKind::Index { base, index } => {
                if let Some((n, _)) = self.all_copies(base, env) {
                    return Some(self.a(TypeKind::Named(n.clone())));
                }
                match self.present(&self.find_type(base, env)?)?.kind {
                    TypeKind::Map { value, .. } => Some(*value),
                    TypeKind::List { elem, .. } => Some(*elem),
                    TypeKind::Tuple(types) => match index.kind {
                        ExprKind::Int(i) => types.into_iter().nth(usize::try_from(i).ok()?),
                        _ => None,
                    },
                    _ => None,
                }
            }
            ExprKind::Field { base, field } => {
                let ty = self.present(&self.find_type(base, env)?)?;
                let TypeKind::Named(n) = &ty.kind else {
                    return None;
                };
                match self.types.get(&n.name) {
                    Some(TypeDef::Record(fs)) => {
                        let f = fs.iter().find(|f| f.name.name == field.name);
                        f.map(|f| f.ty.clone())
                    }
                    _ if field.name == "id" => self.actors.get(&n.name)?.id.clone(),
                    _ => var(&format!("{}.{}", n.name, field.name)),
                }
            }
            ExprKind::Unary {
                op: UnaryOp::Was,
                operand: e,
            } => self.find_type(e, env),
            ExprKind::Cond {
                then: a,
                otherwise: b,
                ..
            }
            | ExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Union | BinaryOp::Intersect,
                lhs: a,
                rhs: b,
            } => self.common_type([&**a, &**b], env),
            ExprKind::Quantifier {
                kind: QuantKind::Choose,
                domain,
                ..
            } => self.element_of(domain, env),
            ExprKind::Binary { op, .. } => {
                let one = self.scalar();
                Some(match op {
                    BinaryOp::Range => self.set(one),
                    _ => one,
                })
            }
            _ => None,
        }
    }

    /// The type of all of these, as far as it is plain to see: none if two of
    /// them are of different kinds.
    fn common_type<'e>(
        &self,
        es: impl IntoIterator<Item = &'e Expr>,
        env: &Env,
    ) -> Option<TypeExpr> {
        let mut types = es.into_iter().filter_map(|e| self.find_type(e, env));
        let first = types.next()?;
        let kind = self.own.typed(&first);
        let fits = |ty: TypeExpr| {
            let other = self.own.typed(&ty);
            kind.as_ref().zip(other).is_none_or(|(a, b)| a.fits(&b))
        };
        types.all(fits).then_some(first)
    }

    /// A number, a truth value, a name or a variant: nothing that has a field
    /// with a name.
    fn scalar(&self) -> TypeExpr {
        self.a(TypeKind::Named(self.ident("a value")))
    }

    fn int(&self) -> TypeExpr {
        self.a(TypeKind::Named(self.ident("int")))
    }

    fn set(&self, one: TypeExpr) -> TypeExpr {
        self.a(TypeKind::Set(Box::new(one)))
    }

    fn list(&self, one: TypeExpr) -> TypeExpr {
        let max = Box::new(self.mk(ExprKind::Int(0)));
        let elem = Box::new(one);
        self.a(TypeKind::List { elem, max })
    }

    fn map(&self, key: TypeExpr, value: TypeExpr) -> TypeExpr {
        let (key, value) = (Box::new(key), Box::new(value));
        self.a(TypeKind::Map { key, value })
    }

    /// The types of names that go through a collection.
    fn inside(&self, names: &[Ident], domain: &Expr, env: &Env) -> Env {
        let of = Of {
            ty: self.element_of(domain, env),
            ..Of::default()
        };
        let mut inner = env.clone();
        for n in names {
            inner.local(&n.name, self.name(&n.name), of.clone());
        }
        inner
    }

    /// The type of what a function of the language gives.
    fn function(&self, name: &str, args: &[Arg], env: &Env) -> Option<TypeExpr> {
        let first = &args.first()?.value;
        match name {
            "first" | "last" => self.element_of(first, env),
            "rest" | "without" | "closure" => self.find_type(first, env),
            // What the collection holds matters, not its kind.
            "append" | "with" => self.find_type(first, env).or_else(|| {
                let one = self.find_type(&args.get(1)?.value, env)?;
                Some(self.set(one))
            }),
            "powerset" => self.find_type(first, env).map(|t| self.set(t)),
            "keys" => self.element_of(first, env).map(|t| self.set(t)),
            "values" => match self.present(&self.find_type(first, env)?)?.kind {
                TypeKind::Map { value, .. } => Some(self.set(*value)),
                _ => None,
            },
            "range" => {
                let one = self.scalar();
                Some(self.set(one))
            }
            _ => Some(self.scalar()),
        }
    }

    /// The type of what a name gives that is no variable.
    fn returns(&self, name: &str, env: &Env) -> Option<TypeExpr> {
        let def = self.def(name, env);
        if def.is_none() && !self.consts.contains_key(name) {
            let known = self.values.contains(name);
            return known.then(|| self.scalar());
        }
        let left = self.typed.get().checked_sub(1)?;
        // What uses itself says nothing new about its type.
        if !self.open.borrow_mut().insert(name.into()) {
            return None;
        }
        self.typed.set(left);
        let found = self.gives(name, def, env);
        self.open.borrow_mut().remove(name);
        found
    }

    fn gives(&self, name: &str, def: Option<DefDecl>, env: &Env) -> Option<TypeExpr> {
        let Some(d) = def else {
            return self.find_type(self.consts.get(name)?, &Env::default());
        };
        // As in `inline`, a definition of the model does not see the copy.
        let own = |me: &&Me| self.actors[&me.actor].defs.contains_key(name);
        let mut inner = Env {
            me: env.me.as_ref().filter(own).cloned(),
            ..Env::default()
        };
        for p in &d.params {
            inner.local(&p.name.name, self.name(&p.name.name), p.ty.clone().into());
        }
        self.find_type(&d.body, &inner)
    }

    /// The type of what a collection holds.
    fn element_of(&self, collection: &Expr, env: &Env) -> Option<TypeExpr> {
        match self.present(&self.find_type(collection, env)?)?.kind {
            TypeKind::Set(t) => Some(*t),
            TypeKind::List { elem, .. } => Some(*elem),
            TypeKind::Map { key, .. } => Some(*key),
            _ => None,
        }
    }

    fn element(&self, collection: &Expr, env: &Env) -> Option<TypeExpr> {
        self.typed.set(MOST_NAMES);
        self.element_of(collection, env)
    }

    /// A value after a change to one part of it.
    fn change(
        &mut self,
        old: Expr,
        ty: &TypeExpr,
        places: &[&Expr],
        op: AssignOp,
        value: (Expr, Option<Kind>),
        path: &mut Path,
    ) -> Res<Expr> {
        let Some((place, rest)) = places.split_first() else {
            let (value, kind) = value;
            let (new, kind) = match op {
                AssignOp::Set => (value, kind),
                AssignOp::Add => (self.binary(BinaryOp::Add, old, value), Some(Kind::Number)),
                AssignOp::Sub => (self.binary(BinaryOp::Sub, old, value), Some(Kind::Number)),
            };
            // A step of the simpler model keeps to its types.
            if let Some(fits) = self.fits(ty, new.clone(), By::Simple)? {
                path.parts.push(Part::Holds(fits));
            }
            let stored = self.stored(ty, kind.as_ref(), &new);
            return Ok(stored.unwrap_or(new));
        };
        let (ty, def) = self.resolve(ty);
        match (&place.kind, &ty.kind, def) {
            (ExprKind::Index { index, .. }, TypeKind::Map { key, value: of }, _) => {
                let at = self.expr(index, &path.env)?;
                let keys = self.values(key)?;
                let known = self.within(key, at.clone(), keys.clone());
                path.parts.push(Part::Holds(known));
                let part = self.index(old.clone(), at.clone());
                let new = self.change(part, of, rest, op, value, path)?;
                Ok(self.replaced(old, keys, at, new))
            }
            (ExprKind::Index { index, .. }, TypeKind::Tuple(types), _) => {
                let ExprKind::Int(at) = index.kind else {
                    return self.unsupported(place.span, "an assignment to this");
                };
                let mut parts = vec![];
                for (i, ty) in (0..).zip(types) {
                    let part = self.index(old.clone(), self.mk(ExprKind::Int(i)));
                    parts.push(match i == at {
                        true => self.change(part, ty, rest, op, value.clone(), path)?,
                        false => part,
                    });
                }
                Ok(self.mk(ExprKind::Tuple(parts)))
            }
            (ExprKind::Field { field, .. }, TypeKind::Named(name), Some(TypeDef::Record(fs))) => {
                let mut fields = vec![];
                for f in &fs {
                    let part = self.field(old.clone(), &f.name.name);
                    let new = match f.name.name == field.name {
                        true => self.change(part, &f.ty, rest, op, value.clone(), path)?,
                        false => part,
                    };
                    fields.push((f.name.clone(), new));
                }
                self.known(name, place.span)?;
                let name = name.clone();
                Ok(self.mk(ExprKind::Record { name, fields }))
            }
            _ => self.unsupported(place.span, "an assignment to this"),
        }
    }

    /// What a variable of this type holds after it was given `value`, if that
    /// is something else: copies of an `actor A in S` turn into their members
    /// of `S`, also inside a collection.
    fn stored(&mut self, ty: &TypeExpr, kind: Option<&Kind>, value: &Expr) -> Option<Expr> {
        if self.own.members.is_empty() {
            return None;
        }
        let to = self.own.typed(ty);
        let clean = |to: &Kind, kind: &Kind| !self.own.mixed(kind) && kind.fits(to);
        let clean = |kind: &Kind| to.as_ref().is_some_and(|to| clean(to, kind));
        if kind.is_some_and(clean) {
            return None;
        }
        let (ty, _) = self.resolve(ty);
        let inside = |kind: Option<&Kind>| kind.cloned().and_then(Kind::inside);
        match &ty.kind {
            TypeKind::Optional(t) => {
                let new = self.stored(t, kind, value)?;
                let none = self.mk(ExprKind::None);
                let is = self.eq(self.maybe(value.clone()), none.clone());
                Some(self.cond(is, none, new))
            }
            TypeKind::Set(t) | TypeKind::List { elem: t, .. } => {
                let x = self.new_name("x");
                let new = self.stored(t, inside(kind).as_ref(), &self.name(&x.name))?;
                let list = matches!(ty.kind, TypeKind::List { .. });
                Some(self.mk(ExprKind::Comprehension {
                    kind: match list {
                        true => CollectionKind::List,
                        false => CollectionKind::Set,
                    },
                    element: Box::new(new),
                    value: None,
                    names: vec![x],
                    domain: Box::new(value.clone()),
                    filter: None,
                }))
            }
            TypeKind::Map { key, value: t } => {
                let kinds = match kind {
                    Some(Kind::Map(both)) => (Some(&both.0), Some(&both.1)),
                    _ => (None, None),
                };
                let k = self.new_name("k");
                let at = self.name(&k.name);
                let old = self.index(value.clone(), at.clone());
                let new_key = self.stored(key, kinds.0, &at);
                let new = self.stored(t, kinds.1, &old);
                if new_key.is_none() && new.is_none() {
                    return None;
                }
                Some(self.mk(ExprKind::Comprehension {
                    kind: CollectionKind::Map,
                    element: Box::new(new_key.unwrap_or(at)),
                    value: Some(Box::new(new.unwrap_or(old))),
                    names: vec![k],
                    domain: Box::new(value.clone()),
                    filter: None,
                }))
            }
            TypeKind::Tuple(ts) => {
                let mut parts = vec![];
                let mut changed = false;
                for (i, t) in (0..).zip(ts) {
                    let kind = match kind {
                        Some(Kind::Tuple(kinds)) => kinds.get(i as usize),
                        _ => None,
                    };
                    let part = self.index(value.clone(), self.mk(ExprKind::Int(i)));
                    let new = self.stored(t, kind, &part);
                    changed |= new.is_some();
                    parts.push(new.unwrap_or(part));
                }
                changed.then(|| self.mk(ExprKind::Tuple(parts)))
            }
            TypeKind::Named(n) if self.actors.contains_key(&n.name) => None,
            TypeKind::Named(n) if to.as_ref().is_some_and(Kind::holds_others) => {
                // Whether there are no copies inside a tuple or a collection.
                let plain = |k: &Kind| matches!(k, Kind::Copy(_)) || clean(k);
                let plain = kind
                    .is_some_and(|kind| !kind.unknown() && kind.clone().parts().iter().all(plain));
                let new = self.member_of(&ty, kind, value);
                if plain {
                    return new;
                }
                // The value itself, or one of the constant that it becomes.
                let value = new.unwrap_or_else(|| value.clone());
                let all = self.known(n, ty.span).ok()?;
                let one = self.new_name("one");
                let same = self.settled(self.name(&one.name), value.clone());
                let known = self.binary(BinaryOp::In, value.clone(), all.clone());
                let one = self.over(QuantKind::Choose, one, all, same);
                Some(self.cond(known, value, one))
            }
            _ => self.member_of(&ty, kind, value),
        }
    }

    /// The same for a value that is no collection.
    fn member_of(&mut self, ty: &TypeExpr, kind: Option<&Kind>, value: &Expr) -> Option<Expr> {
        let id = self.field(value.clone(), "id");
        let to = self.own.typed(ty);
        let may_be = |actor: &String| match kind {
            Some(Kind::Copy(own)) => own == actor,
            Some(Kind::Mixed(_)) | None => {
                let ids = self.own.ids(actor).zip(to.as_ref());
                ids.is_none_or(|(ids, to)| ids.fits(to) || self.own.mixed(to))
            }
            Some(_) => false,
        };
        let actors: Vec<_> = self.own.members.keys().filter(|a| may_be(a)).collect();
        let sure = matches!(kind, Some(Kind::Copy(_)));
        let mut new = None;
        for actor in actors {
            let copies = &self.actors[actor];
            match (&copies.ids, &copies.set) {
                (Ids::Own, _) => {}
                (Ids::Field, Some(_)) if sure => return Some(id),
                (Ids::Field, Some(set)) => {
                    let is = self.binary(BinaryOp::In, value.clone(), set.clone());
                    let other = new.unwrap_or_else(|| value.clone());
                    new = Some(self.cond(is, id.clone(), other));
                }
                _ => {
                    self.unclear = true;
                    return None;
                }
            }
        }
        new
    }

    fn cond(&self, cond: Expr, then: Expr, otherwise: Expr) -> Expr {
        self.mk(ExprKind::Cond {
            then: Box::new(then),
            cond: Box::new(cond),
            otherwise: Box::new(otherwise),
        })
    }

    // ---- Types ----

    /// A type without its aliases, and the definition if it has one.
    fn resolve(&self, ty: &TypeExpr) -> (TypeExpr, Option<TypeDef>) {
        let mut ty = ty.clone();
        // An alias of itself is an error that the checker reports.
        for _ in 0..=self.types.len() {
            let TypeKind::Named(name) = &ty.kind else {
                return (ty, None);
            };
            match self.types.get(&name.name) {
                Some(TypeDef::Alias(of)) => ty = of.clone(),
                def => return (ty.clone(), def.cloned()),
            }
        }
        (ty, None)
    }

    /// The set of all values of a type.
    fn values(&mut self, ty: &TypeExpr) -> Res<Expr> {
        self.values_of(ty, ty.span, "a choice from this type")
    }

    /// The same, with what is not supported if it has no such set.
    fn values_of(&mut self, ty: &TypeExpr, span: Span, what: &str) -> Res<Expr> {
        let (ty, _) = self.resolve(ty);
        match &ty.kind {
            TypeKind::Range { lo, hi } => {
                let lo = self.expr(lo, &Env::default())?;
                let hi = self.expr(hi, &Env::default())?;
                Ok(self.binary(BinaryOp::Range, lo, hi))
            }
            TypeKind::Named(n) if n.name == "bool" => {
                let both = [false, true].map(|b| self.mk(ExprKind::Bool(b)));
                Ok(self.mk(ExprKind::Set(both.to_vec())))
            }
            TypeKind::Named(n) if n.name != "int" => {
                let known = self.known(n, ty.span)?;
                let one = self.actors.get(&n.name).is_some_and(|a| a.set.is_none());
                Ok(match one {
                    true => self.mk(ExprKind::Set(vec![known])),
                    false => known,
                })
            }
            _ => self.unsupported(span, what),
        }
    }

    /// Whether `value` is one of those of a type.
    fn within(&mut self, ty: &TypeExpr, value: Expr, all: Expr) -> Expr {
        let kind = self.own.typed(ty);
        match kind {
            Some(Kind::Number | Kind::Name | Kind::Bool) => {}
            kind => return self.one_of(value, all, kind),
        }
        self.looked(self.binary(BinaryOp::In, value, all))
    }

    /// Whether `value` is one of `all`, which may be copies of an
    /// `actor A in S`. A variable of the detailed model may have a member of
    /// `S` for a copy, and `in` does not find that one.
    fn one_of(&mut self, value: Expr, all: Expr, kind: Option<Kind>) -> Expr {
        let mixed = kind.as_ref().is_some_and(|kind| self.own.mixed(kind));
        let inside = kind.is_some_and(|kind| kind.holds_others());
        let found = self.binary(BinaryOp::In, value.clone(), all.clone());
        let found = if mixed { found } else { self.looked(found) };
        if !(self.strict || inside) || self.own.members.is_empty() {
            return found;
        }
        let one = self.new_name("one");
        let same = self.settled(value, self.name(&one.name));
        let same = self.over(QuantKind::Some, one, all, same);
        self.binary(BinaryOp::Or, same, found)
    }

    /// The condition for a value to be in a type, if there is one to check.
    fn fits(&mut self, ty: &TypeExpr, value: Expr, by: By) -> Res<Option<Expr>> {
        let (ty, def) = self.resolve(ty);
        let shape = match by {
            By::Detailed => self.again(&ty, &value),
            By::Simple | By::Alike => None,
        };
        let shape = shape.map(|same| self.eq(same, value.clone()));
        let fits = self.parts_fit(&ty, def, value, by)?;
        let both: Vec<_> = shape.into_iter().chain(fits).collect();
        Ok((!both.is_empty()).then(|| self.all_of(both)))
    }

    /// The same set, list, map or tuple, put together again from its parts.
    /// Only a value of that kind equals this: a list is no set, and
    /// `(t[0], t[1])` has two parts.
    fn again(&mut self, ty: &TypeExpr, value: &Expr) -> Option<Expr> {
        let (kind, like) = match &ty.kind {
            TypeKind::Set(_) => (CollectionKind::Set, "x"),
            TypeKind::List { .. } => (CollectionKind::List, "x"),
            TypeKind::Map { .. } => (CollectionKind::Map, "k"),
            TypeKind::Tuple(ts) => {
                let part = |(i, _)| self.index(value.clone(), self.mk(ExprKind::Int(i)));
                let parts = (0..).zip(ts).map(part).collect();
                return Some(self.mk(ExprKind::Tuple(parts)));
            }
            _ => return None,
        };
        let part = self.new_name(like);
        let at = self.name(&part.name);
        let of = matches!(kind, CollectionKind::Map);
        let of = of.then(|| Box::new(self.index(value.clone(), at.clone())));
        Some(self.mk(ExprKind::Comprehension {
            kind,
            element: Box::new(at),
            value: of,
            names: vec![part],
            domain: Box::new(value.clone()),
            filter: None,
        }))
    }

    /// The conditions for the parts of a value to be in the types of a type.
    fn parts_fit(
        &mut self,
        ty: &TypeExpr,
        def: Option<TypeDef>,
        value: Expr,
        by: By,
    ) -> Res<Option<Expr>> {
        Ok(match &ty.kind {
            TypeKind::Range { .. } => {
                let range = self.values(ty)?;
                Some(self.within(ty, value, range))
            }
            TypeKind::Optional(_) if matches!(value.kind, ExprKind::None) => None,
            TypeKind::Optional(t) => {
                let (one, none) = self.comparable(value.clone(), self.mk(ExprKind::None));
                let none = self.eq(one, none);
                let fits = self.fits(t, value, by)?;
                fits.map(|fits| self.binary(BinaryOp::Or, none, fits))
            }
            TypeKind::Set(t) => {
                let x = self.new_name("x");
                let fits = self.fits(t, self.name(&x.name), by)?;
                fits.map(|fits| self.over(QuantKind::All, x, value, fits))
            }
            TypeKind::Map { key, value: t } => {
                // Its keys are all the values of the key type.
                let keys = self.values(key)?;
                let k = self.new_name("k");
                let at = self.name(&k.name);
                let known = self.within(key, at.clone(), keys.clone());
                let fits = self.fits(t, self.index(value.clone(), at), by)?;
                let known = self.all_of([known].into_iter().chain(fits).collect());
                let known = self.over(QuantKind::All, k, value.clone(), known);
                let k = self.new_name("k");
                let has = if self.copies() {
                    let one = self.new_name("one");
                    let is = self.settled(self.name(&k.name), self.name(&one.name));
                    self.over(QuantKind::Some, one, value, is)
                } else {
                    self.binary(BinaryOp::In, self.name(&k.name), value)
                };
                let has = self.over(QuantKind::All, k, keys, has);
                Some(self.binary(BinaryOp::And, known, has))
            }
            TypeKind::List { elem, max } => {
                if self.hidden.contains("len") {
                    let what = "a list where the detailed model declares its own `len`";
                    return self.unsupported(ty.span, what);
                }
                let max = self.expr(max, &Env::default())?;
                let len = self.call("len", vec![value.clone()]);
                let len = self.binary(BinaryOp::Le, len, max);
                let x = self.new_name("x");
                let fits = self.fits(elem, self.name(&x.name), by)?;
                let items = fits.map(|fits| self.over(QuantKind::All, x, value, fits));
                Some(self.all_of([len].into_iter().chain(items).collect()))
            }
            TypeKind::Tuple(ts) => {
                let mut parts = vec![];
                for (i, t) in (0..).zip(ts) {
                    let part = self.index(value.clone(), self.mk(ExprKind::Int(i)));
                    parts.extend(self.fits(t, part, by)?);
                }
                (!parts.is_empty()).then(|| self.all_of(parts))
            }
            TypeKind::Named(n) if self.actors.contains_key(&n.name) => {
                let copies = self.actors[&n.name].clone();
                Some(match copies.set {
                    Some(set) => self.within(ty, value, set),
                    None => self.eq(value, copies.one),
                })
            }
            TypeKind::Named(n) => match def {
                Some(TypeDef::Record(_) | TypeDef::Union(_)) if by != By::Simple => {
                    let all = self.known(n, ty.span)?;
                    Some(self.within(ty, value, all))
                }
                Some(TypeDef::Record(fs)) => {
                    let mut parts = vec![];
                    for f in &fs {
                        let part = self.field(value.clone(), &f.name.name);
                        parts.extend(self.fits(&f.ty, part, by)?);
                    }
                    (!parts.is_empty()).then(|| self.all_of(parts))
                }
                // The simpler model makes no other values of a union.
                Some(_) => None,
                // A meaning can be of another kind. No model can start with
                // any `int`.
                None if matches!(n.name.as_str(), "int" | "bool") && by != By::Simple => {
                    let all = self.values(ty)?;
                    Some(self.within(ty, value, all))
                }
                None if matches!(n.name.as_str(), "int" | "bool") => None,
                None => {
                    let all = self.known(n, ty.span)?;
                    Some(self.within(ty, value, all))
                }
            },
        })
    }

    // ---- Expressions ----

    /// Whether the copies of an actor have the same ids because both models
    /// say so with the same text.
    fn same_ids(&self, name: &str, real: &str) -> bool {
        match (self.own.members(name), self.detailed.members(real)) {
            (Some(own), Some(there)) => {
                self.text(own) == self.text(there) && !self.means_other(own)
            }
            _ => false,
        }
    }

    /// An expression as text.
    fn text(&self, e: &Expr) -> String {
        let span = self.file.span;
        let kind = ItemKind::Const {
            name: self.ident("text"),
            value: e.clone(),
        };
        crate::outline(&Model {
            items: vec![Item { kind, span }],
            ..Model::default()
        })
    }

    /// Whether the detailed model means something else with a name in `e`.
    fn means_other(&self, e: &Expr) -> bool {
        steady::names(e)
            .iter()
            .any(|name| self.other.contains(*name))
    }

    /// A constant, or a name that both models must declare.
    fn known(&mut self, name: &Ident, span: Span) -> Res<Expr> {
        let known = self.deeper(NAME, span, |s| s.stands_for(name, span))?;
        self.small(&known, span)?;
        Ok(known)
    }

    fn stands_for(&mut self, name: &Ident, span: Span) -> Res<Expr> {
        if let Some(meaning) = self.given.get(&name.name) {
            return Ok(meaning.clone());
        }
        if let Some(copies) = self.actors.get(&name.name) {
            return Ok(copies.set.clone().unwrap_or(copies.one.clone()));
        }
        let alias = matches!(self.types.get(&name.name), Some(TypeDef::Alias(_)));
        let same = self.declared.contains(&name.name) && !self.other.contains(&name.name);
        if alias && !same {
            let kind = TypeKind::Named(name.clone());
            return self.values(&TypeExpr { kind, span });
        }
        if self.declared.contains(&name.name) {
            let meaning = self.name(&name.name);
            self.steady(&name.name, &meaning)?;
            return Ok(meaning);
        }
        if let Some(value) = self.consts.get(&name.name).cloned() {
            return self.expr(&value, &Env::default());
        }
        self.lacks = true;
        let what = format!("this model needs the same declaration of `{}`", name.name);
        self.stop(span, &what)
    }

    fn exprs(&mut self, es: &[Expr], env: &Env) -> Res<Vec<Expr>> {
        es.iter().map(|e| self.expr(e, env)).collect()
    }

    fn boxed(&mut self, e: &Expr, env: &Env) -> Res<Box<Expr>> {
        Ok(Box::new(self.expr(e, env)?))
    }

    /// New names for the names that a quantifier or a comprehension binds.
    fn bind(&mut self, names: &[Ident], of: Of, env: &Env) -> (Vec<Ident>, Env) {
        let mut inner = env.clone();
        let mut new = vec![];
        for n in names {
            let name = self.new_name(&n.name);
            inner.local(&n.name, self.name(&name.name), of.clone());
            new.push(name);
        }
        (new, inner)
    }

    /// An expression of the simpler model, said about the detailed one.
    fn expr(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        self.deeper(1, e.span, |s| s.write(e, env))
    }

    /// Writes something out that is this much deeper than what it is part of.
    fn deeper<T>(
        &mut self,
        by: usize,
        span: Span,
        write: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        if self.depth + by > MOST_DEPTH {
            return self.unsupported(span, "names that stand for others this deeply");
        }
        self.depth += by;
        let written = write(self);
        self.depth -= by;
        written
    }

    fn write(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        let kind = match &e.kind {
            ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::None | ExprKind::Str(_) => {
                e.kind.clone()
            }
            ExprKind::EmptyBraces => ExprKind::EmptyBraces,
            ExprKind::Name(n) => return self.meaning(n, env),
            ExprKind::Field { base, field } => {
                if field.name == "id" {
                    if let Some(id) = self.id(base, env)? {
                        return Ok(id);
                    }
                } else if let Some((var, copy)) = self.variable(e, env)? {
                    return self.read(&var, copy.map(|c| c.0), e.span, env);
                }
                ExprKind::Field {
                    base: self.boxed(base, env)?,
                    field: self.ident(&field.name),
                }
            }
            ExprKind::Index { base, index } if self.numbered(base, env)? => {
                return self.expr(index, env);
            }
            ExprKind::Index { base, index } if self.listed(base, env).is_some() => {
                let index = self.expr(index, env)?;
                let set = self.listed(base, env).expect("a set of copies");
                let c = self.new_name("c");
                let id = self.field(self.name(&c.name), "id");
                let same = self.eq(id, index);
                return Ok(self.over(QuantKind::Choose, c, set, same));
            }
            ExprKind::IsAt { subject, step } => return self.is_at(subject, Some(step), env),
            ExprKind::IsDone(subject) => return self.is_at(subject, None, env),
            ExprKind::Index { base, index } => ExprKind::Index {
                base: self.boxed(base, env)?,
                index: self.boxed(index, env)?,
            },
            ExprKind::Call { callee, args } => return self.apply(e, callee, args, env),
            ExprKind::Record { name, fields } => {
                // It can be another name for the record.
                let name = Ident {
                    name: types::last(&name.name, &self.types).to_owned(),
                    span: name.span,
                };
                self.known(&name, e.span)?;
                let mut new = vec![];
                for (f, value) in fields {
                    new.push((self.ident(&f.name), self.expr(value, env)?));
                }
                let name = self.ident(&name.name);
                ExprKind::Record { name, fields: new }
            }
            ExprKind::Unary { op, operand } if matches!(op, UnaryOp::Neg | UnaryOp::Not) => {
                let operand = self.expr(operand, env)?;
                return Ok(self.unary(*op, operand));
            }
            ExprKind::Unary {
                op: UnaryOp::Was,
                operand,
            } => {
                let before = match self.before {
                    true => self.state(|_, meaning| meaning),
                    false => self.state(|s, meaning| s.unary(UnaryOp::Was, meaning)),
                };
                let vars = before.vars;
                return self.expr(
                    operand,
                    &Env {
                        vars,
                        ..env.clone()
                    },
                );
            }
            ExprKind::Binary { op, lhs, rhs }
                if !matches!(op, BinaryOp::Until | BinaryOp::LeadsTo) =>
            {
                let odd = self.odd(*op, lhs, rhs, env)?;
                let (mut lhs, mut rhs) = (self.expr(lhs, env)?, self.expr(rhs, env)?);
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                    (lhs, rhs) = self.comparable(lhs, rhs);
                }
                if matches!(op, BinaryOp::In | BinaryOp::NotIn) {
                    (lhs, rhs) = self.member(lhs, rhs);
                }
                let whole = self.binary(*op, lhs, rhs);
                return Ok(if odd { whole } else { self.looked(whole) });
            }
            ExprKind::Cond {
                then,
                cond,
                otherwise,
            } => ExprKind::Cond {
                then: self.boxed(then, env)?,
                cond: self.boxed(cond, env)?,
                otherwise: self.boxed(otherwise, env)?,
            },
            ExprKind::Tuple(es) => ExprKind::Tuple(self.exprs(es, env)?),
            ExprKind::List(es) => ExprKind::List(self.exprs(es, env)?),
            _ => return self.collection(e, env),
        };
        Ok(self.mk(kind))
    }

    /// The same for expressions that go through a collection or make one. This
    /// is apart because each level of an expression takes space on the stack.
    #[inline(never)]
    fn collection(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        let kind = match &e.kind {
            ExprKind::Set(es) => {
                let odd = self.apart(es.iter().map(|e| self.kind(e, env)), e.span)?;
                let es = self.exprs(es, env)?;
                let set = self.mk(ExprKind::Set(es));
                return Ok(if odd { set } else { self.looked(set) });
            }
            ExprKind::MapLit(pairs) => {
                let keys = pairs.iter().map(|(k, _)| self.kind(k, env));
                let odd = self.apart(keys, e.span)? || pairs.len() < 2;
                let mut new = vec![];
                for (k, v) in pairs {
                    new.push((self.expr(k, env)?, self.expr(v, env)?));
                }
                let map = self.mk(ExprKind::MapLit(new));
                return Ok(if odd { map } else { self.looked(map) });
            }
            ExprKind::Comprehension {
                kind,
                element,
                value,
                names,
                domain,
                filter,
            } => {
                let item = self.item(domain, env);
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, item, env);
                let mut inside = |e: &Option<Box<Expr>>| {
                    let e = e.as_ref().map(|e| self.boxed(e, &inner));
                    e.transpose()
                };
                let (value, filter) = (inside(value)?, inside(filter)?);
                let odd = *kind == CollectionKind::List
                    || self.many(self.kind(element, &inner), element.span)?;
                let all = ExprKind::Comprehension {
                    kind: *kind,
                    element: self.boxed(element, &inner)?,
                    value,
                    names,
                    domain,
                    filter,
                };
                let all = self.mk(all);
                return Ok(if odd { all } else { self.looked(all) });
            }
            ExprKind::Quantifier {
                kind,
                names,
                domain,
                filter,
                body,
            } if *kind != QuantKind::ForEach => {
                // A list can hold what is one key of a map twice.
                let list = !matches!(self.kind(domain, env), Some(Kind::Set(_)));
                let one = self.kind(domain, env).and_then(Kind::inside);
                let odd = *kind != QuantKind::Map || !list || self.many(one, domain.span)?;
                let item = self.item(domain, env);
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, item, env);
                let filter = filter.as_ref().map(|e| self.boxed(e, &inner));
                let all = ExprKind::Quantifier {
                    kind: *kind,
                    names,
                    domain,
                    filter: filter.transpose()?,
                    body: self.boxed(body, &inner)?,
                };
                let all = self.mk(all);
                return Ok(if odd { all } else { self.looked(all) });
            }
            ExprKind::Fold {
                result,
                first,
                names,
                domain,
                filter,
                body,
            } => {
                let of = self.of(first, env);
                let first = self.boxed(first, env)?;
                let item = self.item(domain, env);
                let domain = self.boxed(domain, env)?;
                let (mut result, inner) = self.bind(std::slice::from_ref(result), of, env);
                let (names, inner) = self.bind(names, item, &inner);
                let filter = filter.as_ref().map(|e| self.boxed(e, &inner));
                ExprKind::Fold {
                    result: result.remove(0),
                    first,
                    names,
                    domain,
                    filter: filter.transpose()?,
                    body: self.boxed(body, &inner)?,
                }
            }
            _ => return self.unsupported(e.span, "this expression"),
        };
        Ok(self.mk(kind))
    }

    /// What a name of the simpler model stands for.
    fn meaning(&mut self, n: &Ident, env: &Env) -> Res<Expr> {
        let name = n.name.as_str();
        if let Some(local) = env.locals.iter().rev().find(|l| l.name == name) {
            return Ok(local.value.clone());
        }
        if let ("me", Some(me)) = (name, &env.me) {
            return Ok(me.copy.clone());
        }
        // A definition of the actor comes before a variable of the model.
        let own = env.me.as_ref().map(|me| format!("{}.{name}", me.actor));
        if own.is_none_or(|key| !env.vars.contains_key(&key)) {
            if let Some(d) = self.def(name, env) {
                return self.inline(&d, vec![], &[], n.span, env);
            }
        }
        let e = Expr::new(ExprKind::Name(n.clone()), n.span);
        if let Some((var, copy)) = self.variable(&e, env)? {
            return self.read(&var, copy.map(|c| c.0), n.span, env);
        }
        match self.names.contains(name) {
            _ if name == "bool" => Ok(self.name(name)),
            true => self.known(n, n.span),
            false => self.undeclared(n),
        }
    }

    /// The definition that a name means here.
    fn def(&self, name: &str, env: &Env) -> Option<DefDecl> {
        let actor = env.me.as_ref().map(|me| &self.actors[&me.actor]);
        let own = actor.and_then(|a| a.defs.get(name));
        own.or_else(|| self.defs.get(name)).cloned()
    }

    fn read(&self, var: &Var, copy: Option<Expr>, span: Span, env: &Env) -> Res<Expr> {
        // A constant or a size cannot use one.
        let Some(value) = env.vars.get(&var.key).cloned() else {
            return self.unsupported(span, "a variable here");
        };
        if env.unclear.contains(&var.key) {
            let what = "a variable that this step gave a copy of an actor before";
            return self.unsupported(span, what);
        }
        Ok(match copy {
            Some(copy) => self.index(value, copy),
            None => value,
        })
    }

    /// The id of a copy, unless `.id` finds it.
    fn id(&mut self, copy: &Expr, env: &Env) -> Res<Option<Expr>> {
        let ty = self.ty_of(copy, env).and_then(|ty| self.present(&ty));
        let copies = match ty.map(|ty| ty.kind) {
            Some(TypeKind::Named(n)) => self.actors.get(&n.name),
            _ => None,
        };
        let field = |a: &Copies| matches!(a.ids, Ids::Field) && a.set.is_some();
        let Some(copies) = copies else {
            let plain = self.actors.values().all(field) || self.in_record(copy, "id", env);
            return match plain {
                true => Ok(None),
                false => self.unsupported(copy.span, "`.id` here: its type is not clear"),
            };
        };
        match &copies.ids {
            Ids::Differ(how) => self.stop(copy.span, how),
            // The only copy, whichever one of the detailed model it is.
            _ if copies.set.is_none() => Ok(Some(self.mk(ExprKind::Int(1)))),
            Ids::Own => self.expr(copy, env).map(Some),
            Ids::Field => Ok(None),
        }
    }

    /// The actor that `e` names, unless something else here has this name.
    fn all_copies<'e>(&self, e: &'e Expr, env: &Env) -> Option<(&'e Ident, &Copies)> {
        let ExprKind::Name(n) = &e.kind else {
            return None;
        };
        let own = |me: &Me| env.vars.contains_key(&format!("{}.{}", me.actor, n.name));
        let hidden = env.locals.iter().any(|l| l.name == n.name)
            || env.me.as_ref().is_some_and(own)
            || self.def(&n.name, env).is_some();
        let copies = self.actors.get(&n.name).filter(|_| !hidden)?;
        Some((n, copies))
    }

    /// Whether `base[i]` is a copy that is its own id.
    fn numbered(&self, base: &Expr, env: &Env) -> Res<bool> {
        match self.all_copies(base, env).map(|(_, a)| &a.ids) {
            Some(Ids::Own) => Ok(true),
            Some(Ids::Differ(how)) => self.stop(base.span, how),
            _ => Ok(false),
        }
    }

    /// The copies that `base` means if they are a part of those of an actor.
    fn listed(&self, base: &Expr, env: &Env) -> Option<Expr> {
        let (_, copies) = self.all_copies(base, env)?;
        let whole =
            |e: &&Expr| matches!(&e.kind, ExprKind::Name(n) if self.real.contains_key(&n.name));
        let set = copies.set.as_ref().filter(|e| !whole(e));
        set.cloned()
    }

    fn undeclared<T>(&self, n: &Ident) -> Res<T> {
        self.stop(n.span, &format!("`{}` is not declared", n.name))
    }

    fn apply(&mut self, e: &Expr, callee: &Expr, args: &[Arg], env: &Env) -> Res<Expr> {
        let ExprKind::Name(f) = &callee.kind else {
            return self.unsupported(e.span, "this call");
        };
        let mut new = vec![];
        for a in args {
            let name = a.name.as_ref().map(|n| self.ident(&n.name));
            let value = self.expr(&a.value, env)?;
            new.push(Arg { name, value });
        }
        if let Some(d) = self.def(&f.name, env) {
            let kinds: Vec<_> = args.iter().map(|a| self.sure(&a.value, env)).collect();
            return self.inline(&d, new, &kinds, e.span, env);
        }
        if self.calls.contains(&f.name) {
            self.known(f, f.span)?;
        } else if crate::modules::FUNCTIONS.contains(&f.name.as_str()) {
            // A function of the language stays as it is, also next to a constant
            // of that name.
            if self.hidden.contains(&f.name) {
                let what = format!("`{}` where the detailed model declares its own", f.name);
                return self.unsupported(f.span, &what);
            }
        } else if self.names.contains(&f.name) {
            return self.stop(f.span, &format!("`{}` cannot be called", f.name));
        } else if self.declared.contains(&f.name) {
            return self.undeclared(f);
        }
        let call = ExprKind::Call {
            callee: Box::new(self.name(&f.name)),
            args: new,
        };
        // `with(s, e)` looks for `e` in `s`.
        let odd = match (f.name.as_str(), args) {
            ("with", [s, one]) => {
                let held = self.kind(&s.value, env).and_then(Kind::inside);
                self.apart([held, self.kind(&one.value, env)], e.span)?
            }
            ("without", [s, e]) => self.odd(BinaryOp::In, &e.value, &s.value, env)?,
            ("closure", [edges]) => self.pairs(&edges.value, env, &[])?,
            ("reachable", [edges, from, to]) => {
                self.pairs(&edges.value, env, &[&from.value, &to.value])?
            }
            _ => true,
        };
        let call = self.mk(call);
        Ok(if odd { call } else { self.looked(call) })
    }

    /// The body of a `def` with values for its parameters.
    fn inline(
        &mut self,
        d: &DefDecl,
        args: Vec<Arg>,
        kinds: &[Option<Kind>],
        span: Span,
        env: &Env,
    ) -> Res<Expr> {
        if self.busy.contains(&d.name.name) {
            return self.unsupported(span, "a `def` that uses itself");
        }
        let mut inner = env.clone();
        inner.locals.clear();
        // A definition of the model does not see the copy that uses it.
        let actor = env.me.as_ref().map(|me| &self.actors[&me.actor].defs);
        if actor.is_some_and(|defs| !defs.contains_key(&d.name.name)) {
            inner.me = None;
        }
        if args.len() != d.params.len() {
            let what = format!("the wrong number of values for `{}`", d.name.name);
            return self.stop(span, &what);
        }
        for ((arg, p), kind) in args.into_iter().zip(&d.params).zip(kinds) {
            let name = arg.name.map_or(p.name.name.clone(), |n| n.name);
            let ty = d.params.iter().find(|p| p.name.name == name);
            // A parameter takes any value, whatever its type.
            let of = Of {
                ty: ty.map(|p| p.ty.clone()),
                kind: kind.clone(),
                guess: kind.is_none(),
            };
            inner.locals.push(Local {
                name,
                value: arg.value,
                of,
            });
        }
        self.busy.push(d.name.name.clone());
        let body = self.deeper(NAME, span, |s| s.expr(&d.body, &inner));
        self.busy.pop();
        let body = body?;
        self.small(&body, span)?;
        Ok(body)
    }
}
