//! What an expression may be worth, worked out while it is written.
//!
//! Qedo has no static types for expressions, but TLA+ has a different
//! operator for each kind of collection, so the export needs to know which
//! one it is looking at. The types here are the declared ones ([`Ty`]) with
//! two additions: `OneOf({})` stands for "no value seen yet", and numbers
//! keep their range, which saves checks that can never fail.

use crate::ir::Model;
use crate::sorted::SortedSet as BTreeSet;
use crate::ty::Ty;
use crate::value::Value;
use std::sync::Arc;

pub(super) fn one_of(values: impl IntoIterator<Item = Value>) -> Ty {
    Ty::OneOf(Arc::new(values.into_iter().collect::<BTreeSet<_>>()))
}

/// The type with no values: that of the elements of `{}`.
pub(super) fn nothing() -> Ty {
    one_of([])
}

pub(super) fn is_nothing(t: &Ty) -> bool {
    matches!(t, Ty::OneOf(s) if s.is_empty())
}

/// The type of one value.
pub(super) fn of_value(m: &Model, v: &Value) -> Option<Ty> {
    let all = |vs: Vec<&Value>| {
        vs.into_iter()
            .try_fold(nothing(), |t, v| join(m, &t, &of_value(m, v)?))
    };
    Some(match v {
        Value::Bool(_) | Value::Int(_) => one_of([v.clone()]),
        Value::None => Ty::Optional(Box::new(nothing())),
        Value::Sym(s) if m.constants.contains(s) => Ty::Union(Arc::new(vec![(*s, vec![])])),
        Value::Sym(_) => one_of([v.clone()]),
        Value::Variant(s, vals) => {
            let names = m.variant_fields.get(s)?;
            let fields = names.iter().zip(vals.iter());
            let fields = fields.map(|(n, v)| Some((*n, of_value(m, v)?)));
            Ty::Union(Arc::new(vec![(*s, fields.collect::<Option<_>>()?)]))
        }
        Value::Actor(a, _) => Ty::Actor {
            actor: *a,
            copies: m.actors[*a as usize].copies,
        },
        Value::Tuple(vs) => Ty::Tuple(vs.iter().map(|v| of_value(m, v)).collect::<Option<_>>()?),
        Value::Record(fs) => {
            let fields = fs.iter().map(|(n, v)| Some((*n, of_value(m, v)?)));
            Ty::Record(Arc::new(fields.collect::<Option<_>>()?))
        }
        Value::Set(vs) => Ty::Set(Box::new(all(vs.iter().collect())?)),
        Value::List(vs) => Ty::List(Box::new(all(vs.iter().collect())?), vs.len()),
        Value::Map(kvs) => Ty::Map(
            Box::new(all(kvs.keys().collect())?),
            Box::new(all(kvs.values().collect())?),
        ),
    })
}

/// `t` with every set of values that are not plain numbers, names or
/// booleans replaced by the type of its values.
pub(super) fn plain(m: &Model, t: &Ty) -> Option<Ty> {
    let Ty::OneOf(s) = t else {
        return Some(t.clone());
    };
    let simple = |v: &Value| match v {
        Value::Bool(_) | Value::Int(_) => true,
        Value::Sym(s) => !m.constants.contains(s),
        _ => false,
    };
    let mut kinds = s.iter().map(std::mem::discriminant);
    let first = kinds.next();
    if s.iter().all(simple) && kinds.all(|k| Some(k) == first) {
        return Some(t.clone());
    }
    s.iter()
        .try_fold(nothing(), |t, v| join(m, &t, &of_value(m, v)?))
}

