//! The type of an expression, where it is plain to see, and which types have
//! no value in common.
//!
//! Qedo checks types when a value is stored, so an expression has no type of
//! its own. What the declarations say is still enough to see that some
//! comparisons can never be true (`light == 3`): a property built on one
//! would hold, or fail, for no reason in the model.

use crate::ir::*;
use crate::ty::Ty;
use crate::value::{Sym, Value};
use qedo_core::ast::{BinaryOp, QuantKind};
use std::cell::Cell;
use std::sync::Arc;

/// The type of `e`; `None` when it is not plain. `local` gives the types of
/// local names.
pub fn ty_of(m: &Model, e: &E, local: &dyn Fn(Local) -> Option<Ty>) -> Option<Ty> {
    known(m, e, local, None)
}

/// The same for more expressions, also through definitions. Only for looking
/// at what a value can be: a mistake is not reported from it.
pub fn wide_ty_of(m: &Model, e: &E, local: &dyn Fn(Local) -> Option<Ty>) -> Option<Ty> {
    // No deeper than there are definitions: one may call itself.
    let wide = Wide {
        calls: m.defs.len(),
        parts: &Cell::new(MOST_PARTS),
    };
    known(m, e, local, Some(wide))
}

/// The most parts of definitions that [`wide_ty_of`] looks at. One that uses
/// another twice, and so on, would take forever.
const MOST_PARTS: usize = 5000;

/// What [`wide_ty_of`] may still look at.
#[derive(Clone, Copy)]
struct Wide<'a> {
    /// How many more definitions can be opened inside of each other.
    calls: usize,
    parts: &'a Cell<usize>,
}

