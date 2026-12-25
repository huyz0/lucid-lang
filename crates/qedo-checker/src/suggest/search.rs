//! Looks for helper rules without the solver.
//!
//! A rule says that a few conditions are never true together. It must be true in
//! all states that occur, and exclude states that do not occur and from which a
//! step breaks another rule.

use super::conditions::{Condition, Conditions};
use super::samples::{over, short, Row, Sized, State, MOST_SIZES};
use super::Task;
use crate::explore::{holds, par_map, step_sensitive, Rng};
use crate::ir::{Check, Model, Property, E};
use crate::value::{Names, Value};
use crate::witness::{known, shown};
use qedo_core::lexer::{lex, TokenKind};
use qedo_induct::{Example, Value as Found};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::Instant;

/// The most conditions in a rule.
const LONGEST: u32 = 6;

/// The most failing states that one rule is chosen for.
const MOST_FAILING: usize = 1000;

/// How many of them count while a rule is built up.
const MOST_GROWN: usize = 200;

/// How many conditions are compared for each place in a rule.
const COMPARED: usize = 24;

/// How many of the built rules are compared by the steps that break them.
const BEST: usize = 12;

/// The time for the states that occur, as a part of all of it.
const PART: u32 = 6;

/// The most states that are kept.
const MOST_KEPT: usize = 100_000;

/// The most rows and values of all states that are kept.
const MOST_ROWS: usize = 16_000_000;

/// The most values in the states that occur at one size.
const MOST_VALUES: usize = 16_000_000;

/// The most rows of states that occur.
const MOST_KNOWN: usize = 2_000_000;

/// How many changed states to look at together.
const TOGETHER: usize = 256;

/// What each name that a rule is about does to its score. A rule about fewer
/// names says something simpler, and is more often easy to prove.
const NAME: f64 = 0.5;

/// What a condition about the end of a range does to the score of a rule.
const LIMIT: f64 = 0.2;

/// How much work the search may do.
#[derive(Clone, Copy)]
pub struct Effort {
    /// The states to visit for each size.
    pub states: usize,
    /// No more rules once no failing state is found among this many changed ones.
    pub changed: usize,
    /// How often a rule is built up for the same failing states.
    pub tries: usize,
    /// How many lists of rules to choose from.
    pub lists: usize,
}

/// These conditions are never all true, or false where `held` has no bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rule {
    of: Row,
    held: Row,
}

impl Rule {
    fn broken(&self, row: Row) -> bool {
        row & self.of == self.held
    }

    fn broken_in(&self, rows: &[Row]) -> bool {
        rows.iter().any(|row| self.broken(*row))
    }

    fn without(&self, bit: Row) -> Rule {
        Rule {
            of: self.of & !bit,
            held: self.held & !bit,
        }
    }

    /// The rule with one more condition, as it is in this row.
    fn with(&self, bit: Row, row: Row) -> Rule {
        Rule {
            of: self.of | bit,
            held: self.held | row & bit,
        }
    }

    /// How simple it is, from 1 down to 0, if it is about this many names and
    /// ends of ranges.
    fn simple(&self, names: usize, limits: usize) -> f64 {
        let negated = (self.of & !self.held).count_ones();
        let long = f64::from(self.of.count_ones()) + 0.3 * f64::from(negated);
        0.8f64.powf(long) * NAME.powi(names as i32) * LIMIT.powi(limits as i32)
    }
}

/// How good it is that this many steps break a rule. One that few break needs
/// fewer helpers itself.
fn few(steps: usize) -> f64 {
    (1.0 + steps as f64).sqrt().recip()
}

/// How bad a condition is for a rule that then is true in this many rows that
/// occur and in this many failing states. A little of it is by chance.
fn cost(occur: usize, covers: u32, negated: bool, limit: bool, rng: &mut Rng) -> f64 {
    let covers = f64::from(covers).max(0.5).ln();
    let negated = if negated { 0.7 } else { 0.0 };
    let limit = if limit { 1.5 } else { 0.0 };
    let chance = rng.below(1000) as f64 / 2000.0;
    (occur as f64 + 1.0).ln() - 1.5 * covers + negated + limit + chance
}

struct Twin {
    second: usize,
    first: usize,
    /// By the place of the condition.
    of: Vec<Option<usize>>,
}

impl Twin {
    fn all(of: &Conditions) -> Vec<Twin> {
        let names = of.names.iter().enumerate();
        let twins = names.filter_map(|(second, name)| {
            let first = name.not?;
            let (from, to) = (&name.name, &of.names[first].name);
            let twin = |c: &Condition| {
                let text = renamed(&c.text, from, to);
                of.all.iter().position(|other| other.text == text)
            };
            let of = of.all.iter().map(twin).collect();
            Some(Twin { second, first, of })
        });
        twins.collect()
    }
}

/// The conditions about one name of a value.
struct Compared {
    all: Row,
    /// Those that compare it by order.
    order: Row,
    /// Those that a number is equal to it.
    equal: Row,
}

impl Compared {
    fn all(of: &Conditions) -> Vec<Compared> {
        let row = |is: &dyn Fn(&Condition) -> bool| {
            let bits = of.all.iter().enumerate().filter(|(_, c)| is(c));
            all(bits.map(|(i, _)| 1 << i))
        };
        let all = (0..of.names.len()).map(|name| Compared {
            all: row(&|c| c.uses.contains(&name)),
            order: row(&|c| c.compares == Some((name, true))),
            equal: row(&|c| c.compares == Some((name, false))),
        });
        all.filter(|value| value.order != 0).collect()
    }

    /// Whether a rule only says that there is a value which is larger, smaller or
    /// another one.
    fn is_end(&self, rule: &Rule) -> bool {
        let about = rule.of & self.all;
        about != 0 && about & !self.order & !(self.equal & !rule.held) == 0
    }
}

#[derive(Clone, Copy)]
struct Goal<'a> {
    bit: Row,
    name: &'a str,
    rule: &'a E,
    frame: usize,
}

/// The parts of a rule that say something about each state, with the number of
/// their names.
fn about_states<'a>(m: &'a Model, rule: &'a Property) -> Vec<(&'a E, usize)> {
    let rules = rule.instances.iter().filter_map(|one| match &one.check {
        Check::Invariant(rule) if !step_sensitive(&m.defs, rule) => Some((rule, one.frame)),
        _ => None,
    });
    rules.collect()
}

/// The names of the rules that a search can help, from the model at each size.
/// Others are about steps or about whole runs.
pub fn helped(models: &[Model]) -> BTreeSet<String> {
    let rules = models.iter().flat_map(|m| {
        let rules = m.properties.iter();
        rules.filter(|rule| !about_states(m, rule).is_empty())
    });
    rules.map(|rule| rule.name.clone()).collect()
}

/// How many states of this size are kept, out of this many.
fn fitting(states: usize, of: &Sized) -> usize {
    states.min(MOST_VALUES / of.m.slots.len().max(1))
}

/// The states of a model at one size.
struct World<'a> {
    of: &'a Sized,
    /// The rules of the model that a proof is looked for, with the bit of each.
    goals: Vec<Goal<'a>>,
    occurring: Vec<State>,
    /// Those that occur or are kept.
    known: HashSet<u64>,
}

impl World<'_> {
    /// The bits of the goals that are not true in a state.
    fn broken(&self, state: &State) -> Row {
        let m = &self.of.m;
        let held = |goal: &&Goal| {
            let held = holds(m, goal.rule, goal.frame, state, state, &[], false);
            !matches!(held, Ok(true))
        };
        self.goals
            .iter()
            .filter(held)
            .fold(0, |all, goal| all | goal.bit)
    }

    /// The state that an example shows. What it does not show is as in a state
    /// that occurs.
    fn shown(&self, example: &Example) -> Option<State> {
        let m = &self.of.m;
        let mut sizes = example.sizes.iter();
        let same =
            |(of, v): &(String, Value), name: &str, n: i64| of != name || *v == Value::Int(n);
        if !sizes.all(|(name, n)| m.sweep.iter().all(|one| same(one, name, *n))) {
            return None;
        }
        let shown = shown(m, &example.before);
        let mut state = self.occurring.first()?.clone();
        for (part, slot) in state.iter_mut().zip(&m.slots) {
            let found = shown.get(&slot.name);
            if let Some(value) = found.and_then(|found| known(m, &slot.ty, found)) {
                *part = value;
            }
        }
        for (a, actor) in (0..).zip(&m.actors) {
            let (Some(process), Some(pc)) = (&actor.process, actor.pc) else {
                continue;
            };
            for copy in 0..actor.copies {
                let of = format!("{} position", m.actor_copy(a, copy));
                let Some(Found::Name(label)) = shown.get(&of) else {
                    continue;
                };
                // The process is there in the same way as in a state that occurs.
                let pc = actor.slot(copy, pc);
                let label = |at: &Value| match at {
                    Value::Int(at) => {
                        let at = usize::try_from(*at).ok();
                        let sym = at.and_then(|at| process.label_at.get(&at));
                        sym.is_some_and(|sym| m.syms.name(*sym) == label)
                    }
                    _ => false,
                };
                let like = self.occurring.iter().find(|state| label(&state[pc]))?;
                state[pc] = like[pc].clone();
                if let Some((base, n)) = actor.frame {
                    let first = (base + copy * n) as usize;
                    let locals = first..first + n as usize;
                    state[locals.clone()].clone_from_slice(&like[locals]);
                }
            }
        }
        Some(state)
    }
}

/// A state that follows the rules of the model but was not seen to occur, and
/// what follows it.
struct Seen {
    /// The size that it is at.
    world: usize,
    state: State,
    /// It is from the prover.
    given: bool,
    rows: Vec<Row>,
    next: Vec<After>,
    /// The first rule that excludes it.
    excluded: First,
    /// The first rule that a step from it breaks.
    fails: First,
}

