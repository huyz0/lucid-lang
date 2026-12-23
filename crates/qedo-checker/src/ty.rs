//! Resolved types: which values a variable may hold.

use crate::sorted::SortedSet as BTreeSet;
use crate::value::{Names, Sym, Value};
use std::sync::Arc;

/// One variant of a union: its name and named fields.
pub type Variant = (Sym, Vec<(Sym, Ty)>);

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Bool,
    /// Any whole number; the explicit checker bounds it (`check: int in a..b`).
    Int,
    Range(i64, i64),
    /// A finite set of values: an enum, or a constant set used as a type.
    OneOf(Arc<BTreeSet<Value>>),
    /// Tagged union with fields: variant name and its fields.
    Union(Arc<Vec<Variant>>),
    /// Record fields sorted by name symbol.
    Record(Arc<Vec<(Sym, Ty)>>),
    Tuple(Vec<Ty>),
    Set(Box<Ty>),
    List(Box<Ty>, usize),
    Map(Box<Ty>, Box<Ty>),
    Optional(Box<Ty>),
    /// A copy of the actor with this index; `copies` is how many there are.
    Actor {
        actor: u32,
        copies: u32,
    },
}

/// Why a value does not fit a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// The value is outside the type.
    Outside,
    /// An `int` left the range the checker explores (`check: int in a..b`).
    IntBound,
}

/// The largest number of values a type may have when it is enumerated.
pub const MAX_ENUMERATION: usize = 1 << 20;

impl Ty {
    /// Checks that `v` is a value of this type. `int_bound` is the range explored
    /// for unbounded `int`.
    pub fn check(&self, v: &Value, int_bound: (i64, i64)) -> Result<(), Misfit> {
        let ok = |b: bool| if b { Ok(()) } else { Err(Misfit::Outside) };
        match (self, v) {
            (Ty::Bool, Value::Bool(_)) => Ok(()),
            (Ty::Int, Value::Int(i)) => {
                if *i < int_bound.0 || *i > int_bound.1 {
                    Err(Misfit::IntBound)
                } else {
                    Ok(())
                }
            }
            (Ty::Range(lo, hi), Value::Int(i)) => ok(lo <= i && i <= hi),
            (Ty::OneOf(s), v) => ok(s.contains(v)),
            (Ty::Union(variants), Value::Variant(name, vals)) => {
                let Some((_, fields)) = variants.iter().find(|(n, _)| n == name) else {
                    return Err(Misfit::Outside);
                };
                if fields.len() != vals.len() {
                    return Err(Misfit::Outside);
                }
                for ((_, t), x) in fields.iter().zip(vals.iter()) {
                    t.check(x, int_bound)?;
                }
                Ok(())
            }
            (Ty::Union(variants), Value::Sym(name)) => {
                ok(variants.iter().any(|(n, f)| n == name && f.is_empty()))
            }
            (Ty::Record(fields), Value::Record(vals)) => {
                if fields.len() != vals.len() {
                    return Err(Misfit::Outside);
                }
                for ((f, t), (g, x)) in fields.iter().zip(vals.iter()) {
                    if f != g {
                        return Err(Misfit::Outside);
                    }
                    t.check(x, int_bound)?;
                }
                Ok(())
            }
            (Ty::Tuple(ts), Value::Tuple(vals)) => {
                if ts.len() != vals.len() {
                    return Err(Misfit::Outside);
                }
                for (t, x) in ts.iter().zip(vals.iter()) {
                    t.check(x, int_bound)?;
                }
                Ok(())
            }
            (Ty::Set(t), Value::Set(vals)) => {
                for x in vals.iter() {
                    t.check(x, int_bound)?;
                }
                Ok(())
            }
            (Ty::List(t, max), Value::List(vals)) => {
                if vals.len() > *max {
                    return Err(Misfit::Outside);
                }
                for x in vals.iter() {
                    t.check(x, int_bound)?;
                }
                Ok(())
            }
            (Ty::Map(k, t), Value::Map(vals)) => {
                for (key, x) in vals.iter() {
                    k.check(key, int_bound)?;
                    t.check(x, int_bound)?;
                }
                // A map is total: every key of a finite key type is present.
                match k.cardinality() {
                    Some(n) if n != vals.len() as u128 => Err(Misfit::Outside),
                    _ => Ok(()),
                }
            }
            (Ty::Optional(_), Value::None) => Ok(()),
            (Ty::Optional(t), v) => t.check(v, int_bound),
            (Ty::Actor { actor, copies }, Value::Actor(a, c)) => ok(a == actor && c < copies),
            _ => Err(Misfit::Outside),
        }
    }

