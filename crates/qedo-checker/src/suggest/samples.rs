//! States of a model at one size, and which conditions are true in them.

use super::conditions::{Condition, Conditions};
use super::reads::{reads, repeats};
use crate::compile::compile;
use crate::eval::{eval, Env};
use crate::exec::{some_successors, Only, Outcome};
use crate::explore::{assumed, combinations, holds, initial_values, Rng};
use crate::fxhash::FxBuild;
use crate::ir::{Delivery, Model, E};
use crate::ty::Ty;
use crate::value::Value;
use qedo_core::{Diagnostic, ParseResult};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Arc, RwLock};
use std::time::Instant;

/// Which conditions are true for some values of their names, one bit for each.
pub type Row = u128;

pub type State = Vec<Value>;

/// A model at one size, with a definition for each condition. A condition has the
/// same bit at every size.
pub struct Sized {
    pub m: Model,
    /// The conditions about a name that has no value at this size, or too many
    /// together with those before it.
    pub lacks: Row,
    /// How many ways there are to give values to the names.
    named: usize,
    /// The conditions with values for their names, by the parts of the state
    /// that they look at.
    groups: Vec<Group>,
    /// How many more bytes of answers to keep.
    room: AtomicIsize,
}

/// States, each once.
#[derive(Default)]
struct Found {
    all: Vec<State>,
    seen: HashSet<u64>,
}

impl Found {
    fn full(&self, most: usize) -> bool {
        self.all.len() >= most
    }

    /// Adds a state if it is new. Says no if there are `most` before that.
    fn add(&mut self, state: &State, most: usize) -> bool {
        let fits = !self.full(most);
        if fits && self.seen.insert(short(state)) {
            self.all.push(state.clone());
        }
        fits
    }
}

/// What to work out together, because it looks at the same parts of a state.
struct Group {
    reads: Vec<usize>,
    asks: Vec<Ask>,
    /// The answers for values of those parts that were seen before.
    known: RwLock<HashMap<(u64, u64), Arc<Answers>>>,
}

/// A condition with values for the names in it.
struct Ask {
    bit: usize,
    def: usize,
    values: Vec<Value>,
    /// The rows that it is a part of.
    rows: Vec<u32>,
}

/// The places of the questions that are true, and the conditions with an error.
struct Answers {
    held: Vec<u32>,
    wrong: Row,
}

/// The most ways to give values to the names.
const MOST_NAMED: usize = 1024;

/// With more initial states than this, only some are looked at.
const MOST_STARTS: usize = 1 << 17;

/// The most results of one action or process in a state. An action with large
/// numbers can have millions.
const MOST_NEXT: usize = 1 << 12;

/// About how many bytes of answers are kept for one size.
const MOST_ANSWERS: isize = 1 << 27;

/// The most sizes to look for failing states at.
pub const MOST_SIZES: usize = 3;

/// The most sizes to look at where some names have no value.
const MOST_SMALL: usize = 2;

fn definition(i: usize) -> String {
    format!("qedo_condition_{i}")
}

/// Reads the text of a model.
pub type Parse<'a> = &'a dyn Fn(&str) -> ParseResult;

/// The names in the conditions at one size.
struct Named {
    /// All ways to give values to the names.
    values: Vec<Vec<Value>>,
    /// The names that have no value here.
    absent: Vec<bool>,
}

impl Named {
    fn all(m: &Model, of: &Conditions) -> Named {
        let mut lists = vec![];
        for i in 0..of.names.len() {
            let of = format!("qedo_values_{i}");
            let values = m.defs.iter().find(|def| def.name == of).map(|def| {
                let mut frame = vec![Value::None; def.frame];
                eval(&Env::new(m, &[]), &def.body, &mut frame)
            });
            // There is an error if the set is too large.
            lists.push(match values {
                Some(Ok(Value::Set(values))) => values.iter().cloned().collect::<Vec<_>>(),
                _ => vec![],
            });
        }
        // Two names for copies of one actor are for different ones.
        let mut absent: Vec<bool> = vec![];
        let mut named = vec![vec![]];
        for (name, list) in of.names.iter().zip(&lists) {
            let few = list.len() < 1 + usize::from(name.not.is_some());
            let first = name.not.is_some_and(|first| absent[first]);
            let many = named.len().saturating_mul(list.len()) > MOST_NAMED;
            absent.push(few || first || many);
            if few || first || many {
                named.iter_mut().for_each(|values| values.push(Value::None));
                continue;
            }
            let mut longer = vec![];
            for values in &named {
                for value in list {
                    if name.not.is_none_or(|other| values[other] != *value) {
                        let mut values: Vec<Value> = values.clone();
                        values.push(value.clone());
                        longer.push(values);
                    }
                }
            }
            named = longer;
        }
        Named {
            values: named,
            absent,
        }
    }

    /// The conditions about names without a value.
    fn lacks(&self, of: &Conditions) -> Row {
        let lacks = |c: &Condition| c.uses.iter().any(|&at| self.absent[at]);
        let lacking = (0..of.all.len()).filter(|&i| lacks(&of.all[i]));
        lacking.map(|i| 1 << i).sum()
    }
}

