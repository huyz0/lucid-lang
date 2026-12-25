//! Expressions as SMT terms.

use crate::model::{Channel, Model, Name, Stop};
use crate::smt;
use crate::value::{Set, Ty, Val, LONGEST_VALUE, SHORT, SMALL};
use qedo_core::ast::{
    Arg, BinaryOp as B, CollectionKind, Expr, ExprKind as E, Multiplicity, QuantKind as Q, TypeDef,
    TypeExpr, TypeKind, UnaryOp as U,
};
use qedo_core::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

pub type R<T> = Result<T, Stop>;

/// The term of each variable. An actor variable `n` of `A` is `A.n`, an array
/// over the copies, and the position of its process is `A@`.
pub type State = BTreeMap<String, String>;

/// Longer terms than this take too much memory. Each change of a list or queue
/// repeats the term of what was there.
pub const LONGEST: usize = 1_000_000;
/// The parts of the largest tuple that the solver is told about.
pub const WIDEST: usize = 8;
const TOO_WIDE: &str = "a tuple with more than 8 parts";

/// Something that must hold for a step or a rule to have a meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Duty {
    pub cond: String,
    /// What is true in every run without an error. It is less than `cond`
    /// inside of `some` and `all`, which stop at the first item that decides.
    pub sure: String,
    pub why: String,
    /// `line 3`, or `line 3 of lock.qed`.
    pub place: String,
}

/// The number of members of a set, or a sum over it, when the set can have
/// any size. `value` is the part of `var`, and 0 outside of the set.
#[derive(Clone, Debug)]
pub struct Total {
    pub name: String,
    pub sort: String,
    pub var: String,
    pub value: String,
    /// The bounds of the range it goes through.
    pub range: Option<(String, String)>,
    pub count: bool,
}

#[derive(Clone)]
pub struct Env<'e> {
    pub state: &'e State,
    /// The state before the step, for `was`.
    pub before: Option<&'e State>,
    /// The copy that takes the step.
    pub me: Option<(usize, String)>,
    pub locals: Vec<(String, Val)>,
    depth: usize,
}

impl<'e> Env<'e> {
    pub fn new(state: &'e State) -> Self {
        Env {
            state,
            before: None,
            me: None,
            locals: vec![],
            depth: 0,
        }
    }

    fn bind(&self, name: &str, value: Val) -> Self {
        let mut env = self.clone();
        env.locals.push((name.into(), value));
        env
    }
}

/// Translates expressions and collects what they rely on.
pub struct Cx<'a> {
    pub m: &'a Model<'a>,
    /// Values of swept constants, for a search at one size.
    pub fixed: BTreeMap<String, i64>,
    pub duties: Vec<Duty>,
    /// The length of all conditions written for the questions about a part.
    pub written: usize,
    /// Conditions under which the current expression is evaluated.
    guards: Vec<String>,
    pub totals: Vec<Total>,
    /// The sorts of the tuples and lists that were built.
    pub built: BTreeSet<String>,
    /// Whether an expression used `was`.
    pub was: bool,
    /// Positions of each step label of each actor.
    pub labels: Vec<BTreeMap<String, Vec<usize>>>,
    bound: usize,
    quantified: Vec<String>,
    /// Whether a copy counts as different from its name.
    exact: bool,
    /// Whether to leave out steps that can hit an error, instead of only those
    /// that do.
    pub strict: bool,
    /// Whether the questions are about an example, not about a proof.
    pub find: bool,
    /// Whether [`Cx::assume_fits`] may list the members of sets.
    pub lists: bool,
    /// Whether it listed those of some set. The caller resets it.
    pub listed: bool,
    /// How much text [`Cx::fits`] may use to list the members of sets.
    /// 0 if it may not, or if there was too much.
    room: usize,
    /// The last expression looked at.
    pub at: Span,
    /// The least and the largest number of type `int`, if there are any.
    pub int: Option<(i64, i64)>,
    /// No more steps are translated after this time.
    pub until: Option<Instant>,
}

pub fn sort(m: &Model, ty: &Ty) -> String {
    match ty {
        Ty::Bool => "Bool".into(),
        Ty::Int | Ty::Range(..) | Ty::OneOf { .. } | Ty::Actor(_) => "Int".into(),
        Ty::Opt(t) => format!("(Opt {})", sort(m, t)),
        Ty::Tuple(ts) => tuple_sort(m, ts),
        Ty::Record(at) | Ty::Union(at) => format!("T_{}", m.types[*at].0),
        Ty::Set(t) => format!("(Array {} Bool)", sort(m, t)),
        Ty::Map(k, v) => format!("(Array {} {})", sort(m, k), sort(m, v)),
        Ty::List(t, _) => format!("(Lst {})", sort(m, t)),
    }
}

fn tuple_sort(m: &Model, ts: &[Ty]) -> String {
    let parts: Vec<_> = ts.iter().map(|t| sort(m, t)).collect();
    format!("(Tup{} {})", ts.len(), parts.join(" "))
}

/// An array that is `value` everywhere, where `var` is the position.
fn array(var: &str, key: &str, sort: &str, value: &str) -> String {
    if value.contains(var) {
        format!("(lambda (({var} {key})) {value})")
    } else {
        format!("((as const (Array {key} {sort})) {value})")
    }
}

/// The most members of a type that a set of them lists one by one, and the
/// longest text for the sets that one value holds.
const MOST_LISTED: usize = 32;
/// The length of all conditions in the questions about one part of a proof.
/// They are in memory a few times.
pub const MOST_WRITTEN: usize = 100_000_000;
const LONGEST_LIST: usize = 20_000;

impl<'a> Cx<'a> {
    pub fn new(m: &'a Model<'a>, fixed: BTreeMap<String, i64>) -> Self {
        Cx {
            m,
            fixed,
            duties: vec![],
            written: 0,
            guards: vec![],
            totals: vec![],
            built: BTreeSet::new(),
            was: false,
            labels: vec![],
            bound: 0,
            quantified: vec![],
            exact: false,
            strict: false,
            find: false,
            lists: false,
            listed: false,
            room: 0,
            at: Span::default(),
            int: None,
            until: None,
        }
    }

    pub fn stop<T>(&self, span: Span, what: &str) -> R<T> {
        Err(self.m.stop(span, what))
    }

    /// A name for a bound variable. No name is part of another one.
    pub fn fresh(&mut self) -> String {
        self.bound += 1;
        format!("b!{}!", self.bound)
    }

    pub fn must(&mut self, cond: String, why: impl Into<String>, span: Span) {
        let cond = smt::implies(&smt::and(&self.guards), &cond);
        if cond != "true" {
            self.written += cond.len();
            self.duties.push(Duty {
                sure: cond.clone(),
                cond,
                why: why.into(),
                place: self.m.place(span),
            });
        }
    }

    /// Something that must hold: that a value is of a type.
    pub fn must_fit(&mut self, ty: &Ty, term: &str, why: impl Into<String>, span: Span) -> R<()> {
        // This can run for a bound of a type whose sets are being listed.
        let fits = self.without_lists(|cx| cx.fits(ty, term))?;
        let sure = match self.find {
            true => self.or_lists(ty, term, fits.clone()),
            false => fits.clone(),
        };
        let sure = smt::implies(&smt::and(&self.guards), &sure);
        let before = self.duties.len();
        self.must(fits, why, span);
        for duty in &mut self.duties[before..] {
            duty.sure.clone_from(&sure);
        }
        Ok(())
    }

    pub fn under<T>(&mut self, guard: String, part: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.guards.push(guard);
        let result = part(self);
        self.guards.pop();
        result
    }

    // ---- Types ----

    pub fn ty(&mut self, t: &TypeExpr) -> R<Ty> {
        let empty = State::new();
        let env = Env::new(&empty);
        Ok(match &t.kind {
            TypeKind::Named(n) => match n.name.as_str() {
                "bool" => Ty::Bool,
                "int" => Ty::Int,
                _ => match self.m.names.get(n.name.as_str()) {
                    Some(Name::Type(def, at)) => self.declared(def, *at)?,
                    Some(Name::Actor(a)) => Ty::Actor(*a),
                    Some(Name::Const(e)) => {
                        let set = self.eval(&env, e)?;
                        let set = self.set(set, e.span)?;
                        match &set.elem {
                            Ty::Actor(a) => {
                                let all = self.copies(*a)?;
                                if (&all.range, &all.items) == (&set.range, &set.items) {
                                    return Ok(set.elem);
                                }
                                return self.stop(t.span, "a type from this constant");
                            }
                            Ty::OneOf { .. } | Ty::Int | Ty::Range(..) => {}
                            _ => return self.stop(t.span, "a type from this constant"),
                        }
                        // The range of a filtered set also has other values.
                        if let Some((lo, hi)) = &set.range {
                            if set.cond == smt::between(lo, &set.var, hi) {
                                return Ok(Ty::Range(lo.clone(), hi.clone()));
                            }
                        }
                        let mut items = set.items.unwrap_or_default();
                        items.retain(|(_, held)| held != "false");
                        if items.is_empty() || items.iter().any(|(_, held)| held != "true") {
                            return self.stop(t.span, "a type from this constant");
                        }
                        Ty::OneOf {
                            names: self.m.is_name(&set.elem),
                            items: items.into_iter().map(|(item, _)| item).collect(),
                        }
                    }
                    _ => return self.stop(t.span, "this type"),
                },
            },
            TypeKind::Range { lo, hi } => Ty::Range(self.int(&env, lo)?, self.int(&env, hi)?),
            TypeKind::Tuple(ts) if ts.len() > WIDEST => return self.stop(t.span, TOO_WIDE),
            TypeKind::Tuple(ts) => Ty::Tuple(ts.iter().map(|t| self.ty(t)).collect::<R<_>>()?),
            TypeKind::Set(t) => Ty::Set(Box::new(self.member_type(t)?)),
            TypeKind::List { elem, max } => {
                Ty::List(Box::new(self.ty(elem)?), self.int(&env, max)?)
            }
            TypeKind::Map { key, value } => {
                Ty::Map(Box::new(self.member_type(key)?), Box::new(self.ty(value)?))
            }
            TypeKind::Optional(t) => match self.ty(t)? {
                // `none` is one value, however often a type adds it.
                ty @ Ty::Opt(_) => ty,
                ty => Ty::Opt(Box::new(ty)),
            },
        })
    }

    /// A range that a type spells out has a value, and a list a length, or the
    /// model has an error. The set of a constant can be empty.
    pub fn size_facts(&mut self, t: &TypeExpr, facts: &mut Vec<String>) -> R<()> {
        match &t.kind {
            // The declaration of the type has its own facts.
            TypeKind::Named(_) => Ok(()),
            TypeKind::Range { .. } => {
                if let Ty::Range(lo, hi) = self.ty(t)? {
                    facts.push(smt::less("<=", &lo, &hi));
                }
                Ok(())
            }
            TypeKind::List { elem, max } => {
                let empty = State::new();
                let max = self.int(&Env::new(&empty), max)?;
                facts.push(smt::less("<=", "0", &max));
                self.size_facts(elem, facts)
            }
            TypeKind::Optional(t) | TypeKind::Set(t) => self.size_facts(t, facts),
            TypeKind::Map { key, value } => {
                self.size_facts(key, facts)?;
                self.size_facts(value, facts)
            }
            TypeKind::Tuple(ts) => ts.iter().try_for_each(|t| self.size_facts(t, facts)),
        }
    }

    fn member_type(&mut self, t: &TypeExpr) -> R<Ty> {
        let ty = self.ty(t)?;
        self.only_equal(&ty, t.span)?;
        Ok(ty)
    }