fn known(m: &Model, e: &E, local: &dyn Fn(Local) -> Option<Ty>, wide: Option<Wide>) -> Option<Ty> {
    if let Some(w) = wide {
        w.parts.set(w.parts.get().checked_sub(1)?);
    }
    let ty = |e: &E| known(m, e, local, wide);
    match &e.k {
        K::Lit(v) => Some(Ty::OneOf(Arc::new([v.clone()].into()))),
        K::Local(l) => local(*l),
        K::Global(s) => Some(m.slots.get(*s as usize)?.ty.clone()),
        K::Own { actor, var } => Some(var_ty(m, *actor, *var)),
        K::ActorIndex(a, _) => Some(Ty::Actor {
            actor: *a,
            copies: m.actors[*a as usize].copies,
        }),
        K::Queue(c, _) => {
            let ch = &m.channels[*c as usize];
            Some(Ty::List(Box::new(ch.msg_ty.clone()), ch.capacity))
        }
        K::Neg(_)
        | K::Quant {
            kind: QuantKind::Count | QuantKind::Sum,
            ..
        } => Some(Ty::Int),
        // `map k in K: e` builds a map.
        K::Quant {
            kind: QuantKind::Map,
            ..
        } => None,
        K::Quant {
            kind: QuantKind::Choose,
            domain,
            ..
        } => element_ty(ty(domain)?),
        K::Not(_)
        | K::Quant { .. }
        | K::IsAt(..)
        | K::IsDone(_)
        | K::Expired(_)
        | K::LastStep(_)
        | K::Enabled(_) => Some(Ty::Bool),
        K::Binary(op, a, b) => match op {
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => Some(Ty::Int),
            // `+` also joins lists, and `-` also takes the members of a set
            // out of another.
            BinaryOp::Add | BinaryOp::Sub => {
                let (a, b) = (ty(a), ty(b));
                if a.as_ref().is_some_and(numeric) || b.as_ref().is_some_and(numeric) {
                    return Some(Ty::Int);
                }
                wide.and_then(|_| joined(a?, b, *op))
            }
            BinaryOp::Range => Some(Ty::Set(Box::new(Ty::Int))),
            BinaryOp::Intersect | BinaryOp::Union => wide.and_then(|_| joined(ty(a)?, ty(b), *op)),
            _ => Some(Ty::Bool),
        },
        K::Builtin(Builtin::Len | Builtin::Abs, _) => Some(Ty::Int),
        // `range(a, b)` lists numbers, `a..b` is a set of them.
        K::Builtin(Builtin::Range, _) => Some(Ty::List(Box::new(Ty::Int), usize::MAX)),
        K::Set(items) | K::List(items) => {
            let types: Vec<Ty> = items.iter().map(ty).collect::<Option<_>>()?;
            let Some(values) = types.iter().map(only).collect::<Option<Vec<_>>>() else {
                let first = types.first().filter(|t| types.iter().all(|u| u == *t))?;
                let of = Box::new(first.clone());
                return wide.map(|_| match &e.k {
                    K::Set(_) => Ty::Set(of),
                    _ => Ty::List(of, usize::MAX),
                });
            };
            let all = match &e.k {
                K::Set(_) => Value::set(values),
                _ => Value::list(values),
            };
            Some(Ty::OneOf(Arc::new([all].into())))
        }
        K::Tuple(items) => {
            let types: Vec<Ty> = items.iter().map(ty).collect::<Option<_>>()?;
            let values: Option<Vec<Value>> = types.iter().map(only).collect();
            Some(match values {
                Some(vs) => Ty::OneOf(Arc::new([Value::tuple(vs)].into())),
                None => Ty::Tuple(types),
            })
        }
        K::Field(b, f) => match present(ty(b)?) {
            Ty::Record(fs) => fs.iter().find(|(n, _)| n == f).map(|(_, t)| t.clone()),
            Ty::Actor { actor, .. } => {
                let var = *m.actors[actor as usize].var_index.get(f)?;
                Some(var_ty(m, actor, var))
            }
            _ => None,
        },
        K::Index(b, i) => match present(ty(b)?) {
            Ty::Map(_, v) | Ty::List(v, _) => Some(*v),
            Ty::Tuple(ts) => match i.k {
                K::Lit(Value::Int(i)) => ts.get(usize::try_from(i).ok()?).cloned(),
                _ => ts.iter().all(|t| *t == ts[0]).then(|| ts[0].clone()),
            },
            _ => None,
        },
        K::Was(x) => ty(x),
        K::Cond(_, a, b) => match (ty(a)?, ty(b)?) {
            (a, b) if a == b => Some(a),
            (a, b) => (numeric(&a) && numeric(&b)).then_some(Ty::Int),
        },
        _ => {
            let wide = wide?;
            match &e.k {
                K::Builtin(Builtin::First | Builtin::Last, args) => element_ty(ty(&args[0])?),
                K::Builtin(Builtin::Rest, args) => ty(&args[0]),
                K::Comprehension {
                    kind: kind @ (Comp::Set | Comp::List),
                    element,
                    binds,
                    domain,
                    ..
                } => {
                    let of = ty(domain).and_then(element_ty);
                    let inner = |l: Local| match binds.contains(&l) {
                        true => of.clone(),
                        false => local(l),
                    };
                    let element = Box::new(known(m, element, &inner, Some(wide))?);
                    Some(match kind {
                        Comp::Set => Ty::Set(element),
                        _ => Ty::List(element, usize::MAX),
                    })
                }
                K::Call(id, args) => {
                    let calls = wide.calls.checked_sub(1)?;
                    let inner = |l: Local| args.get(l as usize).and_then(ty);
                    known(
                        m,
                        &m.defs[*id as usize].body,
                        &inner,
                        Some(Wide { calls, ..wide }),
                    )
                }
                _ => None,
            }
        }
    }
}

/// The type of `a - b`, `a & b`, `a | b` or `a + b` for sets and lists.
fn joined(a: Ty, b: Option<Ty>, op: BinaryOp) -> Option<Ty> {
    let list = matches!(a, Ty::List(..));
    let (x, y) = (element_ty(a)?, b.and_then(element_ty));
    let of = |t: Ty| match list {
        true => Ty::List(Box::new(t), usize::MAX),
        false => Ty::Set(Box::new(t)),
    };
    match op {
        // What is left was already in the first set.
        BinaryOp::Sub | BinaryOp::Intersect => Some(of(x)),
        _ => match (x, y?) {
            (x, y) if x == y => Some(of(x)),
            (Ty::OneOf(x), Ty::OneOf(y)) => Some(of(Ty::OneOf(Arc::new(
                x.iter().chain(y.iter()).cloned().collect(),
            )))),
            (Ty::OneOf(some), all @ Ty::Actor { .. })
            | (all @ Ty::Actor { .. }, Ty::OneOf(some)) => {
                some.iter().all(|v| of_actor(v, &all)).then(|| of(all))
            }
            _ => None,
        },
    }
}

fn of_actor(v: &Value, t: &Ty) -> bool {
    matches!((v, t), (Value::Actor(a, _), Ty::Actor { actor, .. }) if a == actor)
}

/// The type of the values of `t` other than `none`.
pub fn present(t: Ty) -> Ty {
    match t {
        Ty::Optional(t) => present(*t),
        t => t,
    }
}

