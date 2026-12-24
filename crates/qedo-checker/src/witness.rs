//! Whether an example of the prover (`qedo induct`) is real.
//!
//! The prover follows formulas that can allow more than the checker does. What
//! it finds is shown as a mistake of the model only if the checker agrees.

use crate::compile::compile_at;
use crate::explore::{assumed, combinations, holds, initial_values};
use crate::ir::{Check, Init, Instance, Model, Property, SlotInfo, SlotInit, E, K};
use crate::ty::Ty;
use crate::value::{Names, Sym, Value};
use crate::visit::walk;
use qedo_core::Span;
use qedo_induct::{Example, Held, Named, Part, Value as Found};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The most work for an example that does not show everything: the starts that
/// are tried, times the parts of the state and the checks of the rule.
const MOST_WORK: usize = 2_000_000;

/// The longest time for the same. One check can take long.
const LONGEST: Duration = Duration::from_secs(2);

/// The longest time for other starts than the first one, for all examples of a
/// model together. Nothing more is listed after it either.
const LONGEST_FOR_ALL: Duration = Duration::from_secs(10);

/// No more lists of values for one size once they have this many values
/// together, with those inside of others and without shared lists.
const MOST_VALUES: usize = 1 << 22;

/// The same for the values of one type, before they are listed.
const MOST_LISTED: usize = 1 << 26;

/// No list of values for a type with a larger value than this. Making a map or
/// a list takes time that grows with the square of its size.
const LARGEST: usize = 1 << 15;

/// The starts of a model, to compare examples with.
pub struct Starts<'a> {
    src: &'a str,
    ast: &'a qedo_core::ast::Model,
    /// The last size that was asked for. The examples come size by size.
    last: Option<(BTreeMap<String, i64>, Option<Size>)>,
    /// The time that is left to list values, and for other starts than the first
    /// one that fits.
    left: Duration,
}

/// A model of one size.
struct Size {
    m: Model,
    /// The values that parts of the state can start with, as far as they were
    /// needed.
    lists: Vec<Option<Rc<Vec<Value>>>>,
    /// How many values were listed, with those inside of others.
    total: usize,
}

impl<'a> Starts<'a> {
    pub fn new(src: &'a str, ast: &'a qedo_core::ast::Model) -> Starts<'a> {
        Starts {
            src,
            ast,
            last: None,
            left: LONGEST_FOR_ALL,
        }
    }

    /// Whether the model can start in the state of an example, and `rule` is
    /// not true there or has an error. If the example does not show all of the
    /// state, one of the starts that fit must do that. The first is always
    /// tried, unless the values are too many to list or no time is left for
    /// that. Others are tried as [`MOST_WORK`] and the time allow.
    pub fn break_rule<'r>(&mut self, rule: impl Into<Named<'r>>, example: &Example) -> bool {
        let rule = rule.into();
        let begun = Instant::now();
        let end = begun + self.left;
        if self.last.as_ref().is_none_or(|(n, _)| *n != example.sizes) {
            let sized = Size::new(self.src, self.ast, &example.sizes);
            self.last = Some((example.sizes.clone(), sized));
        }
        let sized = self.last.as_mut().and_then(|(_, sized)| sized.as_mut());
        let breaks = sized.is_some_and(|sized| sized.breaks(rule, &example.before, end));
        self.left = self.left.saturating_sub(begun.elapsed());
        breaks
    }
}

fn time_left(end: Instant) -> bool {
    end.checked_duration_since(Instant::now()).is_some()
}

impl Size {
    /// Nothing for a size that the checker refuses.
    fn new(src: &str, ast: &qedo_core::ast::Model, n: &BTreeMap<String, i64>) -> Option<Size> {
        let m = compile_at(src, ast, n).ok()?;
        let lists = vec![None; m.slots.len()];
        let total = 0;
        Some(Size { m, lists, total })
    }

    fn breaks(&mut self, rule: Named, found: &[Held], end: Instant) -> bool {
        let parts = found
            .iter()
            .filter_map(|held| Some((name(&self.m, held)?, &held.value)));
        let parts: HashMap<_, _> = parts.collect();
        let slots = 0..self.m.slots.len();
        let fitting =
            slots.map(|k| self.fitting(k, parts.get(&self.m.slots[k].name).copied(), end));
        let Some(fitting) = fitting.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let m = &self.m;
        let checks = checks(m, rule);
        let (one, all) = tries(&fitting, checks.len());
        let one = one_changed(&fitting).take(one);
        let starts = in_turn(one, some_of_all(&fitting, all));
        let end = end.min(Instant::now() + LONGEST);
        let mut in_time = (0..)
            .zip(starts)
            .take_while(|(tried, _)| *tried == 0 || time_left(end));
        in_time
            .any(|(_, state)| matches!(assumed(m, &state), Ok(true)) && broken(m, &checks, &state))
    }