impl Seen {
    fn leave_out(&mut self, wrong: Row) {
        let next = self.next.iter_mut().map(|next| &mut next.rows);
        for rows in next.chain([&mut self.rows]) {
            rows.iter_mut().for_each(|row| *row &= !wrong);
            *rows = once(std::mem::take(rows));
        }
    }

    /// Whether a step from it breaks a rule of the model.
    fn breaks_goal(&self) -> bool {
        self.next.iter().any(|next| next.breaks != 0)
    }

    /// About how much memory it takes, in rows or values.
    fn size(&self) -> usize {
        let next = self.next.iter().map(|next| 4 + next.rows.len());
        8 + self.state.len() + self.rows.len() + next.sum::<usize>()
    }
}

/// The rules in the order in which they were found, by number. No number is used
/// again.
type Rules = BTreeMap<u32, Rule>;

/// The first of the rules that something is true of, for as long as the rule is
/// there. There are many states, so each is compared with each rule only once.
#[derive(Clone, Copy, Default)]
struct First {
    found: Option<u32>,
    /// It is not true of the rules before this one.
    from: u32,
}

impl First {
    /// It is true of no rule, also later.
    const NEVER: First = First {
        found: None,
        from: u32::MAX,
    };

    fn again(self, rules: &Rules, is: impl Fn(&Rule) -> bool) -> First {
        if self.found.is_some_and(|number| rules.contains_key(&number)) {
            return self;
        }
        let last = rules.last_key_value().map_or(0, |(number, _)| number + 1);
        let mut left = rules.range(self.from..);
        let found = left.find(|(_, rule)| is(rule)).map(|(number, _)| *number);
        First {
            found,
            from: found.unwrap_or(self.from.max(last)),
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct After {
    rows: Vec<Row>,
    /// The bits of the goals that are not true in it.
    breaks: Row,
}

/// The bits of all of them.
fn all(rows: impl Iterator<Item = Row>) -> Row {
    rows.fold(0, std::ops::BitOr::bitor)
}

/// The first of these bits, if there is any.
fn lowest(bits: Row) -> Row {
    match bits {
        0 => 0,
        _ => 1 << bits.trailing_zeros(),
    }
}

/// Leaves no more than `most` of a list.
fn some<T>(list: &mut Vec<T>, most: usize, rng: &mut Rng) {
    while list.len() > most {
        list.swap_remove(rng.below(list.len()));
    }
}

/// Each row once.
fn once(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_unstable();
    rows.dedup();
    rows.shrink_to_fit();
    rows
}

/// Why no proof is looked for a rule of the model any more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GivenUp {
    /// It is not true in a state that occurs.
    Broken,
    /// The search found no rule that excludes a state before one where it is not
    /// true.
    Hopeless,
}

pub struct Search<'a> {
    worlds: Vec<World<'a>>,
    /// The bits of the conditions without an error in a state so far.
    bits: Vec<Row>,
    /// For each condition, the names that it is about.
    uses: Vec<BTreeSet<usize>>,
    /// For the second of two copies, its place among the names, that of the first,
    /// and for each condition the same one about the first.
    twins: Vec<Twin>,
    /// The conditions about how far a number is from the end of its values.
    limits: Row,
    /// The names of values that numbers are compared with.
    compared: Vec<Compared>,
    /// The rows that no rule can exclude: those of the states that occur, and of
    /// what follows states with only such rows.
    rows: HashSet<Row>,
    /// States to build rules from.
    states: Vec<Seen>,
    rng: Rng,
    workers: usize,
    effort: Effort,
    end: Instant,
    rules: Rules,
    /// The number of the next rule.
    number: u32,
    /// The rows of states that occur at sizes where some conditions say nothing,
    /// with those conditions.
    small: Vec<(Row, HashSet<Row>)>,
    /// Rules that are not used again.
    dropped: HashSet<Rule>,
    /// Rules that the solver had no answer for once.
    unsure: HashSet<Rule>,
    /// No state was found, and at some size there was no time to look on.
    stopped: bool,
    /// Rules of the model without a proof, and why.
    pub given_up: Vec<(String, GivenUp)>,
}

impl<'a> Search<'a> {
    /// `sizes` has the model at each size, and `of` has the conditions. A part of
    /// the time is for the states that occur.
    pub fn new(sizes: &'a [Sized], of: &Conditions, task: &Task, effort: Effort) -> Search<'a> {
        let &Task { workers, end, .. } = task;
        let lacks = sizes.iter().map(|of| of.lacks);
        let lacks = lacks.min_by_key(|lacks| lacks.count_ones()).unwrap_or(0);
        let (large, small): (Vec<_>, Vec<_>) = sizes.iter().partition(|of| of.lacks == lacks);
        let large = large.into_iter().map(|of| (of, true));
        let small = small.into_iter().map(|of| (of, false));
        let all: Vec<(&Sized, bool)> = large.chain(small).collect();
        let mut rng = Rng::new(task.seed);
        let visit = Instant::now();
        let visit = visit + end.saturating_duration_since(visit) / PART;
        let (mut known, mut smaller) = (HashSet::new(), vec![]);
        let (mut wrong, mut broken) = (0, 0);
        // At some size, there was no time to find a first state. The small ones do
        // not count, since no search starts from them.
        let mut stopped = false;
        let mut worlds = vec![];
        // The places of the rules that a proof is looked for. At some sizes, a rule
        // says nothing.
        let mut places = BTreeSet::new();
        for (of, _) in &all {
            let rules = (0..).zip(&of.m.properties);
            let rules = rules.filter(|(_, rule)| !task.skip.contains(&rule.name));
            let rules = rules.filter(|(_, rule)| !about_states(&of.m, rule).is_empty());
            places.extend(rules.map(|(at, _): (usize, _)| at));
        }
        let mut left_out: Vec<String> = vec![];
        if let Some((of, _)) = all.first() {
            let rest = places.iter().skip(Row::BITS as usize);
            left_out.extend(rest.map(|&at| of.m.properties[at].name.clone()));
        }
        for (left, (of, large)) in (1..=all.len() as u32).rev().zip(all) {
            let now = Instant::now();
            let share = visit.saturating_duration_since(now) / left;
            // Half of it is for the visit, and half for what is true in the states.
            let half = now + share / 2;
            let mut occurring = of.occurring(fitting(effort.states, of), &mut rng, half);
            stopped |= large && occurring.is_empty() && over(half);
            let goals = (0..Row::BITS).zip(&places).flat_map(|(bit, &at)| {
                let rule = &of.m.properties[at];
                let about = about_states(&of.m, rule).into_iter();
                about.map(move |(e, frame)| Goal {
                    bit: 1 << bit,
                    name: &rule.name,
                    rule: e,
                    frame,
                })
            });
            let mut world = World {
                of,
                goals: goals.collect(),
                known: HashSet::new(),
                occurring: vec![],
            };
            let mut rows = HashSet::new();
            let mut seen = 0;
            for states in occurring.chunks(TOGETHER) {
                let look = |i: usize| (of.some_rows(&states[i], 0), world.broken(&states[i]));
                for ((some, error), goals) in par_map(workers, states.len(), 16, look) {
                    wrong |= error;
                    // One that is not true in all states that occur has no proof.
                    broken |= goals;
                    rows.extend(some);
                }
                seen += states.len();
                if rows.len() > MOST_KNOWN / MOST_SIZES || over(now + share) {
                    break;
                }
            }
            if !large {
                smaller.push((of.lacks, rows));
                continue;
            }
            known.extend(rows);
            occurring.truncate(seen);
            world.known = occurring.iter().map(|state| short(state)).collect();
            world.occurring = occurring;
            worlds.push(world);
        }
        // Without variables there is only one state.
        worlds.retain(|world| !world.occurring.is_empty() && !world.of.m.slots.is_empty());
        let mut search = Search {
            stopped: stopped && worlds.is_empty(),
            worlds,
            bits: (0..of.all.len()).map(|i| 1 << i).collect(),
            rows: known,
            small: smaller,
            uses: of.all.iter().map(|c| c.uses.clone()).collect(),
            limits: (0..of.all.len())
                .filter(|&i| of.all[i].limit)
                .map(|i| 1 << i)
                .sum(),
            twins: Twin::all(of),
            compared: Compared::all(of),
            states: vec![],
            rng,
            workers,
            effort,
            end,
            rules: Rules::new(),
            number: 0,
            dropped: HashSet::new(),
            unsure: HashSet::new(),
            given_up: left_out
                .into_iter()
                .map(|name| (name, GivenUp::Hopeless))
                .collect(),
        };
        search.leave_out(wrong | lacks);
        search.give_up(broken, GivenUp::Broken);
        search
    }

    /// The sizes that states were visited at.
    pub fn sizes(&self) -> Vec<BTreeMap<String, i64>> {
        self.worlds.iter().map(|world| world.of.sizes()).collect()
    }

    /// The rules of the model that no proof is looked for.
    pub fn without(&self) -> BTreeSet<String> {
        let given_up = self.given_up.iter().map(|(name, _)| name);
        given_up.filter(|name| !self.wants(name)).cloned().collect()
    }

    pub fn rules(&self) -> Vec<Rule> {
        self.rules.values().copied().collect()
    }

    /// Whether there is anything to look for.
    pub fn is_empty(&self) -> bool {
        self.bits.is_empty() || self.worlds.iter().all(|world| world.goals.is_empty())
    }

    /// No more search for a proof of these goals.
    fn give_up(&mut self, goals: Row, why: GivenUp) {
        for next in self.states.iter_mut().flat_map(|seen| &mut seen.next) {
            next.breaks &= !goals;
        }
        for world in &mut self.worlds {
            let (gone, left) = world.goals.iter().partition(|goal| goal.bit & goals != 0);
            world.goals = left;
            let gone: Vec<Goal> = gone;
            for goal in gone {
                if self.given_up.iter().all(|(other, _)| other != goal.name) {
                    self.given_up.push((goal.name.to_owned(), why));
                }
            }
        }
    }

    /// Whether a proof is still looked for a rule with this name.
    pub fn wants(&self, name: &str) -> bool {
        let mut goals = self.worlds.iter().flat_map(|world| &world.goals);
        goals.any(|goal| goal.name == name)
    }

    /// No more use of conditions that have an error in some state.
    fn leave_out(&mut self, wrong: Row) {
        let before = self.bits.clone();
        self.bits.retain(|bit| bit & wrong == 0);
        self.rules.retain(|_, rule| rule.of & wrong == 0);
        if self.bits == before {
            return;
        }
        let small = self.small.iter_mut().map(|(_, rows)| rows);
        for rows in small.chain([&mut self.rows]) {
            *rows = rows.iter().map(|row| row & !wrong).collect();
        }
        self.states
            .iter_mut()
            .for_each(|seen| seen.leave_out(wrong));
    }

    /// Remembers a state from the prover, if it is new and shows here too that a
    /// rule is missing.
    pub fn give(&mut self, example: &Example) -> bool {
        let shown = self.worlds.iter().map(|world| world.shown(example));
        let Some((at, state)) = (0..).zip(shown).find_map(|(at, state)| Some((at, state?))) else {
            return false;
        };
        let mut old = self.states.iter();
        if old.any(|seen| seen.world == at && seen.state == state) {
            return false;
        }
        let bits = self.bits.iter().sum();
        let (seen, wrong) = look(&self.worlds[at], at, &state, &[], bits, self.end);
        self.leave_out(wrong);
        let Some(mut seen) = seen else {
            return false;
        };
        seen.leave_out(wrong);
        let broken = |rows: &[Row]| self.rules.values().any(|rule| rule.broken_in(rows));
        let fails = |next: &After| next.breaks != 0 || broken(&next.rows);
        if broken(&seen.rows) || !seen.next.iter().any(fails) {
            return false;
        }
        self.worlds[at].known.insert(short(&state));
        seen.given = true;
        self.states.push(seen);
        true
    }

    /// Takes out a rule that the solver had no answer for. It can come back
    /// once.
    pub fn doubt(&mut self, rule: Rule) {
        match self.unsure.insert(rule) {
            true => self.rules.retain(|_, other| *other != rule),
            false => self.drop(rule),
        }
    }

    /// Finds more states that follow all rules, out of this many changed ones for
    /// each size. Together they have no more than `room` rows and values.
    fn more(&mut self, n: usize, mut room: usize) {
        self.make_room(MOST_KEPT, MOST_ROWS);
        self.compare();
        let rules = self.rules();
        let mut wrong = 0;
        let mut new = vec![];
        let (bits, end): (Row, _) = (self.bits.iter().sum(), self.end);
        'sizes: for (at, world) in self.worlds.iter_mut().enumerate() {
            let here = self.states.iter().filter(|seen| seen.world == at);
            let here: Vec<&Seen> = here.filter(|seen| seen.excluded.found.is_none()).collect();
            let given: Vec<&Seen> = here.iter().copied().filter(|seen| seen.given).collect();
            let all: Vec<usize> = (0..n).collect();
            for some in all.chunks(TOGETHER) {
                // Changes add up when a changed state is changed again.
                let mut states = vec![];
                for i in some {
                    let from = match i % 3 {
                        0 if !given.is_empty() => &given[self.rng.below(given.len())].state,
                        0 | 1 if !here.is_empty() => &here[self.rng.below(here.len())].state,
                        _ => &world.occurring[self.rng.below(world.occurring.len())],
                    };
                    let state = world.of.changed(from, &world.occurring, &mut self.rng);
                    if !world.known.contains(&short(&state)) {
                        states.push(state);
                    }
                }
                let look = |i: usize| look(world, at, &states[i], &rules, bits, end);
                let looked = par_map(self.workers, states.len(), 16, look);
                for (seen, error) in looked {
                    wrong |= error;
                    let seen = seen.filter(|seen| world.known.insert(short(&seen.state)));
                    let Some(seen) = seen else {
                        continue;
                    };
                    let Some(left) = room.checked_sub(seen.size()) else {
                        break 'sizes;
                    };
                    room = left;
                    new.push(seen);
                }
                if over(end) {
                    break 'sizes;
                }
            }
        }
        self.states.extend(new);
        self.leave_out(wrong);
    }