    /// How many values the type has, when it is finite and small enough to say.
    pub fn cardinality(&self) -> Option<u128> {
        match self {
            // Counted directly, so a huge range still has a size.
            Ty::Range(lo, hi) => Some(if hi < lo { 0 } else { (hi - lo) as u128 + 1 }),
            Ty::Optional(t) => t.cardinality().map(|n| n + 1),
            _ => self.count().ok().map(|n| n as u128),
        }
    }

    /// How many [`Ty::values`] there are, or the same error, without listing
    /// them.
    pub fn count(&self) -> Result<usize, String> {
        let few = |n: usize| match n > MAX_ENUMERATION {
            true => Err(format!("has more than {MAX_ENUMERATION} values")),
            false => Ok(n),
        };
        let product = |counts: &mut dyn Iterator<Item = Result<usize, String>>| {
            let mut all = 1usize;
            for n in counts {
                all = few(all.saturating_mul(n?))?;
            }
            Ok::<_, String>(all)
        };
        Ok(match self {
            Ty::Bool => 2,
            Ty::Int => return Err("is unbounded".into()),
            Ty::Range(lo, hi) if hi < lo => 0,
            Ty::Range(lo, hi) => {
                // On a computer with 32 bits, a `usize` holds less than this.
                let more = usize::try_from(hi.saturating_sub(*lo)).unwrap_or(usize::MAX);
                few(more.saturating_add(1))?
            }
            Ty::OneOf(s) => s.len(),
            Ty::Union(variants) => {
                let mut sum = 0;
                for (_, fields) in variants.iter() {
                    sum = few(sum + product(&mut fields.iter().map(|(_, t)| t.count()))?)?;
                }
                sum
            }
            Ty::Record(fields) => product(&mut fields.iter().map(|(_, t)| t.count()))?,
            Ty::Tuple(ts) => product(&mut ts.iter().map(Ty::count))?,
            Ty::Set(t) => match t.count()? {
                n @ 0..=16 => 1 << n,
                _ => return few(usize::MAX),
            },
            Ty::List(t, max) => {
                let n = t.count()?;
                let (mut sum, mut longest) = (1usize, 1usize);
                for _ in 0..*max {
                    longest = longest.saturating_mul(n);
                    sum = few(sum.saturating_add(longest))?;
                    if longest == 0 {
                        break;
                    }
                }
                sum
            }
            Ty::Map(k, t) => {
                let (keys, n) = (k.count()?, t.count());
                product(&mut std::iter::repeat_n(n, keys))?
            }
            Ty::Optional(t) => t.count()?.saturating_add(1),
            Ty::Actor { copies, .. } => *copies as usize,
        })
    }

    /// How many values the largest of its values has at most, with those inside
    /// of others. Fails where [`Ty::count`] does.
    pub fn largest(&self) -> Result<usize, String> {
        let all = |parts: &mut dyn Iterator<Item = &Ty>| {
            let mut sum = 1usize;
            for t in parts {
                sum = sum.saturating_add(t.largest()?);
            }
            Ok::<_, String>(sum)
        };
        Ok(match self {
            Ty::Bool | Ty::Int | Ty::Range(..) | Ty::OneOf(_) | Ty::Actor { .. } => 1,
            Ty::Union(variants) => {
                let mut most = 1;
                for (_, fields) in variants.iter() {
                    most = most.max(all(&mut fields.iter().map(|(_, t)| t))?);
                }
                most
            }
            Ty::Record(fields) => all(&mut fields.iter().map(|(_, t)| t))?,
            Ty::Tuple(ts) => all(&mut ts.iter())?,
            Ty::Set(t) => t.count()?.saturating_mul(t.largest()?).saturating_add(1),
            Ty::List(t, max) => max.saturating_mul(t.largest()?).saturating_add(1),
            Ty::Map(k, t) => {
                let one = k.largest()?.saturating_add(t.largest()?);
                k.count()?.saturating_mul(one).saturating_add(1)
            }
            Ty::Optional(t) => t.largest()?,
        })
    }