/// The smallest and largest number of a type of numbers (`None` for `int`).
pub(super) fn numbers(t: &Ty) -> Option<Option<(i64, i64)>> {
    match t {
        Ty::Int => Some(None),
        Ty::Range(lo, hi) => Some(Some((*lo, *hi))),
        Ty::OneOf(s) => match (s.first(), s.last()) {
            (Some(Value::Int(lo)), Some(Value::Int(hi))) => Some(Some((*lo, *hi))),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn range(r: Option<(i64, i64)>) -> Ty {
    r.map_or(Ty::Int, |(lo, hi)| Ty::Range(lo, hi))
}

/// The type `actor A in S` gives its copies: that of the elements of `S`.
fn keys(m: &Model, actor: u32) -> Option<Ty> {
    let keys = m.actors[actor as usize].keys.as_ref()?;
    plain(m, &one_of(keys.iter().cloned()))
}

/// A type that holds the values of both, or `None` when TLA+ could not even
/// compare them.
pub(super) fn join(m: &Model, a: &Ty, b: &Ty) -> Option<Ty> {
    let (a, b) = (&plain(m, a)?, &plain(m, b)?);
    let bx = |a, b| join(m, a, b).map(Box::new);
    if a == b || is_nothing(b) {
        return Some(a.clone());
    }
    Some(match (a, b) {
        (a, b) if is_nothing(a) => b.clone(),
        (Ty::Optional(a), Ty::Optional(b)) => Ty::Optional(bx(a, b)?),
        (Ty::Optional(t), other) | (other, Ty::Optional(t)) => Ty::Optional(bx(t, other)?),
        (Ty::Bool, Ty::OneOf(s)) | (Ty::OneOf(s), Ty::Bool)
            if matches!(s.first(), Some(Value::Bool(_))) =>
        {
            Ty::Bool
        }
        (Ty::OneOf(s), Ty::OneOf(t))
            if s.first().map(std::mem::discriminant) == t.first().map(std::mem::discriminant) =>
        {
            one_of(s.iter().chain(t.iter()).cloned())
        }
        (Ty::Union(x), Ty::Union(y)) => {
            let mut out = x.to_vec();
            for (name, fields) in y.iter() {
                match out.iter_mut().find(|(n, _)| n == name) {
                    Some((_, mine)) => {
                        for ((_, t), (_, u)) in mine.iter_mut().zip(fields) {
                            *t = join(m, t, u)?;
                        }
                    }
                    None => out.push((*name, fields.clone())),
                }
            }
            Ty::Union(Arc::new(out))
        }
        (Ty::Record(x), Ty::Record(y)) if x.iter().map(|f| f.0).eq(y.iter().map(|f| f.0)) => {
            let fields = x.iter().zip(y.iter());
            let fields = fields.map(|((n, t), (_, u))| Some((*n, join(m, t, u)?)));
            Ty::Record(Arc::new(fields.collect::<Option<_>>()?))
        }
        (Ty::Tuple(x), Ty::Tuple(y)) if x.len() == y.len() => {
            let items = x.iter().zip(y).map(|(t, u)| join(m, t, u));
            Ty::Tuple(items.collect::<Option<_>>()?)
        }
        (Ty::Set(x), Ty::Set(y)) => Ty::Set(bx(x, y)?),
        (Ty::List(x, n), Ty::List(y, k)) => Ty::List(bx(x, y)?, *n.max(k)),
        (Ty::Map(k, v), Ty::Map(l, w)) => Ty::Map(bx(k, l)?, bx(v, w)?),
        // `{}` is also the empty map.
        (Ty::Set(x), Ty::Map(..)) if is_nothing(x) => b.clone(),
        (Ty::Map(..), Ty::Set(x)) if is_nothing(x) => a.clone(),
        (Ty::Actor { actor: x, .. }, Ty::Actor { actor: y, .. }) if x == y => a.clone(),
        // A copy of `actor A in S` is written as its element of `S`.
        (Ty::Actor { actor, .. }, other) | (other, Ty::Actor { actor, .. }) => match other {
            Ty::Actor { actor: o, .. } => join(m, &keys(m, *actor)?, &keys(m, *o)?)?,
            _ => join(m, &keys(m, *actor)?, other)?,
        },
        _ => range(match (numbers(a)?, numbers(b)?) {
            (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
            _ => None,
        }),
    })
}

/// Whether a place of type `to` takes some value of type `from`, other than by
/// chance: TLA+ would take the number of a copy for a plain number.
pub(super) fn goes(m: &Model, from: &Ty, to: &Ty) -> bool {
    let (Some(from), Some(to)) = (&plain(m, from), &plain(m, to)) else {
        return false;
    };
    let fields =
        |a: &[(u32, Ty)], b: &[(u32, Ty)]| a.iter().zip(b).all(|(x, y)| goes(m, &x.1, &y.1));
    match (from, to) {
        (Ty::Optional(_), _) | (_, Ty::Optional(_)) => goes(m, present(from), present(to)),
        (a, _) if is_nothing(a) => true,
        (Ty::Actor { actor: x, .. }, Ty::Actor { actor: y, .. }) => x == y,
        // A copy of `actor A in S` turns into its element of `S`.
        (Ty::Actor { actor, .. }, t) => keys(m, *actor).is_some_and(|k| join(m, &k, t).is_some()),
        (_, Ty::Actor { .. }) => false,
        (Ty::Set(a), Ty::Set(b)) | (Ty::List(a, _), Ty::List(b, _)) => goes(m, a, b),
        (Ty::Map(k, v), Ty::Map(l, w)) => goes(m, k, l) && goes(m, v, w),
        (Ty::Tuple(a), Ty::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| goes(m, x, y))
        }
        (Ty::Record(a), Ty::Record(b)) => {
            a.iter().map(|f| f.0).eq(b.iter().map(|f| f.0)) && fields(a, b)
        }
        (Ty::Union(a), Ty::Union(b)) => a.iter().all(|(n, f)| {
            let same = b.iter().find(|(o, _)| o == n);
            same.is_none_or(|(_, g)| fields(f, g))
        }),
        _ => join(m, from, to).is_some(),
    }
}

/// Whether a value of `a` and one of `b` may be written the same in TLA+ but
/// differ in Qedo. A copy of `actor A count N` is written as its number, and
/// one of `actor A in S` as its element of `S`, with which it counts as equal
/// only when they are compared directly, at the `top`.
pub(super) fn confuses(m: &Model, a: &Ty, b: &Ty, top: bool) -> bool {
    let keyed =
        |t: &Ty| matches!(t, Ty::Actor { actor, .. } if m.actors[*actor as usize].keys.is_some());
    let inner = |a: &Ty, b: &Ty| confuses(m, a, b, false);
    let fields = |a: &[(u32, Ty)], b: &[(u32, Ty)]| a.iter().zip(b).any(|(x, y)| inner(&x.1, &y.1));
    match (a, b) {
        (Ty::Optional(a), Ty::Optional(b)) => confuses(m, a, b, top),
        (Ty::Optional(a), b) | (b, Ty::Optional(a)) => confuses(m, a, b, top),
        (Ty::Actor { actor: x, .. }, Ty::Actor { actor: y, .. }) => x != y,
        (Ty::Actor { .. }, other) | (other, Ty::Actor { .. }) => match keyed(a) || keyed(b) {
            true => !top && !is_nothing(other),
            false => numbers(other).is_some(),
        },
        (Ty::Set(a), Ty::Set(b)) | (Ty::List(a, _), Ty::List(b, _)) => inner(a, b),
        (Ty::Map(a, x), Ty::Map(b, y)) => inner(a, b) || inner(x, y),
        (Ty::Tuple(a), Ty::Tuple(b)) => a.iter().zip(b).any(|(x, y)| inner(x, y)),
        (Ty::Record(a), Ty::Record(b)) => fields(a, b),
        (Ty::Union(a), Ty::Union(b)) => a.iter().any(|(n, f)| {
            let same = b.iter().find(|(o, _)| o == n);
            same.is_some_and(|(_, g)| fields(f, g))
        }),
        _ => false,
    }
}

/// Whether every value of `from` is certainly one of `to`.
pub(super) fn fits(m: &Model, from: &Ty, to: &Ty) -> bool {
    let (Some(from), Some(to)) = (&plain(m, from), &plain(m, to)) else {
        return false;
    };
    if from == to || is_nothing(from) {
        return true;
    }
    match (from, to) {
        (Ty::Optional(a), Ty::Optional(b)) => fits(m, a, b),
        (a, Ty::Optional(b)) => fits(m, a, b),
        (Ty::OneOf(s), Ty::OneOf(t)) => s.iter().all(|v| t.contains(v)),
        (Ty::OneOf(s), Ty::Bool) => matches!(s.first(), Some(Value::Bool(_))),
        (Ty::Bool, Ty::OneOf(s)) => s.len() == 2 && matches!(s.first(), Some(Value::Bool(_))),
        (Ty::Union(x), Ty::Union(y)) => x.iter().all(|(n, fs)| {
            let same = y.iter().find(|(o, _)| o == n);
            same.is_some_and(|(_, gs)| fs.iter().zip(gs).all(|((_, a), (_, b))| fits(m, a, b)))
        }),
        (Ty::Record(x), Ty::Record(y)) => {
            x.len() == y.len()
                && (x.iter().zip(y.iter())).all(|((n, a), (o, b))| n == o && fits(m, a, b))
        }
        (Ty::Tuple(x), Ty::Tuple(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| fits(m, a, b))
        }
        (Ty::Set(a), Ty::Set(b)) => fits(m, a, b),
        (Ty::List(a, n), Ty::List(b, k)) => n <= k && fits(m, a, b),
        (Ty::Map(k, v), Ty::Map(l, w)) => k == l && fits(m, v, w),
        // The number of a copy, or its key, where the declared type wants it.
        (Ty::Actor { actor, .. }, to) => keys(m, *actor).is_some_and(|k| fits(m, &k, to)),
        (from, to) => match (numbers(from), numbers(to)) {
            (Some(_), Some(None)) => true,
            (Some(Some((a, b))), Some(Some((c, d)))) if !matches!(to, Ty::OneOf(_)) => {
                c <= a && b <= d
            }
            _ => false,
        },
    }
}

/// `t` without `none`.
pub(super) fn present(t: &Ty) -> &Ty {
    match t {
        Ty::Optional(t) => present(t),
        t => t,
    }
}

/// Whether some empty set in `t` may turn out to be an empty map.
pub(super) fn vague(t: &Ty) -> bool {
    match t {
        Ty::Set(x) => is_nothing(x) || vague(x),
        Ty::Optional(x) | Ty::List(x, _) => vague(x),
        Ty::Map(k, v) => vague(k) || vague(v),
        Ty::Tuple(ts) => ts.iter().any(vague),
        Ty::Record(fs) => fs.iter().any(|(_, t)| vague(t)),
        Ty::Union(vs) => vs.iter().any(|(_, fs)| fs.iter().any(|(_, t)| vague(t))),
        Ty::OneOf(s) => s.iter().any(|v| matches!(v, Value::Set(_) | Value::Map(_))),
        _ => false,
    }
}

/// `t` with every `int` cut off at `bound`.
pub(super) fn bounded(t: &Ty, bound: (i64, i64)) -> Ty {
    let b = |t: &Ty| Box::new(bounded(t, bound));
    let fields = |fs: &[(u32, Ty)]| fs.iter().map(|(n, t)| (*n, bounded(t, bound))).collect();
    match t {
        Ty::Int => Ty::Range(bound.0, bound.1),
        Ty::Set(x) => Ty::Set(b(x)),
        Ty::Optional(x) => Ty::Optional(b(x)),
        Ty::List(x, n) => Ty::List(b(x), *n),
        Ty::Map(k, v) => Ty::Map(b(k), b(v)),
        Ty::Tuple(ts) => Ty::Tuple(ts.iter().map(|t| bounded(t, bound)).collect()),
        Ty::Record(fs) => Ty::Record(Arc::new(fields(fs))),
        Ty::Union(vs) => Ty::Union(Arc::new(
            vs.iter().map(|(n, fs)| (*n, fields(fs))).collect(),
        )),
        t => t.clone(),
    }
}