    /// Takes out some of the states until there are no more than `most`, with no
    /// more than `rows` together. Those of the prover go last.
    fn make_room(&mut self, most: usize, rows: usize) {
        let mut all: usize = self.states.iter().map(Seen::size).sum();
        let mut others = self.states.iter().filter(|seen| !seen.given).count();
        while self.states.len() > most || all > rows {
            let at = self.rng.below(self.states.len());
            match self.states[at].given {
                true if others > 0 => continue,
                true => {}
                false => others -= 1,
            }
            all -= self.states.swap_remove(at).size();
        }
    }

    /// Finds the states that no rule can exclude. What follows them cannot be
    /// excluded either. If a goal is not true after them, there is no proof of
    /// it with these conditions.
    fn settle(&mut self) {
        let mut broken = 0;
        let mut new = vec![];
        loop {
            let before = new.len();
            for seen in &mut self.states {
                if seen.next.is_empty() || !seen.rows.iter().all(|row| self.rows.contains(row)) {
                    continue;
                }
                // It is of no more use than as a state to change.
                seen.fails = First::NEVER;
                for next in std::mem::take(&mut seen.next) {
                    broken |= next.breaks;
                    new.extend(next.rows.iter().filter(|row| self.rows.insert(**row)));
                }
            }
            if new.len() == before {
                break;
            }
        }
        self.rules.retain(|_, rule| !rule.broken_in(&new));
        if broken != 0 {
            self.give_up(broken, GivenUp::Hopeless);
        }
    }

    /// A rule that no state that occurs breaks and many of the failing ones do.
    fn build(&mut self, failing: &[&Seen], states: &[&Seen]) -> Option<Rule> {
        let known: Vec<Row> = once(self.rows.iter().copied().collect());
        let mut starts = vec![];
        for _ in 0..self.effort.tries {
            let one = failing[self.rng.below(failing.len())];
            // Another row cannot be excluded.
            let rows = one.rows.iter().filter(|row| !self.rows.contains(*row));
            let rows: Vec<&Row> = rows.collect();
            starts.push((*rows[self.rng.below(rows.len())], self.rng.next_u64()));
        }
        let rows = failing.iter().zip(0..).take(MOST_GROWN);
        let rows = rows.flat_map(|(s, i)| s.rows.iter().map(move |row| (i, *row)));
        let rows: Vec<(u32, Row)> = rows.collect();
        let grown = par_map(self.workers, starts.len(), 1, |i| {
            let (row, seed) = starts[i];
            self.grow(row, &known, &rows, Rng::new(seed))
        });
        let score = |rule: &Rule| {
            let covers = failing.iter().filter(|s| rule.broken_in(&s.rows)).count();
            covers as f64 * rule.simple(self.used(rule).len(), self.limits(rule))
        };
        let mut built: Vec<(f64, Rule)> = vec![];
        for rule in grown.into_iter().flatten().map(|rule| self.plain(rule)) {
            if !self.dropped.contains(&rule) && built.iter().all(|(_, other)| *other != rule) {
                built.push((score(&rule), rule));
            }
        }
        built.sort_by(|a, b| b.0.total_cmp(&a.0));
        built.truncate(BEST);
        let scores = par_map(self.workers, built.len(), 1, |i| {
            let (score, rule) = built[i];
            let breaks = |s: &&Seen| {
                !rule.broken_in(&s.rows) && s.next.iter().any(|next| rule.broken_in(&next.rows))
            };
            let steps = states.iter().copied().filter(breaks).count();
            score * few(steps)
        });
        let best = (0..built.len()).max_by(|a, b| scores[*a].total_cmp(&scores[*b]))?;
        Some(built[best].1)
    }

    /// Adds conditions of a row until no known row has all of them, and takes out
    /// those that are not needed. `failing` has the rows of each
    /// failing state together.
    fn grow(&self, row: Row, known: &[Row], failing: &[(u32, Row)], mut rng: Rng) -> Option<Rule> {
        let mut rule = Rule { of: 0, held: 0 };
        let mut left = known.to_vec();
        let mut covered: Vec<(u32, Row)> = failing.to_vec();
        while !left.is_empty() {
            if rule.of.count_ones() == LONGEST {
                return None;
            }
            let mut best: Option<(f64, Rule)> = None;
            for _ in 0..COMPARED {
                let bit = self.bits[rng.below(self.bits.len())];
                let longer = rule.with(bit, row);
                if longer == rule {
                    continue;
                }
                let occur = left.iter().filter(|row| longer.broken(**row)).count();
                if occur == left.len() {
                    continue;
                }
                let (mut covers, mut last) = (0, None);
                for (state, row) in &covered {
                    if last != Some(state) && longer.broken(*row) {
                        covers += 1;
                        last = Some(state);
                    }
                }
                let limit = self.is_limit(bit);
                let cost = cost(occur, covers, longer.held == rule.held, limit, &mut rng);
                if best.is_none_or(|(least, _)| cost.total_cmp(&least).is_lt()) {
                    best = Some((cost, longer));
                }
            }
            rule = best?.1;
            left.retain(|row| rule.broken(*row));
            covered.retain(|(_, row)| rule.broken(*row));
        }
        for bit in &self.bits {
            let shorter = rule.without(*bit);
            if shorter != rule && !shorter.broken_in(known) && self.small(&shorter) {
                rule = shorter;
            }
        }
        self.small(&rule).then_some(rule)
    }