    /// Every value of the type, in order. Fails for `int` and for types with
    /// more than [`MAX_ENUMERATION`] values.
    pub fn values(&self) -> Result<Vec<Value>, String> {
        let too_big = || format!("has more than {MAX_ENUMERATION} values");
        Ok(match self {
            Ty::Bool => vec![Value::Bool(false), Value::Bool(true)],
            Ty::Int => return Err("is unbounded".into()),
            Ty::Range(lo, hi) => {
                if hi.saturating_sub(*lo) >= MAX_ENUMERATION as i64 {
                    return Err(too_big());
                }
                (*lo..=*hi).map(Value::Int).collect()
            }
            Ty::OneOf(s) => s.iter().cloned().collect(),
            Ty::Union(variants) => {
                let mut out = Vec::new();
                for (name, fields) in variants.iter() {
                    if fields.is_empty() {
                        out.push(Value::Sym(*name));
                    } else {
                        let tys: Vec<Ty> = fields.iter().map(|(_, t)| t.clone()).collect();
                        for vals in product(&tys)? {
                            out.push(Value::Variant(*name, Arc::new(vals)));
                        }
                    }
                    if out.len() > MAX_ENUMERATION {
                        return Err(too_big());
                    }
                }
                out.sort();
                out
            }
            Ty::Record(fields) => {
                let tys: Vec<Ty> = fields.iter().map(|(_, t)| t.clone()).collect();
                product(&tys)?
                    .into_iter()
                    .map(|vals| {
                        Value::Record(Arc::new(fields.iter().map(|(f, _)| *f).zip(vals).collect()))
                    })
                    .collect()
            }
            Ty::Tuple(ts) => product(ts)?.into_iter().map(Value::tuple).collect(),
            Ty::Set(t) => {
                let elems = t.values()?;
                if elems.len() > 16 {
                    return Err(too_big());
                }
                // Each element doubles the subsets: those without it and with it.
                let mut subsets: Vec<Vec<Value>> = vec![vec![]];
                for e in &elems {
                    let with: Vec<Vec<Value>> = subsets
                        .iter()
                        .map(|s| s.iter().chain([e]).cloned().collect())
                        .collect();
                    subsets.extend(with);
                }
                let mut out: Vec<Value> = subsets.into_iter().map(Value::set).collect();
                out.sort();
                out
            }
            Ty::List(t, max) => {
                let elems = t.values()?;
                let mut out = vec![Value::list(vec![])];
                let mut layer: Vec<Vec<Value>> = vec![vec![]];
                for _ in 0..*max {
                    if out.len() + layer.len() * elems.len() > MAX_ENUMERATION {
                        return Err(too_big());
                    }
                    let mut next = Vec::new();
                    for l in &layer {
                        for e in &elems {
                            let mut l2 = l.clone();
                            l2.push(e.clone());
                            next.push(l2);
                        }
                    }
                    out.extend(next.iter().cloned().map(Value::list));
                    layer = next;
                }
                out.sort();
                out
            }
            Ty::Map(k, v) => {
                let keys = k.values()?;
                let tys = vec![(**v).clone(); keys.len()];
                product(&tys)?
                    .into_iter()
                    .map(|vals| Value::map(keys.iter().cloned().zip(vals)))
                    .collect()
            }
            Ty::Optional(t) => {
                let mut out = vec![Value::None];
                out.extend(t.values()?);
                out
            }
            Ty::Actor { actor, copies } => (0..*copies).map(|c| Value::Actor(*actor, c)).collect(),
        })
    }

    /// Converts a value into the form this type stores: an empty set becomes an
    /// empty map, and a copy of an `actor A in S` becomes its element of `S`
    /// where the type expects plain values. `key` gives that element.
    pub fn coerce(&self, v: Value, key: &dyn Fn(u32, u32) -> Option<Value>) -> Value {
        match (self, v) {
            (Ty::Actor { .. }, v) => v,
            (Ty::Optional(_), Value::None) => Value::None,
            (Ty::Optional(t), v) => t.coerce(v, key),
            // The set itself says whether it holds copies or their elements.
            (Ty::OneOf(s), v) if s.contains(&v) => v,
            (Ty::OneOf(s), v) => {
                let member = s.iter().find(|x| stands_for(&v, x, key)).cloned();
                member.unwrap_or(v)
            }
            (_, Value::Actor(a, c)) => match key(a, c) {
                Some(k) => k,
                None => Value::Actor(a, c),
            },
            (Ty::Map(..), Value::Set(s)) if s.is_empty() => Value::map([]),
            (Ty::Set(t), Value::Set(s)) => {
                if s.iter().any(needs_coercion) {
                    Value::set(s.iter().map(|x| t.coerce(x.clone(), key)))
                } else {
                    Value::Set(s)
                }
            }
            (Ty::List(t, _), Value::List(l)) => {
                if l.iter().any(needs_coercion) {
                    Value::list(l.iter().map(|x| t.coerce(x.clone(), key)).collect())
                } else {
                    Value::List(l)
                }
            }
            (Ty::Map(kt, vt), Value::Map(m)) => {
                if m.iter()
                    .any(|(k, x)| needs_coercion(k) || needs_coercion(x))
                {
                    Value::map(
                        m.iter()
                            .map(|(k, x)| (kt.coerce(k.clone(), key), vt.coerce(x.clone(), key))),
                    )
                } else {
                    Value::Map(m)
                }
            }
            (Ty::Tuple(ts), Value::Tuple(items)) if ts.len() == items.len() => Value::tuple(
                ts.iter()
                    .zip(items.iter())
                    .map(|(t, x)| t.coerce(x.clone(), key))
                    .collect(),
            ),
            (_, v) => v,
        }
    }