    /// Whether equal values of a type are equal terms, as members of a set
    /// must be. Maps and lists have positions that nothing reads.
    fn only_equal(&mut self, ty: &Ty, span: Span) -> R<()> {
        match ty {
            Ty::Map(..) | Ty::List(..) => self.stop(span, "a set of lists or maps"),
            Ty::Opt(t) | Ty::Set(t) => self.only_equal(t, span),
            Ty::Tuple(ts) => ts.iter().try_for_each(|t| self.only_equal(t, span)),
            Ty::Record(at) | Ty::Union(at) => {
                for v in 0..self.variants(*at).len().max(1) {
                    for t in self.field_types(*at, v)? {
                        self.only_equal(&t, span)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn declared(&mut self, def: &TypeDef, at: usize) -> R<Ty> {
        Ok(match def {
            TypeDef::Alias(t) => self.ty(t)?,
            TypeDef::Record(_) => Ty::Record(at),
            TypeDef::Union(variants) if variants.iter().all(|v| v.fields.is_empty()) => Ty::OneOf {
                names: true,
                items: variants
                    .iter()
                    .filter_map(|v| match self.m.names.get(v.name.name.as_str()) {
                        Some(Name::Sym(n)) => Some(smt::int(*n)),
                        _ => None,
                    })
                    .collect(),
            },
            TypeDef::Union(_) => Ty::Union(at),
        })
    }

    pub fn field_types(&mut self, at: usize, variant: usize) -> R<Vec<Ty>> {
        let fields = self.m.fields(at, variant);
        fields.iter().map(|f| self.ty(&f.ty)).collect()
    }

    /// The ids or keys of an actor's copies.
    pub fn copies(&mut self, actor: usize) -> R<Set> {
        let empty = State::new();
        let env = Env::new(&empty);
        match self.m.actors[actor].copies {
            Multiplicity::Single => self.range("1".into(), "1".into()),
            Multiplicity::Count(e) | Multiplicity::Pool(e) => {
                let n = self.int(&env, e)?;
                self.range("1".into(), n)
            }
            Multiplicity::In(e) => {
                let keys = self.eval(&env, e)?;
                let keys = self.set(keys, e.span)?;
                if sort(self.m, &keys.elem) != "Int" {
                    return self.stop(e.span, "copies with these keys");
                }
                Ok(keys)
            }
        }
    }

    fn range(&mut self, lo: String, hi: String) -> R<Set> {
        let var = self.fresh();
        let known = smt::number(&lo).zip(smt::number(&hi));
        let items = known
            .filter(|(lo, hi)| hi.saturating_sub(*lo) < SMALL as i64)
            .map(|(lo, hi)| (lo..=hi).map(|n| (smt::int(n), "true".into())).collect());
        Ok(Set {
            elem: Ty::Int,
            cond: smt::between(&lo, &var, &hi),
            var,
            items,
            range: Some((lo, hi)),
            array: None,
        })
    }

    /// Every value of a type.
    pub fn all(&mut self, ty: &Ty) -> R<Set> {
        let of = |set: Set, elem: Ty| Set { elem, ..set };
        Ok(match ty {
            Ty::Range(lo, hi) => of(self.range(lo.clone(), hi.clone())?, ty.clone()),
            Ty::Actor(a) => of(self.copies(*a)?, ty.clone()),
            Ty::OneOf { items, .. } => self.items(
                ty.clone(),
                items.iter().map(|i| (i.clone(), "true".into())).collect(),
            ),
            Ty::Bool => self.items(
                Ty::Bool,
                ["false", "true"]
                    .map(|b| (b.to_owned(), "true".to_owned()))
                    .to_vec(),
            ),
            _ => {
                let var = self.fresh();
                let mut items = None;
                if let Ty::Opt(t) = ty {
                    let inner = self.all(t)?;
                    if let Some(inner) = inner.items {
                        let mut all = vec![(self.none(ty), "true".into())];
                        all.extend(inner.into_iter().map(|(v, c)| (format!("(some {v})"), c)));
                        items = Some(all);
                    }
                }
                if let Ty::Tuple(ts) = ty {
                    let mut all = Some(vec![vec![]]);
                    for t in ts {
                        let part = self.all(t)?.items;
                        let part = part.filter(|p| p.iter().all(|(_, held)| held == "true"));
                        all = all.zip(part).map(|(all, part)| {
                            let longer = |old: &Vec<_>| {
                                let old = old.clone();
                                part.iter()
                                    .map(move |(v, _)| [&old[..], std::slice::from_ref(v)].concat())
                            };
                            all.iter().flat_map(longer).take(SMALL + 1).collect()
                        });
                    }
                    let term = |parts: Vec<String>| {
                        (
                            format!("(tup{} {})", ts.len(), parts.join(" ")),
                            "true".into(),
                        )
                    };
                    items = all
                        .filter(|all| all.len() <= SMALL)
                        .map(|all| all.into_iter().map(term).collect());
                }
                Set {
                    elem: ty.clone(),
                    cond: self.fits(ty, &var)?,
                    var,
                    items,
                    range: None,
                    array: None,
                }
            }
        })
    }

    pub fn none(&self, ty: &Ty) -> String {
        format!("(as none {})", sort(self.m, ty))
    }

    fn items(&mut self, elem: Ty, items: Vec<(String, String)>) -> Set {
        let var = self.fresh();
        let cond = items
            .iter()
            .map(|(i, c)| smt::and([c, &smt::eq(i, &var)]))
            .collect::<Vec<_>>();
        Set {
            elem,
            cond: smt::or(cond),
            var,
            items: Some(items),
            range: None,
            array: None,
        }
    }

    /// Whether a term is a value of the type.
    pub fn fits(&mut self, ty: &Ty, term: &str) -> R<String> {
        Ok(match ty {
            Ty::Bool => "true".into(),
            Ty::Int => match self.int {
                Some((lo, hi)) => smt::between(&smt::int(lo), term, &smt::int(hi)),
                None => "true".into(),
            },
            Ty::Range(lo, hi) => smt::between(lo, term, hi),
            Ty::OneOf { items, .. } => {
                let ids: Vec<_> = items.iter().filter_map(|i| smt::number(i)).collect();
                let next = ids.windows(2).all(|w| w[0] + 1 == w[1]);
                match (ids.first(), ids.last()) {
                    (Some(a), Some(b)) if next && ids.len() == items.len() => {
                        smt::between(&smt::int(*a), term, &smt::int(*b))
                    }
                    _ => smt::or(items.iter().map(|i| smt::eq(i, term))),
                }
            }
            Ty::Actor(a) => {
                let all = self.copies(*a)?;
                all.cond.replace(&all.var, term)
            }
            Ty::Opt(t) => {
                let inner = self.fits(t, &format!("(val {term})"))?;
                smt::implies(&smt::not(&is_none(term)), &inner)
            }
            Ty::Tuple(ts) => {
                let mut all = vec![];
                for (i, t) in ts.iter().enumerate() {
                    all.push(self.fits(t, &format!("(at{}of{} {term})", i, ts.len()))?);
                }
                smt::and(all)
            }
            Ty::Record(at) => self.fields_fit(*at, 0, term)?,
            Ty::Union(at) => {
                let mut all = vec![];
                for (i, tester) in self.variants(*at).into_iter().enumerate() {
                    let fit = self.fields_fit(*at, i, term)?;
                    all.push(smt::implies(&format!("({tester} {term})"), &fit));
                }
                smt::and(all)
            }
            Ty::Set(t) => {
                if let Some(known) = self.with_members(t, term) {
                    return Ok(known);
                }
                let var = self.fresh();
                let member = smt::select(term, &var);
                let fits = self.without_lists(|cx| cx.fits(t, &var))?;
                forall(&var, &sort(self.m, t), &smt::implies(&member, &fits))
            }
            Ty::Map(k, v) => {
                let keys = self.without_lists(|cx| cx.all(k))?;
                let sort = sort(self.m, k);
                self.each(&keys, &sort, |cx, key| cx.fits(v, &smt::select(term, key)))?
            }
            Ty::List(t, max) => {
                let len = format!("(len {term})");
                if let Some(places) = short(term, max) {
                    let mut all = vec![smt::between("0", &len, max)];
                    for (i, held) in places {
                        let item = smt::select(&format!("(items {term})"), &i);
                        all.push(smt::implies(&held, &self.fits(t, &item)?));
                    }
                    return Ok(smt::and(all));
                }
                let var = self.fresh();
                let item = smt::select(&format!("(items {term})"), &var);
                let item = self.without_lists(|cx| cx.fits(t, &item))?;
                let inside = smt::and([smt::less("<=", "0", &var), smt::less("<", &var, &len)]);
                let items = forall(&var, "Int", &smt::implies(&inside, &item));
                smt::and([smt::between("0", &len, max), items])
            }
        })
    }

    /// What the type says about a value that is only assumed to be of it. With
    /// a quantifier over the members of a set, the solver often finds no
    /// example. So with `lists`, this lists them if they are few. That is no
    /// help for something to prove, where one member outside of the type is
    /// enough. If the lists are too long together, there is none, since some of
    /// them would only cost time.
    pub fn assume_fits(&mut self, ty: &Ty, term: &str) -> R<String> {
        let fits = self.without_lists(|cx| cx.fits(ty, term))?;
        Ok(self.or_lists(ty, term, fits))
    }

    /// The form with lists, if there is one, for what [`Cx::fits`] says.
    fn or_lists(&mut self, ty: &Ty, term: &str, fits: String) -> String {
        if !self.lists {
            return fits;
        }
        // A type can have a bound that builds a value of another type.
        let (outer, already) = (self.room, self.listed);
        let duties = self.duties.len();
        let room = LONGEST_LIST.saturating_sub(term.len());
        self.room = room;
        let listed = self.fits(ty, term);
        // `fits` came with the same duties. They must not count twice, since
        // `Search::settle` goes by the number of questions.
        self.duties.truncate(duties);
        match (std::mem::replace(&mut self.room, outer), listed) {
            (left, Ok(listed)) if 0 < left && left < room => {
                self.listed = true;
                listed
            }
            _ => {
                self.listed = already;
                fits
            }
        }
    }

    /// Runs a part that does not list the members of sets. The members of a set
    /// or a long list are below a quantifier, where that rarely helps.
    fn without_lists<T>(&mut self, part: impl FnOnce(&mut Self) -> T) -> T {
        let room = std::mem::take(&mut self.room);
        let result = part(self);
        self.room = room;
        result
    }

    /// That a set equals its part inside of the type of its members. `None` if
    /// those are not known or too many.
    fn with_members(&mut self, elem: &Ty, term: &str) -> Option<String> {
        if self.room == 0 || !self.quantified.is_empty() {
            return None;
        }
        // What the members are can speak of a bound variable.
        let items = self.without_lists(|cx| cx.all(elem)).ok()?.items?;
        if items.len() > MOST_LISTED {
            return None;
        }
        let empty = format!("((as const (Array {} Bool)) false)", sort(self.m, elem));
        let held = |(item, cond): (String, String)| {
            let held = smt::and([&cond, &smt::select(term, &item)]);
            (item, held)
        };
        let items: Vec<_> = items.into_iter().map(held).collect();
        // Two of the items can be the same value.
        let known = changed(&empty, &items, |old, cond| smt::or([cond, &old]))?;
        // Members that may be equal repeat what is there before them.
        self.room = self.room.saturating_sub(known.len());
        if self.room == 0 {
            return None;
        }
        Some(smt::eq(term, &known))
    }

    /// The tester of each variant of a union.
    fn variants(&self, at: usize) -> Vec<String> {
        let (_, def) = self.m.types[at];
        let TypeDef::Union(variants) = def else {
            return vec![];
        };
        let test = |v: &qedo_core::ast::Variant| format!("(_ is C_{})", v.name.name);
        variants.iter().map(test).collect()
    }

    /// The variants of a union, or a record as the only one, without a name.
    pub fn names(&self, at: usize) -> Vec<Option<String>> {
        match self.m.types[at].1 {
            TypeDef::Union(vs) => vs.iter().map(|v| Some(v.name.name.clone())).collect(),
            _ => vec![None],
        }
    }

    /// Works out a term again, after a value has taken the place of a name.
    pub fn fold(&self, term: &str) -> String {
        smt::fold(term, &|selector| {
            if let Some(at) = selector.strip_prefix("at") {
                return at.split_once("of")?.0.parse().ok();
            }
            let (of, name) = selector.strip_prefix("f!")?.split_once('!')?;
            let position = |at: usize, variant: usize| {
                let fields = self.m.fields(at, variant);
                fields.iter().position(|f| f.name.name == name)
            };
            self.m
                .types
                .iter()
                .enumerate()
                .find_map(|(at, t)| match t.1 {
                    TypeDef::Union(vs) => position(at, vs.iter().position(|v| v.name.name == of)?),
                    _ => (t.0 == of).then(|| position(at, 0))?,
                })
        })
    }

    /// The selector of a field of a record or variant.
    pub fn selector(&self, at: usize, variant: usize, field: usize) -> String {
        let (name, def) = self.m.types[at];
        let of = match def {
            TypeDef::Union(variants) => &variants[variant].name.name,
            _ => name,
        };
        format!("f!{of}!{}", self.m.fields(at, variant)[field].name.name)
    }

    fn fields_fit(&mut self, at: usize, variant: usize, term: &str) -> R<String> {
        let mut all = vec![];
        for (i, t) in self.field_types(at, variant)?.iter().enumerate() {
            let field = format!("({} {term})", self.selector(at, variant, i));
            all.push(self.fits(t, &field)?);
        }
        Ok(smt::and(all))
    }

    /// The condition for every member of a set.
    pub fn each(
        &mut self,
        set: &Set,
        sort: &str,
        mut part: impl FnMut(&mut Self, &str) -> R<String>,
    ) -> R<String> {
        if let Some(items) = &set.items {
            let (mut all, mut len) = (vec![], 0);
            for (item, cond) in items {
                let holds = self.under(cond.clone(), |cx| part(cx, item))?;
                len += holds.len();
                if len > LONGEST_VALUE {
                    return self.stop(self.at, "an expression that gets this long");
                }
                all.push(smt::implies(cond, &holds));
            }
            return Ok(smt::and(all));
        }
        let holds = self.inside(&set.var, sort, &set.cond, |cx| part(cx, &set.var))?;
        Ok(forall(&set.var, sort, &smt::implies(&set.cond, &holds)))
    }

    /// Evaluates a part that depends on a bound variable, and lifts what it
    /// relies on out of the binding.
    fn inside<T>(
        &mut self,
        var: &str,
        sort: &str,
        cond: &str,
        part: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<T> {
        let start = self.duties.len();
        self.quantified.push(var.into());
        let result = self.under(cond.into(), part);
        self.quantified.pop();
        for duty in &mut self.duties[start..] {
            duty.cond = forall(var, sort, &duty.cond);
            duty.sure = forall(var, sort, &duty.sure);
        }
        result
    }

    // ---- Values ----

    pub fn int(&mut self, env: &Env, e: &Expr) -> R<String> {
        let value = self.eval(env, e)?;
        match self.present(&value, e.span) {
            Val::Term(ty, term) if ty.is_int() => Ok(term),
            _ => self.stop(e.span, "this value as a number"),
        }
    }

    /// A value where `none` is an error.
    pub fn present(&mut self, v: &Val, span: Span) -> Val {
        let Val::Term(Ty::Opt(ty), term) = v else {
            return v.clone();
        };
        self.must(smt::not(&is_none(term)), "the value is `none`", span);
        Val::Term((**ty).clone(), some(term))
    }

    /// A number where any other value is an error.
    pub fn number(&mut self, v: &Val, span: Span) -> R<String> {
        match self.present(v, span) {
            // Not a copy, although it can be stored as its number.
            Val::Term(ty, term) if ty.is_int() => Ok(term),
            _ => self.stop(span, "this value as a number"),
        }
    }

    pub fn truth(&mut self, env: &Env, e: &Expr) -> R<String> {
        match self.eval(env, e)? {
            Val::Term(Ty::Bool, term) => Ok(term),
            _ => self.stop(e.span, "this value as a condition"),
        }
    }

    /// A set, where the checker refuses lists and maps.
    fn only_set(&mut self, value: Val, span: Span) -> R<Set> {
        if !is_set(&value) {
            return self.stop(span, "this value as a set");
        }
        self.set(value, span)
    }

    /// A value as a set, a list as the set of its items, and a map as the set
    /// of its keys.
    pub fn set(&mut self, value: Val, span: Span) -> R<Set> {
        Ok(match value {
            // Of its own, because one set can go through another use of itself.
            Val::Set(s) | Val::Map { keys: s, .. } => {
                let var = self.fresh();
                Set {
                    cond: s.cond.replace(&s.var, &var),
                    var,
                    ..*s
                }
            }
            Val::Empty => self.items(Ty::Int, vec![]),
            Val::Term(Ty::Map(k, _), _) => self.all(&k)?,
            Val::Term(Ty::Set(t), term) => {
                let all = self.all(&t)?;
                let items = all.items.map(|items| {
                    let member = |(i, c): (String, String)| {
                        let held = smt::select(&term, &i);
                        (i, smt::and([c, held]))
                    };
                    items.into_iter().map(member).collect()
                });
                Set {
                    elem: *t,
                    cond: smt::select(&term, &all.var),
                    var: all.var,
                    items,
                    range: all.range,
                    array: Some(term),
                }
            }
            Val::List(vs) => self.members(&vs.iter().collect::<Vec<_>>(), span)?,
            Val::Term(Ty::List(t, _), term) => {
                self.only_equal(&t, span)?;
                let (var, at) = (self.fresh(), self.fresh());
                let last = smt::math("-", &format!("(len {term})"), "1");
                let inside = smt::between("0", &at, &last);
                let item = smt::select(&format!("(items {term})"), &at);
                let held = smt::and([inside, smt::eq(&item, &var)]);
                Set {
                    elem: *t,
                    cond: exists(&at, "Int", &held),
                    var,
                    items: None,
                    range: None,
                    array: None,
                }
            }
            _ => return self.stop(span, "going through this value"),
        })
    }

    /// The values a `for` goes through, in its order, and whether each one is
    /// there. The members of a set come in the order of their values.
    pub fn in_order(&mut self, value: Val, span: Span) -> R<Vec<(Val, String)>> {
        match &value {
            Val::List(vs) => return Ok(vs.iter().map(|v| (v.clone(), "true".into())).collect()),
            Val::Term(Ty::List(_, max), term) => {
                let Some(places) = short(term, max) else {
                    return self.stop(span, "`for` over a list of any size");
                };
                let item = |(at, held): (String, String)| (self.item(&value, &at), held);
                return Ok(places.into_iter().map(item).collect());
            }
            _ => {}
        }
        let set = self.set(value, span)?;
        let Some(items) = set.items.clone() else {
            let what = "`for` over a set without a known list of at most 64 possible members";
            return self.stop(span, what);
        };
        let value = |(item, held)| (Val::Term(set.elem.clone(), item), held);
        if items.len() < 2 {
            return Ok(items.into_iter().map(value).collect());
        }
        let mut sorted: BTreeMap<Place, (String, String)> = BTreeMap::new();
        let known = items.iter().all(|(i, _)| place(&set.elem, i).is_some());
        let items = match known {
            true => items,
            // Which one comes first depends on the state, so go through all
            // that there can be.
            false => {
                let all = self.all(&set.elem)?.items.unwrap_or_default();
                let held = |(i, _): (String, String)| (i.clone(), set.has(&i));
                all.into_iter().map(held).collect()
            }
        };
        for (item, held) in &items {
            let Some(place) = place(&set.elem, item) else {
                sorted.clear();
                break;
            };
            // An item written twice counts once.
            let (_, before) = sorted
                .entry(place)
                .or_insert((item.clone(), "false".into()));
            *before = smt::or([&*before, held]);
        }
        if sorted.is_empty() {
            let what = "`for` over values in an order that depends on the state, or over \
                        sets, records or variants";
            return self.stop(span, what);
        }
        Ok(sorted.into_values().map(value).collect())
    }

    /// The type of a value, if it has a definite one.
    fn type_of(&self, v: &Val) -> Option<Ty> {
        match v {
            Val::Term(Ty::Int, t) if smt::number(t).is_some() => {
                Some(Ty::Range(t.clone(), t.clone()))
            }
            Val::Term(ty, _) => Some(ty.clone()),
            Val::Set(s) => Some(Ty::Set(Box::new(s.elem.clone()))),
            Val::Tuple(vs) => vs
                .iter()
                .map(|v| self.type_of(v))
                .collect::<Option<_>>()
                .map(Ty::Tuple),
            Val::Record(at, _) => Some(Ty::Record(*at)),
            Val::Map { keys, value } => Some(Ty::Map(
                Box::new(keys.elem.clone()),
                Box::new(self.type_of(value)?),
            )),
            Val::None | Val::Empty | Val::List(_) => None,
        }
    }

    /// A type with the values of both types. The type of a value says which
    /// values it can have, so it is never the type of just one side.
    fn join(&mut self, a: &Ty, b: &Ty, span: Span) -> R<Ty> {
        let nothing = |t: &Ty| matches!(t, Ty::OneOf { items, .. } if items.is_empty());
        Ok(match (a, b) {
            _ if a == b || nothing(b) => a.clone(),
            _ if nothing(a) => b.clone(),
            (Ty::Range(..), Ty::Range(..)) => match hull(&bounds(a), &bounds(b)) {
                Some((lo, hi)) => Ty::Range(lo, hi),
                None => Ty::Int,
            },
            _ if a.is_int() && b.is_int() => Ty::Int,
            (Ty::OneOf { names, items: x }, Ty::OneOf { names: n, items: y }) if names == n => {
                let mut items = x.clone();
                items.extend(y.iter().filter(|i| !x.contains(i)).cloned());
                Ty::OneOf {
                    names: *names,
                    items,
                }
            }
            (Ty::Opt(x), Ty::Opt(y)) => Ty::Opt(Box::new(self.join(x, y, span)?)),
            (Ty::Opt(x), y) => Ty::Opt(Box::new(self.join(x, y, span)?)),
            (x, Ty::Opt(y)) => Ty::Opt(Box::new(self.join(x, y, span)?)),
            (Ty::Set(x), Ty::Set(y)) => Ty::Set(Box::new(self.join(x, y, span)?)),
            (Ty::List(x, m), Ty::List(y, n)) => {
                let most = smt::ite(&smt::less("<=", m, n), n, m);
                Ty::List(Box::new(self.join(x, y, span)?), most)
            }
            (Ty::Map(k, x), Ty::Map(l, y)) if k == l => {
                Ty::Map(k.clone(), Box::new(self.join(x, y, span)?))
            }
            (Ty::Tuple(xs), Ty::Tuple(ys)) if xs.len() == ys.len() => {
                let parts = xs.iter().zip(ys).map(|(x, y)| self.join(x, y, span));
                Ty::Tuple(parts.collect::<R<_>>()?)
            }
            _ => return self.stop(span, "values of these two types together"),
        })
    }

    /// Stops at a map without a value for some key of its type, since the
    /// type that is worked out for it would then need one.
    fn has_every_key(&mut self, v: &Val, span: Span) -> R<()> {
        match v {
            Val::Map { keys, value } => {
                let all = self.all(&keys.elem)?;
                let same = keys.cond.replace(&keys.var, &all.var) == all.cond
                    || self.same_members(keys, &all, span)? == "true";
                if !same {
                    return self.stop(span, "a map with some of the keys here");
                }
                self.has_every_key(value, span)
            }
            Val::Tuple(vs) | Val::List(vs) => {
                vs.iter().try_for_each(|v| self.has_every_key(v, span))
            }
            _ => Ok(()),
        }
    }

    /// A type with all of these values. Types that say nothing about a part,
    /// such as `none` in a pair, are not supported.
    fn type_of_all(&mut self, values: &[&Val], span: Span) -> R<Option<Ty>> {
        let mut all: Option<Ty> = None;
        let mut none = false;
        for v in values {
            self.has_every_key(v, span)?;
            let ty = match (v, self.type_of(v)) {
                (_, Some(ty)) => ty,
                (Val::None, _) => {
                    none = true;
                    continue;
                }
                (Val::Empty, _) => continue,
                (Val::List(vs), _) => {
                    let vs: Vec<&Val> = vs.iter().collect();
                    let len = vs.len().to_string();
                    match self.type_of_all(&vs, span)? {
                        Some(t) => Ty::List(Box::new(t), len),
                        None => continue,
                    }
                }
                _ => return self.stop(span, "the type of this value"),
            };
            all = Some(match all {
                Some(all) => self.join(&all, &ty, span)?,
                None => ty,
            });
        }
        Ok(match all {
            Some(t) if none && !matches!(t, Ty::Opt(_)) => Some(Ty::Opt(Box::new(t))),
            None if none => Some(Ty::Opt(Box::new(Ty::OneOf {
                names: true,
                items: vec![],
            }))),
            all => all,
        })
    }

    /// The term of a value stored with a type.
    pub fn store(&mut self, v: &Val, ty: &Ty, span: Span) -> R<String> {
        // The keys of a map can be in another order, or have another type.
        let fits = match (v, ty) {
            (Val::Term(Ty::Map(_, have), _), Ty::Map(_, t)) => self.is_kind(have, t)?,
            (Val::Term(have, _), _) => self.is_kind(have, ty)?,
            _ => true,
        };
        let own = sort(self.m, ty);
        if matches!(
            (ty, v),
            (Ty::Tuple(_), Val::Tuple(_)) | (Ty::List(..), Val::List(_)) | (Ty::Opt(_), _)
        ) {
            self.built.insert(own.clone());
        }
        Ok(match (ty, v) {
            (Ty::Set(_), Val::Term(Ty::Set(_), _)) if !fits => {
                let set = self.set(v.clone(), span)?;
                self.store(&Val::Set(Box::new(set)), ty, span)?
            }
            (
                Ty::Opt(_) | Ty::Map(..) | Ty::Tuple(_) | Ty::List(..),
                Val::Term(have @ (Ty::Opt(_) | Ty::Map(..) | Ty::Tuple(_) | Ty::List(..)), _),
            ) if std::mem::discriminant(ty) == std::mem::discriminant(have) && !fits => {
                return self.stop(span, "a value of another type here");
            }
            (Ty::Opt(_), Val::None) => self.none(ty),
            (Ty::Opt(_), Val::Term(Ty::Opt(_), t)) => t.clone(),
            (Ty::Opt(inner), v) => format!("(some {})", self.store(v, inner, span)?),
            (Ty::Set(_), Val::Empty) => format!("((as const {own}) false)"),
            (Ty::Set(_), Val::Term(Ty::Set(_), t)) => t.clone(),
            (Ty::Set(elem), Val::Set(s)) => {
                let s = self.fit(s, elem, span)?;
                if let Some(array) = s.array {
                    return Ok(array);
                }
                let listed = s.items.as_ref().and_then(|items| {
                    let empty = format!("((as const {own}) false)");
                    changed(&empty, items, |old, cond| smt::or([cond, &old]))
                });
                match listed {
                    Some(array) => array,
                    None => {
                        let key = sort(self.m, elem);
                        array(&s.var, &key, "Bool", &s.cond)
                    }
                }
            }
            (Ty::Map(k, _), Val::Term(Ty::Map(have, _), t)) => {
                if k != have {
                    self.same_keys(have, k, span)?;
                    let (wanted, keys) = (self.all(k)?, self.all(have)?);
                    let whole = self.same_members(&keys, &wanted, span)?;
                    self.must(whole, "the map needs a value for each key", span);
                }
                t.clone()
            }
            (Ty::Map(k, t), Val::Map { keys, value }) => {
                self.same_keys(&keys.elem, k, span)?;
                let wanted = self.all(k)?;
                let sort_k = sort(self.m, k);
                let whole = self.same_members(keys, &wanted, span)?;
                self.must(whole, "the map needs a value for each key", span);
                let var = keys.var.clone();
                let value =
                    self.inside(&var, &sort_k, &keys.cond, |cx| cx.store(value, t, span))?;
                array(&var, &sort_k, &sort(self.m, t), &value)
            }
            (Ty::Tuple(ts), Val::Tuple(vs)) if ts.len() == vs.len() => {
                let mut parts = vec![];
                for (v, t) in vs.iter().zip(ts) {
                    parts.push(self.store(v, t, span)?);
                }
                format!("(tup{} {})", ts.len(), parts.join(" "))
            }
            (Ty::Tuple(_), Val::Term(Ty::Tuple(_), t)) => t.clone(),
            (Ty::Record(at), Val::Record(of, vs)) if at == of => {
                let mut parts = vec![];
                for (v, t) in vs.iter().zip(self.field_types(*at, 0)?) {
                    parts.push(self.store(v, &t, span)?);
                }
                format!("(C_{} {})", self.m.types[*at].0, parts.join(" "))
            }
            (Ty::Record(a), Val::Term(Ty::Record(b), t))
            | (Ty::Union(a), Val::Term(Ty::Union(b), t))
                if a == b =>
            {
                t.clone()
            }
            (Ty::List(..), Val::Term(Ty::List(..), t)) => t.clone(),
            (Ty::List(t, _), Val::List(vs)) => {
                let some = self.any(t)?;
                let mut out = format!("((as const (Array Int {})) {some})", sort(self.m, t));
                for (i, v) in vs.iter().enumerate() {
                    out = smt::store(&out, &i.to_string(), &self.store(v, t, span)?);
                }
                format!("(lst {} {out})", vs.len())
            }
            (Ty::Bool, Val::Term(Ty::Bool, t)) => t.clone(),
            (want, Val::Term(_, t)) if fits && sort(self.m, want) == "Int" => t.clone(),
            _ => return self.stop(span, "a value of another type here"),
        })
    }

    /// Stops unless keys of one type can be keys of the other. A name is not a
    /// key where a copy is wanted.
    fn same_keys(&mut self, have: &Ty, want: &Ty, span: Span) -> R<()> {
        if self.is_kind(have, want)? {
            return Ok(());
        }
        self.stop(span, "a map with keys of another type here")
    }

    /// Some term of a type, for positions nothing reads.
    fn any(&mut self, ty: &Ty) -> R<String> {
        let own = sort(self.m, ty);
        let every = |value: &str| format!("((as const {own}) {value})");
        let all = |cx: &mut Self, name: &str, types: &[Ty]| -> R<String> {
            if types.is_empty() {
                return Ok(name.into());
            }
            let parts = types.iter().map(|t| cx.any(t)).collect::<R<Vec<_>>>()?;
            Ok(format!("({name} {})", parts.join(" ")))
        };
        Ok(match ty {
            Ty::Bool => "false".into(),
            Ty::Opt(_) => self.none(ty),
            Ty::Set(_) => every("false"),
            Ty::Map(_, t) => every(&self.any(t)?),
            Ty::List(t, _) => {
                let item = self.any(t)?;
                format!(
                    "(lst 0 ((as const (Array Int {})) {item}))",
                    sort(self.m, t)
                )
            }
            Ty::Tuple(ts) => all(self, &format!("tup{}", ts.len()), ts)?,
            Ty::Record(at) | Ty::Union(at) => {
                let fields = self.field_types(*at, 0)?;
                match self.m.types[*at] {
                    (_, TypeDef::Union(vs)) => {
                        all(self, &format!("C_{}", vs[0].name.name), &fields)?
                    }
                    (name, _) => all(self, &format!("C_{name}"), &fields)?,
                }
            }
            _ => "0".into(),
        })
    }

    /// The set of some values.
    fn members(&mut self, values: &[&Val], span: Span) -> R<Set> {
        let elem = self.type_of_all(values, span)?;
        let elem = elem.unwrap_or(Ty::Int);
        self.only_equal(&elem, span)?;
        let mut items = vec![];
        for v in values {
            items.push((self.store(v, &elem, span)?, "true".into()));
        }
        Ok(self.items(elem, items))
    }

    /// The same set with members of a type: `{2}` can be a set of numbers or `none`.
    pub fn fit(&mut self, set: &Set, to: &Ty, span: Span) -> R<Set> {
        if self.is_kind(&set.elem, to)? {
            return Ok(set.clone());
        }
        let whole = match to {
            Ty::Opt(t) => self.is_kind(&set.elem, t)?,
            _ => false,
        };
        let elem = Ty::Opt(Box::new(set.elem.clone()));
        self.built.insert(sort(self.m, &elem));
        match &set.items {
            Some(items) if items.is_empty() => Ok(self.items(to.clone(), vec![])),
            Some(items) if whole => {
                let some =
                    |(item, cond): &(String, String)| (format!("(some {item})"), cond.clone());
                Ok(self.items(elem, items.iter().map(some).collect()))
            }
            None if whole => {
                let var = self.fresh();
                Ok(Set {
                    elem,
                    cond: smt::and([smt::not(&is_none(&var)), set.has(&some(&var))]),
                    var,
                    items: None,
                    range: None,
                    array: None,
                })
            }
            _ => self.stop(span, "sets of different types"),
        }
    }

    /// Runs a part where a copy of `actor A in Names` is not its name. The two
    /// are equal by themselves, but not inside of other values.
    fn exactly<T>(&mut self, part: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let before = std::mem::replace(&mut self.exact, true);
        let result = part(self);
        self.exact = before;
        result
    }

    /// Whether a copy of an actor equals a value of a type: it is one of
    /// `actor A in S`, and the type is that of the members of `S`. A copy of
    /// `Helper in Client` is no member of what `Client` is in.
    fn stands(&mut self, actor: usize, ty: &Ty) -> R<bool> {
        Ok(matches!(self.m.actors[actor].copies, Multiplicity::In(_))
            && same_kind(&self.copies(actor)?.elem, ty))
    }

    /// The term of a value that is compared with one of a type, or looked up
    /// among such. Unlike in a place for a `Client`, a copy of
    /// `actor Helper in Client` can be there for its `Client`.
    pub fn look(&mut self, v: &Val, ty: &Ty, span: Span) -> R<String> {
        Ok(match (ty, v) {
            (Ty::Actor(to), Val::Term(Ty::Actor(at), t))
                if to != at && !self.exact && self.stands(*at, ty)? =>
            {
                t.clone()
            }
            (Ty::Opt(inner), Val::Term(Ty::Actor(_), _)) => {
                self.built.insert(sort(self.m, ty));
                format!("(some {})", self.look(v, inner, span)?)
            }
            _ => self.store(v, ty, span)?,
        })
    }

    /// The term of a value that is looked up among others of a type.
    fn looked_up(&mut self, v: &Val, ty: &Ty, span: Span) -> R<String> {
        match v {
            Val::Term(Ty::Actor(_), _) => self.look(v, ty, span),
            _ => self.exactly(|cx| cx.store(v, ty, span)),
        }
    }

    /// Whether a term of one type can stand where the other is wanted. Names,
    /// numbers and copies are all numbers for the solver, so the same sort is
    /// not enough.
    fn is_kind(&mut self, have: &Ty, want: &Ty) -> R<bool> {
        let nothing = |t: &Ty| matches!(t, Ty::OneOf { items, .. } if items.is_empty());
        Ok(match (have, want) {
            _ if have == want => true,
            _ if nothing(have) || nothing(want) => sort(self.m, have) == sort(self.m, want),
            (Ty::Actor(a), Ty::OneOf { .. } | Ty::Int | Ty::Range(..)) if !self.exact => {
                // A copy is stored as the name or number that it stands for.
                if !matches!(self.m.actors[*a].copies, Multiplicity::In(_)) {
                    return Ok(false);
                }
                let keys = self.copies(*a)?.elem;
                // Only one level: the key can be a copy too, and is not its name.
                !matches!(keys, Ty::Actor(_)) && self.is_kind(&keys, want)?
            }
            (Ty::OneOf { names: true, .. }, Ty::OneOf { names: true, .. }) => true,
            (Ty::Opt(x), Ty::Opt(y))
            | (Ty::Set(x), Ty::Set(y))
            | (Ty::List(x, _), Ty::List(y, _)) => self.is_kind(x, y)?,
            (Ty::Map(k, x), Ty::Map(l, y)) => k == l && self.is_kind(x, y)?,
            (Ty::Tuple(xs), Ty::Tuple(ys)) if xs.len() == ys.len() => {
                for (x, y) in xs.iter().zip(ys) {
                    if !self.is_kind(x, y)? {
                        return Ok(false);
                    }
                }
                true
            }
            _ => have.is_int() && want.is_int(),
        })
    }

    /// Two sets with members of the same type.
    fn same_type(&mut self, a: Set, b: Set, span: Span) -> R<(Set, Set)> {
        let empty = b.items.as_ref().is_some_and(Vec::is_empty);
        if empty || matches!(a.elem, Ty::Opt(_)) {
            let b = self.fit(&b, &a.elem, span)?;
            return Ok((a, b));
        }
        let a = self.fit(&a, &b.elem, span)?;
        Ok((a, b))
    }

    fn same_members(&mut self, a: &Set, b: &Set, span: Span) -> R<String> {
        let (a, b) = self.same_type(a.clone(), b.clone(), span)?;
        let sort = sort(self.m, &a.elem);
        let one = self.each(&a, &sort, |_, x| Ok(b.has(x)))?;
        let two = self.each(&b, &sort, |_, x| Ok(a.has(x)))?;
        Ok(smt::and([one, two]))
    }

    /// Whether two parts of larger values are equal. Where `refines` says that
    /// a variable has a value, a copy counts as its name also there.
    fn equal_parts(&mut self, a: &Val, b: &Val, span: Span) -> R<String> {
        if self.m.settled.contains(&span) {
            return self.equal(a, b, span);
        }
        self.exactly(|cx| cx.equal(a, b, span))
    }

    pub fn equal(&mut self, a: &Val, b: &Val, span: Span) -> R<String> {
        let maps = |v: &Val| matches!(v, Val::Map { .. } | Val::Empty | Val::Term(Ty::Map(..), _));
        Ok(match (a, b) {
            (Val::None, Val::None) => "true".into(),
            (Val::None, Val::Term(Ty::Opt(_), t)) | (Val::Term(Ty::Opt(_), t), Val::None) => {
                is_none(t)
            }
            (Val::None, _) | (_, Val::None) => "false".into(),
            (Val::Term(Ty::Opt(x), s), Val::Term(Ty::Opt(y), t)) => {
                if sort(self.m, x) != sort(self.m, y) {
                    return self.stop(span, "this comparison");
                }
                let inner = Val::Term((**x).clone(), some(s));
                let other = Val::Term((**y).clone(), some(t));
                let same = self.equal(&inner, &other, span)?;
                let (n, m) = (is_none(s), is_none(t));
                smt::or([
                    smt::and([&n, &m]),
                    smt::and([smt::not(&n), smt::not(&m), same]),
                ])
            }
            (Val::Term(Ty::Opt(x), t), v) | (v, Val::Term(Ty::Opt(x), t)) => {
                let inner = Val::Term((**x).clone(), some(t));
                smt::and([smt::not(&is_none(t)), self.equal(&inner, v, span)?])
            }
            _ if maps(a) && maps(b) && !(is_set(a) && is_set(b)) => {
                let (x, y) = (self.set(a.clone(), span)?, self.set(b.clone(), span)?);
                let key = if matches!(a, Val::Empty) { &y } else { &x };
                let key = sort(self.m, &key.elem);
                let keys = self.exactly(|cx| cx.same_members(&x, &y, span))?;
                if sort(self.m, &x.elem) != sort(self.m, &y.elem) {
                    return self.stop(span, "maps with keys of different types");
                }
                if matches!(a, Val::Empty) || matches!(b, Val::Empty) {
                    return Ok(keys);
                }
                let values = self.each(&x, &key, |cx, k| {
                    let (p, q) = (cx.at(a, k, span)?, cx.at(b, k, span)?);
                    cx.equal_parts(&p, &q, span)
                })?;
                smt::and([keys, values])
            }
            _ if is_set(a) && is_set(b) => {
                let (x, y) = (self.set(a.clone(), span)?, self.set(b.clone(), span)?);
                self.exactly(|cx| cx.same_members(&x, &y, span))?
            }
            (Val::List(vs), l @ Val::Term(Ty::List(..), t))
            | (l @ Val::Term(Ty::List(..), t), Val::List(vs)) => {
                let mut all = vec![smt::eq(&format!("(len {t})"), &vs.len().to_string())];
                for (i, v) in vs.iter().enumerate() {
                    let item = self.item(l, &i.to_string());
                    all.push(self.equal_parts(v, &item, span)?);
                }
                smt::and(all)
            }
            (Val::List(x), Val::List(y)) if x.len() != y.len() => "false".into(),
            (Val::List(x), Val::List(y)) => {
                let mut all = vec![];
                for (p, q) in x.iter().zip(y) {
                    all.push(self.equal_parts(p, q, span)?);
                }
                smt::and(all)
            }
            (Val::Term(Ty::List(..), s), Val::Term(Ty::List(..), t)) => {
                let len = format!("(len {s})");
                let last = smt::math("-", &len, "1");
                let inside = self.range("0".into(), last)?;
                let items = self.each(&inside, "Int", |cx, i| {
                    let (p, q) = (cx.item(a, i), cx.item(b, i));
                    cx.equal_parts(&p, &q, span)
                })?;
                smt::and([smt::eq(&len, &format!("(len {t})")), items])
            }
            _ if width(a).is_some() && width(a) == width(b) => {
                let mut all = vec![];
                for i in 0..width(a).unwrap_or(0) {
                    all.push(self.equal_parts(&part(a, i), &part(b, i), span)?);
                }
                smt::and(all)
            }
            (
                Val::Record(at, _) | Val::Term(Ty::Record(at), _),
                Val::Record(of, _) | Val::Term(Ty::Record(of), _),
            ) if at == of => {
                let mut all = vec![];
                for i in 0..self.m.fields(*at, 0).len() {
                    let (p, q) = (self.record_part(a, i, span)?, self.record_part(b, i, span)?);
                    all.push(self.equal(&p, &q, span)?);
                }
                smt::and(all)
            }
            (Val::Term(Ty::Union(x), s), Val::Term(Ty::Union(y), t)) if x == y => {
                let mut all = vec![];
                for (v, test) in self.variants(*x).into_iter().enumerate() {
                    let is = format!("({test} {s})");
                    all.push(smt::eq(&is, &format!("({test} {t})")));
                    let mut same = vec![];
                    for (i, ty) in self.field_types(*x, v)?.into_iter().enumerate() {
                        let field = self.selector(*x, v, i);
                        let of = |t: &str| Val::Term(ty.clone(), format!("({field} {t})"));
                        same.push(self.equal(&of(s), &of(t), span)?);
                    }
                    all.push(smt::implies(&is, &smt::and(same)));
                }
                smt::and(all)
            }
            (Val::Term(x, _), Val::Term(y, t)) => {
                // Either side can be a copy that stands for its name.
                let s = self.look(a, y, span).or_else(|_| {
                    self.look(b, x, span)?;
                    let Val::Term(_, s) = a else { unreachable!() };
                    Ok(s.clone())
                })?;
                smt::eq(&s, t)
            }
            _ => return self.stop(span, "this comparison"),
        })
    }

    pub fn record_part(&mut self, v: &Val, i: usize, span: Span) -> R<Val> {
        match v {
            Val::Record(_, vs) => Ok(vs[i].clone()),
            Val::Term(Ty::Record(at), t) => {
                let ty = self.field_types(*at, 0)?.swap_remove(i);
                Ok(Val::Term(ty, format!("({} {t})", self.selector(*at, 0, i))))
            }
            _ => self.stop(span, "this comparison"),
        }
    }

    /// An item of a list, without a check of the position.
    fn item(&self, list: &Val, i: &str) -> Val {
        if let Val::List(items) = list {
            let at = smt::number(i).and_then(|i| usize::try_from(i).ok());
            return at.and_then(|i| items.get(i)).cloned().unwrap_or(Val::None);
        }
        let Val::Term(Ty::List(t, _), term) = list else {
            return Val::None;
        };
        Val::Term((**t).clone(), smt::select(&format!("(items {term})"), i))
    }

    /// The value of a map for a key it has.
    fn at(&mut self, map: &Val, key: &str, span: Span) -> R<Val> {
        match map {
            Val::Map { keys, value } => Ok(value.with(&keys.var, key)),
            Val::Term(Ty::Map(_, v), t) => Ok(Val::Term((**v).clone(), smt::select(t, key))),
            _ => self.stop(span, "a position in this value"),
        }
    }

    /// The key of a map or the id of a copy, as a term.
    fn key(&mut self, set: &Set, key: &Val, why: &str, span: Span) -> R<String> {
        let term = self.looked_up(key, &set.elem, span)?;
        self.must(set.has(&term), why, span);
        Ok(term)
    }

    pub fn copy(&mut self, actor: usize, key: &Val, span: Span) -> R<String> {
        let key = &self.present(key, span);
        match key {
            Val::Term(Ty::Actor(a), t) if *a == actor => return Ok(t.clone()),
            _ => {}
        }
        let copies = self.copies(actor)?;
        // Also not the copy with the same key.
        if matches!(key, Val::Term(of @ Ty::Actor(_), _) if *of != copies.elem) {
            return self.stop(span, "a copy of another actor as an index");
        }
        let name = self.m.actors[actor].name;
        self.key(&copies, key, &format!("`{name}` has no such copy"), span)
    }

    pub fn index(&mut self, base: &Val, i: &Val, span: Span) -> R<Val> {
        match base {
            Val::Map { .. } | Val::Term(Ty::Map(..), _) => {
                let keys = self.set(base.clone(), span)?;
                let key = self.key(&keys, i, "the map has no such key", span)?;
                self.at(base, &key, span)
            }
            Val::Term(Ty::List(..), t) => {
                let i = self.number(i, span)?;
                let len = format!("(len {t})");
                let inside = smt::and([smt::less("<=", "0", &i), smt::less("<", &i, &len)]);
                self.must(inside, "the position is outside of the list", span);
                Ok(self.item(base, &i))
            }
            _ => {
                let i = self.number(i, span)?;
                let at = smt::number(&i).and_then(|n| usize::try_from(n).ok());
                match (at, width(base)) {
                    (Some(at), Some(n)) if at < n => return Ok(part(base, at)),
                    _ => {}
                }
                match base {
                    Val::List(items) if !items.is_empty() => {
                        let last = smt::int(items.len() as i64 - 1);
                        let inside = smt::between("0", &i, &last);
                        self.must(inside, "the position is outside of the list", span);
                        let mut found = items[0].clone();
                        for (at, item) in items.iter().enumerate().skip(1) {
                            let here = smt::eq(&i, &at.to_string());
                            found = self.choose(&here, item.clone(), found, span)?;
                            if found.too_long() {
                                return self.stop(span, "an expression that gets this long");
                            }
                        }
                        Ok(found)
                    }
                    _ => self.stop(span, "this position"),
                }
            }
        }
    }

    fn field(&mut self, env: &Env, base: &Val, name: &str, span: Span) -> R<Val> {
        match base {
            Val::Term(Ty::Actor(a), id) if name == "id" => {
                let copies = self.copies(*a)?;
                Ok(Val::Term(copies.elem, id.clone()))
            }
            Val::Term(Ty::Actor(a), id) => {
                let actor = &self.m.actors[*a];
                let Some(var) = actor.vars.iter().find(|v| v.name.name == name) else {
                    return self.stop(span, "this field");
                };
                let ty = self.ty(&var.ty)?;
                let Some(array) = env.state.get(&format!("{}.{name}", actor.name)) else {
                    return self.stop(span, "a variable here");
                };
                Ok(Val::Term(ty, smt::select(array, id)))
            }
            Val::Record(at, _) | Val::Term(Ty::Record(at), _) => {
                let fields = self.m.fields(*at, 0);
                match fields.iter().position(|f| f.name.name == name) {
                    Some(i) => self.record_part(base, i, span),
                    None => self.stop(span, "this field"),
                }
            }
            Val::Term(Ty::Union(at), t) => {
                let testers = self.variants(*at);
                let mut found = vec![];
                for (v, test) in testers.iter().enumerate() {
                    let fields = self.m.fields(*at, v);
                    if let Some(i) = fields.iter().position(|f| f.name.name == name) {
                        found.push((v, i, format!("({test} {t})")));
                    }
                }
                let [(v, i, test)] = found.as_slice() else {
                    return self.stop(span, "a field that several variants have");
                };
                self.must(
                    test.clone(),
                    format!("the value has no field `{name}`"),
                    span,
                );
                let ty = self.field_types(*at, *v)?.swap_remove(*i);
                Ok(Val::Term(
                    ty,
                    format!("({} {t})", self.selector(*at, *v, *i)),
                ))
            }
            _ => self.stop(span, "this field"),
        }
    }

    /// A choice between two values of one type.
    fn choose(&mut self, cond: &str, a: Val, b: Val, span: Span) -> R<Val> {
        if cond == "true" {
            return Ok(a);
        }
        if cond == "false" {
            return Ok(b);
        }
        let (of_a, of_b) = (self.type_of(&a), self.type_of(&b));
        let stored = matches!((&a, &b), (Val::Term(..), Val::Term(..))) && of_a == of_b;
        if let (Some(Ty::Map(..)), Some(Ty::Map(..)), false) = (&of_a, &of_b, stored) {
            return self.choose_map(cond, &a, &b, span);
        }
        let Some(ty) = self.type_of_all(&[&a, &b], span)? else {
            return match (&a, &b) {
                (Val::Empty, Val::Empty) => Ok(a),
                _ => self.stop(span, "this choice"),
            };
        };
        let x = self.under(cond.into(), |cx| cx.store(&a, &ty, span))?;
        let y = self.under(smt::not(cond), |cx| cx.store(&b, &ty, span))?;
        Ok(Val::Term(ty, smt::ite(cond, &x, &y)))
    }

    /// A choice between two maps that can have different keys.
    fn choose_map(&mut self, cond: &str, a: &Val, b: &Val, span: Span) -> R<Val> {
        let other = smt::not(cond);
        let (x, y) = (self.set(a.clone(), span)?, self.set(b.clone(), span)?);
        let elem = self.join(&x.elem, &y.elem, span)?;
        if sort(self.m, &x.elem) != sort(self.m, &y.elem) {
            return self.stop(span, "a choice between maps with keys of different types");
        }
        let part = |set: &Set, cond: &str, key: &str| smt::and([cond, &set.has(key)]);
        let has = |key: &str| smt::or([part(&x, cond, key), part(&y, &other, key)]);
        let items = x.items.as_ref().zip(y.items.as_ref()).map(|(x, y)| {
            let more = y.iter().filter(|(k, _)| x.iter().all(|(old, _)| old != k));
            let keys = x.iter().chain(more).map(|(k, _)| k);
            keys.map(|k| (k.clone(), has(k))).collect()
        });
        let keys = Set {
            elem,
            cond: has(&x.var),
            var: x.var.clone(),
            items,
            range: None,
            array: None,
        };
        let (p, q) = (self.at(a, &x.var, span)?, self.at(b, &x.var, span)?);
        let sort = sort(self.m, &x.elem);
        let value = self.inside(&x.var, &sort, &keys.cond, |cx| cx.choose(cond, p, q, span))?;
        Ok(Val::Map {
            value: Box::new(value),
            keys: Box::new(keys),
        })
    }

    // ---- Expressions ----

    pub fn eval(&mut self, env: &Env, e: &Expr) -> R<Val> {
        self.at = e.span;
        let value = self.eval_any(env, e)?;
        self.at = e.span;
        match value.too_long() || self.written > MOST_WRITTEN {
            true => self.stop(e.span, "an expression that gets this long"),
            false => Ok(value),
        }
    }

    fn eval_any(&mut self, env: &Env, e: &Expr) -> R<Val> {
        let span = e.span;
        Ok(match &e.kind {
            E::Int(n) => Val::int(smt::int(*n)),
            E::Bool(b) => Val::bool(b.to_string()),
            E::None => Val::None,
            E::EmptyBraces => Val::Empty,
            E::Name(n) => return self.name(env, &n.name, span),
            E::Field { base, field } => {
                let base = self.eval(env, base)?;
                return self.field(env, &base, &field.name, span);
            }
            E::Index { base, index } => {
                if let E::Name(n) = &base.kind {
                    let hidden = self.is_own(env, &n.name);
                    if let (Some(Name::Channel(c)), false) =
                        (self.m.names.get(n.name.as_str()), hidden)
                    {
                        if let Some(a) = self.m.channels[*c].per {
                            let key = self.eval(env, index)?;
                            let copy = self.copy(a, &key, span)?;
                            return self.messages(env, *c, Some(&copy), span);
                        }
                    }
                    if let (Some(Name::Actor(a)), false) =
                        (self.m.names.get(n.name.as_str()), hidden)
                    {
                        let key = self.eval(env, index)?;
                        return Ok(Val::Term(Ty::Actor(*a), self.copy(*a, &key, span)?));
                    }
                }
                let base = self.eval(env, base)?;
                let index = self.eval(env, index)?;
                return self.index(&base, &index, span);
            }
            E::Call { callee, args } => return self.call(env, callee, args, span),
            E::Record { name, fields } => {
                let Some(Name::Type(TypeDef::Record(decl), at)) =
                    self.m.names.get(name.name.as_str())
                else {
                    return self.stop(span, "this record");
                };
                let mut values = vec![];
                for f in decl {
                    let Some((_, v)) = fields.iter().find(|(n, _)| n.name == f.name.name) else {
                        return self.stop(span, "this record");
                    };
                    let mut value = self.eval(env, v)?;
                    let ty = self.ty(&f.ty)?;
                    if !matches!(ty, Ty::Opt(_)) {
                        value = self.present(&value, span);
                    }
                    let term = self.store(&value, &ty, span)?;
                    let why = format!("`{}` gets a value outside its type", f.name.name);
                    self.must_fit(&ty, &term, why, span)?;
                    values.push(Val::Term(ty, term));
                }
                Val::Record(*at, values)
            }
            E::Unary { op, operand } => match op {
                U::Neg => Val::int(smt::math("-", "0", &self.int(env, operand)?)),
                U::Not => Val::bool(smt::not(&self.truth(env, operand)?)),
                U::Was => {
                    self.was = true;
                    // In an initial state, `was x` is `x`.
                    let mut env = env.clone();
                    env.state = env.before.unwrap_or(env.state);
                    return self.eval(&env, operand);
                }
                U::Enabled => return self.stop(span, "`enabled`"),
                _ => return self.stop(span, "a temporal rule inside another expression"),
            },
            E::Binary { op, lhs, rhs } => return self.binary(env, *op, lhs, rhs, span),
            E::Cond {
                then,
                cond,
                otherwise,
            } => {
                let c = self.truth(env, cond)?;
                let a = self.under(c.clone(), |cx| cx.eval(env, then))?;
                let b = self.under(smt::not(&c), |cx| cx.eval(env, otherwise))?;
                return self.choose(&c, a, b, span);
            }
            E::Tuple(es) if es.len() > WIDEST => return self.stop(span, TOO_WIDE),
            E::Tuple(es) => Val::Tuple(self.values(env, es)?),
            E::List(es) => Val::List(self.values(env, es)?),
            E::Set(es) => {
                let values = self.values(env, es)?;
                Val::Set(Box::new(
                    self.members(&values.iter().collect::<Vec<_>>(), span)?,
                ))
            }
            E::MapLit(pairs) => {
                let (keys, values): (Vec<_>, Vec<_>) = pairs.iter().cloned().unzip();
                let keys = self.eval(env, &Expr::new(E::Set(keys), span))?;
                let keys = self.set(keys, span)?;
                let mut value: Option<Val> = None;
                let items = keys.items.clone().unwrap_or_default();
                // The last one counts if a key is there twice.
                for ((key, _), v) in items.iter().zip(&values) {
                    let v = self.eval(env, v)?;
                    value = Some(match value {
                        Some(rest) => {
                            let sort = sort(self.m, &keys.elem);
                            let here = smt::eq(&keys.var, key);
                            self.inside(&keys.var, &sort, &keys.cond, |cx| {
                                cx.choose(&here, v, rest, span)
                            })?
                        }
                        None => v,
                    });
                }
                match value {
                    Some(value) => Val::Map {
                        keys: Box::new(keys),
                        value: Box::new(value),
                    },
                    None => Val::Empty,
                }
            }
            E::Comprehension {
                kind,
                element,
                value,
                names,
                domain,
                filter,
            } => {
                let domain = self.eval(env, domain)?;
                let [name] = names.as_slice() else {
                    return self.stop(span, "a comprehension with several names");
                };
                let filter = filter.as_deref();
                if *kind == CollectionKind::List {
                    return self.listed(env, &name.name, domain, filter, element, span);
                }
                let domain = self.set(domain, span)?;
                match kind {
                    CollectionKind::List => unreachable!(),
                    CollectionKind::Map => {
                        let same = matches!(&element.kind, E::Name(n) if n.name == name.name);
                        let (true, None, Some(value)) = (same, filter, value) else {
                            return self.stop(span, "this map comprehension");
                        };
                        return self.map(env, &name.name, domain, value);
                    }
                    CollectionKind::Set => {
                        return self.gather(env, &name.name, &domain, filter, element, span)
                    }
                }
            }
            E::Quantifier {
                kind,
                names,
                domain,
                filter,
                body,
            } => {
                let over = self.eval(env, domain)?;
                let list = Some(over.clone())
                    .filter(is_list)
                    .filter(|_| *kind != Q::Map);
                let domain = match (&list, kind) {
                    (Some(Val::List(items)), _) => {
                        let places = 0..items.len();
                        let places = places.map(|i| (i.to_string(), "true".into()));
                        self.items(Ty::Int, places.collect())
                    }
                    // Through the positions, which needs no search for one.
                    // An item counts as often as the list has it.
                    (Some(Val::Term(Ty::List(_, max), t)), _) if short(t, max).is_some() => {
                        self.items(Ty::Int, short(t, max).unwrap_or_default())
                    }
                    (Some(Val::Term(_, t)), Q::All | Q::ForEach | Q::Some) => {
                        let last = smt::math("-", &format!("(len {t})"), "1");
                        self.range("0".into(), last)?
                    }
                    (_, Q::Count | Q::Sum) if is_list(&over) => {
                        return self.stop(span, "a count or sum over a list of any size");
                    }
                    _ => self.set(over, domain.span)?,
                };
                let names: Vec<_> = names.iter().map(|n| n.name.as_str()).collect();
                let filter = filter.as_deref();
                let over = Over { domain, list };
                match kind {
                    Q::All | Q::ForEach => {
                        Val::bool(self.quantify(env, &names, &over, filter, body, true)?)
                    }
                    Q::Some => Val::bool(self.quantify(env, &names, &over, filter, body, false)?),
                    Q::Map => match (names.as_slice(), filter) {
                        ([name], None) => return self.map(env, name, over.domain, body),
                        _ => return self.stop(span, "this map"),
                    },
                    Q::Choose => return self.stop(span, "`choose`"),
                    Q::Count | Q::Sum => {
                        let count = *kind == Q::Count;
                        let [name] = names.as_slice() else {
                            return self.stop(span, "a count with several names");
                        };
                        return self.total(&over.domain, count, span, |cx, at| {
                            let env = env.bind(name, over.item(cx, at));
                            let in_filter = match filter {
                                Some(f) => cx.truth(&env, f)?,
                                None => "true".into(),
                            };
                            cx.under(in_filter.clone(), |cx| {
                                Ok(if count {
                                    let holds = cx.truth(&env, body)?;
                                    smt::ite(&smt::and([&in_filter, &holds]), "1", "0")
                                } else {
                                    smt::ite(&in_filter, &cx.int(&env, body)?, "0")
                                })
                            })
                        });
                    }
                }
            }
            E::IsAt { subject, step } => {
                let (a, id) = self.actor(env, subject)?;
                let Some(places) = self.labels[a].get(&step.name) else {
                    return self.stop(span, "this step");
                };
                let Some(at) = env.state.get(&format!("{}@", self.m.actors[a].name)) else {
                    return self.stop(span, "the step of a process here");
                };
                let at = smt::select(at, &id);
                let places = places.iter().map(|p| smt::eq(&at, &p.to_string()));
                Val::bool(smt::or(places))
            }
            E::IsDone(subject) => {
                let (a, id) = self.actor(env, subject)?;
                let Some(at) = env.state.get(&format!("{}@", self.m.actors[a].name)) else {
                    return match self.m.actors[a].process {
                        None => Ok(Val::bool("false".into())),
                        Some(_) => self.stop(span, "the step of a process here"),
                    };
                };
                Val::bool(smt::eq(&smt::select(at, &id), &smt::int(-1)))
            }
            E::Fold { .. } => return self.stop(span, "`fold`"),
            E::LastStep(_) => return self.stop(span, "`last step is`"),
            E::Expired(timer) => {
                let left = self.eval(env, timer)?;
                Val::bool(match left {
                    Val::Term(Ty::Opt(ty), t) if ty.is_int() => {
                        smt::and([smt::not(&is_none(&t)), smt::eq(&some(&t), "0")])
                    }
                    Val::Term(ty, t) if ty.is_int() => smt::eq(&t, "0"),
                    // Not even a copy with the key 0.
                    _ => "false".into(),
                })
            }
            E::Str(_) | E::Message { .. } | E::Seq { .. } => {
                return self.stop(span, "an event pattern")
            }
        })
    }

    fn values(&mut self, env: &Env, es: &[Expr]) -> R<Vec<Val>> {
        es.iter().map(|e| self.eval(env, e)).collect()
    }

    fn actor(&mut self, env: &Env, e: &Expr) -> R<(usize, String)> {
        match self.eval(env, e)? {
            Val::Term(Ty::Actor(a), id) => Ok((a, id)),
            _ => self.stop(e.span, "this value as a copy of an actor"),
        }
    }

    fn map(&mut self, env: &Env, name: &str, keys: Set, value: &Expr) -> R<Val> {
        let sort = sort(self.m, &keys.elem);
        let env = env.bind(name, Val::Term(keys.elem.clone(), keys.var.clone()));
        let cond = keys.cond.clone();
        let value = self.inside(&keys.var, &sort, &cond, |cx| cx.eval(&env, value))?;
        Ok(Val::Map {
            keys: Box::new(keys),
            value: Box::new(value),
        })
    }

    /// `[element for name in domain if filter]`, if its length is known.
    fn listed(
        &mut self,
        env: &Env,
        name: &str,
        domain: Val,
        filter: Option<&Expr>,
        element: &Expr,
        span: Span,
    ) -> R<Val> {
        let mut out = vec![];
        for (item, held) in self.in_order(domain, span)? {
            let env = env.bind(name, item);
            let kept = self.under(held.clone(), |cx| match filter {
                Some(f) => cx.truth(&env, f),
                None => Ok("true".into()),
            })?;
            match smt::and([held, kept]).as_str() {
                "true" => out.push(self.eval(&env, element)?),
                "false" => {}
                _ => return self.stop(span, "a list with a length that depends on the state"),
            }
        }
        Ok(Val::List(out))
    }

    /// The set of all subsets.
    fn powerset(&mut self, set: Set, span: Span) -> R<Val> {
        // The checker has a limit too.
        let items = match set.items {
            Some(items) if items.len() <= 16 => items,
            _ => {
                return self.stop(
                    span,
                    "`powerset` of a set without a known list of at most 16 possible members",
                )
            }
        };
        // With its bounds, a subset has few possible members.
        let member = match (&set.elem, set.range) {
            (Ty::Int, Some((lo, hi))) => Ty::Range(lo, hi),
            (elem, _) => elem.clone(),
        };
        let elem = Ty::Set(Box::new(member));
        let sort = sort(self.m, &set.elem);
        if items.len() > 6 {
            let (var, member) = (self.fresh(), self.fresh());
            let has = smt::or(
                items
                    .iter()
                    .map(|(i, c)| smt::and([c, &smt::eq(i, &member)])),
            );
            let held = smt::implies(&smt::select(&var, &member), &has);
            return Ok(Val::Set(Box::new(Set {
                elem,
                cond: forall(&member, &sort, &held),
                var,
                items: None,
                range: None,
                array: None,
            })));
        }
        let empty = format!("((as const (Array {sort} Bool)) false)");
        let mut all = vec![(empty, "true".to_owned())];
        for (item, held) in &items {
            for (set, cond) in all.clone() {
                all.push((smt::store(&set, item, "true"), smt::and([&cond, held])));
            }
        }
        Ok(Val::Set(Box::new(self.items(elem, all))))
    }

    /// `{element for name in domain if filter}`
    fn gather(
        &mut self,
        env: &Env,
        name: &str,
        domain: &Set,
        filter: Option<&Expr>,
        element: &Expr,
        span: Span,
    ) -> R<Val> {
        let one = |cx: &mut Self, item: &str| -> R<(String, Val)> {
            let env = env.bind(name, Val::Term(domain.elem.clone(), item.into()));
            let cond = match filter {
                Some(f) => cx.truth(&env, f)?,
                None => "true".into(),
            };
            let value = cx.under(cond.clone(), |cx| cx.eval(&env, element))?;
            Ok((cond, value))
        };
        if let Some(items) = &domain.items {
            let mut out = vec![];
            for (item, held) in items {
                let (cond, value) = self.under(held.clone(), |cx| one(cx, item))?;
                out.push((value, smt::and([held, &cond])));
            }
            let values: Vec<_> = out.iter().map(|(v, _)| v).collect();
            let mut set = self.members(&values, span)?;
            let items = set.items.take().unwrap_or_default().into_iter();
            let items = items.zip(out).map(|((item, _), (_, cond))| (item, cond));
            return Ok(Val::Set(Box::new(self.items(set.elem, items.collect()))));
        }
        let sort = sort(self.m, &domain.elem);
        let var = domain.var.clone();
        let (cond, value) = self.inside(&var, &sort, &domain.cond, |cx| one(cx, &var))?;
        let Some(ty) = self.type_of(&value) else {
            return self.stop(span, "a set of these values");
        };
        self.only_equal(&ty, span)?;
        let term = self.store(&value, &ty, span)?;
        let cond = smt::and([&domain.cond, &cond]);
        if term == var && ty == domain.elem {
            return Ok(Val::Set(Box::new(Set {
                cond,
                array: None,
                ..domain.clone()
            })));
        }
        let member = self.fresh();
        let some = exists(&var, &sort, &smt::and([cond, smt::eq(&term, &member)]));
        Ok(Val::Set(Box::new(Set {
            elem: if ty.is_int() { Ty::Int } else { ty },
            var: member,
            cond: some,
            items: None,
            range: None,
            array: None,
        })))
    }

    fn quantify(
        &mut self,
        env: &Env,
        names: &[&str],
        over: &Over,
        filter: Option<&Expr>,
        body: &Expr,
        all: bool,
    ) -> R<String> {
        let Some((name, rest)) = names.split_first() else {
            let cond = match filter {
                Some(f) => self.truth(env, f)?,
                None => "true".into(),
            };
            let body = self.under(cond.clone(), |cx| cx.truth(env, body))?;
            return Ok(if all {
                smt::implies(&cond, &body)
            } else {
                smt::and([cond, body])
            });
        };
        // Each name needs a variable of its own.
        let mut own = over.domain.clone();
        own.var = self.fresh();
        own.cond = own.cond.replace(&over.domain.var, &own.var);
        let sort = sort(self.m, &own.elem);
        let start = self.duties.len();
        let holds = self.each(&own, &sort, |cx, at| {
            let env = env.bind(name, over.item(cx, at));
            let part = cx.quantify(&env, rest, over, filter, body, all)?;
            Ok(if all { part } else { smt::not(&part) })
        })?;
        rely_where(&holds, &mut self.duties[start..]);
        Ok(if all { holds } else { smt::not(&holds) })
    }

    /// Adds up a value over a set.
    fn total(
        &mut self,
        set: &Set,
        count: bool,
        span: Span,
        mut value: impl FnMut(&mut Self, &str) -> R<String>,
    ) -> R<Val> {
        if let Some(items) = &set.items {
            let mut all = vec![];
            for (i, (item, cond)) in items.iter().enumerate() {
                // An item written twice counts once.
                let again = items[..i]
                    .iter()
                    .map(|(other, held)| smt::and([held, &smt::eq(other, item)]));
                let new = smt::and([cond, &smt::not(&smt::or(again))]);
                let value = self.under(new.clone(), |cx| value(cx, item))?;
                all.push(smt::ite(&new, &value, "0"));
            }
            return Ok(Val::int(smt::sum(&all)));
        }
        let sort = sort(self.m, &set.elem);
        let var = set.var.clone();
        let value = self.inside(&var, &sort, &set.cond, |cx| value(cx, &var))?;
        let value = smt::ite(&set.cond, &value, "0");
        if self.quantified.iter().any(|v| value.contains(v)) {
            let what = "a count or sum of any size that depends on the name of a quantifier";
            return self.stop(span, what);
        }
        let hole = |v: &str, var: &str| v.replace(var, "_");
        let known = self
            .totals
            .iter()
            .find(|t| t.sort == sort && hole(&t.value, &t.var) == hole(&value, &var));
        if let Some(known) = known {
            return Ok(Val::int(known.name.clone()));
        }
        let name = format!("total!{}!", self.totals.len());
        self.totals.push(Total {
            name: name.clone(),
            sort,
            var,
            value,
            range: set.range.clone(),
            count,
        });
        Ok(Val::int(name))
    }

    /// Whether a name here is a local one or belongs to the actor, so that it
    /// hides one of the model.
    fn is_own(&self, env: &Env, name: &str) -> bool {
        let of_actor = |(a, _): &(usize, String)| {
            let actor = &self.m.actors[*a];
            actor.vars.iter().any(|v| v.name.name == name) || actor.defs.contains_key(name)
        };
        env.locals.iter().any(|(l, _)| l == name) || env.me.as_ref().is_some_and(of_actor)
    }

    fn name(&mut self, env: &Env, name: &str, span: Span) -> R<Val> {
        if let Some((_, v)) = env.locals.iter().rev().find(|(n, _)| n == name) {
            return Ok(v.clone());
        }
        if let Some((a, id)) = &env.me {
            let me = Val::Term(Ty::Actor(*a), id.clone());
            if name == "me" {
                return Ok(me);
            }
            let actor = &self.m.actors[*a];
            if actor.vars.iter().any(|v| v.name.name == name) {
                return self.field(env, &me, name, span);
            }
            if let Some(def) = actor.defs.get(name) {
                return self.apply(env, def, vec![], true, span);
            }
        }
        Ok(match self.m.names.get(name) {
            Some(Name::Any) => Val::int(match self.fixed.get(name) {
                Some(n) => smt::int(*n),
                None => format!("c_{name}"),
            }),
            Some(Name::Const(e)) => {
                let empty = State::new();
                return self.eval(&Env::new(&empty), e);
            }
            Some(Name::Sym(n)) => {
                let id = smt::int(*n);
                let ty = Ty::OneOf {
                    names: true,
                    items: vec![id.clone()],
                };
                Val::Term(ty, id)
            }
            Some(Name::Variant(at, _)) => Val::Term(Ty::Union(*at), format!("C_{name}")),
            Some(Name::Var(v)) => {
                let Some(term) = env.state.get(name) else {
                    return self.stop(span, "a variable here");
                };
                Val::Term(self.ty(&v.ty)?, term.clone())
            }
            Some(Name::Def(d)) => return self.apply(env, d, vec![], false, span),
            Some(Name::Actor(a)) => {
                let ty = Ty::Actor(*a);
                match self.m.actors[*a].copies {
                    Multiplicity::Single => Val::Term(ty, "1".into()),
                    _ => Val::Set(Box::new(self.all(&ty)?)),
                }
            }
            Some(Name::Type(def, at)) => {
                let ty = self.declared(def, *at)?;
                Val::Set(Box::new(self.all(&ty)?))
            }
            Some(Name::Channel(c)) => return self.messages(env, *c, None, span),
            None => return self.stop(span, &format!("the name `{name}`")),
        })
    }

    /// The messages that wait in a channel, as a list.
    fn messages(&mut self, env: &Env, at: usize, copy: Option<&str>, span: Span) -> R<Val> {
        let channel = &self.m.channels[at];
        let Some(all) = env.state.get(channel.name) else {
            return self.stop(span, "a channel here");
        };
        let term = match copy {
            Some(id) => smt::select(all, id),
            None => all.clone(),
        };
        Ok(Val::Term(self.queue_type(channel)?, term))
    }

    /// The type of a list with the messages of one queue.
    pub fn queue_type(&mut self, channel: &Channel) -> R<Ty> {
        let empty = State::new();
        let capacity = self.int(&Env::new(&empty), channel.capacity)?;
        Ok(Ty::List(Box::new(self.ty(channel.message)?), capacity))
    }

    fn apply(
        &mut self,
        env: &Env,
        def: &qedo_core::ast::DefDecl,
        args: Vec<Val>,
        own: bool,
        span: Span,
    ) -> R<Val> {
        if env.depth > 32 {
            return self.stop(span, "deep recursion");
        }
        let locals = def.params.iter().map(|p| p.name.name.clone()).zip(args);
        let inner = Env {
            locals: locals.collect(),
            depth: env.depth + 1,
            // A definition of the model does not see the names of an actor.
            me: env.me.clone().filter(|_| own),
            ..env.clone()
        };
        self.eval(&inner, &def.body)
    }

    fn call(&mut self, env: &Env, callee: &Expr, args: &[Arg], span: Span) -> R<Val> {
        let E::Name(n) = &callee.kind else {
            return self.stop(span, "this call");
        };
        let name = n.name.as_str();
        let own = env
            .me
            .as_ref()
            .and_then(|(a, _)| self.m.actors[*a].defs.get(name));
        let global = match self.m.names.get(name) {
            Some(Name::Def(d)) => Some(d),
            Some(Name::Variant(at, v)) if own.is_none() => {
                return self.variant(env, *at, *v, args, span)
            }
            _ => None,
        };
        let mut values = vec![];
        for a in args {
            values.push(self.eval(env, &a.value)?);
        }
        match own.or(global) {
            Some(def) => self.apply(env, def, values, own.is_some(), span),
            None => self.builtin(name, &values, span),
        }
    }

    fn variant(&mut self, env: &Env, at: usize, v: usize, args: &[Arg], span: Span) -> R<Val> {
        let types = self.field_types(at, v)?;
        let mut fields = vec![];
        for (i, (field, ty)) in self.m.fields(at, v).iter().zip(&types).enumerate() {
            let arg = args.iter().enumerate().find(|(j, a)| match &a.name {
                Some(n) => n.name == field.name.name,
                None => *j == i,
            });
            let Some((_, arg)) = arg else {
                return self.stop(span, "this message");
            };
            let mut value = self.eval(env, &arg.value)?;
            if !matches!(ty, Ty::Opt(_)) {
                value = self.present(&value, span);
            }
            let term = self.store(&value, ty, span)?;
            self.must_fit(
                ty,
                &term,
                format!("`{}` gets a value outside its type", field.name.name),
                span,
            )?;
            fields.push(term);
        }
        let (_, TypeDef::Union(variants)) = self.m.types[at] else {
            return self.stop(span, "this message");
        };
        let name = &variants[v].name.name;
        Ok(Val::Term(
            Ty::Union(at),
            format!("(C_{name} {})", fields.join(" ")),
        ))
    }

    fn builtin(&mut self, name: &str, args: &[Val], span: Span) -> R<Val> {
        let number = |v: &Val| match v {
            Val::Term(ty, t) if ty.is_int() => Some(t.clone()),
            _ => None,
        };
        Ok(match (name, args) {
            ("min" | "max", [a, b]) => {
                let (Some(a), Some(b)) = (number(a), number(b)) else {
                    return self.stop(span, "this comparison");
                };
                let op = if name == "min" { "<=" } else { ">=" };
                Val::int(smt::ite(&smt::less(op, &a, &b), &a, &b))
            }
            ("min" | "max" | "first" | "last", [v]) if !is_list(v) => {
                let set = match name {
                    "min" | "max" => self.set(v.clone(), span)?,
                    _ => self.only_set(v.clone(), span)?,
                };
                self.extreme(&set, matches!(name, "min" | "first"), span)?
            }
            ("abs", [v]) => {
                let Some(t) = number(v) else {
                    return self.stop(span, "this value as a number");
                };
                let negative = smt::less("<", &t, "0");
                Val::int(smt::ite(&negative, &smt::math("-", "0", &t), &t))
            }
            ("len", [Val::Term(Ty::List(..), t)]) => Val::int(format!("(len {t})")),
            ("len", [Val::List(vs)]) => Val::int(vs.len().to_string()),
            ("len", [v]) => {
                let set = self.set(v.clone(), span)?;
                return self.total(&set, true, span, |_, _| Ok("1".into()));
            }
            ("first" | "last" | "rest", [l @ Val::Term(ty @ Ty::List(..), t)]) => {
                let len = format!("(len {t})");
                self.must(
                    smt::less(">", &len, "0"),
                    format!("`{name}` of an empty list"),
                    span,
                );
                let last = smt::math("-", &len, "1");
                match name {
                    "first" => self.item(l, "0"),
                    "last" => self.item(l, &last),
                    _ => {
                        let i = self.fresh();
                        let next = smt::math("+", &i, "1");
                        let next = smt::select(&format!("(items {t})"), &next);
                        let items = format!("(lambda (({i} Int)) {next})");
                        Val::Term(ty.clone(), format!("(lst {last} {items})"))
                    }
                }
            }
            ("append", [Val::Term(Ty::List(elem, most), t), v]) => {
                let of = self.type_of_all(&[v], span)?.unwrap_or(Ty::clone(elem));
                let of = self.join(elem, &of, span)?;
                if sort(self.m, &of) != sort(self.m, elem) {
                    return self.stop(span, "a value of another type here");
                }
                let v = self.store(v, &of, span)?;
                let len = format!("(len {t})");
                let items = smt::store(&format!("(items {t})"), &len, &v);
                Val::Term(
                    Ty::List(Box::new(of), smt::math("+", most, "1")),
                    format!("(lst {} {items})", smt::math("+", &len, "1")),
                )
            }
            ("with" | "without", [s, v]) => {
                let one = self.members(&[v], span)?;
                let op = if name == "with" { B::Union } else { B::Sub };
                let set = self.only_set(s.clone(), span)?;
                self.combine(op, set, one, span)?
            }
            ("powerset", [v]) => {
                let set = self.only_set(v.clone(), span)?;
                self.powerset(set, span)?
            }
            ("keys", [v @ (Val::Map { .. } | Val::Empty | Val::Term(Ty::Map(..), _))]) => {
                Val::Set(Box::new(self.set(v.clone(), span)?))
            }
            _ => return self.stop(span, &format!("`{name}`")),
        })
    }

    /// The smallest or largest number of a set.
    fn extreme(&mut self, set: &Set, small: bool, span: Span) -> R<Val> {
        if !set.elem.is_int() {
            return self.stop(span, "the smallest or largest of these values");
        }
        let Some(items) = &set.items else {
            return self.stop(span, "the smallest or largest number of a set of any size");
        };
        self.must(
            smt::or(items.iter().map(|(_, c)| c)),
            "the smallest or largest number of an empty set",
            span,
        );
        let op = if small { "<=" } else { ">=" };
        // The value and whether there is one.
        let (mut best, mut any) = (String::from("0"), String::from("false"));
        for (item, cond) in items {
            let better = smt::and([
                cond.clone(),
                smt::or([smt::not(&any), smt::less(op, item, &best)]),
            ]);
            best = smt::ite(&better, item, &best);
            any = smt::or([&any, cond]);
        }
        Ok(Val::int(best))
    }

    fn combine(&mut self, op: B, a: Set, b: Set, span: Span) -> R<Val> {
        let empty = |s: &Set| s.items.as_ref().is_some_and(Vec::is_empty);
        if empty(&a) && op != B::Union {
            return Ok(Val::Set(Box::new(a)));
        }
        if empty(&b) || empty(&a) {
            let rest = match op {
                B::Intersect => b,
                _ if empty(&b) => a,
                _ => b,
            };
            return Ok(Val::Set(Box::new(rest)));
        }
        let (a, b) = self.exactly(|cx| cx.same_type(a, b, span))?;
        let elem = match op {
            B::Union => self.join(&a.elem, &b.elem, span)?,
            _ => a.elem.clone(),
        };
        let member = |x: String, y: String| match op {
            B::Union => smt::or([x, y]),
            B::Intersect => smt::and([x, y]),
            _ => smt::and([x, smt::not(&y)]),
        };
        // Adding or removing single members keeps a stored set simple.
        let array = match (&a.array, &b.items, op) {
            (Some(array), Some(items), B::Union | B::Sub) if b.array.is_none() => {
                changed(array, items, |old, cond| member(old, cond.clone()))
            }
            _ => None,
        };
        let items = match (&a.items, &b.items) {
            (Some(x), Some(y)) if op == B::Union => {
                let mut items = x.clone();
                for (item, cond) in y {
                    match items.iter_mut().find(|(i, _)| i == item) {
                        Some((_, c)) => *c = smt::or([&*c, cond]),
                        None => items.push((item.clone(), cond.clone())),
                    }
                }
                Some(items)
            }
            (Some(x), _) if op != B::Union => {
                let (mut items, mut len) = (vec![], 0);
                for (item, cond) in x {
                    let cond = member(cond.clone(), b.has(item));
                    len += cond.len();
                    if len > LONGEST_VALUE {
                        return self.stop(span, "an expression that gets this long");
                    }
                    items.push((item.clone(), cond));
                }
                Some(items)
            }
            _ => None,
        };
        let cond = match &array {
            Some(array) => smt::select(array, &a.var),
            None => member(a.cond.clone(), b.cond.replace(&b.var, &a.var)),
        };
        // A union can have members outside of the range of the first set.
        let range = match op {
            B::Union if a.elem == b.elem && matches!(elem, Ty::Actor(_)) => a.range.or(b.range),
            B::Union => {
                let of = |s: &Set| s.range.clone().or(bounds(&s.elem));
                hull(&of(&a), &of(&b))
            }
            _ => a.range,
        };
        Ok(Val::Set(Box::new(Set {
            elem,
            var: a.var,
            cond,
            items,
            range,
            array,
        })))
    }

    fn binary(&mut self, env: &Env, op: B, lhs: &Expr, rhs: &Expr, span: Span) -> R<Val> {
        if let B::And | B::Or | B::Implies = op {
            let a = self.truth(env, lhs)?;
            let guard = if op == B::Or { smt::not(&a) } else { a.clone() };
            let b = self.under(guard, |cx| cx.truth(env, rhs))?;
            return Ok(Val::bool(match op {
                B::And => smt::and([a, b]),
                B::Or => smt::or([a, b]),
                _ => smt::implies(&a, &b),
            }));
        }
        let a = self.eval(env, lhs)?;
        let b = self.eval(env, rhs)?;
        if self.m.refined.contains(&span) {
            self.same_kinds(op, &a, &b, span)?;
        }
        Ok(match op {
            B::Eq => Val::bool(self.equal(&a, &b, span)?),
            B::Ne => Val::bool(smt::not(&self.equal(&a, &b, span)?)),
            B::In | B::NotIn => {
                let set = self.set(b, rhs.span)?;
                let held = self.contains(&set, &a, span)?;
                Val::bool(if op == B::In { held } else { smt::not(&held) })
            }
            B::Range => {
                let (lo, hi) = (self.number(&a, span)?, self.number(&b, span)?);
                Val::Set(Box::new(self.range(lo, hi)?))
            }
            B::Subset => {
                let (a, b) = (self.only_set(a, span)?, self.only_set(b, span)?);
                let (a, b) = self.exactly(|cx| cx.same_type(a, b, span))?;
                let sort = sort(self.m, &a.elem);
                Val::bool(self.each(&a, &sort, |_, x| Ok(b.has(x)))?)
            }
            B::Union | B::Intersect => {
                let (a, b) = (self.only_set(a, span)?, self.only_set(b, span)?);
                self.combine(op, a, b, span)?
            }
            B::Sub if is_set(&a) => {
                let (a, b) = (self.only_set(a, span)?, self.only_set(b, span)?);
                self.combine(op, a, b, span)?
            }
            // The checker has made sure that both are lists.
            B::Add if is_list(&a) => match (a, b) {
                (Val::List(a), Val::List(b)) => Val::List([a, b].concat()),
                _ => return self.stop(span, "`+` for lists of any size"),
            },
            B::Lt | B::Le | B::Gt | B::Ge => Val::bool(self.compare(op, &a, &b, span)?),
            _ => {
                let (a, b) = (self.number(&a, span)?, self.number(&b, span)?);
                Val::int(self.arithmetic(op, &a, &b, span)?)
            }
        })
    }

    /// Stops at a comparison of different kinds of values in a rule that
    /// `refines` stands for, which fails in the checker too.
    fn same_kinds(&mut self, op: B, a: &Val, b: &Val, span: Span) -> R<()> {
        let mut kinds = [None, None];
        for (kind, v) in kinds.iter_mut().zip([a, b]) {
            *kind = match self.type_of_all(&[v], span) {
                // A map to `{}` has no type yet.
                Err(_) if matches!(v, Val::Map { .. }) => None,
                kind => kind?,
            };
        }
        let member = matches!(op, B::In | B::NotIn);
        if member {
            kinds[1] = match kinds[1].take() {
                Some(Ty::Set(one) | Ty::List(one, _) | Ty::Map(one, _)) => Some(*one),
                // Not every map has a type of its own.
                _ => match b {
                    Val::Map { keys, .. } => Some(keys.elem.clone()),
                    _ => None,
                },
            };
        } else if !matches!(
            op,
            B::Eq | B::Ne | B::Subset | B::Union | B::Intersect | B::Sub
        ) {
            return Ok(());
        }
        let [Some(a), Some(b)] = kinds else {
            return Ok(());
        };
        let one = |t: Ty| match t {
            Ty::Opt(t) => *t,
            t => t,
        };
        let (a, b) = (one(a), one(b));
        // A copy of `actor A in S` equals its member of `S`.
        let mut same = same_kind(&a, &b);
        for (x, y) in [(&a, &b), (&b, &a)] {
            let Ty::Actor(at) = x else { continue };
            if !(member && std::ptr::eq(x, &b)) {
                same |= self.stands(*at, y)?;
            }
        }
        if same {
            return Ok(());
        }
        self.stop(span, "a comparison of different kinds of values")
    }

    pub fn contains(&mut self, set: &Set, v: &Val, span: Span) -> R<String> {
        match (v, &set.elem) {
            (Val::Term(Ty::Opt(t), term), elem) if !matches!(elem, Ty::Opt(_)) => {
                let inner = Val::Term((**t).clone(), some(term));
                let held = self.contains(set, &inner, span)?;
                Ok(smt::and([smt::not(&is_none(term)), held]))
            }
            (Val::None, elem) if !matches!(elem, Ty::Opt(_)) => Ok("false".into()),
            (_, elem) => {
                let term = self.looked_up(v, elem, span)?;
                Ok(set.has(&term))
            }
        }
    }

    fn compare(&mut self, op: B, a: &Val, b: &Val, span: Span) -> R<String> {
        let symbol = match op {
            B::Lt => "<",
            B::Le => "<=",
            B::Gt => ">",
            _ => ">=",
        };
        let Some(n) = width(a).filter(|n| Some(*n) == width(b)) else {
            let (a, b) = (self.number(a, span)?, self.number(b, span)?);
            return Ok(smt::less(symbol, &a, &b));
        };
        // Tuples are compared from the first number to the last.
        let mut out = if symbol.len() == 2 { "true" } else { "false" }.to_owned();
        for i in (0..n).rev() {
            let x = self.number(&part(a, i), span)?;
            let y = self.number(&part(b, i), span)?;
            let first = smt::less(&symbol[..1], &x, &y);
            out = smt::or([first, smt::and([smt::eq(&x, &y), out])]);
        }
        Ok(out)
    }

    fn arithmetic(&mut self, op: B, a: &str, b: &str, span: Span) -> R<String> {
        let symbol = match op {
            B::Add => "+",
            B::Sub => "-",
            B::Mul => "*",
            _ => {
                self.must(smt::not(&smt::eq(b, "0")), "division by zero", span);
                let known = smt::number(a).zip(smt::number(b)).filter(|(_, y)| *y != 0);
                return Ok(match (op, known) {
                    (B::Mod, Some((x, y))) => smt::int(x.rem_euclid(y)),
                    (_, Some((x, y))) => smt::int(x / y),
                    (B::Mod, None) => format!("(mod {a} {b})"),
                    // `/` rounds toward zero, and `div` does not.
                    _ => {
                        let quotient = format!("(div (abs {a}) (abs {b}))");
                        let same = smt::eq(&smt::less("<", a, "0"), &smt::less("<", b, "0"));
                        smt::ite(&same, &quotient, &format!("(- {quotient})"))
                    }
                });
            }
        };
        Ok(smt::math(symbol, a, b))
    }
}

pub fn is_none(term: &str) -> String {
    if term.starts_with("(as none ") {
        "true".into()
    } else if term.starts_with("(some ") {
        "false".into()
    } else {
        // `(_ is none)` is ambiguous with optional values of several types.
        format!("(match {term} ((none true) ((some some!) false)))")
    }
}

/// What a quantifier goes through: a set, or the positions of a list.
struct Over {
    domain: Set,
    list: Option<Val>,
}

impl Over {
    fn item(&self, cx: &Cx, at: &str) -> Val {
        match &self.list {
            Some(list) => cx.item(list, at),
            None => Val::Term(self.domain.elem.clone(), at.into()),
        }
    }
}

/// The bounds of a type of numbers.
fn bounds(ty: &Ty) -> Option<(String, String)> {
    match ty {
        Ty::Range(lo, hi) => Some((lo.clone(), hi.clone())),
        _ => None,
    }
}

/// Bounds around two ranges, if it is clear which bound is further out.
fn hull(a: &Option<(String, String)>, b: &Option<(String, String)>) -> Option<(String, String)> {
    let (a, b) = (a.as_ref()?, b.as_ref()?);
    let pick = |x: &String, y: &String, least: bool| match (smt::number(x), smt::number(y)) {
        _ if x == y => Some(x.clone()),
        (Some(m), Some(n)) if (m <= n) == least => Some(x.clone()),
        (Some(_), Some(_)) => Some(y.clone()),
        _ => None,
    };
    Some((pick(&a.0, &b.0, true)?, pick(&a.1, &b.1, false)?))
}

/// The value inside an optional term that is not `none`.
pub fn some(term: &str) -> String {
    if term.starts_with("(some ") {
        smt::parts(term)[1].into()
    } else {
        format!("(val {term})")
    }
}

/// The positions of a list that is never long, and whether each has an item.
pub fn short(list: &str, max: &str) -> Option<Vec<(String, String)>> {
    let max = smt::number(max).filter(|max| *max <= SHORT)?;
    let len = format!("(len {list})");
    let place = |i: i64| (i.to_string(), smt::less("<", &i.to_string(), &len));
    Some((0..max).map(place).collect())
}

/// Where a known value comes among others of its type. The order of the
/// variants is the one of the checker.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Bool(bool),
    Int(i64),
    None,
    /// Names count in the order of their declarations, copies by position.
    Name(i64),
    Tuple(Vec<Place>),
}

fn place(ty: &Ty, term: &str) -> Option<Place> {
    let parts = smt::parts(term);
    Some(match ty {
        Ty::Bool => Place::Bool(term.parse().ok()?),
        Ty::Int | Ty::Range(..) | Ty::OneOf { names: false, .. } => Place::Int(smt::number(term)?),
        Ty::OneOf { names: true, .. } | Ty::Actor(_) => Place::Name(smt::number(term)?),
        Ty::Opt(_) if term.starts_with("(as none ") => Place::None,
        Ty::Opt(t) if term.starts_with("(some ") => place(t, parts[1])?,
        Ty::Tuple(ts) if term.starts_with("(tup") => {
            let parts = ts.iter().zip(&parts[1..]);
            Place::Tuple(parts.map(|(t, p)| place(t, p)).collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

/// Makes duties sure only where `holds` is true. The last one gets the text for
/// all of them, because each with its own copy of `holds` takes too much memory.
/// It must be the last: a duty is checked with what the ones before it say.
fn rely_where(holds: &str, duties: &mut [Duty]) {
    let sure = smt::and(duties.iter().map(|duty| &duty.sure));
    if let Some((last, others)) = duties.split_last_mut() {
        for duty in others {
            duty.sure = "true".into();
        }
        last.sure = smt::implies(holds, &sure);
    }
}

/// An array with a new value for each of some members, unless that gets long.
/// A member that may be the same as another one can double the text.
fn changed(
    array: &str,
    items: &[(String, String)],
    new: impl Fn(String, &String) -> String,
) -> Option<String> {
    let open = |(item, cond): &&(String, String)| {
        !smt::is_literal(item) && !matches!(cond.as_str(), "true" | "false")
    };
    if items.iter().filter(open).count() > 6 {
        return None;
    }
    let mut out = array.to_owned();
    let given: usize = items
        .iter()
        .map(|(item, cond)| item.len() + cond.len())
        .sum();
    let most = array.len() + 4 * given + 20_000;
    for (item, cond) in items {
        let value = new(smt::select(&out, item), cond);
        out = smt::store(&out, item, &value);
        if out.len() > most {
            return None;
        }
    }
    Some(out)
}

fn is_set(v: &Val) -> bool {
    matches!(v, Val::Set(_) | Val::Empty | Val::Term(Ty::Set(_), _))
}

fn is_list(v: &Val) -> bool {
    matches!(v, Val::List(_) | Val::Term(Ty::List(..), _))
}

/// Whether the values of two types are of the same kind, such as numbers or
/// copies of one actor.
fn same_kind(a: &Ty, b: &Ty) -> bool {
    let nothing = |t: &Ty| matches!(t, Ty::OneOf { items, .. } if items.is_empty());
    let names = |t: &Ty| matches!(t, Ty::OneOf { names: true, .. });
    match (a, b) {
        _ if nothing(a) || nothing(b) => true,
        (Ty::Opt(a), b) | (b, Ty::Opt(a)) => same_kind(a, b),
        (Ty::Tuple(xs), Ty::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same_kind(x, y))
        }
        (Ty::Set(x), Ty::Set(y)) | (Ty::List(x, _), Ty::List(y, _)) => same_kind(x, y),
        (Ty::Map(k, x), Ty::Map(l, y)) => same_kind(k, l) && same_kind(x, y),
        _ => a == b || a.is_int() && b.is_int() || names(a) && names(b),
    }
}

/// The number of parts of a tuple.
pub fn width(v: &Val) -> Option<usize> {
    match v {
        Val::Tuple(vs) => Some(vs.len()),
        Val::Term(Ty::Tuple(ts), _) => Some(ts.len()),
        _ => None,
    }
}

pub fn part(v: &Val, i: usize) -> Val {
    match v {
        Val::Tuple(vs) => vs[i].clone(),
        Val::Term(Ty::Tuple(ts), t) => {
            let term = if t.starts_with(&format!("(tup{} ", ts.len())) {
                smt::parts(t)[i + 1].into()
            } else {
                format!("(at{i}of{} {t})", ts.len())
            };
            Val::Term(ts[i].clone(), term)
        }
        _ => Val::None,
    }
}

pub fn forall(var: &str, sort: &str, body: &str) -> String {
    if body.contains(var) {
        format!("(forall (({var} {sort})) {body})")
    } else {
        body.into()
    }
}

pub fn exists(var: &str, sort: &str, body: &str) -> String {
    if body.contains(var) {
        format!("(exists (({var} {sort})) {body})")
    } else {
        body.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_conditions() {
        let src = "var x: 0..1 = 0\nexpect \"rule\": always x < 2\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        cx.must("p".repeat(20), "why", Span::default());
        cx.must("true".into(), "why", Span::default());
        cx.must("p".repeat(10), "why", Span::default());
        assert_eq!(cx.written, 30);
        let one = Expr {
            kind: E::Int(1),
            span: Span::default(),
        };
        let state = State::new();
        let mut of = |written| {
            cx.written = written;
            cx.eval(&Env::new(&state), &one).is_ok()
        };
        assert!(of(MOST_WRITTEN));
        assert!(!of(MOST_WRITTEN + 1));
    }

    #[test]
    fn a_long_condition_on_each_member() {
        let src = "var x: 0..1 = 0\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        let items = ["1", "2"].map(|item| (item.into(), "true".into()));
        let set = Set {
            elem: Ty::Int,
            var: "x".into(),
            cond: "true".into(),
            items: Some(items.into()),
            range: None,
            array: None,
        };
        let mut of = |n: usize| cx.each(&set, "Int", |_, _| Ok("p".repeat(n))).is_ok();
        assert!(of(LONGEST_VALUE / 2));
        assert!(!of(LONGEST_VALUE / 2 + 1));
    }

    #[test]
    fn kinds_of_values() {
        let (int, flag) = (Ty::Int, Ty::Bool);
        let opt = |t: &Ty| Ty::Opt(Box::new(t.clone()));
        let set = |t: &Ty| Ty::Set(Box::new(t.clone()));
        assert!(same_kind(&set(&opt(&int)), &set(&int)));
        assert!(same_kind(&set(&int), &set(&opt(&int))));
        assert!(!same_kind(&set(&opt(&int)), &set(&flag)));
        assert!(!same_kind(&set(&flag), &set(&opt(&int))));
    }

    #[test]
    fn members_that_change_an_array() {
        let items = |n: usize, item: &str, cond: &str| -> Vec<(String, String)> {
            let one = |i| (item.replace('N', &format!("{i}")), cond.to_owned());
            (0..n).map(one).collect()
        };
        let new = |old: String, cond: &String| smt::or([cond, &old]);
        // Six members that may be the same as others, or any number that can not.
        assert!(changed("a", &items(6, "xN", "c"), new).is_some());
        assert!(changed("a", &items(7, "xN", "c"), new).is_none());
        assert!(changed("a", &items(7, "xN", "true"), new).is_some());
        assert!(changed("a", &items(7, "xN", "false"), new).is_some());
        assert!(changed("a", &items(7, "N", "c"), new).is_some());
        // The length may be 1 + 4 * (2 + 3) + 20_000, of which 13 go elsewhere.
        let one = items(1, "xy", "cde");
        let of = |n: usize| changed("a", &one, |_, _| "v".repeat(n));
        assert_eq!(of(20_008).unwrap().len(), 20_021);
        assert!(of(20_009).is_none());
    }

    #[test]
    fn a_long_condition_on_each_member_of_a_result() {
        let src = "var x: 0..1 = 0\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        let mut of = |n: usize| {
            let set = |items: [&str; 2], cond: String| Set {
                elem: Ty::Int,
                var: "x".into(),
                cond: "true".into(),
                items: Some(items.map(|item| (item.into(), cond.clone())).into()),
                range: None,
                array: None,
            };
            let (a, b) = (set(["1", "2"], "p".repeat(n)), set(["3", "4"], "q".into()));
            let span = Span::default();
            let left = cx.combine(B::Sub, a, b, span);
            left.is_ok()
        };
        assert!(of(LONGEST_VALUE / 2));
        assert!(!of(LONGEST_VALUE / 2 + 1));
    }

    #[test]
    fn subsets_are_listed_for_six_members() {
        let src = "var x: 0..1 = 0\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        let mut listed = |n: usize| {
            let items = (0..n).map(|i| (i.to_string(), "true".into())).collect();
            let set = cx.items(Ty::Int, items);
            match cx.powerset(set, Span::default()) {
                Ok(Val::Set(all)) => all.items.map(|all| all.len()),
                _ => panic!("a set"),
            }
        };
        assert_eq!((listed(6), listed(7), listed(16)), (Some(64), None, None));
    }

    #[test]
    fn duties_under_a_condition() {
        let duty = |sure: &str| Duty {
            cond: "c".into(),
            sure: sure.into(),
            why: String::new(),
            place: String::new(),
        };
        let mut duties = [duty("a"), duty("b")];
        rely_where("cond", &mut duties);
        let sure = duties.map(|duty| duty.sure);
        assert_eq!(sure, ["true", "(=> cond (and a b))"]);
        rely_where("cond", &mut []);
    }

    #[test]
    fn lists_come_without_duties_of_their_own() {
        // The key `6 mod K` can fail.
        let src = "const K = 2\nactor W in {6 mod K, 1}:\n    var u: bool = false\n\
                   check:\n    K in 1..3\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let copies = || Box::new(Ty::Opt(Box::new(Ty::Actor(0))));
        let long = Ty::Map(
            Box::new(Ty::Range("1".into(), "90".into())),
            Box::new(Ty::Set(copies())),
        );
        for (ty, listed) in [(Ty::Set(copies()), true), (long, false)] {
            for find in [false, true] {
                let count = |lists: bool| {
                    let mut cx = Cx::new(&model, BTreeMap::new());
                    (cx.lists, cx.find) = (lists, find);
                    cx.assume_fits(&ty, "s").unwrap();
                    cx.must_fit(&ty, "s", "why", Span::default()).unwrap();
                    assert_eq!(cx.listed, lists && listed);
                    cx.duties.len()
                };
                assert!(count(false) > 1);
                assert_eq!(count(true), count(false));
            }
        }
    }

    #[test]
    fn lists_when_a_bound_builds_a_value() {
        let src = "type P0 = {k: 0..5, t: set of 1..3}\nconst M = P0{k: 2, t: {1}}.k\n\
                   type R = {s: set of 1..6, n: 0..M, t: set of 1..6}\n\
                   type Q = {s: set of 1..90, n: 0..M}\nvar u: bool = false\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        (cx.lists, cx.find) = (true, true);
        let record = |name: &str| {
            let at = model.types.iter().position(|(n, _)| *n == name);
            Ty::Record(at.expect("a type"))
        };
        let plain = cx.fits(&record("R"), "x").unwrap();
        cx.duties.clear();
        let text = cx.or_lists(&record("R"), "x", plain);
        assert!(!text.contains("(forall "), "{text}");
        assert!(cx.listed);
        // The list of the inner value is not part of the text.
        cx.listed = false;
        let text = cx.or_lists(&record("Q"), "x", "plain".into());
        assert_eq!((text.as_str(), cx.listed), ("plain", false));
    }

    #[test]
    fn lists_of_members_that_may_be_equal() {
        let src = "const K = 2\nactor N in {K, K + 1, K + 2, K + 3, K + 4, K + 5}:\n    \
                   var u: bool = false\ncheck:\n    K in 1..3\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        cx.lists = true;
        // Each member doubles the text, so that only few sets fit.
        for (n, listed) in [("1", true), ("40", false)] {
            let keys = Box::new(Ty::Range("1".into(), n.into()));
            let ty = Ty::Map(keys, Box::new(Ty::Set(Box::new(Ty::Actor(0)))));
            let text = cx.assume_fits(&ty, "s").unwrap();
            assert_eq!(text.contains("(forall "), !listed);
            assert!(text.len() < 2 * LONGEST_LIST, "{}", text.len());
        }
    }

    #[test]
    fn what_a_set_can_hold() {
        let src = "const K = 2\nactor W in {i mod 2 for i in 1..3 if i <= K}:\n    \
                   var u: bool = false\ncheck:\n    K in 1..3\n";
        let ast = qedo_core::parse(src).model;
        let model = Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        cx.lists = true;
        let set = |of: Ty| Ty::Set(Box::new(of));
        let up_to = |n: &str| set(Ty::Range("1".into(), n.into()));
        let mut fits = |ty: &Ty, term: &str| cx.assume_fits(ty, term).unwrap();
        let none = "((as const (Array Int Bool)) false)";
        assert_eq!(
            fits(&up_to("2"), "s"),
            format!("(= s (store (store {none} 1 (select s 1)) 2 (select s 2)))")
        );
        // The copies 1, 0 and 1 again: there for one size or for another.
        let copies = fits(&set(Ty::Actor(0)), "s");
        assert!(!copies.contains("forall"), "{copies}");
        assert_eq!(copies.matches("(select s 1)").count(), 3, "{copies}");
        let quantified = |text: String| text.contains("(forall ");
        assert!(!quantified(fits(&up_to("32"), "s")));
        assert!(quantified(fits(&up_to("33"), "s")));
        assert!(quantified(fits(&up_to("c_K"), "s")));
        assert!(!quantified(fits(&up_to("20"), &"s".repeat(928))));
        assert!(quantified(fits(&up_to("20"), &"s".repeat(929))));
        // Together the sets of a map are too long.
        let map = |n: &str| {
            Ty::Map(
                Box::new(Ty::Range("1".into(), n.into())),
                Box::new(up_to("20")),
            )
        };
        let term = "s".repeat(63);
        assert!(!quantified(fits(&map("10"), &term)));
        let long = fits(&map("11"), &term);
        assert_eq!(long.matches("(forall ").count(), 11, "{long}");
        // The members of the outer set go through a quantifier.
        let keys = Ty::Map(Box::new(set(up_to("2"))), Box::new(Ty::Bool));
        assert!(!fits(&keys, "s").contains("(store "));
        let nested = fits(&set(up_to("2")), "s");
        assert_eq!(nested.matches("(forall ").count(), 2, "{nested}");
        assert!(quantified(cx.fits(&up_to("2"), "s").unwrap()));
        // Lists count only if they end up in the text.
        for (ty, term, listed) in [
            (up_to("2"), "s", true),
            (up_to("33"), "s", false),
            (set(up_to("2")), "s", false),
            (Ty::List(Box::new(up_to("2")), "3".into()), "s", true),
            (Ty::List(Box::new(up_to("2")), "17".into()), "s", false),
            (map("11"), &*term, false),
        ] {
            cx.listed = false;
            cx.assume_fits(&ty, term).unwrap();
            assert_eq!(cx.listed, listed, "{ty:?}");
        }
        // Only an example needs the list for what follows from a duty.
        for (lists, find) in [(true, false), (false, true), (true, true)] {
            (cx.lists, cx.find) = (lists, find);
            let part = |cx: &mut Cx| cx.must_fit(&up_to("2"), "s", "why", Span::default());
            cx.under("guard".into(), part).unwrap();
            let duty = cx.duties.pop().unwrap();
            assert!(quantified(duty.cond));
            assert!(duty.sure.starts_with("(=> guard "), "{}", duty.sure);
            assert_eq!(quantified(duty.sure), !(lists && find));
        }
    }
}