    /// Whether this condition is about the end of a range.
    fn is_limit(&self, bit: Row) -> bool {
        self.limits & bit != 0
    }

    /// How often a rule says something about the end of a range.
    fn limits(&self, rule: &Rule) -> usize {
        let ends = self.compared.iter().filter(|value| value.is_end(rule));
        (rule.of & self.limits).count_ones() as usize + ends.count()
    }

    /// The names that a rule is about.
    fn used(&self, rule: &Rule) -> BTreeSet<usize> {
        let uses = self.uses.iter().enumerate();
        let used = uses.filter(|(i, _)| rule.of >> i & 1 == 1);
        used.flat_map(|(_, uses)| uses).copied().collect()
    }

    /// The same rule about the first copy, if it is only about the second one.
    fn plain(&self, mut rule: Rule) -> Rule {
        for twin in &self.twins {
            let used = self.used(&rule);
            if !used.contains(&twin.second) || used.contains(&twin.first) {
                continue;
            }
            let bits = (0..twin.of.len()).filter(|i| rule.of >> i & 1 == 1);
            let same = bits.map(|i| Some((rule.held >> i & 1, twin.of[i]?)));
            if let Some(same) = same.collect::<Option<Vec<_>>>() {
                let none = Rule { of: 0, held: 0 };
                let same = same.into_iter();
                rule = same.fold(none, |rule, (held, i)| rule.with(1 << i, held << i));
            }
        }
        rule
    }

    /// Whether the states that occur at the smaller sizes follow a rule.
    fn small(&self, rule: &Rule) -> bool {
        let mut small = self.small.iter().filter(|(lacks, _)| lacks & rule.of == 0);
        small.all(|(_, rows)| !rows.iter().any(|row| rule.broken(*row)))
    }

    /// Looks for several lists of rules from the start, and goes on with the
    /// shortest one. This takes a few seconds, and a proof with fewer rules is
    /// much easier to find.
    pub fn choose(&mut self) {
        let mut best: Option<Vec<Rule>> = None;
        for _ in 0..self.effort.lists {
            self.rules.clear();
            self.go_on();
            if self.late() {
                break;
            }
            let found = self.rules();
            if best.as_ref().is_none_or(|best| found.len() < best.len()) {
                best = Some(found);
            }
        }
        if let Some(best) = best {
            self.rules.clear();
            // Some are known not to be good since then.
            let rows = once(self.rows.iter().copied().collect());
            let good = best.into_iter().filter(|rule| self.is_good(rule, &rows));
            let good: Vec<Rule> = good.collect();
            good.into_iter().for_each(|rule| self.add(rule));
        }
        self.go_on();
    }

    /// Whether nothing is known against a rule. These are all rows that no rule can
    /// exclude.
    fn is_good(&self, rule: &Rule, rows: &[Row]) -> bool {
        let left_out = !self.bits.iter().sum::<Row>();
        rule.of & left_out == 0 && !self.dropped.contains(rule) && !rule.broken_in(rows)
    }

    /// Whether the time for the search is over, or that for the first states was
    /// too short.
    pub fn late(&self) -> bool {
        self.stopped || over(self.end)
    }

    fn add(&mut self, rule: Rule) {
        self.rules.insert(self.number, rule);
        self.number += 1;
    }

    /// Compares the states with the rules that are new to them.
    fn compare(&mut self) {
        let states = &self.states;
        let firsts = par_map(self.workers, states.len(), 256, |i| {
            let seen = &states[i];
            let is = |rule: &Rule| rule.broken_in(&seen.rows);
            let excluded = seen.excluded.again(&self.rules, is);
            if excluded.found.is_some() {
                return (excluded, seen.fails);
            }
            let is = |rule: &Rule| seen.next.iter().any(|next| rule.broken_in(&next.rows));
            (excluded, seen.fails.again(&self.rules, is))
        });
        for (seen, firsts) in self.states.iter_mut().zip(firsts) {
            (seen.excluded, seen.fails) = firsts;
        }
    }

    /// Adds rules until no failing state is found any more.
    pub fn go_on(&mut self) {
        let most = self.effort.changed;
        let mut n = most / 8;
        let mut quiet = false;
        while !self.late() {
            self.settle();
            if self.is_empty() {
                self.rules.clear();
                return;
            }
            self.compare();
            // Not a part of `self` while a rule is built from them.
            let states = std::mem::take(&mut self.states);
            let left = states.iter().filter(|s| s.excluded.found.is_none());
            let left: Vec<&Seen> = left.collect();
            // One rule of the model at a time, since another can have no helpers.
            let broken = left.iter().flat_map(|seen| &seen.next);
            let broken = lowest(all(broken.map(|next| next.breaks)));
            let goal = |s: &&Seen| s.next.iter().any(|next| next.breaks & broken != 0);
            let mut failing: Vec<&Seen> = left.iter().copied().filter(goal).collect();
            let mut target = None;
            if failing.is_empty() {
                target = left.iter().filter_map(|s| s.fails.found).min();
                let fails = |s: &&Seen| target.is_some() && s.fails.found == target;
                failing = left.iter().copied().filter(fails).collect();
            }
            some(&mut failing, MOST_FAILING, &mut self.rng);
            let found = match failing.is_empty() {
                true => None,
                false => self.build(&failing, &left),
            };
            let none = failing.is_empty();
            self.states = states;
            match (found, target) {
                _ if none => {
                    if quiet {
                        return;
                    }
                    n = most.min(n * 2);
                    self.more(n, MOST_ROWS);
                    quiet = n == most;
                    continue;
                }
                (Some(rule), _) => self.add(rule),
                // Nothing excludes these states, so the rule that they break goes.
                (None, Some(target)) => self.drop(self.rules[&target]),
                (None, None) => self.give_up(broken, GivenUp::Hopeless),
            }
            // The new rule was not tried on changed states yet.
            quiet = false;
        }
    }

    /// Takes out all rules. The states that were found stay, so the next rules can
    /// be better ones.
    pub fn start_again(&mut self) {
        self.rules.clear();
    }

    /// Never uses this rule again.
    pub fn drop(&mut self, rule: Rule) {
        self.rules.retain(|_, other| *other != rule);
        self.dropped.insert(rule);
    }

    /// The rules that are needed for the others, as far as many states show it.
    pub fn fewer(&mut self) -> Vec<Rule> {
        let all = self.rules();
        self.rules.clear();
        let states = &self.states;
        // For each state, the rules that exclude it and those a step breaks.
        let marks = par_map(self.workers, states.len(), 64, |i| {
            let s = &states[i];
            let marks = |rows: &[Row]| -> Vec<bool> {
                all.iter().map(|rule| rule.broken_in(rows)).collect()
            };
            let mut after = vec![false; all.len()];
            for next in &s.next {
                for (after, broken) in after.iter_mut().zip(marks(&next.rows)) {
                    *after |= broken;
                }
            }
            (marks(&s.rows), after, s.breaks_goal())
        });
        let fails = |kept: &[usize]| {
            let fails = marks.iter().filter(|(now, after, goal)| {
                !kept.iter().any(|&i| now[i]) && (*goal || kept.iter().any(|&i| after[i]))
            });
            fails.count()
        };
        let mut kept: Vec<usize> = (0..all.len()).collect();
        let mut order = kept.clone();
        order.sort_by_key(|&i| std::cmp::Reverse(all[i].of.count_ones()));
        let mut now = fails(&kept);
        loop {
            let before = kept.len();
            for &i in &order {
                if !kept.contains(&i) {
                    continue;
                }
                let fewer: Vec<_> = kept.iter().copied().filter(|&k| k != i).collect();
                let without = fails(&fewer);
                if without <= now {
                    (kept, now) = (fewer, without);
                }
            }
            if kept.len() == before {
                break;
            }
        }
        kept.into_iter().for_each(|i| self.add(all[i]));
        self.rules()
    }
}

/// What the search needs to know about a state, if it follows all rules, and the
/// conditions with an error. Only those with one of the `bits` count.
fn look(
    world: &World,
    at: usize,
    state: &State,
    rules: &[Rule],
    bits: Row,
    end: Instant,
) -> (Option<Seen>, Row) {
    if over(end) || !world.of.explored(state) || world.broken(state) != 0 {
        return (None, 0);
    }
    let (rows, mut wrong) = world.of.some_rows(state, !bits);
    if rules.iter().any(|rule| rule.broken_in(&rows)) {
        return (None, wrong & bits);
    }
    let after = world.of.next(state, end);
    let next = after.into_iter().map(|state| {
        let (rows, error) = world.of.some_rows(&state, !bits);
        wrong |= error;
        let breaks = world.broken(&state);
        After { rows, breaks }
    });
    let mut next: Vec<After> = next.collect();
    // Many steps change nothing that the conditions are about.
    next.retain(|after| after.breaks != 0 || after.rows != rows);
    next.sort_unstable();
    next.dedup();
    next.shrink_to_fit();
    let seen = Seen {
        world: at,
        state: state.clone(),
        given: false,
        rows,
        next,
        excluded: First::default(),
        fails: First::default(),
    };
    (Some(seen), wrong & bits)
}

/// The formula for a rule, in the words of the model.
pub fn formula(rule: &Rule, of: &Conditions) -> String {
    let mut uses: BTreeSet<usize> = BTreeSet::new();
    let (mut held, mut not) = (vec![], vec![]);
    for (i, c) in of.all.iter().enumerate() {
        if rule.of >> i & 1 == 1 {
            uses.extend(&c.uses);
            let list = match rule.held >> i & 1 {
                1 => &mut held,
                _ => &mut not,
            };
            list.push(c.text.as_str());
        }
    }
    let mut text = match (held.join(" and "), not.join(" or ")) {
        (held, not) if not.is_empty() => format!("not ({held})"),
        (held, not) if held.is_empty() => not,
        (held, not) => format!("{held} implies {not}"),
    };
    for &at in uses.iter().rev() {
        let name = &of.names[at];
        let second = uses
            .iter()
            .find(|&&second| of.names[second].not == Some(at));
        text = match (name.not, second) {
            (Some(first), _) if uses.contains(&first) => text,
            (_, Some(&second)) => {
                let (a, b) = (&name.name, &of.names[second].name);
                format!("(all {a}, {b} in {} where {a} != {b}: {text})", name.of)
            }
            (_, None) => format!("(all {} in {}: {text})", name.name, name.of),
        };
    }
    match text.starts_with('(') {
        true => format!("always {text}"),
        false => format!("always ({text})"),
    }
}

/// The text with another word for one of its names.
fn renamed(text: &str, from: &str, to: &str) -> String {
    let (tokens, _) = lex(text);
    let (mut new, mut end) = (String::new(), 0);
    for (i, token) in tokens.iter().enumerate() {
        let range = token.span.range();
        let field = i > 0 && tokens[i - 1].kind == TokenKind::Dot;
        let argument = tokens
            .get(i + 1)
            .is_some_and(|t| t.kind == TokenKind::Colon);
        if text[range.clone()] == *from && !field && !argument {
            new.push_str(&text[end..range.start]);
            new.push_str(to);
            end = range.end;
        }
    }
    new + &text[end..]
}

#[cfg(test)]
mod tests {
    use super::super::conditions::{conditions, Name};
    use super::*;
    use crate::compile::compile_at;
    use qedo_induct::{Held, Part, Step};
    use std::time::Duration;

