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

use crate::ast::*;
use crate::{Diagnostic, LineIndex, Span};
use std::collections::{BTreeMap, BTreeSet};

/// Reads another model file, given its path as the model writes it.
pub type Load<'l> = &'l dyn Fn(&str) -> Result<String, String>;

/// An action with more paths than this gives a property that is too large.
const MOST_PATHS: usize = 128;

/// A `def` that uses others more deeply than this uses itself.
const MOST_CALLS: usize = 50;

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
        let ItemKind::Refines { path, means } = &item.kind else {
            continue;
        };
        let source = match (path.value.strip_prefix("patterns/"), load) {
            (Some(name), _) => pattern(name),
            (None, Some(load)) => {
                load(&path.value).map_err(|why| (format!("cannot read this file: {why}"), None))
            }
            (None, None) => continue,
        };
        let properties = match source {
            Ok(source) => refines(model, path, means, &source),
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

type Res<T> = Result<T, Diagnostic>;

fn refines(
    detailed: &Model,
    path: &StrLit,
    means: &[(Ident, Expr)],
    source: &str,
) -> Res<Vec<(String, Expr)>> {
    let parsed = crate::parse(source);
    let mut simple = Simple {
        file: path,
        lines: LineIndex::new(source),
        source,
        declared: declared(detailed),
        same: types(detailed),
        given: BTreeMap::new(),
        consts: BTreeMap::new(),
        types: BTreeMap::new(),
        defs: BTreeMap::new(),
        vars: vec![],
        names: declared(&parsed.model),
        fresh: 0,
        depth: 0,
    };
    if let Some(first) = parsed.diagnostics.first() {
        return simple.stop(first.span, &first.message);
    }
    simple.declare(&parsed.model, means)?;
    let start = simple.start(&parsed.model)?;
    let steps = simple.steps(&parsed.model)?;
    let always = simple.unary(UnaryOp::Always, steps);
    let path = &path.value;
    let mut all = vec![
        (format!("starts like {path}"), start),
        (format!("each step is a step of {path}"), always),
    ];
    all.extend(simple.rules(&parsed.model));
    Ok(all)
}

/// Every name that expressions of a model can use.
fn declared(model: &Model) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in &model.items {
        match &item.kind {
            ItemKind::Const { name, value } => {
                names.insert(name.name.clone());
                // `const Names = {ana, ben}` declares the names it lists.
                if let ExprKind::Set(es) = &value.kind {
                    names.extend(es.iter().filter_map(|e| match &e.kind {
                        ExprKind::Name(n) => Some(n.name.clone()),
                        _ => None,
                    }));
                }
            }
            ItemKind::Type { name, def } => {
                names.insert(name.name.clone());
                if let TypeDef::Union(variants) = def {
                    names.extend(variants.iter().map(|v| v.name.name.clone()));
                }
            }
            ItemKind::Var(v) => {
                names.insert(v.name.name.clone());
            }
            ItemKind::Def(d) => {
                names.insert(d.name.name.clone());
            }
            ItemKind::Actor(a) => {
                names.insert(a.name.name.clone());
            }
            _ => {}
        }
    }
    names
}

/// The records and unions of a model as text.
fn types(model: &Model) -> BTreeMap<String, String> {
    let items = model.items.iter();
    let types = items.filter_map(|item| match &item.kind {
        ItemKind::Type { name, def } if !matches!(def, TypeDef::Alias(_)) => {
            let alone = Model {
                items: vec![item.clone()],
                ..Model::default()
            };
            Some((name.name.clone(), crate::outline(&alone)))
        }
        _ => None,
    });
    types.collect()
}

/// The simpler model, seen from the detailed one.
struct Simple<'a> {
    file: &'a StrLit,
    source: &'a str,
    lines: LineIndex,
    /// The names of the detailed model.
    declared: BTreeSet<String>,
    /// The records and unions of the detailed model.
    same: BTreeMap<String, String>,
    /// The names of the simpler model.
    names: BTreeSet<String>,
    /// Constants with a meaning in the detailed model.
    given: BTreeMap<String, Expr>,
    consts: BTreeMap<String, Expr>,
    types: BTreeMap<String, TypeDef>,
    defs: BTreeMap<String, DefDecl>,
    /// Each variable with its meaning in the detailed model.
    vars: Vec<(VarDecl, Expr)>,
    fresh: usize,
    depth: usize,
}