impl Sized {
    /// The model at some sizes of its check, the smallest ones first. Conditions
    /// that the compiler does not accept are taken out.
    pub fn all(src: &str, of: &mut Conditions, parse: Parse) -> Vec<Sized> {
        let mut models = loop {
            let mut text = src.trim_end().to_owned() + "\n";
            for (i, name) in of.names.iter().enumerate() {
                let (name, of) = (&name.name, &name.of);
                text += &format!("def qedo_values_{i} = {{{name} for {name} in {of}}}\n");
            }
            // One line for each, so an error shows which one is wrong.
            let mut starts = vec![];
            for (i, c) in of.all.iter().enumerate() {
                starts.push(text.len());
                let names = c.uses.iter().map(|&at| &of.names[at]);
                let names = names.map(|name| format!("{}: {}", name.name, name.of));
                let names = names.collect::<Vec<_>>().join(", ");
                text += &format!("def {}({names}) = {}\n", definition(i), c.text);
            }
            let parsed = parse(&text);
            let errors = match parsed.has_errors() {
                true => parsed.diagnostics,
                false => match compile(&text, &parsed.model) {
                    Ok(models) => break models,
                    Err(errors) => errors,
                },
            };
            let start = |e: &Diagnostic| e.span.range().start;
            let line = |e: &Diagnostic| starts.partition_point(|&s| s <= start(e)).checked_sub(1);
            let wrong: HashSet<usize> = errors.iter().filter_map(line).collect();
            if wrong.is_empty() {
                return vec![];
            }
            let mut line = 0..;
            of.all
                .retain(|_| line.next().is_some_and(|i| !wrong.contains(&i)));
        };
        models.sort_by_key(|m| m.slots.len());
        // What calls itself does so at each size.
        let again = models.first().map_or(0, |m| {
            let def = |i| m.defs.iter().position(|def| def.name == definition(i));
            let all = (0..of.all.len()).filter(|&i| def(i).is_some_and(|def| repeats(m, def)));
            all.map(|i| 1 << i).sum()
        });
        // There can be a thousand sizes, and each one that is used takes memory.
        let lacks = models.iter().map(|m| Named::all(m, of).lacks(of) | again);
        let mut sizes: Vec<(Row, Model)> =
            lacks.collect::<Vec<_>>().into_iter().zip(models).collect();
        let least = sizes.iter().map(|(lacks, _)| *lacks);
        let least = least.min_by_key(|lacks| lacks.count_ones());
        let (mut large, mut small) = (MOST_SIZES, MOST_SMALL);
        sizes.retain(|(lacks, _)| {
            let left = match Some(*lacks) == least {
                true => &mut large,
                false => &mut small,
            };
            let fits = *left > 0;
            *left -= usize::from(fits);
            fits
        });
        let sized = sizes.into_iter();
        sized.map(|(lacks, m)| Sized::with(m, lacks, of)).collect()
    }

