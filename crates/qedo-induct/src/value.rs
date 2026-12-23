//! Types and values of a model, and how they are written in SMT.

use crate::smt;

/// Sets and ranges with at most this many known elements are written out
/// instead of using a quantifier.
pub const SMALL: usize = 64;

/// The same for the positions of a list.
pub const SHORT: i64 = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Bool,
    Int,
    Range(String, String),
    /// One of some names, or of some numbers.
    OneOf {
        names: bool,
        items: Vec<String>,
    },
    /// A copy of an actor, written as its id or key.
    Actor(usize),
    Opt(Box<Ty>),
    Tuple(Vec<Ty>),
    /// A record or union type of the model, by position.
    Record(usize),
    Union(usize),
    Set(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    List(Box<Ty>, String),
}

impl Ty {
    pub fn is_int(&self) -> bool {
        matches!(
            self,
            Ty::Int | Ty::Range(..) | Ty::OneOf { names: false, .. }
        )
    }
}

/// A set, as the condition on a member. `var` stands for the member.
#[derive(Clone, Debug)]
pub struct Set {
    pub elem: Ty,
    pub var: String,
    pub cond: String,
    /// All possible members with their conditions, if they are few.
    pub items: Option<Vec<(String, String)>>,
    /// The bounds of a range, for its size.
    pub range: Option<(String, String)>,
    /// The array this set is stored in.
    pub array: Option<String>,
}

impl Set {
    pub fn has(&self, member: &str) -> String {
        match &self.items {
            Some(items) => smt::or(
                items
                    .iter()
                    .map(|(item, cond)| smt::and([cond, &smt::eq(item, member)])),
            ),
            None => self.cond.replace(&self.var, member),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Val {
    Term(Ty, String),
    /// `none`, before its type is known.
    None,
    /// `{}`, a set or a map.
    Empty,
    Set(Box<Set>),
    Tuple(Vec<Val>),
    List(Vec<Val>),
    /// `value` for each `var` in `keys`.
    Map {
        keys: Box<Set>,
        value: Box<Val>,
    },
    /// Fields in the order of the declaration.
    Record(usize, Vec<Val>),
}

/// The length of the longest term for a value, which most models use once.
pub const LONGEST_VALUE: usize = 10_000_000;
/// How many parts a tuple, list, record or map can have, with those inside.
const MOST_PARTS: usize = 10_000;

impl Val {
    /// The number of terms inside.
    pub fn parts(&self) -> usize {
        match self {
            Val::Tuple(vs) | Val::List(vs) | Val::Record(_, vs) => {
                1 + vs.iter().map(Val::parts).sum::<usize>()
            }
            Val::Map { value, .. } => 1 + value.parts(),
            Val::Term(..) | Val::None | Val::Empty | Val::Set(_) => 1,
        }
    }

    /// Whether the value takes too much memory to go on with.
    pub fn too_long(&self) -> bool {
        match self {
            Val::Term(_, term) => term.len() > LONGEST_VALUE,
            Val::Set(set) => {
                let items = set.items.iter().flatten();
                let len: usize = items.map(|(item, cond)| item.len() + cond.len()).sum();
                set.cond.len().max(len) > LONGEST_VALUE
            }
            _ => self.parts() > MOST_PARTS,
        }
    }
}

impl Val {
    pub fn int(term: String) -> Val {
        Val::Term(Ty::Int, term)
    }

    pub fn bool(term: String) -> Val {
        Val::Term(Ty::Bool, term)
    }

    /// Replaces a bound variable by a term.
    pub fn with(&self, var: &str, term: &str) -> Val {
        let set = |s: &Set| Set {
            cond: s.cond.replace(var, term),
            items: s.items.as_ref().map(|items| {
                let new = |t: &String| t.replace(var, term);
                items.iter().map(|(a, b)| (new(a), new(b))).collect()
            }),
            range: s
                .range
                .as_ref()
                .map(|(a, b)| (a.replace(var, term), b.replace(var, term))),
            array: s.array.as_ref().map(|a| a.replace(var, term)),
            ..s.clone()
        };
        let all = |vs: &[Val]| vs.iter().map(|v| v.with(var, term)).collect();
        match self {
            Val::Term(ty, t) => Val::Term(ty.clone(), t.replace(var, term)),
            Val::None => Val::None,
            Val::Empty => Val::Empty,
            Val::Set(s) => Val::Set(Box::new(set(s))),
            Val::Tuple(vs) => Val::Tuple(all(vs)),
            Val::List(vs) => Val::List(all(vs)),
            Val::Record(i, vs) => Val::Record(*i, all(vs)),
            Val::Map { keys, value } => Val::Map {
                keys: Box::new(set(keys)),
                value: Box::new(value.with(var, term)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_that_are_too_long() {
        let term = |n: usize| Val::int("1".repeat(n));
        assert!(!term(LONGEST_VALUE).too_long());
        assert!(term(LONGEST_VALUE + 1).too_long());
        let set = |n: usize| Set {
            elem: Ty::Int,
            var: "x".into(),
            cond: "1".repeat(n),
            items: None,
            range: None,
            array: None,
        };
        assert!(!Val::Set(Box::new(set(LONGEST_VALUE))).too_long());
        assert!(Val::Set(Box::new(set(LONGEST_VALUE + 1))).too_long());
        // The list is a part too.
        let list = |n: usize| Val::List(vec![term(1); n]);
        assert!(!list(MOST_PARTS - 1).too_long());
        assert!(list(MOST_PARTS).too_long());
        let map = |n: usize| Val::Map {
            keys: Box::new(set(1)),
            value: Box::new(list(n)),
        };
        assert!(!map(MOST_PARTS - 2).too_long());
        assert!(map(MOST_PARTS - 1).too_long());
    }
}