    const LITTLE: Effort = Effort {
        states: 2_000,
        changed: 2_000,
        tries: 12,
        lists: 2,
    };

    /// The rule needs another one, about who holds the lock.
    const LOCK: &str = include_str!("models/lock.qed");

    fn all(src: &str) -> (Conditions, Vec<Sized>) {
        let mut of = conditions(src, &qedo_core::parse(src).model);
        let sized = Sized::all(src, &mut of, &qedo_core::parse);
        (of, sized)
    }

    fn with<T>(src: &str, seed: u64, then: impl FnOnce(&Conditions, Search) -> T) -> T {
        let (of, sized) = all(src);
        let skip = BTreeSet::from(["skipped".to_owned()]);
        let task = Task {
            src,
            parse: &qedo_core::parse,
            workers: 2,
            seed,
            skip: &skip,
            end: Instant::now() + Duration::from_secs(300),
        };
        then(&of, Search::new(&sized, &of, &task, LITTLE))
    }

    fn texts(of: &Conditions, rules: &[Rule]) -> Vec<String> {
        rules.iter().map(|rule| formula(rule, of)).collect()
    }

    /// The text of a rule says the same as its bits, in states that occur and in
    /// others.
    #[test]
    fn formulas_say_what_the_rules_say() {
        let values = include_str!("models/values.qed");
        let keys = include_str!("models/keys.qed");
        // Each of these is a side of `!=`, with a comment in between.
        let sides = [
            "p",
            "x + y",
            "(p or q)",
            "(p and q)",
            "(p implies q)",
            "(not p)",
            "(p if q else r)",
            "(x < y)",
            "(x in s)",
            "(all i in 0..1: x != i)",
            "(w is at go)",
            "((p) or (q))",
        ];
        let mut sides_of = "var p: bool = false\nvar q: bool = false\nvar r: bool = false\n\
             var x: 0..3 = 0\nvar y: 0..3 = 0\nvar s: set of 0..3 = {}\n\
             actor w:\n    process:\n        x = 1\n        then go\n        x = 2\n\
             expect \"r\": always x != 9\n"
            .to_owned();
        for (i, a) in sides.iter().enumerate() {
            for b in sides.iter().skip(i % 3).step_by(3) {
                if (*a == "x + y") == (*b == "x + y") {
                    sides_of += &format!(
                        "action A{i}_{}:\n    when ({a}  # one\n        != {b}) and p\n    q = p\n",
                        sides.iter().position(|side| side == b).unwrap()
                    );
                }
            }
        }
        for src in [values, keys, LOCK, &sides_of] {
            let (of, sized) = all(src);
            let one = sized.last().unwrap();
            let mut rng = Rng::new(11);
            let end = Instant::now() + Duration::from_secs(60);
            let others = one.occurring(200, &mut rng, end);
            let mut states = vec![others[0].clone()];
            for _ in 0..200 {
                let from = &states[rng.below(states.len())];
                states.push(one.changed(from, &others, &mut rng));
            }
            let looked: Vec<_> = states.iter().map(|state| one.rows(state)).collect();
            let mut rules = vec![];
            while rules.len() < 60 {
                let (rows, wrong) = &looked[rng.below(looked.len())];
                let row = rows[rng.below(rows.len())];
                let mut rule = Rule { of: 0, held: 0 };
                for _ in 0..1 + rng.below(4) {
                    let bit = 1 << rng.below(of.all.len());
                    if (one.lacks | wrong) & bit == 0 {
                        rule.of |= bit;
                        rule.held |= row & bit;
                    }
                }
                if rule.of != 0 {
                    rules.push(rule);
                }
            }
            let mut text = src.trim_end().to_owned() + "\n";
            for (i, rule) in rules.iter().enumerate() {
                text += &format!("expect \"made {i}\": {}\n", formula(rule, &of));
            }
            let parsed = qedo_core::parse(&text);
            assert!(!parsed.has_errors(), "{:?}\n{text}", parsed.diagnostics);
            let m = compile_at(&text, &parsed.model, &one.sizes()).unwrap();
            let (mut held, mut broken) = (0, 0);
            for (i, rule) in rules.iter().enumerate() {
                let name = format!("made {i}");
                let property = m.properties.iter().find(|p| p.name == name).unwrap();
                for (state, (rows, wrong)) in states.iter().zip(&looked) {
                    if wrong & rule.of != 0 {
                        continue;
                    }
                    let is_true = property.instances.iter().all(|one| {
                        let Check::Invariant(e) = &one.check else {
                            panic!("{name} is about states");
                        };
                        holds(&m, e, one.frame, state, state, &[], false).unwrap()
                    });
                    assert_eq!(is_true, !rule.broken_in(rows), "{}", formula(rule, &of));
                    *if is_true { &mut held } else { &mut broken } += 1;
                }
            }
            assert!(held > 500 && broken > 500, "{held} {broken}");
        }
    }

    #[test]
    fn models_without_state_or_with_many_rules() {
        let none = "const N = 3\naction Go:\n    when N > 2\nexpect \"a\": always N > 1\n";
        with(none, 1, |_, mut search| {
            assert!(search.is_empty());
            search.choose();
            assert!(search.rules().is_empty() && search.given_up.is_empty());
        });
        let mut many = "var x: 0..3 = 0\naction Go:\n    x = 1\n".to_owned();
        for i in 0..130 {
            many += &format!("expect \"r{i}\": always x < {}\n", 4 + i);
            many += &format!("expect \"p{i}\": possible x == 0\n");
        }
        with(&many, 1, |_, search| {
            assert!(search.wants("r127") && !search.wants("r128") && !search.wants("p1"));
            let left_out = ["r128", "r129"].map(|name| (name.to_owned(), GivenUp::Hopeless));
            assert_eq!(search.given_up, left_out);
        });
    }

    /// Two sizes lack as many conditions, but not the same ones.
    #[test]
    fn sizes_without_different_names() {
        let actor = |name: &str, n: &str| {
            format!(
                "actor {name} count {n}:\n    var idle: bool = true\n    action Go:\n        \
                 when all p in {name}: p.idle\n        idle = false\n"
            )
        };
        let src = format!(
            "const N = 1\n{}{}expect \"one\": for each p, q in B where p != q: \
             never (not p.idle and not q.idle)\ncheck:\n    N in {{1, 3}}\n",
            actor("A", "N"),
            actor("B", "4 - N")
        );
        with(&src, 1, |of, search| {
            assert_eq!((search.worlds.len(), search.small.len()), (1, 1));
            let lacks = search.worlds[0].of.lacks;
            assert!(lacks != 0 && lacks != search.small[0].0, "{of:?}");
            let left = search.bits.iter().all(|bit| bit & lacks == 0);
            assert!(left && search.wants("one"));
        });
    }

    #[test]
    fn states_that_are_not_looked_at() {
        let src = "var x: 0..9 = 0\naction Up:\n    when x < 9\n    x += 1\n\
                   expect \"r\": always x < 8\ncheck:\n    explore only where x < 5\n";
        with(src, 1, |_, search| {
            let world = &search.worlds[0];
            let end = Instant::now() + Duration::from_secs(300);
            let seen = |x: i64, end: Instant| {
                let state = vec![Value::Int(x)];
                look(world, 0, &state, &[], Row::MAX, end).0.is_some()
            };
            // No step counts from 5, and the rule is not true at 8.
            assert_eq!([4, 5, 8].map(|x| seen(x, end)), [true, false, false]);
            assert!(!seen(4, Instant::now()));
        });
    }

    #[test]
    fn rules_that_a_search_can_help() {
        let src = "const N = 1\nvar x: 0..9 = 0\naction Go:\n    x = 1\n\
                   expect \"state\": always x < 9\nexpect \"step\": always x >= was x\n\
                   expect \"sum\": conserved x\nexpect \"run\": eventually x == 1\n\
                   expect \"some\": for each i in 2..N: never x == i + 7\ncheck:\n    N in 1..2\n";
        let models = crate::compile::compile(src, &qedo_core::parse(src).model).unwrap();
        let names: Vec<String> = helped(&models).into_iter().collect();
        assert_eq!(names, ["some", "state"]);
        assert_eq!(helped(&models[..1]).len(), 1);
    }