    /// The values of a part of the state that fit an example. `None` if there
    /// is an error, they are too many to list or it is too late for that.
    fn fitting(
        &mut self,
        slot: usize,
        found: Option<&Found>,
        end: Instant,
    ) -> Option<Rc<Vec<Value>>> {
        let (m, info) = (&self.m, &self.m.slots[slot]);
        let shown = found.and_then(|found| known(m, &info.ty, found));
        let only = |fits: bool, value| Some(Rc::new(Vec::from_iter(fits.then_some(value))));
        // Most types have too many values to list them.
        let any = matches!(info.init, SlotInit::Var(Init::Any, _));
        if let (Some(value), true) = (&shown, any) {
            let fits = info.ty.check(value, m.settings.int_bound).is_ok();
            return only(fits, value.clone());
        }
        let values = self.list(slot, end)?;
        if let Some(value) = shown {
            return only(values.contains(&value), value);
        }
        match found {
            None | Some(Found::Formula(_)) => Some(values),
            Some(found) => {
                let fits = values.iter().filter(|value| is(&self.m, found, value));
                Some(Rc::new(fits.cloned().collect()))
            }
        }
    }

    /// The values that a part of the state can start with. Parts with the same
    /// values share them.
    fn list(&mut self, slot: usize, end: Instant) -> Option<Rc<Vec<Value>>> {
        if let Some(values) = &self.lists[slot] {
            return Some(values.clone());
        }
        let slots = &self.m.slots;
        let of = start(&slots[slot]);
        let mut others = self.lists.iter().zip(slots);
        let shared = others.find_map(|(values, other)| {
            let values = values.as_ref()?;
            (of.is_some() && start(other) == of).then(|| values.clone())
        });
        // Only `any` can take long.
        let many = matches!(
            slots[slot].init,
            SlotInit::Var(Init::Any | Init::AnyOf(_), _)
        );
        let any = matches!(slots[slot].init, SlotInit::Var(Init::Any, _));
        let huge = || any && !listable(&slots[slot].ty);
        let enough =
            || MOST_VALUES.checked_sub(self.total).is_none() || Instant::now() >= end || huge();
        let values = match shared {
            Some(values) => values,
            None if many && enough() => return None,
            None => {
                let values = initial_values(&self.m, &slots[slot]).ok()?;
                self.total += values.iter().map(size).sum::<usize>();
                Rc::new(values)
            }
        };
        self.lists[slot] = Some(values.clone());
        Some(values)
    }
}

/// Whether the values of a type fit into memory and do not take long to list.
fn listable(ty: &Ty) -> bool {
    let (Ok(count), Ok(largest)) = (ty.count(), ty.largest()) else {
        return false;
    };
    largest <= LARGEST && count.saturating_mul(largest) <= MOST_LISTED
}

/// How many values there are in this one, with itself.
pub(crate) fn size(value: &Value) -> usize {
    let all = |values: &[Value]| values.iter().map(size).sum::<usize>();
    1 + match value {
        Value::Variant(_, values) => all(values),
        Value::Record(fields) => fields.iter().map(|(_, value)| size(value)).sum(),
        Value::Tuple(values) => all(values),
        Value::Set(values) => values.iter().map(size).sum(),
        Value::List(values) => all(values),
        Value::Map(entries) => entries.iter().map(|(k, v)| size(k) + size(v)).sum(),
        _ => 0,
    }
}

/// What the values of a part depend on: its type and, for `any of`, the
/// variable.
type Start<'m> = (&'m Ty, Option<(u32, Span)>);

/// Parts for which this is the same have the same values at the start. Nothing
/// for a part that has few values or depends on the copy.
fn start(slot: &SlotInfo) -> Option<Start<'_>> {
    match &slot.init {
        SlotInit::Var(Init::Any, _) => Some((&slot.ty, None)),
        SlotInit::Var(Init::AnyOf(e), Some((actor, _))) => {
            let mut own = false;
            walk(e, &mut |e| {
                own |= matches!(e.k, K::Own { .. } | K::Me | K::Call(..));
            });
            (!own).then_some((&slot.ty, Some((*actor, e.span))))
        }
        _ => None,
    }
}

/// The first state of [`combinations`], and those that differ from it in one
/// part. The parts take turns, so that one with many values does not keep the
/// others waiting.
fn one_changed(choices: &[Rc<Vec<Value>>]) -> impl Iterator<Item = Vec<Value>> + '_ {
    let first: Option<Vec<_>> = choices.iter().map(|c| c.first().cloned()).collect();
    let longest = choices.iter().map(|c| c.len()).max().unwrap_or(0);
    let turns = (1..longest).flat_map(move |j| {
        let parts = choices.iter().enumerate();
        parts.filter_map(move |(k, c)| Some((k, c.get(j)?.clone())))
    });
    first.into_iter().flat_map(move |first| {
        let changed = turns.clone().map({
            let first = first.clone();
            move |(k, value)| {
                let mut state = first.clone();
                state[k] = value;
                state
            }
        });
        std::iter::once(first).chain(changed)
    })
}

/// An item of each in turn, so that one that takes long does not keep the other
/// waiting. The first comes first.
fn in_turn<T>(
    mut a: impl Iterator<Item = T>,
    mut b: impl Iterator<Item = T>,
) -> impl Iterator<Item = T> {
    let mut first = false;
    std::iter::from_fn(move || {
        first = !first;
        match first {
            true => a.next().or_else(|| b.next()),
            false => b.next().or_else(|| a.next()),
        }
    })
}

