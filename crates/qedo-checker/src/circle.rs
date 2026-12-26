//! Copies of actors that wait for each other in a circle.

use crate::ir::Model;
use crate::reads::{Part, Read};
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A copy of an actor: its actor and its number, from 0.
pub(crate) type Copy = (u32, u32);

/// The copy that has this slot of the state.
pub(crate) fn owner(m: &Model, slot: usize) -> Option<Copy> {
    m.actors.iter().enumerate().find_map(|(a, actor)| {
        let own = |&c: &u32| (actor.slot(c, 0)..actor.slot(c + 1, 0)).contains(&slot);
        Some((a as u32, (0..actor.copies).find(own)?))
    })
}

/// The one other copy that `me` waits for, if everything that its condition
/// read is about this copy. Values of its own, of nobody or of somebody else
/// can be what really is in the way.
///
/// A value can name the copy, as in `holder[2] = Phil[2]`. If it names nobody,
/// it is about whose variable it is, as in `Phil[2].ready = false`, or whose
/// place in a map, as in `locked[Phil[2]] = true`. There, the copy must have
/// set it, which `by` says. A variable of its own can name the copy too, but
/// only to say whom the rest is about.
pub(crate) fn about(
    m: &Model,
    me: Copy,
    values: &[(Read, Value)],
    by: impl Fn(usize, &[Part]) -> Option<Copy>,
) -> Option<Copy> {
    let mut all = BTreeSet::new();
    let mut rest = false;
    for (read, value) in values {
        rest |= matches!(read, Read::Slot(slot, _) if owner(m, *slot) != Some(me));
        let mut named = BTreeSet::new();
        copies(m, value, &mut named);
        if let (true, Read::Slot(slot, path)) = (named.is_empty(), read) {
            named.extend(owner(m, *slot));
            let owned = !named.is_empty();
            for part in path {
                if let Part::Index(key) = part {
                    copies(m, key, &mut named);
                }
            }
            if !owned {
                named.retain(|&copy| by(*slot, path) == Some(copy));
            }
        }
        if named.is_empty() {
            return None;
        }
        all.append(&mut named);
        if all.len() > 1 {
            return None;
        }
    }
    all.pop_first().filter(|&one| rest && one != me)
}

/// The copies that a value names.
fn copies(m: &Model, value: &Value, out: &mut BTreeSet<Copy>) {
    let mut all = |values: &[Value]| values.iter().for_each(|v| copies(m, v, out));
    match value {
        Value::Actor(a, c) => {
            out.insert((*a, *c));
        }
        // With `type Name = ana | ben` and `actor Person in Name`.
        Value::Sym(_) => {
            for (a, actor) in m.actors.iter().enumerate() {
                let keys = actor.keys.iter().flatten();
                let copy = (0..).zip(keys).find(|(_, key)| *key == value);
                out.extend(copy.map(|(c, _)| (a as u32, c)));
            }
        }
        Value::Variant(_, values) | Value::Tuple(values) | Value::List(values) => all(values),
        Value::Record(fields) => fields.iter().for_each(|(_, v)| copies(m, v, out)),
        Value::Set(values) => values.iter().for_each(|v| copies(m, v, out)),
        Value::Map(entries) => entries.iter().for_each(|(k, v)| {
            copies(m, k, out);
            copies(m, v, out);
        }),
        Value::Bool(_) | Value::Int(_) | Value::None => {}
    }
}

/// A circle, if each copy waits for this one other copy.
pub(crate) fn find(next: &BTreeMap<Copy, Copy>) -> Option<Vec<Copy>> {
    // The copies looked at so far, and where that began.
    let mut seen: BTreeMap<Copy, Copy> = BTreeMap::new();
    next.keys().find_map(|&start| {
        let mut at = start;
        while !seen.contains_key(&at) {
            seen.insert(at, start);
            at = *next.get(&at)?;
        }
        if seen[&at] != start {
            return None;
        }
        let mut circle = vec![at];
        while next[&at] != circle[0] {
            at = next[&at];
            circle.push(at);
        }
        let first = (0..circle.len()).min_by_key(|&i| circle[i])?;
        circle.rotate_left(first);
        Some(circle)
    })
}