/// What the names of the simpler model stand for at some point of a step.
#[derive(Clone, Default)]
struct Env {
    vars: BTreeMap<String, Expr>,
    locals: Vec<(String, Expr)>,
    /// The copy that takes the step, if the detailed model has that actor,
    /// and its id.
    me: Option<(Option<Expr>, Expr)>,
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

    fn eq(&self, a: Expr, b: Expr) -> Expr {
        self.binary(BinaryOp::Eq, a, b)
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
        for (name, text) in types(model) {
            if self.same.get(&name).is_some_and(|own| *own != text) {
                let message = format!("{} declares `{name}` differently", self.file.value);
                return Err(Diagnostic::error(self.file.span, message));
            }
        }
        for item in &model.items {
            match &item.kind {
                ItemKind::Const { name, value } => {
                    let meaning = means.iter().find(|(n, _)| n.name == name.name);
                    if let Some((_, meaning)) = meaning {
                        self.given.insert(name.name.clone(), meaning.clone());
                    }
                    self.consts.insert(name.name.clone(), value.clone());
                }
                ItemKind::Type { name, def } => {
                    self.types.insert(name.name.clone(), def.clone());
                }
                ItemKind::Def(d) => {
                    self.defs.insert(d.name.name.clone(), d.clone());
                }
                ItemKind::Var(v) => {
                    let name = v.name.name.as_str();
                    let meaning = means.iter().find(|(n, _)| n.name == name);
                    let meaning = match meaning {
                        Some((_, e)) => e.clone(),
                        None if self.declared.contains(name) => self.name(name),
                        None => {
                            let message = format!(
                                "`refines` does not say what the variable `{name}` of {} means",
                                self.file.value
                            );
                            let help = format!("add `{name} means` and an expression");
                            return Err(Diagnostic::error(self.file.span, message).with_help(help));
                        }
                    };
                    self.vars.push((v.clone(), meaning));
                }
                ItemKind::Channel(_) => return self.unsupported(item.span, "a channel"),
                ItemKind::Use { .. } => return self.unsupported(item.span, "`use`"),
                ItemKind::Refines { .. } => return self.unsupported(item.span, "`refines`"),
                _ => {}
            }
        }
        for (name, _) in means {
            let known = self.vars.iter().any(|(v, _)| v.name.name == name.name);
            if !known && !self.given.contains_key(&name.name) {
                let message = format!(
                    "{} has no variable or constant `{}`",
                    self.file.value, name.name
                );
                return Err(Diagnostic::error(name.span, message));
            }
        }
        Ok(())
    }

    /// The initial states of the simpler model.
    fn start(&mut self, model: &Model) -> Res<Expr> {
        let now = self.state(|_, meaning| meaning);
        let mut parts = vec![];
        for (var, meaning) in self.vars.clone() {
            parts.push(match &var.init {
                Some(Init::Value(e)) => {
                    let value = self.expr(e, &now)?;
                    self.eq(meaning, value)
                }
                Some(Init::AnyOf(e)) => {
                    let set = self.expr(e, &now)?;
                    self.binary(BinaryOp::In, meaning, set)
                }
                Some(Init::Any(_)) | None => match self.fits(&var.ty, meaning)? {
                    Some(fits) => fits,
                    None => continue,
                },
            });
        }
        for item in &model.items {
            if let ItemKind::Assume(e) = &item.kind {
                parts.push(self.expr(e, &now)?);
            }
        }
        Ok(self.all_of(parts))
    }

    /// The rules of the simpler model about every state and step. They follow
    /// from the other two, and help a proof by induction.
    fn rules(&mut self, model: &Model) -> Vec<(String, Expr)> {
        let env = self.state(|_, meaning| meaning);
        let mut all = vec![];
        for item in &model.items {
            if let ItemKind::Expect { name, formula } = &item.kind {
                // One that cannot be said here is left out.
                if let Ok(formula) = self.rule(formula, &env) {
                    all.push((format!("{} ({})", name.value, self.file.value), formula));
                }
            }
        }
        all
    }