    /// The first rule fails only at the size where the second one says nothing.
    #[test]
    fn a_rule_that_fails_at_a_small_size() {
        let src = "const N = 1\nvar x: 0..5 = 0\nactor P count N:\n    var n: 0..1 = 0\n    \
                   action Go:\n        n = 1\naction Up:\n    when N == 1 and x < 3\n    x += 1\n\
                   expect \"small\": always x < 2\n\
                   expect \"two\": for each p, q in P where p != q: always p.n + q.n < 2\n\
                   check:\n    N in 1..3\n";
        with(src, 1, |_, search| {
            assert_eq!((search.worlds.len(), search.small.len()), (2, 1));
            let gave_up = |name: &str| search.given_up.contains(&(name.into(), GivenUp::Broken));
            assert!(gave_up("small") && gave_up("two") && !search.wants("small"));
        });
    }

    /// Without a state there is no search, and more time can help if finding one
    /// takes long.
    #[test]
    fn no_state_to_start_from() {
        let from = |assume: &str, more: &str, millis: u64| {
            let src = format!(
                "const K = 1..12\nconst N = 1\nvar x: 0..99 = any\nvar y: 0..99 = any\n\
                 assume {assume}\naction Go:\n    x = N\nexpect \"r\": always x < 90\n{more}\
                 check:\n    N in 1..2\n"
            );
            let (of, sized) = all(&src);
            let task = Task {
                src: &src,
                parse: &qedo_core::parse,
                workers: 1,
                seed: 1,
                skip: &BTreeSet::new(),
                end: Instant::now() + Duration::from_millis(millis),
            };
            let search = Search::new(&sized, &of, &task, LITTLE);
            (search.is_empty(), search.late())
        };
        let slow = "some a, b, c, d in K: x + y + a + b + c + d < 0";
        assert_eq!(from(slow, "", 3_000), (true, true));
        assert_eq!(from("x < 0", "", 300_000), (true, false));
        // The other size has states.
        assert_eq!(
            from(&format!("N == 2 or ({slow})"), "", 20_000),
            (false, false)
        );
        // There is no time at the size with one copy, and the other has no states.
        let two = "actor P count N:\n    var n: 0..1 = 0\n    action Do:\n        n = 1\n\
                   expect \"two\": for each p, q in P where p != q: always p.n + q.n < 2\n";
        let one = format!("N == 1 and ({slow}) or x < 0");
        assert_eq!(from(&one, two, 20_000), (true, false));
    }

    /// The time also counts while the rules of the model are worked out.
    #[test]
    fn a_rule_that_takes_long() {
        let names = "a, b, c, d, e, f";
        let src = format!(
            "const N = {{1, 2, 3, 4, 5}}\nvar x: 0..999 = 0\nvar y: 0..999 = 0\n\
             action Go:\n    x = (x + 1) mod 1000\n\
             action Up:\n    y = (y + 1) mod 1000\n\
             expect \"all\": always all {names} in N: x + y + a + b + c + d + e + f > 0\n"
        );
        let (of, sized) = all(&src);
        let task = Task {
            src: &src,
            parse: &qedo_core::parse,
            workers: 1,
            seed: 1,
            skip: &BTreeSet::new(),
            end: Instant::now() + Duration::from_millis(1200),
        };
        let search = Search::new(&sized, &of, &task, super::super::EFFORT);
        let states = search.worlds[0].occurring.len();
        assert!(states > 0 && states <= TOGETHER, "{states}");
    }

    /// At the first size, the first rule says nothing.
    #[test]
    fn rules_are_the_same_at_all_sizes() {
        let src = "const N = 1\nvar x: 0..9 = 0\naction Go:\n    x = 1\n\
                   expect \"some\": for each i in 2..N: always x < 5 + i\n\
                   expect \"all\": always x < 9\ncheck:\n    N in {1, 3}\n";
        with(src, 1, |_, search| {
            let goals = search.worlds.iter().map(|world| {
                let goals = world.goals.iter().map(|goal| (goal.name, goal.bit));
                goals.collect::<Vec<_>>()
            });
            let goals: Vec<_> = goals.collect();
            let first = ("some", 1);
            assert_eq!(goals, [vec![("all", 2)], vec![first, first, ("all", 2)]]);
        });
    }

    /// Nothing helps the first rule, and something helps the second one.
    #[test]
    fn a_rule_without_help_next_to_another() {
        let src = LOCK.to_owned()
            + "var log: list of 0..3 max 2 = []\nvar x: 0..9 = 0\n\
               action Fill:\n    when log == []\n    log = [1, 2]\n\
               action Odd:\n    when len(log) == 2\n    \
               x = 9 if log[0] + log[1] == 6 else x\n\
               expect \"nine\": always x != 9\n";
        with(&src, 1, |_, mut search| {
            search.choose();
            assert_eq!(search.given_up, [("nine".to_owned(), GivenUp::Hopeless)]);
            assert!(search.wants("one at a time") && !search.rules().is_empty());
        });
    }

    #[test]
    fn fewer_states_of_large_models() {
        let (_, sized) = all(LOCK);
        let slots = sized[0].m.slots.len();
        assert_eq!(fitting(100, &sized[0]), 100);
        assert_eq!(fitting(usize::MAX, &sized[0]), MOST_VALUES / slots);
    }

    #[test]
    fn rules_with_something_against_them() {
        with(LOCK, 1, |_, mut search| {
            search.go_on();
            let rule = search.rules()[0];
            let rows: Vec<Row> = search.rows.iter().copied().collect();
            assert!(search.is_good(&rule, &rows));
            assert!(!search.is_good(&rule, &[rule.held]));
            let bits = search.bits.clone();
            search.bits.retain(|bit| rule.of & bit == 0);
            assert!(!search.is_good(&rule, &rows));
            search.bits = bits;
            search.drop(rule);
            assert!(!search.is_good(&rule, &rows));
        });
    }

    #[test]
    fn names_in_formulas() {
        let to = |text: &str| renamed(text, "b", "a");
        assert_eq!(to("b.n == 1 and x.b"), "a.n == 1 and x.b");
        assert_eq!(to("M(b: b) in box[b] or bb"), "M(b: a) in box[a] or bb");
        assert_eq!(to("nothing"), "nothing");
    }

    /// The rules that are found for some models. With `UPDATE_GOLDEN=1` this
    /// writes the expected ones.
    #[test]
    fn rules_for_the_models() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/suggest/models");
        for name in ["lock", "forks", "votes"] {
            let read = |end| std::fs::read_to_string(format!("{dir}/{name}.{end}")).unwrap();
            let mut got = String::new();
            for seed in 1..=3 {
                got += &format!("seed {seed}\n");
                got += &with(&read("qed"), seed, |of, mut search| {
                    search.choose();
                    let all = texts(of, &search.rules());
                    let fewer = texts(of, &search.fewer());
                    assert_eq!(search.rules().len(), fewer.len());
                    let mark = |rule: &String| {
                        if fewer.contains(rule) {
                            ""
                        } else {
                            " (not needed)"
                        }
                    };
                    let lines = all.iter().map(|rule| format!("{rule}{}\n", mark(rule)));
                    let given_up = search.given_up.iter().map(|one| format!("{one:?}\n"));
                    lines.chain(given_up).collect::<String>()
                });
            }
            if std::env::var_os("UPDATE_GOLDEN").is_some() {
                std::fs::write(format!("{dir}/{name}.txt"), &got).unwrap();
            }
            assert_eq!(got, read("txt"), "{name}");
        }
    }

    /// No state that occurs breaks a rule that is found, and no changed state
    /// that follows them all has a step that breaks one.
    #[test]
    fn rules_are_true_and_hold_together() {
        with(LOCK, 5, |_, mut search| {
            search.choose();
            let rules = search.rules();
            assert!(!rules.is_empty() && !search.late());
            for world in &search.worlds {
                for state in &world.occurring {
                    let (rows, _) = world.of.rows(state);
                    assert!(!rules.iter().any(|rule| rule.broken_in(&rows)));
                }
            }
            search.compare();
            for seen in &search.states {
                let goal = seen.next.iter().any(|next| next.breaks != 0);
                assert!(seen.excluded.found.is_some() || (seen.fails.found.is_none() && !goal));
            }
        });
    }

    #[test]
    fn rules_of_the_model_without_a_proof() {
        // The first is not true, the second has an error in some state, nothing
        // can be said about what comes before the third, and the prover does not
        // cover the last one.
        let src = "var x: 0..9 = 0\nvar log: list of 0..99 max 3 = []\n\
                   action Up:\n    when x < 5\n    x += 1\n\
                   action Fill:\n    when log == []\n    log = [1, 2]\n\
                   action Odd:\n    when len(log) == 2\n    \
                   x = 9 if log[0] + log[1] == 77 else x\n\
                   expect \"small\": always x < 4\n\
                   expect \"error\": always 10 / (x - 3) < 100\n\
                   expect \"nine\": always x != 9\n\
                   expect \"fine\": always x >= 0\n\
                   expect \"skipped\": always x < 3\n\
                   expect \"step\": always x >= was x\n";
        with(src, 1, |_, mut search| {
            let broken = |name: &str| (name.to_owned(), GivenUp::Broken);
            assert_eq!(search.given_up, [broken("small"), broken("error")]);
            assert_eq!(
                search.without(),
                ["error", "small"].map(str::to_owned).into()
            );
            assert!(search.wants("nine") && search.wants("fine"));
            for name in ["small", "error", "skipped", "step", "nothing"] {
                assert!(!search.wants(name), "{name}");
            }
            assert!(!search.is_empty());
            // A state that the changes do not find.
            let of = |name: &str, value| Held {
                part: Part::Variable(name.into()),
                copy: None,
                value,
            };
            let ints = [Found::Int(70), Found::Int(7)];
            let example = Example {
                sizes: BTreeMap::new(),
                before: vec![
                    of("x", Found::Int(0)),
                    of("log", Found::List(ints.into(), 2)),
                ],
                step: None,
                error: None,
            };
            assert!(search.give(&example));
            assert!(!search.give(&example), "only once");
            search.go_on();
            assert_eq!(
                search.given_up[2..],
                [("nine".to_owned(), GivenUp::Hopeless)]
            );
            assert!(search.wants("fine") && search.rules().is_empty());
        });
    }

