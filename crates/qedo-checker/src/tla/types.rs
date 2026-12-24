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

/// Whether every value of `ty`, except `none`, is a tuple of `n` values.
pub(super) fn is_tuple(m: &Model, ty: &Ty, n: usize) -> bool {
    matches!(plain(m, ty).as_ref().map(present), Some(Ty::Tuple(ts)) if ts.len() == n)
}

/// The type of one value.
pub(super) fn of_value(m: &Model, v: &Value) -> Option<Ty> {
    let all = |vs: Vec<&Value>| {
        vs.into_iter()
            .try_fold(nothing(), |t, v| kept(m, &t, &of_value(m, v)?))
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
    let s = match t {
        Ty::OneOf(s) => s,
        Ty::Optional(t) => return Some(Ty::Optional(Box::new(plain(m, t)?))),
        t => return Some(t.clone()),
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
        .try_fold(nothing(), |t, v| kept(m, &t, &of_value(m, v)?))
}

/// The type of a value that is one of `a` or one of `b`, if those are not
/// written the same.
fn kept(m: &Model, a: &Ty, b: &Ty) -> Option<Ty> {
    (!confuses(m, a, b, false)).then(|| join(m, a, b))?
}

/// Whether `t` has a place for values of kinds that TLC cannot compare, or
/// that are written the same.
pub(super) fn mixes(m: &Model, t: &Ty) -> bool {
    match t {
        Ty::OneOf(_) => plain(m, t).is_none(),
        Ty::Optional(t) | Ty::Set(t) | Ty::List(t, _) => mixes(m, t),
        Ty::Map(k, t) => mixes(m, k) || mixes(m, t),
        Ty::Tuple(ts) => ts.iter().any(|t| mixes(m, t)),
        Ty::Record(fs) => fs.iter().any(|f| mixes(m, &f.1)),
        Ty::Union(vs) => vs.iter().flat_map(|v| &v.1).any(|f| mixes(m, &f.1)),
        _ => false,
    }
}

/// How many types `t` is made of.
pub(super) fn parts(t: &Ty) -> usize {
    let all = |ts: &mut dyn Iterator<Item = &Ty>| ts.map(parts).sum::<usize>();
    1 + match t {
        Ty::Optional(t) | Ty::Set(t) | Ty::List(t, _) => parts(t),
        Ty::Map(k, t) => parts(k) + parts(t),
        Ty::Tuple(ts) => all(&mut ts.iter()),
        Ty::Record(fs) => all(&mut fs.iter().map(|f| &f.1)),
        Ty::Union(vs) => all(&mut vs.iter().flat_map(|v| &v.1).map(|f| &f.1)),
        _ => 0,
    }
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

/// The type of a value of type `from` once it is in a place of type `to`: a
/// copy of `actor A in S` turns into its element of `S` there, except in a
/// place for copies (see [`Ty::coerce`]).
pub(super) fn placed(m: &Model, from: &Ty, to: &Ty) -> Ty {
    let bx = |a, b| Box::new(placed(m, a, b));
    match (from, to) {
        (_, Ty::Actor { .. }) => from.clone(),
        (Ty::Optional(t), to) => Ty::Optional(bx(t, present(to))),
        (from, Ty::Optional(to)) => placed(m, from, to),
        (Ty::Actor { actor, .. }, _) => keys(m, *actor).unwrap_or_else(|| from.clone()),
        (Ty::Set(a), Ty::Set(b)) => Ty::Set(bx(a, b)),
        (Ty::List(a, n), Ty::List(b, _)) => Ty::List(bx(a, b), *n),
        (Ty::Map(k, v), Ty::Map(l, w)) => Ty::Map(bx(k, l), bx(v, w)),
        (Ty::Tuple(a), Ty::Tuple(b)) if a.len() == b.len() => {
            Ty::Tuple(a.iter().zip(b).map(|(a, b)| placed(m, a, b)).collect())
        }
        _ => from.clone(),
    }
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
        // A copy of `actor A in S` is written as its element of `S`.
        (Ty::Actor { actor, .. }, other) | (other, Ty::Actor { actor, .. }) => {
            join(m, &keys(m, *actor)?, other)?
        }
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
        // A copy of `actor A in S` turns into its element of `S`.
        _ => join(m, from, to).is_some(),
    }
}

/// Whether a value of `a` and one of `b` may be written the same in TLA+ but
/// differ in Qedo. A copy of `actor A count N` is written as its number, and
/// one of `actor A in S` as its element of `S`, with which it counts as equal
/// only when they are compared directly, at the `top`.
pub(super) fn confuses(m: &Model, a: &Ty, b: &Ty, top: bool) -> bool {
    // The actor whose copies are the elements of `S`.
    let of = |actor: u32| match keys(m, actor) {
        Some(Ty::Actor { actor, .. }) => Some(actor),
        _ => None,
    };
    let inner = |a: &Ty, b: &Ty| confuses(m, a, b, false);
    let fields = |a: &[(u32, Ty)], b: &[(u32, Ty)]| a.iter().zip(b).any(|(x, y)| inner(&x.1, &y.1));
    match (a, b) {
        (Ty::Optional(a), b) | (b, Ty::Optional(a)) => confuses(m, a, b, top),
        (Ty::Actor { actor: x, .. }, Ty::Actor { actor: y, .. }) => x != y,
        (Ty::Actor { actor, .. }, other) | (other, Ty::Actor { actor, .. }) => {
            match (plain(m, other), &m.actors[*actor as usize].keys) {
                // The id of a copy can be a copy too.
                (Some(Ty::Actor { actor: id, .. }), _) => {
                    id != *actor && !(top && of(*actor) == Some(id))
                }
                (_, None) => numbers(other).is_some(),
                (_, Some(_)) => !is_nothing(other) && (!top || of(*actor).is_some()),
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Each variable names its type.
    const MODEL: &str = "\
const N = {ana, ben}
const ODD = {1, 3}
const HIGH = {5, 7}
const YES = {true}
const MIX = {(1, true), (2, false)}
const SOME = {P[1], P[2]}
type V = Full(n: 0..1) | Bare
type Rest = Other(n: 0..1)
type R = { a: 0..1, b: bool }
type S = { a: 5..6, b: bool }
type T = { a: 0..1, c: bool }
type U = { a: P, b: bool }
type One = { a: 0..1 }
type Swap = { a: bool, b: 0..1 }
type ByName = { by: N }
type ByK = { by: K }
type Half = { a: 0..1, b: 0..1 }
actor P count 2:
    var x: 0..1 = 0
actor Q count 3:
    var x: 0..1 = 0
actor K in N:
    var x: 0..1 = 0
actor J in ODD:
    var x: 0..1 = 0
actor H in P:
    var x: 0..1 = 0
var int: int = 0
var low: 0..1 = 0
var mid: 1..5 = 1
var high: 5..6 = 5
var odd: ODD = 1
var highs: HIGH = 5
var flag: bool = true
var yes: YES = true
var name: N = ana
var mix: MIX = (1, true)
var maybe: 0..1 or none = 0
var maybe_flag: bool or none = none
var maybe_high: 5..6 or none = none
var p: P = P[1]
var q: Q = Q[1]
var k: K = K[ana]
var j: J = J[1]
var h: H = H[P[1]]
var some_p: SOME = P[1]
var maybe_p: P or none = none
var v: V = Bare
var rest: Rest = Other(n: 0)
var r: R = R { a: 0, b: true }
var s: S = S { a: 5, b: true }
var t: T = T { a: 0, c: true }
var u: U = U { a: P[1], b: true }
var one: One = One { a: 0 }
var swap: Swap = Swap { a: true, b: 0 }
var half: Half = Half { a: 0, b: 0 }
var lows: set of 0..1 = {}
var high_set: set of 5..6 = {}
var flags: set of bool = {}
var ps: set of P = {}
var items: list of 0..1 max 2 = []
var longer: list of 0..1 max 3 = []
var high_list: list of 5..6 max 2 = []
var flag_list: list of bool max 2 = []
var p_list: list of P max 2 = []
var table: map 0..1 to 0..1 = {i: 0 for i in 0..1}
var high_map: map 0..1 to 5..6 = {i: 5 for i in 0..1}
var high_keys: map 5..6 to 0..1 = {i: 0 for i in 5..6}
var flag_map: map 0..1 to bool = {i: true for i in 0..1}
var flag_keys: map bool to 0..1 = {i: 0 for i in {true, false}}
var p_map: map 0..1 to P = {i: P[1] for i in 0..1}
var names: set of N = {}
var maybe_k: K or none = none
var maybe_name: N or none = none
var maybe_names: set of N or none = none
var ks: set of K = {}
var name_list: list of N max 2 = []
var k_list: list of K max 2 = []
var name_map: map 0..1 to N = {i: ana for i in 0..1}
var k_map: map 0..1 to K = {i: K[ana] for i in 0..1}
var name_keys: map N to 0..1 = {i: 0 for i in N}
var k_keys: map K to 0..1 = {i: 0 for i in K}
var name_pair: (N, bool) = (ana, true)
var k_pair: (K, bool) = (K[ana], true)
var by_name: ByName = ByName { by: ana }
var by_k: ByK = ByK { by: K[ana] }
var p_keys: map P to 0..1 = {i: 0 for i in P}
var pair: (0..1, bool) = (0, true)
var high_pair: (5..6, bool) = (5, true)
var bad_pair: (0..1, 0..1) = (0, 0)
var p_pair: (P, bool) = (P[1], true)
var three: (0..1, bool, bool) = (0, true, true)
action Stay:
    int = 0
";

    struct Types(Model);

    impl Types {
        fn new() -> Types {
            let parsed = qedo_core::parse(MODEL);
            assert!(!parsed.has_errors());
            let mut models = crate::compile::compile(MODEL, &parsed.model).expect("a valid model");
            Types(models.remove(0))
        }

        fn get(&self, name: &str) -> Ty {
            match name {
                "nothing" => nothing(),
                "{}" => Ty::Set(Box::new(nothing())),
                "none" => Ty::Optional(Box::new(nothing())),
                // As a value of `v` with this field, and others beside it.
                "w" => self.full("high", "rest"),
                "from_name" => self.full("name", "v"),
                "from_k" => self.full("k", "v"),
                "mixed" => one_of([Value::Int(1), Value::Bool(true)]),
                "here" => self.full("p", "v"),
                _ => {
                    let slot = self.0.slots.iter().find(|s| s.name == name);
                    slot.unwrap_or_else(|| panic!("no `{name}`")).ty.clone()
                }
            }
        }

        /// `Full(n: …)` with the type of `field`, and the last variant of `more`.
        fn full(&self, field: &str, more: &str) -> Ty {
            let (Ty::Union(v), Ty::Union(more)) = (self.get("v"), self.get(more)) else {
                panic!("not a union");
            };
            let (full, fields) = &v[0];
            let fields = vec![(fields[0].0, self.get(field))];
            Ty::Union(Arc::new(vec![
                (*full, fields),
                more[more.len() - 1].clone(),
            ]))
        }

        /// The pairs for which `f` holds, out of `pairs`.
        fn check(&self, pairs: &[(&str, &str, bool)], f: impl Fn(&Model, &Ty, &Ty) -> bool) {
            let wrong: Vec<_> = pairs
                .iter()
                .filter(|(a, b, want)| f(&self.0, &self.get(a), &self.get(b)) != *want)
                .collect();
            assert!(wrong.is_empty(), "{wrong:?}");
        }
    }

    #[test]
    fn joins_types() {
        let types = Types::new();
        let cases = [
            ("nothing", "p", "P"),
            ("low", "high", "0..6"),
            ("low", "int", "int"),
            ("odd", "highs", "{1, 3, 5, 7}"),
            ("odd", "low", "0..3"),
            ("odd", "yes", "-"),
            ("odd", "name", "-"),
            ("flag", "yes", "bool"),
            ("flag", "odd", "-"),
            ("flag", "low", "-"),
            ("maybe", "high", "0..6 or none"),
            ("maybe", "maybe_high", "0..6 or none"),
            ("maybe", "maybe_flag", "-"),
            ("maybe", "none", "0..1 or none"),
            ("none", "flag", "bool or none"),
            ("mixed", "flag", "-"),
            ("mixed", "low", "-"),
            ("p", "p", "P"),
            ("p", "q", "-"),
            ("p", "low", "-"),
            ("k", "name", "{ana, ben}"),
            ("k", "low", "-"),
            ("j", "low", "0..3"),
            ("j", "k", "-"),
            ("v", "w", "Full(n: 0..6) | Bare | Other(n: 0..1)"),
            ("v", "here", "-"),
            ("r", "s", "{ a: 0..6, b: bool }"),
            ("r", "t", "-"),
            ("r", "one", "-"),
            ("r", "swap", "-"),
            ("lows", "high_set", "set of 0..6"),
            ("lows", "{}", "set of 0..1"),
            ("lows", "flags", "-"),
            ("lows", "items", "-"),
            ("table", "{}", "-"),
            ("items", "longer", "list of 0..1 max 3"),
            ("high_list", "longer", "list of 0..6 max 3"),
            ("items", "flag_list", "-"),
            ("table", "high_map", "map 0..1 to 0..6"),
            ("table", "high_keys", "map 0..6 to 0..1"),
            ("table", "flag_map", "-"),
            ("table", "flag_keys", "-"),
            ("pair", "high_pair", "(0..6, bool)"),
            ("pair", "bad_pair", "-"),
            ("pair", "three", "-"),
            ("mix", "pair", "(0..2, bool)"),
        ];
        let show = |a: &str, b: &str| {
            let t = join(&types.0, &types.get(a), &types.get(b));
            t.map_or("-".to_string(), |t| t.show(&types.0))
        };
        let mut wrong = vec![];
        for (a, b, want) in cases {
            for got in [show(a, b), show(b, a)] {
                // Variants come in the order in which they were found.
                if got != want && !(a == "v" && want != "-") {
                    wrong.push(format!("{a} and {b}: {got}, not {want}"));
                }
            }
            if show(a, b) != want {
                wrong.push(format!("{a} and {b}: {}, not {want}", show(a, b)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn knows_what_a_place_makes_of_a_copy() {
        let types = Types::new();
        let cases = [
            ("k", "name", "{ana, ben}"),
            ("k", "k", "K"),
            ("k", "maybe_k", "K"),
            ("k", "maybe_name", "{ana, ben}"),
            ("maybe_k", "name", "{ana, ben} or none"),
            ("maybe_k", "maybe_name", "{ana, ben} or none"),
            ("p", "name", "P"),
            ("low", "name", "0..1"),
            ("ks", "names", "set of {ana, ben}"),
            ("ks", "maybe_names", "set of {ana, ben}"),
            ("ks", "name_list", "set of K"),
            ("k_list", "name_list", "list of {ana, ben} max 2"),
            ("k_map", "name_map", "map 0..1 to {ana, ben}"),
            ("k_keys", "name_keys", "map {ana, ben} to 0..1"),
            ("k_pair", "name_pair", "({ana, ben}, bool)"),
            ("k_pair", "three", "(K, bool)"),
            ("three", "pair", "(0..1, bool, bool)"),
        ];
        for (from, to, want) in cases {
            let got = placed(&types.0, &types.get(from), &types.get(to));
            assert_eq!(got.show(&types.0), want, "{from} in the place of {to}");
        }
    }

    #[test]
    fn counts_the_parts() {
        let types = Types::new();
        let cases = [
            ("low", 1),
            ("maybe", 2),
            ("lows", 2),
            ("items", 2),
            ("table", 3),
            ("pair", 3),
            ("three", 4),
            ("r", 3),
            ("v", 2),
        ];
        for (name, want) in cases {
            assert_eq!(parts(&types.get(name)), want, "{name}");
        }
    }

    #[test]
    fn knows_what_goes_where() {
        let pairs = [
            ("low", "high", true),
            ("low", "flag", false),
            ("nothing", "p", true),
            ("maybe", "high", true),
            ("low", "maybe_high", true),
            ("maybe", "maybe_flag", false),
            ("none", "p", true),
            ("p", "p", true),
            ("p", "q", false),
            ("p", "low", false),
            ("low", "p", false),
            ("k", "name", true),
            ("name", "k", false),
            ("k", "low", false),
            ("j", "low", true),
            ("low", "j", false),
            ("names", "ks", false),
            ("ks", "names", true),
            ("name_list", "k_list", false),
            ("k_list", "name_list", true),
            ("name_map", "k_map", false),
            ("k_map", "name_map", true),
            ("name_keys", "k_keys", false),
            ("k_keys", "name_keys", true),
            ("name_pair", "k_pair", false),
            ("k_pair", "name_pair", true),
            ("by_name", "by_k", false),
            ("by_k", "by_name", true),
            ("from_name", "from_k", false),
            ("from_k", "from_name", true),
            ("lows", "high_set", true),
            ("{}", "ps", true),
            ("lows", "flags", false),
            ("lows", "ps", false),
            ("ps", "lows", false),
            ("items", "high_list", true),
            ("items", "p_list", false),
            ("table", "high_map", true),
            ("table", "p_map", false),
            ("table", "p_keys", false),
            ("p_map", "p_map", true),
            ("pair", "high_pair", true),
            ("pair", "bad_pair", false),
            ("pair", "p_pair", false),
            ("pair", "three", false),
            ("three", "pair", false),
            ("r", "s", true),
            ("r", "t", false),
            ("r", "u", false),
            ("r", "one", false),
            ("one", "r", false),
            ("r", "half", false),
            ("v", "w", true),
            ("v", "here", false),
            ("w", "here", false),
        ];
        Types::new().check(&pairs, goes);
    }

    #[test]
    fn finds_a_type_that_mixes_values() {
        let types = Types::new();
        let one = |v: Vec<Value>| one_of(v);
        let bad = one(vec![Value::Int(0), Value::Bool(true)]);
        let good = one(vec![Value::Int(0), Value::Int(1)]);
        let holds = |t: Ty| {
            let b = |t: &Ty| Box::new(t.clone());
            let field = |t: &Ty| (0, t.clone());
            [
                t.clone(),
                Ty::Optional(b(&t)),
                Ty::Set(b(&t)),
                Ty::List(b(&t), 1),
                Ty::Map(b(&t), b(&Ty::Bool)),
                Ty::Map(b(&Ty::Bool), b(&t)),
                Ty::Tuple(vec![Ty::Bool, t.clone()]),
                Ty::Record(Arc::new(vec![field(&Ty::Bool), field(&t)])),
                Ty::Union(Arc::new(vec![(0, vec![]), (1, vec![field(&t)])])),
            ]
        };
        assert!(holds(bad).iter().all(|t| mixes(&types.0, t)));
        assert!(!holds(good).iter().any(|t| mixes(&types.0, t)));
    }

    #[test]
    fn knows_what_is_written_the_same() {
        let pairs = [
            ("p", "p", false),
            ("p", "q", true),
            ("p", "low", true),
            ("p", "flag", false),
            ("p", "name", false),
            ("maybe_p", "low", true),
            ("maybe_p", "maybe", true),
            ("maybe_p", "p", false),
            ("k", "name", false),
            ("j", "low", false),
            ("j", "p", true),
            ("p", "some_p", false),
            ("q", "some_p", true),
            ("h", "some_p", false),
            ("ps", "lows", true),
            ("ps", "ps", false),
            ("ps", "flags", false),
            ("p_list", "items", true),
            ("p_list", "flag_list", false),
            ("p_map", "table", true),
            ("p_keys", "table", true),
            ("p_map", "flag_map", false),
            ("p_pair", "pair", true),
            ("pair", "bad_pair", false),
            ("u", "r", true),
            ("r", "s", false),
            ("here", "v", true),
            ("here", "w", true),
            ("v", "w", false),
        ];
        Types::new().check(&pairs, |m, a, b| {
            let one = confuses(m, a, b, true);
            assert_eq!(one, confuses(m, b, a, true));
            one
        });
        // Inside another value a copy of `actor A in S` is not its element.
        let types = Types::new();
        types.check(
            &[
                ("k", "name", true),
                ("k", "nothing", false),
                ("p", "some_p", false),
                ("h", "some_p", true),
            ],
            |m, a, b| confuses(m, a, b, false),
        );
    }

    #[test]
    fn knows_what_certainly_fits() {
        let pairs = [
            ("nothing", "p", true),
            ("low", "low", true),
            ("low", "int", true),
            ("int", "low", false),
            ("low", "mid", false),
            ("odd", "mid", true),
            ("odd", "low", false),
            ("highs", "mid", false),
            ("odd", "odd", true),
            ("low", "odd", false),
            ("mid", "odd", false),
            ("yes", "flag", true),
            ("flag", "yes", false),
            ("odd", "flag", false),
            ("flag", "odd", false),
            ("low", "maybe", true),
            ("maybe", "low", false),
            ("maybe", "maybe_high", false),
            ("none", "maybe", true),
            ("p", "p", true),
            ("p", "low", false),
            ("k", "name", true),
            ("j", "mid", true),
            ("j", "low", false),
            ("v", "v", true),
            ("v", "w", false),
            ("lows", "lows", true),
            ("{}", "lows", true),
            ("lows", "high_set", false),
            ("items", "longer", true),
            ("longer", "items", false),
            ("items", "high_list", false),
            ("table", "table", true),
            ("table", "high_map", false),
            ("table", "high_keys", false),
            ("pair", "pair", true),
            ("pair", "three", false),
            ("three", "pair", false),
            ("pair", "high_pair", false),
            ("r", "r", true),
            ("r", "s", false),
            ("r", "t", false),
            ("r", "one", false),
            ("one", "r", false),
        ];
        Types::new().check(&pairs, fits);
    }
}
