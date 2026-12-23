//! What a meaning may use. A meaning says what one state of the detailed model
//! looks like, so it cannot look at the step before. What the simpler model
//! takes as fixed, such as a constant, must be fixed in the detailed model too.

use super::{names_inside, type_names, MOST_CALLS};
use crate::ast::*;
use std::collections::{BTreeMap, BTreeSet};

/// What an expression must not use.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Not {
    /// The step before, or steps that can come.
    Steps,
    /// Anything that can change, which includes steps.
    Change,
}

/// The names of the detailed model that matter for [`Not`].
#[derive(Default)]
pub(super) struct Detailed {
    vars: BTreeSet<String>,
    /// The variables and timers of actors.
    fields: BTreeSet<String>,
    defs: BTreeMap<String, DefDecl>,
    /// Also the names that stand for another type.
    consts: BTreeMap<String, Expr>,
    types: BTreeMap<String, TypeDef>,
    /// The actors, and whether they have just one copy.
    actors: BTreeMap<String, bool>,
    /// What the copies of `actor A in S` belong to.
    members: BTreeMap<String, Expr>,
}

/// A name that an expression binds, and whether it has nothing to do with
/// copies of actors.
type Bound = (String, bool);

/// What the copies of an actor are in the detailed model.
#[derive(Clone, PartialEq)]
pub(super) enum From {
    /// Numbers or other values, which are their own ids.
    Values,
    /// Copies of an actor: one, or a set.
    Actor { name: String, one: bool },
    /// They have to do with this actor.
    Unclear(String),
}

/// What the members of a set are.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Number,
    Name,
    /// Copies of this actor.
    Copy(String),
    Tuple(Vec<Kind>),
    /// Something else, as text.
    Other(String),
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Kind::Number => write!(f, "numbers"),
            Kind::Name => write!(f, "names"),
            Kind::Copy(actor) => write!(f, "copies of `{actor}`"),
            Kind::Tuple(_) => write!(f, "tuples"),
            Kind::Other(set) => write!(f, "members of {set}"),
        }
    }
}

impl Detailed {
    pub fn new(model: &Model) -> Detailed {
        let mut all = Detailed::default();
        for item in &model.items {
            match &item.kind {
                ItemKind::Var(v) => drop(all.vars.insert(v.name.name.clone())),
                ItemKind::Def(d) => drop(all.defs.insert(d.name.name.clone(), d.clone())),
                ItemKind::Const { name, value } => {
                    all.consts.insert(name.name.clone(), value.clone());
                }
                ItemKind::Type { name, def } => {
                    if let TypeDef::Alias(TypeExpr {
                        kind: TypeKind::Named(of),
                        span,
                    }) = def
                    {
                        let of = Expr::new(ExprKind::Name(of.clone()), *span);
                        all.consts.insert(name.name.clone(), of);
                    }
                    all.types.insert(name.name.clone(), def.clone());
                }
                ItemKind::Actor(a) => {
                    let single = a.multiplicity == Multiplicity::Single;
                    all.actors.insert(a.name.name.clone(), single);
                    if let Multiplicity::In(e) = &a.multiplicity {
                        all.members.insert(a.name.name.clone(), e.clone());
                    }
                    all.fields.extend(a.items.iter().filter_map(|i| match i {
                        ActorItem::Var(v) => Some(v.name.name.clone()),
                        ActorItem::Timer { name, .. } => Some(name.name.clone()),
                        _ => None,
                    }));
                }
                _ => {}
            }
        }
        all
    }

    /// What `e` is as the meaning of an actor.
    pub fn copies(&self, e: &Expr) -> From {
        self.from(e, 0)
    }

    /// An actor that `e` has to do with.
    pub fn about(&self, e: &Expr) -> Option<String> {
        self.actor(e, &mut BTreeSet::new())
    }

    /// What the ids of the copies of an actor are.
    pub fn ids(&self, actor: &str) -> Kind {
        let members = self.members.get(actor);
        members.map_or(Kind::Number, |e| self.kind(e))
    }

    /// What the members of a set are.
    pub fn kind(&self, set: &Expr) -> Kind {
        let found = self.kind_of(set, &[], &mut BTreeMap::new());
        found.unwrap_or_else(|| {
            let name = Ident {
                name: "S".into(),
                span: set.span,
            };
            let value = set.clone();
            let item = Item {
                kind: ItemKind::Const { name, value },
                span: set.span,
            };
            Kind::Other(crate::outline(&Model {
                items: vec![item],
                ..Model::default()
            }))
        })
    }