/// The value of a type that has just one.
pub fn only(t: &Ty) -> Option<Value> {
    match t {
        Ty::OneOf(s) if s.len() == 1 => s.iter().next().cloned(),
        _ => None,
    }
}

fn var_ty(m: &Model, actor: u32, var: u32) -> Ty {
    m.actors[actor as usize].vars[var as usize].ty.clone()
}

fn numeric(t: &Ty) -> bool {
    match t {
        Ty::Int | Ty::Range(..) => true,
        Ty::OneOf(s) => s.iter().all(|v| matches!(v, Value::Int(_))),
        _ => false,
    }
}

/// The type of what `x in …`, `all x in …` or `pick x from …` goes through,
/// given the type of the collection.
pub fn element_ty(t: Ty) -> Option<Ty> {
    match t {
        Ty::Set(t) | Ty::List(t, _) | Ty::Map(t, _) => Some(*t),
        t => {
            let items: Vec<Value> = match only(&t)? {
                Value::Set(s) => s.iter().cloned().collect(),
                Value::List(l) => l.to_vec(),
                Value::Map(m) => m.keys().cloned().collect(),
                _ => return None,
            };
            (!items.is_empty()).then(|| Ty::OneOf(Arc::new(items.into_iter().collect())))
        }
    }
}

/// The types of the parts of a tuple.
pub fn part_types(t: Ty) -> Option<Vec<Ty>> {
    match t {
        Ty::Tuple(ts) => Some(ts),
        Ty::OneOf(all) => {
            let mut parts: Vec<Vec<Value>> = vec![];
            for v in all.iter() {
                let Value::Tuple(vs) = v else { return None };
                parts.resize(vs.len(), vec![]);
                parts.iter_mut().zip(vs.iter()).for_each(|(p, v)| {
                    p.push(v.clone());
                });
            }
            let of = |p: Vec<Value>| Ty::OneOf(Arc::new(p.into_iter().collect()));
            Some(parts.into_iter().map(of).collect())
        }
        _ => None,
    }
}

/// Whether some value of type `a` may equal some value of type `b`. Numbers
/// are not looked at (`x == 5` is a fair question about an `x: 0..3`), nor is
/// what collections and records hold.
pub fn may_equal(m: &Model, a: &Ty, b: &Ty) -> bool {
    let keyed = |t: &Ty| match t {
        Ty::Actor { actor, .. } => m.actors[*actor as usize].keys.is_some(),
        _ => false,
    };
    match (a, b) {
        // A constant with a set that is empty for one of the checked sizes.
        (Ty::OneOf(s), _) | (_, Ty::OneOf(s)) if s.is_empty() => true,
        (Ty::OneOf(s), t) | (t, Ty::OneOf(s)) => s.iter().any(|v| may_be(m, t, v)),
        (Ty::Optional(_), Ty::Optional(_)) => true,
        (Ty::Optional(x), y) | (y, Ty::Optional(x)) => may_equal(m, x, y),
        // A copy of an `actor A in S` stands for its element of `S`.
        (x, y) if keyed(x) || keyed(y) => true,
        (Ty::Actor { actor: x, .. }, Ty::Actor { actor: y, .. }) => x == y,
        (Ty::Union(xs), Ty::Union(ys)) => xs.iter().any(|(x, _)| ys.iter().any(|(y, _)| x == y)),
        (Ty::Tuple(xs), Ty::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| may_equal(m, x, y))
        }
        (Ty::Int | Ty::Range(..), Ty::Int | Ty::Range(..)) => true,
        // An empty map equals the empty set.
        (Ty::Set(_), Ty::Map(..)) | (Ty::Map(..), Ty::Set(_)) => true,
        (x, y) => std::mem::discriminant(x) == std::mem::discriminant(y),
    }
}