    fn with(m: Model, lacks: Row, of: &Conditions) -> Sized {
        let named = Named::all(&m, of).values;
        let mut groups: HashMap<Vec<usize>, Vec<Ask>> = HashMap::new();
        for (bit, condition) in of.all.iter().enumerate() {
            let def = m.defs.iter().position(|def| def.name == definition(bit));
            let Some(def) = def.filter(|_| lacks >> bit & 1 == 0) else {
                continue;
            };
            let mut asks: Vec<Ask> = vec![];
            let mut places: HashMap<Vec<Value>, usize> = HashMap::new();
            for (row, values) in (0..).zip(&named) {
                let own = condition.uses.iter().map(|&at| values[at].clone());
                let own: Vec<Value> = own.collect();
                let at = *places.entry(own.clone()).or_insert_with(|| {
                    asks.push(Ask {
                        bit,
                        def,
                        values: own,
                        rows: vec![],
                    });
                    asks.len() - 1
                });
                asks[at].rows.push(row);
            }
            for ask in asks {
                let known = (0..).zip(ask.values.iter().cloned()).collect();
                let reads = reads(&m, &m.defs[def].body, &known);
                groups
                    .entry(reads.into_iter().collect())
                    .or_default()
                    .push(ask);
            }
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        let groups = groups.into_iter().map(|(reads, asks)| Group {
            reads,
            asks,
            known: RwLock::default(),
        });
        Sized {
            groups: groups.collect(),
            named: named.len(),
            lacks,
            room: AtomicIsize::new(MOST_ANSWERS),
            m,
        }
    }

    /// For all values of the names, which conditions are true in a state, and
    /// which have an error there.
    pub fn rows(&self, state: &[Value]) -> (Vec<Row>, Row) {
        let mut rows = vec![0; self.named];
        let mut wrong = 0;
        for group in &self.groups {
            let parts = group.reads.iter().map(|&part| &state[part]);
            let key = key(parts);
            let known = group
                .known
                .read()
                .expect("no thread stops here")
                .get(&key)
                .cloned();
            let answers = known.unwrap_or_else(|| {
                let answers = Arc::new(self.answers(group, state));
                let mut known = group.known.write().expect("no thread stops here");
                // An entry takes about this much without its list.
                let bytes = 128 + answers.held.len() * size_of::<u32>();
                // Two threads can both take the last of it, so this can go below 0.
                if self.room.load(Relaxed) >= bytes as isize {
                    self.room.fetch_sub(bytes as isize, Relaxed);
                    known.insert(key, answers.clone());
                }
                answers
            });
            wrong |= answers.wrong;
            for &at in &answers.held {
                let ask = &group.asks[at as usize];
                for &row in &ask.rows {
                    rows[row as usize] |= 1 << ask.bit;
                }
            }
        }
        (rows, wrong)
    }

    fn answers(&self, group: &Group, state: &[Value]) -> Answers {
        let env = Env::new(&self.m, state);
        let (mut held, mut wrong) = (vec![], 0);
        for (at, ask) in (0..).zip(&group.asks) {
            let body = &self.m.defs[ask.def];
            let mut frame = ask.values.clone();
            frame.resize(body.frame.max(frame.len()), Value::None);
            match eval(&env, &body.body, &mut frame) {
                Ok(Value::Bool(true)) => held.push(at),
                Ok(Value::Bool(false)) => {}
                _ => wrong |= 1 << ask.bit,
            }
        }
        Answers { held, wrong }
    }

    /// The rows of a state, each once, without what the conditions in `skip` say.
    pub fn some_rows(&self, state: &[Value], skip: Row) -> (Vec<Row>, Row) {
        let (mut rows, wrong) = self.rows(state);
        rows.iter_mut().for_each(|row| *row &= !skip);
        rows.sort_unstable();
        rows.dedup();
        rows.shrink_to_fit();
        (rows, wrong)
    }

    /// The values of the constants that `check:` gives several.
    pub fn sizes(&self) -> BTreeMap<String, i64> {
        let number = |(name, value): &(String, Value)| match value {
            Value::Int(n) => Some((name.clone(), *n)),
            _ => None,
        };
        self.m.sweep.iter().filter_map(number).collect()
    }

    /// The states after one step, without those that have an error. Some are
    /// missing if there are too many, or no time is left.
    pub fn next(&self, state: &[Value], end: Instant) -> Vec<State> {
        let more = |found: usize| found < MOST_NEXT && !over(end);
        let only = Only {
            of: &|_, values| values,
            more: &more,
        };
        let mut found = vec![];
        for unit in 0..self.m.units.len() {
            for outcome in some_successors(&self.m, state, unit, Some(only)) {
                if let Outcome::Next { state, .. } = outcome {
                    found.push(state);
                }
            }
        }
        found
    }

    /// `explore only where` lets the steps from this state count.
    pub fn explored(&self, state: &[Value]) -> bool {
        let explored = |e: &E| matches!(holds(&self.m, e, 0, state, state, &[], false), Ok(true));
        self.m.settings.constraint.iter().all(explored)
    }

    /// The initial states, or some of them if there are very many or no time is
    /// left. The first one may take until `last`.
    fn starts(&self, most: usize, rng: &mut Rng, end: Instant, last: Instant) -> Vec<State> {
        let slots = self.m.slots.iter();
        let choices: Result<Vec<_>, _> = slots.map(|slot| initial_values(&self.m, slot)).collect();
        let Ok(choices) = choices else {
            return vec![];
        };
        if choices.iter().any(Vec::is_empty) {
            return vec![];
        }
        let all = choices.iter().map(Vec::len).try_fold(1, usize::checked_mul);
        let few = all.is_some_and(|all| all <= MOST_STARTS);
        let mut found = vec![];
        let mut add = |state: State| {
            if matches!(assumed(&self.m, &state), Ok(true)) {
                found.push(state);
            }
            let end = if found.is_empty() { last } else { end };
            (few || found.len() < most) && !over(end)
        };
        if few {
            combinations(&choices).all(add);
        } else {
            let of = choices.iter();
            let any = || {
                of.clone()
                    .map(|of| of[rng.below(of.len())].clone())
                    .collect()
            };
            std::iter::repeat_with(any).take(MOST_STARTS).all(&mut add);
        }
        found
    }

    /// Some states that occur, as many as there is time for: those after the
    /// fewest steps, and those of random runs from the start or from any of them.
    /// If there is none, there is no time until `last` either, or no such state.
    pub fn occurring(&self, most: usize, rng: &mut Rng, end: Instant, last: Instant) -> Vec<State> {
        let first = self.starts(most / 8, rng, end, last);
        if first.is_empty() {
            return first;
        }
        let mut found = Found::default();
        first.iter().all(|state| found.add(state, most));
        self.near(&mut found, most / 8, end);
        // Without this, a model with few states would never end.
        let mut spare = 4 * most;
        while !over(end) && !found.full(most) && spare > 0 {
            let from = match rng.below(2) {
                0 => &first,
                _ => &found.all,
            };
            let from = from[rng.below(from.len())].clone();
            let known = self.run(from, &mut found, most, rng, end);
            spare = spare.saturating_sub(known + 1);
        }
        found.all
    }

    /// Adds the states after the fewest steps until there are `most`.
    fn near(&self, found: &mut Found, most: usize, end: Instant) {
        let mut at = 0;
        while let Some(state) = found.all.get(at).cloned() {
            if over(end) {
                return;
            }
            let explored = self.explored(&state);
            let next = explored.then(|| self.next(&state, end));
            if !next.into_iter().flatten().all(|s| found.add(&s, most)) {
                return;
            }
            at += 1;
        }
    }

    /// Adds the states of a random run until there are `most`. Returns how many
    /// of them were there before.
    fn run(
        &self,
        mut state: State,
        found: &mut Found,
        most: usize,
        rng: &mut Rng,
        end: Instant,
    ) -> usize {
        let before = found.all.len();
        for steps in 0..LONGEST {
            let mut next = match self.explored(&state) {
                true => self.next(&state, end),
                false => vec![],
            };
            if next.is_empty() {
                return steps - (found.all.len() - before);
            }
            state = next.swap_remove(rng.below(next.len()));
            if !found.add(&state, most) {
                break;
            }
        }
        LONGEST - (found.all.len() - before)
    }

    /// A state like this one with a few other values, from other states or any
    /// of the type.
    pub fn changed(&self, state: &State, others: &[State], rng: &mut Rng) -> State {
        let mut state = state.clone();
        for _ in 0..1 + rng.below(MOST_CHANGES) {
            let at = rng.below(state.len());
            let slot = &self.m.slots[at];
            let other = &others[rng.below(others.len())][at];
            // The position of a process has the type `int`, and not all numbers are
            // good for it. It comes from another state.
            let own = match rng.below(2) {
                0 => some_value(&slot.ty, &state[at], rng),
                _ => None,
            };
            state[at] = own.unwrap_or_else(|| other.clone());
        }
        // The checker keeps messages without an order sorted.
        for channel in &self.m.channels {
            let slots = channel.base as usize..(channel.base + channel.instances) as usize;
            for part in &mut state[slots] {
                if let (Delivery::Reorder, Value::List(messages)) = (channel.delivery, part) {
                    let mut sorted = messages.to_vec();
                    sorted.sort();
                    *messages = std::sync::Arc::new(sorted);
                }
            }
        }
        state
    }
}

/// Whether there is no time left.
pub fn over(end: Instant) -> bool {
    end.saturating_duration_since(Instant::now()).is_zero()
}

/// Stands for some values. Two that differ have the same key only by an accident
/// that nobody will see.
fn key<'v>(values: impl Iterator<Item = &'v Value>) -> (u64, u64) {
    let mut fast = FxBuild::default().build_hasher();
    let mut good = DefaultHasher::new();
    for value in values {
        value.hash(&mut fast);
        value.hash(&mut good);
    }
    (fast.finish(), good.finish())
}

