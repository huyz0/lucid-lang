//! Steps with the arguments that lead to them. The graph keeps only which
//! action was taken, so the arguments are found by running the action again.

use super::{encode, real_edges, Json, Path, Taken};
use crate::exec::{call, Outcome};
use crate::explore::{Edge, Graph};
use crate::fxhash::FxHashMap;
use crate::ignored::same;
use crate::ir::{Model, UnitKind, I, K};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

/// A step from a state: where it leads, and how.
type Leaving = (u32, Taken);

pub(super) struct Calls<'a> {
    pub m: &'a Model,
    pub g: &'a Graph,
    /// Each set of arguments of each unit: one, without arguments, for a unit
    /// that has no parameters.
    args: Vec<Vec<Vec<Value>>>,
    /// The steps from the states asked about so far.
    leaving: RefCell<FxHashMap<u32, Rc<[Leaving]>>>,
    /// The last step of the way that `path_to` takes to a state.
    last: RefCell<FxHashMap<u32, Taken>>,
}

/// The parameters of a unit: their names and the values they can have.
pub fn parameters(m: &Model, u: usize) -> Vec<(&str, Vec<Value>)> {
    let UnitKind::Program { prog, .. } = m.units[u].kind else {
        return Vec::new();
    };
    let p = &m.programs[prog as usize];
    p.code[..p.params]
        .iter()
        .map(|ins| {
            let I::Pick(l, domain, _) = &ins.i else {
                unreachable!("an action starts with its parameters")
            };
            let K::Lit(Value::Set(values)) = &domain.k else {
                unreachable!("the type of a parameter is a fixed set")
            };
            (
                p.names[*l as usize].as_str(),
                values.iter().cloned().collect(),
            )
        })
        .collect()
}

/// Refuses parameters that cannot be told apart by name, such as two `_`.
pub fn different_names(m: &Model, u: usize) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    match parameters(m, u)
        .iter()
        .find(|(name, _)| !seen.insert(*name))
    {
        Some((name, _)) => Err(format!(
            "{}: two parameters are called {name}; give them different names",
            m.units[u].name
        )),
        None => Ok(()),
    }
}

impl<'a> Calls<'a> {
    pub fn new(m: &'a Model, g: &'a Graph) -> Self {
        let args = (0..m.units.len())
            .map(|u| {
                parameters(m, u)
                    .iter()
                    .fold(vec![Vec::new()], |sets, (_, values)| {
                        sets.iter()
                            .flat_map(|set: &Vec<Value>| {
                                values.iter().map(|v| {
                                    let mut set = set.clone();
                                    set.push(v.clone());
                                    set
                                })
                            })
                            .collect()
                    })
            })
            .collect();
        Self {
            m,
            g,
            args,
            leaving: RefCell::default(),
            last: RefCell::default(),
        }
    }

    /// How many sets of arguments the unit can be called with.
    pub fn count(&self, u: usize) -> usize {
        self.args[u].len()
    }

    pub fn args(&self, u: usize, i: usize) -> &[Value] {
        &self.args[u][i]
    }

    /// The arguments by name, or nothing without parameters.
    pub fn json(&self, u: usize, i: usize) -> Option<Json> {
        let names = parameters(self.m, u);
        (!names.is_empty()).then(|| {
            Json::Obj(
                names
                    .iter()
                    .zip(self.args(u, i))
                    .map(|((name, _), v)| (name.to_string(), encode(self.m, v)))
                    .collect(),
            )
        })
    }

    /// `(n: 2)`, or nothing without parameters. Names are bare, except one
    /// that would look like `none`.
    pub fn show(&self, u: usize, i: usize) -> String {
        match self.json(u, i) {
            Some(Json::Obj(args)) => {
                let args: Vec<_> = args
                    .iter()
                    .map(|(name, v)| match v.as_str() {
                        Some(s) if s != "null" => format!("{name}: {s}"),
                        _ => format!("{name}: {}", v.text()),
                    })
                    .collect();
                format!("({})", args.join(", "))
            }
            _ => String::new(),
        }
    }