/// Whether `v` is the kind of value that type `t` holds (see [`may_equal`]).
fn may_be(m: &Model, t: &Ty, v: &Value) -> bool {
    match (t, v) {
        (Ty::Optional(t), v) => *v == Value::None || may_be(m, t, v),
        (Ty::OneOf(s), v) => s.is_empty() || s.iter().any(|x| same_kind(m, x, v)),
        (Ty::Actor { actor, .. }, Value::Actor(a, _)) => {
            // The copies of an actor can be the keys of another.
            let keyed = |a: u32| m.actors[a as usize].keys.is_some();
            a == actor || keyed(*a) || keyed(*actor)
        }
        (Ty::Actor { actor, .. }, _) => m.actors[*actor as usize].keys.is_some(),
        (_, Value::Actor(a, _)) => m.actors[*a as usize].keys.is_some(),
        (Ty::Bool, Value::Bool(_))
        | (Ty::Int | Ty::Range(..), Value::Int(_))
        | (Ty::Record(_), Value::Record(_))
        | (Ty::Set(_), Value::Set(_))
        | (Ty::List(..), Value::List(_))
        | (Ty::Map(..), Value::Map(_)) => true,
        // `{}` is both the empty set and the empty map.
        (Ty::Map(..), Value::Set(s)) => s.is_empty(),
        (Ty::Set(_), Value::Map(m)) => m.is_empty(),
        (Ty::Union(xs), Value::Sym(s) | Value::Variant(s, _)) => xs.iter().any(|(x, _)| x == s),
        (Ty::Tuple(ts), Value::Tuple(vs)) => {
            ts.len() == vs.len() && ts.iter().zip(vs.iter()).all(|(t, v)| may_be(m, t, v))
        }
        _ => false,
    }
}