    /// The type written as in a model, for messages: `0..100`, `set of Colour`.
    pub fn show(&self, n: &dyn Names) -> String {
        match self {
            Ty::Bool => "bool".into(),
            Ty::Int => "int".into(),
            Ty::Range(lo, hi) => format!("{lo}..{hi}"),
            Ty::OneOf(s) => crate::value::show(&Value::Set(s.clone()), n),
            Ty::Union(vs) => vs
                .iter()
                .map(|(name, fields)| {
                    if fields.is_empty() {
                        n.sym(*name).to_string()
                    } else {
                        let fs: Vec<String> = fields
                            .iter()
                            .map(|(f, t)| format!("{}: {}", n.sym(*f), t.show(n)))
                            .collect();
                        format!("{}({})", n.sym(*name), fs.join(", "))
                    }
                })
                .collect::<Vec<_>>()
                .join(" | "),
            Ty::Record(fs) => {
                let fs: Vec<String> = fs
                    .iter()
                    .map(|(f, t)| format!("{}: {}", n.sym(*f), t.show(n)))
                    .collect();
                format!("{{ {} }}", fs.join(", "))
            }
            Ty::Tuple(ts) => {
                let ts: Vec<String> = ts.iter().map(|t| t.show(n)).collect();
                format!("({})", ts.join(", "))
            }
            Ty::Set(t) => format!("set of {}", t.show(n)),
            Ty::List(t, max) => format!("list of {} max {max}", t.show(n)),
            Ty::Map(k, v) => format!("map {} to {}", k.show(n), v.show(n)),
            Ty::Optional(t) => format!("{} or none", t.show(n)),
            Ty::Actor { actor, .. } => n.actor_name(*actor).to_string(),
        }
    }
}

/// Whether each of `vs` has one of `xs` for itself that it fits, and none is
/// left. A copy and its element may have another order. Each takes the first
/// that it fits, which is right unless the values in a set hold copies and
/// their elements side by side.
fn pair_up<T>(
    vs: impl Iterator<Item = T>,
    xs: impl Iterator<Item = T>,
    fits: impl Fn(&T, &T) -> bool,
) -> bool {
    let mut left: Vec<T> = xs.collect();
    for v in vs {
        match left.iter().position(|x| fits(&v, x)) {
            Some(i) => left.remove(i),
            None => return false,
        };
    }
    left.is_empty()
}

/// Whether `v` is `x`, or would be with some of its copies of an `actor A in S`
/// as their elements of `S`.
fn stands_for(v: &Value, x: &Value, key: &dyn Fn(u32, u32) -> Option<Value>) -> bool {
    let all = |vs: &[Value], xs: &[Value]| {
        vs.len() == xs.len() && vs.iter().zip(xs).all(|(v, x)| stands_for(v, x, key))
    };
    match (v, x) {
        (Value::Actor(a, c), x) => v == x || key(*a, *c).as_ref() == Some(x),
        (Value::Tuple(vs), Value::Tuple(xs)) | (Value::List(vs), Value::List(xs)) => all(vs, xs),
        (Value::Record(vs), Value::Record(xs)) => {
            vs.len() == xs.len()
                && (vs.iter().zip(xs.iter()))
                    .all(|(v, x)| v.0 == x.0 && stands_for(&v.1, &x.1, key))
        }
        (Value::Set(vs), Value::Set(xs)) => {
            pair_up(vs.iter(), xs.iter(), |v, x| stands_for(v, x, key))
        }
        (Value::Map(vs), Value::Map(xs)) => pair_up(vs.iter(), xs.iter(), |v, x| {
            stands_for(v.0, x.0, key) && stands_for(v.1, x.1, key)
        }),
        _ => v == x,
    }
}