    fn rule(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        match &e.kind {
            ExprKind::Unary { op, operand } if matches!(op, UnaryOp::Always | UnaryOp::Never) => {
                let operand = self.expr(operand, env)?;
                Ok(self.unary(*op, operand))
            }
            ExprKind::Quantifier {
                kind: QuantKind::ForEach,
                names,
                domain,
                filter,
                body,
            } => {
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, env);
                let filter = filter.as_ref().map(|e| self.boxed(e, &inner));
                let filter = filter.transpose()?;
                let body = self.rule(body, &inner)?;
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
        let vars = vars.map(|(v, m)| (v.name.name.clone(), term(self, m.clone())));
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
                ItemKind::Action(a) => {
                    let path = Path {
                        env: before.clone(),
                        parts: vec![],
                    };
                    any.extend(self.action(a, path)?);
                }
                ItemKind::Actor(a) => {
                    let path = self.copy(a, &before)?;
                    for item in &a.items {
                        if let ActorItem::Def(d) = item {
                            self.defs.insert(d.name.name.clone(), d.clone());
                        }
                    }
                    for item in &a.items {
                        match item {
                            ActorItem::Action(a) => any.extend(self.action(a, path.clone())?),
                            ActorItem::Def(_) => {}
                            ActorItem::Var(v) => {
                                return self.unsupported(
                                    v.span,
                                    "a variable of an actor. Use a map from the copies",
                                )
                            }
                            _ => return self.unsupported(a.span, "an actor with a process"),
                        }
                    }
                }
                _ => {}
            }
        }
        let either = |a, b| self.binary(BinaryOp::Or, a, b);
        Ok(any.into_iter().reduce(either).expect("one part"))
    }

    /// The variables have these values after the step.
    fn becomes(&self, env: &Env) -> Expr {
        let vars = self.vars.iter();
        let same = |(v, m): &(VarDecl, Expr)| self.eq(m.clone(), env.vars[&v.name.name].clone());
        self.all_of(vars.map(same).collect())
    }

    /// The start of a step of any copy of an actor.
    fn copy(&mut self, a: &ActorDecl, before: &Env) -> Res<Path> {
        let name = a.name.name.as_str();
        let exists = self.declared.contains(name);
        let ids = match &a.multiplicity {
            Multiplicity::Single => None,
            Multiplicity::Count(n) => {
                let n = self.expr(n, &Env::default())?;
                Some(self.binary(BinaryOp::Range, self.mk(ExprKind::Int(1)), n))
            }
            Multiplicity::In(e) => Some(self.expr(e, &Env::default())?),
            Multiplicity::Pool(_) => return self.unsupported(a.span, "a pool"),
        };
        let mut path = Path {
            env: before.clone(),
            parts: vec![],
        };
        let me = match ids {
            None => (exists.then(|| self.name(name)), self.mk(ExprKind::Int(1))),
            Some(ids) => {
                let copy = self.new_name("me");
                let term = self.name(&copy.name);
                if exists {
                    path.parts.push(Part::Some(copy, self.name(name)));
                    let id = self.field(term.clone(), "id");
                    (Some(term), id)
                } else {
                    path.parts.push(Part::Some(copy, ids));
                    (None, term)
                }
            }
        };
        path.env.me = Some(me);
        Ok(path)
    }

    /// The conditions under which an action explains a step, one for each
    /// path through it.
    fn action(&mut self, a: &ActionDecl, mut path: Path) -> Res<Vec<Expr>> {
        for p in &a.params {
            let domain = self.values(&p.ty)?;
            self.choose(&mut path, &p.name.name, domain);
        }
        let paths = self.block(&a.body, vec![path])?;
        let condition = |path: Path| {
            let last = self.becomes(&path.env);
            self.holds(path.parts, last)
        };
        Ok(paths.into_iter().map(condition).collect())
    }

    /// The parts of a path hold, and then `last` does.
    fn holds(&self, parts: Vec<Part>, last: Expr) -> Expr {
        parts.into_iter().rev().fold(last, |rest, part| match part {
            Part::Holds(e) => self.binary(BinaryOp::And, e, rest),
            Part::Some(name, domain) => self.over(QuantKind::Some, name, domain, rest),
        })
    }

    fn choose(&mut self, path: &mut Path, name: &str, domain: Expr) {
        let new = self.new_name(name);
        path.env.locals.push((name.into(), self.name(&new.name)));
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
                let value = self.expr(value, &path.env)?;
                match names.as_slice() {
                    [name] => path.env.locals.push((name.name.clone(), value)),
                    names => {
                        for (name, i) in names.iter().zip(0..) {
                            let part = self.index(value.clone(), self.mk(ExprKind::Int(i)));
                            path.env.locals.push((name.name.clone(), part));
                        }
                    }
                }
            }
            StmtKind::Pick { name, domain, .. } => {
                let domain = self.expr(domain, &path.env)?;
                self.choose(&mut path, &name.name, domain);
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
                    self.pattern(&case.pattern, value.clone(), &mut yes)?;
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
                let value = self.expr(value, &path.env)?;
                self.assign(target, *op, value, &mut path)?;
            }
            _ => return self.unsupported(s.span, "this statement"),
        }
        Ok(vec![path])
    }

    fn pattern(&mut self, pattern: &Expr, value: Expr, path: &mut Path) -> Res<()> {
        let (name, args) = match &pattern.kind {
            ExprKind::Name(n) if !self.names.contains(&n.name) => {
                path.env.locals.push((n.name.clone(), value));
                return Ok(());
            }
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(n) => (n, args),
                _ => return self.unsupported(pattern.span, "this pattern"),
            },
            _ => {
                let wanted = self.expr(pattern, &path.env)?;
                path.parts.push(Part::Holds(self.eq(value, wanted)));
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
            let domain = self.values(&f.ty)?;
            path.parts.push(Part::Some(new, domain));
        }
        let whole = self.known(name, pattern.span)?;
        let ExprKind::Name(whole) = whole.kind else {
            return self.unsupported(pattern.span, "this pattern");
        };
        let whole = self.call(&whole.name, fields.clone());
        path.parts.push(Part::Holds(self.eq(value, whole)));
        for (i, arg) in args.iter().enumerate() {
            let at = match &arg.name {
                Some(n) => variant.fields.iter().position(|f| f.name.name == n.name),
                None => Some(i),
            };
            let Some(field) = at.and_then(|at| fields.get(at)) else {
                return self.unsupported(pattern.span, "this pattern");
            };
            self.pattern(&arg.value, field.clone(), path)?;
        }
        Ok(())
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: Expr, path: &mut Path) -> Res<()> {
        // From the variable to the part that changes.
        let mut places = vec![];
        let mut root = target;
        while let ExprKind::Index { base, .. } | ExprKind::Field { base, .. } = &root.kind {
            places.push(root);
            root = base;
        }
        places.reverse();
        let ExprKind::Name(name) = &root.kind else {
            return self.unsupported(target.span, "an assignment to this");
        };
        let var = self.vars.iter().find(|(v, _)| v.name.name == name.name);
        let Some((var, _)) = var.cloned() else {
            return self.unsupported(target.span, "an assignment to this");
        };
        let old = path.env.vars[&name.name].clone();
        let new = self.change(old, &var.ty, &places, op, value, path)?;
        path.env.vars.insert(name.name.clone(), new);
        Ok(())
    }

    /// A value after a change to one part of it.
    fn change(
        &mut self,
        old: Expr,
        ty: &TypeExpr,
        places: &[&Expr],
        op: AssignOp,
        value: Expr,
        path: &mut Path,
    ) -> Res<Expr> {
        let Some((place, rest)) = places.split_first() else {
            let new = match op {
                AssignOp::Set => value,
                AssignOp::Add => self.binary(BinaryOp::Add, old, value),
                AssignOp::Sub => self.binary(BinaryOp::Sub, old, value),
            };
            // A step of the simpler model keeps to its types.
            if let Some(fits) = self.fits(ty, new.clone())? {
                path.parts.push(Part::Holds(fits));
            }
            return Ok(new);
        };
        let (ty, def) = self.resolve(ty);
        match (&place.kind, &ty.kind, def) {
            (ExprKind::Index { index, .. }, TypeKind::Map { key, value: of }, _) => {
                let at = self.expr(index, &path.env)?;
                let keys = self.values(key)?;
                path.parts.push(Part::Holds(self.binary(
                    BinaryOp::In,
                    at.clone(),
                    keys.clone(),
                )));
                let part = self.index(old.clone(), at.clone());
                let new = self.change(part, of, rest, op, value, path)?;
                let k = self.new_name("k");
                let here = self.eq(self.name(&k.name), at);
                let other = self.index(old, self.name(&k.name));
                let each = self.cond(here, new, other);
                Ok(self.over(QuantKind::Map, k, keys, each))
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
            TypeKind::Named(n) if n.name != "int" => self.known(n, ty.span),
            _ => self.unsupported(ty.span, "a choice from this type"),
        }
    }

    /// The condition for a value to be in a type, if there is one to check.
    fn fits(&mut self, ty: &TypeExpr, value: Expr) -> Res<Option<Expr>> {
        let (ty, _) = self.resolve(ty);
        Ok(match &ty.kind {
            TypeKind::Range { .. } => {
                let range = self.values(&ty)?;
                Some(self.binary(BinaryOp::In, value, range))
            }
            TypeKind::Optional(t) => {
                let none = self.eq(value.clone(), self.mk(ExprKind::None));
                let fits = self.fits(t, value)?;
                fits.map(|fits| self.binary(BinaryOp::Or, none, fits))
            }
            TypeKind::Set(t) => {
                let x = self.new_name("x");
                let fits = self.fits(t, self.name(&x.name))?;
                fits.map(|fits| self.over(QuantKind::All, x, value, fits))
            }
            TypeKind::Map { key, value: t } => {
                // Its keys are all the values of the key type.
                let keys = self.values(key)?;
                let k = self.new_name("k");
                let at = self.name(&k.name);
                let known = self.binary(BinaryOp::In, at.clone(), keys.clone());
                let fits = self.fits(t, self.index(value.clone(), at))?;
                let known = self.all_of([known].into_iter().chain(fits).collect());
                let known = self.over(QuantKind::All, k, value.clone(), known);
                let k = self.new_name("k");
                let has = self.binary(BinaryOp::In, self.name(&k.name), value);
                let has = self.over(QuantKind::All, k, keys, has);
                Some(self.binary(BinaryOp::And, known, has))
            }
            TypeKind::List { elem, max } => {
                let max = self.expr(max, &Env::default())?;
                let len = self.call("len", vec![value.clone()]);
                let len = self.binary(BinaryOp::Le, len, max);
                let x = self.new_name("x");
                let fits = self.fits(elem, self.name(&x.name))?;
                let items = fits.map(|fits| self.over(QuantKind::All, x, value, fits));
                Some(self.all_of([len].into_iter().chain(items).collect()))
            }
            TypeKind::Tuple(ts) => {
                let mut parts = vec![];
                for (i, t) in (0..).zip(ts) {
                    let part = self.index(value.clone(), self.mk(ExprKind::Int(i)));
                    parts.extend(self.fits(t, part)?);
                }
                (!parts.is_empty()).then(|| self.all_of(parts))
            }
            TypeKind::Named(_) => None,
        })
    }

    // ---- Expressions ----

    /// A constant, or a name that both models must declare.
    fn known(&mut self, name: &Ident, span: Span) -> Res<Expr> {
        if let Some(meaning) = self.given.get(&name.name) {
            return Ok(meaning.clone());
        }
        if self.declared.contains(&name.name) {
            return Ok(self.name(&name.name));
        }
        if let Some(value) = self.consts.get(&name.name).cloned() {
            return self.expr(&value, &Env::default());
        }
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
    fn bind(&mut self, names: &[Ident], env: &Env) -> (Vec<Ident>, Env) {
        let mut inner = env.clone();
        let mut new = vec![];
        for n in names {
            let name = self.new_name(&n.name);
            inner.locals.push((n.name.clone(), self.name(&name.name)));
            new.push(name);
        }
        (new, inner)
    }

    /// An expression of the simpler model, said about the detailed one.
    fn expr(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        let kind = match &e.kind {
            ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::None | ExprKind::Str(_) => {
                e.kind.clone()
            }
            ExprKind::EmptyBraces => ExprKind::EmptyBraces,
            ExprKind::Name(n) => return self.meaning(n, env),
            ExprKind::Field { base, field } => {
                if matches!(&base.kind, ExprKind::Name(n) if n.name == "me") {
                    if let (Some((_, id)), "id") = (&env.me, field.name.as_str()) {
                        return Ok(id.clone());
                    }
                }
                ExprKind::Field {
                    base: self.boxed(base, env)?,
                    field: self.ident(&field.name),
                }
            }
            ExprKind::Index { base, index } => ExprKind::Index {
                base: self.boxed(base, env)?,
                index: self.boxed(index, env)?,
            },
            ExprKind::Call { callee, args } => return self.apply(e, callee, args, env),
            ExprKind::Record { name, fields } => {
                self.known(name, e.span)?;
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
                let before = self.state(|s, meaning| s.unary(UnaryOp::Was, meaning));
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
                let (lhs, rhs) = (self.expr(lhs, env)?, self.expr(rhs, env)?);
                return Ok(self.binary(*op, lhs, rhs));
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
            ExprKind::Set(es) => ExprKind::Set(self.exprs(es, env)?),
            ExprKind::MapLit(pairs) => {
                let mut new = vec![];
                for (k, v) in pairs {
                    new.push((self.expr(k, env)?, self.expr(v, env)?));
                }
                ExprKind::MapLit(new)
            }
            ExprKind::Comprehension {
                kind,
                element,
                value,
                names,
                domain,
                filter,
            } => {
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, env);
                let mut inside = |e: &Option<Box<Expr>>| {
                    let e = e.as_ref().map(|e| self.boxed(e, &inner));
                    e.transpose()
                };
                let (value, filter) = (inside(value)?, inside(filter)?);
                ExprKind::Comprehension {
                    kind: *kind,
                    element: self.boxed(element, &inner)?,
                    value,
                    names,
                    domain,
                    filter,
                }
            }
            ExprKind::Quantifier {
                kind,
                names,
                domain,
                filter,
                body,
            } if *kind != QuantKind::ForEach => {
                let domain = self.boxed(domain, env)?;
                let (names, inner) = self.bind(names, env);
                let filter = filter.as_ref().map(|e| self.boxed(e, &inner));
                ExprKind::Quantifier {
                    kind: *kind,
                    names,
                    domain,
                    filter: filter.transpose()?,
                    body: self.boxed(body, &inner)?,
                }
            }
            ExprKind::Fold {
                result,
                first,
                names,
                domain,
                filter,
                body,
            } => {
                let first = self.boxed(first, env)?;
                let domain = self.boxed(domain, env)?;
                let (mut result, inner) = self.bind(std::slice::from_ref(result), env);
                let (names, inner) = self.bind(names, &inner);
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
        if let Some((_, value)) = env.locals.iter().rev().find(|(l, _)| l == name) {
            return Ok(value.clone());
        }
        if let Some(value) = env.vars.get(name) {
            return Ok(value.clone());
        }
        if let ("me", Some((me, _))) = (name, &env.me) {
            return match me {
                Some(me) => Ok(me.clone()),
                None => self.unsupported(n.span, "`me` for an actor that this model lacks"),
            };
        }
        match self.defs.get(name).cloned() {
            Some(d) => self.inline(&d, vec![], n.span, env),
            None if name == "bool" => Ok(self.name(name)),
            None if self.names.contains(name) => self.known(n, n.span),
            None => self.undeclared(n),
        }
    }

    fn undeclared(&self, n: &Ident) -> Res<Expr> {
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
        if let Some(d) = self.defs.get(&f.name).cloned() {
            return self.inline(&d, new, e.span, env);
        }
        // A function of the language stays as it is.
        match (
            self.names.contains(&f.name),
            self.declared.contains(&f.name),
        ) {
            (true, _) => drop(self.known(f, f.span)?),
            (false, true) => return self.undeclared(f),
            _ => {}
        }
        Ok(self.mk(ExprKind::Call {
            callee: Box::new(self.name(&f.name)),
            args: new,
        }))
    }

    /// The body of a `def` with values for its parameters.
    fn inline(&mut self, d: &DefDecl, args: Vec<Arg>, span: Span, env: &Env) -> Res<Expr> {
        if self.depth == MOST_CALLS {
            return self.unsupported(span, "a `def` that uses itself");
        }
        let mut inner = env.clone();
        inner.locals.clear();
        if args.len() != d.params.len() {
            let what = format!("the wrong number of values for `{}`", d.name.name);
            return self.stop(span, &what);
        }
        for (arg, p) in args.into_iter().zip(&d.params) {
            let name = arg.name.map_or(p.name.name.clone(), |n| n.name);
            inner.locals.push((name, arg.value));
        }
        self.depth += 1;
        let body = self.expr(&d.body, &inner);
        self.depth -= 1;
        body
    }
}