    fn holder(value: Found) -> Held {
        Held {
            part: Part::Variable("holder".into()),
            copy: None,
            value,
        }
    }

    fn at(copy: i128, label: &str) -> Held {
        Held {
            part: Part::Position,
            copy: Some(worker(copy)),
            value: Found::Name(label.into()),
        }
    }

    fn worker(copy: i128) -> Found {
        Found::Actor("Worker".into(), Some(Box::new(Found::Int(copy))))
    }

    /// An example of the prover: one works without the lock.
    fn free_lock(n: i64) -> Example {
        let step = Step {
            name: "Worker.start".into(),
            by: Some(worker(1)),
            choices: vec![],
            after: vec![],
        };
        Example {
            sizes: BTreeMap::from([("N".to_owned(), n)]),
            before: vec![holder(Found::None), at(1, "start"), at(2, "critical")],
            step: Some(step),
            error: None,
        }
    }

    #[test]
    fn examples_of_the_prover() {
        with(LOCK, 1, |_, mut search| {
            let sizes: Vec<_> = search.sizes().iter().map(|size| size["N"]).collect();
            assert_eq!(sizes, [2, 3]);
            assert!(!search.give(&free_lock(9)), "no such size");
            assert!(search.give(&free_lock(2)));
            assert!(search.states[0].given && search.states.len() == 1);
            let world = &search.worlds[0];
            let state = world.shown(&free_lock(2)).unwrap();
            assert_eq!(world.of.m.slots[0].name, "holder");
            assert_eq!(state[0], Value::None);
            assert!(!world.known.is_empty() && world.broken(&state) == 0);
            // A label that no state has.
            let mut wrong = free_lock(2);
            wrong.before[2] = at(2, "nowhere");
            assert!(world.shown(&wrong).is_none());
            // With the rules, it teaches nothing new.
            search.go_on();
            assert!(!search.rules().is_empty());
            search.states.clear();
            assert!(!search.give(&free_lock(2)));
            // What it shows is no gap here.
            search.start_again();
            assert!(search.rules().is_empty());
            let mut fine = free_lock(2);
            fine.before[0] = holder(worker(2));
            assert!(!search.give(&fine));
        });
    }

    const CODE: &str = "var code: 0..999999 = 0\nvar bad: bool = false\n\
        var odd: bool = false\nvar n: 0..999 = 0\n\
        action Up:\n    when code < 9\n    code += 1\n    n += 1\n\
        action Open:\n    when code == 123456\n    bad = true\n    odd = true\n\
        expect \"good\": always not bad\nexpect \"even\": always not odd\n\
        expect \"half\": always [6][n / 10] < 9\n";

    fn code(n: i128) -> Example {
        Example {
            sizes: BTreeMap::new(),
            before: vec![Held {
                part: Part::Variable("code".into()),
                copy: None,
                value: Found::Int(n),
            }],
            step: None,
            error: None,
        }
    }

    /// Many changed states come from one of the prover, and it stays when others
    /// go.
    #[test]
    fn states_from_the_prover() {
        with(CODE, 1, |of, mut search| {
            search.go_on();
            let n = search.states.len();
            assert!(search.rules().is_empty() && n > 100, "{n}");
            assert!(search.give(&code(123_456)) && !search.give(&code(123_456)));
            assert!(!search.give(&code(77)), "no step from it breaks a rule");
            let size = |search: &Search| search.states.iter().map(Seen::size).sum::<usize>();
            let before = size(&search);
            search.more(600, 200);
            assert!(size(&search) > before && size(&search) <= before + 200);
            search.states.truncate(n + 1);
            search.more(600, MOST_ROWS);
            let same = |seen: &&Seen| seen.state[0] == Value::Int(123_456);
            let same = search.states[n..].iter().filter(same).count();
            assert!(same > 10, "{same}");
            let given = |search: &Search| search.states.iter().filter(|s| s.given).count();
            search.make_room(n, usize::MAX);
            assert_eq!((search.states.len(), given(&search)), (n, 1));
            let least = search.states.iter().map(Seen::size).max().unwrap();
            let most = size(&search) / 2;
            search.make_room(n, most);
            assert!(size(&search) <= most && size(&search) > most - least);
            search.make_room(1, usize::MAX);
            assert_eq!((search.states.len(), given(&search)), (1, 1));
            search.make_room(1, size(&search));
            assert_eq!(search.states.len(), 1);
            // Those of the prover go too, after the others.
            search.more(600, MOST_ROWS);
            assert!(search.states.len() > 1);
            search.make_room(0, usize::MAX);
            assert!(search.states.is_empty());
            // A changed state shows that this one can have an error.
            let error = of.all.iter().position(|c| c.text.contains("[6]")).unwrap();
            assert!(!search.bits.contains(&(1 << error)), "{of:?}");
        });
    }

    #[test]
    fn goals_that_are_given_up() {
        with(CODE, 1, |_, mut search| {
            assert!(search.give(&code(123_456)));
            let breaks = |search: &Search| {
                let next = search.states.iter().flat_map(|seen| &seen.next);
                next.map(|next| next.breaks).collect::<Vec<_>>()
            };
            assert_eq!(breaks(&search), [0b11]);
            search.give_up(0b01, GivenUp::Hopeless);
            assert_eq!(breaks(&search), [0b10]);
            assert!(!search.wants("good") && search.wants("even") && !search.is_empty());
            search.give_up(0b111, GivenUp::Broken);
            assert!(search.is_empty() && !search.bits.is_empty());
            let gone = [("good", GivenUp::Hopeless), ("even", GivenUp::Broken)];
            let gone = gone.map(|(name, why)| (name.to_owned(), why));
            assert_eq!(search.given_up[..2], gone);
        });
    }

    /// The parts of a process that an example does not show are as in a state
    /// where this copy is at the same step.
    #[test]
    fn examples_with_a_process() {
        let src = "var x: 0..9 = 0\nactor P count 3:\n    process:\n        \
                   for i in 1..3:\n            for j in 4..5:\n                \
                   then hold\n                x = i + j\nexpect \"r\": always x != 3\n";
        with(src, 1, |_, search| {
            let world = &search.worlds[0];
            let example = Example {
                sizes: BTreeMap::new(),
                before: vec![Held {
                    part: Part::Position,
                    copy: Some(Found::Actor("P".into(), Some(Box::new(Found::Int(2))))),
                    value: Found::Name("hold".into()),
                }],
                step: None,
                error: None,
            };
            let state = world.shown(&example).unwrap();
            let m = &world.of.m;
            let first = &world.occurring[0];
            let mut other = vec![];
            for (at, slot) in m.slots.iter().enumerate() {
                if slot.name.starts_with("P[2]") {
                    assert!(
                        state[at] != first[at] || slot.name.contains("alive"),
                        "{}",
                        slot.name
                    );
                    other.push(at);
                } else {
                    assert_eq!(state[at], first[at], "{}", slot.name);
                }
            }
            assert!(other.len() >= 3);
            let same = |s: &State| other.iter().all(|&at| s[at] == state[at]);
            assert!(world.occurring.iter().any(same));
        });
    }

    /// A step counts if it breaks a rule of the model, also when it changes
    /// nothing that a condition is about.
    #[test]
    fn what_follows_a_state() {
        let src = "var x: 0..9 = 0\nvar junk: list of 0..3 max 2 = []\nvar open: bool = false\n\
                   action Stay:\n    x = x\n\
                   action Add:\n    when open\n    junk = [1, 1]\n\
                   action Jump:\n    when open\n    x = 5\n\
                   expect \"r\": always (all n in 1..3: len(junk) != n or n < 2)\n\
                   expect \"e\": always [6][x / 5] < 9\n";
        with(src, 1, |of, search| {
            let state = vec![
                Value::Int(0),
                Value::list(vec![Value::Int(1)]),
                Value::Bool(true),
            ];
            let world = &search.worlds[0];
            let (seen, wrong) = look(world, 0, &state, &[], Row::MAX, search.end);
            let mut breaks: Vec<Row> = seen.unwrap().next.iter().map(|next| next.breaks).collect();
            breaks.sort_unstable();
            assert_eq!(breaks, [0b01, 0b10]);
            let error = of.all.iter().position(|c| c.text.contains("[6]")).unwrap();
            assert_eq!(wrong, 1 << error);
        });
    }

    #[test]
    fn a_state_on_its_own() {
        let next = |n: Row| After {
            rows: (0..n).collect(),
            breaks: 0,
        };
        let mut seen = Seen {
            world: 0,
            state: vec![Value::None; 7],
            given: false,
            rows: vec![1, 2],
            next: vec![next(3), next(1)],
            excluded: First::default(),
            fails: First::default(),
        };
        assert_eq!(seen.size(), 8 + 7 + 2 + (4 + 3) + (4 + 1));
        assert!(!seen.breaks_goal());
        seen.next[1].breaks = 0b10;
        assert!(seen.breaks_goal());
    }