/// All states with these values, or this many from all over them if there are
/// more. In order, a part with many values would keep the ones before it at
/// their first few.
fn some_of_all(
    choices: &[Rc<Vec<Value>>],
    most: usize,
) -> Box<dyn Iterator<Item = Vec<Value>> + '_> {
    let mut lens = choices.iter().map(|values| values.len());
    let total = lens.try_fold(1usize, |total, len| total.checked_mul(len));
    if total.is_some_and(|total| total <= most) || choices.iter().any(|c| c.is_empty()) {
        return Box::new(combinations(choices));
    }
    // Those where all parts have their first value, their second one, and so on:
    // a rule about some copy can be broken only if no copy has a certain value.
    let longest = choices.iter().map(|values| values.len()).max().unwrap_or(0);
    let same = (0..longest).map(move |j| {
        let values = choices
            .iter()
            .map(|values| values[j % values.len()].clone());
        values.collect::<Vec<_>>()
    });
    let mut chosen = 0u64;
    let any = (0..).map(move |_| {
        let values = choices.iter().map(|values| {
            chosen = next_of_any(chosen);
            values[(chosen >> 32) as usize % values.len()].clone()
        });
        values.collect()
    });
    Box::new(in_turn(same, any).take(most))
}

/// A number that looks like any other, but is always the same after `n`.
fn next_of_any(n: u64) -> u64 {
    n.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

/// How many starts to try with one changed part, and how many of all.
fn tries(choices: &[Rc<Vec<Value>>], checks: usize) -> (usize, usize) {
    let most = MOST_WORK / (choices.len() + checks).max(1);
    match choices.iter().filter(|values| values.len() > 1).count() {
        // With one hidden part, both orders are the same.
        0 | 1 => (most.max(1), 0),
        _ => ((most / 2).max(1), most / 2),
    }
}

/// What has to be true at the start for a rule, with the size of its frame.
fn checks<'m>(m: &'m Model, rule: Named) -> Vec<(&'m E, usize)> {
    let named = m.properties.iter().filter(|p| p.name == rule.name);
    let mut rules: Vec<_> = named.collect();
    // A rule from another model can have its formula elsewhere.
    let here = |p: &&Property| rule.span.is_some_and(|span| p.span.to(span) == p.span);
    if rules.iter().any(here) {
        rules.retain(here);
    }
    let at_start = |one: &'m Instance| match &one.check {
        Check::Invariant(e) | Check::Start(e) => Some((e, one.frame)),
        _ => None,
    };
    rules
        .into_iter()
        .flat_map(|p| &p.instances)
        .filter_map(at_start)
        .collect()
}

/// Whether a rule is not true or has an error in a state at the start.
fn broken(m: &Model, checks: &[(&E, usize)], state: &[Value]) -> bool {
    let held = |&(e, frame): &(&E, usize)| holds(m, e, frame, state, state, &[], false);
    !checks.iter().all(|check| matches!(held(check), Ok(true)))
}

/// The name that the checker has for a part of the state, if it has one.
fn name(m: &Model, held: &Held) -> Option<String> {
    let mut copies = (0..)
        .zip(&m.actors)
        .flat_map(|(a, actor)| (0..actor.copies).map(move |copy| (a, copy)));
    let copy = match &held.copy {
        // All of the copies together, which are too many to show.
        Some(found) if found.has_formula() => return None,
        Some(found) => {
            let (a, copy) = copies.find(|(a, copy)| is(m, found, &Value::Actor(*a, *copy)))?;
            Some(m.actor_copy(a, copy))
        }
        None => None,
    };
    Some(match (&held.part, copy) {
        (Part::Variable(name) | Part::Messages(name), None) => name.clone(),
        (Part::Variable(name), Some(copy)) => format!("{copy}.{name}"),
        (Part::Messages(name), Some(copy)) => format!("{name}[{copy}]"),
        (Part::Crashed, copy) => format!("{} crashed", copy?),
        // The checker has a number for it, not the label.
        (Part::Position, copy) => format!("{} position", copy?),
    })
}

/// The value of a type that an example shows, or nothing if a part of it is
/// hidden or it is not of the type. It can still be outside of a range.
fn known(m: &Model, ty: &Ty, found: &Found) -> Option<Value> {
    let each = |types: &[Ty], items: &[Found]| -> Option<Vec<Value>> {
        let items = types.iter().zip(items).map(|(ty, item)| known(m, ty, item));
        items.collect()
    };
    let all = |ty: &Ty, items: &[Found]| -> Option<Vec<Value>> {
        items.iter().map(|item| known(m, ty, item)).collect()
    };
    Some(match (ty, found) {
        (Ty::Optional(_), Found::None) => Value::None,
        (Ty::Optional(ty), found) => known(m, ty, found)?,
        (Ty::Bool, Found::Bool(held)) => Value::Bool(*held),
        (Ty::Int | Ty::Range(..), Found::Int(n)) => Value::Int(i64::try_from(*n).ok()?),
        (Ty::OneOf(_) | Ty::Actor { .. }, found) if !found.has_formula() => {
            let mut values = ty.values().ok()?.into_iter();
            values.find(|value| is(m, found, value))?
        }
        (Ty::Tuple(types), Found::Tuple(items)) => Value::tuple(each(types, items)?),
        (Ty::Union(variants), Found::Fields(Some(name), fields)) => {
            let mut variants = variants.iter();
            let (sym, types) = variants.find(|(sym, _)| m.syms.name(*sym) == name)?;
            let values = types
                .iter()
                .zip(fields)
                .map(|((_, ty), (_, found))| known(m, ty, found));
            match types.is_empty() {
                true => Value::Sym(*sym),
                false => Value::Variant(*sym, Arc::new(values.collect::<Option<_>>()?)),
            }
        }
        (Ty::Record(types), Found::Fields(None, fields)) => {
            let value = |(sym, ty): &(Sym, Ty)| {
                let mut fields = fields.iter();
                let (_, found) = fields.find(|(name, _)| m.syms.name(*sym) == name)?;
                Some((*sym, known(m, ty, found)?))
            };
            Value::Record(Arc::new(types.iter().map(value).collect::<Option<_>>()?))
        }
        (Ty::Set(ty), Found::Set(items)) => Value::set(all(ty, items)?),
        (Ty::List(ty, _), Found::List(items, len)) if items.len() == *len => {
            Value::list(all(ty, items)?)
        }
        (Ty::Map(keys, ty), Found::Map(entries, others)) => {
            let mut values: BTreeMap<Value, Value> = BTreeMap::new();
            if let Some(others) = others {
                let others = known(m, ty, others)?;
                let keys = keys.values().ok()?.into_iter();
                values.extend(keys.map(|key| (key, others.clone())));
            }
            for (key, found) in entries {
                values.insert(known(m, keys, key)?, known(m, ty, found)?);
            }
            Value::map(values)
        }
        _ => return None,
    })
}

