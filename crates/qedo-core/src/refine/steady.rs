//! What a meaning may use. A meaning says what one state of the detailed model
//! looks like, so it cannot look at the step before. What the simpler model
//! takes as fixed, such as a constant, must be fixed in the detailed model too.

use super::{names_inside, type_names};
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

/// Names that stand for others more deeply than this stand for themselves.
const MOST_CALLS: usize = 50;

/// Kinds that take more text than this are not looked at.
const MOST_TEXT: usize = 1000;

/// The names of the detailed model that matter for [`Not`].
#[derive(Default)]
pub(super) struct Detailed {
    vars: BTreeMap<String, TypeExpr>,
    /// The variables and timers of actors.
    fields: BTreeSet<String>,
    /// The types of the variables, by actor and name.
    field_types: BTreeMap<(String, String), TypeExpr>,
    /// The definitions of actors, by actor and name.
    own_defs: BTreeMap<(String, String), DefDecl>,
    defs: BTreeMap<String, DefDecl>,
    /// Also the names that stand for another type.
    consts: BTreeMap<String, Expr>,
    types: BTreeMap<String, TypeDef>,
    /// The actors, and whether they have just one copy.
    actors: BTreeMap<String, bool>,
    /// What the copies of `actor A in S` belong to.
    pub members: BTreeMap<String, Expr>,
    /// The values that `check` tries for a constant.
    tried: Vec<(String, Expr)>,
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

/// What sort of value something is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    /// `none`, `{}` and what an empty list holds, which fit any kind.
    Any,
    Bool,
    Number,
    Name,
    /// A copy of this actor.
    Copy(String),
    /// A record of this type.
    Record(String),
    Tuple(Vec<Kind>),
    Set(Box<Kind>),
    List(Box<Kind>),
    Map(Box<(Kind, Kind)>),
    /// One of several kinds. These are the ones that are plain to see.
    Mixed(BTreeSet<Kind>),
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Kind::Any => write!(f, "any values"),
            Kind::Bool => write!(f, "truth values"),
            Kind::Number => write!(f, "numbers"),
            Kind::Name => write!(f, "names"),
            Kind::Copy(actor) => write!(f, "copies of `{actor}`"),
            Kind::Record(name) => write!(f, "`{name}` records"),
            Kind::Tuple(parts) => {
                let parts: Vec<_> = parts.iter().map(Kind::to_string).collect();
                write!(f, "tuples ({})", parts.join(", "))
            }
            Kind::Set(one) => write!(f, "sets of {one}"),
            Kind::List(one) => write!(f, "lists of {one}"),
            Kind::Map(both) => write!(f, "maps from {} to {}", both.0, both.1),
            Kind::Mixed(_) => write!(f, "several kinds of values"),
        }
    }
}

impl Kind {
    /// What a collection goes through.
    pub fn inside(self) -> Option<Kind> {
        match self {
            Kind::Set(one) | Kind::List(one) => Some(*one),
            Kind::Map(both) => Some(both.0),
            Kind::Any => Some(Kind::Any),
            _ => None,
        }
    }

    fn set(self) -> Kind {
        Kind::Set(Box::new(self))
    }