    /// A state that occurs at a small size is not excluded at the others.
    #[test]
    fn states_at_small_sizes() {
        for small in [false, true] {
            with(LOCK, 1, |_, mut search| {
                assert!(search.give(&free_lock(2)));
                let rows = search.states[0].rows.iter().copied();
                search.small = vec![(if small { 0 } else { Row::MAX }, rows.collect())];
                search.go_on();
                assert_eq!(search.rules().is_empty(), small);
                assert_eq!(search.given_up.is_empty(), !small);
            });
        }
    }

    #[test]
    fn how_often_a_rule_is_about_an_end() {
        with(CODE, 1, |of, mut search| {
            let bit = |text: &str| 1 << of.all.iter().position(|c| c.text == text).unwrap();
            let (end, bad) = (bit("code < 9"), bit("bad"));
            assert!(search.is_limit(end) && !search.is_limit(bad));
            let limits = |search: &Search, of| search.limits(&Rule { of, held: 0 });
            assert_eq!(
                [bad, end, bad | end].map(|of| limits(&search, of)),
                [0, 1, 1]
            );
            search.compared = vec![Compared {
                all: end,
                order: end,
                equal: 0,
            }];
            assert_eq!(
                [bad, end, bad | end].map(|of| limits(&search, of)),
                [0, 2, 2]
            );
        });
    }

    /// A rule about any copy is only there once.
    #[test]
    fn rules_about_the_second_copy() {
        with(include_str!("models/votes.qed"), 1, |of, search| {
            let name = |name: &str| of.names.iter().position(|n| n.name == name).unwrap();
            let bit = |text: &str| {
                let at = of.all.iter().position(|c| c.text == text);
                1 << at.unwrap_or_else(|| panic!("{text}: {of:?}"))
            };
            assert_eq!([name("a"), name("b"), name("c"), name("d")], [0, 1, 2, 3]);
            let (a, b) = (bit("a.won"), bit("b.won"));
            let plain = |of, held| {
                let rule = search.plain(Rule { of, held });
                (rule.of, rule.held)
            };
            assert_eq!(plain(b, b), (a, a));
            assert_eq!(plain(b, 0), (a, 0));
            assert_eq!(plain(a | b, b), (a | b, b));
            // Both second copies.
            let (ac, bd) = (bit("c in a.got"), bit("d in b.got"));
            let (a_big, b_big) = (bit("2 * len(a.got) > N"), bit("2 * len(b.got) > N"));
            assert_eq!(plain(bd | b_big, bd), (ac | a_big, ac));
        });
    }

    #[test]
    fn rules_that_go() {
        with(LOCK, 1, |_, mut search| {
            search.go_on();
            let rule = search.rules()[0];
            // The solver has no answer: it can come back once.
            search.doubt(rule);
            assert!(!search.rules().contains(&rule) && search.dropped.is_empty());
            search.add(rule);
            search.doubt(rule);
            assert!(!search.rules().contains(&rule) && search.dropped.contains(&rule));
            for _ in 0..3 {
                search.start_again();
                search.go_on();
                assert!(!search.rules().contains(&rule));
            }
        });
    }

    #[test]
    fn a_search_without_time() {
        with(LOCK, 1, |_, mut search| {
            assert!(!search.late());
            search.end = Instant::now();
            assert!(search.late());
            search.choose();
            assert!(search.rules().is_empty() && search.states.is_empty());
        });
    }

    #[test]
    fn the_first_rule_that_counts() {
        let rule = |held| Rule { of: 7, held };
        let mut rules = Rules::from([(1, rule(1)), (4, rule(4)), (6, rule(6))]);
        let looked = std::cell::RefCell::new(vec![]);
        let again = |first: First, rules: &Rules, held: Row| {
            looked.borrow_mut().clear();
            let first = first.again(rules, |rule| {
                looked.borrow_mut().push(rule.held);
                rule.held >= held
            });
            (first, first.found, looked.borrow().clone())
        };
        let (first, found, seen) = again(First::default(), &rules, 4);
        assert_eq!((found, seen), (Some(4), vec![1, 4]));
        // As long as it is there, there is nothing to compare.
        assert_eq!(again(first, &rules, 4).2, []);
        rules.remove(&4);
        let (first, found, seen) = again(first, &rules, 4);
        assert_eq!((found, seen), (Some(6), vec![6]));
        rules.remove(&6);
        let (first, found, seen) = again(first, &rules, 4);
        assert_eq!((found, seen), (None, vec![]));
        rules.insert(7, rule(5));
        assert_eq!(again(first, &rules, 4).1, Some(7));
        // Each rule that is not the one is compared once.
        let (none, found, _) = again(First::default(), &rules, 9);
        assert_eq!(found, None);
        assert_eq!(again(none, &rules, 9).2, []);
        assert_eq!(again(First::NEVER, &rules, 0).1, None);
    }

    #[test]
    fn rules_about_the_end_of_a_range() {
        let value = Compared {
            all: 0b1111,
            order: 0b0011,
            equal: 0b0100,
        };
        let is = |of, held| value.is_end(&Rule { of, held });
        // Only about another value, or larger and smaller ones.
        assert!(is(0b00001, 1) && is(0b10011, 0) && is(0b00100, 0) && is(0b00101, 1));
        // A name that only `==` is said about has no end.
        let about = |uses: &[usize], compares| Condition {
            text: String::new(),
            uses: uses.iter().copied().collect(),
            limit: false,
            compares,
        };
        let of = Conditions {
            names: ["v", "w"]
                .map(|name| Name {
                    name: name.into(),
                    of: "0..3".into(),
                    not: None,
                })
                .into(),
            all: vec![
                about(&[1], Some((1, false))),
                about(&[0], Some((0, true))),
                about(&[0, 1], Some((0, false))),
                about(&[0, 1], None),
            ],
        };
        let found = Compared::all(&of);
        let found: Vec<_> = found.iter().map(|v| (v.all, v.order, v.equal)).collect();
        assert_eq!(found, [(0b1110, 0b0010, 0b0100)]);
        // Equal to it, said about it in another way, and not about it.
        assert!(!is(0b00100, 0b100) && !is(0b01001, 0) && !is(0b10000, 0));
        assert!(!is(0b00101, 0b100));
    }

    #[test]
    fn a_rule_as_bits() {
        let rule = Rule {
            of: 0b1101,
            held: 0b0101,
        };
        assert!(rule.broken(0b0101) && rule.broken(0b10111));
        assert!(!rule.broken(0b1101) && !rule.broken(0b0001));
        assert!(rule.broken_in(&[0, 0b0111]) && !rule.broken_in(&[]));
        let longer = rule.with(0b0010, 0b0110);
        assert_eq!((longer.of, longer.held), (0b1111, 0b0111));
        let longer = rule.with(0b0010, 0b0100);
        assert_eq!((longer.of, longer.held), (0b1111, 0b0101));
        assert_eq!(rule.with(0b0100, 0b0100), rule);
        assert_eq!(rule.with(0b1000, 0), rule);
        let shorter = rule.without(0b0100);
        assert_eq!((shorter.of, shorter.held), (0b1001, 0b0001));
        assert_eq!(rule.without(0b0010), rule);
        assert_eq!(once(vec![3, 1, 3, 2, 1]), [1, 2, 3]);
        assert_eq!(super::all([1, 3, 4, 4].into_iter()), 7);
        assert_eq!([0, 1, 6, 1 << 127].map(lowest), [0, 1, 2, 1 << 127]);
        let mut list = vec![1, 2, 3, 4];
        some(&mut list, 4, &mut Rng::new(1));
        assert_eq!(list, [1, 2, 3, 4]);
        some(&mut list, 3, &mut Rng::new(1));
        assert_eq!(list.len(), 3);
    }

    /// Three conditions, one of them not true, two names and one end of a range.
    #[test]
    fn numbers_for_rules() {
        let rule = Rule {
            of: 0b1101,
            held: 0b0101,
        };
        let same = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        same(rule.simple(0, 0), 0.8f64.powf(3.3));
        same(rule.simple(2, 1), 0.8f64.powf(3.3) * 0.25 * 0.2);
        same(few(0), 1.0);
        same(few(3), 0.5);
        let cost = |occur, covers, negated, limit| {
            let mut rng = Rng::new(1);
            let all = (0..1000).map(|_| cost(occur, covers, negated, limit, &mut rng));
            let all: Vec<f64> = all.collect();
            let ends = [
                all.iter().copied().fold(9e9, f64::min),
                all.iter().copied().fold(-9e9, f64::max),
            ];
            assert!(ends[1] - ends[0] > 0.48 && ends[1] - ends[0] < 0.5);
            ends[0]
        };
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} {b}");
        near(cost(9, 1, false, false), 10f64.ln());
        near(cost(0, 4, false, false), -1.5 * 4f64.ln());
        near(cost(0, 0, true, false), 1.5 * 2f64.ln() + 0.7);
        near(cost(0, 1, false, true), 1.5);
    }

    #[test]
    fn conditions_with_an_error_are_left_out() {
        with(LOCK, 1, |_, mut search| {
            search.go_on();
            let rule = search.rules()[0];
            let bit = 1 << rule.of.trailing_zeros();
            let n = search.bits.len();
            search.leave_out(bit);
            assert_eq!(search.bits.len(), n - 1);
            assert!(search.rules().iter().all(|rule| rule.of & bit == 0));
            let small = search.small.iter().flat_map(|(_, rows)| rows);
            assert!(search.rows.iter().chain(small).all(|row| row & bit == 0));
            for seen in &search.states {
                let next = seen.next.iter().flat_map(|next| &next.rows);
                assert!(seen.rows.iter().chain(next).all(|row| row & bit == 0));
                assert!(seen.rows.is_sorted_by(|a, b| a < b));
            }
        });
    }
}