/// Whether what an example shows of a value is true of this one.
fn is(m: &Model, found: &Found, value: &Value) -> bool {
    let each = |found: &[Found], values: &[Value]| {
        let mut pairs = found.iter().zip(values);
        pairs.all(|(found, value)| is(m, found, value))
    };
    match (found, value) {
        (Found::Formula(_), _) | (Found::None, Value::None) => true,
        (Found::Bool(found), Value::Bool(held)) => found == held,
        (Found::Int(found), Value::Int(n)) => *found == i128::from(*n),
        (Found::Name(name), Value::Sym(sym)) => m.syms.name(*sym) == name,
        (Found::Actor(name, key), Value::Actor(a, copy)) => {
            let actor = &m.actors[*a as usize];
            let same = match (key, &actor.keys) {
                (None, _) => true,
                (Some(key), Some(keys)) => is(m, key, &keys[*copy as usize]),
                (Some(key), None) => is(m, key, &Value::Int(i64::from(*copy) + 1)),
            };
            same && actor.name == *name
        }
        (Found::Tuple(found), Value::Tuple(items)) => each(found, items),
        (Found::Fields(Some(name), fields), Value::Sym(sym)) => {
            fields.is_empty() && m.syms.name(*sym) == name
        }
        (Found::Fields(Some(name), fields), Value::Variant(sym, values)) => {
            let mut pairs = fields.iter().zip(values.iter());
            m.syms.name(*sym) == name && pairs.all(|((_, found), value)| is(m, found, value))
        }
        (Found::Fields(None, fields), Value::Record(values)) => {
            values.iter().all(|(sym, value)| {
                let mut fields = fields.iter();
                fields.any(|(name, found)| m.syms.name(*sym) == name && is(m, found, value))
            })
        }
        (Found::Set(found), Value::Set(items)) => {
            let one = |item| found.iter().any(|found| is(m, found, item));
            found.len() == items.len() && items.iter().all(one)
        }
        (Found::Map(entries, others), Value::Map(map)) => {
            let entry = |(key, value)| {
                let entry = entries.iter().find(|(found, _)| is(m, found, key));
                let found = entry.map(|(_, found)| found).or(others.as_deref());
                found.is_some_and(|found| is(m, found, value))
            };
            map.iter().all(entry)
        }
        // The last items of a long list are not known.
        (Found::List(found, len), Value::List(items)) => *len == items.len() && each(found, items),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MODEL: &str = "type Color = red | green
type Msg = Hi(n: 0..2, who: Color) | Bye
type R = {b: 0..1, a: 0..1}
actor Keyed in {red, green}
actor Alone
actor P count 2
var yes: bool = true
var n: -3..3 = -2
var no: Color or none = none
var there: 0..2 or none = 1
var c: Color = red
var key: Keyed = Keyed[green]
var alone: Alone = Alone
var p: P = P[2]
var t: (0..1, Color) = (1, green)
var bye: Msg = Bye
var hi: Msg = Hi(n: 2, who: red)
var r: R = R {b: 1, a: 0}
var s: set of 0..2 = {0, 2}
var m: map Color to 0..1 = {red: 0, green: 1}
var l: list of 0..2 max 3 = [2, 0]
";

    fn compiled(src: &str) -> Model {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        compile_at(src, &parsed.model, &BTreeMap::new()).expect("a model")
    }

    fn name(name: &str) -> Found {
        Found::Name(name.into())
    }

    fn copy(actor: &str, key: Option<Found>) -> Found {
        Found::Actor(actor.into(), key.map(Box::new))
    }

    #[test]
    fn each_kind_of_value() {
        let m = compiled(MODEL);
        let int = Found::Int;
        let hi = |n, who| {
            let fields = vec![("n".into(), int(n)), ("who".into(), name(who))];
            Found::Fields(Some("Hi".into()), fields)
        };
        let bye = |name: &str| Found::Fields(Some(name.into()), vec![]);
        let record = |a, b| Found::Fields(None, vec![("a".into(), int(a)), ("b".into(), int(b))]);
        let set = |items: &[i128]| Found::Set(items.iter().copied().map(int).collect());
        let map = |entries: &[(&str, i128)], others: Option<i128>| {
            let entries = entries.iter().map(|(key, n)| (name(key), int(*n)));
            Found::Map(entries.collect(), others.map(|n| Box::new(int(n))))
        };
        let list = |items: &[i128], len| Found::List(items.iter().copied().map(int).collect(), len);
        let formula = || Found::Formula("f".into());
        for (slot, same, other) in [
            (
                "yes",
                vec![Found::Bool(true)],
                vec![Found::Bool(false), int(1)],
            ),
            ("n", vec![int(-2), formula()], vec![int(2)]),
            ("no", vec![Found::None], vec![name("red")]),
            ("there", vec![int(1)], vec![int(2), Found::None]),
            ("c", vec![name("red")], vec![name("green"), Found::None]),
            (
                "key",
                vec![copy("Keyed", Some(name("green")))],
                vec![copy("Keyed", Some(name("red"))), copy("Alone", None)],
            ),
            ("alone", vec![copy("Alone", None)], vec![copy("P", None)]),
            (
                "p",
                vec![copy("P", Some(int(2)))],
                vec![copy("P", Some(int(1)))],
            ),
            (
                "t",
                vec![Found::Tuple(vec![int(1), name("green")])],
                vec![Found::Tuple(vec![int(1), name("red")])],
            ),
            ("bye", vec![bye("Bye")], vec![bye("Hi"), hi(2, "red")]),
            (
                "hi",
                vec![hi(2, "red")],
                vec![hi(1, "red"), hi(2, "green"), bye("Bye")],
            ),
            ("r", vec![record(0, 1)], vec![record(0, 0), record(1, 1)]),
            (
                "s",
                vec![set(&[2, 0])],
                vec![set(&[2]), set(&[0, 1, 2]), set(&[0, 1])],
            ),
            (
                "m",
                vec![
                    map(&[("green", 1), ("red", 0)], None),
                    map(&[("green", 1)], Some(0)),
                ],
                vec![
                    map(&[("green", 1)], None),
                    map(&[("green", 1)], Some(1)),
                    map(&[("green", 0), ("red", 0)], None),
                ],
            ),
            (
                "l",
                vec![list(&[2, 0], 2), list(&[2], 2)],
                vec![list(&[2, 0], 3), list(&[0, 2], 2), list(&[2], 1)],
            ),
        ] {
            let slot = m.slots.iter().find(|s| s.name == slot).unwrap();
            let value = &initial_values(&m, slot).unwrap()[0];
            let known = |found: &Found| known(&m, &slot.ty, found);
            for found in same {
                assert!(is(&m, &found, value), "{}: {found}", slot.name);
                let hidden = matches!(&found, Found::List(items, len) if items.len() < *len);
                let shown = (!hidden && !found.has_formula()).then_some(value);
                assert_eq!(known(&found).as_ref(), shown, "{}: {found}", slot.name);
            }
            for found in other {
                assert!(!is(&m, &found, value), "{}: {found}", slot.name);
                assert_ne!(
                    known(&found).as_ref(),
                    Some(value),
                    "{}: {found}",
                    slot.name
                );
            }
        }
    }

    #[test]
    fn only_states_that_the_model_starts_in() {
        let src = "const N = 1\nvar x: 0..3 = any\nvar y: 0..3 = 1\nassume x != 3 and 2 / x > 0\n\
                   expect \"small\": always x < N\nexpect \"big\": always 2 / (x - 1) > N\n\
                   expect \"seen\": possible x == 9\ncheck:\n    N in 1..2\n";
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let breaks = |rule: &str, n: i64, x: i128, y: i128| {
            let held = |name: &str, value| Held {
                part: Part::Variable(name.into()),
                copy: None,
                value: Found::Int(value),
            };
            let example = Example {
                sizes: [("N".to_owned(), n)].into(),
                before: vec![held("x", x), held("y", y)],
                step: None,
                error: None,
            };
            Starts::new(src, &parsed.model).break_rule(rule, &example)
        };
        assert!(breaks("small", 1, 1, 1));
        assert!(!breaks("small", 5, 1, 1));
        // Another value at the start, one outside of the type, and two that
        // `assume` excludes or fails for.
        assert!(!breaks("small", 1, 1, 2));
        assert!(!breaks("small", 1, 4, 1));
        assert!(!breaks("small", 1, 3, 1));
        assert!(!breaks("small", 1, 0, 1));
        // A runtime error in the rule.
        assert!(breaks("big", 1, 1, 1));
        assert!(!breaks("big", 1, 2, 1));
        assert!(breaks("big", 2, 2, 1));
        assert!(!breaks("seen", 1, 1, 1));
    }

    #[test]
    fn rules_with_the_same_name() {
        let src = "var x: 0..5 = any\nexpect \"r\": always x < 2\nexpect \"r\": always x < 4\n";
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut starts = Starts::new(src, &parsed.model);
        let mut breaks = |at: &str, x: i128| {
            let start = src.find(at).expect("a formula");
            let span = Some(Span::new(start, start + at.len()));
            let example = Example {
                sizes: BTreeMap::new(),
                before: vec![Held {
                    part: Part::Variable("x".into()),
                    copy: None,
                    value: Found::Int(x),
                }],
                step: None,
                error: None,
            };
            starts.break_rule(Named { name: "r", span }, &example)
        };
        assert!(breaks("always x < 2", 3));
        assert!(!breaks("always x < 4", 3));
        assert!(breaks("always x < 4", 4));
        // Neither is there.
        assert!(breaks("var x", 3));
    }

    #[test]
    fn examples_that_do_not_show_everything() {
        let src = "type R = {n: 0..1}\nactor P count 70:\n    var n: 0..1 = any\n\
                   actor Q count 2:\n    var k: 0..1 = 1 if me == Q[2] else 0\n\
                   var v: set of R = any\nvar x: 0..200000 = any\n\
                   expect \"empty\": always v == {}\nexpect \"small\": always len(v) < 3\n\
                   expect \"zeros\": always (all p in P: p.n == 0)\n\
                   expect \"empty zeros\": always v == {} or P[70].n == 0\n\
                   expect \"far\": always x < 100000\nexpect \"at one\": always x != 150000\n\
                   expect \"own\": always Q[2].k == 0\n";
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let mut starts = Starts::new(src, &parsed.model);
        let mut breaks = |rule: &str, x: Option<i128>| {
            let formula = || Found::Formula("f".into());
            let held = |name: &str, copy, value| Held {
                part: Part::Variable(name.into()),
                copy,
                value,
            };
            let example = Example {
                sizes: BTreeMap::new(),
                before: vec![
                    held("n", Some(copy("P", Some(formula()))), formula()),
                    held("v", None, formula()),
                    held("x", None, x.map_or_else(formula, Found::Int)),
                ],
                step: None,
                error: None,
            };
            starts.break_rule(rule, &example)
        };
        assert!(breaks("empty", Some(0)));
        assert!(!breaks("small", Some(0)));
        assert!(breaks("own", Some(0)));
        assert!(breaks("far", Some(100_000)));
        assert!(!breaks("far", Some(99_999)));
        // Neither is among the first of too many starts, but half of all and a
        // quarter of all are such a start.
        assert!(breaks("far", None));
        assert!(breaks("empty zeros", Some(0)));
        // Too many starts to try them all.
        assert!(!breaks("at one", None));
        assert!(breaks("at one", Some(150_000)));
        assert!(breaks("zeros", Some(0)));
    }

    #[test]
    fn items_in_turn() {
        let all = |a: &[i32], b: &[i32]| -> Vec<_> {
            in_turn(a.iter().copied(), b.iter().copied()).collect()
        };
        assert_eq!(all(&[1, 2], &[3, 4, 5]), [1, 3, 2, 4, 5]);
        assert_eq!(all(&[1, 2, 6], &[3]), [1, 3, 2, 6]);
    }

    #[test]
    fn some_or_all_of_the_starts() {
        let values = |n: i64| Rc::new((0..n).map(Value::Int).collect::<Vec<_>>());
        let of = |choices: &[Rc<Vec<Value>>], most| {
            let states = some_of_all(choices, most).collect::<Vec<_>>();
            let different: BTreeSet<_> = states.iter().cloned().collect();
            (states.len(), different.len())
        };
        let choices = [values(3), values(4)];
        assert_eq!(of(&choices, 12), (12, 12));
        assert_eq!(of(&choices, 11).0, 11);
        assert!(of(&choices, 11).1 > 5);
        // More than there are numbers.
        let mut many = vec![values(1 << 16); 9];
        assert_eq!(of(&many, 100), (100, 100));
        let first = some_of_all(&many, 100).map(|state| state[0].clone());
        assert!(first.collect::<BTreeSet<_>>().len() > 90);
        // No part has its first value, and the parts do not all have as many.
        let mut copies = vec![values(6); 50];
        copies.push(values(2));
        let second = |state: &Vec<Value>| state.iter().all(|value| *value == Value::Int(1));
        assert!(some_of_all(&copies, 100).any(|state| second(&state)));
        many.push(values(0));
        assert_eq!(of(&many, 100), (0, 0));
    }

    #[test]
    fn values_with_a_hidden_part() {
        let m = compiled(MODEL);
        let formula = || Found::Formula("f".into());
        let ty = |name: &str| &m.slots.iter().find(|s| s.name == name).unwrap().ty;
        let hidden = Found::Map(
            vec![(name("red"), Found::Int(0))],
            Some(Box::new(formula())),
        );
        for (slot, found) in [
            ("t", Found::Tuple(vec![Found::Int(1), formula()])),
            (
                "r",
                Found::Fields(
                    None,
                    vec![("a".into(), Found::Int(0)), ("b".into(), formula())],
                ),
            ),
            (
                "hi",
                Found::Fields(Some("Hi".into()), vec![("n".into(), formula())]),
            ),
            ("s", Found::Set(vec![formula()])),
            ("m", hidden),
            ("p", copy("P", Some(formula()))),
            ("n", Found::Int(i128::MAX)),
        ] {
            assert_eq!(known(&m, ty(slot), &found), None, "{slot}");
        }
    }

    #[test]
    fn one_start_is_always_tried() {
        let src = "var x: 0..3 = 1\nexpect \"r\": for each i, j in 1..1000: always i * j != x\n";
        let parsed = qedo_core::parse(src);
        let example = Example {
            sizes: BTreeMap::new(),
            before: vec![],
            step: None,
            error: None,
        };
        let mut starts = Starts::new(src, &parsed.model);
        assert!(starts.break_rule("r", &example));
        assert!(starts.left < LONGEST_FOR_ALL);
        // Without time, only the first one.
        starts.left = Duration::ZERO;
        assert!(starts.break_rule("r", &example));
        let src = "var x: 0..3 = any\nexpect \"r\": always x < 3\nexpect \"q\": always x > 0\n";
        let parsed = qedo_core::parse(src);
        let mut starts = Starts::new(src, &parsed.model);
        assert!(starts.break_rule("r", &example));
        starts.left = Duration::ZERO;
        assert!(!starts.break_rule("r", &example));
        assert!(starts.break_rule("q", &example));
    }

    #[test]
    fn each_size_has_its_own_starts() {
        let src = "const N = 1\nvar x: 0..N = any\nexpect \"r\": always x < 2\ncheck:\n    \
                   N in 1..3\n";
        let parsed = qedo_core::parse(src);
        let mut starts = Starts::new(src, &parsed.model);
        let mut breaks = |n: i64| {
            let example = Example {
                sizes: BTreeMap::from([("N".into(), n)]),
                before: vec![],
                step: None,
                error: None,
            };
            starts.break_rule("r", &example)
        };
        assert_eq!([1, 2, 2, 1].map(&mut breaks), [false, true, true, false]);
    }

    #[test]
    fn how_many_starts_are_tried() {
        let part = |n: usize| Rc::new(vec![Value::None; n]);
        let tries = |parts: &[usize], checks| {
            let parts: Vec<_> = parts.iter().map(|n| part(*n)).collect();
            super::tries(&parts, checks)
        };
        assert_eq!(tries(&[1, 1, 1], 5), (MOST_WORK / 8, 0));
        assert_eq!(tries(&[1, 9], 2), (MOST_WORK / 4, 0));
        assert_eq!(tries(&[2, 9], 2), (MOST_WORK / 8, MOST_WORK / 8));
        assert_eq!(tries(&[], 0), (MOST_WORK, 0));
        assert_eq!(tries(&[1], MOST_WORK), (1, 0));
        assert_eq!(tries(&[2, 2], MOST_WORK), (1, 0));
    }

    #[test]
    fn hidden_values_take_turns() {
        let parts = |parts: &[&[i64]]| -> Vec<_> {
            let part = |part: &&[i64]| Rc::new(part.iter().map(|n| Value::Int(*n)).collect());
            parts.iter().map(part).collect()
        };
        let all = |choices: &[Rc<Vec<Value>>]| -> Vec<_> {
            let states = one_changed(choices).map(|state| parts_of(&state));
            states.collect()
        };
        fn parts_of(state: &[Value]) -> Vec<i64> {
            let n = |v: &Value| match v {
                Value::Int(n) => *n,
                _ => unreachable!(),
            };
            state.iter().map(n).collect()
        }
        let choices = parts(&[&[1, 2, 3], &[4], &[5, 6]]);
        let changed = [[1, 4, 5], [2, 4, 5], [1, 4, 6], [3, 4, 5]];
        assert_eq!(all(&choices), changed);
        assert!(all(&parts(&[&[1, 2], &[]])).is_empty());
        assert_eq!(all(&[]), [vec![0i64; 0]]);
    }

    #[test]
    fn values_that_are_too_large_to_list() {
        let src = "type Color = red | green\ntype Msg = Hi(n: 0..2, who: Color) | Bye\n\
                   type Tick = {n: 0..0}\ntype Pair = {a: 0..1, b: bool}\n\
                   var a: Msg = any\nvar b: Pair = any\nvar c: (0..1, Pair) = any\n\
                   var d: list of 0..1 max 3 = any\nvar e: map 0..2 to Pair = any\n\
                   var f: 0..5 = any\nvar g: Msg or none = any\nvar h: set of 0..3 = any\n\
                   var i: list of Tick max 20000 = any\nvar j: map 0..50000 to 0..0 = any\n\
                   var k: map 0..5000 to 0..0 = any\nvar l: list of Tick max 300 = any\n\
                   var m: map 1..15 to bool = any\n";
        let m = compiled(src);
        let ty = |name: &str| {
            let slot = m.slots.iter().find(|slot| slot.name == name);
            &slot.unwrap().ty
        };
        for name in ["a", "b", "c", "d", "e", "f", "g", "h", "k", "l", "m"] {
            let sizes = ty(name).values().unwrap();
            let largest = sizes.iter().map(size).max();
            assert_eq!(largest, ty(name).largest().ok(), "{name}");
            assert!(listable(ty(name)), "{name}");
        }
        assert!(!listable(ty("i")));
        assert!(!listable(ty("j")));
    }

    #[test]
    fn copies_share_their_values() {
        let src = "actor P count 3:\n    var a: 0..9 = any\n    var b: 0..9 = any of {1, 2}\n    \
                   var c: 0..9 = any of {me.id, 0}\nactor Q count 2:\n    var a: 0..8 = any\n    \
                   var b: 0..9 = any of {1, 2}\nvar x: 0..9 = any\nvar y: 0..9 = any of {1, 2}\n\
                   var z: 0..9 = 3\n";
        let size = |src: &str| {
            let parsed = qedo_core::parse(src);
            Size::new(src, &parsed.model, &BTreeMap::new()).expect("a model")
        };
        let later = Instant::now() + LONGEST_FOR_ALL;
        let mut some = size(src);
        let slots = 0..some.m.slots.len();
        let lists: Vec<_> = slots
            .map(|k| some.list(k, later).expect("few values"))
            .collect();
        for (list, info) in lists.iter().zip(&some.m.slots) {
            assert_eq!(
                **list,
                initial_values(&some.m, info).unwrap(),
                "{}",
                info.name
            );
        }
        let of = |name: &str| {
            let slot = some.m.slots.iter().position(|s| s.name == name);
            &lists[slot.expect("a part of the state")]
        };
        for (one, other, shared) in [
            ("P[1].a", "P[3].a", true),
            ("P[1].a", "x", true),
            ("P[1].a", "Q[1].a", false),
            ("P[1].b", "P[2].b", true),
            ("P[1].b", "Q[1].b", false),
            ("P[1].c", "P[2].c", false),
            ("x", "y", false),
        ] {
            assert_eq!(Rc::ptr_eq(of(one), of(other)), shared, "{one} {other}");
        }
        // Too many values to list, but not to know one that is shown.
        let types = (0..6).map(|n| format!("var v{n}: {n}..1000000 = any\n"));
        let mut many = size(&types.collect::<String>());
        let mut few = |found: Option<&Found>| {
            let parts = (0..6).map(|k| many.fitting(k, found, later).map(|values| values.len()));
            parts.collect::<Vec<_>>()
        };
        assert_eq!(
            few(Some(&Found::Int(2))),
            [Some(1), Some(1), Some(1), Some(0), Some(0), Some(0)]
        );
        let lists = few(None);
        assert_eq!((lists[4], lists[5]), (Some(999_997), None));
        // It is too late for a list, except one that is there.
        let mut late = size(src);
        let now = Instant::now();
        assert!(late.list(0, now).is_none());
        let known = late.m.slots.iter().position(|s| s.name == "z");
        assert!(late.list(known.expect("a variable"), now).is_some());
        assert!(late.list(0, later).is_some());
        assert!(late.list(0, now).is_some());
    }

    #[test]
    fn values_inside_of_values() {
        let m = compiled(MODEL);
        let of = |name: &str| {
            let slot = m.slots.iter().find(|s| s.name == name).unwrap();
            size(&initial_values(&m, slot).unwrap()[0])
        };
        let sizes = ["n", "bye", "hi", "r", "t", "s", "m", "l"].map(of);
        assert_eq!(sizes, [1, 1, 3, 3, 3, 3, 5, 3]);
    }

    #[test]
    fn copies_in_a_constant_set() {
        let start = "type C = r | g\nconst K = {r, g}\nactor W in K\nactor P count 2\n\
                     const All = W\nconst Ps = P\ntype A = Has(w: All) | No\n\
                     type R = {w: All}\nexpect \"r\": always false\n";
        let w = || copy("W", Some(name("r")));
        let p = || copy("P", Some(Found::Int(1)));
        let field = || vec![("w".into(), w())];
        let map = |others| Found::Map(vec![], Some(Box::new(others)));
        for (ty, value) in [
            ("All", w()),
            ("All or none", Found::None),
            ("(0..1, All)", Found::Tuple(vec![Found::Int(1), w()])),
            ("set of All", Found::Set(vec![w()])),
            ("list of All max 1", Found::List(vec![w()], 1)),
            ("map All to 0..1", map(Found::Int(0))),
            ("map 0..1 to All", map(w())),
            ("R", Found::Fields(None, field())),
            ("A", Found::Fields(Some("Has".into()), field())),
            ("Ps", p()),
            ("map 0..3 to Ps", map(p())),
        ] {
            let src = format!("{start}var v: {ty} = any\n");
            let parsed = qedo_core::parse(&src);
            assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
            let held = Held {
                part: Part::Variable("v".into()),
                copy: None,
                value,
            };
            let example = Example {
                sizes: BTreeMap::new(),
                before: vec![held],
                step: None,
                error: None,
            };
            let mut starts = Starts::new(&src, &parsed.model);
            assert!(starts.break_rule("r", &example), "{ty}");
        }
    }

    #[test]
    fn parts_of_a_state() {
        let src = "type Color = red | green\nactor K in {red, green}:\n    var n: 0..1 = 0\n\
                   actor P count 2 (may crash):\n    var n: 0..1 = 0\n    process:\n        n = 1\n\
                   channel net: 0..1 max 1\nchannel box per P: 0..1 max 1\nvar x: 0..1 = 0\n";
        let m = compiled(src);
        let variable = || Part::Variable("n".into());
        let messages = |name: &str| Part::Messages(name.into());
        let p = |n| Some(copy("P", Some(Found::Int(n))));
        for (part, copy, slot) in [
            (Part::Variable("x".into()), None, "x"),
            (messages("net"), None, "net"),
            (messages("box"), p(2), "box[P[2]]"),
            (variable(), p(1), "P[1].n"),
            (
                variable(),
                Some(copy("K", Some(name("green")))),
                "K[green].n",
            ),
            (Part::Crashed, p(2), "P[2] crashed"),
        ] {
            let value = Found::None;
            let found = super::name(&m, &Held { part, copy, value });
            assert_eq!(found.as_deref(), Some(slot));
            assert!(m.slots.iter().any(|s| s.name == slot), "{slot}");
        }
        // The checker has a number for this, and no third copy.
        let (copy, value) = (p(1), Found::None);
        let part = Part::Position;
        let found = super::name(&m, &Held { part, copy, value });
        assert!(m.slots.iter().all(|s| Some(&s.name) != found.as_ref()));
        let (copy, value) = (p(3), Found::None);
        let part = variable();
        assert_eq!(super::name(&m, &Held { part, copy, value }), None);
        let (copy, value) = (Some(Found::Formula("f".into())), Found::None);
        let part = variable();
        assert_eq!(super::name(&m, &Held { part, copy, value }), None);
    }
}