fn same_kind(m: &Model, a: &Value, b: &Value) -> bool {
    let keyed = |v: &Value| match v {
        Value::Actor(a, _) => m.actors[*a as usize].keys.is_some(),
        _ => false,
    };
    match (a, b) {
        (Value::Sym(_), Value::Sym(_)) => a == b,
        (Value::Variant(x, _), Value::Variant(y, _)) => x == y,
        (Value::Actor(x, _), Value::Actor(y, _)) if x == y => true,
        (Value::Actor(..), Value::Actor(..)) => keyed(a) || keyed(b),
        _ => keyed(a) || keyed(b) || std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// The element of `S` for a copy of an `actor A in S`, and `v` itself for
/// any other value.
fn element(m: &Model, v: &Value) -> Value {
    let key = match v {
        Value::Actor(a, c) => m.actors[*a as usize].keys.as_ref().map(|k| &k[*c as usize]),
        _ => None,
    };
    key.unwrap_or(v).clone()
}

/// Whether every value of type `t` matches one of the patterns.
pub fn always_match(m: &Model, t: Option<&Ty>, pats: &[Pat]) -> bool {
    let takes_all = |p: &Pat| matches!(p, Pat::Any | Pat::Bind(_));
    let named = |name: &Sym| {
        pats.iter().any(|p| match p {
            Pat::Variant(x, fields) => x == name && fields.iter().all(|(_, p)| takes_all(p)),
            _ => false,
        })
    };
    let taken = |v: &Value| match v {
        Value::Sym(x) | Value::Variant(x, _) => named(x),
        _ => false,
    };
    pats.iter().any(takes_all)
        || match t {
            Some(Ty::Union(xs)) => xs.iter().all(|(x, _)| named(x)),
            Some(Ty::OneOf(s)) => s.iter().all(|v| taken(&element(m, v))),
            // A copy of an `actor A in S` matches like its element of `S`.
            Some(Ty::Actor { actor, .. }) => {
                let keys = m.actors[*actor as usize].keys.as_ref();
                keys.is_some_and(|k| k.iter().all(taken))
            }
            _ => false,
        }
}

/// Whether a value of type `t` may match pattern `p`. Only the names of
/// variants are looked at.
pub fn may_match(m: &Model, t: &Ty, p: &Pat) -> bool {
    let Pat::Variant(name, fields) = p else {
        return true;
    };
    match t {
        Ty::Optional(t) => may_match(m, t, p),
        Ty::OneOf(s) => {
            let named = |v: &Value| match v {
                Value::Sym(x) | Value::Variant(x, _) => x == name,
                // It may stand for its element, as below.
                Value::Actor(a, _) => m.actors[*a as usize].keys.is_some(),
                _ => false,
            };
            // A constant can be empty for one of the checked sizes.
            s.is_empty() || s.iter().any(named)
        }
        Ty::Union(xs) => xs.iter().any(|(x, ts)| {
            x == name
                && fields
                    .iter()
                    .all(|(i, p)| ts.get(*i).is_none_or(|(_, t)| may_match(m, t, p)))
        }),
        // A copy of an `actor A in S` stands for its element of `S`.
        Ty::Actor { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        let src = "type M = Hi(n: 0..1) | End\nchannel net: M max 2\nvar x: 0..3 = 0\nvar y: 0..3 = 0\n\
                   var s: set of 0..3 = {}\nactor P count 2:\n    var k: 0..1 = 0\n\
                   def waiting = net\ndef both = {x, y}\ndef pair = [x, y]\ndef some_of = {i for i in s}\n\
                   def as_list = [i for i in s]\ndef again(n: int) = again(n)\n\
                   action Go:\n    x = 1\n";
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut models = crate::compile::compile(src, &parsed.model).expect("a model");
        models.remove(0)
    }

    #[test]
    fn types_of_definitions() {
        let m = model();
        let range = || Box::new(Ty::Range(0, 3));
        let message = Box::new(m.channels[0].msg_ty.clone());
        for (name, ty) in [
            ("waiting", Some(Ty::List(message, 2))),
            ("both", Some(Ty::Set(range()))),
            ("pair", Some(Ty::List(range(), usize::MAX))),
            ("some_of", Some(Ty::Set(range()))),
            ("as_list", Some(Ty::List(range(), usize::MAX))),
            ("again", None),
        ] {
            let def = m.defs.iter().find(|d| d.name == name).expect(name);
            assert_eq!(wide_ty_of(&m, &def.body, &|_| None), ty, "{name}");
        }
    }

    #[test]
    fn a_definition_that_calls_itself_is_opened_a_few_times() {
        let m = model();
        let again = m.defs.iter().find(|d| d.name == "again").unwrap();
        let parts = Cell::new(MOST_PARTS);
        let wide = Wide {
            calls: 3,
            parts: &parts,
        };
        assert_eq!(known(&m, &again.body, &|_| None, Some(wide)), None);
        assert!(parts.get() > MOST_PARTS - 10, "{}", parts.get());
    }

    #[test]
    fn types_of_joined_sets() {
        let one_of = |vs: &[Value]| Ty::OneOf(Arc::new(vs.iter().cloned().collect()));
        let set = |t: &Ty| Ty::Set(Box::new(t.clone()));
        let (one, two) = (Value::Int(1), Value::Int(2));
        let copy = |actor| Ty::Actor { actor, copies: 2 };
        let first = one_of(&[Value::Actor(0, 1)]);
        for (a, b, both) in [
            (Ty::Bool, Ty::Bool, Some(Ty::Bool)),
            (Ty::Bool, Ty::Int, None),
            (
                one_of(std::slice::from_ref(&one)),
                one_of(std::slice::from_ref(&two)),
                Some(one_of(&[one, two])),
            ),
            (first.clone(), copy(0), Some(copy(0))),
            (copy(0), first.clone(), Some(copy(0))),
            (first, copy(1), None),
        ] {
            let found = joined(set(&a), Some(set(&b)), BinaryOp::Union);
            assert_eq!(found, both.as_ref().map(set), "{a:?} {b:?}");
        }
    }

    #[test]
    fn types_of_the_parts_of_constant_tuples() {
        let one_of = |vs: &[i64]| Ty::OneOf(Arc::new(vs.iter().map(|n| Value::Int(*n)).collect()));
        let pair = |a, b| Value::tuple(vec![Value::Int(a), Value::Int(b)]);
        let pairs = Ty::OneOf(Arc::new([pair(1, 2), pair(1, 3)].into()));
        assert_eq!(part_types(pairs), Some(vec![one_of(&[1]), one_of(&[2, 3])]));
        assert_eq!(part_types(one_of(&[1])), None);
    }

    #[test]
    fn a_constant_without_values_may_equal_anything() {
        let m = model();
        let empty = Ty::OneOf(Arc::new([].into()));
        assert!(may_equal(&m, &empty, &Ty::Int));
        assert!(may_equal(&m, &Ty::Bool, &empty));
        assert!(!may_equal(&m, &Ty::Bool, &Ty::Int));
        let one = Ty::OneOf(Arc::new([Value::Int(1)].into()));
        assert!(may_equal(&m, &one, &Ty::Int));
        assert!(!may_equal(&m, &one, &Ty::Bool));
    }

    #[test]
    fn patterns_that_always_match() {
        let m = model();
        let Ty::Union(all) = &m.channels[0].msg_ty else {
            panic!()
        };
        let one = Ty::Union(Arc::new(vec![all[0].clone()]));
        let (a, b) = (all[0].0, all[1].0);
        assert!(always_match(&m, Some(&one), &[Pat::Variant(a, vec![])]));
        assert!(!always_match(&m, Some(&one), &[Pat::Variant(b, vec![])]));
        assert!(!always_match(&m, None, &[Pat::Variant(a, vec![])]));
        assert!(always_match(&m, None, &[Pat::Any]));
    }
}