    /// The kind of a value, or of the members of a set, if it is plain to see.
    /// `seen` has those of the names that were looked at before.
    fn kind_of(
        &self,
        e: &Expr,
        bound: &[(String, Kind)],
        seen: &mut BTreeMap<String, Option<Kind>>,
    ) -> Option<Kind> {
        match &e.kind {
            ExprKind::Name(n) => {
                let known = bound.iter().rev().find(|(name, _)| *name == n.name);
                match known {
                    Some((_, kind)) => Some(kind.clone()),
                    None => self.kind_of_name(&n.name, seen),
                }
            }
            ExprKind::Int(_)
            | ExprKind::Unary {
                op: UnaryOp::Neg, ..
            }
            | ExprKind::Binary {
                op: BinaryOp::Range | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod,
                ..
            } => Some(Kind::Number),
            ExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Union | BinaryOp::Intersect,
                lhs: a,
                rhs: b,
            }
            | ExprKind::Cond {
                then: a,
                otherwise: b,
                ..
            } => {
                let first = self.kind_of(a, bound, seen);
                first.or_else(|| self.kind_of(b, bound, seen))
            }
            ExprKind::Set(es) | ExprKind::List(es) => {
                es.iter().find_map(|e| self.kind_of(e, bound, seen))
            }
            ExprKind::Tuple(es) => {
                let parts = es.iter().map(|e| self.kind_of(e, bound, seen));
                tuple(parts.collect())
            }
            ExprKind::Index { base, .. } => match self.kind_of(base, bound, seen) {
                Some(Kind::Tuple(_)) => None,
                kind => kind,
            },
            ExprKind::Comprehension {
                element,
                names,
                domain,
                ..
            } => {
                let one = self.kind_of(domain, bound, seen)?;
                let kinds = match one {
                    Kind::Tuple(kinds) if names.len() > 1 => kinds,
                    one => vec![one; names.len()],
                };
                let new = names.iter().map(|n| n.name.clone()).zip(kinds);
                let inner: Vec<_> = bound.iter().cloned().chain(new).collect();
                self.kind_of(element, &inner, seen)
            }
            _ => None,
        }
    }

    fn kind_of_name(&self, name: &str, seen: &mut BTreeMap<String, Option<Kind>>) -> Option<Kind> {
        if self.actors.contains_key(name) {
            return Some(Kind::Copy(name.into()));
        }
        if let Some(e) = self.stands_for(name, 0) {
            if let Some(kind) = seen.get(name) {
                return kind.clone();
            }
            seen.insert(name.into(), None);
            let kind = self.kind_of(e, &[], seen);
            seen.insert(name.into(), kind.clone());
            return kind;
        }
        match self.types.get(name) {
            Some(TypeDef::Union(_)) => Some(Kind::Name),
            Some(TypeDef::Alias(t)) => self.kind_of_type(t, seen),
            Some(TypeDef::Record(_)) => None,
            None => (!self.vars.contains(name) && name != "bool").then_some(Kind::Name),
        }
    }

    fn kind_of_type(
        &self,
        t: &TypeExpr,
        seen: &mut BTreeMap<String, Option<Kind>>,
    ) -> Option<Kind> {
        match &t.kind {
            TypeKind::Range { .. } => Some(Kind::Number),
            TypeKind::Named(n) => self.kind_of_name(&n.name, seen),
            TypeKind::Tuple(ts) => {
                let parts = ts.iter().map(|t| self.kind_of_type(t, seen));
                tuple(parts.collect())
            }
            _ => None,
        }
    }

    fn from(&self, e: &Expr, depth: usize) -> From {
        let all = match &e.kind {
            ExprKind::Name(n) => {
                if let Some(&one) = self.actors.get(&n.name) {
                    let name = n.name.clone();
                    return From::Actor { name, one };
                }
                match self.stands_for(&n.name, depth) {
                    Some(e) => return self.from(e, depth + 1),
                    None => None,
                }
            }
            ExprKind::Index { base, .. } => match self.from(base, depth) {
                From::Actor { name, one: false } => Some(From::Actor { name, one: true }),
                _ => None,
            },
            ExprKind::Set(es) => {
                let mut all = es.iter().map(|e| self.from(e, depth));
                let first = all.next();
                match first {
                    Some(From::Actor { name, one: true }) => {
                        let one = From::Actor { name, one: true };
                        let same = all.all(|e| e == one);
                        same.then_some(one).map(|one| match one {
                            From::Actor { name, .. } => From::Actor { name, one: false },
                            other => other,
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        all.unwrap_or_else(|| match self.about(e) {
            Some(name) => From::Unclear(name),
            None => From::Values,
        })
    }

    /// What a definition or constant stands for.
    fn stands_for(&self, name: &str, depth: usize) -> Option<&Expr> {
        let def = self.defs.get(name).map(|d| &d.body);
        let e = def.or_else(|| self.consts.get(name));
        e.filter(|_| depth != MOST_CALLS)
    }

    /// Whether `e` has nothing to do with a copy of an actor. Then its fields
    /// are those of a record.
    fn plain(&self, e: &Expr, hidden: &[Bound]) -> bool {
        self.about(e).is_none() && settled(e, hidden)
    }

    /// An actor that a name has to do with: its own, or one whose copies are in
    /// the values of a type or constant. `seen` has the names that were looked
    /// at before.
    fn actor_in(&self, name: &str, seen: &mut BTreeSet<String>) -> Option<String> {
        if self.actors.contains_key(name) {
            return Some(name.into());
        }
        if !seen.insert(name.into()) {
            return None;
        }
        if let Some(e) = self.stands_for(name, 0) {
            return self.actor(e, seen);
        }
        let names = names_inside(self.types.get(name)?);
        names.into_iter().find_map(|n| self.actor_in(n, seen))
    }

    /// The names that the inside of an expression sees.
    fn inner(
        &self,
        e: &Expr,
        outside: &[&Expr],
        names: Vec<String>,
        hidden: &[Bound],
    ) -> Vec<Bound> {
        // The result of a fold becomes what its body gives.
        let plain = match e.kind {
            ExprKind::Fold { .. } => self.plain(e, hidden),
            _ => outside.iter().all(|e| self.plain(e, hidden)),
        };
        let new = names.into_iter().map(|n| (n, plain));
        hidden.iter().cloned().chain(new).collect()
    }

    fn actor(&self, e: &Expr, seen: &mut BTreeSet<String>) -> Option<String> {
        if let ExprKind::Name(n) = &e.kind {
            return self.actor_in(&n.name, seen);
        }
        let (outside, _, inside) = parts(e);
        let mut parts = outside.into_iter().chain(inside);
        parts.find_map(|e| self.actor(e, seen))
    }

    /// The first thing in `e` that it must not use.
    pub fn finds(&self, e: &Expr, not: Not) -> Option<String> {
        self.find(e, &[], not, &mut BTreeSet::new())
    }

    fn name(&self, name: &str, not: Not, seen: &mut BTreeSet<String>) -> Option<String> {
        if not == Not::Change && self.vars.contains(name) {
            return Some(format!("`{name}`"));
        }
        let def = self.defs.get(name).filter(|_| seen.insert(name.into()))?;
        // One whose type has no actor has nothing to do with copies.
        let has = |n: &str| self.actor_in(n, &mut BTreeSet::new()).is_some();
        let plain = |p: &Param| !type_names(&p.ty).into_iter().any(has);
        let param = |p: &Param| (p.name.name.clone(), plain(p));
        let params: Vec<_> = def.params.iter().map(param).collect();
        self.find(&def.body, &params, not, seen)
    }

    fn find(
        &self,
        e: &Expr,
        hidden: &[Bound],
        not: Not,
        seen: &mut BTreeSet<String>,
    ) -> Option<String> {
        let own = match &e.kind {
            ExprKind::Unary { op, .. } => match op {
                UnaryOp::Was => Some("`was`".to_owned()),
                UnaryOp::Enabled => Some("`enabled`".to_owned()),
                _ => None,
            },
            ExprKind::LastStep(_) => Some("`last step is`".to_owned()),
            ExprKind::Name(n) if hidden.iter().all(|(h, _)| *h != n.name) => {
                self.name(&n.name, not, seen)
            }
            _ if not == Not::Steps => None,
            ExprKind::Field { base, field }
                if self.fields.contains(&field.name) && !self.plain(base, hidden) =>
            {
                Some(format!("`{}`", field.name))
            }
            ExprKind::IsAt { .. } | ExprKind::IsDone(_) | ExprKind::Expired(_) => {
                Some("the step of an actor".to_owned())
            }
            _ => None,
        };
        let (outside, names, inside) = parts(e);
        let inner = self.inner(e, &outside, names, hidden);
        let mut found = own;
        for (parts, hidden) in [(outside, hidden), (inside, &inner)] {
            for part in parts {
                found = found.or_else(|| self.find(part, hidden, not, seen));
            }
        }
        found
    }
}

/// The kind of tuples with these parts. Those with tuples inside are not clear.
fn tuple(parts: Option<Vec<Kind>>) -> Option<Kind> {
    let flat = |parts: &Vec<Kind>| !parts.iter().any(|k| matches!(k, Kind::Tuple(_)));
    parts.filter(flat).map(Kind::Tuple)
}

/// Whether each name from outside that `e` uses has nothing to do with copies.
fn settled(e: &Expr, hidden: &[Bound]) -> bool {
    if let ExprKind::Name(n) = &e.kind {
        let bound = hidden.iter().rev().find(|(h, _)| *h == n.name);
        return bound.is_none_or(|(_, plain)| *plain);
    }
    let (outside, names, inside) = parts(e);
    let new = names.into_iter().map(|n| (n, true));
    let inner: Vec<_> = hidden.iter().cloned().chain(new).collect();
    outside.iter().all(|e| settled(e, hidden)) && inside.iter().all(|e| settled(e, &inner))
}

/// How many more parts than those of `e` there may be, if it has not too many.
pub(super) fn room(e: &Expr, most: usize) -> Option<usize> {
    let (outside, _, inside) = parts(e);
    let mut parts = outside.into_iter().chain(inside);
    parts.try_fold(most.checked_sub(1)?, |left, part| room(part, left))
}

/// The parts of an expression: those that see the same names as the whole,
/// the names that it binds, and the parts that see these.
fn parts(e: &Expr) -> (Vec<&Expr>, Vec<String>, Vec<&Expr>) {
    let own = |names: &[Ident]| names.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
    match &e.kind {
        ExprKind::Int(_)
        | ExprKind::Bool(_)
        | ExprKind::None
        | ExprKind::Str(_)
        | ExprKind::Name(_)
        | ExprKind::EmptyBraces => (vec![], vec![], vec![]),
        ExprKind::Field { base: e, .. }
        | ExprKind::Unary { operand: e, .. }
        | ExprKind::IsAt { subject: e, .. }
        | ExprKind::IsDone(e)
        | ExprKind::Expired(e)
        | ExprKind::LastStep(e) => (vec![e], vec![], vec![]),
        ExprKind::Index { base: a, index: b }
        | ExprKind::Binary { lhs: a, rhs: b, .. }
        | ExprKind::Seq { lhs: a, rhs: b, .. }
        | ExprKind::Message {
            subject: a,
            message: b,
            ..
        } => (vec![a, b], vec![], vec![]),
        ExprKind::Call { callee, args } => {
            let args = args.iter().map(|a| &a.value);
            let all = std::iter::once(&**callee).chain(args);
            (all.collect(), vec![], vec![])
        }
        ExprKind::Record { fields, .. } => {
            (fields.iter().map(|(_, e)| e).collect(), vec![], vec![])
        }
        ExprKind::Cond {
            then,
            cond,
            otherwise,
        } => (vec![then, cond, otherwise], vec![], vec![]),
        ExprKind::Tuple(es) | ExprKind::List(es) | ExprKind::Set(es) => {
            (es.iter().collect(), vec![], vec![])
        }
        ExprKind::MapLit(pairs) => {
            let all = pairs.iter().flat_map(|(k, v)| [k, v]);
            (all.collect(), vec![], vec![])
        }
        ExprKind::Comprehension {
            element,
            value,
            names,
            domain,
            filter,
            ..
        } => {
            let inside = [Some(element), value.as_ref(), filter.as_ref()];
            let inside = inside.into_iter().flatten().map(|e| &**e);
            (vec![domain], own(names), inside.collect())
        }
        ExprKind::Quantifier {
            names,
            domain,
            filter,
            body,
            ..
        } => {
            let inside = [Some(body), filter.as_ref()];
            let inside = inside.into_iter().flatten().map(|e| &**e);
            (vec![domain], own(names), inside.collect())
        }
        ExprKind::Fold {
            result,
            first,
            names,
            domain,
            filter,
            body,
        } => {
            let inside = [Some(body), filter.as_ref()];
            let inside = inside.into_iter().flatten().map(|e| &**e);
            let mut own = own(names);
            own.push(result.name.clone());
            (vec![first, domain], own, inside.collect())
        }
    }
}