    /// What each set of arguments of a unit does in a state.
    fn outcomes(&self, from: &[Value], u: usize) -> Vec<Vec<Outcome>> {
        self.args[u]
            .iter()
            .map(|args| call(self.m, from, u, args))
            .collect()
    }

    /// Which sets of arguments, whose outcomes are `outcomes`, lead along `e`
    /// to a state that `fits` the one there.
    fn along(
        &self,
        outcomes: &[Vec<Outcome>],
        e: &Edge,
        fits: impl Fn(&[Value], &[Value]) -> bool,
    ) -> Vec<usize> {
        let to = self.g.state(e.to);
        let events = &self.g.events[e.ev as usize].0;
        (0..outcomes.len())
            .filter(|&i| {
                outcomes[i].iter().any(|o| {
                    matches!(o, Outcome::Next { state, events: seen, .. }
                        if seen == events && fits(state, &to))
                })
            })
            .collect()
    }

    fn has_parameters(&self, u: usize) -> bool {
        self.args[u].first().is_none_or(|args| !args.is_empty())
    }

    /// Every step from a state, once for each set of arguments.
    pub fn leaving(&self, s: u32) -> Rc<[Leaving]> {
        if let Some(found) = self.leaving.borrow().get(&s) {
            return found.clone();
        }
        let from = self.g.state(s);
        let mut outcomes = BTreeMap::new();
        let mut found = Vec::new();
        for (_, e) in real_edges(self.g, s) {
            let u = e.unit as usize;
            if !self.has_parameters(u) {
                found.push((e.to, taken(e, 0)));
                continue;
            }
            let outcomes = outcomes.entry(u).or_insert_with(|| self.outcomes(&from, u));
            // The graph keeps one state for all that differ only in variables
            // under `ignore`, so those may have another value there.
            let ways = self.along(outcomes, e, |a, b| same(self.m, a, b));
            found.extend(ways.into_iter().map(|args| (e.to, taken(e, args))));
        }
        let found: Rc<[Leaving]> = found.into();
        self.leaving.borrow_mut().insert(s, found.clone());
        found
    }

    /// A shortest way to a state. It takes arguments with one outcome where
    /// there are any.
    pub fn path_to(&self, s: u32) -> Path {
        let mut path = Path::new();
        for (to, step) in self.g.path_to(s) {
            let step = step.map(|(unit, ev)| {
                let from = path.last().expect("a path starts with a state").0;
                // The graph has one way to each state, so its last step is always the same.
                let mut last = self.last.borrow_mut();
                *last
                    .entry(to)
                    .or_insert_with(|| self.best(from, Edge { to, unit, ev }))
            });
            path.push((to, step));
        }
        path
    }

    /// The step `e` that found a state, with arguments that have one outcome if there are any.
    fn best(&self, from: u32, e: Edge) -> Taken {
        let u = e.unit as usize;
        if !self.has_parameters(u) {
            return taken(&e, 0);
        }
        let outcomes = self.outcomes(&self.g.state(from), u);
        // These arguments made the state that the graph keeps, so all fits.
        let ways = self.along(&outcomes, &e, |a, b| a == b);
        let certain = ways.iter().find(|i| {
            let next = |o: &Outcome| matches!(o, Outcome::Next { .. });
            !open(&outcomes[**i]) && outcomes[**i].iter().all(next)
        });
        let best = certain.or(ways.first());
        taken(&e, *best.expect("some arguments lead along each step"))
    }
}

/// Whether a call can lead to more than one state.
pub(super) fn open(outcomes: &[Outcome]) -> bool {
    let states: HashSet<_> = outcomes
        .iter()
        .filter_map(|o| match o {
            Outcome::Next { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    states.len() > 1
}

fn taken(e: &Edge, args: usize) -> Taken {
    Taken {
        unit: e.unit,
        ev: e.ev,
        args,
    }
}