/// Stands for a state where it does no harm to take one for another.
pub fn short(state: &[Value]) -> u64 {
    FxBuild::default().hash_one(state)
}

/// The most steps of a random run.
const LONGEST: usize = 100;

/// The most changes of a state.
const MOST_CHANGES: usize = 5;

/// A value of a type. A list or a set changes only a little.
fn some_value(ty: &Ty, now: &Value, rng: &mut Rng) -> Option<Value> {
    let range = |lo: i64, hi: i64, rng: &mut Rng| {
        let n = usize::try_from(hi.checked_sub(lo)?).ok()?.checked_add(1)?;
        Some(Value::Int(lo + rng.below(n) as i64))
    };
    Some(match (ty, now) {
        (Ty::Bool, _) => Value::Bool(rng.below(2) == 0),
        (Ty::Range(lo, hi), _) => range(*lo, *hi, rng)?,
        (Ty::Optional(_), _) if rng.below(4) == 0 => Value::None,
        (Ty::Optional(ty), _) => some_value(ty, now, rng)?,
        (Ty::Set(of), Value::Set(now)) => {
            let value = some_value(of, &Value::None, rng)?;
            let mut all: Vec<_> = now.iter().cloned().collect();
            match all.iter().position(|v| *v == value) {
                Some(at) => {
                    all.remove(at);
                }
                None => all.push(value),
            }
            Value::set(all)
        }
        (Ty::List(of, most), Value::List(now)) => {
            let mut all: Vec<_> = now.iter().cloned().collect();
            if !all.is_empty() && (all.len() == *most || rng.below(3) == 0) {
                all.remove(rng.below(all.len()));
            }
            if all.len() != *most && rng.below(4) != 0 {
                let value = some_value(of, &Value::None, rng)?;
                all.insert(rng.below(all.len() + 1), value);
            }
            Value::list(all)
        }
        (Ty::Map(..), Value::Map(entries)) => {
            let Ty::Map(_, of) = ty else {
                return None;
            };
            let mut entries: Vec<_> = entries
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let at = rng.below(entries.len().max(1));
            let entry = entries.get_mut(at)?;
            entry.1 = some_value(of, &entry.1, rng)?;
            Value::Map(std::sync::Arc::new(entries.into_iter().collect()))
        }
        _ => {
            let all = ty
                .count()
                .ok()
                .filter(|n| *n <= 4096)
                .and_then(|_| ty.values().ok())?;
            all.get(rng.below(all.len().max(1)))?.clone()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::conditions::conditions;
    use super::*;
    use crate::ir::SlotInit;
    use std::time::Duration;

    const VALUES: &str = include_str!("models/values.qed");
    const NAMES: &str = include_str!("models/names.qed");
    const KEYS: &str = include_str!("models/keys.qed");

    fn all(src: &str) -> (Conditions, Vec<Sized>) {
        let mut of = conditions(src, &qedo_core::parse(src).model);
        let sized = Sized::all(src, &mut of, &qedo_core::parse);
        (of, sized)
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    /// The answers that are kept say the same as new ones, so each condition
    /// looks only at the parts of the state that it is kept for.
    #[test]
    fn kept_answers_are_right() {
        for src in [VALUES, NAMES, KEYS] {
            let (of, sized) = all(src);
            assert!(of.all.len() > 20 && sized.len() == 1);
            for one in &sized {
                let mut rng = Rng::new(7);
                let others = one.occurring(300, &mut rng, soon(), soon());
                let mut state = others[0].clone();
                for _ in 0..500 {
                    state = one.changed(&state, &others, &mut rng);
                    let (rows, wrong) = one.rows(&state);
                    let (mut new, mut errors) = (vec![0; one.named], 0);
                    for group in &one.groups {
                        let answers = one.answers(group, &state);
                        errors |= answers.wrong;
                        for at in answers.held {
                            let ask = &group.asks[at as usize];
                            ask.rows
                                .iter()
                                .for_each(|&row| new[row as usize] |= 1 << ask.bit);
                        }
                    }
                    assert_eq!((&rows, wrong), (&new, errors), "{state:?}");
                    // The same rows, each once.
                    let (some, _) = one.some_rows(&state, 1);
                    let want: std::collections::BTreeSet<Row> =
                        rows.iter().map(|row| row & !1).collect();
                    assert_eq!(some, want.into_iter().collect::<Vec<_>>());
                }
                assert!(one.room.load(Relaxed) < MOST_ANSWERS);
            }
        }
    }

    /// The bytes that are left are those that the kept answers do not take.
    #[test]
    fn room_for_answers() {
        let (_, sized) = all(VALUES);
        let one = &sized[0];
        let mut rng = Rng::new(7);
        for state in one.occurring(300, &mut rng, soon(), soon()) {
            one.rows(&state);
        }
        let known = one.groups.iter().map(|group| group.known.read().unwrap());
        let sizes = known.map(|known| {
            let sizes = known.values().map(|answers| 128 + 4 * answers.held.len());
            sizes.sum::<usize>()
        });
        assert_eq!(
            one.room.load(Relaxed),
            MOST_ANSWERS - sizes.sum::<usize>() as isize
        );
        // Without room, the answers are the same.
        let state = &one.starts(1, &mut rng, soon(), soon())[0];
        let want = one.rows(state);
        one.room.store(0, Relaxed);
        for group in &one.groups {
            group.known.write().unwrap().clear();
        }
        assert_eq!(one.rows(state), want);
        assert!(one
            .groups
            .iter()
            .all(|g| g.known.read().unwrap().is_empty()));
    }

    /// Each condition with an error in a state is named, whatever parts of the
    /// state it looks at.
    #[test]
    fn conditions_with_an_error() {
        let src = "var x: 0..3 = 0\nvar y: 0..3 = 0\n\
                   action Go:\n    x = 1\n    y = 1\n\
                   expect \"a\": always 6 / x > 2 or 7 / x > 3\n\
                   expect \"b\": always 8 / y > 4\n";
        let (of, sized) = all(src);
        let wrong = |x, y| {
            let (_, wrong) = sized[0].rows(&[Value::Int(x), Value::Int(y)]);
            let all = of.all.iter().enumerate();
            let all = all.filter(|(i, _)| wrong >> i & 1 == 1);
            all.map(|(_, c)| c.text.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(wrong(1, 1), [""; 0]);
        assert_eq!(wrong(0, 1), ["6 / x > 2", "7 / x > 3"]);
        assert_eq!(wrong(1, 0), ["8 / y > 4"]);
        assert_eq!(wrong(0, 0), ["6 / x > 2", "7 / x > 3", "8 / y > 4"]);
    }

    #[test]
    fn values_of_a_type() {
        let values = |ty: &Ty, now: &Value| {
            let mut rng = Rng::new(5);
            let some = (0..2000).filter_map(|_| some_value(ty, now, &mut rng));
            some.collect::<HashSet<_>>()
        };
        let ints = |all: &[i64]| Value::list(all.iter().map(|n| Value::Int(*n)).collect());
        // A list loses a value, gets one at any place, or both.
        let of = |most| Ty::List(Box::new(Ty::Range(1, 1)), most);
        let of_two = values(&of(3), &ints(&[7, 8]));
        let want = [
            &[7, 8][..],
            &[7],
            &[8],
            &[1, 7, 8],
            &[7, 1, 8],
            &[7, 8, 1],
            &[1, 7],
            &[7, 1],
            &[1, 8],
            &[8, 1],
        ];
        assert_eq!(of_two, want.map(ints).into());
        let full = values(&of(2), &ints(&[7, 8]));
        assert_eq!(full.len(), 6);
        assert!(full.iter().all(|v| *v != ints(&[7, 8])), "{full:?}");
        assert_eq!(values(&of(0), &ints(&[])), [ints(&[])].into());
        // Types with many values, or none.
        let many = values(&Ty::Range(-5, 1 << 40), &Value::None);
        assert!(many.len() > 1900);
        assert!(values(&Ty::Range(2, 1), &Value::None).is_empty());
        assert!(values(&Ty::Int, &Value::Int(3)).is_empty());
    }

    /// A changed state has values of the right types, and is another one.
    #[test]
    fn changed_states() {
        for src in [VALUES, NAMES, KEYS] {
            let (_, sized) = all(src);
            let one = &sized[0];
            let mut rng = Rng::new(3);
            let others = one.occurring(300, &mut rng, soon(), soon());
            // A process is only where it was in some state that occurs.
            let occur = |at: usize| others.iter().map(move |state| &state[at]);
            let mut seen = vec![HashSet::new(); one.m.slots.len()];
            let mut state = others[0].clone();
            for _ in 0..3000 {
                state = one.changed(&state, &others, &mut rng);
                let slots = one.m.slots.iter().zip(&state).zip(&mut seen);
                for (at, ((slot, value), seen)) in slots.enumerate() {
                    let fixed = matches!((&slot.init, &slot.ty), (SlotInit::Fixed(_), Ty::Int));
                    let mut occur = occur(at);
                    let fits = fixed && occur.any(|v| v == value)
                        || !fixed && slot.ty.check(value, one.m.settings.int_bound).is_ok();
                    assert!(fits, "{}: {value:?}", slot.name);
                    seen.insert(value.clone());
                }
            }
            // Each value of a type with few of them turns up.
            for (slot, seen) in one.m.slots.iter().zip(&seen) {
                if let (SlotInit::Var(..), Ok(n @ ..=12)) = (&slot.init, slot.ty.count()) {
                    assert_eq!(seen.len() as u128, n as u128, "{}", slot.name);
                }
            }
        }
    }

    #[test]
    fn a_channel_without_an_order_stays_sorted() {
        let src = "type M = A(n: 0..3) | B\nchannel net: M max 3 (reorder)\nvar x: 0..3 = 0\n\
                   action Go(n: 0..3):\n    when x < 3\n    x += 1\n    send A(n: n) on net\n\
                   expect \"r\": always B not in net\n";
        let (_, sized) = all(src);
        let one = &sized[0];
        let mut rng = Rng::new(1);
        let others = one.occurring(50, &mut rng, soon(), soon());
        let mut state = others[0].clone();
        let mut long = 0;
        for _ in 0..500 {
            state = one.changed(&state, &others, &mut rng);
            for value in &state {
                if let Value::List(all) = value {
                    assert!(all.is_sorted(), "{all:?}");
                    long += usize::from(all.len() > 1);
                }
            }
        }
        assert!(long > 50);
    }

    /// The states that are visited all occur, and with few states all of them
    /// are visited.
    #[test]
    fn states_that_occur() {
        let src = "var x: 0..9 = any of {0, 5}\nvar y: 0..1 = 0\n\
                   action Up:\n    when x < 9\n    x += 1\n\
                   action Flip:\n    y = 1 - y\n\
                   expect \"r\": always x >= 0\n\
                   check:\n    explore only where x != 7\n";
        let (_, sized) = all(src);
        let one = &sized[0];
        let int = |v: &Value| match v {
            Value::Int(n) => *n,
            _ => panic!("{v:?}"),
        };
        let visit = |most, seed| {
            let found = one.occurring(most, &mut Rng::new(seed), soon(), soon());
            let states: HashSet<_> = found.iter().map(|s| (int(&s[0]), int(&s[1]))).collect();
            assert_eq!(states.len(), found.len(), "each state once");
            states
        };
        let want: HashSet<_> = (0..=7).flat_map(|x| [(x, 0), (x, 1)]).collect();
        // By steps from the start, and by random runs.
        assert_eq!(visit(1000, 1), want);
        assert_eq!(visit(17, 1), want);
        for most in 1..16 {
            let some = visit(most, 2);
            assert!(some.len() == most && some.is_subset(&want), "{some:?}");
        }
        // Without time, only the first one.
        let first = one.occurring(1000, &mut Rng::new(1), Instant::now(), Instant::now());
        assert_eq!(first.len(), 1);
    }

    #[test]
    fn states_after_few_steps() {
        let src = "var x: 0..999 = 0\naction Up:\n    when x < 999\n    x += 1\n\
                   expect \"r\": always x >= 0\ncheck:\n    explore only where x != 7\n";
        let (_, sized) = all(src);
        let one = &sized[0];
        let near = |most| {
            let mut found = Found::default();
            assert!(found.add(&vec![Value::Int(0)], 1));
            one.near(&mut found, most, soon());
            found.all.len()
        };
        // None are added if there are more already.
        assert_eq!([0, 1, 2, 5, 8, 9, 20].map(near), [1, 1, 2, 5, 8, 8, 8]);
        // A run counts the states that were there before.
        let mut found = Found::default();
        let mut run = |from, most| {
            let from = vec![Value::Int(from)];
            let known = one.run(from, &mut found, most, &mut Rng::new(1), soon());
            (known, found.all.len())
        };
        assert_eq!(run(3, 9), (0, 4));
        assert_eq!(run(1, 9), (4, 6));
        let long = src.replace("x != 7", "true");
        let (_, sized) = all(&long);
        let mut found = Found::default();
        let mut run = |most| {
            let from = vec![Value::Int(0)];
            let known = sized[0].run(from, &mut found, most, &mut Rng::new(1), soon());
            (known, found.all.len())
        };
        assert_eq!(run(1000), (0, LONGEST));
        assert_eq!(run(1000), (LONGEST, LONGEST));
    }

    #[test]
    fn models_with_very_many_states() {
        let src = "var a: 0..99999 = any\nvar b: 0..99999 = any\n\
                   assume a >= 50000\n\
                   action Set(x: 0..99999, y: 0..99999):\n    a = x\n    b = y\n\
                   expect \"r\": always a >= 0\n";
        let (_, sized) = all(src);
        let one = &sized[0];
        let begun = Instant::now();
        let starts = one.starts(500, &mut Rng::new(1), soon(), soon());
        assert_eq!(starts.len(), 500);
        assert!(starts.iter().all(|s| assumed(&one.m, s).unwrap()));
        assert!(
            one.starts(500, &mut Rng::new(1), Instant::now(), Instant::now())
                .len()
                < 2
        );
        let next = one.next(&starts[0], soon());
        assert_eq!(next.len(), MOST_NEXT);
        assert!(one.next(&starts[0], Instant::now()).is_empty());
        // An eighth are initial states, and runs find the others.
        let begin = src.replace("(x: 0..99999, y: 0..99999)", "(x: 0..9, y: 0..9)");
        let begin = begin.replace("    a = x", "    when not done\n    done = true\n    a = x");
        let (_, sized) = all(&format!("var done: bool = false\n{begin}"));
        let found = sized[0].occurring(80, &mut Rng::new(1), soon(), soon());
        let starts = found.iter().filter(|s| s[0] == Value::Bool(false));
        assert_eq!((found.len(), starts.count()), (80, 10));
        assert!(begun.elapsed() < Duration::from_secs(30));
        // No start at all.
        for src in [
            "var a: 0..3 = any\nassume a > 3\naction Go:\n    a = 1\nexpect \"r\": a == 0\n",
            "var a: 0..3 = 1 / 0\naction Go:\n    a = 1\nexpect \"r\": a == 0\n",
        ] {
            for one in all(src).1 {
                assert!(one
                    .occurring(10, &mut Rng::new(1), soon(), soon())
                    .is_empty());
            }
        }
    }

    #[test]
    fn names_without_a_value() {
        let src = "const N = 2\nvar who: P or none = none\nactor P count N:\n    \
                   var n: 0..2 = 0\n    action Go:\n        who = me\n        n = 1\n\
                   expect \"r\": for each p, q in P where p != q: never (p.n == 2 and q.n == 2)\n\
                   check:\n    N in 1..3\n";
        let (of, sized) = all(src);
        let sizes: Vec<_> = sized.iter().map(|one| one.sizes()["N"]).collect();
        assert_eq!(sizes, [1, 2, 3]);
        // With one copy, nothing can be said about a second one.
        let second = |c: &Condition| c.uses.iter().any(|&at| of.names[at].not.is_some());
        let bits = (0..).zip(&of.all).filter(|(_, c)| second(c));
        let bits: Row = bits.map(|(i, _): (u32, _)| 1 << i).sum();
        assert!(bits != 0);
        assert_eq!([sized[0].lacks, sized[1].lacks], [bits, 0]);
        // Each pair of different copies.
        let named: Vec<_> = sized.iter().map(|one| one.named).collect();
        assert_eq!(named[1] * 3, named[2]);
        // An actor without a second copy.
        let one = "const N = 2\nactor P count 1:\n    var n: 0..2 = 0\n    \
                   action Go:\n        n = 1\n\
                   expect \"r\": for each p, q in P where p != q: never (p.n == 2 and q.n == 2)\n";
        let (_, sized) = all(one);
        assert!(sized[0].lacks != 0);
        assert_eq!(sized[0].rows(&[Value::Int(0)]).0.len(), 1);
    }

    #[test]
    fn some_starts_if_time_is_short() {
        let src = "const N = 1..12\nvar x: 0..99 = any\nvar y: 0..99 = any\nvar z: bool = true\n\
                   assume all a, b, c, d in N: x + y + a + b + c + d > 0\n\
                   action Go:\n    z = false\nexpect \"r\": always z or x < 100\n";
        let (_, sized) = all(src);
        let end = Instant::now() + Duration::from_millis(100);
        let found = sized[0].starts(9, &mut Rng::new(1), end, end);
        assert!(!found.is_empty() && found.len() < 10_000, "{}", found.len());
        // The first one is looked for longer, since nothing can go on without it.
        let src = src.replace("> 0", "> 0 and x == 50");
        let (_, sized) = all(&src);
        let found = sized[0].starts(9, &mut Rng::new(1), Instant::now(), soon());
        assert!(found.len() == 1 && found[0][0] == Value::Int(50));
    }

    /// With one copy there is no second one.
    #[test]
    fn a_few_of_many_sizes() {
        let src = "const N = 1\nconst M = 1\nactor P count N:\n    var n: 0..M = 0\n    \
                   action Go:\n        n = 1\n\
                   expect \"r\": for each p, q in P where p != q: never (p.n == 1 and q.n == 1)\n\
                   check:\n    N in 1..9\n    M in 1..9\n";
        let (_, sized) = all(src);
        let sizes = sized.iter().map(|one| (one.sizes()["N"], one.lacks == 0));
        let sizes: Vec<_> = sizes.collect();
        assert_eq!(
            sizes,
            [(1, false), (1, false), (2, true), (2, true), (2, true)]
        );
    }

    /// As many values as there may be, and one more.
    #[test]
    fn names_with_just_enough_values() {
        for (top, fits) in [(32, true), (33, false)] {
            let src = format!(
                "var m: map 0..31 to bool = map i in 0..31: false\n\
                 var n: map 1..{top} to bool = map i in 1..{top}: false\n\
                 action Go(i: 1..{top}):\n    m[1] = true\n    n[i] = true\n\
                 expect \"r\": always (all i in 0..31: m[i]) or (all i in 1..{top}: n[i])\n"
            );
            let (of, sized) = all(&src);
            assert_eq!(of.names.len(), 2, "{of:?}");
            assert_eq!(sized[0].lacks == 0, fits);
            assert_eq!(sized[0].named, if fits { MOST_NAMED } else { 32 });
        }
    }

    /// The conditions about the names that still fit are used.
    #[test]
    fn names_with_too_many_values() {
        let (of, sized) = all(NAMES);
        let one = &sized[0];
        assert!(
            one.named > MOST_NAMED / 8 && one.named <= MOST_NAMED,
            "{}",
            one.named
        );
        let lacks = |(i, _): &(usize, _)| one.lacks >> i & 1 == 1;
        let (left_out, used): (Vec<_>, Vec<_>) = of.all.iter().enumerate().partition(lacks);
        assert!(!left_out.is_empty() && used.len() > 20);
        let left_out: HashSet<usize> = left_out
            .iter()
            .flat_map(|(_, c)| &c.uses)
            .copied()
            .collect();
        let fits = |uses: &std::collections::BTreeSet<usize>| uses.iter().all(|&at| at < 5);
        assert!(used.iter().all(|(_, c)| fits(&c.uses)), "{used:?}");
        assert!(left_out.iter().any(|&at| at >= 5));
    }

    /// Only the conditions about the name go if its values are too many to list.
    #[test]
    fn a_set_that_is_too_large() {
        let src = format!("{VALUES}var big: set of 0..2000000 = {{}}\n");
        let (of, sized) = all(&src);
        let large = of.names.iter().position(|name| name.of == "0..2000000");
        let large = large.unwrap();
        for (i, c) in of.all.iter().enumerate() {
            assert_eq!(sized[0].lacks >> i & 1 == 1, c.uses.contains(&large));
        }
    }

    #[test]
    fn a_condition_that_calls_itself() {
        let src =
            "const N = {a, b}\nvar next: map N to set of N = {a: {b}, b: {}}\nvar x: 0..1 = 0\n\
                   def size(n: N) = 1 + (sum m in next[n]: size(m) + size(m))\n\
                   action Go:\n    when x == 0 and size(a) == 3\n    x = 1\n\
                   expect \"x\": always x < 2\n\
                   actor P count 1:\n    var n: 0..3 = 0\n    action Two:\n        n = 1\n\
                   def size_of(n: 0..3) = 0 if n == 0 else size_of(n - 1)\n\
                   expect \"no second one\": for each p, q in P where p != q: \
                   never (p.n == 1 and size_of(q.n) == 1)\n";
        let (of, sized) = all(src);
        let calls = |(_, c): &(usize, &Condition)| c.text.contains("size");
        let (calls, rest): (Vec<_>, Vec<_>) = of.all.iter().enumerate().partition(calls);
        assert!(!calls.is_empty() && !rest.is_empty(), "{of:?}");
        let without = |(i, _): &(usize, _)| sized[0].lacks >> i & 1 == 1;
        assert!(calls.iter().all(without));
        let second =
            |(_, c): &&(usize, &Condition)| c.uses.iter().any(|&at| of.names[at].not.is_some());
        assert!(calls.iter().any(|one| second(&one)));
        assert!(rest.iter().all(|one| without(one) == second(&one)));
        // Where all come after all, this call would not end.
        let states = sized[0].occurring(9, &mut Rng::new(1), soon(), soon());
        let mut state = states[0].to_vec();
        let Value::Map(next) = &state[0] else {
            panic!("{state:?}");
        };
        let all = Value::set(next.keys().cloned());
        let next = next.keys().map(|name| (name.clone(), all.clone()));
        state[0] = Value::Map(Arc::new(next.collect()));
        assert_eq!(sized[0].rows(&state).1, 0);
    }

    #[test]
    fn conditions_that_the_compiler_refuses() {
        let (mut of, _) = all(VALUES);
        let n = of.all.len();
        let mut wrong = of.all[0].clone();
        wrong.text = "nobody == 3".into();
        of.all.insert(2, wrong);
        let sized = Sized::all(VALUES, &mut of, &qedo_core::parse);
        assert_eq!((of.all.len(), sized.len()), (n, 1));
        assert!(of.all.iter().all(|c| c.text != "nobody == 3"));
        // Nothing helps a model with a mistake of its own.
        let broken = format!("{VALUES}var bad: Nothing = 1\n");
        assert!(Sized::all(&broken, &mut of, &qedo_core::parse).is_empty());
    }
}
