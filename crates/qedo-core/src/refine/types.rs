//! Whether both models mean the same by a type. This goes through what the
//! types are side by side, so it does not matter by which names they go.

use super::steady;
use crate::ast::*;
use std::collections::{BTreeMap, BTreeSet};

/// The types that a model declares.
pub(super) type Types = BTreeMap<String, TypeDef>;

pub(super) fn types(model: &Model) -> Types {
    let types = model.items.iter().filter_map(|item| match &item.kind {
        ItemKind::Type { name, def } => Some((name.name.clone(), def.clone())),
        _ => None,
    });
    types.collect()
}

/// Nothing if types are the same, or else the name that is something else in
/// the detailed model, if that is the reason.
type Same = Result<(), Option<String>>;

pub(super) struct Both<'t> {
    /// The types of the simpler and of the detailed model.
    pub own: &'t Types,
    pub there: &'t Types,
    /// The actors that have another name in the detailed model.
    pub actors: &'t BTreeMap<String, String>,
    /// The constants and actors that are something else there.
    pub other: &'t BTreeSet<String>,
    /// An expression as text.
    pub text: &'t dyn Fn(&Expr) -> String,
    /// What is known of two types, by where they are. Those that are being
    /// compared count as the same.
    pub known: BTreeMap<[*const TypeExpr; 2], Same>,
}

fn all_same(all: impl IntoIterator<Item = Same>) -> Same {
    all.into_iter().collect()
}

fn only(same: bool) -> Same {
    same.then_some(()).ok_or(None)
}

/// A type without the names that stand for it, such as `Small` for `0..3`. A
/// record or union keeps its name.
fn plain<'t>(mut ty: &'t TypeExpr, types: &'t Types) -> &'t TypeExpr {
    // At most once through each, if they go in a circle.
    for _ in 0..types.len() {
        if let TypeKind::Named(n) = &ty.kind {
            if let Some(TypeDef::Alias(of)) = types.get(&n.name) {
                ty = of;
            }
        }
    }
    ty
}

impl<'t> Both<'t> {
    /// Whether the type that both models declare as `name` is the same.
    pub fn declared(&mut self, name: &str) -> Same {
        self.named(name, name)
    }

    /// The same for what the models declare as `one` and `two`.
    fn named(&mut self, one: &str, two: &str) -> Same {
        // What a type with the same name uses says more than that name.
        let name = (one == two).then(|| one.to_owned());
        self.defined(one, two).map_err(|why| why.or(name))
    }

    fn defined(&mut self, one: &str, two: &str) -> Same {
        let (own, there) = (self.own, self.there);
        let two = match there.get(two) {
            Some(TypeDef::Alias(t)) => match (&plain(t, there).kind, own.get(one)) {
                // A record can have another name there.
                (TypeKind::Named(n), Some(TypeDef::Record(_) | TypeDef::Union(_))) => {
                    there.get(&n.name)
                }
                _ => there.get(two),
            },
            other => other,
        };
        match (own.get(one), two) {
            (Some(TypeDef::Alias(a)), Some(TypeDef::Alias(b))) => self.types(a, b),
            (Some(TypeDef::Record(a)), Some(TypeDef::Record(b))) => self.fields(a, b),
            (Some(TypeDef::Union(a)), Some(TypeDef::Union(b))) => {
                only(a.len() == b.len())?;
                let mut both = a.iter().zip(b);
                both.try_for_each(|(a, b)| {
                    only(a.name.name == b.name.name)?;
                    self.fields(&a.fields, &b.fields)
                })
            }
            _ => Err(None),
        }
    }

    fn fields(&mut self, a: &'t [Field], b: &'t [Field]) -> Same {
        only(a.len() == b.len())?;
        all_same(a.iter().zip(b).map(|(a, b)| {
            only(a.name.name == b.name.name)?;
            self.types(&a.ty, &b.ty)
        }))
    }

    fn exprs(&self, a: &Expr, b: &Expr) -> Same {
        only((self.text)(a) == (self.text)(b))?;
        let mut names = steady::names(a).into_iter();
        match names.find(|name| self.other.contains(name)) {
            Some(name) => Err(Some(name)),
            None => Ok(()),
        }
    }

    fn types(&mut self, a: &'t TypeExpr, b: &'t TypeExpr) -> Same {
        let key = [std::ptr::from_ref(a), std::ptr::from_ref(b)];
        if let Some(same) = self.known.get(&key) {
            return same.clone();
        }
        self.known.insert(key, Ok(()));
        let same = self.compare(a, b);
        self.known.insert(key, same.clone());
        same
    }

    fn compare(&mut self, a: &'t TypeExpr, b: &'t TypeExpr) -> Same {
        let (own, there) = (self.own, self.there);
        if let (TypeKind::Named(a), TypeKind::Named(b)) = (&a.kind, &b.kind) {
            let alias = matches!(own.get(&a.name), Some(TypeDef::Alias(_)));
            let other = matches!(there.get(&b.name), Some(TypeDef::Alias(_)));
            if alias && (other || a.name == b.name) {
                return self.named(&a.name, &b.name);
            }
        }
        let (a, b) = (plain(a, own), plain(b, there));
        match (&a.kind, &b.kind) {
            (TypeKind::Named(n), _) => self.same_name(&n.name, a, b),
            (TypeKind::Range { lo: a, hi: c }, TypeKind::Range { lo: b, hi: d }) => {
                self.exprs(a, b)?;
                self.exprs(c, d)
            }
            (TypeKind::Tuple(a), TypeKind::Tuple(b)) => {
                only(a.len() == b.len())?;
                all_same(a.iter().zip(b).map(|(a, b)| self.types(a, b)))
            }
            (TypeKind::Set(a), TypeKind::Set(b))
            | (TypeKind::Optional(a), TypeKind::Optional(b)) => self.types(a, b),
            (TypeKind::List { elem: a, max: m }, TypeKind::List { elem: b, max: n }) => {
                self.types(a, b)?;
                self.exprs(m, n)
            }
            (TypeKind::Map { key: a, value: c }, TypeKind::Map { key: b, value: d }) => {
                self.types(a, b)?;
                self.types(c, d)
            }
            _ => Err(None),
        }
    }

    /// Whether `b` is what the detailed model has for the actor, constant,
    /// record or union `name`.
    fn same_name(&mut self, name: &str, a: &TypeExpr, b: &TypeExpr) -> Same {
        let is = |n: &str| matches!(&b.kind, TypeKind::Named(b) if b.name == n);
        if let Some(there) = self.actors.get(name) {
            return only(is(there));
        }
        if self.other.contains(name) {
            return Err(Some(name.to_owned()));
        }
        // What the rules call `name` is this there.
        let there = plain(a, self.there);
        let same = match &there.kind {
            TypeKind::Named(n) => is(&n.name),
            // A constant there can be a type here.
            _ => there == b,
        };
        only(same)?;
        match self.own.contains_key(name) {
            true => self.named(name, name),
            false => Ok(()),
        }
    }
}