/// Whether [`Ty::coerce`] could change the value.
pub fn needs_coercion(v: &Value) -> bool {
    match v {
        Value::Actor(..) => true,
        Value::Set(s) => s.is_empty() || s.iter().any(needs_coercion),
        Value::List(l) => l.iter().any(needs_coercion),
        Value::Tuple(l) => l.iter().any(needs_coercion),
        Value::Map(m) => m
            .iter()
            .any(|(k, x)| needs_coercion(k) || needs_coercion(x)),
        _ => false,
    }
}

/// Every combination of one value from each type.
fn product(tys: &[Ty]) -> Result<Vec<Vec<Value>>, String> {
    let mut out: Vec<Vec<Value>> = vec![vec![]];
    for t in tys {
        let vals = t.values()?;
        if out.len().saturating_mul(vals.len()) > MAX_ENUMERATION {
            return Err(format!("has more than {MAX_ENUMERATION} values"));
        }
        let mut next = Vec::with_capacity(out.len() * vals.len());
        for prefix in &out {
            for v in &vals {
                let mut p = prefix.clone();
                p.push(v.clone());
                next.push(p);
            }
        }
        out = next;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(i: i64) -> Value {
        Value::Int(i)
    }

    /// Copies 0 and 1 are named by the elements 10 and 11.
    fn named(_: u32, c: u32) -> Option<Value> {
        Some(Value::Int(i64::from(c) + 10))
    }

    #[test]
    fn copies_stand_for_their_elements() {
        let (a, b) = (Value::Actor(0, 0), Value::Actor(0, 1));
        let n = Value::Int;
        let fits = |v: &Value, x: &Value| stands_for(v, x, &named);
        assert!(fits(&a, &a) && fits(&a, &n(10)) && fits(&n(10), &n(10)));
        assert!(!fits(&a, &b) && !fits(&a, &n(11)) && !fits(&n(10), &a));

        let pair = |x: &Value, y: &Value| vec![x.clone(), y.clone()];
        for of in [Value::tuple, Value::list, Value::set] {
            assert!(fits(&of(pair(&a, &b)), &of(pair(&n(10), &b))));
            assert!(!fits(&of(pair(&a, &b)), &of(pair(&n(10), &n(12)))));
            assert!(!fits(&of(pair(&a, &n(10))), &of(vec![n(10)])));
        }
        // Two elements that stand for the same one, and one without a partner.
        let set = |x: &Value, y: &Value| Value::set(pair(x, y));
        assert!(!fits(&set(&a, &n(10)), &set(&n(10), &n(11))));
        assert!(!fits(&set(&a, &n(12)), &set(&a, &n(10))));
        let three = Value::set([a.clone(), n(10), b.clone()]);
        assert!(!fits(&three, &Value::set([n(10), n(11), b.clone()])));
        assert!(fits(&three, &Value::set([a.clone(), n(10), n(11)])));

        let record = |f: Sym, v: &Value| (f, v.clone());
        let of = |fs: Vec<(Sym, Value)>| Value::Record(Arc::new(fs));
        assert!(fits(&of(vec![record(1, &a)]), &of(vec![record(1, &n(10))])));
        assert!(!fits(
            &of(vec![record(1, &a)]),
            &of(vec![record(2, &n(10))])
        ));
        assert!(!fits(
            &of(vec![record(1, &a)]),
            &of(vec![record(1, &n(11))])
        ));
        let longer = of(vec![record(1, &n(10)), record(2, &n(0))]);
        assert!(!fits(&of(vec![record(1, &a)]), &longer));

        let map = |x: &Value, i, y: &Value, j| Value::map([(x.clone(), n(i)), (y.clone(), n(j))]);
        assert!(fits(&map(&a, 1, &b, 2), &map(&n(10), 1, &n(11), 2)));
        assert!(!fits(&map(&a, 1, &b, 2), &map(&n(10), 2, &n(11), 2)));
        assert!(!fits(&map(&a, 1, &b, 2), &map(&n(10), 1, &n(12), 2)));
        assert!(!fits(&map(&a, 1, &n(10), 1), &map(&n(10), 1, &n(11), 1)));
        assert!(!fits(&map(&a, 1, &n(12), 1), &map(&a, 1, &n(10), 1)));
        assert!(!fits(&map(&a, 1, &n(10), 1), &Value::map([(n(10), n(1))])));
    }

    #[test]
    fn a_member_of_a_set_goes_into_it_as_it_is() {
        let (copy, element) = (Value::Actor(0, 0), Value::Int(10));
        let both = Ty::OneOf(Arc::new(
            [copy.clone(), element.clone()].into_iter().collect(),
        ));
        assert_eq!(both.coerce(copy.clone(), &named), copy);
        let elements = Ty::OneOf(Arc::new([element.clone()].into_iter().collect()));
        assert_eq!(elements.coerce(copy, &named), element);
        assert_eq!(
            elements.coerce(Value::Actor(0, 1), &named),
            Value::Actor(0, 1)
        );
    }

    #[test]
    fn check_rejects_mismatched_shapes() {
        let b = (-8, 8);
        let union = Ty::Union(Arc::new(vec![(0, vec![(1, Ty::Range(0, 1))]), (2, vec![])]));
        assert!(union
            .check(&Value::Variant(0, Arc::new(vec![int(1)])), b)
            .is_ok());
        assert!(union
            .check(&Value::Variant(0, Arc::new(vec![])), b)
            .is_err());
        assert!(union
            .check(&Value::Variant(9, Arc::new(vec![])), b)
            .is_err());
        assert!(union.check(&Value::Sym(2), b).is_ok());
        assert!(union.check(&Value::Sym(0), b).is_err());
        let record = Ty::Record(Arc::new(vec![(1, Ty::Bool)]));
        assert!(record
            .check(&Value::Record(Arc::new(vec![(1, Value::Bool(true))])), b)
            .is_ok());
        assert!(record
            .check(&Value::Record(Arc::new(vec![(2, Value::Bool(true))])), b)
            .is_err());
        assert!(record.check(&Value::Record(Arc::new(vec![])), b).is_err());
        let tuple = Ty::Tuple(vec![Ty::Bool, Ty::Bool]);
        assert!(tuple
            .check(&Value::tuple(vec![Value::Bool(true)]), b)
            .is_err());
        assert_eq!(Ty::Int.check(&int(9), b), Err(Misfit::IntBound));
        assert_eq!(Ty::Int.check(&int(8), b), Ok(()));
    }

    #[test]
    fn cardinality_and_enumeration() {
        assert_eq!(Ty::Bool.cardinality(), Some(2));
        assert_eq!(Ty::Int.cardinality(), None);
        assert_eq!(Ty::Range(3, 1).cardinality(), Some(0));
        assert_eq!(
            Ty::Actor {
                actor: 0,
                copies: 3
            }
            .cardinality(),
            Some(3)
        );
        assert_eq!(Ty::Optional(Box::new(Ty::Bool)).cardinality(), Some(3));
        assert_eq!(Ty::Set(Box::new(Ty::Range(0, 2))).cardinality(), Some(8));
        assert_eq!(Ty::List(Box::new(Ty::Bool), 2).cardinality(), Some(7));
        assert!(Ty::Range(0, 1 << 30).values().is_err());
        assert!(Ty::Set(Box::new(Ty::Range(0, 30))).values().is_err());
        assert!(Ty::List(Box::new(Ty::Range(0, 99)), 4).values().is_err());
        let big = Ty::Union(Arc::new(vec![(
            0,
            vec![(1, Ty::Range(0, 2047)), (2, Ty::Range(0, 1023))],
        )]));
        assert!(big.values().is_err());
    }

    #[test]
    fn enumeration_limits_are_inclusive() {
        let big = 1i64 << 40;
        assert_eq!(Ty::Range(0, big).cardinality(), Some(big as u128 + 1));
        assert_eq!(
            Ty::Optional(Box::new(Ty::Range(0, big))).cardinality(),
            Some(big as u128 + 2)
        );
        assert_eq!(
            Ty::Set(Box::new(Ty::Range(1, 16)))
                .values()
                .map(|v| v.len()),
            Ok(1 << 16)
        );
        assert!(Ty::Set(Box::new(Ty::Range(1, 17))).values().is_err());
        let exactly = Ty::Union(Arc::new(vec![(
            0,
            vec![(1, Ty::Range(0, 1023)), (2, Ty::Range(0, 1023))],
        )]));
        assert_eq!(exactly.values().map(|v| v.len()), Ok(MAX_ENUMERATION));
        let over = Ty::Union(Arc::new(vec![
            (0, vec![(1, Ty::Range(0, 1023)), (2, Ty::Range(0, 1023))]),
            (3, vec![]),
        ]));
        assert!(over.values().is_err());
        let list = |max| Ty::List(Box::new(Ty::Bool), max);
        assert_eq!(list(19).values().map(|v| v.len()), Ok(MAX_ENUMERATION - 1));
        assert!(list(20).values().is_err());
        let pair = Ty::Tuple(vec![Ty::Range(0, 1023), Ty::Range(0, 1023)]);
        assert_eq!(pair.values().map(|v| v.len()), Ok(MAX_ENUMERATION));
        assert!(Ty::Tuple(vec![Ty::Range(0, 1024), Ty::Range(0, 1023)])
            .values()
            .is_err());
    }

    #[test]
    fn coerce_replaces_keyed_copies_and_empty_sets() {
        let key = |a: u32, c: u32| (a == 1).then(|| Value::Sym(10 + c));
        let copy = Value::Actor(1, 0);
        let plain = Value::Actor(0, 0);
        assert_eq!(Ty::Bool.coerce(copy.clone(), &key), Value::Sym(10));
        assert_eq!(Ty::Bool.coerce(plain.clone(), &key), plain);
        let map = Ty::Map(Box::new(Ty::Bool), Box::new(Ty::Bool));
        assert_eq!(map.coerce(Value::empty_set(), &key), Value::map([]));
        assert_eq!(
            map.coerce(Value::map([(copy.clone(), copy.clone())]), &key),
            Value::map([(Value::Sym(10), Value::Sym(10))])
        );
        let list = Ty::List(Box::new(Ty::Bool), 2);
        assert_eq!(
            list.coerce(Value::list(vec![copy.clone()]), &key),
            Value::list(vec![Value::Sym(10)])
        );
        let set = Ty::Set(Box::new(Ty::Bool));
        assert_eq!(
            set.coerce(Value::set([copy.clone()]), &key),
            Value::set([Value::Sym(10)])
        );
        let actor = Ty::Actor {
            actor: 1,
            copies: 2,
        };
        assert_eq!(actor.coerce(copy.clone(), &key), copy);
        let tuple = Ty::Tuple(vec![Ty::Bool]);
        assert_eq!(
            tuple.coerce(Value::tuple(vec![copy.clone()]), &key),
            Value::tuple(vec![Value::Sym(10)])
        );
        assert!(needs_coercion(&Value::list(vec![copy.clone()])));
        assert!(needs_coercion(&Value::map([(copy.clone(), Value::Int(1))])));
        assert!(needs_coercion(&Value::map([(Value::Int(1), copy.clone())])));
        assert!(!needs_coercion(&Value::map([(
            Value::Int(1),
            Value::Int(1)
        )])));
        assert!(needs_coercion(&Value::empty_set()));
        assert!(!needs_coercion(&Value::set([Value::Bool(true)])));
    }

    #[test]
    fn maps_are_total_and_copies_belong_to_their_actor() {
        let b = (-8, 8);
        let map = Ty::Map(Box::new(Ty::Range(0, 1)), Box::new(Ty::Bool));
        let t = Value::Bool(true);
        assert!(map.check(&Value::map([(int(0), t.clone())]), b).is_err());
        assert!(map
            .check(&Value::map([(int(0), t.clone()), (int(1), t.clone())]), b)
            .is_ok());
        let node = Ty::Actor {
            actor: 0,
            copies: 2,
        };
        assert!(node.check(&Value::Actor(0, 1), b).is_ok());
        assert!(node.check(&Value::Actor(0, 2), b).is_err());
        assert!(node.check(&Value::Actor(1, 0), b).is_err());
    }

    #[test]
    fn cardinalities() {
        assert_eq!(Ty::Bool.cardinality(), Some(2));
        assert_eq!(Ty::Int.cardinality(), None);
        assert_eq!(Ty::Range(1, 1).cardinality(), Some(1));
        assert_eq!(Ty::Range(2, 1).cardinality(), Some(0));
        assert_eq!(Ty::Range(0, 1 << 40).cardinality(), Some((1 << 40) + 1));
        let node = Ty::Actor {
            actor: 0,
            copies: 3,
        };
        assert_eq!(node.cardinality(), Some(3));
        assert_eq!(Ty::Set(Box::new(Ty::Range(0, 2))).cardinality(), Some(8));
        assert_eq!(Ty::Optional(Box::new(Ty::Bool)).cardinality(), Some(3));
    }

    #[test]
    fn subsets_are_listed_once_each() {
        let sets = Ty::Set(Box::new(Ty::Range(0, 1))).values().unwrap();
        let want = [
            Value::empty_set(),
            Value::set([int(0)]),
            Value::set([int(0), int(1)]),
            Value::set([int(1)]),
        ];
        let mut want = want.to_vec();
        want.sort();
        assert_eq!(sets, want);
    }

    #[test]
    fn list_enumeration_stops_exactly_at_the_limit() {
        // One empty list plus one list per element: exactly the limit.
        let n = MAX_ENUMERATION as i64 - 1;
        let at_limit = Ty::List(Box::new(Ty::Range(1, n)), 1);
        assert_eq!(at_limit.values().map(|v| v.len()), Ok(MAX_ENUMERATION));
        let over = Ty::List(Box::new(Ty::Range(0, n)), 1);
        assert!(over.values().is_err());
    }

    #[test]
    fn counting_agrees_with_listing() {
        let boxed = |ty: &Ty| Box::new(ty.clone());
        let limit = MAX_ENUMERATION as i64;
        let small = [
            Ty::Bool,
            Ty::Int,
            Ty::Range(0, -1),
            Ty::Range(-3, 5),
            Ty::Range(1, 16),
            Ty::Range(0, 16),
            Ty::Range(0, limit),
            Ty::Range(i64::MIN, i64::MAX),
            Ty::OneOf(match Value::set([int(1), Value::None]) {
                Value::Set(values) => values,
                _ => unreachable!(),
            }),
            Ty::Actor {
                actor: 0,
                copies: 3,
            },
        ];
        let mut all = small.to_vec();
        all.push(Ty::Range(1, limit));
        all.extend([(4, 4), (4, 3), (4, 1)].map(|(lo, hi)| Ty::Range(lo, hi)));
        for a in &small {
            all.push(Ty::Set(boxed(a)));
            all.push(Ty::Optional(boxed(a)));
            all.extend((0..=5).map(|max| Ty::List(boxed(a), max)));
            for b in &small {
                all.push(Ty::Tuple(vec![a.clone(), b.clone()]));
                all.push(Ty::Map(boxed(a), boxed(b)));
                all.push(Ty::Record(Arc::new(vec![(0, a.clone()), (1, b.clone())])));
                let one = (0, vec![(0, a.clone())]);
                let two = (2, vec![(0, b.clone()), (1, b.clone())]);
                all.push(Ty::Union(Arc::new(vec![one, (1, vec![]), two])));
            }
        }
        let nested = [&all[12], &all[20], all.last().unwrap()].map(|t| Ty::Set(boxed(t)));
        all.extend(nested);
        for ty in &all {
            let listed = ty.values().map(|values| values.len());
            assert_eq!(ty.count(), listed, "{ty:?}");
        }
        // A number of keys or places that would take long to go through.
        let empty = Ty::Range(0, -1);
        assert_eq!(Ty::List(boxed(&empty), usize::MAX).count(), Ok(1));
        let one = Ty::Map(boxed(&Ty::Range(1, 20)), boxed(&Ty::Bool));
        assert_eq!(one.count(), Ok(MAX_ENUMERATION));
    }

    #[test]
    fn coercion_leaves_other_shapes_alone() {
        let key = |_: u32, _: u32| None;
        let map = Ty::Map(Box::new(Ty::Bool), Box::new(Ty::Bool));
        let full = Value::set([int(1)]);
        assert_eq!(map.coerce(full.clone(), &key), full);
        // A value that needs coercion under a key that does not.
        let nested = Ty::Map(Box::new(Ty::Bool), Box::new(map.clone()));
        assert_eq!(
            nested.coerce(Value::map([(Value::Bool(true), Value::empty_set())]), &key),
            Value::map([(Value::Bool(true), Value::map([]))])
        );
        let pair = Value::tuple(vec![Value::empty_set(), int(1)]);
        let single = Ty::Tuple(vec![map]);
        assert_eq!(single.coerce(pair.clone(), &key), pair);
        assert!(needs_coercion(&Value::tuple(vec![Value::empty_set()])));
        assert!(!needs_coercion(&Value::tuple(vec![int(1)])));
    }
}