    /// Whether values of both kinds can be equal.
    pub fn fits(&self, other: &Kind) -> bool {
        match (self, other) {
            (Kind::Any, _) | (_, Kind::Any) => true,
            (Kind::Set(a), Kind::Set(b)) | (Kind::List(a), Kind::List(b)) => a.fits(b),
            (Kind::Map(a), Kind::Map(b)) => a.0.fits(&b.0) && a.1.fits(&b.1),
            (Kind::Tuple(a), Kind::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.fits(b))
            }
            (Kind::Mixed(_), Kind::Mixed(_)) => true,
            (a, b) => a == b,
        }
    }

    /// Whether it is one of several kinds, and none of them is plain to see.
    pub fn unknown(&self) -> bool {
        matches!(self, Kind::Mixed(all) if all.is_empty())
    }

    /// Whether a value of it may have other values in it. This leaves out the
    /// fields of records and variants.
    pub fn holds_others(&self) -> bool {
        let has = |k: &Kind| matches!(k, Kind::Tuple(_)) || k.clone().inside().is_some();
        *self != Kind::Any && self.clone().parts().iter().any(has)
    }

    /// Whether each value of the other kind is of this one.
    pub fn takes(&self, other: &Kind) -> bool {
        match (self, other) {
            (_, Kind::Any) => true,
            (_, Kind::Mixed(all)) => !all.is_empty() && all.iter().all(|one| self.takes(one)),
            (Kind::Mixed(all), one) => all.iter().any(|kind| kind.takes(one)),
            (Kind::Set(a), Kind::Set(b)) | (Kind::List(a), Kind::List(b)) => a.takes(b),
            (Kind::Map(a), Kind::Map(b)) => a.0.takes(&b.0) && a.1.takes(&b.1),
            (Kind::Tuple(a), Kind::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.takes(b))
            }
            (a, b) => a == b,
        }
    }

    /// The same with other kinds for the copies of actors.
    pub fn copies(self, of: &dyn Fn(&str) -> Option<Kind>) -> Option<Kind> {
        let inner = |k: Box<Kind>| k.copies(of).map(Box::new);
        Some(match self {
            Kind::Copy(actor) => of(&actor)?,
            Kind::Tuple(parts) => {
                let parts = parts.into_iter().map(|k| k.copies(of));
                Kind::Tuple(parts.collect::<Option<_>>()?)
            }
            Kind::Set(one) => Kind::Set(inner(one)?),
            Kind::List(one) => Kind::List(inner(one)?),
            Kind::Map(both) => {
                let (key, value) = *both;
                Kind::Map(Box::new((key.copies(of)?, value.copies(of)?)))
            }
            Kind::Mixed(all) => {
                let all = all.into_iter().map(|k| k.copies(of));
                Kind::Mixed(all.collect::<Option<_>>()?)
            }
            other => other,
        })
    }

    /// The kind of the values of both kinds.
    fn join(self, other: Kind) -> Kind {
        let both = |a: Box<Kind>, b: Box<Kind>| Box::new(a.join(*b));
        match (self, other) {
            (Kind::Any, one) | (one, Kind::Any) => one,
            (a, b) if a == b => a,
            (Kind::Set(a), Kind::Set(b)) => Kind::Set(both(a, b)),
            (Kind::List(a), Kind::List(b)) => Kind::List(both(a, b)),
            (Kind::Map(a), Kind::Map(b)) => Kind::Map(Box::new((a.0.join(b.0), a.1.join(b.1)))),
            (Kind::Tuple(a), Kind::Tuple(b)) if a.len() == b.len() => {
                Kind::Tuple(a.into_iter().zip(b).map(|(a, b)| a.join(b)).collect())
            }
            (a, b) => Kind::Mixed(a.parts().into_iter().chain(b.parts()).collect()),
        }
    }

    /// The kinds that values of a mixed one have.
    pub fn parts(self) -> BTreeSet<Kind> {
        match self {
            Kind::Mixed(all) => all,
            one => BTreeSet::from([one]),
        }
    }

    /// Nothing for a kind that takes much text to say. It can double with each
    /// name that it goes through.
    fn small(self) -> Option<Kind> {
        let long = format!("{self:?}").get(MOST_TEXT..).is_some();
        (!long).then_some(self)
    }
}

/// The kind of all of these, if each is known.
fn common(kinds: impl IntoIterator<Item = Option<Kind>>) -> Option<Kind> {
    let kinds: Option<Vec<_>> = kinds.into_iter().collect();
    Some(kinds?.into_iter().fold(Kind::Any, Kind::join))
}

type Kinds = BTreeMap<String, Option<Kind>>;

impl Detailed {
    pub fn new(model: &Model) -> Detailed {
        let mut all = Detailed::default();
        for item in &model.items {
            match &item.kind {
                ItemKind::Var(v) => drop(all.vars.insert(v.name.name.clone(), v.ty.clone())),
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
                    for item in &a.items {
                        let key = |name: &Ident| (a.name.name.clone(), name.name.clone());
                        match item {
                            ActorItem::Var(v) => {
                                all.field_types.insert(key(&v.name), v.ty.clone());
                            }
                            ActorItem::Def(d) => {
                                all.own_defs.insert(key(&d.name), d.clone());
                            }
                            _ => {}
                        }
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

    /// The same for a model that is checked, where a constant can have each of
    /// the values that `check` tries.
    pub fn checked(model: &Model) -> Detailed {
        let mut all = Detailed::new(model);
        let checks = model.items.iter().flat_map(|item| match &item.kind {
            ItemKind::Check(items) => items.as_slice(),
            _ => &[],
        });
        for item in checks {
            let CheckItem::Sweep { name, domain, span } = item else {
                continue;
            };
            let Some(value) = all.consts.get_mut(&name.name) else {
                continue;
            };
            let values = match &domain.kind {
                ExprKind::Set(es) => es.as_slice(),
                _ => &[],
            };
            let tried = values.iter().map(|e| (name.name.clone(), e.clone()));
            all.tried
                .extend(tried.chain([(name.name.clone(), value.clone())]));
            let part = |kind| Box::new(Expr::new(kind, *span));
            let other = part(ExprKind::Quantifier {
                kind: QuantKind::Choose,
                names: vec![],
                domain: Box::new(domain.clone()),
                filter: None,
                body: part(ExprKind::Bool(true)),
            });
            *value = *part(ExprKind::Cond {
                then: Box::new(value.clone()),
                cond: part(ExprKind::Bool(true)),
                otherwise: other,
            });
        }
        all
    }

    /// Whether all values of `e` have this kind. `check` can try `{}` or `none`,
    /// which are of no kind, among others.
    pub fn always(&self, e: &Expr, kind: &Kind) -> bool {
        let named = |name: &str| matches!(&e.kind, ExprKind::Name(n) if n.name == name);
        let mut tried = self.tried.iter().filter(|(name, _)| named(name));
        self.kind(e).as_ref() == Some(kind)
            && tried.all(|(_, e)| self.kind(e).as_ref() == Some(kind))
    }

    /// What `e` is as the meaning of an actor.
    pub fn copies(&self, e: &Expr) -> From {
        self.from(e, 0)
    }

    /// An actor that `e` has to do with.
    pub fn about(&self, e: &Expr) -> Option<String> {
        self.actor(e, &mut BTreeSet::new())
    }

    /// What the copies of `actor A in S` belong to.
    pub fn members(&self, actor: &str) -> Option<&Expr> {
        self.members.get(actor)
    }

    pub fn is_var(&self, name: &str) -> bool {
        self.vars.contains_key(name)
    }

    pub fn constant(&self, name: &str) -> Option<&Expr> {
        self.consts.get(name)
    }

    /// What the ids of the copies of an actor are, if it is plain to see.
    pub fn ids(&self, actor: &str) -> Option<Kind> {
        match self.members.get(actor) {
            Some(e) => self.kind(e)?.inside(),
            None => Some(Kind::Number),
        }
    }

    /// The kind with ids for the copies in it.
    pub fn ids_in(&self, kind: Kind) -> Kind {
        let ids = |actor: &str| self.ids(actor).filter(|_| self.members.contains_key(actor));
        let keep = |actor: &str| ids(actor).or_else(|| Some(Kind::Copy(actor.into())));
        let mut kind = kind;
        // The ids can be copies too, of an actor before this one.
        for _ in 0..=self.members.len() {
            kind = kind.copies(&keep).unwrap_or(Kind::Mixed(BTreeSet::new()));
        }
        kind
    }

    /// Whether `confused` says so for any two values that are at the same place
    /// of a value of one kind and a value of the other.
    pub fn confuses(a: &Kind, b: &Kind, confused: &dyn Fn(&Kind, &Kind) -> bool) -> bool {
        let inner = |a: &Kind, b: &Kind| Detailed::confuses(a, b, confused);
        match (a, b) {
            (Kind::Mixed(all), b) if !all.is_empty() => all.iter().any(|a| inner(a, b)),
            (a, Kind::Mixed(all)) if !all.is_empty() => all.iter().any(|b| inner(a, b)),
            (Kind::Set(a), Kind::Set(b)) | (Kind::List(a), Kind::List(b)) => inner(a, b),
            (Kind::Map(a), Kind::Map(b)) => inner(&a.0, &b.0) || inner(&a.1, &b.1),
            (Kind::Tuple(a), Kind::Tuple(b)) if a.len() == b.len() => {
                a.iter().zip(b).any(|(a, b)| inner(a, b))
            }
            _ => confused(a, b),
        }
    }

    /// Whether a value of one kind can equal one of the other because it is a
    /// copy of `actor A in S`, and that a member of `S`.
    pub fn stands_in(&self, copy: &Kind, other: &Kind) -> bool {
        match copy {
            Kind::Copy(actor) if self.members.contains_key(actor) => {
                // `none` fits any id, but no copy equals it.
                *other != Kind::Any && self.ids(actor).is_some_and(|ids| ids.fits(other))
            }
            _ => false,
        }
    }

    /// The kinds of the names that an actor declares, and of `me`. Only a use
    /// of a definition says what it gives.
    pub fn sees(&self, actor: &str) -> Vec<(String, Option<Kind>)> {
        let own = |(of, _): &&(String, String)| of == actor;
        let vars = self.field_types.iter().filter(|(key, _)| own(key));
        let vars = vars.map(|((_, name), ty)| (name.clone(), self.typed(ty)));
        let defs = self.own_defs.keys().filter(own);
        let defs = defs.map(|(_, name)| (name.clone(), None));
        let me = ("me".to_string(), Some(Kind::Copy(actor.into())));
        vars.chain(defs).chain([me]).collect()
    }

    /// The definition of an actor that a name stands for, and the actor.
    fn own_def(&self, name: &str, bound: &[(String, Option<Kind>)]) -> Option<(&str, &DefDecl)> {
        let me = bound.iter().rposition(|(n, _)| n == "me")?;
        let Some(Kind::Copy(actor)) = &bound[me].1 else {
            return None;
        };
        // What comes after `me` hides it.
        if bound[me..].iter().any(|(n, _)| n == name) {
            return None;
        }
        let mut all = self.own_defs.iter();
        let ((of, _), def) = all.find(|((of, n), _)| of == actor && n == name)?;
        Some((of, def))
    }

    /// What a value is, if it is plain to see.
    pub fn kind(&self, e: &Expr) -> Option<Kind> {
        self.kind_of(e, &[], &mut Kinds::new())
    }

    /// The same where these names are something else.
    pub fn seeing(&self, e: &Expr, names: &[(String, Option<Kind>)]) -> Option<Kind> {
        self.kind_of(e, names, &mut Kinds::new())
    }

    /// The kind of the values of a type.
    pub fn typed(&self, t: &TypeExpr) -> Option<Kind> {
        self.kind_of_type(t, &mut Kinds::new())
    }

    /// Whether values of several kinds are in it, or in the fields of its
    /// records.
    pub fn mixed(&self, kind: &Kind) -> bool {
        self.has_mixed(kind, &mut BTreeSet::new())
    }

    fn has_mixed(&self, kind: &Kind, seen: &mut BTreeSet<String>) -> bool {
        match kind {
            Kind::Record(name) => match self.types.get(name) {
                Some(TypeDef::Record(fs)) if seen.insert(name.clone()) => {
                    let mut kinds = fs.iter().filter_map(|f| self.typed(&f.ty));
                    kinds.any(|kind| self.has_mixed(&kind, seen))
                }
                _ => false,
            },
            Kind::Tuple(parts) => parts.iter().any(|kind| self.has_mixed(kind, seen)),
            Kind::Set(one) | Kind::List(one) => self.has_mixed(one, seen),
            Kind::Map(both) => self.has_mixed(&both.0, seen) || self.has_mixed(&both.1, seen),
            other => matches!(other, Kind::Mixed(_)),
        }
    }

    /// `seen` has those of the names that were looked at before.
    fn kind_of(
        &self,
        e: &Expr,
        bound: &[(String, Option<Kind>)],
        seen: &mut Kinds,
    ) -> Option<Kind> {
        let inner = |names: &[Ident], one: Option<Kind>| {
            let new = names.iter().map(|n| (n.name.clone(), one.clone()));
            bound.iter().cloned().chain(new).collect::<Vec<_>>()
        };
        let kind = match &e.kind {
            ExprKind::Name(n) => {
                let known = bound.iter().rev().find(|(name, _)| *name == n.name);
                match (known, self.own_def(&n.name, bound)) {
                    (_, Some(own)) => self.kind_of_call(Some(own.0), own.1, &[], &[], seen),
                    (Some((_, kind)), _) => kind.clone(),
                    (None, _) => self.kind_of_name(&n.name, seen),
                }?
            }
            ExprKind::None | ExprKind::EmptyBraces => Kind::Any,
            ExprKind::Int(_) => Kind::Number,
            ExprKind::Bool(_)
            | ExprKind::IsAt { .. }
            | ExprKind::IsDone(_)
            | ExprKind::Expired(_)
            | ExprKind::Message { .. }
            | ExprKind::LastStep(_)
            | ExprKind::Seq { .. } => Kind::Bool,
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Neg => Kind::Number,
                UnaryOp::Was => self.kind_of(operand, bound, seen)?,
                _ => Kind::Bool,
            },
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinaryOp::Range => Kind::Number.set(),
                BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => Kind::Number,
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Union | BinaryOp::Intersect => {
                    common([lhs, rhs].map(|e| self.kind_of(e, bound, seen)))?
                }
                _ => Kind::Bool,
            },
            ExprKind::Cond {
                then, otherwise, ..
            } => common([then, otherwise].map(|e| self.kind_of(e, bound, seen)))?,
            ExprKind::Set(es) => common(es.iter().map(|e| self.kind_of(e, bound, seen)))?.set(),
            ExprKind::List(es) => {
                let one = common(es.iter().map(|e| self.kind_of(e, bound, seen)))?;
                Kind::List(Box::new(one))
            }
            ExprKind::MapLit(pairs) => {
                let key = common(pairs.iter().map(|(k, _)| self.kind_of(k, bound, seen)))?;
                let value = common(pairs.iter().map(|(_, v)| self.kind_of(v, bound, seen)))?;
                Kind::Map(Box::new((key, value)))
            }
            ExprKind::Tuple(es) => {
                let parts = es.iter().map(|e| self.kind_of(e, bound, seen));
                Kind::Tuple(parts.collect::<Option<_>>()?)
            }
            // It can be another name for the record.
            ExprKind::Record { name, .. } => self.kind_of_name(&name.name, seen)?.inside()?,
            ExprKind::Call { callee, args } => self.kind_of_use(callee, args, bound, seen)?,
            ExprKind::Index { base, index } => match self.kind_of(base, bound, seen)? {
                // `Client[1]`
                Kind::Set(one) | Kind::List(one) => *one,
                Kind::Map(both) => both.1,
                Kind::Tuple(parts) => match index.kind {
                    // No value is at another place.
                    ExprKind::Int(i) => {
                        let at = usize::try_from(i).unwrap_or(usize::MAX);
                        parts.into_iter().nth(at).unwrap_or(Kind::Any)
                    }
                    _ => common(parts.into_iter().map(Some))?,
                },
                _ => return None,
            },
            ExprKind::Field { base, field } => match self.kind_of(base, bound, seen)? {
                Kind::Copy(actor) if field.name == "id" => match self.members.get(&actor) {
                    // `actor A in {a.id for a in A}` has no such kind.
                    Some(e) => {
                        let key = format!("{actor}.id");
                        if let Some(kind) = seen.get(&key) {
                            return kind.clone();
                        }
                        seen.insert(key.clone(), None);
                        let kind = self.kind_of(e, &[], seen).and_then(Kind::inside);
                        seen.insert(key, kind.clone());
                        kind?
                    }
                    None => Kind::Number,
                },
                Kind::Copy(actor) => {
                    let ty = self.field_types.get(&(actor, field.name.clone()))?;
                    self.kind_of_type(ty, seen)?
                }
                Kind::Record(name) => {
                    let Some(TypeDef::Record(fs)) = self.types.get(&name) else {
                        return None;
                    };
                    let f = fs.iter().find(|f| f.name.name == field.name)?;
                    self.kind_of_type(&f.ty, seen)?
                }
                _ => return None,
            },
            ExprKind::Comprehension {
                kind,
                element,
                value,
                names,
                domain,
                ..
            } => {
                let one = self.kind_of(domain, bound, seen).and_then(Kind::inside);
                let inner = inner(names, one);
                let element = self.kind_of(element, &inner, seen)?;
                match (kind, value) {
                    (CollectionKind::Set, _) => element.set(),
                    (CollectionKind::List, _) => Kind::List(Box::new(element)),
                    (CollectionKind::Map, value) => {
                        let value = self.kind_of(value.as_ref()?, &inner, seen)?;
                        Kind::Map(Box::new((element, value)))
                    }
                }
            }
            ExprKind::Quantifier {
                kind,
                names,
                domain,
                body,
                ..
            } => {
                let one = self.kind_of(domain, bound, seen).and_then(Kind::inside);
                match kind {
                    QuantKind::Count | QuantKind::Sum => Kind::Number,
                    QuantKind::Choose => one?,
                    QuantKind::Map => {
                        let value = self.kind_of(body, &inner(names, one.clone()), seen)?;
                        Kind::Map(Box::new((one?, value)))
                    }
                    _ => Kind::Bool,
                }
            }
            ExprKind::Fold {
                result,
                first,
                names,
                domain,
                body,
                ..
            } => {
                let start = self.kind_of(first, bound, seen)?;
                let one = self.kind_of(domain, bound, seen).and_then(Kind::inside);
                let mut next = |so_far: &Kind| {
                    let mut inner = inner(std::slice::from_ref(result), Some(so_far.clone()));
                    inner.extend(names.iter().map(|n| (n.name.clone(), one.clone())));
                    Some(so_far.clone().join(self.kind_of(body, &inner, seen)?))
                };
                // `{}` says little about what is in it later.
                let once = next(&start)?;
                next(&once).filter(|twice| *twice == once)?
            }
            ExprKind::Str(_) => return None,
        };
        kind.small()
    }

    /// The kind of what a function gives for these values.
    fn kind_of_use(
        &self,
        callee: &Expr,
        args: &[Arg],
        bound: &[(String, Option<Kind>)],
        seen: &mut Kinds,
    ) -> Option<Kind> {
        let kinds = args.iter().map(|a| self.kind_of(&a.value, bound, seen));
        let kinds: Vec<_> = kinds.collect();
        let ExprKind::Name(f) = &callee.kind else {
            return None;
        };
        if let Some((actor, def)) = self.own_def(&f.name, bound) {
            return self.kind_of_call(Some(actor), def, args, &kinds, seen);
        }
        if bound.iter().any(|(name, _)| *name == f.name) {
            return None;
        }
        match self.defs.get(&f.name) {
            Some(def) => self.kind_of_call(None, def, args, &kinds, seen),
            None => match self.union_of(&f.name) {
                Some(union) => self.kind_of_name(union, seen)?.inside(),
                None => self.kind_of_function(&f.name, &kinds),
            },
        }
    }

    /// The type that has this variant.
    fn union_of(&self, variant: &str) -> Option<&str> {
        let has = |ty: &TypeDef| match ty {
            TypeDef::Union(vs) => vs.iter().any(|v| v.name.name == variant),
            _ => false,
        };
        let mut types = self.types.iter();
        types.find_map(|(name, ty)| has(ty).then_some(name.as_str()))
    }

    /// The kind of what a definition gives for these values. It can give a copy
    /// where the types of its parameters say an id.
    fn kind_of_call(
        &self,
        actor: Option<&str>,
        def: &DefDecl,
        args: &[Arg],
        kinds: &[Option<Kind>],
        seen: &mut Kinds,
    ) -> Option<Kind> {
        // A function that uses itself could go on with new kinds.
        let name = format!("{}.{}", actor.unwrap_or_default(), def.name.name);
        let open = format!("{name}(..)");
        let key = format!("{name}({kinds:?})");
        if let Some(kind) = seen.get(&open).or_else(|| seen.get(&key)) {
            return kind.clone();
        }
        seen.insert(open.clone(), None);
        let given = args.iter().zip(kinds).enumerate();
        let given = given.filter_map(|(i, (arg, kind))| {
            let name = arg.name.as_ref().or(def.params.get(i).map(|p| &p.name))?;
            Some((name.name.clone(), kind.clone()))
        });
        let own = actor.map(|actor| self.sees(actor)).unwrap_or_default();
        let given: Vec<_> = own.into_iter().chain(given).collect();
        let kind = self.kind_of(&def.body, &given, seen);
        seen.remove(&open);
        seen.insert(key, kind.clone());
        kind
    }

    /// The kind of what a function of the language gives.
    fn kind_of_function(&self, name: &str, kinds: &[Option<Kind>]) -> Option<Kind> {
        let first = || kinds.first()?.clone();
        Some(match name {
            "len" | "min" | "max" | "abs" => Kind::Number,
            "reachable" => Kind::Bool,
            "range" => Kind::List(Box::new(Kind::Number)),
            "first" | "last" => first()?.inside()?,
            "rest" | "without" | "closure" => first()?,
            "with" => first()?.join(kinds.get(1)?.clone()?.set()),
            "append" => first()?.join(Kind::List(Box::new(kinds.get(1)?.clone()?))),
            "powerset" => first()?.set(),
            "keys" => first()?.inside()?.set(),
            "values" => match first()? {
                Kind::Map(both) => Kind::List(Box::new(both.1)),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The kind of what a name stands for. A type is the set of its values.
    fn kind_of_name(&self, name: &str, seen: &mut Kinds) -> Option<Kind> {
        if let Some(&one) = self.actors.get(name) {
            let copy = Kind::Copy(name.into());
            return Some(if one { copy } else { copy.set() });
        }
        if let Some(kind) = seen.get(name) {
            return kind.clone();
        }
        seen.insert(name.into(), None);
        let kind = match (self.stands_for(name, 0), self.types.get(name)) {
            (Some(e), _) => self.kind_of(e, &[], seen),
            (_, Some(TypeDef::Union(vs))) => {
                let mut fields = vs.iter().flat_map(|v| &v.fields);
                let mixed = |kind| self.has_mixed(&kind, &mut BTreeSet::new());
                let mixed = fields.any(|f| self.kind_of_type(&f.ty, seen).is_some_and(mixed));
                Some(
                    if mixed {
                        Kind::Mixed(BTreeSet::new())
                    } else {
                        Kind::Name
                    }
                    .set(),
                )
            }
            (_, Some(TypeDef::Record(_))) => Some(Kind::Record(name.into()).set()),
            (_, Some(TypeDef::Alias(t))) => self.kind_of_type(t, seen).map(Kind::set),
            _ if name == "bool" => Some(Kind::Bool.set()),
            _ => match self.vars.get(name) {
                Some(ty) => self.kind_of_type(ty, seen),
                None => Some(Kind::Name),
            },
        };
        seen.insert(name.into(), kind.clone());
        kind
    }

    /// The kind of the values of a type.
    fn kind_of_type(&self, t: &TypeExpr, seen: &mut Kinds) -> Option<Kind> {
        let kind = match &t.kind {
            TypeKind::Range { .. } => Kind::Number,
            TypeKind::Named(n) => match self.actors.contains_key(&n.name) {
                true => Kind::Copy(n.name.clone()),
                false if n.name == "int" => Kind::Number,
                false => self.kind_of_name(&n.name, seen)?.inside()?,
            },
            TypeKind::Tuple(ts) => {
                let parts = ts.iter().map(|t| self.kind_of_type(t, seen));
                Kind::Tuple(parts.collect::<Option<_>>()?)
            }
            TypeKind::Set(t) => self.kind_of_type(t, seen)?.set(),
            TypeKind::List { elem, .. } => Kind::List(Box::new(self.kind_of_type(elem, seen)?)),
            TypeKind::Map { key, value } => {
                let key = self.kind_of_type(key, seen)?;
                Kind::Map(Box::new((key, self.kind_of_type(value, seen)?)))
            }
            TypeKind::Optional(t) => self.kind_of_type(t, seen)?,
        };
        kind.small()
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
            ExprKind::Set(es) => match self.each_from(es, depth) {
                Some(From::Actor { name, one: true }) => Some(From::Actor { name, one: false }),
                _ => None,
            },
            ExprKind::Cond {
                then, otherwise, ..
            } => self.each_from([&**then, otherwise], depth),
            ExprKind::Quantifier {
                kind: QuantKind::Choose,
                domain,
                ..
            } => match &domain.kind {
                ExprKind::Set(es) => self.each_from(es, depth),
                _ => None,
            },
            _ => None,
        };
        all.unwrap_or_else(|| match self.about(e) {
            Some(name) => From::Unclear(name),
            None => From::Values,
        })
    }

    /// The same for several expressions that all say the same copies of one actor,
    /// or one of them each.
    fn each_from<'e>(&self, es: impl IntoIterator<Item = &'e Expr>, depth: usize) -> Option<From> {
        let mut all = es.into_iter().map(|e| self.from(e, depth));
        let first = all.next()?;
        let same = matches!(first, From::Actor { .. }) && all.all(|e| e == first);
        same.then_some(first)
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
        if not == Not::Change && self.vars.contains_key(name) {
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

/// The names in an expression, without those of fields.
pub(super) fn names(e: &Expr) -> Vec<&str> {
    let mut all = match &e.kind {
        ExprKind::Name(n) | ExprKind::Record { name: n, .. } => vec![n.name.as_str()],
        _ => vec![],
    };
    let (outside, _, inside) = parts(e);
    all.extend(outside.into_iter().chain(inside).flat_map(names));
    all
}

/// The names in `e` that it does not bind itself, without those that it calls:
/// no call uses a constant, type or actor, also not `max(1, 2)` where there is a
/// constant `max`.
pub(super) fn free(e: &Expr) -> Vec<&str> {
    let mut all = match &e.kind {
        ExprKind::Name(n) | ExprKind::Record { name: n, .. } => vec![n.name.as_str()],
        _ => vec![],
    };
    let (mut outside, own, inside) = parts(e);
    if let ExprKind::Call { callee, .. } = &e.kind {
        outside.retain(|part| !std::ptr::eq(*part, &**callee));
    }
    all.extend(outside.into_iter().flat_map(free));
    let hidden = |name: &&str| own.iter().any(|own| own == name);
    all.extend(inside.into_iter().flat_map(free).filter(|n| !hidden(n)));
    all
}

/// How many more parts than those of `e` there may be, if it has not too many.
pub(super) fn room(e: &Expr, most: usize) -> Option<usize> {
    let (outside, _, inside) = parts(e);
    let mut parts = outside.into_iter().chain(inside);
    parts.try_fold(most.checked_sub(1)?, |left, part| room(part, left))
}

/// Whether nothing in `e` is this many levels deep.
pub(super) fn shallow(e: &Expr, most: usize) -> bool {
    let (outside, _, inside) = parts(e);
    let mut parts = outside.into_iter().chain(inside);
    most > 0 && parts.all(|part| shallow(part, most - 1))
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
